//! Breath and the verbs it prices: what blocking costs, what moving
//! fast denies, how a tired fighter leaves, and what a dash-strike, a
//! brace-pulse, a lane-shove and a personal shot cost to start. The
//! M5 ground rules live here so combat and the AI share one reading.

use glam::Vec2;

use crate::bodies::{lane_knock, personal_shot};
use crate::combat::{Event, lower_guard, max_guard};
use crate::command::Command;
use crate::company::Verb;
use crate::fighter::{Fighter, FighterId, Press, Stance};
use crate::troops::troop;
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

/// Whether the ground rules are switched on in this tuning.
pub(crate) fn on(tuning: &Tuning) -> bool {
    tuning.recovery_max_speed_share < 1.0
}

/// Whether this fighter should move at breathing pace: rules on, and
/// a pool low enough that there is breath to win back. Fresh, it keeps
/// its old pace and pressure.
pub(crate) fn needs(tuning: &Tuning, f: &Fighter) -> bool {
    on(tuning) && (f.stamina < 0.6 * f.stats.max_stamina || f.guard < 0.6 * f.stats.max_guard)
}

/// A tired fighter backing off. With the ground rules on, moving fast
/// gives no breath back and backing away facing the enemy is half
/// speed, so: while no blow can reach it, turn its back and leave at
/// full pace; out of reach, stand still with the guard down and
/// breathe; in reach, back off facing them (slow enough to breathe)
/// with the guard up only for a blow actually coming, since a held
/// guard halves recovery and a blocked blow costs breath of its own.
/// Switched off, the old backing-off exactly.
#[allow(clippy::too_many_arguments)]
pub(crate) fn back_off(
    command: &mut Command,
    breath: bool,
    distance: f32,
    busy: u16,
    enemy_stance: Stance,
    danger: f32,
    toward: Vec2,
    face: Vec2,
) {
    if breath && busy > 0 && distance < danger + 2.0 {
        command.face = -face;
        command.mv = -toward;
    } else if breath && distance > danger + 1.2 {
        command.mv = Vec2::ZERO;
        command.guard = false;
    } else {
        if distance < danger + 1.5 {
            command.mv = -toward;
        }
        command.guard = distance <= danger
            && if breath {
                matches!(enemy_stance, Stance::WindUp { .. })
            } else {
                busy == 0
            };
    }
}

/// Circling: at full pace it never breathes, so with the ground rules
/// on it circles at half pace, slow enough to recover.
pub(crate) fn circle(mv: Vec2, breath: bool) -> Vec2 {
    if breath { mv * 0.5 } else { mv }
}

/// Hanging back from a feared enemy. With the ground rules on it keeps
/// to half pace, slow enough to breathe; backing away facing them is
/// half speed again, so it is caught, as it should be, but it arrives
/// with breath. The guard goes up if it is come at.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hang_back(
    command: &mut Command,
    breath: bool,
    distance: f32,
    danger: f32,
    busy: u16,
    expects_blow: Option<bool>,
    toward: Vec2,
    round: Vec2,
) {
    command.mv = round;
    if distance < danger + 0.2 {
        command.mv -= toward;
    } else if distance > danger + 0.8 {
        command.mv += toward;
    }
    if breath {
        command.mv *= 0.5;
    }
    command.guard = distance <= danger && busy == 0 && expects_blow != Some(false);
}

