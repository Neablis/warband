//! Individual execution (M6 part 5): how a soldier carries out its
//! squad's order, at its execution quality. Commands choose purpose,
//! assignment (target policy and claimed targets) divides work, and
//! this layer executes: spacing, facing, lane discipline, verb timing,
//! local target choice within policy, and anchor re-dressing after
//! casualties. Nothing here invents a purpose: with no order a squad
//! holds its anchor, archers placed in front die in front, and the
//! macro intelligence that chose purpose for individuals (shield
//! protect assignments, archer target scoring, behind-the-line posts,
//! scavenging, objective-seeking) is gone, not renamed.

use glam::Vec2;

use crate::company::{SquadOrder, Verb};
use crate::fighter::{Fighter, FighterId, Stance};
use crate::stats::aura;
use crate::troops::troop;
use crate::world::World;

/// What an executing order asks of an individual, in purpose terms.
/// Toggles ride beside the movement order and never replace it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    /// Dress at the anchor and fight who comes within the leash.
    Hold,
    /// Move toward the enemy, keeping the dressed line, and fight in
    /// weapon range.
    Advance,
    /// Advance and chase: routed enemies are still the purpose, and
    /// the dash verb closes the last metres.
    Charge,
    /// Give ground facing the enemy, fighting only in reach.
    FallBack,
}

/// The purpose an executing squad order carries.
pub fn purpose(order: SquadOrder) -> Purpose {
    match order {
        SquadOrder::MoveTo(_) | SquadOrder::HoldRank => Purpose::Hold,
        SquadOrder::Advance => Purpose::Advance,
        SquadOrder::Charge => Purpose::Charge,
        SquadOrder::FallBack => Purpose::FallBack,
        SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_) => Purpose::Hold,
    }
}

/// Where `own` dresses in its squad's anchor now: standing members in
/// member order spread across the ordered width, so after a casualty
/// the survivors re-dress to the same width instead of leaving a gap
/// where the fallen stood. No squad, or a widthless anchor, dresses
/// at home.
pub fn dressed_slot(world: &World, own: &Fighter) -> Vec2 {
    let Some(squad_id) = world.squad_of(own.id) else {
        return own.home;
    };
    let Some(squad) = world.squad(squad_id) else {
        return own.home;
    };
    if squad.anchor.width <= 0.0 {
        return own.home;
    }
    let standing: Vec<FighterId> = squad
        .members
        .iter()
        .copied()
        .filter(|id| {
            world
                .fighters
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .is_some_and(|f| f.stance != Stance::Down)
        })
        .collect();
    let Some(index) = standing.iter().position(|id| *id == own.id) else {
        return own.home;
    };
    let share = if standing.len() > 1 {
        index as f32 / (standing.len() - 1) as f32 - 0.5
    } else {
        0.0
    };
    let facing = squad.anchor.facing.normalize_or_zero();
    let facing = if facing == Vec2::ZERO {
        Vec2::X
    } else {
        facing
    };
    squad.anchor.pos + facing.perp() * (share * squad.anchor.width)
}

/// The walk that corrects toward the dressed slot, at the correction
/// channel's pace: unaided at the tuning row's share of walk speed,
/// up to full pace inside a full aura. This is formation quality as
/// steering, not slot-chasing: the slot is recomputed from who stands.
pub fn correction_mv(world: &World, own: &Fighter, slot: Vec2) -> Vec2 {
    let to_slot = slot - own.pos;
    let distance = to_slot.length();
    if distance < 0.05 {
        return Vec2::ZERO;
    }
    let field = world.aura_field(own.id);
    let rate =
        aura::correction_rate(world.tuning.execution.correction_rate, &field).clamp(0.0, 1.0);
    // Full correction pace far from the slot, easing in close so the
    // line settles instead of oscillating through it.
    let pace = rate * distance.min(1.0);
    to_slot.normalize_or_zero() * pace
}

/// Whether a holding soldier steps out for this enemy: inside the
/// leash from its dressed slot, or already in danger reach of itself.
/// Past the leash the enemy is the commander's problem, not a chase
/// the soldier invents.
pub fn within_leash(world: &World, own: &Fighter, slot: Vec2, enemy_pos: Vec2) -> bool {
    enemy_pos.distance(slot) <= world.tuning.execution.leash_metres
        || enemy_pos.distance(own.pos) <= world.tuning.heavy.reach + world.tuning.body_radius + 0.2
}

/// A push away from allies crowding within arm's reach and a bit:
/// soldiers who clump share one lane and one landing ring.
pub fn spacing(world: &World, own: &Fighter) -> Vec2 {
    let mut push = Vec2::ZERO;
    for f in world
        .fighters
        .iter()
        .filter(|f| f.side == own.side && f.id != own.id && f.stance != Stance::Down)
    {
        let apart = own.pos.distance(f.pos);
        if apart < 1.8 && apart > 0.01 {
            push += (own.pos - f.pos).normalize_or_zero() * (1.8 - apart);
        }
    }
    push.clamp_length_max(1.0)
}

/// Whether `at` stands in the lane from `from` to `to`, close enough
/// to be hit.
pub fn in_lane(from: Vec2, to: Vec2, at: Vec2) -> bool {
    let step = to - from;
    let length2 = step.length_squared();
    if length2 == 0.0 {
        return false;
    }
    let t = (at - from).dot(step) / length2;
    (0.05..0.95).contains(&t) && (from + step * t).distance(at) <= 0.7
}

