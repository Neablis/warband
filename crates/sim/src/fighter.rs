//! One soldier and what they are doing.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::library::{LiveSheet, SkillId};
use crate::soldier::Identity;
use crate::stats::{Abilities, DerivedStats, StatModifier};
use crate::troops::TroopKind;

/// A fighter's index into `World::fighters`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FighterId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Blue,
    Red,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::Blue => Side::Red,
            Side::Red => Side::Blue,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttackKind {
    Quick,
    Heavy,
    /// Pins instead of hurting.
    Shove,
    /// A projectile hit. Never a swing: it arrives by `combat`'s arrows.
    Arrow,
}

/// What a fighter is doing. `elapsed` and `left` are steps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stance {
    Ready,
    Guarding,
    WindUp {
        kind: AttackKind,
        elapsed: u16,
    },
    Active {
        kind: AttackKind,
        left: u16,
    },
    Recovery {
        left: u16,
    },
    /// Knocked out of step, by a clean hit or by blocking a heavy.
    Staggered {
        left: u16,
    },
    Dodging {
        dir: Vec2,
        left: u16,
    },
    Broken {
        left: u16,
    },
    Down,
    /// Drawing a bow. Feet planted; a guard press or a staggering hit cancels it.
    Drawing {
        left: u16,
        arcing: bool,
        /// Where an arcing shot is aimed.
        aim: Vec2,
        /// Steps spent drawing, then holding at full draw.
        drawn: u16,
        held: u16,
    },
}

/// A button that can be remembered when pressed too early.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    Attack,
    Dodge,
    Shove,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Remembered {
    pub press: Press,
    /// Steps until it is forgotten.
    pub left: u16,
}

/// A shield's place in a formed wall, worked out afresh each step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallPlace {
    /// Where it belongs, and which way the whole wall faces.
    pub slot: Vec2,
    pub facing: Vec2,
    pub squad: crate::company::SquadId,
    /// 0 is the front rank.
    pub rank: usize,
    /// Counted along the rank, so that neighbours differ by one.
    pub file: usize,
    /// Whether the wall stands its ground and does not march. Only then do
    /// the locked shields bear a blow together and rest who is behind them.
    pub planted: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fighter {
    pub id: FighterId,
    pub side: Side,
    pub troop: TroopKind,
    /// Where they started: what "hold" and a short chase are measured from.
    pub home: Vec2,
    /// Arrows still carried. 0 for a type with no bow.
    pub arrows_left: u16,
    /// Arrows quietly replenished this fight, capped by tuning so the
    /// floor cannot cycle forever.
    pub arrows_replenished: u16,
    /// Steps before the next draw may start.
    pub shot_left: u16,
    pub level: u8,
    /// 0 to 1.
    pub ai_skill: f32,
    /// Its AI only turns to face and holds its guard up.
    pub stands: bool,
    pub pos: Vec2,
    /// Where `pos` was a step ago, for blending between steps when drawing.
    pub prev_pos: Vec2,
    /// A unit vector.
    pub facing: Vec2,
    pub health: f32,
    pub guard: f32,
    pub stamina: f32,
    pub stance: Stance,
    /// Steps, stopping at `u16::MAX`, which also means never.
    pub since_guard_hit: u16,
    /// Steps, stopping at `u16::MAX`, which also means never.
    pub since_stamina_use: u16,
    /// Last step's `Command::guard`, so a new press can be told from a hold.
    pub guard_was_held: bool,
    /// Steps the guard has been up. A block inside the perfect window is
    /// a timed intercept. 0 while the guard is down.
    pub guard_age: u16,
    /// Steps of guard recovery left: re-raising inside it costs double.
    pub guard_cooldown_left: u16,
    /// A press made just too early.
    pub remembered: Option<Remembered>,
    /// Those the current swing has landed on, guard included.
    pub struck: Vec<FighterId>,
    /// Those who dodged the current swing.
    pub slipped: Vec<FighterId>,
    /// Steps a block has added to the current swing's recovery.
    pub recoil: u16,
    /// Steps a shove still holds the feet: no walking, turning or dodging.
    pub pinned_left: u16,
    /// Metres a step a shove's knock carries them, for `knock_left` more steps.
    pub knock: Vec2,
    pub knock_left: u16,
    /// Steps after a pin in which another cannot take.
    pub pin_immune_left: u16,
    /// Steps an arrow hit still slows walking for.
    pub slowed_left: u16,
    /// The enemy its AI is keeping to. Always `None` for one a person holds, and with
    /// `target_stickiness` at 0.
    pub target: Option<FighterId>,
    pub skills: Vec<SkillId>,
    /// The proxy sheet, and the modifiers gear or a scenario gave them.
    pub abilities: Abilities,
    pub modifiers: Vec<StatModifier>,
    /// The real numbers this fighter fights with, derived at spawn from
    /// class, level, skills, abilities and modifiers (see `stats`).
    pub stats: DerivedStats,
    /// The first target the current swing landed on: splash is measured
    /// from them. `None` until a swing connects.
    pub swing_primary: Option<FighterId>,
    /// 0..100 in line fights; 100 and inert elsewhere.
    pub nerve: f32,
    pub routed: bool,
    pub engaged: bool,
    pub opportunity_left: u16,
    /// Metres per second of voluntary movement on the last step (walking,
    /// guarding pace, a dodge; not knockback or being pushed apart).
    /// Breath recovery reads it: moving fast gives none back.
    pub move_speed: f32,
    /// A blocked blow this step cost more stamina than was left, so the
    /// guard breaks however many guard points remain. Set and cleared
    /// within the step that lands the blows.
    pub breath_broke: bool,
    /// Orders-reward state (M6 playtest fixes), refreshed each step
    /// from anchor, role and order behaviour. `order_buff` is the
    /// live buff; the scores are the personal indicator's reading.
    pub order_compliance: f32,
    pub order_anchor_score: f32,
    pub order_role_score: f32,
    pub order_order_score: f32,
    pub order_buff: bool,
    /// Share of standing squadmates following orders, 0..1.
    pub squad_coherence: f32,
    /// Shields locked, by toggle or by holding rank dressed.
    pub shield_wall_locked: bool,
    /// Its place among the shields beside it, once there are any: see
    /// `World::form_walls`. `None` out of a wall.
    pub wall: Option<WallPlace>,
    /// The current swing is a warrior lunge step-in.
    pub lunge_swing: bool,
    /// Steps before this warrior may lunge-step again.
    pub lunge_left: u16,
    /// Steps before another arcing shot may start.
    pub arc_left: u16,
    /// Steps spent routed, for escape.
    pub routed_steps: u32,
    /// Fled while routed: down for standing, alive for casualties.
    pub escaped: bool,
    /// Who this is. No fight rule reads it.
    pub identity: Identity,
    /// What skills change mid-fight. Neutral with none acting.
    pub live: LiveSheet,
    /// What its skills' effects remember. Empty until one acts.
    pub effects: crate::effects::Memory,
}

impl Fighter {
    /// Whether it stands in a planted wall, whose locked shields bear
    /// blows and arrows together.
    pub(crate) fn in_planted_wall(&self) -> bool {
        self.wall.is_some_and(|place| place.planted)
    }

    /// Out of the fight for good. Asked of everyone by everyone, so it looks only at
    /// which stance this is and not at what the stance holds.
    #[inline]
    pub fn is_down(&self) -> bool {
        matches!(self.stance, Stance::Down)
    }
}
