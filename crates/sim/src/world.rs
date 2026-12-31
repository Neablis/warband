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

use crate::bodies;
use crate::combat::{self, Event};
use crate::command::Command;
use crate::breath::{VerbBook, VerbState, apply_verb};
use crate::company::{
    Ablations, AdoptionEvent, AdoptionKind, Anchor, AuraField, AuraSourceId, CompanySnapshot,
    Squad, SquadId, SquadOrder, TargetPolicy, Verb,
};
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::scenario::{Objective, Scenario};
use crate::skills;
use crate::stats::aura::{self, AuraEngine, ResolvedAura};
use crate::stats::{self, aura_source_for, class_base};
use crate::troops::{Order, TroopKind, troop};
use crate::tuning::Tuning;

mod company;
mod grouping;
mod hash;

use hash::{hash_fighter, hash_squad_order, hash_vector, legacy_order_of, squad_order_of};

pub const STEPS_PER_SECOND: u16 = 60;

/// Steps of each fighter's past that are kept: enough for the slowest reaction.
const HISTORY: usize = 25;

/// What can be seen of a fighter from outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub pos: Vec2,
    /// Metres per second over the step that ended here.
    pub vel: Vec2,
    pub facing: Vec2,
    pub stance: Stance,
    pub stamina: f32,
    pub health: f32,
    pub pinned: bool,
    /// Neither pinned nor resting from a pin.
    pub pinnable: bool,
}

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
    pub objective: Objective,
    pub hold_ticks: [u32; 2],
    pub objective_winner: Option<Side>,
    pub rout_winner: Option<Side>,
    pub(crate) commands_snapshot: Vec<Command>,
    /// Steps taken so far.
    pub tick: u32,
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
                }
            })
            .collect();
        let (squads, squad_extra) = grouping::group_squads(&fighters, &scenario.spawns);
        let verb_states = vec![VerbState::default(); fighters.len()];
        let aura_engine = AuraEngine::new(tuning.aura.clone());
        let mut world = World {
            history: VecDeque::with_capacity(HISTORY),
            stats_tuning: tuning.clone(),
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
            aura_engine,
            company_touched: false,
            shots: 0,
            line_fight: scenario.line_fight,
            objective: scenario.objective,
            hold_ticks: [0; 2],
            objective_winner: None,
            rout_winner: None,
            commands_snapshot: Vec::new(),
            tick: 0,
            seed,
            moving: bodies::Buffers::default(),
            striking: combat::Buffers::default(),
        };
        world.refresh_aura();
        world.remember(&[]);
        world
    }

    /// Recomputes aura sources and fields from who stands where now.
    /// A source that ended since the last refresh costs the troops who
    /// stood in it one capped nerve dip and a latency spike (the
    /// engine's shock), never a chain. With the aura ablation off the
    /// field is neutral and no shock is owed.
    pub(crate) fn refresh_aura(&mut self) {
        if !self.ablations.aura {
            self.aura_sources.clear();
            self.aura_fields = self
                .fighters
                .iter()
                .map(|f| AuraField::unaided(f.id))
                .collect();
            self.aura_engine = AuraEngine::new(self.tuning.aura.clone());
            return;
        }
        self.aura_sources = self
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
                    &self.tuning.aura,
                )
                .map(|source| ResolvedAura {
                    source,
                    pos: f.pos,
                    side: f.side,
                })
            })
            .collect();
        let troops: Vec<_> = self
            .fighters
            .iter()
            .map(|f| (f.id, f.pos, f.side))
            .collect();
        let update = self.aura_engine.update(self.tick, &self.aura_sources, &troops);
        self.aura_fields = update.fields;
        for (who, dip) in update.shocks_started {
            if let Some(f) = self
                .fighters
                .get_mut(usize::try_from(who.0).unwrap_or(usize::MAX))
                && f.stance != Stance::Down
            {
                f.nerve = (f.nerve - dip).max(0.0);
            }
        }
    }

    /// One fighter's aura field from the last refresh.
    pub fn aura_field(&self, who: FighterId) -> AuraField {
        self.aura_fields
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))
            .cloned()
            .unwrap_or_else(|| AuraField::unaided(who))
    }

    /// Every fighter's aura field, at fighter ids.
    pub fn aura_fields(&self) -> &[AuraField] {
        &self.aura_fields
    }

    /// Steps before `who` may fire `verb` again; 0 is ready.
    pub fn verb_cooldown(&self, who: FighterId, verb: Verb) -> u16 {
        self.verb_states
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))
            .map_or(0, |state| state.cooldown_left(verb))
    }

    /// Takes `who` out before the first step, as though never there, but keeps its
    /// place in the list, so that everyone else keeps their id and so their dice.
    pub(crate) fn withdraw(&mut self, who: FighterId) {
        let at = usize::try_from(who.0).ok();
        if let Some(f) = at.and_then(|i| self.fighters.get_mut(i)) {
            f.stance = Stance::Down;
            f.health = 0.0;
            // No one may see it as it was before.
            self.history.clear();
            self.remember(&[]);
        }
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
        // Effective commands: hold fire strips a shot unless it is the
        // shooter's own personal shot, and a locked shield wall holds
        // shields' guards up. Everything else passes through untouched.
        self.commands_snapshot.clear();
        self.commands_snapshot.extend_from_slice(commands);
        let mut effective = std::mem::take(&mut self.commands_snapshot);
        for f in &self.fighters {
            let Some(squad) = self.squad_of(f.id) else {
                continue;
            };
            let Some(at) = self.squad_at(squad) else {
                continue;
            };
            let index = usize::try_from(f.id.0).unwrap_or(usize::MAX);
            let Some(command) = effective.get_mut(index) else {
                continue;
            };
            if self.squad_extra[at].hold_fire
                && !matches!(command.verb, Some(Verb::PersonalShot { .. }))
            {
                command.shoot_pressed = false;
                command.shoot_held = false;
            }
            if matches!(command.verb, Some(Verb::BracePulse)) {
                // The pulse is a timed guard; the same step must not
                // lower it again for want of a guard press beside it.
                command.guard = true;
            }
            if self.squad_extra[at].shield_wall
                && troop(f.troop).guard_stops_arrows
                && !command.attack_pressed
                && !command.dodge_pressed
            {
                command.guard = true;
            }
        }
        for f in &mut self.fighters {
            f.prev_pos = f.pos;
        }
        // Verbs under way first, then new verbs on commands, then the
        // ordinary step: a cooldown of N steps is ready N steps later,
        // and a player and the AI resolve through the same door.
        bodies::advance_verbs(
            &mut self.fighters,
            &mut self.verb_states,
            &self.tuning,
            &self.tuning.verbs,
            events,
        );
        for (index, command) in effective.iter().enumerate() {
            if let Some(verb) = command.verb
                && let Some(who) = self.fighters.get(index).map(|f| f.id)
            {
                let _ = apply_verb(
                    &mut self.fighters,
                    &mut self.verb_states,
                    who,
                    verb,
                    &self.tuning,
                    &self.tuning.verbs,
                    events,
                );
            }
        }
        combat::advance_stances(&mut self.fighters, &effective, &self.tuning, events);
        combat::apply_commands(&mut self.fighters, &effective, &self.tuning, events);
        let knocked = &mut self.moving.knocked;
        bodies::move_fighters(&mut self.fighters, &effective, &self.tuning, knocked);
        bodies::separate(
            &mut self.fighters,
            self.tuning.body_radius,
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
        crate::breath::regenerate(
            &mut self.fighters,
            &self.tuning,
            &self.aura_fields,
            events,
        );
        self.follow_anchors();
        // Claims by or on the fallen are spent; the accounting must
        // not keep bows off a target nobody is claiming any more.
        for extra in &mut self.squad_extra {
            extra.claims.retain(|(claimer, target)| {
                [claimer, target].iter().all(|id| {
                    self.fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                        .is_some_and(|f| f.stance != Stance::Down)
                })
            });
        }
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

    /// The side still standing once the other has no one. `None` while both
    /// stand, and when neither does.
    pub fn winner(&self) -> Option<Side> {
        if let Some(w) = self.objective_winner.or(self.rout_winner) {
            return Some(w);
        }
        match (self.stands(Side::Blue), self.stands(Side::Red)) {
            (true, false) => Some(Side::Blue),
            (false, true) => Some(Side::Red),
            (true, true) | (false, false) => None,
        }
    }

    /// True once either side, or both, has no one standing.
    pub fn is_over(&self) -> bool {
        self.winner().is_some() || !(self.stands(Side::Blue) && self.stands(Side::Red))
    }

    fn stands(&self, side: Side) -> bool {
        self.fighters
            .iter()
            .any(|f| f.side == side && f.stance != Stance::Down)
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
            seed: _,
            moving: _,
            striking: _,
            line_fight,
            objective: _,
            hold_ticks,
            objective_winner,
            rout_winner,
            commands_snapshot: _,
        } = self;
        let mut hasher = DefaultHasher::new();
        tick.hash(&mut hasher);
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
            for (squad, extra) in squads.iter().zip(squad_extra) {
                squad.id.hash(&mut hasher);
                squad.side.hash(&mut hasher);
                squad.members.hash(&mut hasher);
                hash_vector(squad.anchor.pos, &mut hasher);
                hash_vector(squad.anchor.facing, &mut hasher);
                squad.anchor.width.to_bits().hash(&mut hasher);
                hash_squad_order(squad.order, &mut hasher);
                squad.target_policy.hash(&mut hasher);
                (squad.issued_tick, squad.commitment_until).hash(&mut hasher);
                hash_squad_order(extra.executing, &mut hasher);
                for (order, lands) in &extra.pending {
                    hash_squad_order(*order, &mut hasher);
                    lands.hash(&mut hasher);
                }
                (extra.hold_fire, extra.shield_wall, extra.executed_changes).hash(&mut hasher);
                extra.claims.hash(&mut hasher);
            }
            adoptions.hash(&mut hasher);
            if *ablations != Ablations::default() {
                ablations.hash(&mut hasher);
            }
        }
        // Verb bookkeeping and source-loss shocks change what can
        // happen next, so they hash when there is any. Aura fields and
        // sources follow from the fighters and tuning hashed above.
        if verb_states.iter().any(|state| *state != VerbState::default()) {
            for state in verb_states {
                state.hash_state(&mut hasher);
            }
        }
        if !aura_engine.shocks().is_empty() {
            aura_engine.shocks().hash(&mut hasher);
        }
        if *line_fight {
            (hold_ticks, objective_winner, rout_winner).hash(&mut hasher);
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
