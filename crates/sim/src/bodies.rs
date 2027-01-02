//! Walking, turning, dashing, shoving lanes open, and keeping bodies
//! out of each other.

use std::f32::consts::PI;

use glam::Vec2;

use crate::breath::{Personal, VerbState, VerbTuning, personal_aim};
use crate::combat::{self, Caught, Event};
use crate::command::{self, Command};
use crate::fighter::{AttackKind, Fighter, FighterId, Stance};
use crate::maths;
use crate::pathing;
use crate::terrain::Terrain;
use crate::troops::troop;
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

mod grid;
mod separate;
mod wall;

pub use grid::Grid;

/// Lists that moving and shoving fill afresh each step, kept so that they are
/// allocated once a fight rather than once a step.
#[derive(Default)]
pub(crate) struct Buffers {
    grid: Grid,
    found: Vec<(FighterId, Vec2)>,
    neighbours: separate::Neighbours,
    pushes: Vec<Vec2>,
    walls: wall::Walls,
    /// Those a knock carried on the last step, in list order.
    pub(crate) knocked: Vec<FighterId>,
}

/// Turns and walks everyone by one step, and notes those a knock carried.
pub(crate) fn move_fighters(
    fighters: &mut [Fighter],
    commands: &[Command],
    tuning: &Tuning,
    terrain: Option<&Terrain>,
    knocked: &mut Vec<FighterId>,
) {
    knocked.clear();
    let seconds = 1.0 / f32::from(STEPS_PER_SECOND);
    for f in fighters {
        let max_turn = f.stats.turn_rate_deg.to_radians() * seconds;
        let command = command::of(commands, f.id);
        let pinned = f.pinned_left > 0;
        match f.stance {
            _ if pinned => {}
            Stance::Ready
            | Stance::Guarding
            | Stance::WindUp { .. }
            | Stance::Recovery { .. }
            | Stance::Drawing { .. }
            | Stance::Dodging { .. } => f.facing = turn(f.facing, command.face, max_turn),
            // A swing is committed, and the knocked cannot act.
            Stance::Active { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => {}
        }
        let mv = if command.mv.is_finite() {
            command.mv.clamp_length_max(1.0)
        } else {
            Vec2::ZERO
        };
        // The derived sheet carries class, tuning, abilities and gear.
        let mut walk = f.stats.walk_speed;
        if f.slowed_left > 0 {
            walk *= tuning.arrow_slow_speed;
            f.slowed_left -= 1;
        }
        let velocity = match f.stance {
            _ if pinned => Vec2::ZERO,
            Stance::Ready => mv * walk,
            Stance::Guarding | Stance::WindUp { .. } => {
                mv * (tuning.guard_speed * walk / tuning.walk_speed.max(0.1))
            }
            Stance::Dodging { dir, .. } => dir * tuning.dodge_speed,
            Stance::Drawing { .. } => {
                let share = crate::skills::profile(&f.skills, f.level).move_draw_share;
                mv * walk * share
            }
            Stance::Active { .. }
            | Stance::Recovery { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => Vec2::ZERO,
        };
        let mut velocity = velocity;
        // Walking backwards is slower: the backward component is
        // scaled, sideways untouched, which sets the speed. But
        // that bent the step off its line (straight up drifted
        // up-left under a diagonal facing), so the step keeps that
        // speed and walks the direction asked for. A dodge keeps
        // its speed; to get away at full pace you turn your back.
        if !matches!(f.stance, Stance::Dodging { .. }) {
            let forward = velocity.dot(f.facing);
            if forward < 0.0 {
                let bent = velocity - f.facing * forward * (1.0 - tuning.backward_speed_share);
                velocity = mv.normalize_or_zero() * bent.length();
                // Kiting with a bow spends breath (Mitchell, Jan 2):
                // backing away facing the enemy drains stamina in
                // proportion to the backward share, and none comes
                // back while it lasts. Winded, the retreat itself
                // halves, so a pursuer closes instead of chasing
                // forever. Melee backing off to breathe pays nothing.
                // Priced off the existing archery row (two thirds
                // of an arc per second) rather than a new tuning
                // field: the M9 stats stack is rewriting the tuning
                // schema, and this stays out of its way.
                if troop(f.troop).has_bow && tuning.archery.arc_stamina > 0.0 {
                    let backward_share = (-mv.dot(f.facing)).clamp(0.0, 1.0);
                    if f.stamina <= 0.0 {
                        velocity *= 0.5;
                    }
                    f.stamina = (f.stamina
                        - tuning.archery.arc_stamina * (2.0 / 3.0) * backward_share * seconds)
                        .max(0.0);
                    f.since_stamina_use = 0;
                }
            }
        }
        let engagement = tuning.engagement;
        if f.engaged && !f.routed && mv.dot(f.facing) < engagement.give_ground_dot {
            // Giving ground in contact is slow and invites a hit.
            velocity *= engagement.give_ground_speed;
            if f.opportunity_left == 0 && mv.length() > engagement.opportunity_min_move {
                f.health = (f.health - engagement.opportunity_damage).max(0.0);
                f.opportunity_left = engagement.opportunity_cooldown;
                if f.health <= 0.0 {
                    f.stance = Stance::Down;
                }
            }
        }
        // The tile underfoot sets the pace (M8 part 2): mud and
        // shallow water slow, a road speeds, by the kind's row.
        // This is the one place voluntary speed is made, so a
        // possessed soldier and an AI soldier pay the same ground
        // (invariant 3). Flat ground reads no row and moves exactly
        // as it always did.
        if let Some(terrain) = terrain {
            velocity *= pathing::pace(terrain, &tuning.terrain, f.pos);
        }
        f.move_speed = velocity.length();
        let step = velocity * seconds;
        // Blocking ground refuses the step and the soldier slides
        // along it; a knock is refused the same way, so nobody is
        // shoved into deep water either.
        let step = match terrain {
            Some(terrain) => pathing::slide(terrain, &tuning.terrain, f.pos, step),
            None => step,
        };
        if terrain.is_some() {
            // Voluntary speed actually made, for breath: pushing
            // against a bank is not walking at full pace.
            f.move_speed = step.length() / seconds;
        }
        f.pos += step;
        // The field's edge is a wall to everyone but a rout:
        // troops do not leave the battlefield, routed troops
        // escape off it. Same for a possessed soldier.
        if let Some(terrain) = terrain
            && !f.routed
        {
            f.pos = terrain.clamp_inside(f.pos, tuning.body_radius);
        }
        // Whatever they are doing, unless a blow has felled them on the way.
        if f.knock_left > 0 && f.stance != Stance::Down {
            let knock = match terrain {
                Some(terrain) => pathing::slide(terrain, &tuning.terrain, f.pos, f.knock),
                None => f.knock,
            };
            f.pos += knock;
            if let Some(terrain) = terrain
                && !f.routed
            {
                f.pos = terrain.clamp_inside(f.pos, tuning.body_radius);
            }
            f.knock_left -= 1;
            knocked.push(f.id);
        }
    }
}

/// `facing` turned toward `face` by at most `max` radians.
fn turn(facing: Vec2, face: Vec2, max: f32) -> Vec2 {
    let Some(target) = face.try_normalize() else {
        return facing;
    };
    let mut angle = maths::atan2(facing.perp_dot(target), facing.dot(target));
    // Straight behind, rounding noise would pick the side. Always pick the same one.
    if angle.abs() > PI - 1e-4 {
        angle = PI;
    }
    if angle.abs() <= max {
        target
    } else {
        Vec2::from_angle(max.copysign(angle))
            .rotate(facing)
            .normalize_or_zero()
    }
}

pub(crate) use separate::separate;
pub(crate) use wall::{close_enough, holds, rock_beside, settle, shielded, wall_faces};

/// One step of a dash-strike: carried `distance` metres along `dir`.
/// The speed is voluntary movement, so no breath comes back mid-dash.
pub(crate) fn dash_step(
    f: &mut Fighter,
    dir: Vec2,
    distance: f32,
    terrain: Option<&Terrain>,
    tuning: &Tuning,
) {
    // A dash pays the ground like a walk and is refused by blocking
    // ground like one: no dashing across deep water.
    let distance = match terrain {
        Some(terrain) => distance * pathing::pace(terrain, &tuning.terrain, f.pos),
        None => distance,
    };
    let step = dir * distance;
    let step = match terrain {
        Some(terrain) => pathing::slide(terrain, &tuning.terrain, f.pos, step),
        None => step,
    };
    f.pos += step;
    if let Some(terrain) = terrain
        && !f.routed
    {
        f.pos = terrain.clamp_inside(f.pos, tuning.body_radius);
    }
    f.move_speed = match terrain {
        // Speed actually made, where the ground refused some of it.
        Some(_) => step.length() * f32::from(STEPS_PER_SECOND),
        None => distance * f32::from(STEPS_PER_SECOND),
    };
}

/// Sets a knock: `distance` metres along `dir`, spread over steps no
/// longer than a body's radius, so that no one is thrown past anybody.
pub(crate) fn knock_back(f: &mut Fighter, dir: Vec2, distance: f32, tuning: &Tuning) {
    let needed = (distance / tuning.body_radius.max(0.01)).ceil();
    // The `as` saturates; the max keeps a still knock to one step.
    let steps = (needed as u16).max(1);
    f.knock = dir * (distance / f32::from(steps));
    f.knock_left = steps;
}

/// Starts or re-aims a personal shot: facing and aim from the named
/// target, arc as chosen. The moment is the release, which stays the
/// shoot command's; tracking through the draw is `advance_verbs`'.
pub(crate) fn personal_shot(
    fighters: &mut [Fighter],
    states: &mut [VerbState],
    at: usize,
    target: Option<FighterId>,
    arcing: bool,
) {
    let named = target.and_then(|id| fighters.iter().find(|t| t.id == id).map(|t| t.pos));
    let f = &mut fighters[at];
    let (facing, aim) = match named {
        Some(at_pos) => personal_aim(f.pos, at_pos),
        None => (f.facing, Vec2::ZERO),
    };
    f.facing = facing;
    f.stance = match f.stance {
        Stance::Drawing {
            left, drawn, held, ..
        } => Stance::Drawing {
            left,
            arcing,
            aim,
            drawn,
            held,
        },
        Stance::Ready
        | Stance::Guarding
        | Stance::WindUp { .. }
        | Stance::Active { .. }
        | Stance::Recovery { .. }
        | Stance::Staggered { .. }
        | Stance::Dodging { .. }
        | Stance::Broken { .. }
        | Stance::Down => Stance::Drawing {
            left: f.stats.draw_steps,
            arcing,
            aim,
            drawn: 0,
            held: 0,
        },
    };
    states[at].personal = target.map(|target| Personal { target, arcing });
}

/// One step of every verb under way, before new verbs are applied:
/// cooldowns and brace windows count down, a dash carries its fighter
/// and strikes on arrival, a personal shot tracks its target. A dash
/// interrupted by stagger, pin or fall strikes nothing.
pub fn advance_verbs(
    fighters: &mut [Fighter],
    states: &mut [VerbState],
    tuning: &Tuning,
    verbs: &VerbTuning,
    terrain: Option<&Terrain>,
    events: &mut Vec<Event>,
) {
    for at in 0..fighters.len() {
        let Some(state) = states.get_mut(at) else {
            continue;
        };
        state.tick();
        if let Some(mut dash) = state.dash {
            let f = &fighters[at];
            let interrupted = f.pinned_left > 0
                || matches!(
                    f.stance,
                    Stance::Staggered { .. } | Stance::Broken { .. } | Stance::Down
                );
            if interrupted {
                states[at].dash = None;
            } else {
                dash_step(
                    &mut fighters[at],
                    dash.dir,
                    dash.step_distance,
                    terrain,
                    tuning,
                );
                dash.left = dash.left.saturating_sub(1);
                let arrived = dash_target(fighters, at, dash.dir, tuning);
                if arrived.is_some() || dash.left == 0 {
                    states[at].dash = None;
                    if let Some(on) = arrived {
                        dash_strike(
                            fighters,
                            states,
                            at,
                            on,
                            tuning,
                            verbs,
                            dash.damage_mult,
                            events,
                        );
                    }
                    let f = &mut fighters[at];
                    if f.stance != Stance::Down {
                        f.stance = if verbs.dash_recovery_steps == 0 {
                            Stance::Ready
                        } else {
                            Stance::Recovery {
                                left: verbs.dash_recovery_steps,
                            }
                        };
                    }
                } else {
                    states[at].dash = Some(dash);
                }
            }
        }
        if let Some(personal) = states[at].personal {
            track_personal(fighters, states, at, personal.target);
        }
    }
}

/// The enemy a dash has arrived at: nearest in the quick arc inside
/// quick reach, ties to the lower id, as a swing chooses.
fn dash_target(fighters: &[Fighter], at: usize, dir: Vec2, tuning: &Tuning) -> Option<usize> {
    let f = &fighters[at];
    let (reach, arc_deg) = combat::weapon::shape(tuning, f.troop, AttackKind::Quick);
    let reach = reach + tuning.body_radius;
    fighters
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            t.side != f.side
                && t.stance != Stance::Down
                && f.pos.distance(t.pos) <= reach
                && combat::within_arc(f.pos, dir, t.pos, arc_deg)
        })
        .min_by(|(ai, a), (bi, b)| {
            f.pos
                .distance(a.pos)
                .total_cmp(&f.pos.distance(b.pos))
                .then(ai.cmp(bi))
        })
        .map(|(i, _)| i)
}

