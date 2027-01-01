//! Archer execution, split from `ai.rs` for the code-size cap.
//! Move-only.

use super::*;

/// Archer mirror: a drawing enemy archer is a tell. Skilled
/// archers step off the line instead of trading mutual death.
pub(super) fn mirror_dodge(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    mind: &mut Mind,
    skill: f32,
) -> Option<Command> {
    if own.troop == TroopKind::Archer
        && !matches!(own.stance, Stance::Drawing { .. })
        && world.fighters.iter().any(|f| {
            f.side != own.side
                && f.troop == TroopKind::Archer
                && matches!(f.stance, Stance::Drawing { drawn, .. } if drawn > 30)
                && f.pos.distance(own.pos) < 24.0
        })
        && own.stamina >= world.tuning.dodge_stamina
        && mind.dice.chance(0.08 + skill * 0.32)
    {
        return Some(Command {
            face: enemy.pos - own.pos,
            mv: (enemy.pos - own.pos).normalize_or_zero().perp() * mind.turn,
            dodge_pressed: true,
            ..Command::default()
        });
    }
    None
}

/// An archer executing its order against its policy target: shoot
/// it as `archer_shoot` executes, kite when someone is on top of
/// her, dress to her slot for a lane. No target scoring and no post
/// behind the shields: placement is the commander's. Low on arrows
/// she scavenges the nearest safe ground arrow or fallen quiver
/// (`scavenge_command`), then the order resumes her. `None` hands
/// back to the purpose gate or the duel brain.
pub(super) fn archer_act(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    mind: &mut Mind,
    skill: f32,
    purpose: Purpose,
) -> Option<Command> {
    let bow = world.tuning.bow(own.troop)?;
    // The named target must still be a living enemy she may shoot:
    // fallen, routed without a charge, or a decided battle, and
    // she dresses with the draw let down instead of loosing at
    // the ground he stood on. `decide` re-evaluates first; this
    // is the same rule at the bow, so no caller can skip it.
    let target_gone = world.is_over()
        || world
            .fighters
            .iter()
            .find(|f| f.id == enemy.id)
            .is_none_or(|f| f.stance == Stance::Down || (f.routed && purpose != Purpose::Charge));
    if target_gone {
        let slot = execution::dressed_slot(world, own);
        return Some(Command {
            face: slot - own.pos,
            mv: execution::correction_mv(world, own, slot),
            guard: matches!(own.stance, Stance::Drawing { .. }),
            ..Command::default()
        });
    }
    if own.arrows_left == 0 {
        // Empty: refill if it is safe, else the purpose gate walks
        // her in to fight in reach or holds her where placed.
        return scavenge_command(world, own, purpose, Some((enemy.pos, enemy.distance)));
    }
    if enemy.distance <= 3.5 {
        // Orders trump kite/duel: fall back to the dressed slot
        // (behind the shields where placed), never orbit the enemy.
        let slot = execution::dressed_slot(world, own);
        return Some(Command {
            face: enemy.pos - own.pos,
            mv: execution::correction_mv(world, own, slot),
            ..Command::default()
        });
    }
    let face = enemy.pos - own.pos;
    let toward = face.normalize_or_zero();
    if enemy.distance < 5.0 {
        // Kite only toward the dressed slot: survival inside the
        // order, not away from it. Behind shields stays behind.
        let slot = execution::dressed_slot(world, own);
        let back = if slot.distance(own.pos) > 0.4 {
            execution::correction_mv(world, own, slot)
        } else {
            -toward * 0.3
        };
        return Some(Command {
            face,
            mv: back,
            ..Command::default()
        });
    }
    // Low but not empty: top up between shots, out of range, or
    // under hold fire. A ready shot at a target in range comes
    // first; the helper's gates decide.
    if let Some(command) = scavenge_command(world, own, purpose, Some((enemy.pos, enemy.distance)))
    {
        return Some(command);
    }
    // Hold fire is an order a bow obeys at once: no new shot, and a
    // draw in progress is let down rather than loosed weak when
    // the toggle strips the hold. Kiting above still runs, and a
    // possessed archer's personal shot is hers to loose; this is
    // the squad AI.
    if world
        .squad_of(own.id)
        .is_some_and(|squad| world.hold_fire(squad))
    {
        let slot = execution::dressed_slot(world, own);
        return Some(Command {
            face,
            mv: execution::correction_mv(world, own, slot),
            guard: matches!(own.stance, Stance::Drawing { .. }),
            ..Command::default()
        });
    }
    if enemy.distance > bow.arc_max_range * execution::bow_range_mult(world, own.pos, enemy.pos) {
        // Out of bow range, as height stretches or shortens it:
        // holding archers hold, advancing archers
        // are walked in by the purpose gate. A draw whose target
        // stepped out of range is let down on the way, not loosed
        // at far empty ground when the hold releases.
        let drawing = matches!(own.stance, Stance::Drawing { .. });
        return match purpose {
            Purpose::Hold => Some(Command {
                face,
                mv: execution::correction_mv(world, own, execution::dressed_slot(world, own)),
                guard: drawing,
                ..Command::default()
            }),
            Purpose::Advance | Purpose::Charge if drawing => Some(Command {
                face,
                mv: execution::route_toward(world, own, enemy.pos),
                guard: true,
                ..Command::default()
            }),
            Purpose::Advance | Purpose::Charge | Purpose::FallBack => None,
        };
    }
    let delay = own.stats.reaction_steps;
    let seen = world.seen(enemy.id, delay)?;
    let pos = seen.pos + seen.vel * (f32::from(delay) / f32::from(STEPS_PER_SECOND));
    let distance = own.pos.distance(pos);
    if let Some(command) = archer_shoot(world, own, mind, skill, enemy.id, pos, seen.vel, distance)
    {
        return Some(command);
    }
    // No safe shot at the policy target: step sideways for a lane,
    // keeping spacing, rather than loose into friends or stand idle.
    // Holding archers step along their anchor, not toward the enemy.
    // No safe shot: dress to slot and wait for a lane. Sideways
    // stepping forever read as spinning around opponents. A draw
    // that has lost its safe shot is let down, not loosed through
    // the friend who stepped into the lane.
    Some(Command {
        face,
        mv: execution::correction_mv(world, own, execution::dressed_slot(world, own)),
        guard: matches!(own.stance, Stance::Drawing { .. }),
        ..Command::default()
    })
}
/// Arrow scavenging (M6 QoL): an archer at or below the tuning's
/// low threshold walks to the nearest ground arrow or fallen
/// quiver within the tuning's reach, when no standing enemy is
/// within the safe distances of her or of the source. She does not
/// abandon a ready shot at a target in range, a fall-back, a draw,
/// or a fight she is engaged in; a charge only scavenges empty.
/// Stateless on purpose: once picked up (or the source is gone or
/// unsafe) the next decision is her order again — dressed slot,
/// advance, or shot — so resuming needs no memory to clear.
pub(super) fn scavenge_command(
    world: &World,
    own: &Fighter,
    purpose: Purpose,
    enemy: Option<(Vec2, f32)>,
) -> Option<Command> {
    let bow = world.tuning.bow(own.troop)?;
    let rows = world.tuning.archery;
    if own.stance == Stance::Down
        || own.routed
        || own.engaged
        || own.stands
        || !matches!(own.stance, Stance::Ready | Stance::Guarding)
        || own.arrows_left > rows.scavenge_below_arrows
        || purpose == Purpose::FallBack
        || (purpose == Purpose::Charge && own.arrows_left > 0)
    {
        return None;
    }
    let hold_fire = world
        .squad_of(own.id)
        .is_some_and(|squad| world.hold_fire(squad));
    // A ready shot in range is worth more than one more arrow.
    if own.arrows_left > 0
        && !hold_fire
        && own.shot_left == 0
        && enemy.is_some_and(|(pos, distance)| {
            distance <= bow.arc_max_range * execution::bow_range_mult(world, own.pos, pos)
        })
    {
        return None;
    }
    let nearest_enemy = |at: Vec2| {
        world
            .fighters
            .iter()
            .filter(|f| f.side != own.side && f.stance != Stance::Down)
            .map(|f| at.distance(f.pos))
            .fold(f32::MAX, f32::min)
    };
    // An empty quiver overrides the safety gate (Mitchell,
    // 2026-12-31: commanded archers never picked arrows up): she
    // has no shot to protect, and standing empty under orders is
    // the worse outcome. The source rule below still keeps her
    // from walking toward the enemy to fetch.
    if own.arrows_left > 0 && nearest_enemy(own.pos) <= rows.scavenge_safe_enemy_metres {
        return None;
    }
    // Candidates within reach, pickup already imminent excluded:
    // standing on arrows is the step's pickup, not a walk.
    // (distance, gain, pos); gain breaks ties toward the fuller
    // quiver or cluster, position makes the rest deterministic.
    let mut candidates: Vec<(f32, u16, Vec2)> = Vec::new();
    for at in &world.field_arrows {
        let distance = own.pos.distance(*at);
        if distance <= rows.scavenge_max_distance_metres && distance > 0.9 {
            candidates.push((distance, 1, *at));
        }
    }
    let ground: Vec<Vec2> = candidates.iter().map(|(_, _, at)| *at).collect();
    for candidate in &mut candidates {
        candidate.1 = u16::try_from(
            ground
                .iter()
                .filter(|at| at.distance(candidate.2) <= 0.9)
                .count(),
        )
        .unwrap_or(u16::MAX);
    }
    for f in &world.fighters {
        if f.id == own.id || f.stance != Stance::Down || f.arrows_left == 0 {
            continue;
        }
        let distance = own.pos.distance(f.pos);
        if distance <= rows.scavenge_max_distance_metres && distance > 1.2 {
            candidates.push((distance, f.arrows_left, f.pos));
        }
    }
    let slot = execution::dressed_slot(world, own);
    candidates.retain(|(_, _, at)| {
        (nearest_enemy(*at) > rows.scavenge_source_safe_enemy_metres
            // Empty: a source no closer to the enemy than she is
            // already stands is safe enough to fetch.
            || (own.arrows_left == 0 && nearest_enemy(*at) >= nearest_enemy(own.pos)))
            // Holding archers scavenge around their placed line,
            // not across the field from it.
            && (purpose != Purpose::Hold
                || at.distance(slot) <= rows.scavenge_max_distance_metres)
    });
    candidates.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.x.total_cmp(&b.2.x))
            .then_with(|| a.2.y.total_cmp(&b.2.y))
    });
    let (_, _, source) = *candidates.first()?;
    let face = match enemy {
        Some((pos, distance))
            if distance <= bow.arc_max_range * execution::bow_range_mult(world, own.pos, pos) =>
        {
            pos - own.pos
        }
        _ => source - own.pos,
    };
    Some(Command {
        face,
        mv: (source - own.pos).normalize_or_zero(),
        ..Command::default()
    })
}

