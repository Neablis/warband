//! Line fights: engagement, nerve and ground. Scenarios that ask for
//! a line fight use these, and so does any company-sized fight
//! (`nerve.company_min_fighters`, both sides fielding a company):
//! nerve was never visible in company or mixed battles because they
//! did not call themselves line fights (M6 playtest fixes). Duels
//! and lone champions stay untouched.
//!
//! Engagement makes position costly: in contact, giving ground is
//! slow and invites an opportunity hit, so commitment, flanks and
//! reserves mean something. Nerve makes battles end by rout, not
//! only by bodies: local odds, squad cohesion and compliance steady
//! a pocket that is holding its corner, routed squadmates unsettle
//! the rest, and a rout that gets clear of the enemy has fled, so
//! battles end instead of dragging after stragglers. Hold-ground
//! makes where you stand a way to win.

use crate::bodies::Grid;
use crate::casualties::RoutCause;
use crate::combat::Event;
use crate::company::AuraField;
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::scenario::Objective;
use crate::stats::aura;
use crate::tuning::NerveTuning;
use crate::world::World;

/// One fighter as the nerve sample reads them.
#[derive(Clone, Copy)]
struct Seen {
    side: Side,
    pos: glam::Vec2,
    up: bool,
    level: u8,
    squad: usize,
    routed: bool,
    buff: bool,
}

pub fn update(world: &mut World, events: &mut Vec<Event>) {
    if !world.line_fight && world.objective == Objective::None {
        return;
    }
    // Every number below is tuning data (M5 part 1), at the values the
    // literals here used to carry.
    let nerve = world.tuning.nerve;
    let snapshot = engagement(world);
    escape(world, events);
    // Aura fields are the world's (M6 parts 4-5): sources, stacking
    // and the source-loss dip/spike live there; nerve recovery here
    // reads the nerve channel. Ablation off reads neutral.
    // Nerve shocks from this step's events, applied by proximity.
    let mut shocks: Vec<(glam::Vec2, Side, f32)> = Vec::new();
    for e in events.iter() {
        if let Event::Fell { who, .. } = e
            && let Some(f) = world.fighters.iter().find(|f| f.id == *who)
        {
            shocks.push((
                f.pos,
                f.side,
                nerve.shock_base + nerve.shock_per_level * f32::from(f.level),
            ));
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
        let fields: Vec<AuraField> = world.aura_fields().to_vec();
        nerve_sample(world, &snapshot, &shocks, &fields, events);
    }
    rout_victory(world);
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
    break_losers(world, events);
}

/// Once the battle is decided the losing side breaks: everyone
/// still standing routs and runs (the end-of-battle flight), and
/// re-breaks if nerve recovery rallies them, so the flight does
/// not turn back into a fight. The possessed fighter is exempt,
/// as with every rout. Victors are untouched; `effective_commands`
/// already stops their shots, and now their swings too.
fn break_losers(world: &mut World, events: &mut Vec<Event>) {
    let Some(winner) = world.winner() else {
        return;
    };
    let possessed = world.possessed;
    for f in &mut world.fighters {
        if f.side == winner || f.stance == Stance::Down || possessed == Some(f.id) {
            continue;
        }
        f.nerve = 0.0;
        if !f.routed {
            f.routed = true;
            f.routed_steps = 0;
            f.order_buff = false;
            f.shield_wall_locked = false;
            if matches!(f.stance, Stance::Drawing { .. }) {
                f.stance = Stance::Ready;
            }
            f.remembered = None;
            events.push(Event::Routed {
                who: f.id,
                cause: RoutCause::Defeat,
            });
        }
    }
}

/// A rout that gets clear has fled: far enough from the nearest
/// enemy, routed long enough, or home with the enemy well away.
/// Escaped fighters are down for standing and targeting, alive for
/// the casualty count, and nobody chases them.
///
/// Once the battle is lost, distance and home end nothing: the beaten run
/// until they are off the field, or for `rout_escape_steps` where it has
/// no edge or the ground is in the way.
fn escape(world: &mut World, events: &mut Vec<Event>) {
    let nerve = world.tuning.nerve;
    let winner = world.winner();
    let positions: Vec<(Side, glam::Vec2, bool)> = world
        .fighters
        .iter()
        .map(|f| (f.side, f.pos, f.stance != Stance::Down))
        .collect();
    let possessed = world.possessed;
    for f in &mut world.fighters {
        if !f.routed || f.stance == Stance::Down || possessed == Some(f.id) {
            continue;
        }
        f.routed_steps = f.routed_steps.saturating_add(1);
        let clear = if winner.is_some_and(|side| side != f.side) {
            world
                .terrain
                .as_ref()
                .is_some_and(|terrain| terrain.clamp_inside(f.pos, 0.0) != f.pos)
        } else {
            let nearest = positions
                .iter()
                .filter(|(side, _, up)| *up && *side != f.side)
                .map(|(_, pos, _)| pos.distance(f.pos))
                .fold(f32::MAX, f32::min);
            let home = f.pos.distance(f.home) <= nerve.rout_home_metres
                && nearest >= nerve.rout_escape_metres * 0.5;
            nearest >= nerve.rout_escape_metres || home
        };
        if clear || f.routed_steps >= nerve.rout_escape_steps {
            f.escaped = true;
            f.stance = Stance::Down;
            f.engaged = false;
            f.order_buff = false;
            f.remembered = None;
            f.pinned_left = 0;
            events.push(Event::Escaped { who: f.id });
        }
    }
}

/// Rout victory by a margin over the other side's routed share:
/// both sides broken is a pocket fight escape and rally settle.
fn rout_victory(world: &mut World) {
    let nerve = world.tuning.nerve;
    let share = |side: Side| -> Option<usize> {
        let up: Vec<_> = world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down)
            .collect();
        if up.len() < usize::from(nerve.rout_min_standing) {
            return None;
        }
        Some(up.iter().filter(|f| f.routed).count() * 100 / up.len().max(1))
    };
    for side in [Side::Blue, Side::Red] {
        let other = match side {
            Side::Blue => Side::Red,
            Side::Red => Side::Blue,
        };
        if let Some(routed_share) = share(side)
            && routed_share >= usize::from(nerve.rout_share_percent)
            && routed_share
                >= share(other).unwrap_or(0) + usize::from(nerve.rout_victory_margin_percent)
        {
            world.rout_winner = Some(other);
        }
    }
}

