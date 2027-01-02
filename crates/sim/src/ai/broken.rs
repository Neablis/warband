//! Broken nerve, decided battles and stale targets (PR64 fix part
//! B, split from `ai.rs` for the code-size cap): the commands that
//! override an order, and the validity check that breaks the think
//! cadence. Same ownership as `ai.rs`.

use super::*;
use crate::fighter::Side;

/// A swing under way: a press remembered, a stance mid-blow, or a
/// dash travelling to its strike (the stance reads Ready through
/// the dash, so without this the place frees mid-dash and a third
/// attacker joins a pinned champion).
pub(super) fn swinging(world: &World, own: &Fighter) -> bool {
    own.remembered.is_some()
        || world.dashing(own.id)
        || matches!(
            own.stance,
            Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. }
        )
}

/// Nerve broken: squad orders, target policy and the anchor are all
/// ignored until the rally conditions in `line.rs` are met. Run for
/// home ground; at home with an enemy still close, keep running
/// from him. No fighting on the way, and facing the run, not the
/// enemy: a rout at backward pace is a chase that never ends. A
/// draw in progress is let down (guard cancels it), never loosed
/// on the run. `None` when this soldier is not routed.
pub(super) fn routed_command(
    world: &World,
    own: &Fighter,
    mind: &mut Mind,
    places: &mut [u8],
) -> Option<Command> {
    if !own.routed || own.stands {
        return None;
    }
    mind.target = None;
    mind.intent = Intent::HangBack;
    release_place(world, own, mind, places);
    let home = own.home - own.pos;
    let nearest_enemy = world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && !f.is_down())
        .min_by(|a, b| own.pos.distance(a.pos).total_cmp(&own.pos.distance(b.pos)));
    let mv = if world.winner().is_some_and(|side| side != own.side) {
        off_the_field(own, nearest_enemy)
    } else if home.length() > 1.0 {
        home.normalize_or_zero()
    } else if let Some(enemy) = nearest_enemy
        && own.pos.distance(enemy.pos) < world.tuning.nerve.rally_enemy_clear_metres
    {
        (own.pos - enemy.pos).normalize_or_zero()
    } else {
        Vec2::ZERO
    };
    Some(Command {
        face: if mv == Vec2::ZERO { own.facing } else { mv },
        mv,
        guard: matches!(own.stance, Stance::Drawing { .. }),
        ..Command::default()
    })
}

/// Metres from an enemy within which the beaten veer away from him.
const SHY_OF: f32 = 8.0;

/// The way out for a beaten soldier: toward his own side's edge, and
/// around any victor close by. Home is no refuge once the battle is lost.
fn off_the_field(own: &Fighter, nearest_enemy: Option<&Fighter>) -> Vec2 {
    let edge = match own.side {
        Side::Blue => Vec2::NEG_X,
        Side::Red => Vec2::X,
    };
    let away = nearest_enemy
        .map(|enemy| own.pos - enemy.pos)
        .filter(|gap| gap.length() < SHY_OF)
        .map_or(Vec2::ZERO, Vec2::normalize_or_zero);
    (edge + away).try_normalize().unwrap_or(edge)
}

/// The battle is decided — rout, objective or one side down. The
/// sandbox keeps stepping past `is_over`, and nobody keeps firing
/// into a beaten side or at empty ground: dress at the slot, let
/// any draw down, loose nothing. `None` while the battle stands.
pub(super) fn decided_command(
    world: &World,
    own: &Fighter,
    mind: &mut Mind,
    places: &mut [u8],
) -> Option<Command> {
    if !world.is_over() {
        return None;
    }
    mind.target = None;
    mind.intent = Intent::HangBack;
    release_place(world, own, mind, places);
    let slot = execution::dressed_slot(world, own);
    Some(Command {
        face: slot - own.pos,
        mv: execution::correction_mv(world, own, slot),
        guard: matches!(own.stance, Stance::Drawing { .. }),
        ..Command::default()
    })
}

