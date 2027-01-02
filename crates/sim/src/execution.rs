//! Individual execution (M6 part 5): how a soldier carries out its
//! squad's order, at its execution quality. Commands choose purpose,
//! assignment (target policy and claimed targets) divides work, and
//! this layer executes: spacing, facing, lane discipline, verb timing,
//! local target choice within policy, and anchor re-dressing after
//! casualties. Nothing here invents a purpose: with no order a squad
//! holds its anchor, archers placed in front die in front, and the
//! macro intelligence that chose purpose for individuals (shield
//! protect assignments, archer target scoring, behind-the-line posts,
//! objective-seeking) is gone, not renamed. A low archer's safe
//! arrow scavenge lives in the archer execution, under her order.

use glam::Vec2;

use crate::arrows::aim;
use crate::bodies::Grid;
use crate::combat::weapon;
use crate::company::{SquadOrder, Verb};
use crate::fighter::{AttackKind, Fighter, FighterId, Stance};
use crate::pathing::{self, FlowField};
use crate::stats::aura;
use crate::troops::{TroopKind, troop};
use crate::world::World;

mod route;

pub use route::{
    fallback_mv, route_reachable, route_to_slot, route_toward, sealed_hold, shield_mv,
};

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
/// member order across the ordered width, wrapping into ranks behind
/// the facing when the width cannot hold them abreast — the same
/// slots the placement preview drew. After a casualty the survivors
/// re-dress to the same width and depth instead of leaving a gap
/// where the fallen stood. No squad dresses at home.
/// A shield in a formed wall belongs at its place in that.
pub fn dressed_slot(world: &World, own: &Fighter) -> Vec2 {
    if let Some(place) = own.wall {
        return place.slot;
    }
    let Some(squad_id) = world.squad_of(own.id) else {
        return passable(world, own.home);
    };
    let Some(squad) = world.squad(squad_id) else {
        return passable(world, own.home);
    };
    // The routed dress nowhere: they are out of the line until they
    // rally, so the survivors close up without them and a routed
    // soldier's own slot is home, where the rout is taking him.
    let mut standing = 0;
    let mut index = None;
    for id in &squad.members {
        let dresses = world
            .fighters
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .is_some_and(|f| !f.is_down() && !f.routed);
        if dresses {
            if *id == own.id {
                index = index.or(Some(standing));
            }
            standing += 1;
        }
    }
    let Some(index) = index else {
        return passable(world, own.home);
    };
    passable(world, squad.anchor.dressed_slot(index, standing))
}

/// A slot on passable ground: itself on flat ground or passable
/// terrain, the nearest passable ground where the anchor was
/// dragged onto a river or a wall (M8 part 2). Nobody is ordered
/// to stand where nobody may stand.
fn passable(world: &World, slot: Vec2) -> Vec2 {
    match &world.terrain {
        Some(terrain) => pathing::passable_slot(terrain, &world.tuning.terrain, slot),
        None => slot,
    }
}

/// The walk that corrects toward the dressed slot, at the correction
/// channel's pace: unaided at the tuning row's share of walk speed,
/// up to full pace inside a full aura. This is formation quality as
/// steering, not slot-chasing: the slot is recomputed from who stands.
pub fn correction_mv(world: &World, own: &Fighter, slot: Vec2) -> Vec2 {
    if !world.ablations.formation {
        return Vec2::ZERO;
    }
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
    way_on(world, own, slot) * pace
}

/// The way to the slot: straight where the straight way crosses no
/// blocking ground, otherwise down the squad's flow field from its
/// order anchor (M8 part 2), so a squad ordered across a river
/// files over the bridge and re-dresses on the far side instead of
/// piling into the bank. Flat ground is straight, as it always was.
fn way_on(world: &World, own: &Fighter, slot: Vec2) -> Vec2 {
    let straight = (slot - own.pos).normalize_or_zero();
    let Some(terrain) = &world.terrain else {
        return straight;
    };
    let rows = &world.tuning.terrain;
    if !pathing::segment_blocked(terrain, rows, own.pos, slot) {
        return straight;
    }
    // The squad's shared field, where it still answers for the
    // anchor and the slot is a dressed slot of that anchor: a
    // standing member's slot, which is every slot correction is
    // handed. A valid detour may point away from the slot — the
    // bridge is behind him — and that is the field working, not a
    // reason to build a whole Dijkstra per soldier per step. A
    // genuinely different destination (a routed soldier's home
    // across the river, where the squad field would lead him back
    // to his squad) or an anchor moved between steps (placement)
    // reads a standing field for the slot itself where one
    // answers, and only then routes on the spot: rarer, and never
    // wrong.
    if !own.routed
        && !own.is_down()
        && let Some(squad_id) = world.squad_of(own.id)
        && let Some(squad) = world.squad(squad_id)
        && squad.members.contains(&own.id)
        && let Some(field) = world.flow_field(squad_id)
        && field.answers_for(terrain, rows, squad.anchor.pos)
    {
        return field.direction(terrain, rows, own.pos, slot);
    }
    if let Some(field) = world.cached_field(slot) {
        return field.direction(terrain, rows, own.pos, slot);
    }
    FlowField::build(terrain, rows, slot).direction(terrain, rows, own.pos, slot)
}