/// Returns guard and stamina to those who have gone long enough without using them.
pub(crate) fn regenerate(
    fighters: &mut [Fighter],
    tuning: &Tuning,
    fields: &[crate::company::AuraField],
    events: &mut Vec<Event>,
) {
    let seconds = 1.0 / f32::from(STEPS_PER_SECOND);
    for (at, f) in fighters.iter_mut().enumerate() {
        // Aura recovery channel (M6 part 5): capped +5% on both pools,
        // never damage or health. No field reads as unaided.
        let recovery = fields
            .get(at)
            .map_or(1.0, |field| crate::stats::aura::recovery_rate(1.0, field));
        if f.stance == Stance::Guarding {
            f.guard_age = f.guard_age.saturating_add(1);
            // The shield's M4 hold drain is retired by the ground
            // rules: holding a guard already costs pace, a blocked
            // blow costs breath, and moving fast gives none back.
            // Charging all three exhausted shields under fire without
            // a blow landing. Switched off, the drain stands as it was.
            let drain = tuning.guard_hold_drain
                * seconds
                * if troop(f.troop).guard_stops_arrows && !on(tuning) {
                    1.0
                } else {
                    0.0
                };
            if drain > 0.0 {
                f.stamina -= drain;
                f.since_stamina_use = 0;
                if f.stamina <= 0.0 {
                    f.stamina = 0.0;
                    f.stance = Stance::Staggered {
                        left: tuning.guard_exhausted_steps,
                    };
                    lower_guard(f, tuning);
                    events.push(Event::TooTired { who: f.id });
                    events.push(Event::Staggered { who: f.id });
                }
            }
        } else {
            f.guard_age = 0;
            f.guard_cooldown_left = f.guard_cooldown_left.saturating_sub(1);
        }
        // Moving fast gives no breath back: neither pool recovers above
        // the tuned share of the fighter's own walk speed, in any
        // direction. Ordinary walking counts; guarding pace and
        // stepping straight backwards are slow enough.
        let moving_fast = f.move_speed > tuning.recovery_max_speed_share * f.stats.walk_speed;
        let (guard_rate, stamina_rate) = if moving_fast {
            (0.0, 0.0)
        } else {
            match f.stance {
                Stance::Guarding => (
                    0.0,
                    if troop(f.troop).guard_stops_arrows {
                        0.0
                    } else {
                        0.5
                    },
                ),
                Stance::Broken { .. } => (0.0, 1.0),
                Stance::Down => (0.0, 0.0),
                Stance::Ready
                | Stance::WindUp { .. }
                | Stance::Active { .. }
                | Stance::Recovery { .. }
                | Stance::Staggered { .. }
                | Stance::Drawing { .. }
                | Stance::Dodging { .. } => (1.0, 1.0),
            }
        };
        if guard_rate > 0.0 && f.since_guard_hit >= tuning.guard_regen_delay {
            let gain = tuning.guard_regen * guard_rate * recovery * seconds;
            f.guard = (f.guard + gain).min(max_guard(f, tuning));
        }
        if stamina_rate > 0.0 && f.since_stamina_use >= tuning.stamina_regen_delay {
            let gain = tuning.stamina_regen * stamina_rate * recovery * seconds;
            f.stamina = (f.stamina + gain).min(f.stats.max_stamina);
        }
        f.since_guard_hit = f.since_guard_hit.saturating_add(1);
        f.since_stamina_use = f.since_stamina_use.saturating_add(1);
    }
}

/// The player verbs' numbers, as data (M6 part 3): stamina, cooldown
/// in steps, and geometry per verb. Prototype starting values, not
/// tuned to a band; the rows live in `content/tuning.ron` under
/// `verbs` (part 5 sequenced them), defaults matching the file.
/// Damage and walk are not repeated: a verb reads the derived sheet.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerbTuning {
    /// Dash-strike: close fast, strike on arrival. Dearer than a
    /// dodge, on a cooldown long enough that saving it is a choice.
    pub dash_stamina: f32,
    pub dash_cooldown_steps: u16,
    /// Metres at the tuning's walk speed; a slower fighter's dash is
    /// shorter by their walk ratio, read from the derived sheet.
    pub dash_distance: f32,
    /// Steps the dash takes to cover that distance.
    pub dash_steps: u16,
    /// Share of the derived quick damage the arrival strike deals.
    pub dash_damage_share: f32,
    /// Steps recovering after the strike, hit or miss.
    pub dash_recovery_steps: u16,
    /// Brace-pulse: re-time an arrow-stopping guard. Inside the
    /// window it takes `brace_guard_share`, stopping a blow costs no
    /// breath, and a shove does not pin.
    pub brace_stamina: f32,
    pub brace_cooldown_steps: u16,
    pub brace_window_steps: u16,
    pub brace_guard_share: f32,
    /// Lane-shove: pin and displace everyone in a lane. Wider,
    /// longer and capped at more targets than a single shove.
    pub lane_stamina: f32,
    pub lane_cooldown_steps: u16,
    pub lane_distance: f32,
    /// Metres to the edge of a target's body, as attack reach is read.
    pub lane_reach: f32,
    /// The whole arc in degrees, centred on the shove direction.
    pub lane_arc_deg: f32,
    pub lane_max_targets: u16,
    pub lane_recovery_steps: u16,
    /// Personal shot: her target, arc and moment. Draw, quiver and
    /// refire are the price, so this starts at no extra cost.
    pub personal_stamina: f32,
    pub personal_cooldown_steps: u16,
}

