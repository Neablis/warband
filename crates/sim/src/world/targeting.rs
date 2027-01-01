//! Claimed targets and target policy (PR64 fix part B split from
//! `company.rs` for the code-size cap): who a squad member fights,
//! with bow-target validity and spread of fire. Same ownership.

use super::*;

/// Whether a policy takes `a` over `b`, for one standing at `from`. Ids break ties,
/// so no two are equal.
fn wanted_before(policy: TargetPolicy, from: Vec2, a: &Fighter, b: &Fighter) -> bool {
    let key = |f: &Fighter| match policy {
        TargetPolicy::Weakest => (0u8, f.health, from.distance(f.pos)),
        TargetPolicy::RangedFirst => (
            u8::from(!troop(f.troop).has_bow),
            from.distance(f.pos),
            f.health,
        ),
        TargetPolicy::Nearest | TargetPolicy::Focus(_) => (0u8, from.distance(f.pos), f.health),
    };
    let (a_key, b_key) = (key(a), key(b));
    a_key
        .0
        .cmp(&b_key.0)
        .then_with(|| a_key.1.total_cmp(&b_key.1))
        .then_with(|| a_key.2.total_cmp(&b_key.2))
        .then_with(|| a.id.cmp(&b.id))
        .is_lt()
}

impl World {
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
        // A routed soldier claims nothing and a decided battle
        // adopts nothing: the claim would keep bows on a man nobody
        // should still be shooting.
        if who_f.side == target_f.side
            || who_f.is_down()
            || who_f.routed
            || target_f.is_down()
            || self.is_over()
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

    /// Whether any member of a squad has claimed a target.
    pub(crate) fn has_claims(&self, id: SquadId) -> bool {
        self.squad_at(id)
            .is_some_and(|at| !self.squad_extra[at].claims.is_empty())
    }

    /// The target `who`'s squad has claimed for them, if any.
    pub fn claim_of(&self, who: FighterId) -> Option<FighterId> {
        let at = self.squad_at(self.squad_of(who)?)?;
        self.squad_extra[at]
            .claims
            .iter()
            .find(|(claimer, _)| *claimer == who)
            .map(|(_, target)| *target)
    }