/// Whether blocking ground bars the straight way between two
/// places. A holding soldier whose enemy is across a river or a
/// wall dresses at his slot (the flow field files him there)
/// instead of walking straight at the enemy into the bank.
pub fn blocked_between(world: &World, a: Vec2, b: Vec2) -> bool {
    world
        .terrain
        .as_ref()
        .is_some_and(|terrain| pathing::segment_blocked(terrain, &world.tuning.terrain, a, b))
}

/// Whether a holding soldier steps out for this enemy: inside the
/// leash from its dressed slot, or already in danger reach of itself.
/// Past the leash the enemy is the commander's problem, not a chase
/// the soldier invents.
pub fn within_leash(world: &World, own: &Fighter, slot: Vec2, enemy_pos: Vec2) -> bool {
    enemy_pos.distance(slot) <= world.tuning.execution.leash_metres
        || enemy_pos.distance(own.pos) <= danger_range(world, own, own.troop)
}

/// A push away from allies crowding within arm's reach and a bit:
/// soldiers who clump share one lane and one landing ring.
pub fn spacing(world: &World, own: &Fighter) -> Vec2 {
    spacing_on(world, own, None)
}

/// `spacing`, asking a grid built this step instead of everyone.
/// Candidates come back in id order and the same filter applies, so
/// the sum is the scan's sum exactly.
pub fn spacing_on(world: &World, own: &Fighter, grid: Option<&Grid>) -> Vec2 {
    let mut push = Vec2::ZERO;
    let mut add = |f: &Fighter| {
        let apart = own.pos.distance(f.pos);
        if apart < 1.8 && apart > 0.01 {
            push += (own.pos - f.pos).normalize_or_zero() * (1.8 - apart);
        }
    };
    match grid {
        Some(grid) => {
            for id in grid.near(own.pos, 1.8) {
                if let Some(f) = world
                    .fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                    .filter(|f| f.side == own.side && f.id != own.id && !f.is_down())
                {
                    add(f);
                }
            }
        }
        None => {
            for f in world
                .fighters
                .iter()
                .filter(|f| f.side == own.side && f.id != own.id && !f.is_down())
            {
                add(f);
            }
        }
    }
    push.clamp_length_max(1.0)
}

/// Whether `at` stands in the lane from `from` to `to`, close enough
/// to be hit.
pub fn in_lane(from: Vec2, to: Vec2, at: Vec2) -> bool {
    in_lane_width(from, to, at, 0.7)
}

/// As `in_lane`, at a lane width from tuning data.
pub fn in_lane_width(from: Vec2, to: Vec2, at: Vec2, width: f32) -> bool {
    let step = to - from;
    let length2 = step.length_squared();
    if length2 == 0.0 {
        return false;
    }
    let t = (at - from).dot(step) / length2;
    (0.05..0.95).contains(&t) && (from + step * t).distance(at) <= width
}

/// The bow-range multiplier terrain gives a shot from `from` to
/// `to`: height above the target reaches further (M8 part 4).
/// Flat ground, and no terrain at all, is exactly 1.
pub fn bow_range_mult(world: &World, from: Vec2, to: Vec2) -> f32 {
    world
        .terrain
        .as_ref()
        .map_or(1.0, |terrain| terrain.range_mult(from, to))
}

/// Whether a flat shot from `from` to `to` has sight and a clear
/// lane over terrain: she can see him, and no high wall or
/// building stops the arrow. Forest and low walls pass, at cover.
/// No terrain is always clear, as it always was.
pub fn flat_shot_clear(world: &World, from: Vec2, to: Vec2) -> bool {
    world.terrain.as_ref().is_none_or(|terrain| {
        terrain.line_of_sight(from, to, &world.tuning.terrain)
            && !terrain.flat_blocked(from, to, &world.tuning.terrain)
    })
}

/// Whether an arcing shot from `from` to `to` clears terrain: its
/// apex over every obstacle between. Sight is not asked — lobbing
/// over a wall at a man she cannot see flat is the arc's job. No
/// terrain is always clear.
pub fn arc_shot_clear(world: &World, from: Vec2, to: Vec2) -> bool {
    world
        .terrain
        .as_ref()
        .is_none_or(|terrain| !terrain.arc_blocked(from, to, &world.tuning.terrain))
}

