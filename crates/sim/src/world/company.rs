//! Squad grouping, orders and intent adoption (M6 part 2), split from
//! `world.rs` for the code-size cap. Same ownership.

use super::*;

impl World {
    /// Every squad, in id order.
    pub fn squads(&self) -> &[Squad] {
        &self.squads
    }

    /// One squad by id.
    pub fn squad(&self, id: SquadId) -> Option<&Squad> {
        self.squads.iter().find(|squad| squad.id == id)
    }

    /// The squad a fighter belongs to, if any.
    pub fn squad_of(&self, who: FighterId) -> Option<SquadId> {
        self.squads
            .iter()
            .find(|squad| squad.members.contains(&who))
            .map(|squad| squad.id)
    }

    pub(super) fn squad_at(&self, id: SquadId) -> Option<usize> {
        self.squads.iter().position(|squad| squad.id == id)
    }

    /// The order a squad is executing now, which is the order it already
    /// had until a newer one's commitment tick arrives.
    pub fn executed_order(&self, id: SquadId) -> Option<SquadOrder> {
        self.squad_at(id).map(|at| self.squad_extra[at].executing)
    }

    /// Executed order changes so far: the order-spam measure's numerator.
    pub fn executed_order_changes(&self, id: SquadId) -> u32 {
        self.squad_at(id)
            .map_or(0, |at| self.squad_extra[at].executed_changes)
    }

    /// Whether the squad's shooters are holding fire.
    pub fn hold_fire(&self, id: SquadId) -> bool {
        self.squad_at(id)
            .is_some_and(|at| self.squad_extra[at].hold_fire)
    }

    /// Whether the squad's shields are locked in a wall.
    pub fn shield_wall(&self, id: SquadId) -> bool {
        self.squad_at(id)
            .is_some_and(|at| self.squad_extra[at].shield_wall)
    }

    /// Every adoption event so far, oldest first.
    pub fn adoption_events(&self) -> &[AdoptionEvent] {
        &self.adoptions
    }

    /// What the command overlay shows: squads, adoptions, aura radii
    /// and the troops a source reaches, all read-only.
    pub fn company_snapshot(&self) -> CompanySnapshot {
        let troops: Vec<_> = self
            .fighters
            .iter()
            .map(|f| (f.id, f.pos, f.side))
            .collect();
        let (auras, affected) = if self.ablations.aura {
            aura::overlay(&self.aura_sources, &troops, &self.tuning.aura)
        } else {
            (Vec::new(), Vec::new())
        };
        CompanySnapshot {
            squads: self.squads.clone(),
            adoptions: self.adoptions.clone(),
            auras,
            affected,
        }
    }

    /// Ticks an order to this squad takes to land: three times the
    /// slowest standing member's reaction, scaled by the slowest
    /// member's aura latency channel, plus any source-loss spike a
    /// member is in. A rookie squad (24-step reaction) lands in 72
    /// ticks unaided and about 24 at one full source, the re-pressure
    /// test's starting rows. Rookies alone still execute, late.
    fn order_latency(&self, at: usize) -> u32 {
        let members: Vec<&Fighter> = self.squads[at]
            .members
            .iter()
            .filter_map(|id| {
                self.fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            })
            .filter(|f| f.stance != Stance::Down)
            .collect();
        let slowest = members
            .iter()
            .map(|f| u32::from(f.stats.reaction_steps))
            .max()
            .unwrap_or(1);
        let base = slowest.saturating_mul(3).max(1);
        if !self.ablations.aura {
            return base;
        }
        // The slowest member sets the pace, at their field's latency
        // channel; a member in source-loss shock adds the spike.
        let mut latency = 1u32;
        for f in &members {
            let field = self.aura_field(f.id);
            let channel = if field.channels.latency.is_finite() {
                field.channels.latency.clamp(0.05, 2.0)
            } else {
                1.0
            };
            let own = aura::latency_ticks(&field, &self.tuning.aura);
            let spike = self
                .aura_engine
                .latency_ticks_for(f.id, &field, self.tick)
                .saturating_sub(own);
            let mine = ((base as f32 * channel).round() as u32)
                .max(1)
                .saturating_add(spike);
            latency = latency.max(mine);
        }
        latency
    }

