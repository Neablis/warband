//! The whole fight, advanced one fixed step at a time.

use std::collections::{BTreeMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::Vec2;

use crate::bodies;
use crate::combat::{self, Event};
use crate::command::Command;
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::power::stat_mult;
use crate::scenario::Scenario;
use crate::tuning::Tuning;

pub const STEPS_PER_SECOND: u16 = 60;

/// Steps of each fighter's past that are kept: enough for the slowest reaction.
const HISTORY: usize = 25;

/// What can be seen of a fighter from outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub pos: Vec2,
    /// Metres per second over the step that ended here.
    pub vel: Vec2,
    pub facing: Vec2,
    pub stance: Stance,
    pub stamina: f32,
    pub pinned: bool,
    /// Neither pinned nor resting from a pin.
    pub pinnable: bool,
}

pub struct World {
    /// Newest first: each entry is every fighter, in order, after one step.
    history: VecDeque<Vec<Seen>>,
    pub tuning: Tuning,
    pub fighters: Vec<Fighter>,
    /// Steps taken so far.
    pub tick: u32,
    pub seed: u64,
}

impl World {
    /// Blue starts facing +x and Red -x.
    pub fn new(scenario: &Scenario, tuning: Tuning, seed: u64) -> World {
        let fighters = (0u32..)
            .zip(&scenario.spawns)
            .map(|(id, spawn)| {
                let mult = stat_mult(spawn.level);
                Fighter {
                    id: FighterId(id),
                    side: spawn.side,
                    level: spawn.level,
                    ai_skill: spawn.ai_skill,
                    stands: spawn.stands,
                    pos: spawn.pos,
                    prev_pos: spawn.pos,
                    facing: match spawn.side {
                        Side::Blue => Vec2::X,
                        Side::Red => Vec2::NEG_X,
                    },
                    health: tuning.max_health * mult,
                    guard: tuning.max_guard * mult,
                    stamina: tuning.max_stamina,
                    stance: Stance::Ready,
                    since_guard_hit: u16::MAX,
                    since_stamina_use: u16::MAX,
                    guard_was_held: false,
                    remembered: None,
                    struck: Vec::new(),
                    slipped: Vec::new(),
                    recoil: 0,
                    pinned_left: 0,
                    knock: Vec2::ZERO,
                    knock_left: 0,
                    pin_immune_left: 0,
                    target: None,
                }
            })
            .collect();
        let mut world = World {
            history: VecDeque::with_capacity(HISTORY),
            tuning,
            fighters,
            tick: 0,
            seed,
        };
        world.remember(&[]);
        world
    }

    /// `who` as they were `steps_ago` steps ago, 0 being now. The oldest kept if
    /// that is further back than the fight or the memory goes.
    pub fn seen(&self, who: FighterId, steps_ago: u16) -> Option<&Seen> {
        let back = usize::from(steps_ago).min(self.history.len().saturating_sub(1));
        let index = usize::try_from(who.0).ok()?;
        self.history.get(back)?.get(index)
    }

    /// `knocked` are those a knock carried on this step, in list order.
    fn remember(&mut self, knocked: &[FighterId]) {
        // The oldest list is filled again, so a long fight allocates nothing.
        let mut now = if self.history.len() >= HISTORY {
            self.history.pop_back().unwrap_or_default()
        } else {
            Vec::new()
        };
        now.clear();
        now.extend(self.fighters.iter().map(|f| Seen {
            pos: f.pos,
            // The pinned go nowhere of their own, and a knock soon stops: leading
            // either would put them metres from where they will be.
            // A knock can outlast its pin, and its last part leaves none still to come.
            vel: if f.pinned_left > 0 || knocked.binary_search(&f.id).is_ok() {
                Vec2::ZERO
            } else {
                (f.pos - f.prev_pos) * f32::from(STEPS_PER_SECOND)
            },
            facing: f.facing,
            stance: f.stance,
            stamina: f.stamina,
            pinned: f.pinned_left > 0,
            pinnable: f.pinned_left == 0 && f.pin_immune_left == 0,
        }));
        self.history.push_front(now);
    }

