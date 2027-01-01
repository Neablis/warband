//! Orders-reward (M6 playtest fixes): following the current order
//! buffs basic actions and unlocks one named action per role, and a
//! squad following coherent orders outperforms the sum of its
//! soldiers. Compliance is a weighted reading of three things the
//! player can see: anchor (distance to the dressed slot), role
//! (position along the side's axis toward the enemy against the
//! role's offset), and order behaviour (doing what the executing
//! order and its toggles ask). Disobeying is never punished beyond
//! losing the buff: a possessed soldier may break away at will, and
//! the personal indicator (`World::order_compliance`) simply goes
//! dark until they are following orders again.

use super::*;
use crate::company::{OrderCompliance, OrderUnlock};

/// 1 at or inside `full`, 0 at or past `zero`, linear between.
fn falloff(distance: f32, full: f32, zero: f32) -> f32 {
    if distance <= full {
        1.0
    } else if distance >= zero {
        0.0
    } else {
        1.0 - (distance - full) / (zero - full).max(0.01)
    }
}

/// A dot product read as a 0..1 score: aligned is 1, opposed is 0.
fn aligned(dot: f32) -> f32 {
    (dot.clamp(-1.0, 1.0) + 1.0) * 0.5
}

/// Standing centres per side, for the role axis.
fn side_centres(fighters: &[Fighter]) -> [(Vec2, f32); 2] {
    let mut centres = [(Vec2::ZERO, 0.0f32); 2];
    for f in fighters {
        if f.stance != Stance::Down {
            let at = usize::from(f.side == Side::Red);
            centres[at].0 += f.pos;
            centres[at].1 += 1.0;
        }
    }
    for centre in &mut centres {
        if centre.1 > 0.0 {
            centre.0 /= centre.1;
        }
    }
    centres
}

/// Both sides field a company (see `World::new`).
pub(super) fn company_sized(scenario: &Scenario, tuning: &Tuning) -> bool {
    let company = usize::from(tuning.nerve.company_min_fighters.max(1));
    scenario.spawns.len() >= company
        && [Side::Blue, Side::Red].iter().all(|side| {
            scenario
                .spawns
                .iter()
                .filter(|spawn| spawn.side == *side)
                .count()
                * 2
                >= company
        })
}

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

impl World {
    /// Recomputes every fighter's order compliance from where they
    /// stand, what their squad is executing, and what this step's
    /// commands ask of them. Runs before the step resolves, so the
    /// buff an action gets is the compliance its actor had when they
    /// chose it. The walls are formed first, as a place in one is where
    /// its owner's order puts him.
    pub(super) fn refresh_order_states(&mut self, commands: &[Command]) {
        self.form_walls();
        let rows = self.tuning.orders.clone();
        let centres = side_centres(&self.fighters);
        // First pass: scores and buffs, squad by squad.
        let mut coherence: Vec<f32> = vec![0.0; self.squads.len()];
        for at in 0..self.squads.len() {
            if self.standing_at(at) == 0 {
                // A dead squad's compliance is not calculated; its
                // members read zero in the passes below.
                continue;
            }
            let squad = &self.squads[at];
            let extra = &self.squad_extra[at];
            // The routed follow no order and dress in no slot: they
            // are out of the compliance reading and the coherence
            // share until they rally, and the line closes up
            // without them.
            let standing: Vec<FighterId> = squad
                .members
                .iter()
                .copied()
                .filter(|id| {
                    self.fighters
                        .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                        .is_some_and(|f| f.stance != Stance::Down && !f.routed)
                })
                .collect();
            let side_at = usize::from(squad.side == Side::Red);
            let axis = (centres[1 - side_at].0 - centres[side_at].0).normalize_or_zero();
            let axis = if axis == Vec2::ZERO {
                squad.anchor.facing.normalize_or_zero()
            } else {
                axis
            };
            let mut compliant = 0usize;
            for (index, id) in standing.iter().enumerate() {
                let Some(i) = usize::try_from(id.0).ok() else {
                    continue;
                };
                let Some(f) = self.fighters.get(i) else {
                    continue;
                };
                // The dressed slot, as execution dresses it: ranks
                // behind the facing included, or a deep formation
                // could never read as following its order.
                let slot = match f.wall {
                    Some(place) => place.slot,
                    None => squad.anchor.dressed_slot(index, standing.len()),
                };
                let anchor_score = falloff(
                    f.pos.distance(slot),
                    rows.anchor_full_metres,
                    rows.anchor_zero_metres,
                );
                let ideal = match f.troop {
                    TroopKind::Shield => rows.shield_role_offset,
                    TroopKind::Warrior => rows.warrior_role_offset,
                    TroopKind::Archer => rows.archer_role_offset,
                };
                let projection = (f.pos - centres[side_at].0).dot(axis);
                let role_score = falloff(
                    (projection - ideal).abs(),
                    rows.role_full_metres,
                    rows.role_zero_metres,
                );
                let command = crate::command::of(commands, *id);
                let order_score = self.order_behaviour(f, extra, command, axis, slot, anchor_score);
                let weights = rows.anchor_weight + rows.role_weight + rows.order_weight;
                let compliance = (rows.anchor_weight * anchor_score
                    + rows.role_weight * role_score
                    + rows.order_weight * order_score)
                    / weights.max(0.01);
                let buff = compliance >= rows.compliance_threshold
                    && role_score >= rows.role_gate
                    && standing.len() >= usize::from(rows.min_squad_members)
                    && !f.routed
                    && !f.escaped;
                if buff {
                    compliant += 1;
                }
                let f = &mut self.fighters[i];
                f.order_compliance = compliance.clamp(0.0, 1.0);
                f.order_anchor_score = anchor_score;
                f.order_role_score = role_score;
                f.order_order_score = order_score;
                f.order_buff = buff;
                f.shield_wall_locked = extra.wall_ordered(squad.anchor.shape);
            }
            coherence[at] = if standing.is_empty() {
                0.0
            } else {
                compliant as f32 / standing.len() as f32
            };
        }
        // Second pass: coherence is the squad's, read by every member.
        for (at, squad) in self.squads.iter().enumerate() {
            for id in &squad.members {
                if let Some(f) = self
                    .fighters
                    .get_mut(usize::try_from(id.0).unwrap_or(usize::MAX))
                {
                    f.squad_coherence = coherence[at];
                }
            }
        }
        // Fighters in no squad follow no order; the down, routed and
        // escaped never buff.
        let mut in_squad = vec![false; self.fighters.len()];
        for squad in &self.squads {
            for id in &squad.members {
                if let Some(slot) = in_squad.get_mut(usize::try_from(id.0).unwrap_or(usize::MAX)) {
                    *slot = true;
                }
            }
        }
        for (f, seen) in self.fighters.iter_mut().zip(in_squad) {
            if !seen || f.stance == Stance::Down || f.routed || f.escaped {
                // No squad, down, routed or fled: no compliance is
                // calculated and no stale reading survives. A broken
                // troop is not following orders however he stands.
                f.order_compliance = 0.0;
                f.order_anchor_score = 0.0;
                f.order_role_score = 0.0;
                f.order_order_score = 0.0;
                f.order_buff = false;
                f.squad_coherence = 0.0;
                f.shield_wall_locked = false;
            }
        }
    }

