//! Where a squad's order would stand it, worked out before it gets there, so
//! that the command seat shows the line the soldiers will really take.

use super::*;
use crate::bodies;
use crate::pathing;

/// How a squad stands along an anchor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlannedLine {
    /// Everyone who would take a place, in member order.
    pub places: Vec<(FighterId, Vec2)>,
    /// The gaps in the front rank that no enemy gets through from ahead, each
    /// from one end to the other: between two shields of a wall, or from the
    /// end one to the rock beside them. None without a wall.
    pub closed: Vec<(Vec2, Vec2)>,
}

/// One place in a wall, and whose.
struct Stood {
    who: FighterId,
    rank: usize,
    file: usize,
    at: Vec2,
}

impl World {
    /// Where the squad would stand if it were sent to `anchor`. Sent there it
    /// is a wall only if the shield wall is on, or ordered on.
    pub fn planned_line(&self, id: SquadId, anchor: Anchor) -> PlannedLine {
        self.squad_at(id).map_or_else(PlannedLine::default, |at| {
            self.line_along(at, anchor, self.ordered_shield_wall(id))
        })
    }

    /// Where the squad belongs under the orders it has, those not yet landed
    /// included.
    pub fn standing_line(&self, id: SquadId) -> PlannedLine {
        let Some(at) = self.squad_at(id) else {
            return PlannedLine::default();
        };
        let (squad, extra) = (&self.squads[at], &self.squad_extra[at]);
        if self.battle_started && extra.pending.is_empty() {
            return self.line_as_formed(at);
        }
        let movement = extra.pending.iter().rev().find_map(|(order, _)| {
            let toggle = matches!(
                order,
                SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_)
            );
            (!toggle).then_some(*order)
        });
        let holding = movement.unwrap_or(extra.executing) == SquadOrder::HoldRank;
        let walled = self.ordered_shield_wall(id)
            || (holding && squad.anchor.shape == crate::company::Formation::Line);
        self.line_along(at, squad.anchor, walled)
    }

    /// Those of a squad who take a place in its line.
    fn in_line(&self, at: usize) -> Vec<&Fighter> {
        let members = self.squads[at].members.iter();
        members
            .filter_map(|id| self.fighters.get(usize::try_from(id.0).ok()?))
            .filter(|f| f.stance != Stance::Down && !f.routed)
            .collect()
    }

    fn line_along(&self, at: usize, anchor: Anchor, walled: bool) -> PlannedLine {
        let standing = self.in_line(at);
        let shields: Vec<FighterId> = standing
            .iter()
            .filter(|f| wall::takes_a_place(f))
            .map(|f| f.id)
            .collect();
        let facing = anchor.facing.try_normalize().unwrap_or(Vec2::X);
        let mut wall = Vec::new();
        if walled && shields.len() >= wall::FEWEST {
            let files = self.wall_files(anchor.width, shields.len());
            let open = self.open_files(anchor.pos, facing, files);
            for (rank, abreast) in shields.chunks(open.len()).enumerate() {
                let first = (open.len() - abreast.len()) / 2;
                wall.extend(abreast.iter().zip(&open[first..]).map(|(&who, &file)| {
                    let at = self.wall_slot(anchor.pos, facing, files, (rank, file));
                    Stood {
                        who,
                        rank,
                        file,
                        at,
                    }
                }));
            }
        }
        let front = wall.iter().filter(|s| s.rank == 0).map(|s| (s.file, s.at));
        let closed = self.closed_gaps(front.collect(), facing);
        let dressed = anchor.dressed_slots(standing.len());
        let places = standing
            .iter()
            .zip(dressed)
            .map(|(f, dressed)| {
                let walled = wall.iter().find(|s| s.who == f.id);
                let loose = || match &self.terrain {
                    Some(terrain) => pathing::passable_slot(terrain, &self.tuning.terrain, dressed),
                    None => dressed,
                };
                (f.id, walled.map_or_else(loose, |s| s.at))
            })
            .collect();
        PlannedLine { places, closed }
    }

    /// The line as it is: a gap is closed only while those beside it keep
    /// their places.
    fn line_as_formed(&self, at: usize) -> PlannedLine {
        let standing = self.in_line(at);
        let front = standing.iter().filter_map(|f| {
            let place = f.wall.filter(|place| place.rank == 0)?;
            let keeps = bodies::holds(f) && f.pos.distance(place.slot) <= wall::AT_HIS_PLACE;
            keeps.then_some((place.file, place.slot))
        });
        let facing = standing.iter().find_map(|f| f.wall).map(|p| p.facing);
        let closed = self.closed_gaps(front.collect(), facing.unwrap_or(Vec2::X));
        let mut line = self.line_along(at, self.squads[at].anchor, false);
        for ((_, slot), f) in line.places.iter_mut().zip(&standing) {
            if let Some(place) = f.wall {
                *slot = place.slot;
            }
        }
        line.closed = closed;
        line
    }

    /// The gaps a front rank closes, given who is at which file of it.
    fn closed_gaps(&self, mut front: Vec<(usize, Vec2)>, facing: Vec2) -> Vec<(Vec2, Vec2)> {
        front.sort_unstable_by_key(|(file, _)| *file);
        let (tuning, across) = (&self.tuning, facing.perp());
        let rock = |from: Vec2, way: Vec2| {
            bodies::rock_beside(self.terrain.as_ref(), tuning, from, way).map(|end| (from, end))
        };
        let beside = |one: Option<&(usize, Vec2)>, next: Option<&(usize, Vec2)>| {
            let (&(file, at), &(other, end)) = (one?, next?);
            (file + 1 == other && bodies::close_enough(at, end, tuning)).then_some((at, end))
        };
        let mut closed = Vec::new();
        for (i, &(_, at)) in front.iter().enumerate() {
            let before = i.checked_sub(1).and_then(|i| front.get(i));
            if beside(before, front.get(i)).is_none() {
                closed.extend(rock(at, -across).map(|(at, end)| (end, at)));
            }
            closed.extend(beside(front.get(i), front.get(i + 1)).or_else(|| rock(at, across)));
        }
        closed
    }
}