    /// Issues an order to a squad. It is adopted wholesale: the squad
    /// executes its current order until the commitment tick, then this
    /// one, and nothing countermands it. Re-issuing a different order
    /// before commitment restarts the latency and costs every standing
    /// member `nerve.shock_base` nerve, so spam is priced, not free.
    /// Re-issuing the order already executing or already pending is a
    /// no-op. Returns false for an unknown squad or a non-finite anchor.
    pub fn issue_squad_order(&mut self, id: SquadId, order: SquadOrder) -> bool {
        let Some(at) = self.squad_at(id) else {
            return false;
        };
        if let SquadOrder::MoveTo(anchor) = order
            && !(anchor.pos.is_finite() && anchor.facing.is_finite() && anchor.width.is_finite())
        {
            return false;
        }
        let toggle = matches!(
            order,
            SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_)
        );
        let extra = &self.squad_extra[at];
        if extra.pending.iter().any(|(pending, _)| *pending == order)
            || (!toggle
                && extra.pending.iter().all(|(pending, _)| {
                    matches!(
                        pending,
                        SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_)
                    )
                })
                && extra.executing == order)
        {
            return true;
        }
        let replacing = extra.pending.iter().any(|(pending, _)| {
            matches!(
                pending,
                SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_)
            ) == toggle
        });
        if replacing {
            // Changing your mind mid-commitment is the cohesion cost.
            let cost = self.tuning.nerve.shock_base;
            let members = self.squads[at].members.clone();
            for member in members {
                if let Some(f) = self
                    .fighters
                    .get_mut(usize::try_from(member.0).unwrap_or(usize::MAX))
                    && f.stance != Stance::Down
                {
                    f.nerve = (f.nerve - cost).max(0.0);
                }
            }
        }
        let latency = self.order_latency(at);
        let lands = self.tick.saturating_add(latency);
        self.squads[at].order = order;
        self.squads[at].issued_tick = self.tick;
        self.squad_extra[at].pending.retain(|(pending, _)| {
            matches!(
                pending,
                SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_)
            ) != toggle
        });
        self.squad_extra[at].pending.push((order, lands));
        self.squads[at].commitment_until = self.squad_extra[at]
            .pending
            .iter()
            .map(|(_, tick)| *tick)
            .max()
            .unwrap_or(lands);
        self.company_touched = true;
        true
    }

    /// Sets a squad's target policy. Policy is a default the individual
    /// may break at a positional price, never a cage, so it lands at
    /// once rather than through order commitment.
    pub fn set_target_policy(&mut self, id: SquadId, policy: TargetPolicy) -> bool {
        let Some(at) = self.squad_at(id) else {
            return false;
        };
        self.squads[at].target_policy = policy;
        self.company_touched = true;
        true
    }

    /// Adopts a soldier's chosen target as fact: the squad accounts for
    /// it through claimed-target accounting and does not copy it. One
    /// event per soldier per target, however often it is reported.
    /// Returns whether the claim stands; with the adoption ablation off
    /// nothing is claimed and no event is recorded.
    pub fn adopt_fact(&mut self, who: FighterId, target: FighterId) -> bool {
        if !self.ablations.adoption {
            return false;
        }
        let fighter = |id: FighterId| {
            self.fighters
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
        };
        let (Some(who_f), Some(target_f)) = (fighter(who), fighter(target)) else {
            return false;
        };
        if who_f.side == target_f.side
            || who_f.stance == Stance::Down
            || target_f.stance == Stance::Down
        {
            return false;
        }
        let Some(squad) = self.squad_of(who) else {
            return false;
        };
        let Some(at) = self.squad_at(squad) else {
            return false;
        };
        let claims = &mut self.squad_extra[at].claims;
        if claims.contains(&(who, target)) {
            return true;
        }
        claims.retain(|(claimer, _)| *claimer != who);
        claims.push((who, target));
        self.adoptions.push(AdoptionEvent {
            tick: self.tick,
            squad,
            kind: AdoptionKind::FactAdopted { who, target },
        });
        self.company_touched = true;
        true
    }

    /// Targets claimed by members of a squad, claimer then target.
    pub fn claimed_targets(&self, id: SquadId) -> Vec<(FighterId, FighterId)> {
        self.squad_at(id)
            .map_or_else(Vec::new, |at| self.squad_extra[at].claims.clone())
    }

    /// Who a squad member fights under the squad's target policy,
    /// accounting for claimed targets: a target claimed by someone else
    /// is passed over unless the policy is `Focus`, and the claimer
    /// keeps their own. This is the accounting part 5's execution
    /// consumes; it chooses nobody's purpose.
    pub fn policy_target(&self, id: SquadId, who: FighterId) -> Option<FighterId> {
        let at = self.squad_at(id)?;
        let squad = &self.squads[at];
        let me = self
            .fighters
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))?;
        let standing_enemy = |f: &Fighter| f.side != squad.side && f.stance != Stance::Down;
        if self.ablations.adoption
            && let Some((_, target)) = self.squad_extra[at]
                .claims
                .iter()
                .find(|(claimer, _)| *claimer == who)
            && let Some(f) = self
                .fighters
                .get(usize::try_from(target.0).unwrap_or(usize::MAX))
            && standing_enemy(f)
        {
            return Some(*target);
        }
        if let TargetPolicy::Focus(target) = squad.target_policy {
            return self
                .fighters
                .get(usize::try_from(target.0).unwrap_or(usize::MAX))
                .filter(|f| standing_enemy(f))
                .map(|f| f.id);
        }
        let claimed_by_other = |f: &Fighter| {
            self.ablations.adoption
                && self.squad_extra[at]
                    .claims
                    .iter()
                    .any(|(claimer, target)| *target == f.id && *claimer != who)
        };
        let pick = |skip_claimed: bool| {
            self.fighters
                .iter()
                .filter(|f| standing_enemy(f) && !(skip_claimed && claimed_by_other(f)))
                .min_by(|a, b| {
                    let key = |f: &Fighter| match squad.target_policy {
                        TargetPolicy::Weakest => (0u8, f.health, me.pos.distance(f.pos)),
                        TargetPolicy::RangedFirst => (
                            u8::from(!troop(f.troop).has_bow),
                            me.pos.distance(f.pos),
                            f.health,
                        ),
                        TargetPolicy::Nearest | TargetPolicy::Focus(_) => {
                            (0u8, me.pos.distance(f.pos), f.health)
                        }
                    };
                    key(a)
                        .0
                        .cmp(&key(b).0)
                        .then_with(|| key(a).1.total_cmp(&key(b).1))
                        .then_with(|| key(a).2.total_cmp(&key(b).2))
                        .then_with(|| a.id.cmp(&b.id))
                })
                .map(|f| f.id)
        };
        pick(true).or_else(|| pick(false))
    }

    /// Splits `members` out of a squad into a new one keeping the
    /// anchor, order, policy and commitment. No member ends in two
    /// squads. Returns the new squad's id, or `None` if the split
    /// names nobody, everybody, or a non-member.
    pub fn split_squad(&mut self, id: SquadId, members: &[FighterId]) -> Option<SquadId> {
        let at = self.squad_at(id)?;
        if members.is_empty()
            || members.len() >= self.squads[at].members.len()
            || !members
                .iter()
                .all(|member| self.squads[at].members.contains(member))
        {
            return None;
        }
        let mut leaving: Vec<FighterId> = members.to_vec();
        leaving.sort();
        leaving.dedup();
        if leaving.len() >= self.squads[at].members.len() {
            return None;
        }
        self.squads[at].members.retain(|m| !leaving.contains(m));
        let new_id = SquadId(
            self.squads
                .iter()
                .map(|squad| squad.id.0)
                .max()
                .unwrap_or(0)
                .saturating_add(1),
        );
        let mut squad = self.squads[at].clone();
        squad.id = new_id;
        squad.members = leaving.clone();
        let mut extra = self.squad_extra[at].clone();
        extra
            .claims
            .retain(|(claimer, _)| leaving.contains(claimer));
        self.squad_extra[at]
            .claims
            .retain(|(claimer, _)| !leaving.contains(claimer));
        self.squads.push(squad);
        self.squad_extra.push(extra);
        self.company_touched = true;
        Some(new_id)
    }

    /// Merges `from` into `into`, keeping `into`'s anchor, order and
    /// policy. Same side only; ids of surviving squads do not move.
    pub fn merge_squads(&mut self, into: SquadId, from: SquadId) -> bool {
        if into == from {
            return false;
        }
        let (Some(into_at), Some(from_at)) = (self.squad_at(into), self.squad_at(from)) else {
            return false;
        };
        if self.squads[into_at].side != self.squads[from_at].side {
            return false;
        }
        let members = self.squads[from_at].members.clone();
        let claims = self.squad_extra[from_at].claims.clone();
        self.squads[into_at].members.extend(members);
        self.squads[into_at].members.sort();
        for claim in claims {
            if !self.squad_extra[into_at].claims.contains(&claim) {
                self.squad_extra[into_at].claims.push(claim);
            }
        }
        self.squads.remove(from_at);
        self.squad_extra.remove(from_at);
        self.company_touched = true;
        true
    }

    /// The legacy per-type order in force, translated from the first
    /// squad holding that type on that side. For the readers part 5
    /// and part 6 replace; new code reads squads.
    pub fn order(&self, side: Side, kind: TroopKind) -> Option<Order> {
        let at = self.squad_holding(side, kind)?;
        if let Some(legacy) = self.squad_extra[at].legacy {
            return legacy;
        }
        Some(legacy_order_of(self.squad_extra[at].executing))
    }

    /// Issues a legacy per-type order, translated into squad orders
    /// with the same commitment latency as any other order.
    pub fn set_order(&mut self, side: Side, kind: TroopKind, order: Order) {
        let squads: Vec<SquadId> = self
            .squads
            .iter()
            .filter(|squad| squad.side == side)
            .filter(|squad| {
                squad.members.iter().any(|id| {
                    self.fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                        .is_some_and(|f| f.troop == kind)
                })
            })
            .map(|squad| squad.id)
            .collect();
        for id in squads {
            if self.issue_squad_order(id, squad_order_of(order))
                && let Some(at) = self.squad_at(id)
            {
                // `Reserve` and the type default have no squad-order
                // spelling yet; remember the legacy reading until the
                // order executes, then clear it in `land_orders`.
                self.squad_extra[at].legacy = Some(Some(order));
            }
        }
    }

    fn squad_holding(&self, side: Side, kind: TroopKind) -> Option<usize> {
        self.squads.iter().position(|squad| {
            squad.side == side
                && squad.members.iter().any(|id| {
                    self.fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                        .is_some_and(|f| f.troop == kind)
                })
        })
    }

    pub fn fire_anyway(&self, side: Side, kind: TroopKind) -> bool {
        self.squad_holding(side, kind)
            .is_some_and(|at| self.squad_extra[at].fire_anyway)
    }

    pub fn set_fire_anyway(&mut self, side: Side, kind: TroopKind, anyway: bool) {
        for at in 0..self.squads.len() {
            if self.squads[at].side == side
                && self.squads[at].members.iter().any(|id| {
                    self.fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                        .is_some_and(|f| f.troop == kind)
                })
            {
                self.squad_extra[at].fire_anyway = anyway;
            }
        }
        self.company_touched = true;
    }

    /// Lands every pending order whose commitment tick this step
    /// reaches. Movement orders replace the executing order; fire and
    /// shield toggles ride beside it. A landed order is adopted
    /// wholesale, once, and a `MoveTo` dresses member homes along the
    /// anchor's width: where they stand is the commander's placement,
    /// and leaving it is priced by the ground, never dragged back.
    pub(super) fn land_orders(&mut self) {
        let landing_tick = self.tick.saturating_add(1);
        for at in 0..self.squads.len() {
            let due: Vec<(SquadOrder, u32)> = self.squad_extra[at]
                .pending
                .iter()
                .copied()
                .filter(|(_, tick)| *tick <= landing_tick)
                .collect();
            self.squad_extra[at]
                .pending
                .retain(|(_, tick)| *tick > landing_tick);
            for (order, lands) in due {
                self.squad_extra[at].executed_changes =
                    self.squad_extra[at].executed_changes.saturating_add(1);
                self.squad_extra[at].legacy = None;
                match order {
                    SquadOrder::MoveTo(anchor) => {
                        self.squads[at].anchor = anchor;
                        self.squad_extra[at].executing = order;
                        self.dress_homes(at, anchor);
                    }
                    SquadOrder::HoldRank
                    | SquadOrder::Advance
                    | SquadOrder::FallBack
                    | SquadOrder::Charge => {
                        self.squad_extra[at].executing = order;
                    }
                    SquadOrder::FireAtWill => self.squad_extra[at].hold_fire = false,
                    SquadOrder::HoldFire => self.squad_extra[at].hold_fire = true,
                    SquadOrder::ShieldWall(locked) => self.squad_extra[at].shield_wall = locked,
                }
                if self.ablations.adoption {
                    self.adoptions.push(AdoptionEvent {
                        tick: lands,
                        squad: self.squads[at].id,
                        kind: AdoptionKind::OrderAdopted,
                    });
                }
            }
        }
    }

    /// Member homes along the anchor's dressed line, in member order.
    fn dress_homes(&mut self, at: usize, anchor: Anchor) {
        let facing = anchor.facing.normalize_or_zero();
        let facing = if facing == Vec2::ZERO {
            self.squads[at].anchor.facing.normalize_or_zero()
        } else {
            facing
        };
        let across = facing.perp();
        let members = self.squads[at].members.clone();
        let count = members.len();
        for (index, member) in members.into_iter().enumerate() {
            let share = if count > 1 {
                index as f32 / (count - 1) as f32 - 0.5
            } else {
                0.0
            };
            if let Some(f) = self
                .fighters
                .get_mut(usize::try_from(member.0).unwrap_or(usize::MAX))
            {
                f.home = anchor.pos + across * (share * anchor.width.max(0.0));
            }
        }
    }

    /// Anchors of moving squads follow where the squad stands and
    /// faces the enemy; a placed anchor stays where it was put.
    pub(super) fn follow_anchors(&mut self) {
        for at in 0..self.squads.len() {
            if !matches!(
                self.squad_extra[at].executing,
                SquadOrder::Advance | SquadOrder::FallBack | SquadOrder::Charge
            ) {
                continue;
            }
            let side = self.squads[at].side;
            let (mut centre, mut count) = (Vec2::ZERO, 0.0f32);
            for id in &self.squads[at].members {
                if let Some(f) = self
                    .fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                    && f.stance != Stance::Down
                {
                    centre += f.pos;
                    count += 1.0;
                }
            }
            if count == 0.0 {
                continue;
            }
            centre /= count;
            let (mut enemy, mut enemies) = (Vec2::ZERO, 0.0f32);
            for f in &self.fighters {
                if f.side != side && f.stance != Stance::Down {
                    enemy += f.pos;
                    enemies += 1.0;
                }
            }
            self.squads[at].anchor.pos = centre;
            if enemies > 0.0 {
                let facing = (enemy / enemies - centre).normalize_or_zero();
                if facing != Vec2::ZERO {
                    self.squads[at].anchor.facing = facing;
                }
            }
        }
    }
}