impl Default for VerbTuning {
    fn default() -> Self {
        Self {
            dash_stamina: 18.0,
            dash_cooldown_steps: 240,
            dash_distance: 3.2,
            dash_steps: 14,
            dash_damage_share: 1.0,
            dash_recovery_steps: 10,
            brace_stamina: 8.0,
            brace_cooldown_steps: 180,
            brace_window_steps: 20,
            brace_guard_share: 0.5,
            lane_stamina: 14.0,
            lane_cooldown_steps: 210,
            lane_distance: 2.2,
            lane_reach: 1.6,
            lane_arc_deg: 110.0,
            lane_max_targets: 3,
            lane_recovery_steps: 12,
            personal_stamina: 0.0,
            personal_cooldown_steps: 0,
        }
    }
}

impl VerbTuning {
    /// Refuses a row no fight could use, naming the field.
    pub fn validate(&self) -> Result<(), String> {
        let measures = [
            ("dash_stamina", self.dash_stamina, 0.0, 100.0),
            ("dash_distance", self.dash_distance, 0.0, 20.0),
            ("dash_damage_share", self.dash_damage_share, 0.0, 5.0),
            ("brace_stamina", self.brace_stamina, 0.0, 100.0),
            ("brace_guard_share", self.brace_guard_share, 0.0, 1.0),
            ("lane_stamina", self.lane_stamina, 0.0, 100.0),
            ("lane_distance", self.lane_distance, 0.0, 20.0),
            ("lane_reach", self.lane_reach, 0.0, 10.0),
            ("lane_arc_deg", self.lane_arc_deg, 0.0, 360.0),
            ("personal_stamina", self.personal_stamina, 0.0, 100.0),
        ];
        for (name, value, min, max) in measures {
            if !(min..=max).contains(&value) {
                return Err(format!(
                    "verb tuning: {name} is {value}, but must be from {min} to {max}"
                ));
            }
        }
        if self.dash_steps == 0 {
            return Err("verb tuning: dash_steps is 0, but must be at least 1".to_owned());
        }
        Ok(())
    }

    /// What one verb costs and how long before it may fire again.
    pub(crate) fn price(&self, verb: crate::company::Verb) -> (f32, u16) {
        use crate::company::Verb;
        match verb {
            Verb::DashStrike { .. } => (self.dash_stamina, self.dash_cooldown_steps),
            Verb::BracePulse => (self.brace_stamina, self.brace_cooldown_steps),
            Verb::LaneShove { .. } => (self.lane_stamina, self.lane_cooldown_steps),
            Verb::PersonalShot { .. } => (self.personal_stamina, self.personal_cooldown_steps),
        }
    }
}