    /// How much this fighter's current behaviour is what the
    /// executing order asks, 0..1.
    fn order_behaviour(
        &self,
        f: &Fighter,
        extra: &SquadExtra,
        command: Command,
        axis: Vec2,
        slot: Vec2,
        anchor_score: f32,
    ) -> f32 {
        let mv = if command.mv.is_finite() {
            command.mv.clamp_length_max(1.0)
        } else {
            Vec2::ZERO
        };
        let fighting = f.engaged
            || matches!(
                f.stance,
                Stance::WindUp { .. } | Stance::Active { .. } | Stance::Drawing { .. }
            )
            || command.attack_pressed
            || command.shoot_pressed;
        let base = match extra.executing {
            SquadOrder::HoldRank | SquadOrder::MoveTo(_) => {
                let face = aligned(f.facing.dot(axis));
                let returning = if mv.length() > 0.1 {
                    aligned(
                        mv.normalize_or_zero()
                            .dot((slot - f.pos).normalize_or_zero()),
                    )
                } else {
                    1.0
                };
                (0.5 * anchor_score + 0.3 * face + 0.2 * returning).clamp(0.0, 1.0)
            }
            SquadOrder::Advance | SquadOrder::Charge => {
                if fighting {
                    1.0
                } else if mv.length() > 0.1 {
                    aligned(mv.normalize_or_zero().dot(axis))
                } else {
                    aligned(f.facing.dot(axis)) * 0.8
                }
            }
            SquadOrder::FallBack => {
                if fighting && f.engaged {
                    0.8
                } else if mv.length() > 0.1 {
                    aligned(mv.normalize_or_zero().dot(-axis))
                } else {
                    0.6
                }
            }
            SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_) => {
                anchor_score
            }
        };
        // Toggles: a locked wall wants shields guarding, hold fire
        // wants bows quiet. Breaking either only dims compliance.
        let mut score = base;
        let kit = troop(f.troop);
        if extra.shield_wall && kit.guard_stops_arrows {
            let guarding = f.stance == Stance::Guarding
                || command.guard
                || matches!(command.verb, Some(Verb::BracePulse))
                || fighting;
            score = 0.7 * score + 0.3 * if guarding { 1.0 } else { 0.25 };
        }
        if kit.has_bow {
            if extra.hold_fire {
                let shooting = matches!(f.stance, Stance::Drawing { .. })
                    || command.shoot_pressed
                    || command.shoot_held;
                score = 0.7 * score + 0.3 * if shooting { 0.0 } else { 1.0 };
            } else if fighting {
                score = 0.85 * score + 0.15;
            }
        }
        score.clamp(0.0, 1.0)
    }

    /// `who`'s personal order compliance, read-only for the UI. The
    /// unlock name is the tuning's name for their role's unlock,
    /// present only while the buff is live.
    pub fn order_compliance(&self, who: FighterId) -> Option<OrderCompliance> {
        let f = self.fighters.get(usize::try_from(who.0).ok()?)?;
        // The down and the routed follow no order: read zero even
        // before the next refresh clears the stale scores. A routed
        // troop keeps his squad for the overlay; he is ignoring it,
        // not out of it.
        let down = f.stance == Stance::Down;
        let out = down || f.routed || f.escaped;
        let squad = if down { None } else { self.squad_of(who) };
        let kit = troop(f.troop);
        let unlock = if kit.guard_stops_arrows {
            Some(OrderUnlock::ShieldWall)
        } else if kit.has_bow {
            Some(OrderUnlock::Volley)
        } else if kit.has_heavy {
            Some(OrderUnlock::Lunge)
        } else {
            None
        };
        let rows = &self.tuning.orders;
        let unlock_name = if f.order_buff && !out {
            unlock.map(|unlock| match unlock {
                OrderUnlock::ShieldWall => rows.shield_wall_name.clone(),
                OrderUnlock::Volley => rows.archer_volley_name.clone(),
                OrderUnlock::Lunge => rows.warrior_lunge_name.clone(),
            })
        } else {
            None
        };
        Some(OrderCompliance {
            who,
            squad,
            order: squad.and_then(|id| self.executed_order(id)),
            compliance: if out { 0.0 } else { f.order_compliance },
            anchor_score: if out { 0.0 } else { f.order_anchor_score },
            role_score: if out { 0.0 } else { f.order_role_score },
            order_score: if out { 0.0 } else { f.order_order_score },
            buff_active: f.order_buff && !out,
            squad_coherence: if out { 0.0 } else { f.squad_coherence },
            unlock,
            unlock_name,
            shield_wall_locked: f.shield_wall_locked && !out,
            arc_cooldown_left: f.arc_left,
            lunge_cooldown_left: f.lunge_left,
            nerve: f.nerve,
            routed: f.routed,
            escaped: f.escaped,
        })
    }

    /// Every standing fighter's order compliance, in fighter order.
    /// The down are skipped, not calculated for.
    pub fn order_compliances(&self) -> Vec<OrderCompliance> {
        self.fighters
            .iter()
            .filter(|f| f.stance != Stance::Down)
            .filter_map(|f| self.order_compliance(f.id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::by_name;

    fn synergy_scenario() -> crate::scenario::Scenario {
        crate::scenario_file::ScenarioFile::from_ron(include_str!(
            "../../../../content/scenarios/company-commander-synergy.ron"
        ))
        .expect("synergy scenario")
        .expand(1)
    }

    #[test]
    fn a_duel_has_no_orders_worth_rewarding() {
        let scenario = by_name("duel").expect("duel");
        let world = World::new(&scenario, Tuning::default(), 1);
        for f in &world.fighters {
            assert!(!f.order_buff, "squads below the minimum never buff");
            let state = world.order_compliance(f.id).expect("state");
            assert!(!state.buff_active);
            assert!(state.unlock_name.is_none());
        }
    }

    #[test]
    fn a_coherent_company_buffs_and_names_its_unlocks() {
        let world = World::new(&synergy_scenario(), Tuning::default(), 1);
        let states = world.order_compliances();
        assert!(
            states.iter().any(|s| s.buff_active),
            "someone follows orders"
        );
        assert!(
            states
                .iter()
                .any(|s| s.unlock_name.as_deref() == Some("Shield Wall")),
            "shield unlock named from data"
        );
        assert!(states.iter().all(|s| (0.0..=1.0).contains(&s.compliance)));
    }

    #[test]
    fn disobeying_only_loses_the_buff() {
        let mut world = World::new(&synergy_scenario(), Tuning::default(), 1);
        let at = world
            .fighters
            .iter()
            .position(|f| f.order_buff)
            .expect("a buffed fighter");
        let (health, stamina) = (world.fighters[at].health, world.fighters[at].stamina);
        world.fighters[at].pos += Vec2::new(0.0, 60.0);
        world.refresh_order_states(&[]);
        assert!(!world.fighters[at].order_buff);
        assert_eq!(world.fighters[at].health, health);
        assert_eq!(world.fighters[at].stamina, stamina);
        assert!(
            world
                .order_compliance(world.fighters[at].id)
                .expect("state")
                .unlock_name
                .is_none()
        );
    }

    #[test]
    fn coherence_is_the_synergy() {
        let rows = Tuning::default().orders;
        assert!(rows.damage_mult(true, 1.0) > rows.damage_mult(true, 0.0));
        assert!(rows.damage_mult(true, 0.0) > 1.0);
        assert_eq!(rows.damage_mult(false, 1.0), 1.0);
        assert!(rows.stamina_share(true, 1.0) < rows.stamina_share(true, 0.0));
        assert_eq!(rows.stamina_share(false, 1.0), 1.0);
    }
}
