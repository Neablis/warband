//! Arrows: one general projectile, so a bolt can reuse it later. Flat shots fly
//! straight and the first body stops them; arcing shots fly over everyone and
//! hit only where they land, scatter included.

use crate::breath::{VerbBook, VerbTuning};
use crate::combat::{self, Caught, Event};
use crate::dice::Dice;
use crate::fighter::{AttackKind, FighterId, Side, Stance};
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
    pub left: u16,
    pub flight: u16,
    pub level: u8,
    pub damage_mult: f32,
    pub damage: f32,
    pub guard_damage: f32,
    pub pierce_share: f32,
    pub stamina_refund: f32,
}

/// Where a draw in progress will send its arrow, before scatter: the same
/// sums the loose makes, so an indicator drawn from this cannot drift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotPreview {
    pub arcing: bool,
    pub start: Vec2,
    pub landing: Vec2,
    pub scatter: f32,
    pub flight_steps: u16,
    pub fraction: f32,
}

fn spread_of(world: &World, i: usize, fraction: f32) -> f32 {
    let f = &world.fighters[i];
    let pressure = world
        .fighters
        .iter()
        .any(|e| e.side != f.side && e.stance != Stance::Down && e.pos.distance(f.pos) < 7.0);
    f.stats.flat_spread_mult
        * (0.012 + if pressure { 0.035 } else { 0.0 } + if f.stamina <= 1.0 { 0.05 } else { 0.0 })
        * (1.15 - fraction * 0.5)
}

/// The scatter circle's radius at `distance`: near arcs land tight, far
/// arcs land in a big circle. `spread` is the moment's shake.
pub fn arc_scatter(bow: &crate::troops::Bow, distance: f32, scatter_mult: f32, spread: f32) -> f32 {
    (bow.scatter_at_30
        * crate::maths::powf(distance / 30.0, 2.0)
        * scatter_mult
        * (0.85 + spread * 8.0))
        .max(0.3 * scatter_mult)
}

/// Steps of holding before the arc ring reaches `distance`.
pub fn arc_sweep_steps_to(bow: &crate::troops::Bow, sweep_steps: u16, distance: f32) -> u16 {
    let span = bow.arc_max_range - bow.arc_min_range;
    let share = ((distance - bow.arc_min_range) / span).clamp(0.0, 1.0);
    // Inverse of the ease-in sweep below.
    (share.sqrt() * f32::from(sweep_steps)).ceil() as u16
}

/// The centre an arcing shot is scattered around, and how wide.
/// Holding sweeps the ring toward the aim; release looses at it.
#[allow(clippy::too_many_arguments)]
fn arc_centre(
    pos: Vec2,
    facing: Vec2,
    aim: Vec2,
    bow: &crate::troops::Bow,
    spread: f32,
    scatter_mult: f32,
    sweep_steps: u16,
    drawn: u16,
) -> (Vec2, f32) {
    let wanted = if aim == Vec2::ZERO {
        pos + facing * 20.0
    } else {
        pos + aim
    };
    let to = wanted - pos;
    let cap = to.length().clamp(bow.arc_min_range, bow.arc_max_range);
    // Ease-in: near shots are easy to place, far ones a commitment.
    let hold = (f32::from(drawn) / f32::from(sweep_steps.max(1))).clamp(0.0, 1.0);
    let swept = bow.arc_min_range + (bow.arc_max_range - bow.arc_min_range) * hold * hold;
    let distance = cap.min(swept);
    let dir = to.try_normalize().unwrap_or(facing);
    let scatter = arc_scatter(bow, distance, scatter_mult, spread);
    (pos + dir * distance, scatter)
}

/// Preview the shot `who` is drawing, if they are drawing one.
pub fn preview_shot(world: &World, who: FighterId) -> Option<ShotPreview> {
    let i = world.fighters.iter().position(|f| f.id == who)?;
    let f = &world.fighters[i];
    let bow = world.tuning.bow(f.troop)?;
    let Stance::Drawing {
        arcing, aim, drawn, ..
    } = f.stance
    else {
        return None;
    };
    let fraction =
        (f32::from(drawn.min(f.stats.draw_steps)) / f32::from(f.stats.draw_steps)).clamp(0.0, 1.0);
    if arcing {
        let spread = spread_of(world, i, fraction);
        let (landing, scatter) = arc_centre(
            f.pos,
            f.facing,
            aim,
            &bow,
            spread,
            f.stats.arc_scatter_mult,
            f.stats.arc_sweep_steps,
            // The loose counts this step's draw first.
            drawn.saturating_add(1),
        );
        Some(ShotPreview {
            arcing: true,
            start: f.pos,
            landing,
            scatter,
            flight_steps: bow.arc_flight_steps,
            fraction,
        })
    } else {
        Some(ShotPreview {
            arcing: false,
            start: f.pos,
            landing: f.pos + f.facing * f.stats.arrow_range,
            scatter: 0.0,
            flight_steps: (f.stats.arrow_range / f.stats.arrow_speed * f32::from(STEPS_PER_SECOND))
                as u16,
            fraction,
        })
    }
}

