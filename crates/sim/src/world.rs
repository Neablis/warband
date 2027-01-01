//! The whole fight, advanced one fixed step at a time.
//!
//! M6 part 2: squad state lives here. Squads are command groupings
//! (membership, anchor, order, target policy); orders are the only
//! command language and execute at a commitment tick set by the squad's
//! own reaction stats, so re-issuing costs time and nerve instead of
//! being free. Intent adoption is the invariant that the AI accepts the
//! player's intent as its own: a captain's order is adopted wholesale
//! (`OrderAdopted`) and never countermanded, while a possessed soldier's
//! chosen target is adopted as fact (`FactAdopted`) and accounted for
//! through claimed targets, never copied by the whole squad. Breaking
//! rank is priced positionally (dressed homes, the engagement rules),
//! never forbidden and never dragged back.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::Vec2;

use crate::battlefield;
use crate::bodies;
use crate::breath::{VerbBook, VerbState, apply_verb};
use crate::combat::{self, Event};
use crate::command::Command;
use crate::company::{
    Ablations, AdoptionEvent, AdoptionKind, Anchor, AuraField, AuraSourceId, CompanySnapshot,
    Squad, SquadId, SquadOrder, TargetPolicy, Verb,
};
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::pathing::FlowField;
use crate::scenario::{Objective, Scenario};
use crate::skills;
use crate::stats::aura::{self, AuraEngine, ResolvedAura};
use crate::stats::{self, aura_source_for, class_base};
use crate::terrain::Terrain;
use crate::troops::{Order, TroopKind, troop};
use crate::tuning::Tuning;

mod autonomy;
mod company;
mod field;
mod grouping;
mod hash;
mod orders;
mod overlay;
mod placement;
mod targeting;
pub use orders::Seen;
use orders::company_sized;

use hash::{hash_fighter, hash_vector, hash_verb_state, legacy_order_of, squad_order_of};

pub const STEPS_PER_SECOND: u16 = 60;

/// Steps of each fighter's past that are kept: enough for the slowest reaction.
const HISTORY: usize = 25;

/// What a squad carries beside the part 1 contract shape: the order
/// actually executing while a newer one is committed, the fire and
/// shield toggles that ride beside the movement order, claimed targets,
/// and the legacy per-type view older readers still ask for.
#[derive(Clone, Debug, Default)]
struct SquadExtra {
    executing: SquadOrder,
    /// Orders committed but not yet landed, with their ticks. A
    /// movement order and the fire/shield toggles queue separately,
    /// so locking shields never cancels an advance.
    pending: Vec<(SquadOrder, u32)>,
    hold_fire: bool,
    shield_wall: bool,
    fire_anyway: bool,
    /// The legacy order this squad's type reads as, where it differs
    /// from a plain translation (`None` default, `Reserve`).
    legacy: Option<Option<Order>>,
    claims: Vec<(FighterId, FighterId)>,
    executed_changes: u32,
    /// Facing the commander ordered for the current anchor: the
    /// centre of the arc autonomy may rotate within.
    ordered_facing: Vec2,
    /// The flow field draining to this squad's anchor (M8 part 2),
    /// shared by its members and rebuilt when the anchor changes
    /// tile or the terrain rows move. `None` on flat ground, where
    /// nothing reads it. Derived from anchor and terrain, so the
    /// hash leaves it out with the terrain itself.
    flow: Option<FlowField>,
}

