//! Line fights: engagement, nerve and ground. Only scenarios that ask for
//! a line fight use these, so duels and M1-M3 fights are untouched.
//!
//! Engagement makes position costly: in contact, giving ground is slow
//! and invites an opportunity hit, so commitment, flanks and reserves
//! mean something. Nerve makes battles end by rout, not only by bodies.
//! Hold-ground makes where you stand a way to win.

use crate::combat::Event;
use crate::fighter::{Side, Stance};
use crate::scenario::Objective;
use crate::world::World;

pub fn update(world: &mut World, events: &mut Vec<Event>) {
    if !world.line_fight && world.objective == Objective::None {
        return;
    }
    let snapshot = engagement(world);
    // Nerve shocks from this step's events, applied by proximity.
    let mut shocks: Vec<(glam::Vec2, Side, f32)> = Vec::new();
    for e in events.iter() {
        if let Event::Fell { who, .. } = e
            && let Some(f) = world.fighters.iter().find(|f| f.id == *who)
        {
            shocks.push((f.pos, f.side, 7.0 + f32::from(f.level)));
        }
    }
    // Local odds and flank pressure, sampled from positions every sixth
    // step (nerve is slow; the crowd budget is not).
    if world.tick % 6 != 0 && shocks.is_empty() {
        // Still check rout/objective below with current nerve.
    } else {
        let counts: Vec<(f32, f32, bool)> = world
            .fighters
            .iter()
            .map(|f| {
                let mut friends = 0.0;
                let mut enemies = 0.0;
                let mut behind = false;
                for (side, pos, up, level) in &snapshot {
                    if !up || pos.distance(f.pos) > 9.0 {
                        continue;
                    }
                    if *side == f.side {
                        friends += 1.0 + f32::from(*level) * 0.15;
                    } else {
                        enemies += 1.0 + f32::from(*level) * 0.15;
                        if (*pos - f.pos).normalize_or_zero().dot(f.facing) < -0.35 {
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
            for (pos, side, amount) in &shocks {
                if *side == f.side && pos.distance(f.pos) <= 10.0 {
                    f.nerve -= amount * (1.0 - pos.distance(f.pos) / 14.0);
                }
            }
            let (friends, enemies, behind) = counts[i];
            if enemies > friends + 3.0 {
                f.nerve -= 0.33 * (enemies - friends - 3.0);
            }
            if behind && f.engaged {
                f.nerve -= 0.54;
            }
            if f.health < 30.0 {
                f.nerve -= 0.18;
            }
            // Recovery away from contact, faster behind friends; champions steady.
            if !f.engaged && enemies <= friends + 1.0 {
                f.nerve += if f.routed { 0.60 } else { 0.27 };
            }
            if friends >= 6.0 {
                f.nerve += 0.12;
            }
            f.nerve = f.nerve.clamp(0.0, f.stats.nerve);
            if !f.routed && f.nerve <= 18.0 * f.stats.nerve / 100.0 {
                f.routed = true;
                events.push(Event::Routed { who: f.id });
            } else if f.routed && f.nerve >= 55.0 * f.stats.nerve / 100.0 && !f.engaged {
                f.routed = false;
                events.push(Event::Rallied { who: f.id });
            }
        }
    }
    // Rout victory: a side whose standing fighters are mostly routed has lost.
    for side in [Side::Blue, Side::Red] {
        let up: Vec<_> = world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down)
            .collect();
        if up.len() >= 8 {
            let routed = up.iter().filter(|f| f.routed).count();
            if routed * 5 >= up.len() * 3 {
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
        f.engaged = snapshot.iter().enumerate().any(|(j, (side, pos, up, _))| {
            j != i && *up && *side != f.side && pos.distance_squared(f.pos) <= 5.29
        });
        f.opportunity_left = f.opportunity_left.saturating_sub(1);
    }
    snapshot
}