    /// Who a squad member fights under the squad's target policy,
    /// accounting for claimed targets. A routed member takes no
    /// policy at all until he rallies. Routed enemies are passed
    /// over unless the order is a charge: fleeing ends the chase,
    /// even when everyone left is fleeing. For a bow, the target
    /// must be shootable (`execution::bow_target_shootable`): a
    /// Focus or a claim naming a far, routed or lane-blocked man
    /// yields to a shootable enemy while one stands, and stands
    /// only as the facing target when none does. Fire spreads: a
    /// target already claimed by `archery.max_shooters_per_target`
    /// squadmates is passed over while another shootable enemy
    /// stands, however the claims piled up on one step; an explicit
    /// in-range Focus and a lone remaining enemy are not capped.
    pub fn policy_target(&self, id: SquadId, who: FighterId) -> Option<FighterId> {
        let at = self.squad_at(id)?;
        if self.standing_at(at) == 0 {
            return None;
        }
        let squad = &self.squads[at];
        let me = self
            .fighters
            .get(usize::try_from(who.0).unwrap_or(usize::MAX))
            .filter(|f| !f.is_down() && !f.routed)?;
        let chase_routed = self.squad_extra[at].executing == SquadOrder::Charge;
        let any_enemy = |f: &Fighter| f.side != squad.side && !f.is_down();
        let standing_enemy = |f: &Fighter| any_enemy(f) && (chase_routed || !f.routed);
        let has_bow = troop(me.troop).has_bow;
        let shootable =
            |f: &Fighter| crate::execution::bow_target_shootable(self, me, f, chase_routed);
        let alternative_shootable = |except: FighterId| {
            has_bow
                && self
                    .fighters
                    .iter()
                    .any(|f| f.id != except && standing_enemy(f) && shootable(f))
        };
        let fighter = |id: FighterId| {
            self.fighters
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
        };
        // An explicit Focus stands while it is a man she can shoot,
        // or while nobody shootable stands; a far focus point does
        // not hold every bow off the enemy in front of them.
        if let TargetPolicy::Focus(target) = squad.target_policy
            && let Some(f) = fighter(target)
            && standing_enemy(f)
            && (shootable(f) || !alternative_shootable(target))
        {
            return Some(target);
        }
        // Her own claim stands on the same terms, and only while she
        // is among the first `max_shooters_per_target` claimers of
        // that man: claims made on one step by the whole squad do
        // not all stand, or claimed-target accounting divides
        // nothing and every bow chases one point.
        if self.ablations.adoption
            && let Some((_, target)) = self.squad_extra[at]
                .claims
                .iter()
                .find(|(claimer, _)| *claimer == who)
            && let Some(f) = fighter(*target)
            && standing_enemy(f)
        {
            let cap = usize::from(self.tuning.archery.max_shooters_per_target);
            let rank = self.squad_extra[at]
                .claims
                .iter()
                .filter(|(_, claimed)| claimed == target)
                .position(|(claimer, _)| *claimer == who)
                .unwrap_or(usize::MAX);
            let within_cap = cap == 0 || rank < cap;
            if within_cap && (shootable(f) || !alternative_shootable(*target)) {
                return Some(*target);
            }
            if !within_cap
                && !self
                    .fighters
                    .iter()
                    .any(|other| other.id != *target && standing_enemy(other))
            {
                // Nobody else stands: the cap does not hold fire.
                return Some(*target);
            }
        }
        let claims_on = |f: &Fighter| {
            if self.ablations.adoption {
                self.squad_extra[at]
                    .claims
                    .iter()
                    .filter(|(claimer, target)| *target == f.id && *claimer != who)
                    .count()
            } else {
                0
            }
        };
        let cap = usize::from(self.tuning.archery.max_shooters_per_target);
        // Under the cap for a bow; for anyone else the old reading,
        // a target claimed by a squadmate is passed over.
        let under_cap = |f: &Fighter| {
            if has_bow {
                cap == 0 || claims_on(f) < cap
            } else {
                claims_on(f) == 0
            }
        };
        let before = |a: &Fighter, b: &Fighter| wanted_before(squad.target_policy, me.pos, a, b);
        let beats = |f: &Fighter, best: Option<&Fighter>| best.is_none_or(|best| before(f, best));
        // `accept` can be dear, so it is asked only of one who would win.
        let pick = |accept: &dyn Fn(&Fighter) -> bool| {
            let mut best: Option<&Fighter> = None;
            for f in self.fighters.iter().filter(|f| standing_enemy(f)) {
                if beats(f, best) && accept(f) {
                    best = Some(f);
                }
            }
            best.map(|f| f.id)
        };
        if !has_bow {
            return pick(&|f| under_cap(f)).or_else(|| pick(&|_| true));
        }
        // Shootable and spread first, then shootable at all, found in one
        // pass so that no one is asked about twice. Then spread, then
        // whoever stands: a far weakest man never beats a shootable one,
        // and a lone enemy is still shot however many bows claim him.
        let mut spread: Option<&Fighter> = None;
        let mut any: Option<&Fighter> = None;
        for f in self.fighters.iter().filter(|f| standing_enemy(f)) {
            if !beats(f, spread) {
                continue;
            }
            let free = under_cap(f);
            // `any` is read only while nobody spread is found.
            if (free || (spread.is_none() && beats(f, any))) && shootable(f) {
                if free {
                    spread = Some(f);
                }
                if beats(f, any) {
                    any = Some(f);
                }
            }
        }
        spread
            .or(any)
            .map(|f| f.id)
            .or_else(|| pick(&|f| under_cap(f)))
            .or_else(|| pick(&|_| true))
    }
}
