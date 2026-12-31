//! Line fights: engagement, nerve and ground. Only scenarios that ask for
//! a line fight use these, so duels and M1-M3 fights are untouched.
//!
//! Engagement makes position costly: in contact, giving ground is slow
//! and invites an opportunity hit, so commitment, flanks and reserves
//! mean something. Nerve makes battles end by rout, not only by bodies.
//! Hold-ground makes where you stand a way to win.

use crate::combat::Event;
use crate::company::{AuraField, AuraSourceId};
use crate::fighter::{Side, Stance};
use crate::scenario::Objective;
use crate::stats::aura::{self, AuraTuning, ResolvedAura};
use crate::stats::aura_source_for;
use crate::world::World;

pub fn update(world: &mut World, events: &mut Vec<Event>) {
    if !world.line_fight && world.objective == Objective::None {
        return;
    }
    // Every number below is tuning data (M5 part 1), at the values the
    // literals here used to carry.
    let nerve = world.tuning.nerve;
    let snapshot = engagement(world);
    // Aura fields (M6 part 4): sources derived from standing troops,
    // one per troop, spent here on nerve recovery. Rows are the
    // defaults until the coordinator moves them into `Tuning`.
    let aura_tuning = AuraTuning::default();
    let sources: Vec<ResolvedAura> = world
        .fighters
        .iter()
        .filter(|f| f.stance != Stance::Down)
        .filter_map(|f| {
            aura_source_for(
                AuraSourceId(f.id.0),
                f.id,
                f.abilities,
                f.level,
                &f.skills,
                &aura_tuning,
            )
            .map(|source| ResolvedAura {
                source,
                pos: f.pos,
                side: f.side,
            })
        })
        .collect();
    // Nerve shocks from this step's events, applied by proximity.
    let mut shocks: Vec<(glam::Vec2, Side, f32)> = Vec::new();
    // Source-loss dips: a fallen aura source costs its side one capped
    // dip across its reach, on top of the ordinary fall shock. The
    // latency spike half lives in `aura::AuraEngine` (parts 2/5 own
    // the tick loop state it needs).
    let mut dips: Vec<(glam::Vec2, Side, f32, f32, f32)> = Vec::new();
    for e in events.iter() {
        if let Event::Fell { who, .. } = e
            && let Some(f) = world.fighters.iter().find(|f| f.id == *who)
        {
            shocks.push((
                f.pos,
                f.side,
                nerve.shock_base + nerve.shock_per_level * f32::from(f.level),
            ));
            if let Some(source) = aura_source_for(
                AuraSourceId(f.id.0),
                f.id,
                f.abilities,
                f.level,
                &f.skills,
                &aura_tuning,
            ) {
                dips.push((
                    f.pos,
                    f.side,
                    aura_tuning.shock_dip(),
                    source.radius,
                    source.falloff,
                ));
            }
        }
    }
    // Local odds and flank pressure, sampled from positions every sixth
    // step (nerve is slow; the crowd budget is not).
    if !world
        .tick
        .is_multiple_of(u32::from(nerve.sample_every.max(1)))
        && shocks.is_empty()
    {
        // Still check rout/objective below with current nerve.
    } else {
        let fields: Vec<AuraField> = world
            .fighters
            .iter()
            .map(|f| aura::field_for(f.id, f.pos, f.side, &sources, &aura_tuning))
            .collect();
        nerve_sample(world, &snapshot, &shocks, &dips, &fields, events);
    }
    // Rout victory: a side whose standing fighters are mostly routed has lost.
    for side in [Side::Blue, Side::Red] {
        let up: Vec<_> = world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down)
            .collect();
        if up.len() >= usize::from(nerve.rout_min_standing) {
            let routed = up.iter().filter(|f| f.routed).count();
            if routed * 100 >= up.len() * usize::from(nerve.rout_share_percent) {
                world.rout_winner = Some(match side {
                    Side::Blue => Side::Red,
                    Side::Red => Side::Blue,
                });
            }
        }
    }
    // Hold ground: uncontested presence in the ring banks time.
    if let Objective::HoldGround {
        center,
        radius,
        hold_steps,
    } = world.objective
    {
        let mut present = [0u32; 2];
        for f in world
            .fighters
            .iter()
            .filter(|f| f.stance != Stance::Down && !f.routed)
        {
            if f.pos.distance(center) <= radius {
                present[usize::from(f.side == Side::Red)] += 1;
            }
        }
        for side in 0..2 {
            if present[side] > 0 && present[1 - side] == 0 {
                world.hold_ticks[side] += 1;
                if world.hold_ticks[side] >= hold_steps {
                    world.objective_winner = Some(if side == 0 { Side::Blue } else { Side::Red });
                }
            }
        }
    }
}

