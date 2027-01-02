//! Shoves that pin, heavies that drive back, and who stands firm.

use super::{Blow, Force};
use crate::bodies::{knock_back, wall_faces};
use crate::breath::VerbBook;
use crate::combat::Event;
use crate::fighter::{AttackKind, Fighter, Press, Stance};
use crate::tuning::Tuning;

/// Pins and knocks back one target for the first shove to reach them, and
/// drives them back for the first pushing heavy. Comes after the damage, so
/// that no one is moved who the blows felled.
pub(super) fn apply_pins(
    fighters: &mut [Fighter],
    book: VerbBook<'_>,
    blows: &[Blow],
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    for blow in blows {
        let Some((by, from, ahead, troop, longer)) = fighters
            .get(blow.by)
            .map(|f| (f.id, f.pos, f.facing, f.troop, f.effects.swing_pin()))
        else {
            continue;
        };
        let braced = book.braced(fighters, blow.on);
        let Some(target) = fighters.get_mut(blow.on) else {
            continue;
        };
        let who = target.id;
        if target.stance == Stance::Down {
            continue;
        }
        // Straight away from whoever struck.
        let away = (target.pos - from).try_normalize().unwrap_or(ahead);
        let firm = wall_faces(target, from);
        if !matches!(blow.force, Force::Shove) {
            let push = match blow.kind {
                AttackKind::Heavy => tuning.class(troop).weapon.heavy_push,
                AttackKind::Quick | AttackKind::Shove | AttackKind::Arrow => 0.0,
            };
            // One push at a time, or several spears would throw a man clear.
            if push > 0.0 && !firm && target.knock_left == 0 {
                knock_back(target, away, push, tuning);
            }
            continue;
        }
        if tuning.pin_steps == 0 {
            continue;
        }
        let unmoved = braced || firm || target.live.no_shove;
        if unmoved || target.pinned_left > 0 || target.pin_immune_left > 0 {
            events.push(Event::ShoveResisted { who, by });
            continue;
        }
        target.pinned_left = longer.unwrap_or(tuning.pin_steps);
        let steps = tuning.knock_steps();
        target.knock = away * (tuning.knockback_distance / f32::from(steps));
        target.knock_left = steps;
        // A dodge under way stops.
        if matches!(target.stance, Stance::Dodging { .. }) {
            target.stance = Stance::Ready;
        }
        target.remembered = target.remembered.filter(|r| r.press != Press::Dodge);
        events.push(Event::Pinned { who, by });
    }
}

/// Moves every pin, and the rest that follows it, on by a step.
pub(crate) fn advance_pins(fighters: &mut [Fighter], tuning: &Tuning) {
    for f in fighters {
        if f.pinned_left > 0 {
            f.pinned_left -= 1;
            if f.pinned_left == 0 {
                f.pin_immune_left = tuning.pin_immune_steps;
            }
        } else {
            f.pin_immune_left = f.pin_immune_left.saturating_sub(1);
        }
    }
}