/// Why a verb did not fire. A refusal spends nothing: no stamina, no
/// cooldown, no partial move, so pressing early is a lost press and
/// never a half-committed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerbRefusal {
    /// The kit does not carry this primitive: no heavy blade, no
    /// arrow-stopping guard, no bow. A property, never a class name.
    WrongKit,
    /// Still cooling down; `left` steps until it may fire.
    OnCooldown { left: u16 },
    /// Stamina short of the row. Reported as `Event::TooTired` too,
    /// the tell every other action gives.
    Tired,
    /// Mid-swing, staggered, pinned, down: not free to start a verb.
    Busy,
    /// A direction of no length, or not a number.
    BadDirection,
    /// The named target is a friend, the fallen, or no one.
    BadTarget,
    /// No arrows, or still in the refire after the last shot: the
    /// same draw and ammo rules AI archers use.
    NoShot,
}

/// One fighter's verb bookkeeping: cooldowns, a dash under way, a
/// brace window, a tracked target. Caller-owned, one per fighter at
/// their id, until the world wiring lands and hashes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VerbState {
    pub(crate) dash_cooldown_left: u16,
    pub(crate) brace_cooldown_left: u16,
    pub(crate) lane_cooldown_left: u16,
    pub(crate) personal_cooldown_left: u16,
    pub(crate) brace_left: u16,
    pub(crate) dash: Option<Dash>,
    pub(crate) personal: Option<Personal>,
}

/// A dash under way: direction, step distance, steps left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dash {
    pub dir: Vec2,
    pub step_distance: f32,
    pub left: u16,
}

/// The target a personal shot is tracking through its draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Personal {
    pub target: crate::fighter::FighterId,
    pub arcing: bool,
}

impl VerbState {
    /// Steps before `verb` may fire again; 0 is ready.
    pub fn cooldown_left(&self, verb: crate::company::Verb) -> u16 {
        use crate::company::Verb;
        match verb {
            Verb::DashStrike { .. } => self.dash_cooldown_left,
            Verb::BracePulse => self.brace_cooldown_left,
            Verb::LaneShove { .. } => self.lane_cooldown_left,
            Verb::PersonalShot { .. } => self.personal_cooldown_left,
        }
    }

    pub(crate) fn start_cooldown(&mut self, verb: crate::company::Verb, steps: u16) {
        use crate::company::Verb;
        match verb {
            Verb::DashStrike { .. } => self.dash_cooldown_left = steps,
            Verb::BracePulse => self.brace_cooldown_left = steps,
            Verb::LaneShove { .. } => self.lane_cooldown_left = steps,
            Verb::PersonalShot { .. } => self.personal_cooldown_left = steps,
        }
    }

    /// Hashes every field that changes what can happen next.
    pub(crate) fn hash_state(&self, hasher: &mut std::collections::hash_map::DefaultHasher) {
        use std::hash::Hash;
        (
            self.dash_cooldown_left,
            self.brace_cooldown_left,
            self.lane_cooldown_left,
            self.personal_cooldown_left,
            self.brace_left,
        )
            .hash(hasher);
        if let Some(dash) = self.dash {
            (dash.dir.x.to_bits(), dash.dir.y.to_bits()).hash(hasher);
            (dash.step_distance.to_bits(), dash.left).hash(hasher);
        }
        if let Some(personal) = self.personal {
            (personal.target, personal.arcing).hash(hasher);
        }
    }

    /// Whether a brace window is open on this fighter.
    pub fn braced(&self) -> bool {
        self.brace_left > 0
    }

    /// One step of bookkeeping: cooldowns and the brace window count
    /// down, so a verb is ready exactly its cooldown steps later.
    pub(crate) fn tick(&mut self) {
        self.dash_cooldown_left = self.dash_cooldown_left.saturating_sub(1);
        self.brace_cooldown_left = self.brace_cooldown_left.saturating_sub(1);
        self.lane_cooldown_left = self.lane_cooldown_left.saturating_sub(1);
        self.personal_cooldown_left = self.personal_cooldown_left.saturating_sub(1);
        self.brace_left = self.brace_left.saturating_sub(1);
    }
}

/// Verb states and rows together, as resolution reads them.
#[derive(Clone, Copy, Debug)]
pub struct VerbBook<'a> {
    pub states: &'a [VerbState],
    pub rows: &'a VerbTuning,
}

