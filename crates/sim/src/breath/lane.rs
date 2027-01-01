//! Lane-shove and personal-shot aim, split from `breath.rs` for
//! the code-size cap. Move-only.

use super::*;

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
        let resisted = braced
            || wall_faces(target, pos)
            || tuning.pin_steps == 0
            || target.pinned_left > 0
            || target.pin_immune_left > 0;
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
        knock_back(target, dir, verbs.lane_distance, tuning);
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
