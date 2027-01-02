//! Arrows: one general projectile, so a bolt can reuse it later. Flat shots fly
//! straight and the first body stops them; arcing shots fly over everyone and
//! hit only where they land, scatter included.

use crate::breath::VerbBook;
use crate::combat::{self, Caught, Event};
use crate::dice::Dice;
use crate::fighter::{AttackKind, FighterId, Side, Stance};
use crate::troops::troop;
use crate::tuning::Tuning;
use crate::world::{STEPS_PER_SECOND, World};
use glam::Vec2;

pub mod aim;
mod flight;
mod preview;
use flight::fly;
#[cfg(test)]
use flight::land;
use preview::arc_centre;
pub use preview::{arc_sweep_steps_to, preview_shot};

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
    /// Radius of an arc's circle; 0 for a flat shot.
    pub scatter: f32,
    /// Whole width of a flat shot's cone, in radians; 0 for an arc.
    pub cone: f32,
    pub flight_steps: u16,
    pub fraction: f32,
}

/// The flat range of a shot from `pos` aimed at `aim` (an offset;
/// zero aims ahead at the sheet's range): the sheet's range scaled
/// by height above the aimed ground, `Terrain::range_mult` — the
/// same relative rule targeting reads to the target's own ground
/// (`execution::bow_range_mult`), so a target the bow calls in
/// range is in range of the arrow, and preview, flight and
/// targeting cannot disagree. Both on level 2 is the sheet's
/// range; down two levels reaches a fifth further. No terrain is
/// the sheet's range exactly.
fn flat_range(
    terrain: Option<&crate::terrain::Terrain>,
    pos: Vec2,
    facing: Vec2,
    aim: Vec2,
    base: f32,
) -> f32 {
    let aimed = if aim == Vec2::ZERO {
        pos + facing * base
    } else {
        pos + aim
    };
    base * terrain.map_or(1.0, |terrain| terrain.range_mult(pos, aimed))
}

