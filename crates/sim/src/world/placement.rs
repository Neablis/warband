//! Placement phase, squad selection and between-fight cleanup
//! (M6 QoL), split from `company.rs` for the code-size cap. Before
//! the battle, placement just puts a squad there; after it, orders
//! queue. A dead squad is not selectable and takes no orders.

use super::*;
use crate::casualties::GivenOrder;

impl World {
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

    /// Whether the battle has started, ending the placement phase.
    pub fn battle_started(&self) -> bool {
        self.battle_started
    }

    /// Starts the battle: from here orders queue through commitment
    /// and placement no longer teleports. Idempotent; the first
    /// `step` also starts it, for drivers that never call this.
    pub fn start_battle(&mut self) {
        self.battle_started = true;
    }

    /// A fresh fight in place of this one, between battles: every
    /// order, adoption, compliance reading, aura shock and field
    /// arrow of the last fight is gone with the world that held it,
    /// and the placement phase opens again.
    pub fn reset(&mut self, scenario: &Scenario, tuning: Tuning, seed: u64) {
        *self = World::new(scenario, tuning, seed);
    }

    /// Whether nobody in the squad stands. A dead squad is not
    /// selectable, takes no orders, and is skipped by every
    /// calculation that would otherwise keep working for it; an
    /// unknown id counts as dead, so selection never lands on it.
    pub fn squad_is_dead(&self, id: SquadId) -> bool {
        self.squad_at(id).is_none_or(|at| self.standing_at(at) == 0)
    }

    /// How many of the squad still stand; 0 for a dead or unknown squad.
    pub fn squad_standing(&self, id: SquadId) -> usize {
        self.squad_at(id).map_or(0, |at| self.standing_at(at))
    }

    /// The squads of `side` a commander can select: living ones, in
    /// id order. Dead squads are skipped, not shown greyed.
    pub fn selectable_squads(&self, side: Side) -> Vec<SquadId> {
        self.squads
            .iter()
            .enumerate()
            .filter(|(at, squad)| squad.side == side && self.standing_at(*at) > 0)
            .map(|(_, squad)| squad.id)
            .collect()
    }

    /// The next selectable squad of `side` after `current`, wrapping
    /// and skipping the dead; `back` walks the other way. With no
    /// current (or a dead or foreign one) it is the first selectable,
    /// or the last walking back. `None` when the side has none left.
    pub fn next_selectable_squad(
        &self,
        side: Side,
        current: Option<SquadId>,
        back: bool,
    ) -> Option<SquadId> {
        let living = self.selectable_squads(side);
        let at = current.and_then(|id| living.iter().position(|squad| *squad == id));
        match (at, back) {
            (Some(at), false) => living.get((at + 1) % living.len()).copied(),
            (Some(at), true) => living.get((at + living.len() - 1) % living.len()).copied(),
            (None, false) => living.first().copied(),
            (None, true) => living.last().copied(),
        }
    }

    /// Places a squad before the battle starts: standing members
    /// teleport to their places at `anchor` at once, those of a wall if
    /// the shield wall is on, facing
    /// as ordered, homes dressed there. Nothing queues, no latency
    /// or nerve is charged, and no adoption is recorded: before the
    /// battle, issuing a placement just puts them there. The squad
    /// then executes `MoveTo(anchor)`, holding the placed line.
    /// Returns false once the battle has started (placement is an
    /// order again), for a dead or unknown squad, or a non-finite
    /// anchor.
    pub fn place_squad_before_battle(&mut self, id: SquadId, anchor: Anchor) -> bool {
        if self.battle_started
            || !(anchor.pos.is_finite() && anchor.facing.is_finite() && anchor.width.is_finite())
        {
            return false;
        }
        let Some(at) = self.squad_at(id) else {
            return false;
        };
        if self.standing_at(at) == 0 {
            return false;
        }
        let line = self.planned_line(id, anchor);
        self.keep_wall(at, anchor);
        self.squads[at].anchor = anchor;
        self.squads[at].order = SquadOrder::MoveTo(anchor);
        self.squads[at].issued_tick = self.tick;
        self.squads[at].commitment_until = self.tick;
        self.squad_extra[at].executing = SquadOrder::MoveTo(anchor);
        self.squad_extra[at].ordered_facing = anchor.facing;
        self.squad_extra[at].legacy = None;
        // A queued movement order is replaced by the placement;
        // queued fire/shield toggles ride beside it and stand.
        self.squad_extra[at].pending.retain(|(pending, _)| {
            matches!(
                pending,
                SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_)
            )
        });
        self.dress_homes(at, anchor);
        let facing = anchor.facing.normalize_or_zero();
        for (member, slot) in line.places {
            if let Some(f) = self
                .fighters
                .get_mut(usize::try_from(member.0).unwrap_or(usize::MAX))
            {
                f.pos = slot;
                f.prev_pos = slot;
                if facing != Vec2::ZERO {
                    f.facing = facing;
                }
                f.knock = Vec2::ZERO;
                f.knock_left = 0;
                f.pinned_left = 0;
            }
        }
        self.company_touched = true;
        // Nobody may be seen where they stood before placement, and
        // the readings follow the placed line at once.
        self.history.clear();
        self.refresh_aura();
        self.refresh_order_states(&[]);
        self.remember(&[]);
        self.ledger
            .given
            .push(GivenOrder::Placed { squad: id, anchor });
        true
    }

    /// Clears every squad command between fights, in place: pending
    /// and executing orders back to holding rank, toggles off,
    /// policies to nearest, claims and adoptions dropped, and every
    /// compliance reading zeroed. Membership and anchors stand;
    /// `reset` is the whole fresh fight. The next step recomputes
    /// compliance from where everyone stands.
    pub fn clear_squad_commands(&mut self) {
        for (squad, extra) in self.squads.iter_mut().zip(&mut self.squad_extra) {
            squad.order = SquadOrder::HoldRank;
            squad.target_policy = TargetPolicy::Nearest;
            squad.issued_tick = self.tick;
            squad.commitment_until = self.tick;
            *extra = SquadExtra {
                executing: SquadOrder::HoldRank,
                ..SquadExtra::default()
            };
        }
        self.adoptions.clear();
        for f in &mut self.fighters {
            f.order_compliance = 0.0;
            f.order_anchor_score = 0.0;
            f.order_role_score = 0.0;
            f.order_order_score = 0.0;
            f.order_buff = false;
            f.squad_coherence = 0.0;
            f.shield_wall_locked = false;
        }
    }

    /// Splits `members` out of a squad into a new one keeping the
    /// anchor, order, policy and commitment. No member ends in two
    /// squads. Returns the new squad's id, or `None` if the split
    /// names nobody, everybody, or a non-member.
    pub fn split_squad(&mut self, id: SquadId, members: &[FighterId]) -> Option<SquadId> {
        let at = self.squad_at(id)?;
        // The dead do not split off, and a split may not leave a
        // dead squad behind: both halves must have someone standing.
        let standing = |member: &FighterId| {
            self.fighters
                .get(usize::try_from(member.0).unwrap_or(usize::MAX))
                .is_some_and(|f| f.stance != Stance::Down)
        };
        if members.is_empty()
            || members.len() >= self.squads[at].members.len()
            || !members
                .iter()
                .all(|member| self.squads[at].members.contains(member) && standing(member))
            || members.iter().filter(|member| standing(member)).count() >= self.standing_at(at)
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
        self.index_squads();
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
        if self.squads[into_at].side != self.squads[from_at].side
            || self.standing_at(into_at) == 0
            || self.standing_at(from_at) == 0
        {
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
        self.index_squads();
        self.company_touched = true;
        true
    }
}
