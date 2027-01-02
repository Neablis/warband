//! M7 part A: the AI army commander.
//!
//! Opt-in and additive: nothing here runs inside `World::step`, so a
//! fight without a commander hashes and plays exactly as before. A
//! caller [`AiCommander::decide`]s on cadence and
//! [`AiCommander::apply`]s through `World::issue_squad_order`, the
//! same [`SquadOrder`] language a player speaks (invariant 3).
//!
//! Adaptation, in priority order per squad: breaking (nerve, health
//! or losses) falls back; an enemy loose beside the archers pulls
//! the nearest melee squad to intercept (shields lock their wall),
//! or the archers fall back uncovered; the rear melee squad is a
//! reserve until a line breaks, superiority invites the charge, or
//! the objective needs it; melee take a `HoldGround` objective;
//! superiority charges close and advances far; a badly losing army
//! falls back; otherwise melee close and archers hold in range.
//! Only changed orders are emitted, each with a [`DecisionReason`]
//! and a readable log line. Deterministic: id order throughout.
//!
//! On terrain (M8 part 5) the same orders read the ground first:
//! crossings at bridge/ford/pass/gap instead of advancing into
//! deep water, archers into cover, routes around mud where a road
//! is faster — each logged with its terrain reason. See
//! `terrain` in this module. Flat ground is the M7 commander.

use crate::company::{Anchor, SquadId, SquadOrder};
use crate::fighter::{Side, Stance};
use crate::scenario::Objective;
use crate::troops::TroopKind;
use crate::world::World;
use DecisionReason as Reason;
use SquadOrder::*;
use glam::Vec2;

mod decision;
mod terrain;

pub use decision::{
    CommanderDecision, CommanderOrder, DecisionLog, DecisionLogEntry, DecisionReason,
};

pub const DEFAULT_CADENCE_TICKS: u32 = 60;

// Commander policy: local constants, not tuning data.
const ARCHER_THREAT_RADIUS: f32 = 12.0; // enemy this close to archers is a flank threat
const COVER_RADIUS: f32 = 6.0; // melee this close to that enemy already covers
const BREAKING_NERVE: f32 = 35.0;
const BREAKING_HEALTH: f32 = 0.35;
const LOCAL_RADIUS: f32 = 14.0; // enemies this close count toward local odds
const CHARGE_RANGE: f32 = 18.0; // superiority charges inside this, advances beyond
const ARCHER_HOLD_RANGE: f32 = 28.0; // archers hold and shoot inside this
const SAME_ANCHOR_METRES: f32 = 2.0; // MoveTos this close are the same order

/// An AI commander for one side; state is only cadence, reserve and
/// the toggles last issued (for the no-spam rule).
#[derive(Clone, Debug)]
pub struct AiCommander {
    side: Side,
    cadence_ticks: u32,
    next_decision_tick: u32,
    reserve: Option<SquadId>,
    reserve_committed: bool,
    last_issued: Vec<(SquadId, SquadOrder)>,
}

impl AiCommander {
    pub fn new(side: Side) -> Self {
        Self::with_cadence(side, DEFAULT_CADENCE_TICKS)
    }

    pub fn with_cadence(side: Side, cadence_ticks: u32) -> Self {
        Self {
            side,
            cadence_ticks: cadence_ticks.max(1),
            next_decision_tick: 0,
            reserve: None,
            reserve_committed: false,
            last_issued: Vec::new(),
        }
    }

    pub fn side(&self) -> Side {
        self.side
    }
    pub fn cadence_ticks(&self) -> u32 {
        self.cadence_ticks
    }