    /// Advances one step. A fighter with no command does nothing.
    pub fn step(&mut self, commands: &BTreeMap<FighterId, Command>) -> Vec<Event> {
        for f in &mut self.fighters {
            f.prev_pos = f.pos;
        }
        let mut events = Vec::new();
        combat::advance_stances(&mut self.fighters, commands, &self.tuning, &mut events);
        combat::apply_commands(&mut self.fighters, commands, &self.tuning, &mut events);
        let knocked = bodies::move_fighters(&mut self.fighters, commands, &self.tuning);
        bodies::separate(&mut self.fighters, self.tuning.body_radius);
        // Before the blows, so that a new pin holds for its full count of steps.
        combat::advance_pins(&mut self.fighters, &self.tuning);
        combat::resolve_hits(&mut self.fighters, &self.tuning, &mut events);
        combat::regenerate(&mut self.fighters, &self.tuning);
        self.tick = self.tick.saturating_add(1);
        self.remember(&knocked);
        events
    }

    /// The side still standing once the other has no one. `None` while both
    /// stand, and when neither does.
    pub fn winner(&self) -> Option<Side> {
        match (self.stands(Side::Blue), self.stands(Side::Red)) {
            (true, false) => Some(Side::Blue),
            (false, true) => Some(Side::Red),
            (true, true) | (false, false) => None,
        }
    }

    /// True once either side, or both, has no one standing.
    pub fn is_over(&self) -> bool {
        !(self.stands(Side::Blue) && self.stands(Side::Red))
    }

    fn stands(&self, side: Side) -> bool {
        self.fighters
            .iter()
            .any(|f| f.side == side && f.stance != Stance::Down)
    }

    /// Equal for two fights in the same state on the same build.
    pub fn state_hash(&self) -> u64 {
        // Naming every field means a new one does not compile until it is hashed or
        // left out on purpose. Tuning and seed are what a fight is given, not its state.
        let World {
            // What the past looked like follows from the states hashed before.
            history: _,
            tuning: _,
            fighters,
            tick,
            seed: _,
        } = self;
        let mut hasher = DefaultHasher::new();
        tick.hash(&mut hasher);
        for f in fighters {
            hash_fighter(f, &mut hasher);
        }
        hasher.finish()
    }
}

fn hash_fighter(fighter: &Fighter, hasher: &mut DefaultHasher) {
    // Naming every field means a new one does not compile until it is hashed.
    let Fighter {
        id,
        side,
        level,
        ai_skill,
        // Like the tuning, what a fighter is given, and nothing changes it.
        stands: _,
        pos,
        prev_pos,
        facing,
        health,
        guard,
        stamina,
        stance,
        since_guard_hit,
        since_stamina_use,
        guard_was_held,
        remembered,
        struck,
        slipped,
        recoil,
        pinned_left,
        knock,
        knock_left,
        pin_immune_left,
        target,
    } = fighter;
    // Only when there is one, so that a fight without stickiness hashes as it did.
    if let Some(target) = target {
        target.hash(hasher);
    }
    (id, side, level, remembered).hash(hasher);
    (struck, slipped, recoil).hash(hasher);
    (pinned_left, pin_immune_left, knock_left).hash(hasher);
    hash_vector(*knock, hasher);
    (since_guard_hit, since_stamina_use, guard_was_held).hash(hasher);
    for number in [ai_skill, health, guard, stamina] {
        number.to_bits().hash(hasher);
    }
    for vector in [pos, prev_pos, facing] {
        hash_vector(*vector, hasher);
    }
    std::mem::discriminant(stance).hash(hasher);
    match *stance {
        Stance::Ready | Stance::Guarding | Stance::Down => {}
        Stance::WindUp { kind, elapsed } => (kind, elapsed).hash(hasher),
        Stance::Active { kind, left } => (kind, left).hash(hasher),
        Stance::Recovery { left } | Stance::Staggered { left } | Stance::Broken { left } => {
            left.hash(hasher);
        }
        Stance::Dodging { dir, left } => {
            hash_vector(dir, hasher);
            left.hash(hasher);
        }
    }
}

fn hash_vector(vector: Vec2, hasher: &mut DefaultHasher) {
    (vector.x.to_bits(), vector.y.to_bits()).hash(hasher);
}
