//! Breath: what blocking costs, what moving fast denies, and how a
//! tired fighter leaves. The M5 ground rules live here so combat and
//! the AI share one reading of them.

use glam::Vec2;

use crate::combat::{Event, lower_guard, max_guard};
use crate::command::Command;
use crate::fighter::{Fighter, Stance};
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
pub(crate) fn regenerate(fighters: &mut [Fighter], tuning: &Tuning, events: &mut Vec<Event>) {
    let seconds = 1.0 / f32::from(STEPS_PER_SECOND);
    for f in fighters {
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
            let gain = tuning.guard_regen * guard_rate * seconds;
            f.guard = (f.guard + gain).min(max_guard(f, tuning));
        }
        if stamina_rate > 0.0 && f.since_stamina_use >= tuning.stamina_regen_delay {
            let gain = tuning.stamina_regen * stamina_rate * seconds;
            f.stamina = (f.stamina + gain).min(f.stats.max_stamina);
        }
        f.since_guard_hit = f.since_guard_hit.saturating_add(1);
        f.since_stamina_use = f.since_stamina_use.saturating_add(1);
    }
}