    /// Decides this tick's orders; changes no fight state.
    pub fn decide(&mut self, world: &World) -> CommanderDecision {
        if world.tick < self.next_decision_tick {
            return CommanderDecision::empty(world.tick);
        }
        self.next_decision_tick = world.tick.saturating_add(self.cadence_ticks);
        let field = Field::read(world, self.side);
        if field.own.is_empty() || field.enemies.is_empty() {
            return CommanderDecision::empty(world.tick);
        }
        self.designate_reserve(&field);
        let threat = field.archer_threat();
        let mut decision = CommanderDecision::empty(world.tick);
        for (squad, order, reason, detail) in self.desired_orders(&field, threat.as_ref()) {
            if self.already_standing(world, squad, order) {
                continue;
            }
            decision.orders.push(CommanderOrder {
                squad,
                order,
                reason,
            });
            decision.log.push(DecisionLogEntry {
                tick: world.tick,
                squad,
                order,
                reason,
                detail,
            });
        }
        decision
    }

    /// Issues through `World::issue_squad_order`; returns accepted.
    pub fn apply(&mut self, world: &mut World, decision: &CommanderDecision) -> usize {
        let mut issued = 0;
        for order in &decision.orders {
            if world.issue_squad_order(order.squad, order.order) {
                issued += 1;
                self.last_issued.retain(|(squad, last)| {
                    *squad != order.squad
                        || std::mem::discriminant(last) != std::mem::discriminant(&order.order)
                });
                self.last_issued.push((order.squad, order.order));
            }
        }
        issued
    }

    fn designate_reserve(&mut self, field: &Field<'_>) {
        if self.reserve.is_some() || self.reserve_committed {
            return;
        }
        let melee: Vec<&SquadView> = field
            .own
            .iter()
            .filter(|view| view.melee && !view.breaking)
            .collect();
        if melee.len() < 2 {
            return;
        }
        let distance = |view: &SquadView| view.centroid.distance(field.enemy_centroid);
        self.reserve = melee
            .iter()
            .max_by(|a, b| distance(a).total_cmp(&distance(b)).then(b.id.cmp(&a.id)))
            .map(|view| view.id);
    }

    fn already_standing(&self, world: &World, squad: SquadId, order: SquadOrder) -> bool {
        if world
            .squad(squad)
            .is_some_and(|standing| same_order(standing.order, order))
        {
            return true;
        }
        if order == ShieldWall(true) && world.shield_wall(squad) {
            return true;
        }
        matches!(order, FireAtWill | HoldFire | ShieldWall(_))
            && self
                .last_issued
                .iter()
                .any(|(id, last)| *id == squad && same_order(*last, order))
    }

    fn desired_orders(&mut self, field: &Field<'_>, threat: Option<&Threat>) -> Vec<Desired> {
        let was_committed = self.reserve_committed;
        let mut desired = Vec::new();
        for view in &field.own {
            if view.breaking {
                let detail = format!(
                    "breaking: nerve {:.0}, health {:.0}%, {}/{} standing",
                    view.mean_nerve,
                    view.health_frac * 100.0,
                    view.standing,
                    view.total
                );
                desired.push(want(view.id, FallBack, Reason::LossesOrNerve, detail));
            } else if let Some(threat) = threat.filter(|t| t.responder == Some(view.id)) {
                let committing = self.reserve == Some(view.id) && !was_committed;
                self.reserve_committed |= committing;
                let reason = if committing {
                    Reason::ReserveCommit
                } else {
                    Reason::FlankThreat
                };
                let detail = format!(
                    "enemy {:.0}m from the archers, uncovered; intercepting",
                    threat.distance
                );
                let order = MoveTo(intercept_anchor(view, threat));
                desired.push(want(view.id, order, reason, detail));
                if view.shield_majority {
                    let detail = "archers exposed; shields locked".to_owned();
                    desired.push(want(
                        view.id,
                        ShieldWall(true),
                        Reason::ArchersExposed,
                        detail,
                    ));
                }
            } else if let Some(threat) =
                threat.filter(|t| t.responder.is_none() && t.archers == view.id)
            {
                let detail = format!(
                    "enemy {:.0}m from the archers, no cover; falling back",
                    threat.distance
                );
                desired.push(want(view.id, FallBack, Reason::ArchersExposed, detail));
            } else if self.reserve == Some(view.id) && !was_committed {
                desired.push(self.reserve_order(field, view));
            } else {
                desired.push(field.standing_order(view));
            }
        }
        // The ground gets its say over every order but an
        // emergency: crossings, cover, avoiding slow going.
        if let Some(ground) = &field.ground {
            desired = desired
                .into_iter()
                .map(
                    |order| match field.own.iter().find(|view| view.id == order.0) {
                        Some(view) => ground.adjust(field, view, order),
                        None => order,
                    },
                )
                .collect();
        }
        desired
    }

