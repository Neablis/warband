//! Routed movement: shared destination fields for every walk that
//! is not dressing at a slot.

use glam::Vec2;

use super::{Purpose, blocked_between, correction_mv, spacing_on, within_leash};
use crate::bodies::Grid;
use crate::command::Command;
use crate::fighter::Fighter;
use crate::pathing::{self, FlowField};
use crate::troops::troop;
use crate::world::World;

/// The way toward a destination that is not the dressed slot — an
/// enemy being chased, a fallback home, a scavenged arrow: straight
/// where the straight way crosses no blocking ground, otherwise
/// down the shared destination field (the squad's advance field,
/// else any standing field for that destination), so the chase
/// routes over the bridge instead of sliding along the bank.
/// Direct seeking is never blended in while blocked: that blend
/// is what pressed soldiers into banks. Flat ground is straight.
pub fn route_toward(world: &World, own: &Fighter, dest: Vec2) -> Vec2 {
    let straight = (dest - own.pos).normalize_or_zero();
    let Some(terrain) = &world.terrain else {
        return straight;
    };
    let rows = &world.tuning.terrain;
    if !pathing::segment_blocked(terrain, rows, own.pos, dest) {
        return straight;
    }
    if let Some(field) = world.cached_field(dest) {
        return field.direction(terrain, rows, own.pos, dest);
    }
    if let Some(squad_id) = world.squad_of(own.id)
        && let Some(field) = world.advance_field(squad_id)
    {
        return field.direction(terrain, rows, own.pos, dest);
    }
    // No standing field answers (terrain swapped under a live
    // battle, a destination nobody refreshed): route on the spot.
    // Rarer than the shared path and never wrong.
    FlowField::build(terrain, rows, dest).direction(terrain, rows, own.pos, dest)
}

/// The way back to a dressed slot across blocking ground: the
/// squad's shared anchor field, never the advance field — that
/// drains to the enemy, and a fallback routed by it walks into
/// the fight it is giving ground from. A standing field for the
/// slot itself, then a field built on the spot, are the fallbacks
/// where the squad field does not answer.
pub fn route_to_slot(world: &World, own: &Fighter, slot: Vec2) -> Vec2 {
    let straight = (slot - own.pos).normalize_or_zero();
    let Some(terrain) = &world.terrain else {
        return straight;
    };
    let rows = &world.tuning.terrain;
    if !pathing::segment_blocked(terrain, rows, own.pos, slot) {
        return straight;
    }
    if !own.routed
        && own.stance != crate::fighter::Stance::Down
        && let Some(squad_id) = world.squad_of(own.id)
        && let Some(squad) = world.squad(squad_id)
        && squad.members.contains(&own.id)
        && let Some(field) = world.flow_field(squad_id)
        && field.answers_for(terrain, rows, squad.anchor.pos)
    {
        return field.direction(terrain, rows, own.pos, slot);
    }
    if let Some(field) = world.cached_field(slot) {
        return field.direction(terrain, rows, own.pos, slot);
    }
    FlowField::build(terrain, rows, slot).direction(terrain, rows, own.pos, slot)
}

/// Whether a passable route from `own` to `dest` exists: the
/// connected-component check. A sealed target is not chased into
/// a bank; the soldier holds or retargets instead.
pub fn route_reachable(world: &World, own: &Fighter, dest: Vec2) -> bool {
    let Some(terrain) = &world.terrain else {
        return true;
    };
    if !blocked_between(world, own.pos, dest) {
        return true;
    }
    if let Some(field) = world.cached_field(dest) {
        return field.reachable(terrain, own.pos);
    }
    if let Some(squad_id) = world.squad_of(own.id)
        && let Some(field) = world.advance_field(squad_id)
    {
        return field.reachable(terrain, own.pos);
    }
    FlowField::build(terrain, &world.tuning.terrain, dest).reachable(terrain, own.pos)
}

/// The command where an advancing soldier's target is sealed off
/// by blocking ground with no route: dress at the slot and face
/// the threat instead of sliding along the bank. `None` where a
/// route exists and the chase goes on.
pub fn sealed_hold(world: &World, own: &Fighter, slot: Vec2, enemy_pos: Vec2) -> Option<Command> {
    if route_reachable(world, own, enemy_pos) {
        return None;
    }
    Some(Command {
        face: enemy_pos - own.pos,
        mv: correction_mv(world, own, slot),
        guard: troop(own.troop).guard_stops_arrows,
        ..Command::default()
    })
}

/// A shield's walk by purpose, routed: hold closes inside the
/// leash, advance routes to the enemy centroid over crossings,
/// fall back routes to the slot. Spacing rides on top.
pub fn shield_mv(
    world: &World,
    own: &Fighter,
    purpose: Purpose,
    slot: Vec2,
    toward: (Vec2, Vec2, Vec2),
    grid: Option<&Grid>,
) -> Vec2 {
    let (enemy_pos, enemy_centroid, front) = toward;
    let way = match purpose {
        Purpose::Hold if within_leash(world, own, slot, enemy_pos) => {
            route_toward(world, own, enemy_pos)
        }
        Purpose::Hold => return correction_mv(world, own, slot),
        Purpose::Advance | Purpose::Charge => route_toward(world, own, enemy_centroid),
        Purpose::FallBack => {
            if blocked_between(world, own.pos, slot) {
                route_to_slot(world, own, slot)
            } else {
                -front
            }
        }
    };
    way + spacing_on(world, own, grid) * 0.5
}

/// Giving ground: toward the slot routed around blocking ground
/// where the straight way home is barred, else straight away.
pub fn fallback_mv(world: &World, own: &Fighter, slot: Vec2, enemy_pos: Vec2) -> Vec2 {
    if blocked_between(world, own.pos, slot) {
        route_to_slot(world, own, slot)
    } else {
        -(enemy_pos - own.pos).normalize_or_zero()
    }
}