pub struct World {
    /// Newest first: each entry is every fighter, in order, after one step.
    history: VecDeque<Vec<Seen>>,
    pub tuning: Tuning,
    /// The tuning the fighters' derived sheets were computed under. A
    /// slider moved mid-fight recomputes them, as live tuning always did.
    stats_tuning: Tuning,
    pub fighters: Vec<Fighter>,
    /// Arrows in the air, in the order they were loosed.
    pub projectiles: Vec<crate::arrows::Projectile>,
    /// Spent arrows on the ground, walk-over pickups for bow fighters.
    pub field_arrows: Vec<Vec2>,
    /// Every friendly projectile hit, shooter then victim, for the report.
    pub friendly_hits: Vec<(FighterId, FighterId)>,
    /// Command groupings, in id order. A fighter is in at most one.
    squads: Vec<Squad>,
    /// Parallel to `squads`, same index.
    squad_extra: Vec<SquadExtra>,
    /// Every adoption so far, oldest first.
    adoptions: Vec<AdoptionEvent>,
    /// Measurement arms (M6 part 7); all on is the game.
    pub ablations: Ablations,
    /// Verb cooldowns and actions under way, one per fighter (part 5
    /// wiring: a verb on a command resolves in the step, player or AI).
    verb_states: Vec<VerbState>,
    /// Aura sources live now, resolved to places (part 4 field, part 5
    /// consumption: latency, correction, discipline, nerve, recovery).
    aura_sources: Vec<ResolvedAura>,
    /// Per-fighter aura fields from the last refresh, at fighter ids.
    aura_fields: Vec<AuraField>,
    /// Source-loss shock bookkeeping.
    aura_engine: AuraEngine,
    /// Whether squad state has moved since spawn, so the hash covers it
    /// only then and untouched fights hash as they did.
    company_touched: bool,
    /// Arrows loosed so far; part of each arrow's dice seed.
    pub(crate) shots: u64,
    pub line_fight: bool,
    /// The fighter a person is holding, set by the driver each step
    /// (`None` in AI fights and for an AI stand-in). The possessed
    /// never rout (Mitchell, M7 playtest): their squad can break
    /// around them, but suddenly being unable to fight with no
    /// readable cause is confusion, not a decision. This is a
    /// deliberate, named exception to invariant 3.
    pub possessed: Option<FighterId>,
    pub objective: Objective,
    /// The ground under the battle (M8). `None` is flat and exactly
    /// the battle there has always been. Movement reads it (part 2:
    /// pace by tile, blocking ground refused, flow fields around
    /// it); cover, sight, projectile blocking and height range read
    /// it too (part 4).
    pub terrain: Option<Terrain>,
    pub hold_ticks: [u32; 2],
    pub objective_winner: Option<Side>,
    pub rout_winner: Option<Side>,
    pub(crate) commands_snapshot: Vec<Command>,
    /// Steps taken so far.
    pub tick: u32,
    /// Whether the battle has started. Before it, squads are placed
    /// (`place_squad_before_battle` teleports and dresses at once);
    /// the first step, or `start_battle`, ends the placement phase
    /// and orders queue through commitment as usual.
    battle_started: bool,
    pub seed: u64,
    /// Room for what a step works out on the way. Nothing in them outlives it.
    moving: bodies::Buffers,
    striking: combat::Buffers,
}

impl World {
    /// Blue starts facing +x and Red -x.
    pub fn new(scenario: &Scenario, tuning: Tuning, seed: u64) -> World {
        let fighters: Vec<Fighter> = (0u32..)
            .zip(&scenario.spawns)
            .map(|(id, spawn)| {
                let abilities = spawn.abilities.unwrap_or_else(|| class_base(spawn.troop));
                let stats = stats::derive(
                    spawn.troop,
                    spawn.level,
                    spawn.ai_skill,
                    &spawn.skills,
                    abilities,
                    &spawn.modifiers,
                    &tuning,
                );
                Fighter {
                    id: FighterId(id),
                    side: spawn.side,
                    level: spawn.level,
                    ai_skill: spawn.ai_skill,
                    stands: spawn.stands,
                    pos: spawn.pos,
                    prev_pos: spawn.pos,
                    facing: match spawn.side {
                        Side::Blue => Vec2::X,
                        Side::Red => Vec2::NEG_X,
                    },
                    troop: spawn.troop,
                    home: spawn.pos,
                    arrows_left: spawn.arrows.unwrap_or_else(|| {
                        if spawn.skills.is_empty() {
                            tuning.bow(spawn.troop).map_or(0, |b| b.arrows)
                        } else {
                            skills::profile(&spawn.skills, spawn.level).arrows
                        }
                    }),
                    shot_left: 0,
                    arrows_replenished: 0,
                    health: stats.max_health,
                    guard: stats.max_guard,
                    stamina: stats.max_stamina,
                    stance: Stance::Ready,
                    since_guard_hit: u16::MAX,
                    since_stamina_use: u16::MAX,
                    guard_was_held: false,
                    guard_age: 0,
                    guard_cooldown_left: 0,
                    remembered: None,
                    struck: Vec::new(),
                    slipped: Vec::new(),
                    recoil: 0,
                    pinned_left: 0,
                    knock: Vec2::ZERO,
                    knock_left: 0,
                    pin_immune_left: 0,
                    slowed_left: 0,
                    target: None,
                    skills: spawn.skills.clone(),
                    abilities,
                    modifiers: spawn.modifiers.clone(),
                    stats,
                    swing_primary: None,
                    nerve: stats.nerve,
                    routed: false,
                    engaged: false,
                    opportunity_left: 0,
                    move_speed: 0.0,
                    breath_broke: false,
                    order_compliance: 0.0,
                    order_anchor_score: 0.0,
                    order_role_score: 0.0,
                    order_order_score: 0.0,
                    order_buff: false,
                    squad_coherence: 0.0,
                    shield_wall_locked: false,
                    lunge_swing: false,
                    lunge_left: 0,
                    arc_left: 0,
                    routed_steps: 0,
                    escaped: false,
                }
            })
            .collect();
        let (squads, squad_extra) = grouping::group_squads(&fighters, &scenario.spawns);
        let verb_states = vec![VerbState::default(); fighters.len()];
        // Company battles rout and rally whether or not the scenario
        // calls itself a line fight (M6 playtest); both sides must
        // field a company, so duels and lone champions stay inert.
        let mut world = World {
            history: VecDeque::with_capacity(HISTORY),
            stats_tuning: tuning.clone(),
            line_fight: scenario.line_fight || company_sized(scenario, &tuning),
            terrain: battlefield::terrain_of(scenario.battlefield.as_ref(), &tuning.terrain),
            aura_engine: AuraEngine::new(tuning.aura.clone()),
            tuning,
            fighters,
            projectiles: Vec::new(),
            field_arrows: Vec::new(),
            friendly_hits: Vec::new(),
            squads,
            squad_extra,
            adoptions: Vec::new(),
            ablations: Ablations::default(),
            verb_states,
            aura_sources: Vec::new(),
            aura_fields: Vec::new(),
            company_touched: false,
            shots: 0,
            possessed: None,
            objective: scenario.objective,
            hold_ticks: [0; 2],
            objective_winner: None,
            rout_winner: None,
            commands_snapshot: Vec::new(),
            tick: 0,
            battle_started: false,
            seed,
            moving: bodies::Buffers::default(),
            striking: combat::Buffers::default(),
        };
        world.refresh_flow_fields();
        world.refresh_aura();
        world.refresh_order_states(&[]);
        world.remember(&[]);
        world
    }