/// The local target choice within policy. `policy` is the squad's
/// policy target with claimed-target accounting applied (for the
/// nearest policy the caller passes the stickiness-kept nearest, so
/// policy does not repeal target stickiness). `off_policy` is the
/// caller's discipline roll for this think: false takes policy, true
/// breaks it for the nearest enemy at a positional price. Returns the
/// chosen enemy and whether the choice broke policy.
pub fn choose_target(
    policy: Option<FighterId>,
    nearest: Option<FighterId>,
    off_policy: bool,
) -> (Option<FighterId>, bool) {
    match (policy, nearest) {
        (Some(policy), Some(nearest)) if off_policy && policy != nearest => (Some(nearest), true),
        (Some(policy), _) => (Some(policy), false),
        (None, nearest) => (nearest, false),
    }
}

/// The share of target choices that break policy for this fighter:
/// the tuning row divided by the discipline channel.
pub fn off_policy_share(world: &World, own: &Fighter) -> f32 {
    if !world.ablations.policy {
        return 0.0;
    }
    let field = world.aura_field(own.id);
    aura::discipline_swap_share(world.tuning.execution.off_policy_share, &field).clamp(0.0, 1.0)
}

/// Verb timing: the timed individual action this moment calls for, if
/// any. The same verbs, costs and cooldowns the player has
/// (invariant 3); the kit gate is a property, never a class name.
/// `closing` is whether the order or intent is taking this fighter
/// into the enemy now.
pub fn verb_for(
    world: &World,
    own: &Fighter,
    enemy_pos: Vec2,
    enemy_distance: f32,
    enemy_stance: Stance,
    purpose: Purpose,
    closing: bool,
) -> Option<Verb> {
    let rows = &world.tuning.verbs;
    let kit = troop(own.troop);
    let free = matches!(own.stance, Stance::Ready | Stance::Guarding);
    if !free || own.pinned_left > 0 {
        return None;
    }
    let toward = (enemy_pos - own.pos).normalize_or_zero();
    if kit.guard_stops_arrows {
        // Brace-pulse: a volley or a heavy is about to land on the
        // guard. Timing, not a wall held all day.
        let brace = Verb::BracePulse;
        if world.verb_cooldown(own.id, brace) == 0
            && own.stamina >= rows.brace_stamina
            && (arrow_imminent(world, own)
                || (matches!(
                    enemy_stance,
                    Stance::WindUp {
                        kind: crate::fighter::AttackKind::Heavy,
                        ..
                    }
                ) && enemy_distance
                    <= world.tuning.heavy.reach + world.tuning.body_radius + 0.5))
        {
            return Some(brace);
        }
        // Lane-shove: two or more enemies in the lane, or one winding
        // up a heavy in it. Opens the lane for whoever stands behind.
        let lane = Verb::LaneShove { dir: toward };
        if world.verb_cooldown(own.id, lane) == 0 && own.stamina >= rows.lane_stamina {
            let reach = rows.lane_reach + world.tuning.body_radius;
            let in_lane_count = world
                .fighters
                .iter()
                .filter(|f| {
                    f.side != own.side
                        && f.stance != Stance::Down
                        && own.pos.distance(f.pos) <= reach
                        && crate::combat::within_arc(own.pos, toward, f.pos, rows.lane_arc_deg)
                })
                .count();
            let heavy_in_lane = matches!(
                enemy_stance,
                Stance::WindUp {
                    kind: crate::fighter::AttackKind::Heavy,
                    ..
                }
            ) && enemy_distance <= reach;
            if in_lane_count >= 2 || heavy_in_lane {
                return Some(lane);
            }
        }
    }
    if kit.has_heavy && closing {
        // Dash-strike: close the last metres and strike on arrival,
        // when the order is closing. A charge dashes to close; an
        // advance dashes only at a staggered or broken enemy.
        let dash = Verb::DashStrike { dir: toward };
        let quick_range = world.tuning.quick.reach + world.tuning.body_radius - 0.1;
        let dash_reach = rows.dash_distance + quick_range;
        // An advance dashes only at a true opening: dashing at every
        // recovery made eight recruits' dashes worth a champion
        // (measured: champion wins fell 289 to 193 of 400). A charge
        // dashes to close, as ordered.
        let enemy_open = matches!(
            enemy_stance,
            Stance::Staggered { .. } | Stance::Broken { .. }
        );
        if world.verb_cooldown(own.id, dash) == 0
            && own.stamina >= rows.dash_stamina + world.tuning.quick.stamina
            && enemy_distance > quick_range + 0.2
            && enemy_distance <= dash_reach
            && (purpose == Purpose::Charge || enemy_open)
        {
            return Some(dash);
        }
    }
    None
}

/// Whether an enemy arrow is about to arrive on this fighter.
fn arrow_imminent(world: &World, own: &Fighter) -> bool {
    world.projectiles.iter().any(|a| {
        if a.side == own.side {
            return false;
        }
        if a.arcing {
            a.left <= 14 && a.landing.distance(own.pos) <= 3.0
        } else {
            let speed = a.vel.length().max(1.0);
            let eta = (own.pos - a.pos).dot(a.vel.normalize_or_zero()) / speed;
            let miss = (own.pos - a.pos).perp_dot(a.vel.normalize_or_zero()).abs();
            eta > 0.0 && eta <= 0.25 && miss <= 1.5
        }
    })
}