#[derive(Clone, Copy)]
struct Local {
    friends: f32,
    enemies: f32,
    behind: bool,
    friends_near: f32,
    coherent_squadmates: f32,
    routed_squadmates: f32,
    squadmates_near: f32,
    /// Metres to the nearest standing enemy; the rally gate reads it.
    nearest_enemy: f32,
}

impl Default for Local {
    fn default() -> Self {
        Local {
            friends: 0.0,
            enemies: 0.0,
            behind: false,
            friends_near: 0.0,
            coherent_squadmates: 0.0,
            routed_squadmates: 0.0,
            squadmates_near: 0.0,
            nearest_enemy: f32::MAX,
        }
    }
}

/// One nerve sample: local odds, cushioned shocks, cohesion and
/// contagion, compliance steadying, recovery, rout and rally.
fn nerve_sample(
    world: &mut World,
    snapshot: &[Seen],
    shocks: &[(glam::Vec2, Side, f32)],
    fields: &[AuraField],
    events: &mut Vec<Event>,
) {
    let nerve = world.tuning.nerve;
    // Local counts only read fighters within the nerve radii, and
    // nearest_enemy only against the rally clear distance, so in a
    // crowd those out of reach are passed over without working them out.
    // A plain list in id order gives the sums a grid did, and is faster:
    // these radii take in so many that sorting what a grid finds costs
    // more than asking everyone.
    let reach = nerve
        .odds_radius
        .max(nerve.cohesion_radius)
        .max(nerve.rally_enemy_clear_metres);
    let crowd = world.fighters.len() > 80;
    let near: Vec<(usize, glam::Vec2)> = world
        .fighters
        .iter()
        .enumerate()
        // Who has escaped since the snapshot counts for nobody in a crowd.
        .filter(|(j, f)| snapshot[*j].up && (!crowd || f.stance != Stance::Down))
        .map(|(j, f)| (j, f.pos))
        .collect();
    let counts: Vec<Local> = world
        .fighters
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let mut local = Local::default();
            if f.stance == Stance::Down {
                // The down have no nerve to steady; do not count for them.
                return local;
            }
            for &(j, pos) in &near {
                let distance = pos.distance(f.pos);
                if j == i || (crowd && distance > reach) {
                    continue;
                }
                let seen = &snapshot[j];
                if seen.side != f.side {
                    local.nearest_enemy = local.nearest_enemy.min(distance);
                }
                if distance <= nerve.odds_radius {
                    if seen.side == f.side {
                        local.friends += 1.0 + f32::from(seen.level) * nerve.level_weight;
                    } else {
                        local.enemies += 1.0 + f32::from(seen.level) * nerve.level_weight;
                        if (seen.pos - f.pos).normalize_or_zero().dot(f.facing) < nerve.behind_dot {
                            local.behind = true;
                        }
                    }
                }
                if distance <= nerve.cohesion_radius && seen.side == f.side {
                    local.friends_near += 1.0;
                    if seen.squad != usize::MAX && seen.squad == snapshot[i].squad {
                        local.squadmates_near += 1.0;
                        if seen.buff {
                            local.coherent_squadmates += 1.0;
                        }
                        if seen.routed {
                            local.routed_squadmates += 1.0;
                        }
                    }
                }
            }
            local.friends += 1.0 + f32::from(f.level) * nerve.level_weight;
            local
        })
        .collect();
    let possessed = world.possessed;
    for (i, f) in world.fighters.iter_mut().enumerate() {
        if f.stance == Stance::Down {
            continue;
        }
        let local = counts[i];
        let cushion = (local.friends_near / nerve.cohesion_full_friends.max(0.01)).clamp(0.0, 1.0);
        let shock_scale = nerve.shock_isolation_mult
            + (nerve.shock_cohesion_share - nerve.shock_isolation_mult) * cushion;
        for (pos, side, amount) in shocks {
            if *side == f.side && pos.distance(f.pos) <= nerve.shock_radius {
                f.nerve -= amount * shock_scale * (1.0 - pos.distance(f.pos) / nerve.shock_falloff);
            }
        }
        if local.enemies > local.friends + nerve.outnumbered_by {
            f.nerve -=
                nerve.outnumbered_rate * (local.enemies - local.friends - nerve.outnumbered_by);
        }
        if local.behind && f.engaged {
            f.nerve -= nerve.behind_rate;
        }
        if f.health < nerve.low_health {
            f.nerve -= nerve.low_health_rate;
        }
        f.nerve +=
            (nerve.cohesion_steady_rate * local.coherent_squadmates).min(nerve.cohesion_steady_cap);
        f.nerve -=
            (nerve.routed_contagion_rate * local.routed_squadmates).min(nerve.routed_contagion_cap);
        if f.order_buff {
            f.nerve += nerve.compliance_steady_rate;
        }
        if local.friends > local.enemies + 1.0 {
            let superiority = ((local.friends - local.enemies) / 3.0).clamp(0.0, 1.0);
            f.nerve += nerve.local_superiority_rate * superiority;
        }
        let unaided = AuraField::unaided(f.id);
        let field = fields.get(i).unwrap_or(&unaided);
        if !f.engaged && local.enemies <= local.friends + 1.0 {
            let base = if f.routed {
                nerve.routed_recovery_rate
            } else {
                nerve.recovery_rate
            };
            f.nerve += aura::nerve_recovery(base, field);
        }
        if local.friends >= nerve.friends_steady {
            f.nerve += aura::nerve_recovery(nerve.friends_rate, field);
        }
        if f.routed
            && (local.squadmates_near > 0.0 || f.pos.distance(f.home) <= nerve.rout_home_metres)
        {
            f.nerve += aura::nerve_recovery(nerve.rally_cohesion_rate, field);
        }
        f.nerve = f.nerve.clamp(0.0, f.stats.nerve);
        let exempt = possessed == Some(f.id);
        rout_or_rally(nerve, f, &local, field, exempt, events);
    }
}