/// Whether `own`'s bow can actually shoot `target` now: a living
/// enemy, unrouted unless the order is a charge (`chase_routed`),
/// inside the bow's arc range as height stretches or shortens it,
/// with a safe shot on offer — a flat lane no friend stands in
/// with sight over the terrain, or an arc she can pay for that
/// clears the terrain and does not land on friends. This is the
/// validity a stale, far, lane-blocked or wall-hidden target
/// fails, so the bow re-evaluates instead of arcing at empty
/// ground. No bow, no shot: false.
pub fn bow_target_shootable(
    world: &World,
    own: &Fighter,
    target: &Fighter,
    chase_routed: bool,
) -> bool {
    let Some(bow) = world.tuning.bow(own.troop) else {
        return false;
    };
    if target.side == own.side || target.is_down() || (target.routed && !chase_routed) {
        return false;
    }
    let distance = own.pos.distance(target.pos);
    let range_mult = bow_range_mult(world, own.pos, target.pos);
    if distance > bow.arc_max_range * range_mult {
        return false;
    }
    let rows = world.tuning.archery;
    // This is asked of every enemy by every bow on every step, and
    // looking for a friend in the way asks everyone again. So the
    // cheap questions come first, and the search runs only where its
    // answer still decides something.
    let anyway = || world.fire_anyway(own.side, own.troop);
    let friend = |f: &Fighter| f.side == own.side && f.id != own.id && !f.is_down();
    let arc_max_range = bow.arc_max_range * range_mult;
    let friend_in_lane = || {
        let drawn = aim::loose_steps(own, &bow, false, distance, arc_max_range);
        let cone = aim::cone(world, own, drawn);
        world
            .fighters
            .iter()
            .any(|f| friend(f) && aim::lane(world, own.pos, target.pos, f.pos, cone))
    };
    if distance <= own.stats.arrow_range * range_mult
        && flat_shot_clear(world, own.pos, target.pos)
        && (!friend_in_lane() || anyway())
    {
        return true;
    }
    let arc_cost = rows.arc_stamina
        * world
            .tuning
            .orders
            .stamina_share(own.order_buff, own.squad_coherence);
    if own.arc_left > 0
        || own.stamina < arc_cost
        || distance < bow.arc_min_range
        || !arc_shot_clear(world, own.pos, target.pos)
    {
        return false;
    }
    let drawn = aim::loose_steps(own, &bow, true, distance, arc_max_range);
    let radius = aim::circle(world, own, &bow, drawn, distance);
    let risk = rows.friend_risk_scatter_share * radius + world.tuning.body_radius + 0.35;
    let friend_at_risk = world
        .fighters
        .iter()
        .any(|f| friend(f) && f.pos.distance(target.pos) <= risk);
    !friend_at_risk || anyway()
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
                        && !f.is_down()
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
        let quick_range = quick_range(world, own);
        // Lunge unlock: a compliant warrior's dash reaches further,
        // costs its share, and at squad coherence an advance lunges
        // to close, not only at an opening.
        let lunge = own.order_buff && !kit.guard_stops_arrows && !kit.has_bow;
        let dash_reach = rows.dash_distance
            + if lunge {
                world.tuning.orders.warrior_lunge_distance
            } else {
                0.0
            }
            + quick_range;
        // An advance dashes only at a true opening: dashing at every
        // recovery made eight recruits' dashes worth a champion
        // (measured: champion wins fell 289 to 193 of 400). A charge
        // dashes to close, as ordered.
        let enemy_open = matches!(
            enemy_stance,
            Stance::Staggered { .. } | Stance::Broken { .. }
        );
        let coherent_lunge =
            lunge && own.squad_coherence >= world.tuning.orders.warrior_lunge_ai_coherence;
        let dash_cost = rows.dash_stamina
            * if lunge {
                world.tuning.orders.warrior_lunge_stamina_share
            } else {
                1.0
            };
        if world.verb_cooldown(own.id, dash) == 0
            && own.stamina >= dash_cost + world.tuning.quick.stamina
            && enemy_distance > quick_range + 0.2
            && enemy_distance <= dash_reach
            && (purpose == Purpose::Charge || enemy_open || coherent_lunge)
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

/// Centre to centre distance from which `own`'s quick lands, with a
/// little to spare; then the same for its heavy and its shove.
pub fn quick_range(world: &World, own: &Fighter) -> f32 {
    reach(world, own.troop, AttackKind::Quick) + world.tuning.body_radius - 0.1
}
pub fn heavy_range(world: &World, own: &Fighter) -> f32 {
    reach(world, own.troop, AttackKind::Heavy) + world.tuning.body_radius - 0.1
}
pub fn shove_range(world: &World) -> f32 {
    world.tuning.shove.reach + world.tuning.body_radius - 0.1
}

/// How near is hand to hand between `own` and one of `other`: within the
/// longer of their two heavies, and a little.
pub fn danger_range(world: &World, own: &Fighter, other: TroopKind) -> f32 {
    let longer =
        reach(world, own.troop, AttackKind::Heavy).max(reach(world, other, AttackKind::Heavy));
    longer + world.tuning.body_radius + 0.2
}

fn reach(world: &World, troop: TroopKind, kind: AttackKind) -> f32 {
    weapon::reach(&world.tuning, troop, kind)
}
