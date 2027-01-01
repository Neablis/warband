//! The ground as a route is priced over it, worked out once a tile.

use super::{CLEARANCE_PENALTY, WAYS, neighbour};
use crate::terrain::Terrain;
use crate::tuning::TerrainTuning;

/// Every tile's price to enter, row-major. A search comes to a tile from up to
/// eight sides, and a price means looking up what lies on it and on all eight
/// around it, so asking afresh each time was nearly the whole cost of a route.
pub(super) struct Ground {
    dims: (usize, usize),
    passable: Vec<bool>,
    /// Effective pace, overlay included: a placed bridge is priced as a bridge,
    /// churned ground as the slow going it now is. A pace share of 0 on passable
    /// ground is a slider saying "never": kept just above it, to divide by.
    pace: Vec<f32>,
    /// Ground beside blocking tiles costs extra, so routes keep off banks and
    /// walls instead of scraping them, where separation shoves a soldier back and
    /// forth along the edge. A bridge or gate tile is exempt: the crossing itself
    /// is beside blocking ground by construction.
    clearance: Vec<f32>,
}

impl Ground {
    pub(super) fn of(terrain: &Terrain, rows: &TerrainTuning) -> Ground {
        let dims = terrain.dims();
        let tiles = || (0..dims.1).flat_map(|y| (0..dims.0).map(move |x| (x, y)));
        let mut ground = Ground {
            dims,
            passable: tiles()
                .map(|(x, y)| terrain.passable_tile(x, y, rows))
                .collect(),
            pace: tiles()
                .map(|(x, y)| terrain.move_mult_tile(x, y, rows).max(0.01))
                .collect(),
            clearance: Vec::new(),
        };
        ground.clearance = tiles()
            .map(|(x, y)| {
                let crossing = terrain
                    .at_tile(x, y)
                    .is_some_and(|kind| rows.row(kind).move_mult > 1.0);
                if crossing {
                    1.0
                } else {
                    1.0 + CLEARANCE_PENALTY * f32::from(ground.blocking_neighbours(x, y))
                }
            })
            .collect();
        ground
    }

    /// Where a step of `way` from the tile at `index` leads, if it can be taken.
    pub(super) fn step(&self, index: usize, way: (i64, i64)) -> Option<usize> {
        let (x, y) = (index % self.dims.0, index / self.dims.0);
        let passable = |x: usize, y: usize| self.passable[y * self.dims.0 + x];
        neighbour(self.dims, passable, x, y, way.0, way.1).map(|(x, y)| y * self.dims.0 + x)
    }

    /// What `metres` into the tile at `index` cost.
    pub(super) fn price(&self, index: usize, metres: f32) -> f32 {
        metres / self.pace[index] * self.clearance[index]
    }

    /// Blocking tiles beside `(x, y)`. Off the grid is open.
    fn blocking_neighbours(&self, x: usize, y: usize) -> u8 {
        let mut blocking = 0;
        for (dx, dy) in WAYS {
            let (Ok(nx), Ok(ny)) = (
                usize::try_from(x as i64 + dx),
                usize::try_from(y as i64 + dy),
            ) else {
                continue;
            };
            let inside = nx < self.dims.0 && ny < self.dims.1;
            blocking += u8::from(inside && !self.passable[ny * self.dims.0 + nx]);
        }
        blocking
    }
}