impl VerbBook<'_> {
    /// Whether fighter `at` is guarding inside an open brace window.
    pub(crate) fn braced(&self, fighters: &[Fighter], at: usize) -> bool {
        fighters
            .get(at)
            .is_some_and(|f| f.stance == Stance::Guarding)
            && self.states.get(at).is_some_and(VerbState::braced)
    }
}

/// Pays a verb's stamina: exact, all or nothing.
pub(crate) fn pay_verb(f: &mut Fighter, stamina: f32) -> Result<(), VerbRefusal> {
    if f.stamina < stamina {
        return Err(VerbRefusal::Tired);
    }
    f.stamina -= stamina;
    if stamina > 0.0 {
        f.since_stamina_use = 0;
    }
    Ok(())
}

/// Starts one verb for one fighter, or refuses it spending nothing.
/// What a command carrying a `Verb` resolves to, player or AI alike
/// (invariant 3): the kit gate is a property, never a class name.
/// `states` is one `VerbState` per fighter at their id. Step order is
/// `advance_verbs`, then new verbs, then movement and blows, so a
/// cooldown of N steps means ready again exactly N steps later.
pub fn apply_verb(
    fighters: &mut [Fighter],
    states: &mut [VerbState],
    who: FighterId,
    verb: Verb,
    tuning: &Tuning,
    verbs: &VerbTuning,
    events: &mut Vec<Event>,
) -> Result<(), VerbRefusal> {
    let at = usize::try_from(who.0).map_err(|_| VerbRefusal::Busy)?;
    let f = fighters.get(at).ok_or(VerbRefusal::Busy)?;
    let kit = troop(f.troop);
    let carries = match verb {
        Verb::DashStrike { .. } => kit.has_heavy,
        Verb::BracePulse | Verb::LaneShove { .. } => kit.guard_stops_arrows,
        Verb::PersonalShot { .. } => kit.has_bow,
    };
    if !carries {
        return Err(VerbRefusal::WrongKit);
    }
    let state = states.get(at).copied().ok_or(VerbRefusal::Busy)?;
    // Re-aiming a personal shot already being drawn is the same shot,
    // not a new one: no second cooldown, no second price.
    let reaim = matches!(verb, Verb::PersonalShot { .. })
        && matches!(f.stance, Stance::Drawing { .. })
        && state.personal.is_some();
    if !reaim && state.cooldown_left(verb) > 0 {
        return Err(VerbRefusal::OnCooldown {
            left: state.cooldown_left(verb),
        });
    }
    let free = match verb {
        Verb::PersonalShot { .. } => matches!(
            f.stance,
            Stance::Ready | Stance::Guarding | Stance::Drawing { .. }
        ),
        Verb::DashStrike { .. } | Verb::BracePulse | Verb::LaneShove { .. } => {
            matches!(f.stance, Stance::Ready | Stance::Guarding)
        }
    };
    if !free || f.pinned_left > 0 {
        return Err(VerbRefusal::Busy);
    }
    let dir = match verb {
        Verb::DashStrike { dir } | Verb::LaneShove { dir } => {
            Some(dir.try_normalize().ok_or(VerbRefusal::BadDirection)?)
        }
        Verb::BracePulse | Verb::PersonalShot { .. } => None,
    };
    if let Verb::PersonalShot { target, .. } = verb {
        if let Some(target) = target {
            let named = fighters
                .iter()
                .find(|t| t.id == target)
                .filter(|t| t.side != f.side && t.stance != Stance::Down);
            if named.is_none() {
                return Err(VerbRefusal::BadTarget);
            }
        }
        if !reaim && (f.arrows_left == 0 || f.shot_left > 0) {
            return Err(VerbRefusal::NoShot);
        }
    }
    // Every refusal is behind us; only now is breath spent, exact.
    let (stamina, cooldown) = verbs.price(verb);
    if !reaim {
        let f = &mut fighters[at];
        if let Err(refused) = pay_verb(f, stamina) {
            events.push(Event::TooTired { who });
            return Err(refused);
        }
        states[at].start_cooldown(verb, cooldown);
    }
    match verb {
        Verb::DashStrike { .. } => {
            let dir = dir.unwrap_or(Vec2::X);
            let f = &mut fighters[at];
            if f.stance == Stance::Guarding {
                lower_guard(f, tuning);
            }
            f.facing = dir;
            f.remembered = None;
            // Committed for the dash's steps: no walk adds to it, and
            // a stagger in the meantime is the dash interrupted.
            f.stance = Stance::Recovery {
                left: verbs.dash_steps,
            };
            let distance = verbs.dash_distance * f.stats.walk_speed / tuning.walk_speed.max(0.1);
            states[at].dash = Some(Dash {
                dir,
                step_distance: distance / f32::from(verbs.dash_steps.max(1)),
                left: verbs.dash_steps,
            });
        }
        Verb::BracePulse => {
            let f = &mut fighters[at];
            f.stance = Stance::Guarding;
            f.guard_age = 0;
            f.guard_was_held = true;
            states[at].brace_left = verbs.brace_window_steps;
        }
        Verb::LaneShove { .. } => {
            let dir = dir.unwrap_or(Vec2::X);
            lane_shove(fighters, states, at, dir, tuning, verbs, events);
        }
        Verb::PersonalShot { target, arcing } => {
            personal_shot(fighters, states, at, target, arcing);
        }
    }
    Ok(())
}

