//! Squad grouping, orders and intent adoption (M6 part 2), split from
//! `world.rs` for the code-size cap. Same ownership.

use super::*;
use crate::casualties::GivenOrder;
use crate::fighter::Side;

impl World {
    /// One fighter by id, which is their place in the list.
    pub(crate) fn fighter(&self, id: FighterId) -> Option<&Fighter> {
        self.fighters
            .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            .filter(|f| f.id == id)
    }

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
        self.squad_ids
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))
            .copied()
            .flatten()
    }

    /// Notes who is in which squad. Everything that changes a squad's
    /// members calls this, so that `squad_of` need not search.
    pub(super) fn index_squads(&mut self) {
        self.squad_ids.clear();
        self.squad_ids.resize(self.fighters.len(), None);
        // The first squad to name a fighter keeps them.
        for squad in self.squads.iter().rev() {
            for id in &squad.members {
                let at = usize::try_from(id.0).unwrap_or(usize::MAX);
                if let Some(slot) = self.squad_ids.get_mut(at) {
                    *slot = Some(squad.id);
                }
            }
        }
    }

    pub(super) fn squad_at(&self, id: SquadId) -> Option<usize> {
        self.squads.iter().position(|squad| squad.id == id)
    }

    /// Members of the squad at `at` still standing. The down and the
    /// escaped (down for standing) do not count; the routed do,
    /// since they can rally and be ordered home.
    pub(super) fn standing_at(&self, at: usize) -> usize {
        self.squads[at]
            .members
            .iter()
            .filter(|id| {
                self.fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                    .is_some_and(|f| f.stance != Stance::Down)
            })
            .count()
    }

    /// The flow field draining to this squad's anchor, where the
    /// battle has terrain (M8 part 2). Members share it; execution
    /// bends correction steering down it around blocking ground.
    pub(crate) fn flow_field(&self, id: SquadId) -> Option<&FlowField> {
        self.squad_at(id)
            .and_then(|at| self.squad_extra[at].flow.as_ref())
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

    /// The hold-fire state last ordered: a pending toggle wins over
    /// the landed one. Toggle keys and buttons read this, so pressing
    /// again before the order lands (paused planning, latency) flips
    /// back instead of re-issuing the same order.
    pub fn ordered_hold_fire(&self, id: SquadId) -> bool {
        self.squad_at(id).is_some_and(|at| {
            self.squad_extra[at]
                .pending
                .iter()
                .rev()
                .find_map(|(order, _)| match order {
                    SquadOrder::HoldFire => Some(true),
                    SquadOrder::FireAtWill => Some(false),
                    _ => None,
                })
                .unwrap_or(self.squad_extra[at].hold_fire)
        })
    }

    /// The shield-wall state last ordered; see `ordered_hold_fire`.
    pub fn ordered_shield_wall(&self, id: SquadId) -> bool {
        self.squad_at(id).is_some_and(|at| {
            self.squad_extra[at]
                .pending
                .iter()
                .rev()
                .find_map(|(order, _)| match order {
                    SquadOrder::ShieldWall(locked) => Some(*locked),
                    _ => None,
                })
                .unwrap_or(self.squad_extra[at].shield_wall)
        })
    }

    /// Every adoption event so far, oldest first.
    pub fn adoption_events(&self) -> &[AdoptionEvent] {
        &self.adoptions
    }

    /// What the command overlay shows: living squads, adoptions,
    /// aura radii and the standing troops a source reaches, all
    /// read-only. A dead squad is not in it, so nothing built on the
    /// snapshot can select or draw one.
    pub fn company_snapshot(&self) -> CompanySnapshot {
        let troops: Vec<_> = self
            .fighters
            .iter()
            .filter(|f| f.stance != Stance::Down)
            .map(|f| (f.id, f.pos, f.side))
            .collect();
        let (auras, affected) = if self.ablations.aura {
            aura::overlay(&self.aura_sources, &troops, &self.tuning.aura)
        } else {
            (Vec::new(), Vec::new())
        };
        CompanySnapshot {
            adoptions: self.adoptions.clone(),
            auras,
            affected,
            ..self.squads_snapshot()
        }
    }

    /// `company_snapshot` with the living squads alone: no adoptions and no
    /// auras. Working out who each aura reaches is most of the cost, and only
    /// the debug picture shows it, so the controls and the quiet picture ask
    /// for this.
    pub fn squads_snapshot(&self) -> CompanySnapshot {
        CompanySnapshot {
            squads: self
                .squads
                .iter()
                .enumerate()
                .filter(|(at, _)| self.standing_at(*at) > 0)
                .map(|(_, squad)| squad.clone())
                .collect(),
            ..CompanySnapshot::empty()
        }
    }

    /// Ticks an order to this squad takes to land: three times the
    /// slowest standing member's reaction, scaled by the slowest
    /// member's aura latency channel, plus any source-loss spike a
    /// member is in. A rookie squad (24-step reaction) lands in 72
    /// ticks unaided and about 24 at one full source, the re-pressure
    /// test's starting rows. Rookies alone still execute, late. The
    /// routed neither set the pace nor are waited for: they ignore
    /// the order until they rally, and the squad does not.
    fn order_latency(&self, at: usize) -> u32 {
        let members: Vec<&Fighter> = self.squads[at]
            .members
            .iter()
            .filter_map(|id| {
                self.fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
            })
            .filter(|f| f.stance != Stance::Down && !f.routed)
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

    /// Whether an order makes sense for who is standing in the squad:
    /// fire orders need a shooter, shield wall needs a shield. Mixed
    /// squads keep every order any standing member can use. Movement
    /// and formation orders always apply.
    pub fn order_applies(&self, id: SquadId, order: SquadOrder) -> bool {
        let Some(at) = self.squad_at(id) else {
            return false;
        };
        let has = |kind: TroopKind| {
            self.squads[at].members.iter().any(|member| {
                self.fighters
                    .get(usize::try_from(member.0).unwrap_or(usize::MAX))
                    .is_some_and(|f| f.stance != Stance::Down && f.troop == kind)
            })
        };
        match order {
            SquadOrder::FireAtWill | SquadOrder::HoldFire => has(TroopKind::Archer),
            SquadOrder::ShieldWall(_) => has(TroopKind::Shield),
            _ => true,
        }
    }

    /// Issues an order to a squad. It is adopted wholesale: the squad
    /// executes its current order until the commitment tick, then this
    /// one, and nothing countermands it. Re-issuing a different order
    /// before commitment restarts the latency and costs every standing
    /// member `nerve.shock_base` nerve, so spam is priced, not free.
    /// Re-issuing the order already executing or already pending is a
    /// no-op. Returns false for an unknown or dead squad (a dead
    /// squad takes no orders and queues nothing) or a non-finite
    /// anchor. Before the battle, `place_squad_before_battle` is the
    /// placement that just puts them there instead of queueing.
    ///
    /// For orders from outside the step; each one taken is kept in
    /// `given_orders`. One that rides on a command is kept with the command.
    pub fn issue_squad_order(&mut self, id: SquadId, order: SquadOrder) -> bool {
        let taken = self.take_squad_order(id, order);
        if taken {
            self.ledger
                .given
                .push(GivenOrder::Ordered { squad: id, order });
        }
        taken
    }

    pub(super) fn take_squad_order(&mut self, id: SquadId, order: SquadOrder) -> bool {
        let Some(at) = self.squad_at(id) else {
            return false;
        };
        if self.standing_at(at) == 0 || !self.order_applies(id, order) {
            return false;
        }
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
                    && !f.routed
                {
                    f.nerve = (f.nerve - cost).max(0.0);
                }
            }
        }
        if let SquadOrder::MoveTo(anchor) = order {
            self.keep_wall(at, anchor);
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
        if self.standing_at(at) == 0 {
            return false;
        }
        self.squads[at].target_policy = policy;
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
    /// Whether the squad at `at` has a standing member of `kind`:
    /// a type whose every member is down takes no legacy order.
    fn holds_standing(&self, at: usize, kind: TroopKind) -> bool {
        self.squads[at].members.iter().any(|id| {
            self.fighters
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .is_some_and(|f| f.troop == kind && f.stance != Stance::Down)
        })
    }

    pub fn set_order(&mut self, side: Side, kind: TroopKind, order: Order) {
        let squads: Vec<SquadId> = self
            .squads
            .iter()
            .enumerate()
            .filter(|(at, squad)| squad.side == side && self.holds_standing(*at, kind))
            .map(|(_, squad)| squad.id)
            .collect();
        for id in squads {
            if self.take_squad_order(id, squad_order_of(order))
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
        self.squads
            .iter()
            .enumerate()
            .position(|(at, squad)| squad.side == side && self.holds_standing(at, kind))
    }

    /// What the first squad of `side` holding `kind` was told, for a display
    /// that speaks of a whole troop kind.
    pub fn fire_anyway(&self, side: Side, kind: TroopKind) -> bool {
        self.squad_holding(side, kind)
            .is_some_and(|at| self.squad_extra[at].fire_anyway)
    }

    /// Whether the squad `who` is in was told to fire anyway.
    pub(crate) fn fire_anyway_for(&self, who: FighterId) -> bool {
        // Hardly anyone is ever told to, and every bow asks of every target, so
        // their squad is looked for only where some squad was.
        self.squad_extra.iter().any(|extra| extra.fire_anyway)
            && self
                .squad_of(who)
                .and_then(|id| self.squad_at(id))
                .is_some_and(|at| self.squad_extra[at].fire_anyway)
    }

    pub fn set_fire_anyway(&mut self, side: Side, kind: TroopKind, anyway: bool) {
        let mut touched = false;
        for at in 0..self.squads.len() {
            if self.squads[at].side == side && self.holds_standing(at, kind) {
                self.squad_extra[at].fire_anyway = anyway;
                touched = true;
            }
        }
        self.company_touched |= touched;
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
            if self.standing_at(at) == 0 {
                // Wiped before commitment: the queue dies with the
                // squad, unlanded and unadopted.
                self.squad_extra[at].pending.clear();
                self.squad_extra[at].claims.clear();
                continue;
            }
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
                        self.squad_extra[at].ordered_facing = anchor.facing;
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

    /// Standing members' homes at the anchor's dressed slots, in
    /// member order, ranks behind the facing included, as execution
    /// re-dresses them. The fallen keep the home they fell from, and
    /// so do the routed: an order must not relocate a broken troop's
    /// rally point, or ordering the squad east would rally him east.
    pub(super) fn dress_homes(&mut self, at: usize, anchor: Anchor) {
        let members: Vec<FighterId> = self.squads[at]
            .members
            .iter()
            .copied()
            .filter(|id| {
                self.fighters
                    .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                    .is_some_and(|f| f.stance != Stance::Down && !f.routed)
            })
            .collect();
        let slots: Vec<Vec2> = anchor
            .dressed_slots(members.len())
            .into_iter()
            .map(|slot| match &self.terrain {
                // A home in blocking ground is a rally point nobody
                // may stand on: dress on the nearest passable
                // ground, as execution's slot does (M8 part 2).
                Some(terrain) => crate::pathing::passable_slot(terrain, &self.tuning.terrain, slot),
                None => slot,
            })
            .collect();
        for (member, slot) in members.into_iter().zip(slots) {
            if let Some(f) = self
                .fighters
                .get_mut(usize::try_from(member.0).unwrap_or(usize::MAX))
            {
                f.home = slot;
            }
        }
    }
}