    /// The held reserve: commit, or hold.
    fn reserve_order(&mut self, field: &Field<'_>, view: &SquadView) -> Desired {
        let anchor = |pos| Anchor::toward(pos, field.enemy_centroid, view.width.max(2.4));
        if let Some(breaking) = field
            .own
            .iter()
            .find(|ally| ally.id != view.id && ally.breaking)
        {
            self.reserve_committed = true;
            return want(
                view.id,
                MoveTo(anchor(quantized(breaking.centroid))),
                Reason::ReserveCommit,
                "a line squad is breaking; reserve committed".to_owned(),
            );
        }
        if field.superior() {
            self.reserve_committed = true;
            let order = if view.centroid.distance(field.enemy_centroid) <= CHARGE_RANGE {
                Charge
            } else {
                Advance
            };
            let detail = format!(
                "superiority {} to {}; reserve committed",
                field.own_standing, field.enemy_standing
            );
            return want(view.id, order, Reason::ReserveCommit, detail);
        }
        if let Some((center, radius)) = field.objective
            && view.centroid.distance(center) > radius
            && !field
                .own
                .iter()
                .any(|ally| ally.melee && ally.centroid.distance(center) <= radius)
        {
            self.reserve_committed = true;
            let detail = "objective untaken; reserve committed".to_owned();
            return want(
                view.id,
                MoveTo(anchor(center)),
                Reason::ReserveCommit,
                detail,
            );
        }
        want(
            view.id,
            HoldRank,
            Reason::Hold,
            "reserve held behind the line".to_owned(),
        )
    }
}

type Desired = (SquadId, SquadOrder, DecisionReason, String);

fn want(squad: SquadId, order: SquadOrder, reason: Reason, detail: String) -> Desired {
    (squad, order, reason, detail)
}

/// Same instruction? Near `MoveTo`s facing one way are one order.
fn same_order(a: SquadOrder, b: SquadOrder) -> bool {
    match (a, b) {
        (MoveTo(one), MoveTo(two)) => {
            one.pos.distance(two.pos) <= SAME_ANCHOR_METRES
                && one
                    .facing
                    .normalize_or_zero()
                    .dot(two.facing.normalize_or_zero())
                    >= 0.7
        }
        _ => a == b,
    }
}

fn quantized(pos: Vec2) -> Vec2 {
    Vec2::new(pos.x.round(), pos.y.round())
}

fn intercept_anchor(view: &SquadView, threat: &Threat) -> Anchor {
    let pos = quantized((threat.enemy_pos + threat.archer_centroid) / 2.0);
    Anchor::toward(pos, threat.enemy_pos, view.width.max(2.4))
}

struct SquadView {
    id: SquadId,
    centroid: Vec2,
    standing: usize,
    total: usize,
    health_frac: f32,
    mean_nerve: f32,
    breaking: bool,
    melee: bool,
    shield_majority: bool,
    width: f32,
}

struct Threat {
    archers: SquadId,
    archer_centroid: Vec2,
    enemy_pos: Vec2,
    distance: f32,
    responder: Option<SquadId>,
}

struct Field<'a> {
    own: Vec<SquadView>,
    enemies: Vec<Vec2>,
    enemy_centroid: Vec2,
    own_standing: usize,
    enemy_standing: usize,
    own_health: f32,
    enemy_health: f32,
    objective: Option<(Vec2, f32)>,
    /// The ground, where the battle has terrain (M8 part 5).
    ground: Option<terrain::Ground<'a>>,
}