/// Looses finished draws and flies every arrow one step, after melee,
/// reading brace windows from the verb book: a braced shield stops a
/// volley at the brace share, in the window.
pub(crate) fn loose_and_fly_verbs(world: &mut World, book: VerbBook<'_>, events: &mut Vec<Event>) {
    let carried = world.tuning.classes.archer.bow.arrows;
    // Low is the scavenge threshold, one number for seeking and for
    // walk-over pickup, so an archer never walks to arrows she
    // would then refuse to pick up.
    let low = world.tuning.archery.scavenge_below_arrows;
    for i in 0..world.fighters.len() {
        let f = &world.fighters[i];
        if !troop(f.troop).has_bow || f.stance == Stance::Down || f.arrows_left > low {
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
        let cap = carried.max(f.stats.archer.arrows);
        if f.arrows_left >= cap || f.arrows_left > low {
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
        // A broken archer and a decided battle loose nothing, the
        // same for a possessed bow as for the AI: the draw is let
        // down, no arrow spent, however the hold was released.
        if world.is_over() || world.fighters[i].routed {
            world.fighters[i].stance = Stance::Ready;
            continue;
        }
        let command = crate::command::of(&world.commands_snapshot, world.fighters[i].id);
        let profile = world.fighters[i].stats.archer;
        let full = world.fighters[i].stats.draw_steps;
        // Past full draw every step is held, but a walking archer steadies
        // only for her walking share of them.
        let past_full = drawn >= full;
        let was_held = held;
        let held = if past_full {
            held.saturating_add(1)
        } else {
            held
        };
        let share = profile.move_draw_share;
        let steadies = !past_full
            || command.mv == Vec2::ZERO
            || (f32::from(held) * share).floor() > (f32::from(was_held) * share).floor();
        let drawn = if steadies {
            drawn.saturating_add(1)
        } else {
            drawn
        };
        // Waiting at full draw costs stamina.
        if past_full {
            let f = &mut world.fighters[i];
            f.stamina = (f.stamina - profile.hold_drain_per_step).max(0.0);
            f.since_stamina_use = 0;
        }
        let min_draw = (full / 4).max(8);
        let release = (drawn >= min_draw && !command.shoot_held && drawn > 1)
            || held >= 240
            || (past_full && world.fighters[i].stamina <= 0.0);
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
        let (buff, coherence, arrows_left) = (f.order_buff, f.squad_coherence, f.arrows_left);
        // The aim, taken before the arc is paid for: what the preview showed.
        let half_cone = aim::cone(world, f, drawn) / 2.0;
        let arc = arcing.then(|| {
            let (centre, aimed) = arc_centre(
                pos,
                facing,
                aim,
                &bow,
                stats.arc_sweep_steps,
                drawn,
                world.terrain.as_ref(),
            );
            (centre, aim::circle(world, f, &bow, drawn, aimed))
        });
        // Shot pricing (M6 playtest fixes): an arc is a multishot of
        // several arrows at a damage share each, paid in arrows,
        // stamina and arc cooldown, so one bow cannot kite twenty by
        // arcing. A compliant archer's arc is the volley unlock: more
        // arrows, tighter scatter, shorter cooldown. A direct shot
        // is a basic action and takes the orders damage buff.
        let volley = arcing && buff;
        let (wanted, arrow_share, cooldown_share) = if volley {
            (
                tuning.orders.archer_volley_arrows,
                tuning.orders.archer_volley_damage_share,
                tuning.orders.archer_volley_cooldown_share,
            )
        } else if arcing {
            (
                tuning.archery.arc_multishot_count,
                tuning.archery.arc_arrow_damage_share,
                1.0,
            )
        } else {
            (stats.multishot_count, 1.0, 1.0)
        };
        let damage_mult = damage_mult
            * arrow_share
            * if arcing {
                1.0
            } else {
                tuning.orders.damage_mult(buff, coherence)
            };
        // A multishot pays an arrow each; a short quiver looses what it has.
        let count = wanted.max(1).min(arrows_left).max(1);
        world.fighters[i].arrows_left -= count;
        world.fighters[i].shot_left = stats.refire_steps;
        if arcing {
            let cost = tuning.archery.arc_stamina * tuning.orders.stamina_share(buff, coherence);
            let exhausted = world.fighters[i].stamina < cost;
            let paid = cost.min(world.fighters[i].stamina);
            world.fighters[i].stamina -= paid;
            if paid > 0.0 {
                world.fighters[i].since_stamina_use = 0;
            }
            let cooldown = f32::from(tuning.archery.arc_cooldown_steps)
                * cooldown_share
                * if exhausted {
                    tuning.archery.arc_exhausted_cooldown_mult
                } else {
                    1.0
                };
            world.fighters[i].arc_left = cooldown.round().clamp(0.0, 3600.0) as u16;
        }
        world.shots += 1;
        events.push(Event::Shot { who: id, arcing });
        // The ground she stands on (M8 part 4): arrows leave from
        // its height, and a flat shot flies by height above the
        // aimed ground (`flat_range`, the targeting rule). No
        // terrain is ground 0 and the sheet's own range, exactly
        // the shot there has always been.
        let ground = world
            .terrain
            .as_ref()
            .map_or(0.0, |terrain| terrain.ground_metres(pos));
        let flat_range = flat_range(world.terrain.as_ref(), pos, facing, aim, stats.arrow_range);
        let mut dice =
            Dice::new(world.seed ^ world.shots.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xA11CE);
        for n in 0..count {
            // Fanned evenly about the aim; one arrow is centred.
            let fan = (f32::from(n) - f32::from(count - 1) / 2.0) * stats.multishot_spread;
            let error = dice.range(-half_cone, half_cone);
            if let Some((centre, scatter)) = arc {
                let centre = pos + (centre - pos).rotate(Vec2::from_angle(fan));
                let angle = dice.range(0.0, std::f32::consts::TAU);
                let radius = scatter * dice.range(0.0, 1.0).sqrt();
                let landing = centre + Vec2::from_angle(angle) * radius;
                world.projectiles.push(Projectile {
                    by: id,
                    side,
                    pos,
                    height: ground,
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
                let flight = (flat_range / speed * f32::from(STEPS_PER_SECOND)) as u16;
                let dir = facing.rotate(Vec2::from_angle(error + fan));
                world.projectiles.push(Projectile {
                    by: id,
                    side,
                    pos,
                    height: ground + crate::terrain::ARROW_HEIGHT_METRES,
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
        // No pressure, which the preview and the loose would both read.
        world.fighters[1].pos = world.fighters[i].pos + Vec2::new(60.0, 0.0);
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
        let rows = world.tuning.verbs;
        loose_and_fly_verbs(
            &mut world,
            VerbBook {
                states: &[],
                rows: &rows,
            },
            &mut events,
        );
        // The middle one of the three: the others fan off to either side.
        let arrow = world.projectiles.get(1).expect("arrows loosed");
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
        // Fully aimed: 0.42 m at 30 m, in a straight line with the range.
        for (shot, want) in [(near, 0.168), (mid, 0.35), (far, 0.56)] {
            assert!((shot.scatter - want).abs() < 0.001, "{}", shot.scatter);
        }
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
                let rows = crate::breath::VerbTuning::default();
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

    #[test]
    fn an_arc_is_a_priced_multishot_and_a_volley_is_more() {
        for (buff, wanted) in [(false, 3u16), (true, 4u16)] {
            let scenario = by_name("duel").expect("scenario");
            let mut world = World::new(&scenario, Tuning::default(), 7);
            world.fighters[0].troop = crate::troops::TroopKind::Archer;
            world.fighters[0].arrows_left = 20;
            world.fighters[0].order_buff = buff;
            world.fighters[1].pos = world.fighters[0].pos + Vec2::new(60.0, 0.0);
            world.fighters[0].stance = Stance::Drawing {
                left: 0,
                arcing: true,
                aim: Vec2::new(25.0, 0.0),
                drawn: 200,
                held: 0,
            };
            let stamina = world.fighters[0].stamina;
            let mut events = Vec::new();
            let rows = world.tuning.verbs;
            loose_and_fly_verbs(
                &mut world,
                VerbBook {
                    states: &[],
                    rows: &rows,
                },
                &mut events,
            );
            assert_eq!(world.projectiles.len(), usize::from(wanted), "buff {buff}");
            assert_eq!(world.fighters[0].arrows_left, 20 - wanted, "ammo per arrow");
            assert!(world.fighters[0].stamina < stamina, "arc costs stamina");
            assert!(world.fighters[0].arc_left > 0, "arc cooldown set");
        }
    }

    /// Health a plain 25-damage arrow takes from a ready (not guarding)
    /// target at (10, 0), shot from `from_offset` relative to it.
    fn arrow_health_lost(
        kind: crate::troops::TroopKind,
        health: f32,
        facing: Vec2,
        from_offset: Vec2,
    ) -> f32 {
        let scenario = by_name("duel").expect("scenario");
        let mut world = World::new(&scenario, Tuning::default(), 7);
        world.fighters[1].troop = kind;
        world.fighters[1].pos = Vec2::new(10.0, 0.0);
        world.fighters[1].facing = facing;
        world.fighters[1].stance = Stance::Ready;
        world.fighters[1].health = health;
        let start = world.fighters[1].pos + from_offset;
        let who = world.fighters[1].id;
        let arrow = Projectile {
            by: world.fighters[0].id,
            side: world.fighters[0].side,
            pos: world.fighters[1].pos,
            height: 1.2,
            vel: (world.fighters[1].pos - start).normalize() * 30.0,
            arcing: false,
            landing: start,
            start,
            left: 10,
            flight: 10,
            level: 1,
            damage_mult: 1.0,
            damage: 25.0,
            guard_damage: 5.0,
            pierce_share: 0.0,
            stamina_refund: 0.0,
        };
        let tuning = world.tuning.clone();
        let rows = tuning.verbs;
        let mut events = Vec::new();
        land(
            &mut world,
            &tuning,
            VerbBook {
                states: &[],
                rows: &rows,
            },
            &arrow,
            who,
            &mut events,
        );
        health - world.fighters[1].health
    }

    #[test]
    fn armor_is_per_class_and_a_shield_only_plinks_from_the_front() {
        use crate::troops::TroopKind;
        // Light armor: a warrior facing the shot takes near a one-shot.
        let warrior =
            arrow_health_lost(TroopKind::Warrior, 100.0, Vec2::NEG_X, Vec2::new(-5.0, 0.0));
        assert!((warrior - 100.0).abs() < 0.01, "warrior front {warrior}");
        // Light armor: an archer facing the shot is nearly as exposed.
        let archer = arrow_health_lost(TroopKind::Archer, 80.0, Vec2::NEG_X, Vec2::new(-5.0, 0.0));
        assert!((archer - 60.0).abs() < 0.01, "archer front {archer}");
        // Heavy shield, not guarding: the front plinks, the flank is real.
        let shield_front =
            arrow_health_lost(TroopKind::Shield, 100.0, Vec2::NEG_X, Vec2::new(-5.0, 0.0));
        assert!(
            (shield_front - 8.75).abs() < 0.01,
            "shield front {shield_front}"
        );
        let shield_flank =
            arrow_health_lost(TroopKind::Shield, 100.0, Vec2::NEG_X, Vec2::new(0.0, 5.0));
        assert!(
            (shield_flank - 30.0).abs() < 0.01,
            "shield flank {shield_flank}"
        );
        assert!(shield_flank > shield_front * 3.0);
        // The rear takes the flank row too.
        let shield_rear =
            arrow_health_lost(TroopKind::Shield, 100.0, Vec2::NEG_X, Vec2::new(5.0, 0.0));
        assert!(
            (shield_rear - shield_flank).abs() < 0.01,
            "shield rear {shield_rear}"
        );
    }

    #[test]
    fn flat_range_is_height_above_the_aimed_ground_in_preview_and_flight() {
        // The targeting rule is relative: levels above the target.
        // Preview and flight must read the same rule, so two archers
        // both on level 2 shoot the sheet's 20 m, a level-0 archer
        // reaches 24 m down to level -2, and 16 m up to level 2.
        for (shooter, target, want) in [(2, 2, 20.0), (0, -2, 24.0), (2, 0, 24.0), (0, 2, 16.0)] {
            let scenario = by_name("duel").expect("scenario");
            let mut world = World::new(&scenario, Tuning::default(), 7);
            let mut terrain =
                crate::terrain::Terrain::new(2.0, 40, 12, crate::terrain::TerrainKind::Grass);
            // Shooter at (-20, 0), aimed ground at (2, 0).
            assert!(terrain.set_height(10, 6, shooter));
            assert!(terrain.set_height(21, 6, target));
            world.terrain = Some(terrain);
            world.fighters[0].troop = crate::troops::TroopKind::Archer;
            world.fighters[0].pos = Vec2::new(-20.0, 0.0);
            world.fighters[0].facing = Vec2::X;
            world.fighters[0].arrows_left = 20;
            world.fighters[1].pos = Vec2::new(60.0, 0.0);
            world.fighters[0].stance = Stance::Drawing {
                left: 0,
                arcing: false,
                aim: Vec2::new(22.0, 0.0),
                drawn: 200,
                held: 0,
            };
            let preview = preview_shot(&world, world.fighters[0].id).expect("preview");
            let preview_range = preview.landing.distance(preview.start);
            assert!(
                (preview_range - want).abs() < 0.01,
                "preview {shooter}->{target}: {preview_range}, want {want}"
            );
            let mut events = Vec::new();
            let rows = world.tuning.verbs;
            loose_and_fly_verbs(
                &mut world,
                VerbBook {
                    states: &[],
                    rows: &rows,
                },
                &mut events,
            );
            let arrow = world.projectiles.last().expect("arrow loosed");
            let flown = arrow.vel.length() * f32::from(arrow.flight) / f32::from(STEPS_PER_SECOND);
            assert!(
                (flown - want).abs() < 0.6,
                "flight {shooter}->{target}: {flown}, want {want}"
            );
        }
    }

    #[test]
    fn old_tuning_without_armor_rows_loads_neutral() {
        let text = Tuning::default()
            .to_ron()
            .lines()
            .filter(|line| !line.contains("arrow_mult_"))
            .collect::<Vec<_>>()
            .join("\n");
        let tuning = Tuning::from_ron(&text).expect("old tuning loads");
        for kind in crate::troops::TroopKind::ALL {
            assert_eq!(tuning.class(kind).arrow_mult_front, 1.0);
            assert_eq!(tuning.class(kind).arrow_mult_flank, 1.0);
        }
    }
}