    /// `who` as they were `steps_ago` steps ago, 0 being now. The oldest kept if
    /// that is further back than the fight or the memory goes.
    pub fn seen(&self, who: FighterId, steps_ago: u16) -> Option<&Seen> {
        let back = usize::from(steps_ago).min(self.history.len().saturating_sub(1));
        let index = usize::try_from(who.0).ok()?;
        self.history.get(back)?.get(index)
    }

    /// `knocked` are those a knock carried on this step, in list order.
    fn remember(&mut self, knocked: &[FighterId]) {
        // The oldest list is filled again, so a long fight allocates nothing.
        let mut now = if self.history.len() >= HISTORY {
            self.history.pop_back().unwrap_or_default()
        } else {
            Vec::new()
        };
        now.clear();
        now.extend(self.fighters.iter().map(|f| Seen {
            pos: f.pos,
            // The pinned go nowhere of their own, and a knock soon stops: leading
            // either would put them metres from where they will be.
            // A knock can outlast its pin, and its last part leaves none still to come.
            vel: if f.pinned_left > 0 || knocked.binary_search(&f.id).is_ok() {
                Vec2::ZERO
            } else {
                (f.pos - f.prev_pos) * f32::from(STEPS_PER_SECOND)
            },
            facing: f.facing,
            stance: f.stance,
            stamina: f.stamina,
            health: f.health,
            pinned: f.pinned_left > 0,
            pinnable: f.pinned_left == 0 && f.pin_immune_left == 0,
        }));
        self.history.push_front(now);
    }