/// The break and the return, at one sample: nerve at the rout
/// threshold (scaled by the local odds) breaks a fighter — draw
/// let down, order buff and wall gone, nothing remembered — and a
/// routed fighter who meets `rally_conditions` comes back.
fn rout_or_rally(
    nerve: NerveTuning,
    f: &mut Fighter,
    local: &Local,
    field: &AuraField,
    possessed_exempt: bool,
    events: &mut Vec<Event>,
) {
    if possessed_exempt {
        // The person never routs and never flees; nerve is floored
        // at the rally share so handing the body back does not rout
        // it the same sample. Squadmates rout as usual.
        f.routed = false;
        f.routed_steps = 0;
        f.nerve = f.nerve.max(nerve.rally_at * f.stats.nerve / nerve.pool);
        return;
    }
    let rout_scale = if local.friends >= local.enemies {
        nerve.local_hold_rout_share
    } else if local.enemies > local.friends + nerve.outnumbered_by {
        nerve.local_outnumbered_rout_mult
    } else {
        1.0
    };
    if !f.routed && f.nerve <= nerve.rout_at * rout_scale * f.stats.nerve / nerve.pool {
        f.routed = true;
        f.routed_steps = 0;
        f.order_buff = false;
        f.shield_wall_locked = false;
        if matches!(f.stance, Stance::Drawing { .. }) {
            f.stance = Stance::Ready;
        }
        f.remembered = None;
        events.push(Event::Routed {
            who: f.id,
            cause: RoutCause::Nerve,
        });
    } else if f.routed && rally_conditions(nerve, f, local, field) {
        f.routed = false;
        f.routed_steps = 0;
        events.push(Event::Rallied { who: f.id });
    }
}

