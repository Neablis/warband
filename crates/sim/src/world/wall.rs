//! Forming a shield wall: who stands where, worked out each step from who
//! is left and where they are, so that a gap is filled by the man behind it.

use super::*;
use crate::company::Formation;
use crate::fighter::WallPlace;
use crate::maths;
use crate::pathing;

/// Metres between the ranks of a wall: near enough for the second to poke
/// past the first.
const RANK_GAP: f32 = 1.0;

/// How near his place a man must stand to count as planted there.
const AT_HIS_PLACE: f32 = 1.5;

/// How far ahead of itself a wall on the move dresses. Under a metre, so
/// that it walks slower than a man and the slow keep up.
const LEAD: f32 = 0.8;

impl SquadExtra {
    /// Holding rank in a line is a wall; the toggle makes one under any
    /// other order, and out of any other shape.
    pub(super) fn wall_ordered(&self, shape: Formation) -> bool {
        self.shield_wall || (self.executing == SquadOrder::HoldRank && shape == Formation::Line)
    }
}

impl World {
    /// Gives every standing shield of a squad in shield wall its place.
    pub(super) fn form_walls(&mut self) {
        for f in &mut self.fighters {
            f.wall = None;
        }
        for at in 0..self.squads.len() {
            let formed = self.squad_extra[at]
                .wall_ordered(self.squads[at].anchor.shape)
                .then(|| self.wall_of(at))
                .flatten();
            self.squad_extra[at].wall_facing = formed
                .as_ref()
                .and_then(|places| places.first())
                .map(|(_, place)| place.facing);
            for (who, place) in formed.into_iter().flatten() {
                if let Some(f) = self.fighters.get_mut(who) {
                    f.wall = Some(place);
                }
            }
        }
    }

    /// The places of one squad's wall, by their place in the list of
    /// fighters. `None` with too few shields to stand side by side, and for a
    /// squad marching round ground it cannot cross, which it does in loose order.
    fn wall_of(&self, at: usize) -> Option<Vec<(usize, WallPlace)>> {
        let squad = &self.squads[at];
        let mut shields: Vec<(usize, &Fighter)> = squad
            .members
            .iter()
            .filter_map(|id| {
                let who = usize::try_from(id.0).ok()?;
                Some((who, self.fighters.get(who)?))
            })
            .filter(|(_, f)| {
                troop(f.troop).guard_stops_arrows && f.stance != Stance::Down && !f.routed
            })
            .collect();
        if shields.len() < 2 {
            return None;
        }
        let spacing = self.tuning.orders.shield_wall_spacing;
        let count = shields.len();
        let files = (((squad.anchor.width.max(0.0) / spacing).round() as usize).saturating_add(1))
            .min(count);
        let (front, facing, planted) = self.wall_stand(at, &shields, files)?;
        // Nearest the front first; equals in member order.
        shields.sort_by(|(_, a), (_, b)| b.pos.dot(facing).total_cmp(&a.pos.dot(facing)));
        let across = facing.perp();
        let mut places = Vec::with_capacity(count);
        for (rank, abreast) in shields.chunks_mut(files).enumerate() {
            abreast.sort_by(|(_, a), (_, b)| a.pos.dot(across).total_cmp(&b.pos.dot(across)));
            // A short last rank stands behind the middle.
            let first = (files - abreast.len()) / 2;
            for (i, (who, f)) in abreast.iter().enumerate() {
                let file = first + i;
                let aside = (file as f32 - (files - 1) as f32 / 2.0) * spacing;
                let slot = front + across * aside - facing * (rank as f32 * RANK_GAP);
                let slot = match &self.terrain {
                    Some(terrain) => pathing::passable_slot(terrain, &self.tuning.terrain, slot),
                    None => slot,
                };
                places.push((
                    *who,
                    WallPlace {
                        slot,
                        facing,
                        squad: squad.id,
                        rank,
                        file,
                        planted: planted && f.pos.distance(slot) <= AT_HIS_PLACE,
                    },
                ));
            }
        }
        Some(places)
    }

    /// Where the middle of the front rank belongs, which way it faces,
    /// and whether it is planted there.
    fn wall_stand(
        &self,
        at: usize,
        shields: &[(usize, &Fighter)],
        files: usize,
    ) -> Option<(Vec2, Vec2, bool)> {
        let anchor = self.squads[at].anchor;
        let extra = &self.squad_extra[at];
        let wanted = anchor.facing.try_normalize().unwrap_or(Vec2::X);
        let forward = match extra.executing {
            SquadOrder::Advance | SquadOrder::Charge => true,
            SquadOrder::FallBack => false,
            // A drawn or held line stands where it was put.
            SquadOrder::MoveTo(_)
            | SquadOrder::HoldRank
            | SquadOrder::FireAtWill
            | SquadOrder::HoldFire
            | SquadOrder::ShieldWall(_) => return Some((anchor.pos, wanted, true)),
        };
        let count = shields.len() as f32;
        let centre = shields.iter().map(|(_, f)| f.pos).sum::<Vec2>() / count;
        let side = self.squads[at].side;
        let (nearest, enemy) = self
            .fighters
            .iter()
            .filter(|f| f.side != side && f.stance != Stance::Down && !f.routed)
            .map(|f| {
                let gap = shields
                    .iter()
                    .map(|(_, s)| s.pos.distance_squared(f.pos))
                    .fold(f32::INFINITY, f32::min);
                (gap.sqrt(), f.pos)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        if let Some(terrain) = &self.terrain
            && pathing::segment_blocked(terrain, &self.tuning.terrain, centre, enemy)
        {
            return None;
        }
        let most =
            self.tuning.orders.shield_wall_turn_rate.to_radians() / f32::from(STEPS_PER_SECOND);
        let facing = match extra.wall_facing {
            Some(was) => {
                let angle = maths::atan2(was.perp_dot(wanted), was.dot(wanted));
                Vec2::from_angle(angle.clamp(-most, most))
                    .rotate(was)
                    .normalize_or(wanted)
            }
            None => wanted,
        };
        // It stops to fight once its spears reach.
        let spears = combat::weapon::reach(
            &self.tuning,
            TroopKind::Shield,
            crate::fighter::AttackKind::Quick,
        );
        let lead = match forward {
            true if nearest > spears => LEAD,
            true => 0.0,
            false => -LEAD,
        };
        // The middle of the front rank is this far before the middle of all.
        let depth = (0..shields.len()).map(|i| (i / files) as f32).sum::<f32>() / count;
        Some((centre + facing * (depth * RANK_GAP + lead), facing, false))
    }
}
