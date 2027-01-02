//! Aura field refresh and verb bookkeeping accessors (M6 part 5
//! wiring), split from `world.rs` for the code-size cap. Same
//! ownership: sources, fields and shock state live on the world.

use super::*;
use crate::skills::{ArcherProfile, Known};

impl World {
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
            .filter(|f| !f.is_down())
            .filter_map(|f| {
                aura_source_for(
                    AuraSourceId(f.id.0),
                    f.id,
                    f.abilities,
                    f.level,
                    Known {
                        book: &self.tuning.library.skills,
                        ids: &f.skills,
                        gear: f.troop,
                    },
                    &self.tuning.aura,
                )
                .map(|source| ResolvedAura {
                    source,
                    pos: f.pos,
                    side: f.side,
                })
            })
            .collect();
        // Only the standing read a field: the down are not
        // calculated for, and no source-loss shock is owed to them.
        let troops: Vec<_> = self
            .fighters
            .iter()
            .filter(|f| !f.is_down())
            .map(|f| (f.id, f.pos, f.side))
            .collect();
        let update = self
            .aura_engine
            .update(self.tick, &self.aura_sources, &troops);
        self.aura_fields = self
            .fighters
            .iter()
            .map(|f| AuraField::unaided(f.id))
            .collect();
        for field in update.fields {
            if let Some(slot) = self
                .aura_fields
                .get_mut(usize::try_from(field.fighter.0).unwrap_or(usize::MAX))
            {
                *slot = field;
            }
        }
        for (who, dip) in update.shocks_started {
            if let Some(f) = self
                .fighters
                .get_mut(usize::try_from(who.0).unwrap_or(usize::MAX))
                && !f.is_down()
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

    /// Whether `who` has a dash under way. The stance reads Ready
    /// through the travel, so place-keeping must ask this too.
    pub fn dashing(&self, who: FighterId) -> bool {
        self.verb_states
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))
            .is_some_and(|state| state.dash.is_some())
    }

    /// Steps before `who` may fire `verb` again; 0 is ready.
    pub fn verb_cooldown(&self, who: FighterId, verb: Verb) -> u16 {
        self.verb_states
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))
            .map_or(0, |state| state.cooldown_left(verb))
    }

    /// Effective commands for this step, with verbs advanced and new
    /// verbs applied: hold fire strips a shot unless it is the
    /// shooter's own personal shot, a locked shield wall holds
    /// shields' guards up, and a brace pulse keeps its guard. Verbs
    /// under way first, then new verbs on commands, so a cooldown of
    /// N steps is ready N steps later and a player and the AI resolve
    /// through the same door.
    pub(super) fn effective_commands(
        &mut self,
        commands: &[Command],
        events: &mut Vec<Event>,
    ) -> Vec<Command> {
        self.commands_snapshot.clear();
        self.commands_snapshot.extend_from_slice(commands);
        let mut effective = std::mem::take(&mut self.commands_snapshot);
        let decided = self.is_over();
        for f in &self.fighters {
            if f.is_down() {
                continue;
            }
            let index = usize::try_from(f.id.0).unwrap_or(usize::MAX);
            let Some(command) = effective.get_mut(index) else {
                continue;
            };
            if f.routed {
                // Broken troops execute no verb, attack or shot,
                // whoever sent the command; movement and guard are
                // the rout itself and pass. Squad toggles below do
                // not reach them either.
                command.verb = None;
                command.attack_pressed = false;
                command.attack_held = false;
                command.shove_pressed = false;
                command.dodge_pressed = false;
                command.shoot_pressed = false;
                command.shoot_held = false;
                continue;
            }
            if decided {
                // A decided battle looses and swings nothing more:
                // the losers run, the victors let them.
                command.shoot_pressed = false;
                command.shoot_held = false;
                command.attack_pressed = false;
                command.attack_held = false;
                command.shove_pressed = false;
                if matches!(command.verb, Some(Verb::PersonalShot { .. })) {
                    command.verb = None;
                }
            }
            let Some(squad) = self.squad_of(f.id) else {
                continue;
            };
            let Some(at) = self.squad_at(squad) else {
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
        }
        for f in &mut self.fighters {
            f.prev_pos = f.pos;
        }
        bodies::advance_verbs(
            &mut self.fighters,
            &mut self.verb_states,
            &self.tuning,
            &self.tuning.verbs,
            self.terrain.as_ref(),
            events,
        );
        for (index, command) in effective.iter().enumerate() {
            if let Some(verb) = command.verb
                && let Some(who) = self.fighters.get(index).map(|f| f.id)
            {
                // A refused verb (cooldown, cost) is a no-op.
                let _refused = apply_verb(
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
        effective
    }

    /// Claims by the fallen or the routed, and on the fallen — or
    /// on the routed, without a charge to pursue them — are spent;
    /// the accounting must not keep bows off a target nobody is
    /// claiming any more, nor on a man nobody should still shoot.
    pub(super) fn prune_claims(&mut self) {
        for extra in &mut self.squad_extra {
            let charge = extra.executing == SquadOrder::Charge;
            extra.claims.retain(|(claimer, target)| {
                let claimer_stands = self
                    .fighters
                    .get(usize::try_from(claimer.0).unwrap_or(usize::MAX))
                    .is_some_and(|f| !f.is_down() && !f.routed);
                let target_stands = self
                    .fighters
                    .get(usize::try_from(target.0).unwrap_or(usize::MAX))
                    .is_some_and(|f| !f.is_down() && (charge || !f.routed));
                claimer_stands && target_stands
            });
        }
    }
}

impl World {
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
        let up = |f: &Fighter| f.side == side && !f.is_down();
        // Blue is spawned first and Red last, so each is looked for from its
        // own end. Every soldier asks this every step.
        match side {
            Side::Blue => self.fighters.iter().any(up),
            Side::Red => self.fighters.iter().rev().any(up),
        }
    }
}

impl World {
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
}

/// Arrows a spawn starts with: its own count, else its skills'
/// profile, else its bow's. None without a bow.
pub(super) fn spawn_arrows(
    spawn: &crate::scenario::Spawn,
    sheet: &ArcherProfile,
    tuning: &Tuning,
) -> u16 {
    spawn.arrows.unwrap_or_else(|| {
        let book = &tuning.library.skills;
        let skilled = spawn
            .skills
            .iter()
            .any(|&id| skills::usable(book, id, spawn.troop));
        tuning
            .bow(spawn.troop)
            .map_or(0, |b| if skilled { sheet.arrows } else { b.arrows })
    })
}