impl<'a> Field<'a> {
    fn read(world: &'a World, side: Side) -> Field<'a> {
        let mut own = Vec::new();
        for squad in world.squads().iter().filter(|squad| squad.side == side) {
            let standing: Vec<_> = squad
                .members
                .iter()
                .filter_map(|id| {
                    world
                        .fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                })
                .filter(|f| f.stance != Stance::Down)
                .collect();
            if standing.is_empty() {
                continue;
            }
            let count = standing.len() as f32;
            let (mut health, mut max_health, mut archers, mut shields) = (0.0, 0.0, 0, 0);
            for f in &standing {
                health += f.health.max(0.0);
                max_health += f.stats.max_health;
                archers += usize::from(f.troop == TroopKind::Archer);
                shields += usize::from(f.troop == TroopKind::Shield);
            }
            let health_frac = if max_health > 0.0 {
                health / max_health
            } else {
                1.0
            };
            let mean_nerve = standing.iter().map(|f| f.nerve).sum::<f32>() / count;
            let routed = standing.iter().filter(|f| f.routed).count() as f32 / count;
            let losses = squad.members.len() >= 3 && standing.len() * 5 <= squad.members.len() * 2;
            own.push(SquadView {
                id: squad.id,
                centroid: standing.iter().map(|f| f.pos).sum::<Vec2>() / count,
                standing: standing.len(),
                total: squad.members.len(),
                health_frac,
                mean_nerve,
                breaking: mean_nerve < BREAKING_NERVE
                    || health_frac < BREAKING_HEALTH
                    || losses
                    || routed >= 0.5,
                melee: archers * 2 < standing.len(),
                shield_majority: shields > 0 && shields * 2 >= standing.len(),
                width: squad.anchor.width,
            });
        }
        let mut enemies = Vec::new();
        let (mut own_health, mut enemy_health) = (0.0, 0.0);
        for f in world.fighters.iter().filter(|f| f.stance != Stance::Down) {
            if f.side == side {
                own_health += f.health.max(0.0);
            } else {
                enemy_health += f.health.max(0.0);
                enemies.push(f.pos);
            }
        }
        let enemy_centroid = if enemies.is_empty() {
            Vec2::ZERO
        } else {
            enemies.iter().copied().sum::<Vec2>() / enemies.len() as f32
        };
        Self {
            own_standing: own.iter().map(|view| view.standing).sum(),
            enemy_standing: enemies.len(),
            objective: match world.objective {
                Objective::HoldGround { center, radius, .. } => Some((center, radius)),
                Objective::None => None,
            },
            own,
            enemies,
            enemy_centroid,
            own_health,
            enemy_health,
            ground: terrain::Ground::of(world),
        }
    }

    fn superior(&self) -> bool {
        self.enemy_standing > 0
            && (self.own_standing * 4 >= self.enemy_standing * 5
                || self.own_health >= self.enemy_health * 1.3)
    }

    fn losing_badly(&self) -> bool {
        self.own_standing * 2 <= self.enemy_standing && self.own_health < self.enemy_health * 0.6
    }

    /// The worst uncovered enemy beside archers, and its answer.
    fn archer_threat(&self) -> Option<Threat> {
        let mut worst: Option<Threat> = None;
        for archers in self.own.iter().filter(|view| !view.melee) {
            for enemy_pos in &self.enemies {
                let distance = archers.centroid.distance(*enemy_pos);
                let covered = self.own.iter().any(|view| {
                    view.melee
                        && !view.breaking
                        && view.centroid.distance(*enemy_pos) <= COVER_RADIUS
                });
                if distance <= ARCHER_THREAT_RADIUS
                    && !covered
                    && worst
                        .as_ref()
                        .is_none_or(|threat| distance < threat.distance - 0.0001)
                {
                    worst = Some(Threat {
                        archers: archers.id,
                        archer_centroid: archers.centroid,
                        enemy_pos: *enemy_pos,
                        distance,
                        responder: None,
                    });
                }
            }
        }
        let mut threat = worst?;
        let mut nearest: Option<(SquadId, f32)> = None;
        for view in self.own.iter().filter(|v| v.melee && !v.breaking) {
            let distance = view.centroid.distance(threat.enemy_pos);
            if nearest.is_none_or(|(_, best)| distance < best - 0.0001) {
                nearest = Some((view.id, distance));
            }
        }
        threat.responder = nearest.map(|(id, _)| id);
        Some(threat)
    }

    /// For a squad no emergency claims.
    fn standing_order(&self, view: &SquadView) -> Desired {
        if let Some((center, radius)) = self.objective
            && (view.melee || !self.own.iter().any(|ally| ally.melee))
        {
            if view.centroid.distance(center) > radius {
                let anchor = Anchor::toward(center, self.enemy_centroid, view.width.max(2.4));
                let detail = format!(
                    "objective {:.0}m away; moving to the ground",
                    view.centroid.distance(center)
                );
                return want(view.id, MoveTo(anchor), Reason::Objective, detail);
            }
            let detail = "on the objective; holding".to_owned();
            return want(view.id, HoldRank, Reason::Objective, detail);
        }
        if self.losing_badly() {
            let detail = format!(
                "outnumbered {} to {}; giving ground",
                self.own_standing, self.enemy_standing
            );
            return want(view.id, FallBack, Reason::FallBack, detail);
        }
        let local_enemies = self
            .enemies
            .iter()
            .filter(|pos| view.centroid.distance(**pos) <= LOCAL_RADIUS)
            .count();
        let local_superior = view.melee
            && local_enemies > 0
            && view.standing > local_enemies
            && view.standing * 2 >= local_enemies * 3;
        if self.superior() || local_superior {
            let why = if local_superior && !self.superior() {
                format!("local superiority {} to {}", view.standing, local_enemies)
            } else {
                format!(
                    "superiority {} to {}",
                    self.own_standing, self.enemy_standing
                )
            };
            let nearest = self
                .enemies
                .iter()
                .map(|pos| view.centroid.distance(*pos))
                .fold(f32::INFINITY, f32::min);
            let order = if !view.melee {
                if view.centroid.distance(self.enemy_centroid) <= ARCHER_HOLD_RANGE {
                    FireAtWill
                } else {
                    Advance
                }
            } else if nearest <= CHARGE_RANGE {
                Charge
            } else {
                Advance
            };
            return want(view.id, order, Reason::Advance, why);
        }
        let (order, reason, detail) = if view.melee {
            (Advance, Reason::Advance, "closing with the enemy")
        } else if view.centroid.distance(self.enemy_centroid) <= ARCHER_HOLD_RANGE {
            (HoldRank, Reason::Hold, "archers in range; holding")
        } else {
            (Advance, Reason::Advance, "archers out of range; advancing")
        };
        want(view.id, order, reason, detail.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::{Objective, Scenario, Spawn};
    use crate::soldier::Identity;
    use crate::troops::TroopKind;
    use crate::tuning::Tuning;
    use glam::Vec2;

    fn spawn(side: Side, troop: TroopKind, x: f32, y: f32) -> Spawn {
        Spawn {
            side,
            level: 1,
            ai_skill: 0.2,
            pos: Vec2::new(x, y),
            stands: false,
            troop,
            order: None,
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
            identity: Identity::default(),
        }
    }

    fn rank(side: Side, troop: TroopKind, x: f32, y: f32, count: usize) -> Vec<Spawn> {
        (0..count)
            .map(|i| {
                spawn(
                    side,
                    troop,
                    x,
                    y + (i as f32 - (count - 1) as f32 / 2.0) * 1.2,
                )
            })
            .collect()
    }

    fn world(spawns: Vec<Spawn>) -> World {
        world_with(spawns, Objective::None)
    }

    fn world_with(spawns: Vec<Spawn>, objective: Objective) -> World {
        let scenario = Scenario {
            name: "commander-test".to_owned(),
            spawns,
            player: None,
            stalemate_draw: true,
            line_fight: true,
            objective,
            battlefield: None,
        };
        World::new(&scenario, Tuning::default(), 7)
    }

    fn squad_of(world: &World, side: Side, troop: TroopKind) -> SquadId {
        world
            .squads()
            .iter()
            .find(|squad| {
                squad.side == side
                    && squad
                        .members
                        .iter()
                        .any(|id| world.fighters[usize::try_from(id.0).expect("id")].troop == troop)
            })
            .map(|squad| squad.id)
            .expect("squad exists")
    }

    fn orders_for(decision: &CommanderDecision, squad: SquadId) -> Vec<&CommanderOrder> {
        decision
            .orders
            .iter()
            .filter(|order| order.squad == squad)
            .collect()
    }

    /// Archers at the rear, one enemy warrior already beside them, the
    /// only melee squad too far away to cover them.
    fn flank_world(melee: TroopKind, melee_at: (f32, f32), threat_y: f32) -> World {
        let mut spawns = rank(Side::Blue, TroopKind::Archer, -10.0, 0.0, 3);
        spawns.extend(rank(Side::Blue, melee, melee_at.0, melee_at.1, 3));
        spawns.push(spawn(Side::Red, TroopKind::Warrior, -8.0, threat_y));
        spawns.extend(rank(Side::Red, TroopKind::Warrior, 14.0, 0.0, 3));
        spawns.extend(rank(Side::Red, TroopKind::Archer, 16.0, 0.0, 3));
        world(spawns)
    }

    #[test]
    fn commander_flank_threat_sends_nearest_melee_to_intercept() {
        let world = flank_world(TroopKind::Warrior, (-2.0, 8.0), 3.0);
        let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
        let mut commander = AiCommander::new(Side::Blue);
        let decision = commander.decide(&world);
        let orders = orders_for(&decision, warriors);
        assert_eq!(orders.len(), 1, "{decision:?}");
        assert_eq!(orders[0].reason, DecisionReason::FlankThreat);
        let SquadOrder::MoveTo(anchor) = orders[0].order else {
            panic!("intercept is a MoveTo, got {:?}", orders[0].order);
        };
        // Between the threat at (-8, 3) and the archers at (-10, 0),
        // facing the threat.
        assert!(
            anchor.pos.distance(Vec2::new(-9.0, 1.5)) < 2.5,
            "{anchor:?}"
        );
        assert!(anchor.facing.dot(Vec2::new(1.0, 1.5)) > 0.0, "{anchor:?}");
        // The log says why, in words a person can read.
        let entry = decision
            .log
            .iter()
            .find(|entry| entry.squad == warriors)
            .expect("log entry");
        assert_eq!(entry.reason, DecisionReason::FlankThreat);
        assert!(entry.detail.contains("archers"), "{}", entry.detail);
        assert_eq!(decision.orders.len(), decision.log.len());
    }

    #[test]
    fn commander_shield_intercept_also_locks_the_wall() {
        let world = flank_world(TroopKind::Shield, (-2.0, -8.0), -3.0);
        let shields = squad_of(&world, Side::Blue, TroopKind::Shield);
        let mut commander = AiCommander::new(Side::Blue);
        let decision = commander.decide(&world);
        let orders = orders_for(&decision, shields);
        assert!(
            orders
                .iter()
                .any(|order| matches!(order.order, SquadOrder::MoveTo(_))),
            "{decision:?}"
        );
        assert!(
            orders.iter().any(|order| {
                order.order == SquadOrder::ShieldWall(true)
                    && order.reason == DecisionReason::ArchersExposed
            }),
            "{decision:?}"
        );
    }

    #[test]
    fn commander_exposed_archers_fall_back_when_no_melee_can_cover() {
        let mut spawns = rank(Side::Blue, TroopKind::Archer, -10.0, 0.0, 3);
        spawns.extend(rank(Side::Red, TroopKind::Warrior, -4.0, 0.0, 3));
        let world = world(spawns);
        let archers = squad_of(&world, Side::Blue, TroopKind::Archer);
        let mut commander = AiCommander::new(Side::Blue);
        let decision = commander.decide(&world);
        let orders = orders_for(&decision, archers);
        assert_eq!(orders.len(), 1, "{decision:?}");
        assert_eq!(orders[0].order, SquadOrder::FallBack);
        assert_eq!(orders[0].reason, DecisionReason::ArchersExposed);
    }

    #[test]
    fn commander_breaking_squad_falls_back_on_losses_and_nerve() {
        let mut spawns = rank(Side::Blue, TroopKind::Warrior, 0.0, 0.0, 3);
        spawns.extend(rank(Side::Red, TroopKind::Warrior, 10.0, 0.0, 3));
        let mut world = world(spawns);
        for fighter in &mut world.fighters {
            if fighter.side == Side::Blue {
                fighter.nerve = 10.0;
                fighter.health = fighter.stats.max_health * 0.2;
            }
        }
        let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
        let mut commander = AiCommander::new(Side::Blue);
        let decision = commander.decide(&world);
        let orders = orders_for(&decision, warriors);
        assert_eq!(orders.len(), 1, "{decision:?}");
        assert_eq!(orders[0].order, SquadOrder::FallBack);
        assert_eq!(orders[0].reason, DecisionReason::LossesOrNerve);
    }

    #[test]
    fn commander_superiority_charges_close_and_advances_far() {
        for (enemy_x, expected) in [(10.0, SquadOrder::Charge), (30.0, SquadOrder::Advance)] {
            let mut spawns = rank(Side::Blue, TroopKind::Warrior, 0.0, 0.0, 6);
            spawns.extend(rank(Side::Red, TroopKind::Warrior, enemy_x, 0.0, 3));
            let world = world(spawns);
            let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
            let mut commander = AiCommander::new(Side::Blue);
            let decision = commander.decide(&world);
            let orders = orders_for(&decision, warriors);
            assert_eq!(orders.len(), 1, "enemy at {enemy_x}: {decision:?}");
            assert_eq!(orders[0].order, expected, "enemy at {enemy_x}");
            assert_eq!(orders[0].reason, DecisionReason::Advance);
        }
    }

    #[test]
    fn commander_local_superiority_charges_even_when_outnumbered_overall() {
        // Six warriors face two nearby, but six more enemy archers far
        // away make the army totals favour Red.
        let mut spawns = rank(Side::Blue, TroopKind::Warrior, 0.0, 0.0, 6);
        spawns.extend(rank(Side::Red, TroopKind::Warrior, 8.0, 0.0, 2));
        spawns.extend(rank(Side::Red, TroopKind::Archer, 40.0, 0.0, 6));
        let world = world(spawns);
        let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
        let mut commander = AiCommander::new(Side::Blue);
        let decision = commander.decide(&world);
        let orders = orders_for(&decision, warriors);
        assert_eq!(orders.len(), 1, "{decision:?}");
        assert_eq!(orders[0].order, SquadOrder::Charge);
        assert_eq!(orders[0].reason, DecisionReason::Advance);
    }

    #[test]
    fn commander_objective_sends_melee_to_the_ground() {
        let mut spawns = rank(Side::Blue, TroopKind::Warrior, -5.0, 0.0, 3);
        spawns.extend(rank(Side::Blue, TroopKind::Archer, -9.0, 0.0, 3));
        spawns.extend(rank(Side::Red, TroopKind::Warrior, 15.0, 0.0, 3));
        spawns.extend(rank(Side::Red, TroopKind::Archer, 18.0, 0.0, 3));
        let world = world_with(
            spawns,
            Objective::HoldGround {
                center: Vec2::new(5.0, 0.0),
                radius: 4.0,
                hold_steps: 600,
            },
        );
        let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
        let mut commander = AiCommander::new(Side::Blue);
        let decision = commander.decide(&world);
        let orders = orders_for(&decision, warriors);
        assert_eq!(orders.len(), 1, "{decision:?}");
        assert_eq!(orders[0].reason, DecisionReason::Objective);
        let SquadOrder::MoveTo(anchor) = orders[0].order else {
            panic!("objective is a MoveTo, got {:?}", orders[0].order);
        };
        assert!(
            anchor.pos.distance(Vec2::new(5.0, 0.0)) < 0.01,
            "{anchor:?}"
        );
    }

    #[test]
    fn commander_holds_the_reserve_then_commits_it_to_a_breaking_line() {
        let mut spawns = rank(Side::Blue, TroopKind::Shield, 2.0, 0.0, 3);
        spawns.extend(rank(Side::Blue, TroopKind::Warrior, -8.0, 0.0, 3));
        spawns.extend(rank(Side::Blue, TroopKind::Archer, -11.0, 6.0, 3));
        spawns.extend(rank(Side::Red, TroopKind::Warrior, 14.0, 0.0, 6));
        spawns.extend(rank(Side::Red, TroopKind::Archer, 17.0, 0.0, 3));
        let mut world = world(spawns);
        let shields = squad_of(&world, Side::Blue, TroopKind::Shield);
        let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
        // The rear melee squad starts under an advance; the commander
        // countermands it to hold the reserve while the line is sound.
        assert!(world.issue_squad_order(warriors, SquadOrder::Advance));
        let mut commander = AiCommander::with_cadence(Side::Blue, 60);
        let decision = commander.decide(&world);
        let held = orders_for(&decision, warriors);
        assert_eq!(held.len(), 1, "{decision:?}");
        assert_eq!(held[0].order, SquadOrder::HoldRank);
        assert_eq!(held[0].reason, DecisionReason::Hold);
        assert_eq!(
            commander.apply(&mut world, &decision),
            decision.orders.len()
        );

        // The shield line breaks; at the next cadence the reserve is
        // committed toward it and the shields fall back.
        for fighter in &mut world.fighters {
            if fighter.side == Side::Blue && fighter.troop == TroopKind::Shield {
                fighter.nerve = 5.0;
            }
        }
        world.tick = 60;
        let decision = commander.decide(&world);
        let committed = orders_for(&decision, warriors);
        assert_eq!(committed.len(), 1, "{decision:?}");
        assert_eq!(committed[0].reason, DecisionReason::ReserveCommit);
        assert!(
            matches!(committed[0].order, SquadOrder::MoveTo(_)),
            "{:?}",
            committed[0].order
        );
        let breaking = orders_for(&decision, shields);
        assert_eq!(breaking.len(), 1, "{decision:?}");
        assert_eq!(breaking[0].order, SquadOrder::FallBack);
        assert_eq!(breaking[0].reason, DecisionReason::LossesOrNerve);
    }

    #[test]
    fn commander_cadence_and_only_changed_orders_prevent_spam() {
        let build = || {
            let mut spawns = rank(Side::Blue, TroopKind::Warrior, 0.0, 0.0, 6);
            spawns.extend(rank(Side::Red, TroopKind::Warrior, 10.0, 0.0, 3));
            world(spawns)
        };
        let mut world = build();
        let warriors = squad_of(&world, Side::Blue, TroopKind::Warrior);
        let mut commander = AiCommander::with_cadence(Side::Blue, 60);
        assert_eq!(commander.side(), Side::Blue);
        assert_eq!(commander.cadence_ticks(), 60);
        let decision = commander.decide(&world);
        assert_eq!(decision.orders.len(), 1, "{decision:?}");
        // Same tick again: cadence says nothing new.
        assert!(commander.decide(&world).is_empty());
        // Applying goes through issue_squad_order and lands on the squad.
        assert_eq!(commander.apply(&mut world, &decision), 1);
        assert_eq!(
            world.squad(warriors).expect("squad").order,
            SquadOrder::Charge
        );
        // Next cadence, same situation: the order already stands, so
        // nothing is re-issued.
        world.tick = 60;
        assert!(commander.decide(&world).is_empty());
        // Deterministic: a fresh commander on an identical world makes
        // the identical decision, log details included.
        let twin = build();
        let mut other = AiCommander::with_cadence(Side::Blue, 60);
        assert_eq!(other.decide(&twin), decision);
    }

    #[test]
    fn commander_orders_only_its_own_side() {
        let world = flank_world(TroopKind::Warrior, (-2.0, 8.0), 3.0);
        let mut commander = AiCommander::new(Side::Red);
        let decision = commander.decide(&world);
        assert!(!decision.is_empty());
        for order in &decision.orders {
            assert_eq!(
                world.squad(order.squad).expect("squad").side,
                Side::Red,
                "{order:?}"
            );
        }
    }
}