/// Whether a routed fighter rallies at this sample: nerve recovered
/// to `rally_at` (recovery itself runs at the aura nerve channel's
/// pace), out of contact, routed at least
/// `rally_min_routed_steps`, and no standing enemy inside the clear
/// distance — forgiven in part by a strong nerve aura nearby, so a
/// veteran or banner is a rally point and an order is not. Every
/// term is tuning data; no order, anchor or compliance reading
/// waives any of them.
fn rally_conditions(nerve: NerveTuning, f: &Fighter, local: &Local, field: &AuraField) -> bool {
    if f.engaged || f.routed_steps < nerve.rally_min_routed_steps {
        return false;
    }
    if f.nerve < nerve.rally_at * f.stats.nerve / nerve.pool {
        return false;
    }
    let channel = if field.channels.nerve.is_finite() {
        field.channels.nerve
    } else {
        1.0
    };
    let forgiven = nerve.rally_aura_clear_share.clamp(0.0, 1.0) * (channel - 1.0).clamp(0.0, 1.0);
    let clear = nerve.rally_enemy_clear_metres * (1.0 - forgiven);
    local.nearest_enemy >= clear
}

/// Engagement: an enemy within reach-and-a-step pins you to the fight.
fn engagement(world: &mut World) -> Vec<Seen> {
    let mut squad_of = vec![usize::MAX; world.fighters.len()];
    for (at, squad) in world.squads().iter().enumerate() {
        for member in &squad.members {
            if let Some(slot) = squad_of.get_mut(usize::try_from(member.0).unwrap_or(usize::MAX)) {
                *slot = at;
            }
        }
    }
    let snapshot: Vec<Seen> = world
        .fighters
        .iter()
        .enumerate()
        .map(|(i, f)| Seen {
            side: f.side,
            pos: f.pos,
            up: f.stance != Stance::Down,
            level: f.level,
            squad: squad_of[i],
            routed: f.routed,
            buff: f.order_buff,
        })
        .collect();
    let radius = world.tuning.engagement.radius;
    let grid = (world.fighters.len() > 80).then(|| Grid::build(&world.fighters, radius.max(0.5)));
    for (i, f) in world.fighters.iter_mut().enumerate() {
        if f.stance == Stance::Down {
            f.engaged = false;
            continue;
        }
        f.engaged = match &grid {
            Some(grid) => grid.any_within(f.pos, radius, |id| {
                usize::try_from(id.0)
                    .ok()
                    .is_some_and(|j| j != i && snapshot[j].up && snapshot[j].side != f.side)
            }),
            None => snapshot.iter().enumerate().any(|(j, seen)| {
                j != i
                    && seen.up
                    && seen.side != f.side
                    && seen.pos.distance_squared(f.pos) <= radius * radius
            }),
        };
        f.opportunity_left = f.opportunity_left.saturating_sub(1);
    }
    snapshot
}

