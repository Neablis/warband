//! Arrows: one general projectile, so a bolt can reuse it later. Flat shots fly
//! straight and the first body stops them; arcing shots fly over everyone and
//! hit only where they land, scatter included.

use crate::combat::{self, Caught, Event};
use crate::dice::Dice;
use crate::fighter::{AttackKind, FighterId, Side, Stance};
use crate::power::stat_mult;
use crate::troops::troop;
use crate::tuning::Tuning;
use crate::world::{STEPS_PER_SECOND, World};
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projectile {
    pub by: FighterId,
    pub side: Side,
    pub pos: Vec2,
    /// Metres up, shown by the shadow under it.
    pub height: f32,
    /// Metres per second, for a flat shot. Zero for an arcing one.
    pub vel: Vec2,
    pub arcing: bool,
    /// Where an arcing shot lands, scatter included.
    pub landing: Vec2,
    pub start: Vec2,
    /// Steps of flight left.
    pub left: u16,
    /// Steps of flight in all, for the height of an arc.
    pub flight: u16,
    /// The shooter's level, for damage.
    pub level: u8,
}

/// Looses finished draws and flies every arrow one step. Runs after melee, so a
/// staggering blow can still stop a draw.
pub(crate) fn loose_and_fly(world: &mut World, events: &mut Vec<Event>) {
    let tuning = world.tuning.clone();
    for i in 0..world.fighters.len() {
        let (left, arcing, aim) = match world.fighters[i].stance {
            Stance::Drawing { left, arcing, aim } => (left, arcing, aim),
            _ => continue,
        };
        if left > 1 {
            world.fighters[i].stance = Stance::Drawing {
                left: left - 1,
                arcing,
                aim,
            };
            continue;
        }
        world.fighters[i].stance = Stance::Ready;
        let f = &world.fighters[i];
        let Some(bow) = troop(f.troop).bow else {
            continue;
        };
        if f.arrows_left == 0 {
            continue;
        }
        let (id, side, pos, facing, level) = (f.id, f.side, f.pos, f.facing, f.level);
        world.fighters[i].arrows_left -= 1;
        world.fighters[i].shot_left = bow.recover_steps;
        world.shots += 1;
        events.push(Event::Shot { who: id, arcing });
        if arcing {
            let wanted = if aim == Vec2::ZERO {
                pos + facing * 20.0
            } else {
                pos + aim
            };
            let to = wanted - pos;
            let distance = to.length().clamp(bow.arc_min_range, bow.arc_max_range);
            let dir = to.try_normalize().unwrap_or(facing);
            let mut dice = Dice::new(world.seed ^ world.shots.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let scatter = bow.scatter_at_30 * distance / 30.0;
            let angle = dice.range(0.0, std::f32::consts::TAU);
            let radius = scatter * dice.range(0.0, 1.0).sqrt();
            let landing = pos + dir * distance + Vec2::from_angle(angle) * radius;
            world.projectiles.push(Projectile {
                by: id,
                side,
                pos,
                height: 0.0,
                vel: Vec2::ZERO,
                arcing: true,
                landing,
                start: pos,
                left: bow.arc_flight_steps,
                flight: bow.arc_flight_steps,
                level,
            });
        } else {
            let flight = (bow.flat_range / bow.flat_speed * f32::from(STEPS_PER_SECOND)) as u16;
            world.projectiles.push(Projectile {
                by: id,
                side,
                pos,
                height: 1.2,
                vel: facing * bow.flat_speed,
                arcing: false,
                landing: pos,
                start: pos,
                left: flight,
                flight,
                level,
            });
        }
    }
    let mut flying = std::mem::take(&mut world.projectiles);
    flying.retain_mut(|arrow| fly(world, &tuning, arrow, events));
    world.projectiles = flying;
}

/// Moves one arrow a step. False once it has hit or spent its flight.
fn fly(
    world: &mut World,
    tuning: &Tuning,
    arrow: &mut Projectile,
    events: &mut Vec<Event>,
) -> bool {
    if arrow.arcing {
        arrow.left = arrow.left.saturating_sub(1);
        let done = 1.0 - f32::from(arrow.left) / f32::from(arrow.flight.max(1));
        arrow.pos = arrow.start.lerp(arrow.landing, done);
        arrow.height = arrow.start.distance(arrow.landing) * done * (1.0 - done);
        if arrow.left > 0 {
            return true;
        }
        let reach = tuning.body_radius + 0.35;
        let hit = world
            .fighters
            .iter()
            .filter(|f| f.id != arrow.by && f.stance != Stance::Down && !combat::dodged(f, tuning))
            .filter(|f| f.pos.distance(arrow.landing) <= reach)
            .min_by(|a, b| {
                a.pos
                    .distance(arrow.landing)
                    .total_cmp(&b.pos.distance(arrow.landing))
            })
            .map(|f| f.id);
        if let Some(who) = hit {
            land(world, tuning, arrow, who, events);
        }
        return false;
    }
    let from = arrow.pos;
    arrow.pos += arrow.vel / f32::from(STEPS_PER_SECOND);
    arrow.left = arrow.left.saturating_sub(1);
    let hit = world
        .fighters
        .iter()
        .filter(|f| f.id != arrow.by && f.stance != Stance::Down && !combat::dodged(f, tuning))
        .filter_map(|f| segment_hit(from, arrow.pos, f.pos, tuning.body_radius).map(|t| (t, f.id)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id);
    if let Some(who) = hit {
        land(world, tuning, arrow, who, events);
        return false;
    }
    arrow.left > 0
}

/// How far along `from..to` a body at `at` is first touched, if it is.
fn segment_hit(from: Vec2, to: Vec2, at: Vec2, radius: f32) -> Option<f32> {
    let step = to - from;
    let length2 = step.length_squared();
    if length2 == 0.0 {
        return None;
    }
    let t = ((at - from).dot(step) / length2).clamp(0.0, 1.0);
    ((from + step * t).distance(at) <= radius).then_some(t)
}

/// An arrow reaches `who`: a guard that stops arrows takes it on the guard,
/// anyone else takes it in health. A friend takes the reduced share.
fn land(
    world: &mut World,
    tuning: &Tuning,
    arrow: &Projectile,
    who: FighterId,
    events: &mut Vec<Event>,
) {
    let Some(at) = usize::try_from(who.0).ok() else {
        return;
    };
    let Some(target) = world.fighters.get(at) else {
        return;
    };
    let friendly = target.side == arrow.side;
    let share = if friendly {
        tuning.friendly_damage
    } else {
        1.0
    };
    let mult = stat_mult(arrow.level);
    let stops = target.stance == Stance::Guarding
        && troop(target.troop).guard_stops_arrows
        && combat::within_arc(
            target.pos,
            target.facing,
            arrow.start,
            combat::guard_arc(target, tuning),
        );
    if friendly {
        world.friendly_hits.push((arrow.by, who));
    }
    let target = &mut world.fighters[at];
    if stops {
        let lost = 5.0 * share * mult;
        target.guard = (target.guard - lost).max(0.0);
        target.since_guard_hit = 0;
        if target.guard <= 0.0 {
            target.stance = Stance::Broken {
                left: tuning.broken_steps,
            };
            events.push(Event::GuardBroke { who, by: arrow.by });
        } else {
            events.push(Event::Blocked {
                who,
                by: arrow.by,
                kind: AttackKind::Arrow,
                guard_lost: lost,
            });
        }
        return;
    }
    let broken = if matches!(target.stance, Stance::Broken { .. }) {
        tuning.broken_damage_mult
    } else {
        1.0
    };
    // Bow damage is the design's 25, scaled with the tuning as melee damage is.
    // A guard raised in the arc that does not stop arrows is worse than none:
    // it is set against a blade, and the arrow finds the body behind it.
    let guarding_open = target.stance == Stance::Guarding
        && combat::within_arc(
            target.pos,
            target.facing,
            arrow.start,
            combat::guard_arc(target, tuning),
        );
    let amount = tuning.quick.health_damage
        * share
        * mult
        * broken
        * if guarding_open {
            tuning.arrow_vs_guard_mult
        } else {
            1.0
        };
    let caught = if combat::within_arc(
        target.pos,
        target.facing,
        arrow.start,
        combat::guard_arc(target, tuning),
    ) {
        Caught::Open
    } else {
        Caught::FromBehind
    };
    target.health = (target.health - amount).max(0.0);
    if target.health > 0.0 {
        // Knock and slow ride the hit, scaled by the friendly share. A guard
        // that stops arrows took neither above: that is the shield's edge.
        if tuning.arrow_knockback > 0.0 {
            let away = (target.pos - arrow.start)
                .try_normalize()
                .unwrap_or(Vec2::X);
            let distance = tuning.arrow_knockback * share;
            let steps = ((distance / tuning.body_radius).ceil() as u16).max(4);
            target.knock = away * (distance / f32::from(steps));
            target.knock_left = steps;
        }
        if tuning.arrow_slow_steps > 0 {
            let steps = (f32::from(tuning.arrow_slow_steps) * share).round() as u16;
            target.slowed_left = target.slowed_left.max(steps);
        }
    }
    events.push(Event::Hurt {
        who,
        by: arrow.by,
        kind: AttackKind::Arrow,
        amount,
        caught,
    });
    if target.health <= 0.0 {
        target.stance = Stance::Down;
        target.remembered = None;
        target.pinned_left = 0;
        events.push(Event::Fell {
            who,
            by: arrow.by,
            kind: AttackKind::Arrow,
            caught,
        });
    } else if amount >= combat::max_health(target, tuning) * tuning.stagger_threshold
        && !matches!(target.stance, Stance::Broken { .. })
    {
        target.stance = Stance::Staggered {
            left: tuning.stagger_steps,
        };
        events.push(Event::Staggered { who });
    }
}