/// The policy target, shot as execution: kind by lane and range, aim
/// led by draw plus flight, kite while recovering, spacing kept. No
/// post behind the shields is sought: placement is the commander's.
/// `None` when no safe shot exists.
#[allow(clippy::too_many_arguments)]
fn archer_shoot(
    world: &World,
    own: &Fighter,
    mind: &mut Mind,
    skill: f32,
    id: FighterId,
    pos: Vec2,
    vel: Vec2,
    distance: f32,
) -> Option<Command> {
    let bow = world.tuning.bow(own.troop)?;
    let anyway = world.fire_anyway(own.side, own.troop);
    let free = matches!(own.stance, Stance::Ready | Stance::Guarding);
    let ready = free && own.shot_left == 0;
    let drawing = matches!(own.stance, Stance::Drawing { .. });
    // Shot selection (M6 playtest fixes): direct flat when the lane
    // is clear and the cluster is not worth an arc; arcing when the
    // lane is blocked, the target is past flat range, or the
    // cluster value beats the direct shot. Any body blocks the
    // lane, friend or enemy. The arc's stamina and cooldown gate
    // it, so arcing is a choice with a price, not the default.
    let rows = world.tuning.archery;
    let lane_blocked = world.fighters.iter().any(|f| {
        f.id != own.id
            && f.id != id
            && f.stance != Stance::Down
            && execution::in_lane_width(own.pos, pos, f.pos, rows.lane_width_metres)
    });
    let friend_in_lane = world.fighters.iter().any(|f| {
        f.side == own.side
            && f.id != own.id
            && f.stance != Stance::Down
            && execution::in_lane_width(own.pos, pos, f.pos, rows.lane_width_metres)
    });
    let profile = crate::skills::profile(&own.skills, own.level);
    let scatter_mult = if own.order_buff {
        world.tuning.orders.archer_volley_scatter_mult
    } else {
        rows.arc_scatter_mult
    };
    let scatter = crate::arrows::arc_scatter(
        &bow,
        distance,
        own.stats.arc_scatter_mult * scatter_mult,
        0.012,
    );
    let friend_at_risk = world.fighters.iter().any(|f| {
        f.side == own.side
            && f.id != own.id
            && f.stance != Stance::Down
            && f.pos.distance(pos) <= rows.friend_risk_scatter_share * scatter
    });
    let cluster = world
        .fighters
        .iter()
        .filter(|f| {
            f.side != own.side
                && f.stance != Stance::Down
                && !f.routed
                && f.pos.distance(pos) <= rows.arc_cluster_radius
        })
        .count();
    let (arc_arrows, arc_share) = if own.order_buff {
        (
            world.tuning.orders.archer_volley_arrows,
            world.tuning.orders.archer_volley_damage_share,
        )
    } else {
        (rows.arc_multishot_count, rows.arc_arrow_damage_share)
    };
    let arc_value = f32::from(
        u16::try_from(cluster)
            .unwrap_or(u16::MAX)
            .min(arc_arrows.max(1)),
    ) * arc_share
        * rows.arc_hit_share;
    // Terrain (M8 part 4): height stretches both ranges, a flat
    // shot needs sight past walls and buildings, and an arc needs
    // its apex over them. A wall-hidden man is an arc target, not
    // a flat one, and a man neither shot reaches is no shot.
    let range_mult = execution::bow_range_mult(world, own.pos, pos);
    let flat_range = own.stats.arrow_range * range_mult;
    let arc_max_range = bow.arc_max_range * range_mult;
    let flat_clear = execution::flat_shot_clear(world, own.pos, pos);
    let flat_ok = distance <= flat_range && (!friend_in_lane || anyway) && flat_clear;
    let lane_clear = flat_ok && !lane_blocked;
    let arc_cost = rows.arc_stamina
        * world
            .tuning
            .orders
            .stamina_share(own.order_buff, own.squad_coherence);
    let arc_ready = own.arc_left == 0 && own.stamina >= arc_cost;
    let arc_ok = distance >= bow.arc_min_range
        && distance <= arc_max_range
        && execution::arc_shot_clear(world, own.pos, pos)
        && (!friend_at_risk || anyway)
        && arc_ready;
    let arcing = if lane_clear && arc_value <= rows.direct_expected_share {
        false
    } else if arc_ok
        && (lane_blocked
            || !flat_clear
            || distance > flat_range
            || arc_value > rows.direct_expected_share)
    {
        true
    } else if flat_ok {
        false
    } else {
        return None;
    };
    mind.target = Some(id);
    if ready {
        // Rolled once per shot: worse at range, against movement, and
        // without skill. Held through the draw, so re-aiming tracks
        // the target, not the error.
        let spread =
            (0.004 + 0.02 * (1.0 - skill) + vel.length() * 0.002) * own.stats.flat_spread_mult;
        mind.aim_error = mind.dice.range(-spread, spread);
    }
    // Deadeye waits for full draw and a held beat; Skirmisher looses
    // partials on the move; plain archers loose at full draw. An arcing
    // shot also waits for its ring to sweep out to the target: loosing
    // earlier lands near, however good the aim.
    let path_want = match profile.path {
        crate::skills::ArcherPath::Deadeye => own.stats.draw_steps + 4,
        crate::skills::ArcherPath::Skirmisher => own.stats.draw_steps * 3 / 5,
        _ => own.stats.draw_steps,
    };
    let sweep_want = if arcing {
        crate::arrows::arc_sweep_steps_to(&bow, own.stats.arc_sweep_steps, distance, arc_max_range)
    } else {
        0
    };
    let drawn_now = match own.stance {
        Stance::Drawing { drawn, .. } => drawn,
        _ => 0,
    };
    let draw_left = f32::from(path_want.max(sweep_want).saturating_sub(drawn_now));
    let flight = if arcing {
        f32::from(bow.arc_flight_steps)
    } else {
        distance / bow.flat_speed * f32::from(STEPS_PER_SECOND)
    };
    let lead = (draw_left + flight) / f32::from(STEPS_PER_SECOND);
    let predicted = pos + vel * lead;
    let aim_at =
        predicted + (predicted - own.pos).normalize_or_zero().perp() * distance * mind.aim_error;
    // Shoot and scoot: a bow is planted while drawing, so the gap is
    // bought back while recovering. Drawing with a warrior inside
    // 5.5 m is how archers die mid-draw; keep giving ground instead.
    let nearest_enemy = world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && f.stance != Stance::Down)
        .map(|f| own.pos.distance(f.pos))
        .fold(f32::MAX, f32::min);
    let scoot = ready && nearest_enemy < 5.5 && vel.length() > 0.5;
    let mv = if drawing {
        Vec2::ZERO
    } else if scoot || (!ready && nearest_enemy < 16.0) {
        // Kite: straight back from the nearest threat, spacing kept.
        let threat = world
            .fighters
            .iter()
            .filter(|f| f.side != own.side && f.stance != Stance::Down)
            .min_by(|a, b| own.pos.distance(a.pos).total_cmp(&own.pos.distance(b.pos)));
        match threat {
            Some(_th) => {
                let slot = execution::dressed_slot(world, own);
                if slot.distance(own.pos) > 0.4 {
                    execution::correction_mv(world, own, slot)
                } else {
                    Vec2::ZERO
                }
            }
            None => Vec2::ZERO,
        }
    } else {
        // Hold the dressed slot between shots; advancing is the
        // purpose gate's job, not the bow's.
        execution::correction_mv(world, own, execution::dressed_slot(world, own))
    };
    let drawn = drawn_now;
    // The aim caps the sweep at the predicted target, so holding past
    // the sweep's arrival only builds draw; release when both are done.
    let want = if arcing {
        path_want.max(crate::arrows::arc_sweep_steps_to(
            &bow,
            own.stats.arc_sweep_steps,
            own.pos.distance(aim_at),
            arc_max_range,
        ))
    } else {
        path_want
    };
    Some(Command {
        face: aim_at - own.pos,
        mv: if drawing && profile.move_draw_share < 0.3 {
            Vec2::ZERO
        } else {
            mv
        },
        shoot_pressed: ready && !scoot,
        shoot_held: drawing && drawn < want,
        arcing,
        aim: aim_at - own.pos,
        // Her shot, her target: the personal-shot verb, same as the
        // player's, so the squad accounts for the claim instead of
        // every bow chasing it. A draw re-aimed by the spread cap
        // (the whole squad claimed on one step, then the over-cap
        // bows were moved on) reports the new target the same way:
        // re-aiming a drawn shot is the same shot, and without it
        // the claim stays on the first man for the whole draw.
        verb: ((ready && !scoot)
            || (drawing && world.squad_of(own.id).is_some() && world.claim_of(own.id) != Some(id)))
        .then_some(Verb::PersonalShot {
            target: Some(id),
            arcing,
        }),
        ..Command::default()
    })
}