    /// Advances one step. `commands` holds each fighter's at its id (see
    /// `command::orders`); a fighter past its end does nothing. What happens is
    /// added to `events`, which is not emptied first.
    pub fn step(&mut self, commands: &[Command], events: &mut Vec<Event>) {
        // Only this step's blows deform the ground; `events` is
        // not emptied first, so remember where they start.
        let events_before = events.len();
        // Stepping is fighting: the placement phase ends here even
        // when nobody called `start_battle` first.
        self.battle_started = true;
        self.refresh_stats();
        // Orders ride on commands, so a player and the AI give them the same way.
        for (index, command) in commands.iter().enumerate() {
            let Some(f) = self.fighters.get(index).map(|f| (f.id, f.side)) else {
                continue;
            };
            let (f_id, f_side) = f;
            let command = *command;
            if let Some((kind, order)) = command.order {
                self.set_order(f_side, kind, order);
            }
            if let Some((kind, anyway)) = command.fire_anyway {
                self.set_fire_anyway(f_side, kind, anyway);
            }
            if let Some((squad, order)) = command.squad_order {
                self.issue_squad_order(squad, order);
            }
            if let Some((squad, policy)) = command.squad_policy {
                self.set_target_policy(squad, policy);
            }
            if let Some((squad, kind)) = command.split_squad {
                let members: Vec<FighterId> = self
                    .squad(squad)
                    .map(|s| {
                        s.members
                            .iter()
                            .copied()
                            .filter(|id| {
                                self.fighters
                                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                                    .is_some_and(|m| m.troop == kind)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.split_squad(squad, &members);
            }
            if let Some((into, from)) = command.merge_squads {
                self.merge_squads(into, from);
            }
            if let Some(target) = command.adopt_target {
                self.adopt_fact(f_id, target);
            }
            if let Some(Verb::PersonalShot {
                target: Some(target),
                ..
            }) = command.verb
            {
                // Her shot, her target: a fact for the squad to account
                // for, never an order it copies. Player trumps policy.
                self.adopt_fact(f_id, target);
            }
        }
        self.land_orders();
        self.refresh_order_states(commands);
        let effective = self.effective_commands(commands, events);
        combat::advance_stances(&mut self.fighters, &effective, &self.tuning, events);
        combat::apply_commands(&mut self.fighters, &effective, &self.tuning, events);
        let knocked = &mut self.moving.knocked;
        bodies::move_fighters(
            &mut self.fighters,
            &effective,
            &self.tuning,
            self.terrain.as_ref(),
            knocked,
        );
        bodies::separate(
            &mut self.fighters,
            self.tuning.body_radius,
            self.terrain
                .as_ref()
                .map(|terrain| (terrain, &self.tuning.terrain)),
            &mut self.moving,
        );
        // Before the blows, so that a new pin holds for its full count of steps.
        combat::advance_pins(&mut self.fighters, &self.tuning);
        let book = VerbBook {
            states: &self.verb_states,
            rows: &self.tuning.verbs,
        };
        combat::resolve_verbs(
            &mut self.fighters,
            book,
            &self.tuning,
            events,
            &mut self.striking,
        );
        // Arrows read the snapshot for the shot being loosed.
        self.commands_snapshot = effective;
        let verb_states = std::mem::take(&mut self.verb_states);
        let verb_rows = self.tuning.verbs;
        let book = VerbBook {
            states: &verb_states,
            rows: &verb_rows,
        };
        crate::arrows::loose_and_fly_verbs(self, book, events);
        self.verb_states = verb_states;
        crate::line::update(self, events);
        // Blood and churned ground from this step's blows, before
        // flow fields refresh: a churn bucket crossed reroutes
        // from the next step, blood never reroutes at all.
        self.deform_from_events(&events[events_before..]);
        crate::breath::regenerate(&mut self.fighters, &self.tuning, &self.aura_fields, events);
        self.follow_anchors();
        self.refresh_flow_fields();
        self.prune_claims();
        self.refresh_aura();
        self.tick = self.tick.saturating_add(1);
        // Lent out, as `remember` needs the whole world, and put back.
        let knocked = std::mem::take(&mut self.moving.knocked);
        self.remember(&knocked);
        self.moving.knocked = knocked;
    }

    /// Recomputes every derived sheet if the tuning in force has moved
    /// since they were derived. Current health, guard and stamina are
    /// kept, capped at the new maxima: a slider neither heals nor wounds.
    pub fn refresh_stats(&mut self) {
        if self.tuning == self.stats_tuning {
            return;
        }
        self.stats_tuning = self.tuning.clone();
        for f in &mut self.fighters {
            f.stats = stats::derive(
                f.troop,
                f.level,
                f.ai_skill,
                &f.skills,
                f.abilities,
                &f.modifiers,
                &self.tuning,
            );
            f.health = f.health.min(f.stats.max_health);
            f.guard = f.guard.min(f.stats.max_guard);
            f.stamina = f.stamina.min(f.stats.max_stamina);
        }
    }

    /// Equal for two fights in the same state on the same build.
    pub fn state_hash(&self) -> u64 {
        // Naming every field means a new one does not compile until it is hashed or
        // left out on purpose. Tuning and seed are what a fight is given, not its state.
        let World {
            // What the past looked like follows from the states hashed before.
            history: _,
            tuning: _,
            stats_tuning: _,
            fighters,
            projectiles,
            field_arrows,
            friendly_hits,
            squads,
            squad_extra,
            adoptions,
            ablations,
            verb_states,
            aura_sources: _,
            aura_fields: _,
            aura_engine,
            company_touched,
            shots,
            tick,
            battle_started,
            seed: _,
            moving: _,
            striking: _,
            line_fight,
            objective: _,
            // Given, like tuning and seed: the spec determines the
            // painted grid, so that is not state. Its sparse
            // overlay is state — blood, churn, placed bridges —
            // hashed below only where present, so flat and
            // untouched-terrain fights hash as they always did.
            terrain,
            hold_ticks,
            objective_winner,
            rout_winner,
            commands_snapshot: _,
            possessed: _,
        } = self;
        let mut hasher = DefaultHasher::new();
        tick.hash(&mut hasher);
        // Started at tick 0 is the one state the tick does not imply;
        // hashing only it keeps every stepped fight's hash as it was.
        if *battle_started && *tick == 0 {
            battle_started.hash(&mut hasher);
        }
        for f in fighters {
            hash_fighter(f, &mut hasher);
        }
        // Only when there is something to hash, so a fight with no arrows, orders
        // or friendly hits hashes as it did before M4.
        if !field_arrows.is_empty() {
            for at in field_arrows {
                hash_vector(*at, &mut hasher);
            }
        }
        if !projectiles.is_empty() || !friendly_hits.is_empty() || *shots > 0 {
            shots.hash(&mut hasher);
            friendly_hits.hash(&mut hasher);
            for p in projectiles {
                (p.by, p.side, p.arcing, p.left).hash(&mut hasher);
                hash_vector(p.pos, &mut hasher);
                hash_vector(p.vel, &mut hasher);
                hash_vector(p.landing, &mut hasher);
                p.height.to_bits().hash(&mut hasher);
            }
        }
        // Squad state is hashed once it has moved since spawn; the
        // spawn grouping follows from the fighters hashed above, and
        // scripted spawn orders hash through the legacy reading below,
        // so an untouched fight hashes as it did before M6.
        let legacy_orders: Vec<Option<Order>> = [Side::Blue, Side::Red]
            .into_iter()
            .flat_map(|side| TroopKind::ALL.into_iter().map(move |kind| (side, kind)))
            .map(|(side, kind)| {
                squads
                    .iter()
                    .position(|squad| {
                        squad.side == side
                            && squad.members.iter().any(|id| {
                                fighters
                                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                                    .is_some_and(|f| f.troop == kind)
                            })
                    })
                    .and_then(|at| match squad_extra[at].legacy {
                        Some(legacy) => legacy,
                        None => Some(legacy_order_of(squad_extra[at].executing)),
                    })
            })
            .collect();
        let any_fire_anyway = squad_extra.iter().any(|extra| extra.fire_anyway);
        if legacy_orders.iter().any(Option::is_some) || any_fire_anyway {
            legacy_orders.hash(&mut hasher);
            for extra in squad_extra {
                extra.fire_anyway.hash(&mut hasher);
            }
        }
        if *company_touched {
            hash::hash_company(squads, squad_extra, adoptions, ablations, &mut hasher);
        }
        // Verb bookkeeping and source-loss shocks hash when present.
        if verb_states
            .iter()
            .any(|state| *state != VerbState::default())
        {
            for state in verb_states {
                hash_verb_state(state, &mut hasher);
            }
        }
        if !aura_engine.shocks().is_empty() {
            aura_engine.shocks().hash(&mut hasher);
        }
        if *line_fight {
            (hold_ticks, objective_winner, rout_winner).hash(&mut hasher);
        }
        if let Some(terrain) = terrain
            && !terrain.overlays().is_empty()
        {
            for entry in terrain.overlays() {
                (entry.tile, entry.kind, entry.strength).hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy knows others only as remembered, so the memory must lose the
    /// withdrawn fighter as well.
    #[test]
    fn the_withdrawn_are_never_seen_standing() {
        let duel = crate::scenario::by_name("duel").expect("built in");
        let mut world = World::new(&duel, Tuning::default(), 1);
        world.withdraw(FighterId(0));
        for ago in [0, 1, 24] {
            let seen = world.seen(FighterId(0), ago).map(|s| s.stance);
            assert_eq!(seen, Some(Stance::Down), "{ago} steps ago");
        }
    }
}