/// Whether `who` has fled the fight while routed.
pub fn escaped(world: &World, who: FighterId) -> bool {
    world
        .fighters
        .get(usize::try_from(who.0).unwrap_or(usize::MAX))
        .is_some_and(|f| f.escaped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario_file::ScenarioFile;
    use crate::tuning::Tuning;

    fn company() -> World {
        let scenario =
            ScenarioFile::from_ron(include_str!("../../../content/scenarios/company-mixed.ron"))
                .expect("company scenario")
                .expand(1);
        World::new(&scenario, Tuning::default(), 1)
    }

    #[test]
    fn a_rout_that_gets_clear_has_fled() {
        let mut world = company();
        assert!(world.line_fight, "company fights run nerve");
        let health = world.fighters[0].health;
        world.fighters[0].routed = true;
        world.fighters[0].pos = glam::Vec2::new(-80.0, 0.0);
        let mut events = Vec::new();
        update(&mut world, &mut events);
        assert!(world.fighters[0].escaped);
        assert_eq!(world.fighters[0].stance, Stance::Down);
        assert_eq!(world.fighters[0].health, health, "fled, not dead");
    }

    #[test]
    fn nerve_routs_and_rallies_in_a_company() {
        let mut world = company();
        world.tick = 6;
        world.fighters[0].nerve = 0.0;
        let mut events = Vec::new();
        update(&mut world, &mut events);
        assert!(world.fighters[0].routed, "empty nerve routs");
        assert!(events.iter().any(|e| matches!(e, Event::Routed { .. })));
        // Full nerve alone does not rally him the step he broke, nor
        // with the enemy inside the clear distance: time routed and
        // clear ground are conditions too, and no order waives them.
        world.fighters[0].nerve = world.fighters[0].stats.nerve;
        world.fighters[0].engaged = false;
        // Home west of him, so the escape rule (home reached, enemy
        // well away) does not end the rout before rally can.
        world.fighters[0].home = glam::Vec2::new(-20.0, 0.0);
        world.fighters[0].pos = glam::Vec2::new(-6.0, 0.0);
        events.clear();
        update(&mut world, &mut events);
        assert!(world.fighters[0].routed, "no instant rally at full nerve");
        world.fighters[0].routed_steps = world.tuning.nerve.rally_min_routed_steps;
        world.fighters[0].pos = glam::Vec2::ZERO;
        update(&mut world, &mut events);
        assert!(
            world.fighters[0].routed,
            "no rally with the enemy inside the clear distance"
        );
        world.fighters[0].pos = glam::Vec2::new(-6.0, 0.0);
        events.clear();
        update(&mut world, &mut events);
        assert!(
            !world.fighters[0].routed,
            "time served, ground clear, nerve full: rallies"
        );
        assert!(events.iter().any(|e| matches!(e, Event::Rallied { .. })));
    }

    #[test]
    fn the_possessed_never_routs_but_their_squadmates_do() {
        let mut world = company();
        world.tick = 6;
        world.possessed = Some(world.fighters[0].id);
        world.fighters[0].nerve = 0.0;
        world.fighters[0].routed = true;
        world.fighters[1].nerve = 0.0;
        let mut events = Vec::new();
        update(&mut world, &mut events);
        assert!(!world.fighters[0].routed, "the person stands");
        assert!(!world.fighters[0].escaped, "the person does not flee");
        assert!(
            world.fighters[0].nerve > 0.0,
            "nerve floored, no instant rout on hand-back"
        );
        assert!(world.fighters[1].routed, "squadmates still rout");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::Routed { who, .. } if *who == world.fighters[0].id)),
            "no Routed event for the person"
        );
    }

    #[test]
    fn a_nerve_aura_forgives_part_of_the_rally_clear_distance() {
        let world = company();
        let nerve = world.tuning.nerve;
        let mut f = world.fighters[0].clone();
        f.routed = true;
        f.engaged = false;
        f.routed_steps = nerve.rally_min_routed_steps;
        f.nerve = f.stats.nerve;
        // Inside the unaided clear distance, outside the forgiven
        // one at a full nerve channel (1.5, share 0.5: 12 m -> 9 m).
        let local = Local {
            nearest_enemy: 10.0,
            ..Local::default()
        };
        let unaided = AuraField::unaided(f.id);
        assert!(!rally_conditions(nerve, &f, &local, &unaided));
        let mut aided = unaided.clone();
        aided.channels.nerve = 1.5;
        assert!(rally_conditions(nerve, &f, &local, &aided));
        // The aura never rallies him on top of the enemy, nor early,
        // nor on empty nerve.
        let close = Local {
            nearest_enemy: 5.0,
            ..Local::default()
        };
        assert!(!rally_conditions(nerve, &f, &close, &aided));
        f.routed_steps = 0;
        assert!(!rally_conditions(nerve, &f, &local, &aided));
        f.routed_steps = nerve.rally_min_routed_steps;
        f.nerve = 0.0;
        assert!(!rally_conditions(nerve, &f, &local, &aided));
    }
}
