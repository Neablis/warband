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
pub(super) const AT_HIS_PLACE: f32 = 1.5;

/// How many shields it takes to stand side by side.
pub(super) const FEWEST: usize = 2;

/// How far ahead of itself a wall on the move dresses. Under a metre, so
/// that it walks slower than a man and the slow keep up.
const LEAD: f32 = 0.8;

/// Whether a soldier still standing in a squad's line has a place in its wall.
pub(super) fn takes_a_place(f: &Fighter) -> bool {
    troop(f.troop).guard_stops_arrows && f.stance != Stance::Down && !f.routed
}

impl SquadExtra {
    /// Holding rank in a line is a wall; the toggle makes one under any
    /// other order, and out of any other shape.
    pub(super) fn wall_ordered(&self, shape: Formation) -> bool {
        self.shield_wall || (self.executing == SquadOrder::HoldRank && shape == Formation::Line)
    }
}

impl World {
    /// Whether a squad sent to stand at `anchor` stands there as a wall: with
    /// the shield wall on, or ordered on, and if it is a wall now by holding.
    pub(super) fn walled_at(&self, at: usize, anchor: Anchor) -> bool {
        let extra = &self.squad_extra[at];
        let told = extra
            .pending
            .iter()
            .rev()
            .find_map(|(order, _)| match order {
                SquadOrder::ShieldWall(locked) => Some(*locked),
                _ => None,
            });
        told.unwrap_or_else(|| {
            let id = self.squads[at].id;
            let holds = extra.wall_ordered(self.squads[at].anchor.shape)
                && anchor.shape == Formation::Line
                && self.order_applies(id, SquadOrder::ShieldWall(true));
            extra.shield_wall || holds
        })
    }

    /// Turns the shield wall on for a wall about to be sent to `anchor`. It was
    /// one by holding, and would come apart with the order to hold gone.
    pub(super) fn keep_wall(&mut self, at: usize, anchor: Anchor) {
        let told = |(order, _): &(SquadOrder, u32)| matches!(order, SquadOrder::ShieldWall(_));
        if !self.squad_extra[at].pending.iter().any(told) {
            self.squad_extra[at].shield_wall = self.walled_at(at, anchor);
        }
    }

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
            .filter(|(_, f)| takes_a_place(f))
            .collect();
        if shields.len() < FEWEST {
            return None;
        }
        let count = shields.len();
        let files = self.wall_files(squad.anchor.width, count);
        let (front, facing, planted) = self.wall_stand(at, &shields, files)?;
        // Nearest the front first; equals in member order.
        shields.sort_by(|(_, a), (_, b)| b.pos.dot(facing).total_cmp(&a.pos.dot(facing)));
        let across = facing.perp();
        let mut places = Vec::with_capacity(count);
        let open = self.open_files(front, facing, files);
        for (rank, abreast) in shields.chunks_mut(open.len()).enumerate() {
            abreast.sort_by(|(_, a), (_, b)| a.pos.dot(across).total_cmp(&b.pos.dot(across)));
            // A short last rank stands behind the middle.
            let first = (open.len() - abreast.len()) / 2;
            for ((who, f), &file) in abreast.iter().zip(&open[first..]) {
                let slot = self.wall_slot(front, facing, files, (rank, file));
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

    /// How many of `count` shields stand in the front rank of a wall this wide.
    pub(super) fn wall_files(&self, width: f32, count: usize) -> usize {
        let spacing = self.tuning.orders.shield_wall_spacing;
        (((width.max(0.0) / spacing).round() as usize).saturating_add(1)).min(count)
    }

    /// The files of a front rank that are not in a rock or a river. Whoever does
    /// not fit stands in the next rank: the nearest ground to a place in a rock
    /// may be the far side of it.
    pub(super) fn open_files(&self, front: Vec2, facing: Vec2, files: usize) -> Vec<usize> {
        let spacing = self.tuning.orders.shield_wall_spacing;
        let open = |file: &usize| {
            let aside = (*file as f32 - (files - 1) as f32 / 2.0) * spacing;
            self.terrain.as_ref().is_none_or(|terrain| {
                terrain.passable(front + facing.perp() * aside, &self.tuning.terrain)
            })
        };
        let fit: Vec<usize> = (0..files).filter(open).collect();
        if fit.is_empty() {
            return (0..files).collect();
        }
        fit
    }

    /// The place at a rank and file of a wall whose front rank is `files` wide,
    /// with its middle at `front`.
    pub(super) fn wall_slot(
        &self,
        front: Vec2,
        facing: Vec2,
        files: usize,
        (rank, file): (usize, usize),
    ) -> Vec2 {
        let spacing = self.tuning.orders.shield_wall_spacing;
        let aside = (file as f32 - (files - 1) as f32 / 2.0) * spacing;
        let slot = front + facing.perp() * aside - facing * (rank as f32 * RANK_GAP);
        match &self.terrain {
            Some(terrain) => pathing::passable_slot(terrain, &self.tuning.terrain, slot),
            None => slot,
        }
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
