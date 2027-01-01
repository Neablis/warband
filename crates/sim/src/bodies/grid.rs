//! Who is near whom, without asking everyone.

use glam::Vec2;

use crate::fighter::{Fighter, FighterId, Stance};

/// A square of the grid: its column, then its row.
type Cell = (i32, i32);

/// Standing fighters sorted into square cells, to find neighbours without asking everyone.
#[derive(Default)]
pub struct Grid {
    cell: f32,
    /// One list, sorted by cell and then id, so that a column's cells lie end to
    /// end and filling it again allocates nothing.
    entries: Vec<(Cell, FighterId, Vec2)>,
}

impl Grid {
    /// `cell` is the side of a square in metres. The fallen are left out.
    pub fn build(fighters: &[Fighter], cell: f32) -> Grid {
        let mut grid = Grid::default();
        grid.rebuild(fighters, cell);
        grid
    }

    /// As `build`, in the room this grid already has.
    pub(crate) fn rebuild(&mut self, fighters: &[Fighter], cell: f32) {
        // A cell of no size, or NaN, would put everyone nowhere.
        self.cell = cell.max(0.1);
        self.entries.clear();
        let standing = fighters.iter().filter(|f| f.stance != Stance::Down);
        self.entries
            .extend(standing.map(|f| (cell_of(f.pos, self.cell), f.id, f.pos)));
        // No two have the same id, so an unstable sort has only one answer.
        self.entries
            .sort_unstable_by_key(|&(cell, id, _)| (cell, id));
    }

    /// Those whose centre is within `radius` metres of `pos`, in ascending id order.
    pub fn near(&self, pos: Vec2, radius: f32) -> impl Iterator<Item = FighterId> {
        let mut found = Vec::new();
        self.within(pos, radius, &mut found);
        found.into_iter().map(|(id, _)| id)
    }

    /// Whether anyone within `radius` metres of `pos` is `wanted`, stopping at
    /// the first. As `near` followed by `any`, with no list to fill or sort.
    pub(crate) fn any_within(
        &self,
        pos: Vec2,
        radius: f32,
        mut wanted: impl FnMut(FighterId) -> bool,
    ) -> bool {
        self.visit(pos, radius, |id, _| wanted(id))
    }

    /// As `near`, with where each is, filling `found` with them.
    pub(crate) fn within(&self, pos: Vec2, radius: f32, found: &mut Vec<(FighterId, Vec2)>) {
        found.clear();
        self.visit(pos, radius, |id, at| {
            found.push((id, at));
            false
        });
        found.sort_unstable_by_key(|(id, _)| *id);
    }

    /// Hands over those within `radius` of `pos`, in no useful order, until `stop`
    /// says to. Whether it did.
    fn visit(&self, pos: Vec2, radius: f32, mut stop: impl FnMut(FighterId, Vec2) -> bool) -> bool {
        // A backwards range of cells would find nothing sensible.
        if !(pos.is_finite() && radius >= 0.0) {
            return false;
        }
        let (min_x, min_y) = cell_of(pos - Vec2::splat(radius), self.cell);
        let (max_x, max_y) = cell_of(pos + Vec2::splat(radius), self.cell);
        let mut take = |id: FighterId, at: Vec2| at.distance(pos) <= radius && stop(id, at);
        let columns = i64::from(max_x) - i64::from(min_x);
        // A huge radius spans billions of columns, nearly all empty. Ask everyone instead.
        if usize::try_from(columns).is_ok_and(|columns| columns <= self.entries.len()) {
            for x in min_x..=max_x {
                let start = self
                    .entries
                    .partition_point(|&(cell, ..)| cell < (x, min_y));
                for &(cell, id, at) in self.entries.iter().skip(start) {
                    if cell > (x, max_y) {
                        break;
                    }
                    if take(id, at) {
                        return true;
                    }
                }
            }
            false
        } else {
            self.entries.iter().any(|&(_, id, at)| take(id, at))
        }
    }
}

fn cell_of(pos: Vec2, cell: f32) -> (i32, i32) {
    // No `From` exists for this. A float-to-integer `as` stops at the ends of
    // the integer's range and turns NaN into 0, so nothing wraps.
    let index = (pos / cell).floor();
    (index.x as i32, index.y as i32)
}
