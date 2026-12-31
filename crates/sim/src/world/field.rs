//! Aura field refresh and verb bookkeeping accessors (M6 part 5
//! wiring), split from `world.rs` for the code-size cap. Same
//! ownership: sources, fields and shock state live on the world.

use super::*;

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
        let update = self
            .aura_engine
            .update(self.tick, &self.aura_sources, &troops);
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

    /// Claims by or on the fallen are spent; the accounting must not
    /// keep bows off a target nobody is claiming any more.
    pub(super) fn prune_claims(&mut self) {
        for extra in &mut self.squad_extra {
            extra.claims.retain(|(claimer, target)| {
                [claimer, target].iter().all(|id| {
                    self.fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                        .is_some_and(|f| f.stance != Stance::Down)
                })
            });
        }
    }
}