/// One nerve sample: local odds and flank pressure from the snapshot,
/// shocks by proximity, recovery, rout and rally.
fn nerve_sample(
    world: &mut World,
    snapshot: &[(Side, glam::Vec2, bool, u8)],
    shocks: &[(glam::Vec2, Side, f32)],
    dips: &[(glam::Vec2, Side, f32, f32, f32)],
    fields: &[AuraField],
    events: &mut Vec<Event>,
) {
    let nerve = world.tuning.nerve;
    let counts: Vec<(f32, f32, bool)> = world
        .fighters
        .iter()
        .map(|f| {
            let mut friends = 0.0;
            let mut enemies = 0.0;
            let mut behind = false;
            for (side, pos, up, level) in snapshot {
                if !up || pos.distance(f.pos) > nerve.odds_radius {
                    continue;
                }
                if *side == f.side {
                    friends += 1.0 + f32::from(*level) * nerve.level_weight;
                } else {
                    enemies += 1.0 + f32::from(*level) * nerve.level_weight;
                    if (*pos - f.pos).normalize_or_zero().dot(f.facing) < nerve.behind_dot {
                        behind = true;
                    }
                }
            }
            (friends, enemies, behind)
        })
        .collect();
    for (i, f) in world.fighters.iter_mut().enumerate() {
        if f.stance == Stance::Down {
            continue;
        }
        for (pos, side, amount) in shocks {
            if *side == f.side && pos.distance(f.pos) <= nerve.shock_radius {
                f.nerve -= amount * (1.0 - pos.distance(f.pos) / nerve.shock_falloff);
            }
        }
        for (pos, side, dip, radius, falloff) in dips {
            if *side == f.side {
                f.nerve -= dip * aura::strength_at(pos.distance(f.pos), *radius, *falloff);
            }
        }
        let (friends, enemies, behind) = counts[i];
        if enemies > friends + nerve.outnumbered_by {
            f.nerve -= nerve.outnumbered_rate * (enemies - friends - nerve.outnumbered_by);
        }
        if behind && f.engaged {
            f.nerve -= nerve.behind_rate;
        }
        if f.health < nerve.low_health {
            f.nerve -= nerve.low_health_rate;
        }
        // Recovery away from contact, faster behind friends; the aura
        // nerve channel multiplies every recovery rate (up to +50% at
        // one full source), never the pool itself.
        let field = &fields[i];
        if !f.engaged && enemies <= friends + 1.0 {
            let base = if f.routed {
                nerve.routed_recovery_rate
            } else {
                nerve.recovery_rate
            };
            f.nerve += aura::nerve_recovery(base, field);
        }
        if friends >= nerve.friends_steady {
            f.nerve += aura::nerve_recovery(nerve.friends_rate, field);
        }
        f.nerve = f.nerve.clamp(0.0, f.stats.nerve);
        if !f.routed && f.nerve <= nerve.rout_at * f.stats.nerve / nerve.pool {
            f.routed = true;
            events.push(Event::Routed { who: f.id });
        } else if f.routed && f.nerve >= nerve.rally_at * f.stats.nerve / nerve.pool && !f.engaged {
            f.routed = false;
            events.push(Event::Rallied { who: f.id });
        }
    }
}

/// Engagement: an enemy within reach-and-a-step pins you to the fight.
fn engagement(world: &mut World) -> Vec<(Side, glam::Vec2, bool, u8)> {
    let snapshot: Vec<(Side, glam::Vec2, bool, u8)> = world
        .fighters
        .iter()
        .map(|f| (f.side, f.pos, f.stance != Stance::Down, f.level))
        .collect();
    for (i, f) in world.fighters.iter_mut().enumerate() {
        if f.stance == Stance::Down {
            f.engaged = false;
            continue;
        }
        let radius = world.tuning.engagement.radius;
        f.engaged = snapshot.iter().enumerate().any(|(j, (side, pos, up, _))| {
            j != i && *up && *side != f.side && pos.distance_squared(f.pos) <= radius * radius
        });
        f.opportunity_left = f.opportunity_left.saturating_sub(1);
    }
    snapshot
}