/// Local target choice within policy on the think cadence, bow or
/// no bow; a target fallen or routed breaks it. The nearest scan is
/// O(everyone) and its answer is only used on a rethink, a validity
/// re-pick, or as fallback when the kept target is gone, so a
/// fighter between thinks with a living, unrouted target skips it.
/// A bow looks for another man at once when it loses its shot, or
/// has none mid-draw: waiting there lets the draw down, and bows
/// that did fought clearly worse. With no shot to lose it keeps to
/// the cadence, where asking after every enemy on every step was
/// most of a big battle's cost.
/// Returns the nearest (when scanned), whether validity broke
/// cadence, and rethink.
pub(super) fn nearest_if_needed(
    world: &World,
    own: &Fighter,
    mind: &mut Mind,
    places: &[u8],
    purpose: Purpose,
    delay: u16,
) -> (Option<Enemy>, bool, bool) {
    let spread = world.tick.wrapping_add(mind.think_phase);
    let think_due = !mind.has_thought || spread.is_multiple_of(u32::from(THINK_EVERY));
    let kept_target_ok = mind.target.is_some_and(|id| {
        world
            .fighters
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .is_some_and(|f| {
                f.id == id && !f.is_down() && (!f.routed || purpose == Purpose::Charge)
            })
    });
    let has_shot = mind
        .target
        .and_then(|id| world.fighter(id))
        .is_some_and(|f| {
            execution::bow_target_shootable(world, own, f, purpose == Purpose::Charge)
        });
    let lost = !has_shot && (mind.had_shot || matches!(own.stance, Stance::Drawing { .. }));
    mind.had_shot = has_shot;
    let need = think_due || !kept_target_ok || lost;
    let nearest = need
        .then(|| {
            nearest_enemy(
                world,
                own,
                delay,
                places,
                mind.engaging,
                purpose == Purpose::Charge,
            )
        })
        .flatten();
    let validity = need && validity_pick(world, own, mind, purpose, nearest.as_ref());
    (nearest, validity, validity || think_due)
}

/// Whether the target has to be chosen afresh for validity: the held
/// one has fallen or routed (without a charge), or, for a bow, is no
/// longer shootable while a shootable enemy stands. A first pick is
/// checked too: the nearest man behind a friend's lane, or past bow
/// range, does not become the target while a shootable enemy stands.
/// Validity is not indiscipline, so the caller lets no off-policy
/// swap win against it.
pub(super) fn validity_pick(
    world: &World,
    own: &Fighter,
    mind: &Mind,
    purpose: Purpose,
    nearest: Option<&Enemy>,
) -> bool {
    let chase_routed = purpose == Purpose::Charge;
    let shootable_alternative = |except: Option<FighterId>| {
        troop(own.troop).has_bow
            && world.fighters.iter().any(|f| {
                Some(f.id) != except
                    && f.side != own.side
                    && !f.is_down()
                    && (chase_routed || !f.routed)
                    && execution::bow_target_shootable(world, own, f, chase_routed)
            })
    };
    // Whether anyone at all can be shot, where the held target has
    // already settled it: asking every enemy is dear, so once is enough.
    let mut anyone = None;
    if let Some(id) = mind.target {
        let Some(target) = world.fighter(id) else {
            return true;
        };
        if target.is_down() || (target.routed && !chase_routed) {
            return true;
        }
        if troop(own.troop).has_bow {
            let held = execution::bow_target_shootable(world, own, target, chase_routed);
            if !held && shootable_alternative(Some(id)) {
                return true;
            }
            // Either the held one, or neither that one nor any other.
            anyone = Some(held);
        }
    }
    nearest.is_some_and(|enemy| {
        world.fighter(enemy.id).is_some_and(|target| {
            !execution::bow_target_shootable(world, own, target, chase_routed)
        })
    }) && anyone.unwrap_or_else(|| shootable_alternative(None))
}

/// The nearest enemy this soldier would go at, stickiness and
/// feared places accounted; routed enemies only under a charge.
pub(super) fn nearest_enemy(
    world: &World,
    own: &Fighter,
    delay: u16,
    places: &[u8],
    engaging: Option<FighterId>,
    chase_routed: bool,
) -> Option<Enemy> {
    let margin = world.tuning.target_stickiness;
    let taken = |who: FighterId| {
        let at = usize::try_from(who.0).ok();
        at.and_then(|i| places.get(i)).copied().unwrap_or(0)
    };
    // Each with whether it is full: a feared one with no place left for `own`.
    // Only how far off everyone is, until the one wanted is known.
    let mut nearest: Option<(bool, f32, &Fighter)> = None;
    let mut kept: Option<(bool, f32, &Fighter)> = None;
    for f in world.fighters.iter().filter(|f| f.side != own.side) {
        // Fleeing ends the chase and the shooting, even when
        // everyone left is fleeing: only a charge pursues a rout.
        if f.routed && !chase_routed {
            continue;
        }
        let Some(pos) = seen_at(world, f, delay) else {
            continue;
        };
        let distance = own.pos.distance(pos);
        // The cheap tests first: almost no one is taken, and `feared` is not free.
        let full = margin > 0.0
            && taken(f.id) >= PLACES
            && engaging != Some(f.id)
            && feared(own, f.stats.worth);
        if own.target == Some(f.id) {
            kept = Some((full, distance, f));
        }
        // The first of equals, so the lowest id.
        if nearest.is_none_or(|(was_full, was, _)| {
            full.cmp(&was_full).then(distance.total_cmp(&was)).is_lt()
        }) {
            nearest = Some((full, distance, f));
        }
    }
    let (full, distance, nearest) = nearest?;
    let wanted = match kept {
        Some((kept_full, kept_distance, kept))
            if margin > 0.0 && kept_full == full && kept_distance <= distance + margin =>
        {
            kept
        }
        _ => nearest,
    };
    seen_enemy(world, own, wanted, delay)
}
