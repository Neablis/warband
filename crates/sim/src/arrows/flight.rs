//! Arrow flight and landing, split from `arrows.rs` for the
//! code-size cap (M8 part 4 touches both: terrain stops arrows
//! in flight, and cover lands with them).

use super::*;

/// Moves one arrow a step. False once it has hit or spent its flight.
pub(super) fn fly(
    world: &mut World,
    tuning: &Tuning,
    book: VerbBook<'_>,
    arrow: &mut Projectile,
    events: &mut Vec<Event>,
) -> bool {
    if arrow.arcing {
        let from = arrow.pos;
        arrow.left = arrow.left.saturating_sub(1);
        let done = 1.0 - f32::from(arrow.left) / f32::from(arrow.flight.max(1));
        arrow.pos = arrow.start.lerp(arrow.landing, done);
        // The parabola rides the ground between the two ends; on
        // flat ground that is the height it always had.
        let ground = world.terrain.as_ref().map_or(0.0, |terrain| {
            terrain.ground_metres(arrow.start)
                + (terrain.ground_metres(arrow.landing) - terrain.ground_metres(arrow.start)) * done
        });
        arrow.height = ground + arrow.start.distance(arrow.landing) * done * (1.0 - done);
        // Terrain stops an arc whose apex does not clear it
        // (M8 part 4), at the obstacle's face. The landing tile
        // itself never stops it: dropping in behind a building is
        // cover, judged where it lands.
        if let Some(terrain) = &world.terrain
            && let Some(stopped) = terrain.blocked_step(
                from,
                arrow.pos,
                &tuning.terrain,
                terrain.arc_apex(arrow.start, arrow.landing),
                &[terrain.tile_at(arrow.start), terrain.tile_at(arrow.landing)],
            )
        {
            arrow.pos = from.lerp(arrow.pos, stopped);
            drop_field_arrow(world, arrow.pos);
            return false;
        }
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
        .min_by(|a, b| a.0.total_cmp(&b.0));
    // Terrain stops a flat arrow at a high wall or building whose
    // top reaches its line (M8 part 4), unless a body was touched
    // first this step. The shooter's own tile never stops it.
    if let Some(terrain) = &world.terrain
        && let Some(stopped) = terrain.blocked_step(
            from,
            arrow.pos,
            &tuning.terrain,
            arrow.height,
            &[terrain.tile_at(arrow.start)],
        )
        && hit.is_none_or(|(t, _)| stopped <= t)
    {
        arrow.pos = from.lerp(arrow.pos, stopped);
        drop_field_arrow(world, arrow.pos);
        return false;
    }
    if let Some((_, who)) = hit {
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
pub(super) fn land(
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
    // Cover (M8 part 4): the ground he stands in, or just behind,
    // removes its share of the arrow's effect — health, guard,
    // knock and slow alike. No terrain, no cover, exactly the
    // landing there has always been.
    let effect = 1.0
        - world.terrain.as_ref().map_or(0.0, |terrain| {
            terrain.cover_against(arrow.start, target.pos, &tuning.terrain)
        });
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
        // Shield-wall unlock, as in melee: the wall share, never
        // multiplied with a brace or a timed intercept.
        let wall = target.in_planted_wall();
        let guard_share = match (braced, timed) {
            (true, _) => book.rows.brace_guard_share,
            (false, true) => 0.5,
            (false, false) if wall => tuning.orders.shield_wall_guard_share,
            (false, false) => 1.0,
        };
        let lost = arrow.guard_damage * share * arrow.damage_mult * guard_share * effect;
        if !timed && !braced {
            let block_cost = tuning.guard_block_stamina
                * share
                * if wall {
                    tuning.orders.shield_wall_stamina_share
                } else {
                    1.0
                };
            target.stamina = (target.stamina - block_cost).max(0.0);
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
    // Armor, per class and directional: the shot's source in the
    // facing hemisphere (dot > 0) is the front, flank and rear the
    // other row. Health only; a guard-stopped arrow returned above.
    let to_source = (incoming - target.pos)
        .try_normalize()
        .unwrap_or(Vec2::ZERO);
    let class = tuning.class(target.troop);
    let armor = if to_source.dot(target.facing) > 0.0 {
        class.arrow_mult_front
    } else {
        class.arrow_mult_flank
    };
    let amount = arrow.damage
        * arrow.damage_mult
        * armor
        * if stops { arrow.pierce_share } else { 1.0 }
        * share
        * broken
        * effect
        * target.live.arrow_taken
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
        // Knock and slow ride the hit, scaled by the friendly
        // share and by what cover let through.
        if tuning.arrow_knockback > 0.0 {
            let away = (target.pos - arrow.start)
                .try_normalize()
                .unwrap_or(Vec2::X);
            let distance = tuning.arrow_knockback * share * effect;
            let steps = ((distance / tuning.body_radius).ceil() as u16).max(4);
            target.knock = away * (distance / f32::from(steps));
            target.knock_left = steps;
        }
        if tuning.arrow_slow_steps > 0 {
            let steps = (f32::from(tuning.arrow_slow_steps) * share * effect).round() as u16;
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
