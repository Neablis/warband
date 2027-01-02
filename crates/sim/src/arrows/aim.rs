//! How well an arrow is aimed: every sum, for the loose, the preview and the
//! computer's archers alike. A held draw steadies, and `drawn` is the clock.

use glam::Vec2;

use crate::attributes::straight;
use crate::execution;
use crate::fighter::{Fighter, Stance};
use crate::maths;
use crate::troops::Bow;
use crate::tuning::AimTuning;
use crate::world::World;

/// Steps to a full aim: never less than the soldier's own draw.
pub fn steps(t: &AimTuning, skill_draw_steps: u16, dex: i16, own_draw_steps: u16) -> u16 {
    // `as` saturates, and a whole number of steps is meant.
    let aimed = (t.draws_to_aim * f32::from(skill_draw_steps) / straight(dex, t.per_dex).max(0.01))
        .round() as u16;
    aimed.max(own_draw_steps)
}

/// The share of the way from fully aimed to unaimed: it tightens fast at first.
fn left(drawn: u16, aim_steps: u16) -> f32 {
    let aim = (f32::from(drawn) / f32::from(aim_steps.max(1))).min(1.0);
    (1.0 - aim) * (1.0 - aim)
}

fn pressed(world: &World, f: &Fighter) -> bool {
    let reach = world.tuning.archery.aim.pressure_metres;
    world
        .fighters
        .iter()
        .any(|e| e.side != f.side && e.stance != Stance::Down && e.pos.distance(f.pos) < reach)
}

fn tired(f: &Fighter) -> bool {
    f.stamina <= 1.0
}

/// The whole width of a flat shot's cone, in radians, after `drawn` steps.
pub fn cone(world: &World, f: &Fighter, drawn: u16) -> f32 {
    let t = &world.tuning.archery.aim;
    let full = t.full_cone * f.stats.flat_spread_mult;
    let mut degrees = full + (t.wide_cone - full) * left(drawn, f.stats.aim_steps);
    if pressed(world, f) {
        degrees += t.pressure_cone;
    }
    if tired(f) {
        degrees += t.tired_cone;
    }
    degrees.min(t.max_cone).to_radians()
}

/// The radius of an arc's circle after `drawn` steps, aimed `distance` away.
pub fn circle(world: &World, f: &Fighter, bow: &Bow, drawn: u16, distance: f32) -> f32 {
    let t = &world.tuning.archery.aim;
    let shot = if f.order_buff {
        world.tuning.orders.archer_volley_scatter_mult
    } else {
        world.tuning.archery.arc_scatter_mult
    };
    let full = bow.scatter_at_30 * f.stats.arc_scatter_mult * shot;
    let mut radius =
        (full + (t.wide_circle - full) * left(drawn, f.stats.aim_steps)) * distance / 30.0;
    if pressed(world, f) {
        radius *= t.pressure_circle;
    }
    if tired(f) {
        radius *= t.tired_circle;
    }
    radius
}

/// The room `f` is made to leave round a friend: none for the soldier a
/// person is holding.
fn friend_gap(world: &World, f: &Fighter) -> f32 {
    if world.possessed == Some(f.id) {
        0.0
    } else {
        world.tuning.archery.aim.friend_gap
    }
}

/// Whether a friend at `at` is in the way of `f`'s flat shot at `to` with this
/// cone (radians): the lane opens with distance.
pub fn lane(world: &World, f: &Fighter, to: Vec2, at: Vec2, cone: f32) -> bool {
    let from = f.pos;
    let along = (at - from).dot((to - from).normalize_or_zero()).max(0.0);
    let half = cone / 2.0;
    let spread = world.tuning.body_radius + along * maths::sin(half) / maths::cos(half);
    execution::in_lane_width(
        from,
        to,
        at,
        spread.max(world.tuning.archery.lane_width_metres) + friend_gap(world, f),
    )
}

/// How near an arc's target a friend is in danger from `f`'s circle of this
/// radius, counting how near a landing arrow hits.
pub fn arc_risk(world: &World, f: &Fighter, radius: f32) -> f32 {
    world.tuning.archery.friend_risk_scatter_share * radius
        + world.tuning.body_radius
        + 0.35
        + friend_gap(world, f)
}

/// The steps a computer archer draws before loosing at a target `distance`
/// away: her tree's hold on the aim time, and for an arc no less than the
/// ring takes to get there.
pub(crate) fn loose_steps(
    f: &Fighter,
    bow: &Bow,
    arcing: bool,
    distance: f32,
    arc_max_range: f32,
) -> u16 {
    let hold = f.stats.archer.hold;
    let held = u32::from(f.stats.aim_steps) * u32::from(hold.times) / u32::from(hold.over.max(1))
        + u32::from(hold.plus);
    let want = u16::try_from(held).unwrap_or(u16::MAX);
    if arcing {
        want.max(super::arc_sweep_steps_to(
            bow,
            f.stats.arc_sweep_steps,
            distance,
            arc_max_range,
        ))
    } else {
        want
    }
}