/// Looses finished draws and flies every arrow one step, after melee.
pub(crate) fn loose_and_fly(world: &mut World, events: &mut Vec<Event>) {
    let book = VerbBook {
        states: &[],
        rows: &VerbTuning::default(),
    };
    loose_and_fly_verbs(world, book, events);
}

/// As `loose_and_fly`, reading brace windows from the verb book: a
/// braced shield stops a volley at the brace share, in the window.
pub(crate) fn loose_and_fly_verbs(world: &mut World, book: VerbBook<'_>, events: &mut Vec<Event>) {
    let carried = world.tuning.classes.archer.bow.arrows;
    for i in 0..world.fighters.len() {
        let f = &world.fighters[i];
        if !troop(f.troop).has_bow || f.stance == Stance::Down || f.arrows_left > 4 {
            continue;
        }
        let (pos, id) = (f.pos, f.id);
        if let Some(q) = world.fighters.iter_mut().find(|q| {
            q.id != id
                && q.stance == Stance::Down
                && q.arrows_left > 0
                && q.pos.distance(pos) <= 1.2
        }) {
            let taken = q.arrows_left;
            q.arrows_left = 0;
            world.fighters[i].arrows_left += taken;
        }
    }
    // Spent shots on the ground are ammunition again.
    for i in 0..world.fighters.len() {
        let f = &world.fighters[i];
        if !troop(f.troop).has_bow || f.stance == Stance::Down {
            continue;
        }
        let cap = carried.max(crate::skills::profile(&f.skills, f.level).arrows);
        if f.arrows_left >= cap || f.arrows_left >= 4 {
            continue;
        }
        let pos = f.pos;
        let room = cap - f.arrows_left;
        let mut taken = 0u16;
        world.field_arrows.retain(|at| {
            if taken < room && at.distance(pos) <= 0.9 {
                taken += 1;
                false
            } else {
                true
            }
        });
        world.fighters[i].arrows_left += taken;
    }
    // Slow replenish out of combat, up to a floor.
    if world.tuning.arrow_replenish_steps > 0 {
        for i in 0..world.fighters.len() {
            let f = &world.fighters[i];
            if !troop(f.troop).has_bow
                || f.stance == Stance::Down
                || f.arrows_left >= world.tuning.arrow_replenish_floor
                || f.arrows_replenished >= world.tuning.arrow_replenish_total
            {
                continue;
            }
            let in_combat = world.fighters.iter().any(|e| {
                e.side != f.side && e.stance != Stance::Down && e.pos.distance(f.pos) < 18.0
            }) || world.projectiles.iter().any(|a| a.side != f.side);
            let phase = u32::from(world.tuning.arrow_replenish_steps);
            if !in_combat && (world.tick + f.id.0 * 37).is_multiple_of(phase) {
                world.fighters[i].arrows_left += 1;
                world.fighters[i].arrows_replenished += 1;
            }
        }
    }
    let tuning = world.tuning.clone();
    for i in 0..world.fighters.len() {
        let (_left, arcing, aim, drawn, held) = match world.fighters[i].stance {
            Stance::Drawing {
                left,
                arcing,
                aim,
                drawn,
                held,
            } => (left, arcing, aim, drawn, held),
            _ => continue,
        };
        let command = crate::command::of(&world.commands_snapshot, world.fighters[i].id);
        let profile = crate::skills::profile(&world.fighters[i].skills, world.fighters[i].level);
        let full = world.fighters[i].stats.draw_steps;
        let drawn = drawn.saturating_add(1);
        let held = if drawn > full {
            held.saturating_add(1)
        } else {
            held
        };
        // Waiting at full draw costs stamina.
        if drawn > full {
            let f = &mut world.fighters[i];
            f.stamina = (f.stamina - profile.hold_drain_per_step).max(0.0);
            f.since_stamina_use = 0;
        }
        let min_draw = (full / 4).max(8);
        let release = (drawn >= min_draw && !command.shoot_held && drawn > 1)
            || held >= 240
            || (drawn > full && world.fighters[i].stamina <= 0.0);
        if !release {
            world.fighters[i].stance = Stance::Drawing {
                left: full.saturating_sub(drawn.min(full)),
                arcing,
                aim,
                drawn,
                held,
            };
            continue;
        }
        let fraction = (f32::from(drawn.min(full)) / f32::from(full)).clamp(0.0, 1.0);
        let patience = if held > 0 && profile.pierce_share > 0.0 {
            1.0 + (f32::from(held.min(120)) / 120.0) * 0.35
        } else {
            1.0
        };
        let damage_mult = profile.full_damage_mult
            * (profile.partial_floor + (1.0 - profile.partial_floor) * fraction)
            * patience;
        world.fighters[i].stance = Stance::Ready;
        let f = &world.fighters[i];
        let Some(bow) = tuning.bow(f.troop) else {
            continue;
        };
        if f.arrows_left == 0 {
            continue;
        }
        let (id, side, pos, facing, level) = (f.id, f.side, f.pos, f.facing, f.level);
        let stats = f.stats;
        // A multishot pays an arrow each; a short quiver looses what it has.
        let count = stats.multishot_count.min(f.arrows_left).max(1);
        world.fighters[i].arrows_left -= count;
        world.fighters[i].shot_left = stats.refire_steps;
        world.shots += 1;
        events.push(Event::Shot { who: id, arcing });
        // Pressure, movement and an exhausted hold shake the aim.
        let spread = spread_of(world, i, fraction);
        let mut dice =
            Dice::new(world.seed ^ world.shots.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA11CE);
        for n in 0..count {
            // Fanned evenly about the aim; one arrow is centred.
            let fan = (f32::from(n) - f32::from(count - 1) / 2.0) * stats.multishot_spread;
            let error = dice.range(-spread, spread);
            if arcing {
                let (centre, scatter) = arc_centre(
                    pos,
                    facing,
                    aim,
                    &bow,
                    spread,
                    stats.arc_scatter_mult,
                    stats.arc_sweep_steps,
                    drawn,
                );
                let centre = pos + (centre - pos).rotate(Vec2::from_angle(fan));
                let angle = dice.range(0.0, std::f32::consts::TAU);
                let radius = scatter * dice.range(0.0, 1.0).sqrt();
                let landing = centre + Vec2::from_angle(angle) * radius;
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
                    damage_mult,
                    damage: stats.arrow_damage,
                    guard_damage: stats.arrow_guard_damage,
                    pierce_share: profile.pierce_share,
                    stamina_refund: profile.stamina_refund_on_hit,
                });
            } else {
                let speed = stats.arrow_speed
                    * (0.62 + 0.38 * fraction)
                    * if profile.pierce_share > 0.0 {
                        1.45
                    } else {
                        1.0
                    };
                let flight = (stats.arrow_range / speed * f32::from(STEPS_PER_SECOND)) as u16;
                let dir = facing.rotate(Vec2::from_angle(error + fan));
                world.projectiles.push(Projectile {
                    by: id,
                    side,
                    pos,
                    height: 1.2,
                    vel: dir * speed,
                    arcing: false,
                    landing: pos,
                    start: pos,
                    left: flight,
                    flight,
                    level,
                    damage_mult,
                    damage: stats.arrow_damage,
                    guard_damage: stats.arrow_guard_damage,
                    pierce_share: profile.pierce_share,
                    stamina_refund: profile.stamina_refund_on_hit,
                });
            }
        }
        // Further arrows count as shots for the field-arrow rhythm.
        world.shots += u64::from(count - 1);
    }
    let mut flying = std::mem::take(&mut world.projectiles);
    flying.retain_mut(|arrow| fly(world, &tuning, book, arrow, events));
    world.projectiles = flying;
}