/// The arrival strike: derived quick damage at the row's share,
/// stopped by a guard in front as a quick is, at the brace share and
/// no breath inside a brace window.
#[allow(clippy::too_many_arguments)]
fn dash_strike(
    fighters: &mut [Fighter],
    states: &[VerbState],
    at: usize,
    on: usize,
    tuning: &Tuning,
    verbs: &VerbTuning,
    damage_mult: f32,
    events: &mut Vec<Event>,
) {
    let (by, health, guard_damage) = {
        let f = &fighters[at];
        (
            f.id,
            f.stats.quick_health_damage * verbs.dash_damage_share * damage_mult,
            f.stats.quick_guard_damage * verbs.dash_damage_share * damage_mult,
        )
    };
    let target = &fighters[on];
    let who = target.id;
    if combat::dodged(target, tuning) {
        events.push(Event::Dodged { who, by });
        return;
    }
    let in_front = combat::within_arc(
        target.pos,
        target.facing,
        fighters[at].pos,
        combat::guard_arc(target, tuning),
    );
    let braced = target.stance == Stance::Guarding && states.get(on).is_some_and(VerbState::braced);
    if shielded(target) && in_front {
        let lost = guard_damage * if braced { verbs.brace_guard_share } else { 1.0 };
        let cost = if braced {
            0.0
        } else {
            tuning.blocked_quick_stamina
        };
        let target = &mut fighters[on];
        let breath_broke = cost > target.stamina;
        if cost > 0.0 {
            target.stamina = (target.stamina - cost).max(0.0);
            target.since_stamina_use = 0;
        }
        target.guard = (target.guard - lost).max(0.0);
        target.since_guard_hit = 0;
        if target.guard <= 0.0 || breath_broke {
            target.stance = Stance::Broken {
                left: tuning.broken_steps,
            };
            events.push(Event::GuardBroke { who, by });
        } else {
            events.push(Event::Blocked {
                who,
                by,
                kind: AttackKind::Quick,
                guard_lost: lost,
                stamina_lost: cost,
            });
        }
        return;
    }
    let caught = match target.stance {
        Stance::WindUp { kind, .. } => Caught::WindingUp(kind),
        Stance::Active { .. } => Caught::Swinging,
        Stance::Recovery { .. } => Caught::Recovering,
        Stance::Staggered { .. } => Caught::Staggered,
        Stance::Dodging { .. } => Caught::DodgingLate,
        Stance::Drawing { .. } => Caught::WindingUp(AttackKind::Arrow),
        Stance::Broken { .. } => Caught::GuardBroken,
        Stance::Ready | Stance::Guarding | Stance::Down if in_front => Caught::Open,
        Stance::Ready | Stance::Guarding | Stance::Down => Caught::FromBehind,
    };
    let amount = health
        * if matches!(target.stance, Stance::Broken { .. }) {
            tuning.broken_damage_mult
        } else {
            1.0
        };
    let heavy = amount >= combat::max_health(target, tuning) * tuning.stagger_threshold;
    let target = &mut fighters[on];
    target.health = (target.health - amount).max(0.0);
    events.push(Event::Hurt {
        who,
        by,
        kind: AttackKind::Quick,
        amount,
        caught,
    });
    if target.health <= 0.0 {
        target.stance = Stance::Down;
        target.remembered = None;
        target.pinned_left = 0;
        events.push(Event::Fell {
            who,
            by,
            kind: AttackKind::Quick,
            caught,
        });
    } else if heavy && !matches!(target.stance, Stance::Broken { .. }) {
        target.stance = Stance::Staggered {
            left: tuning.stagger_steps,
        };
        events.push(Event::Staggered { who });
    }
}

/// A personal shot keeps its named target through the draw. The draw
/// ending ends the tracking; a felled target leaves the last aim.
fn track_personal(
    fighters: &mut [Fighter],
    states: &mut [VerbState],
    at: usize,
    target: FighterId,
) {
    if !matches!(fighters[at].stance, Stance::Drawing { .. }) {
        states[at].personal = None;
        return;
    }
    let Some(named) = fighters
        .iter()
        .find(|t| t.id == target && t.stance != Stance::Down)
        .map(|t| t.pos)
    else {
        states[at].personal = None;
        return;
    };
    let f = &mut fighters[at];
    let (facing, aim) = personal_aim(f.pos, named);
    f.facing = facing;
    if let Stance::Drawing {
        left,
        arcing,
        drawn,
        held,
        ..
    } = f.stance
    {
        f.stance = Stance::Drawing {
            left,
            arcing,
            aim,
            drawn,
            held,
        };
    }
}