/// The lane-shove: everyone enemy in the lane, nearest first, pinned
/// and displaced by the row unless shove resistance or a brace says
/// no. A whiff still commits the shover; the price is already paid.
pub(crate) fn lane_shove(
    fighters: &mut [Fighter],
    states: &mut [VerbState],
    at: usize,
    dir: Vec2,
    tuning: &Tuning,
    verbs: &VerbTuning,
    events: &mut Vec<Event>,
) {
    let (pos, side, who) = {
        let f = &fighters[at];
        (f.pos, f.side, f.id)
    };
    let reach = verbs.lane_reach + tuning.body_radius;
    let mut targets: Vec<(f32, usize)> = fighters
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.side != side
                && t.stance != Stance::Down
                && pos.distance(t.pos) <= reach
                && crate::combat::within_arc(pos, dir, t.pos, verbs.lane_arc_deg)
        })
        .map(|(i, t)| (pos.distance(t.pos), i))
        .collect();
    targets.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    targets.truncate(usize::from(verbs.lane_max_targets));
    for (_, i) in targets {
        let target = &fighters[i];
        let braced =
            target.stance == Stance::Guarding && states.get(i).is_some_and(VerbState::braced);
        let resisted =
            braced || tuning.pin_steps == 0 || target.pinned_left > 0 || target.pin_immune_left > 0;
        let target_id = target.id;
        if resisted {
            events.push(Event::ShoveResisted {
                who: target_id,
                by: who,
            });
            continue;
        }
        let target = &mut fighters[i];
        target.pinned_left = tuning.pin_steps;
        lane_knock(target, dir, verbs.lane_distance, tuning);
        if matches!(target.stance, Stance::Dodging { .. }) {
            target.stance = Stance::Ready;
        }
        target.remembered = target.remembered.filter(|r| r.press != Press::Dodge);
        events.push(Event::Pinned {
            who: target_id,
            by: who,
        });
    }
    let f = &mut fighters[at];
    if f.stance == Stance::Guarding {
        crate::combat::lower_guard(f, tuning);
    }
    f.facing = dir;
    f.remembered = None;
    f.stance = if verbs.lane_recovery_steps == 0 {
        Stance::Ready
    } else {
        Stance::Recovery {
            left: verbs.lane_recovery_steps,
        }
    };
}

/// Where a personal shot points: facing flat, aim offset arcing.
pub(crate) fn personal_aim(from: Vec2, target: Vec2) -> (Vec2, Vec2) {
    let offset = target - from;
    (offset.try_normalize().unwrap_or(Vec2::X), offset)
}