/// Moves one arrow a step. False once it has hit or spent its flight.
fn fly(
    world: &mut World,
    tuning: &Tuning,
    book: VerbBook<'_>,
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
            land(world, tuning, book, arrow, who, events);
        } else {
            drop_field_arrow(world, arrow.landing);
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
        land(world, tuning, book, arrow, who, events);
        return false;
    }
    if arrow.left == 0 {
        drop_field_arrow(world, arrow.pos);
    }
    arrow.left > 0
}

fn drop_field_arrow(world: &mut World, at: Vec2) {
    // Most spent arrows break: a third are reusable.
    if !world.shots.is_multiple_of(3) {
        return;
    }
    if world.field_arrows.len() >= 600 {
        world.field_arrows.remove(0);
    }
    world.field_arrows.push(at);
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

/// An arrow reaches `who`: on the guard if it stops arrows, else health.
fn land(
    world: &mut World,
    tuning: &Tuning,
    book: VerbBook<'_>,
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
    // Intercept, not presence: face the shot inside the tighter arrow
    // arc at impact. A brace widens that to the whole guard arc.
    let incoming = if arrow.arcing {
        arrow.start
    } else {
        target.pos - arrow.vel
    };
    let braced = book.braced(&world.fighters, at);
    let arc_share = if braced {
        1.0
    } else {
        tuning.guard_arrow_arc_share
    };
    let stops = target.stance == Stance::Guarding
        && troop(target.troop).guard_stops_arrows
        && combat::within_arc(
            target.pos,
            target.facing,
            incoming,
            combat::guard_arc(target, tuning) * arc_share,
        );
    let timed = stops && combat::timed_intercept(target, tuning);
    let braced = stops && braced;
    if friendly {
        world.friendly_hits.push((arrow.by, who));
    }
    if arrow.stamina_refund > 0.0
        && !friendly
        && let Some(shooter) = world.fighters.iter_mut().find(|f| f.id == arrow.by)
    {
        shooter.stamina = (shooter.stamina + arrow.stamina_refund).min(shooter.stats.max_stamina);
    }
    // Only misses are scavengable.
    let target = &mut world.fighters[at];
    if stops && arrow.pierce_share <= 0.0 {
        let guard_share = match (braced, timed) {
            (true, _) => book.rows.brace_guard_share,
            (false, true) => 0.5,
            (false, false) => 1.0,
        };
        let lost = arrow.guard_damage * share * arrow.damage_mult * guard_share;
        if !timed && !braced {
            target.stamina = (target.stamina - tuning.guard_block_stamina * share).max(0.0);
            target.since_stamina_use = 0;
        }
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
                stamina_lost: tuning.guard_block_stamina
                    * share
                    * if timed || braced { 0.0 } else { 1.0 },
            });
        }
        return;
    }
    let broken = if matches!(target.stance, Stance::Broken { .. }) {
        tuning.broken_damage_mult
    } else {
        1.0
    };
    // A guard that does not stop arrows is worse than none here.
    let guarding_open = target.stance == Stance::Guarding
        && combat::within_arc(
            target.pos,
            target.facing,
            arrow.start,
            combat::guard_arc(target, tuning),
        );
    let amount = arrow.damage
        * arrow.damage_mult
        * if stops { arrow.pierce_share } else { 1.0 }
        * share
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
        // Knock and slow ride the hit, scaled by the friendly share.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::by_name;
    use crate::tuning::Tuning;

    #[test]
    fn the_preview_is_where_the_arrow_lands() {
        let scenario = by_name("duel").expect("scenario");
        let mut world = World::new(&scenario, Tuning::default(), 7);
        let i = 0;
        world.fighters[i].troop = crate::troops::TroopKind::Archer;
        world.fighters[i].arrows_left = 20;
        world.fighters[i].stance = Stance::Drawing {
            left: 0,
            arcing: true,
            aim: Vec2::new(25.0, 0.0),
            drawn: 200,
            held: 0,
        };
        let preview = preview_shot(&world, world.fighters[i].id).expect("preview");
        assert!(preview.arcing);
        assert!(
            (preview.landing.distance(world.fighters[i].pos) - 25.0).abs() < 0.01,
            "centre {}",
            preview.landing
        );
        assert!(preview.scatter > 0.0);
        let mut events = Vec::new();
        loose_and_fly(&mut world, &mut events);
        let arrow = world.projectiles.last().expect("arrow loosed");
        assert!(
            arrow.landing.distance(preview.landing) <= preview.scatter + 0.01,
            "landed {} from preview centre, scatter {}",
            arrow.landing.distance(preview.landing),
            preview.scatter
        );
    }

    fn arc_preview(drawn: u16, aim_metres: f32) -> ShotPreview {
        let scenario = by_name("duel").expect("scenario");
        let mut world = World::new(&scenario, Tuning::default(), 7);
        world.fighters[0].troop = crate::troops::TroopKind::Archer;
        world.fighters[0].arrows_left = 20;
        // No enemy on top of the archer: pressure spread is not range scatter.
        world.fighters[1].pos = world.fighters[0].pos + Vec2::new(60.0, 0.0);
        world.fighters[0].stance = Stance::Drawing {
            left: 0,
            arcing: true,
            aim: Vec2::new(aim_metres, 0.0),
            drawn,
            held: 0,
        };
        preview_shot(&world, world.fighters[0].id).expect("preview")
    }

    #[test]
    fn holding_an_arc_sweeps_its_range_smoothly_from_near_to_far() {
        let ranges: Vec<f32> = (0..=10)
            .map(|step| {
                arc_preview(step * 15, 40.0)
                    .landing
                    .distance(arc_preview(step * 15, 40.0).start)
            })
            .collect();
        assert!(ranges[0] <= 13.0, "starts near, got {}", ranges[0]);
        assert!(
            (ranges[10] - 40.0).abs() < 0.01,
            "ends at max, got {}",
            ranges[10]
        );
        for pair in ranges.windows(2) {
            assert!(pair[1] > pair[0], "range must keep growing: {ranges:?}");
            assert!(
                pair[1] - pair[0] <= 6.0,
                "range jumped {} in 15 steps: {ranges:?}",
                pair[1] - pair[0]
            );
        }
        assert!(
            ranges[1] - ranges[0] < (ranges[10] - ranges[9]) * 0.5,
            "sweep must start slow and speed up: {ranges:?}"
        );
        assert!(ranges[5] < 24.0, "half hold is not half range: {ranges:?}");
        // The aim caps the sweep: aiming at 25 m never overshoots it,
        // however long the button is held.
        let capped = arc_preview(300, 25.0);
        assert!((capped.landing.distance(capped.start) - 25.0).abs() < 0.01);
    }

    #[test]
    fn the_scatter_circle_grows_with_range() {
        let near = arc_preview(300, 12.0);
        let mid = arc_preview(300, 25.0);
        let far = arc_preview(300, 40.0);
        assert!(near.scatter < 0.5, "near circle {}", near.scatter);
        assert!(mid.scatter > near.scatter * 2.0, "mid {}", mid.scatter);
        assert!(far.scatter > 2.4, "far circle {}", far.scatter);
        assert!(far.scatter > mid.scatter * 1.4, "far {}", far.scatter);
    }

    #[test]
    fn a_brace_stops_a_volley_from_the_edge_of_the_guard_arc() {
        // The shot comes from 55 degrees off the shield's facing: outside
        // the tight arrow arc, inside the whole guard arc a brace covers.
        for braced in [true, false] {
            let scenario = by_name("duel").expect("scenario");
            let mut world = World::new(&scenario, Tuning::default(), 7);
            world.fighters[0].troop = crate::troops::TroopKind::Archer;
            world.fighters[1].troop = crate::troops::TroopKind::Shield;
            world.fighters[1].pos = Vec2::new(10.0, 0.0);
            world.fighters[1].facing = Vec2::NEG_X;
            world.fighters[1].stance = Stance::Guarding;
            world.fighters[1].guard = 150.0;
            world.fighters[1].guard_age = 100;
            let from = world.fighters[1].pos + Vec2::new(-0.57, 0.82) * 2.0;
            world.projectiles.push(Projectile {
                by: world.fighters[0].id,
                side: crate::fighter::Side::Blue,
                pos: from,
                height: 1.2,
                vel: (world.fighters[1].pos - from).normalize() * 30.0,
                arcing: false,
                landing: from,
                start: from,
                left: 10,
                flight: 10,
                level: 1,
                damage_mult: 1.0,
                damage: 25.0,
                guard_damage: 5.0,
                pierce_share: 0.0,
                stamina_refund: 0.0,
            });
            let mut states = vec![crate::breath::VerbState::default(); 2];
            if braced {
                states[1].brace_left = 5;
            }
            let mut events = Vec::new();
            for _ in 0..10 {
                let rows = VerbTuning::default();
                let book = VerbBook {
                    states: &states,
                    rows: &rows,
                };
                loose_and_fly_verbs(&mut world, book, &mut events);
            }
            let shield = &world.fighters[1];
            if braced {
                assert_eq!(shield.health, 100.0);
                assert_eq!(shield.guard, 150.0 - 2.5, "brace share of the guard damage");
                assert_eq!(shield.stamina, 100.0, "no breath inside the window");
            } else {
                assert!(
                    shield.health < 100.0,
                    "outside the window it lands: {}",
                    shield.health
                );
            }
        }
    }
}
