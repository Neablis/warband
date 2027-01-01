//! Routing around blocking ground (M8 part 2, generalised after
//! Mitchell's bank-sliding shield): shared integration/flow fields
//! keyed by destination — squad anchor, advance destination, side
//! centroid — never one per soldier. This is the RTS answer at our
//! scale (Supreme Commander 2's flow-field tiles, Age of Empires
//! IV's portal flow): one reverse Dijkstra prices every tile's
//! route to the destination, hundreds of soldiers read the same
//! field, and local steering only separates bodies. A navmesh
//! would re-derive polygons from a grid that already says what
//! blocks; HPA* portals earn their keep only if whole-map fields
//! measure too dear, which the 500-soldier measure watches.
//!
//! The field is a Dijkstra cost-to-anchor over passable tiles, where
//! entering a tile costs its metres divided by its pace share, so a
//! road is preferred to mud and a bridge to a ford when both reach.
//! Blocking tiles are never entered, and a diagonal step is allowed
//! only where both side tiles are passable, so nobody cuts a corner
//! through deep water. Individuals keep their steering and
//! separation; the field only bends the desired direction where the
//! straight way to the dressed slot crosses blocking ground.
//!
//! A battle with no terrain never builds a field and never reads
//! one: flat is bit-identical to the battle there has always been.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::Vec2;

use crate::terrain::Terrain;
use crate::tuning::TerrainTuning;

mod cache;
mod stuck;

pub use cache::{FLOW_CACHE_FIELDS, FlowCache};

pub use stuck::{STUCK_SECONDS, StuckMeasure};

/// The eight ways out of a tile, in a fixed order so ties break the
/// same way on every build (invariant 4).
/// Extra route cost per blocking neighbour of a tile entered.
/// Small enough never to refuse a gap, large enough that a route
/// with a tile of clearance beats one hugging the bank.
const CLEARANCE_PENALTY: f32 = 0.35;

/// The eight ways out of a tile, in a fixed order so ties break the
/// same way on every build (invariant 4).
const WAYS: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// A cost with a total order, for the Dijkstra heap. Costs are never
/// NaN: pace shares are clamped before they divide.
#[derive(Clone, Copy, PartialEq)]
struct Cost(f32);

impl Eq for Cost {}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Cost) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Cost) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Cost-to-anchor for every tile of one terrain, built for one
/// squad's anchor. Rebuilt when the anchor changes tile or the
/// terrain rows move; a member reads the direction for the tile he
/// stands on, so a squad pays one build per order, not one per
/// soldier per step.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowField {
    /// The anchor place the field was built for.
    anchor: Vec2,
    /// The tile the field drains to: the anchor's tile, or the
    /// nearest passable tile where the anchor itself is blocking.
    target: (usize, usize),
    dims: (usize, usize),
    /// The rows the costs were built under, so a slider moved
    /// mid-fight is noticed and the field rebuilt.
    rows: TerrainTuning,
    /// The terrain's routing revision when built: a placed or
    /// lifted bridge, or churned ground crossing a bucket, moves
    /// it and the field is rebuilt. Blood never does.
    routing_revision: u64,
    /// Cost to the target per tile, row-major; infinite where no
    /// passable route reaches.
    cost: Vec<f32>,
}

impl FlowField {
    /// Builds the field draining to `anchor` over `terrain`.
    pub fn build(terrain: &Terrain, rows: &TerrainTuning, anchor: Vec2) -> FlowField {
        let dims = terrain.dims();
        let target =
            nearest_passable_tile(terrain, rows, anchor).unwrap_or((dims.0 / 2, dims.1 / 2));
        let mut cost = vec![f32::INFINITY; dims.0 * dims.1];
        let at = |x: usize, y: usize| y * dims.0 + x;
        let mut heap: BinaryHeap<Reverse<(Cost, usize)>> = BinaryHeap::new();
        cost[at(target.0, target.1)] = 0.0;
        heap.push(Reverse((Cost(0.0), at(target.0, target.1))));
        while let Some(Reverse((Cost(here), index))) = heap.pop() {
            if here > cost[index] {
                continue;
            }
            let (x, y) = (index % dims.0, index / dims.0);
            for (dx, dy) in WAYS {
                let Some((nx, ny)) = neighbour(terrain, rows, x, y, dx, dy) else {
                    continue;
                };
                // Entering the neighbour costs its metres at its
                // pace. A pace share of 0 on passable ground is a
                // slider saying "never": price it so, without
                // dividing by it.
                // Effective pace, overlay included: a placed
                // bridge is priced as a bridge, churned ground
                // as the slow going it now is.
                let pace = terrain.move_mult_tile(nx, ny, rows).max(0.01);
                let step = Vec2::new(dx as f32, dy as f32).length() * terrain.tile_metres();
                // Clearance: ground beside blocking tiles costs
                // extra, so routes keep off banks and walls instead
                // of scraping them, where separation shoves a
                // soldier back and forth along the edge. A bridge
                // or gate tile is exempt: the crossing itself is
                // beside blocking ground by construction.
                let clearance = if terrain
                    .at_tile(nx, ny)
                    .is_some_and(|kind| rows.row(kind).move_mult > 1.0)
                {
                    1.0
                } else {
                    1.0 + CLEARANCE_PENALTY * blocking_neighbours(terrain, rows, nx, ny) as f32
                };
                let next = here + step / pace * clearance;
                if next < cost[at(nx, ny)] {
                    cost[at(nx, ny)] = next;
                    heap.push(Reverse((Cost(next), at(nx, ny))));
                }
            }
        }
        FlowField {
            anchor,
            target,
            dims,
            rows: *rows,
            routing_revision: terrain.routing_revision(),
            cost,
        }
    }

    /// Whether this field still answers for `anchor` under `rows` on
    /// `terrain`: same tiles, same rows, anchor in the same tile it
    /// was built for. Anything else wants a rebuild.
    pub fn answers_for(&self, terrain: &Terrain, rows: &TerrainTuning, anchor: Vec2) -> bool {
        // Revision, not a tile-by-tile compare: painted tiles
        // bump it when repainted, overlay routing changes bump
        // it, blood does not. Comparing grids per lookup made
        // the cache dearer than the fields it saves.
        self.dims == terrain.dims()
            && self.routing_revision == terrain.routing_revision()
            && self.rows == *rows
            && effective_tile(terrain, anchor) == effective_tile(terrain, self.anchor)
    }

    /// Whether a passable route from `pos` to the anchor exists.
    /// Off the grid is flat grass and always reaches the edge.
    pub fn reachable(&self, terrain: &Terrain, pos: Vec2) -> bool {
        match terrain.tile_at(pos) {
            None => true,
            Some((x, y)) => self.cost[y * self.dims.0 + x].is_finite(),
        }
    }

    /// Route cost left from `pos`, where a route exists. The stuck
    /// measure's progress metric: travelling to a bridge is progress
    /// even where it is not yet travelling toward the slot.
    pub fn cost_at(&self, terrain: &Terrain, pos: Vec2) -> Option<f32> {
        let (x, y) = terrain.tile_at(pos)?;
        let cost = self.cost[y * self.dims.0 + x];
        cost.is_finite().then_some(cost)
    }

    /// The way on from `pos` toward `slot`: straight at the slot
    /// where the straight way crosses no blocking tile, otherwise
    /// down the field's gradient toward the anchor. Where no route
    /// exists the way is still straight at the slot — the soldier
    /// tries, the bank refuses him, and the stuck measure counts
    /// him; inventing a detour that does not reach would only hide
    /// a sealed order.
    pub fn direction(
        &self,
        terrain: &Terrain,
        rows: &TerrainTuning,
        pos: Vec2,
        slot: Vec2,
    ) -> Vec2 {
        let straight = (slot - pos).normalize_or_zero();
        if straight == Vec2::ZERO || !segment_blocked(terrain, rows, pos, slot) {
            return straight;
        }
        let Some((x, y)) = terrain.tile_at(pos) else {
            // Off the grid the ground is grass; walk at the nearest
            // tile centre the field can route from, unless that is
            // behind us, in which case straight is as good as any.
            let clamped = clamp_to_grid(terrain, pos);
            return (clamped - pos).normalize_or_zero();
        };
        if (x, y) == self.target {
            return straight;
        }
        // Downhill along the cost gradient, not at a neighbour's
        // centre: centre-seeking funnels a squad into single file
        // at every tile, while the gradient keeps their lateral
        // spread until the ground itself narrows. A blocking
        // neighbour prices one-sided, so the flow runs along a bank
        // toward the crossing instead of into it.
        let here = self.cost[y * self.dims.0 + x];
        if !here.is_finite() {
            // In blocking ground (placed or pushed there) any
            // passable neighbour is the way out; sealed ground has
            // no route and the soldier tries straight, to be counted
            // stuck rather than routed through a wall.
            for (dx, dy) in WAYS {
                if let Some((nx, ny)) = neighbour(terrain, rows, x, y, dx, dy)
                    && self.cost[ny * self.dims.0 + nx].is_finite()
                {
                    return (terrain.tile_center(nx, ny) - pos).normalize_or_zero();
                }
            }
            return straight;
        }
        // Bilinear gradient of the cost field at the soldier's
        // exact place, not his tile's: a per-tile direction flips
        // at tile edges and a soldier straddling one slides back
        // and forth along a bank. Sampling the four surrounding
        // tile centres makes the way turn smoothly as he moves.
        // Blocking or unreachable centres price at the dearest
        // reachable neighbour plus a tile, so the flow bends away
        // from the bank instead of into it.
        let tile = terrain.tile_metres();
        let local = (pos - terrain.origin()) / tile - Vec2::splat(0.5);
        let base = (local.x.floor() as i64, local.y.floor() as i64);
        let frac = Vec2::new(local.x - base.0 as f32, local.y - base.1 as f32);
        let dearest = WAYS
            .iter()
            .filter_map(|(dx, dy)| {
                neighbour(terrain, rows, x, y, *dx, *dy)
                    .map(|(nx, ny)| self.cost[ny * self.dims.0 + nx])
                    .filter(|cost| cost.is_finite())
            })
            .fold(here, f32::max)
            + tile;
        let sample = |dx: i64, dy: i64| -> f32 {
            let (sx, sy) = (base.0 + dx, base.1 + dy);
            let (Ok(sx), Ok(sy)) = (usize::try_from(sx), usize::try_from(sy)) else {
                return dearest;
            };
            if sx >= self.dims.0 || sy >= self.dims.1 {
                return dearest;
            }
            let cost = self.cost[sy * self.dims.0 + sx];
            if cost.is_finite() && terrain.passable_tile(sx, sy, rows) {
                cost
            } else {
                dearest
            }
        };
        let (c00, c10, c01, c11) = (sample(0, 0), sample(1, 0), sample(0, 1), sample(1, 1));
        let gradient = Vec2::new(
            (c10 - c00) * (1.0 - frac.y) + (c11 - c01) * frac.y,
            (c01 - c00) * (1.0 - frac.x) + (c11 - c10) * frac.x,
        );
        let way = if gradient == Vec2::ZERO {
            straight
        } else {
            (-gradient).normalize_or_zero()
        };
        // A gradient that crosses blocking ground within a tile —
        // opposite the middle of a symmetric wall the north and
        // south ways cancel and what is left points into the wall —
        // stalls a soldier against the bank. Choose instead the
        // lowest-cost passable neighbour, in the fixed way order
        // where costs tie, so the choice is the same every build
        // and always downhill: some neighbour is cheaper than here
        // wherever a route exists and here is not the target.
        if segment_blocked(terrain, rows, pos, pos + way * tile) {
            let mut best: Option<(f32, Vec2)> = None;
            for (dx, dy) in WAYS {
                let Some((nx, ny)) = neighbour(terrain, rows, x, y, dx, dy) else {
                    continue;
                };
                let cost = self.cost[ny * self.dims.0 + nx];
                if cost < here && best.is_none_or(|(known, _)| cost < known) {
                    best = Some((cost, terrain.tile_center(nx, ny)));
                }
            }
            if let Some((_, centre)) = best {
                return (centre - pos).normalize_or_zero();
            }
        }
        way
    }

    /// The destination place this field drains to.
    pub fn anchor(&self) -> Vec2 {
        self.anchor
    }
}

/// Blocking tiles beside `(x, y)`, the clearance price's input.
fn blocking_neighbours(terrain: &Terrain, rows: &TerrainTuning, x: usize, y: usize) -> u32 {
    WAYS.iter()
        .filter(|(dx, dy)| {
            let (Ok(nx), Ok(ny)) = (
                usize::try_from(x as i64 + dx),
                usize::try_from(y as i64 + dy),
            ) else {
                return false;
            };
            terrain.at_tile(nx, ny).is_some() && !terrain.passable_tile(nx, ny, rows)
        })
        .count() as u32
}

/// The tile at `(x + dx, y + dy)` where a soldier may step to it:
/// inside the grid, passable, and for a diagonal both side tiles
/// passable too, so a corner is never cut through blocking ground.
fn neighbour(
    terrain: &Terrain,
    rows: &TerrainTuning,
    x: usize,
    y: usize,
    dx: i64,
    dy: i64,
) -> Option<(usize, usize)> {
    let (width, height) = terrain.dims();
    let nx = usize::try_from(x as i64 + dx).ok()?;
    let ny = usize::try_from(y as i64 + dy).ok()?;
    if nx >= width || ny >= height || !terrain.passable_tile(nx, ny, rows) {
        return None;
    }
    if dx != 0
        && dy != 0
        && (!terrain.passable_tile(nx, y, rows) || !terrain.passable_tile(x, ny, rows))
    {
        return None;
    }
    Some((nx, ny))
}

/// The tile a place routes as: its own tile, or the edge tile an
/// off-grid place clamps to. Two off-grid places clamped to
/// different edge tiles are different destinations, however alike
/// their `tile_at` readings (both `None`) look.
fn effective_tile(terrain: &Terrain, pos: Vec2) -> (usize, usize) {
    if let Some(tile) = terrain.tile_at(pos) {
        return tile;
    }
    let (width, height) = terrain.dims();
    let local = (pos - terrain.origin()) / terrain.tile_metres();
    (
        (local.x.floor() as i64).clamp(0, width as i64 - 1) as usize,
        (local.y.floor() as i64).clamp(0, height as i64 - 1) as usize,
    )
}

/// The nearest passable tile to a place, searching outward ring by
/// ring in a fixed order. `None` only where every tile blocks.
fn nearest_passable_tile(
    terrain: &Terrain,
    rows: &TerrainTuning,
    pos: Vec2,
) -> Option<(usize, usize)> {
    let (width, height) = terrain.dims();
    let (cx, cy) = {
        let tile = effective_tile(terrain, pos);
        (tile.0 as i64, tile.1 as i64)
    };
    let most = (width.max(height)) as i64;
    for ring in 0..=most {
        let mut best: Option<(i64, usize, usize)> = None;
        for dy in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dy.abs()) != ring {
                    continue;
                }
                let (Ok(x), Ok(y)) = (usize::try_from(cx + dx), usize::try_from(cy + dy)) else {
                    continue;
                };
                if x < width && y < height && terrain.passable_tile(x, y, rows) {
                    let priced = dx * dx + dy * dy;
                    if best.is_none_or(|(known, _, _)| priced < known) {
                        best = Some((priced, x, y));
                    }
                }
            }
        }
        if let Some((_, x, y)) = best {
            return Some((x, y));
        }
    }
    None
}

/// Where a slot in blocking ground dresses instead: the nearest
/// passable tile's centre, keeping the slot's offset within its
/// tile where that stays passable, so a line dragged onto a river
/// dresses along the bank in its own order rather than collapsing
/// onto one point. A passable slot is itself, unchanged.
pub fn passable_slot(terrain: &Terrain, rows: &TerrainTuning, slot: Vec2) -> Vec2 {
    if terrain.passable(slot, rows) {
        return slot;
    }
    let Some((x, y)) = nearest_passable_tile(terrain, rows, slot) else {
        return slot;
    };
    let centre = terrain.tile_center(x, y);
    let half = terrain.tile_metres() / 2.0;
    let offset = (slot - centre).clamp(Vec2::splat(-half * 0.9), Vec2::splat(half * 0.9));
    let dressed = centre + offset;
    if terrain.passable(dressed, rows) {
        dressed
    } else {
        centre
    }
}

/// Whether the straight segment `a` to `b` crosses a blocking tile.
/// The tile `a` stands on never blocks (a soldier placed in blocking
/// ground may walk out of it); every tile entered after it does,
/// the slot's own included. Crossing exactly through a corner
/// counts both side tiles, as the field's diagonal rule does.
pub fn segment_blocked(terrain: &Terrain, rows: &TerrainTuning, a: Vec2, b: Vec2) -> bool {
    let tile = terrain.tile_metres();
    let start = terrain.tile_at(a);
    let local = (a - terrain.origin()) / tile;
    let delta = b - a;
    let mut cell = (local.x.floor() as i64, local.y.floor() as i64);
    let step = (
        if delta.x > 0.0 { 1i64 } else { -1 },
        if delta.y > 0.0 { 1i64 } else { -1 },
    );
    let boundary = |here: f32, d: f32| {
        if d == 0.0 {
            f32::INFINITY
        } else if d > 0.0 {
            (here.floor() + 1.0 - here) / (d / tile)
        } else {
            (here - here.floor()) / (-d / tile)
        }
    };
    let step_t = (
        if delta.x == 0.0 {
            f32::INFINITY
        } else {
            (tile / delta.x).abs()
        },
        if delta.y == 0.0 {
            f32::INFINITY
        } else {
            (tile / delta.y).abs()
        },
    );
    let mut next = (boundary(local.x, delta.x), boundary(local.y, delta.y));
    let blocked_at = |cell: (i64, i64)| {
        let (Ok(x), Ok(y)) = (usize::try_from(cell.0), usize::try_from(cell.1)) else {
            return false;
        };
        terrain.at_tile(x, y).is_some() && !terrain.passable_tile(x, y, rows)
    };
    // The walk ends where the segment does; the bound is the most
    // tiles a segment this long can cross, plus the ends.
    let most = ((delta.x.abs() + delta.y.abs()) / tile) as usize + 2;
    for _ in 0..most {
        let leaves = next.0.min(next.1);
        if leaves >= 1.0 {
            // The last tile is the slot's own; it blocks where it is
            // blocking and is not the tile stood on.
            let end = terrain.tile_at(b);
            return end.is_some() && end != start && blocked_at(cell_of(b, terrain));
        }
        if next.0 < next.1 {
            cell.0 += step.0;
            next.0 += step_t.0;
        } else if next.1 < next.0 {
            cell.1 += step.1;
            next.1 += step_t.1;
        } else {
            // Exactly through a corner: both side tiles count.
            if blocked_at((cell.0 + step.0, cell.1)) || blocked_at((cell.0, cell.1 + step.1)) {
                return true;
            }
            cell.0 += step.0;
            cell.1 += step.1;
            next.0 += step_t.0;
            next.1 += step_t.1;
        }
        if blocked_at(cell) {
            return true;
        }
    }
    false
}

fn cell_of(pos: Vec2, terrain: &Terrain) -> (i64, i64) {
    let local = (pos - terrain.origin()) / terrain.tile_metres();
    (local.x.floor() as i64, local.y.floor() as i64)
}

/// `pos` pulled inside the grid's edge tiles, for a soldier off the
/// grid routing back onto it.
fn clamp_to_grid(terrain: &Terrain, pos: Vec2) -> Vec2 {
    let (width, height) = terrain.dims();
    let tile = terrain.tile_metres();
    let lo = terrain.origin() + Vec2::splat(tile / 2.0);
    let hi =
        terrain.origin() + Vec2::new(width as f32, height as f32) * tile - Vec2::splat(tile / 2.0);
    pos.clamp(lo.min(hi), hi.max(lo))
}

/// Share of walk speed kept on the tile underfoot. Blocking
/// ground's row pace is 0 and never read for pace where a soldier
/// may not stand; a soldier placed or pushed there walks out at
/// full pace instead of being trapped by the number that refuses
/// him entry.
pub fn pace(terrain: &Terrain, rows: &TerrainTuning, pos: Vec2) -> f32 {
    if terrain.passable(pos, rows) {
        terrain.move_mult(pos, rows)
    } else {
        1.0
    }
}

/// A displacement refused by blocking ground, slid along it: the
/// full step where its whole swept segment crosses no blocking
/// tile, else its larger axis alone under the same swept check,
/// else its smaller, else nothing. Checking only the landing let
/// a long dash or knock cross a deep column and finish on grass
/// beyond it. A soldier already in blocking ground (placed or
/// pushed there before this rule could refuse) may move freely,
/// so he can always walk out. This is the one guard every
/// displacement passes — walk, dodge, dash, knock, lunge and
/// separation alike — so nobody crosses or ends a step in deep
/// water however he was moved, possessed or AI.
pub fn slide(terrain: &Terrain, rows: &TerrainTuning, from: Vec2, delta: Vec2) -> Vec2 {
    if !terrain.passable(from, rows) || !segment_blocked(terrain, rows, from, from + delta) {
        return delta;
    }
    let (first, second) = if delta.x.abs() >= delta.y.abs() {
        (Vec2::new(delta.x, 0.0), Vec2::new(0.0, delta.y))
    } else {
        (Vec2::new(0.0, delta.y), Vec2::new(delta.x, 0.0))
    };
    for part in [first, second] {
        if part != Vec2::ZERO && !segment_blocked(terrain, rows, from, from + part) {
            return part;
        }
    }
    Vec2::ZERO
}

/// The backstop for every other displacement — a future shove: a
/// soldier whose step crossed blocking ground, having started it
/// on passable ground, is slid back along the step he took,
/// wherever he landed. One who started there is left to walk out.
pub fn refuse(terrain: &Terrain, rows: &TerrainTuning, prev: Vec2, pos: Vec2) -> Vec2 {
    if !terrain.passable(prev, rows) || !segment_blocked(terrain, rows, prev, pos) {
        pos
    } else {
        prev + slide(terrain, rows, prev, pos - prev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::TerrainKind;
    use glam::vec2;

    /// Grass 20x12 of 2 m tiles centred on the origin, with a deep
    /// column at world x in [0, 2) for the given tile rows.
    fn deep_column(rows: std::ops::Range<usize>) -> Terrain {
        let mut terrain = Terrain::new(2.0, 20, 12, TerrainKind::Grass);
        for y in rows {
            assert!(terrain.set_tile(10, y, TerrainKind::Deep));
        }
        terrain
    }

    #[test]
    fn slide_and_refuse_check_the_swept_segment_not_just_the_landing() {
        let terrain = deep_column(0..12);
        let rows = TerrainTuning::default();
        // Lands on grass east of the deep column, but crosses it:
        // refused whole, and the east axis alone is refused too.
        assert_eq!(
            slide(&terrain, &rows, vec2(-3.0, 0.0), vec2(6.0, 0.0)),
            Vec2::ZERO
        );
        // The north axis alone crosses nothing and still slides.
        assert_eq!(
            slide(&terrain, &rows, vec2(-3.0, 0.0), vec2(6.0, 1.0)),
            vec2(0.0, 1.0)
        );
        // Refuse is the same swept check for a step already taken.
        assert_eq!(
            refuse(&terrain, &rows, vec2(-3.0, 0.0), vec2(3.0, 0.0)),
            vec2(-3.0, 0.0)
        );
        assert_eq!(
            refuse(&terrain, &rows, vec2(-3.0, 0.0), vec2(3.0, 1.0)),
            vec2(-3.0, 1.0)
        );
        // Starting in blocking ground may still walk out of it.
        assert_eq!(
            slide(&terrain, &rows, vec2(1.0, 0.0), vec2(6.0, 0.0)),
            vec2(6.0, 0.0)
        );
        assert_eq!(
            refuse(&terrain, &rows, vec2(1.0, 0.0), vec2(7.0, 0.0)),
            vec2(7.0, 0.0)
        );
    }

    #[test]
    fn off_grid_anchors_answer_only_for_their_own_edge_tile() {
        let terrain = deep_column(0..0);
        let rows = TerrainTuning::default();
        // Built for a place west of the grid, level with the middle:
        // it drains to the west edge's middle tile.
        let field = FlowField::build(&terrain, &rows, vec2(-30.0, 0.0));
        assert!(field.answers_for(&terrain, &rows, vec2(-25.0, 0.5)));
        // A different off-grid place, clamped to a different edge
        // tile, is a different destination.
        assert!(!field.answers_for(&terrain, &rows, vec2(-30.0, 10.0)));
        assert!(!field.answers_for(&terrain, &rows, vec2(30.0, 0.0)));
    }

    #[test]
    fn the_field_does_not_stall_opposite_the_middle_of_a_symmetric_wall() {
        // A deep wall with a gap at each end, anchor due east of its
        // middle, soldier due west on the symmetry line: north and
        // south gradients cancel, and following the field must still
        // pick a way round instead of pressing into the wall.
        // Odd height, so the middle row, the wall and the anchor
        // are all symmetric about y = 0, tile for tile.
        let mut terrain = Terrain::new(2.0, 20, 13, TerrainKind::Grass);
        for y in 3..10 {
            assert!(terrain.set_tile(10, y, TerrainKind::Deep));
        }
        let rows = TerrainTuning::default();
        let anchor = vec2(10.0, 0.0);
        let field = FlowField::build(&terrain, &rows, anchor);
        // On the symmetry line a tile from the wall, the gradient
        // points east into it with the north and south ways
        // cancelling: the field must choose a side, deterministically
        // the lower-cost passable neighbour (north, by the fixed way
        // order), not press into the wall.
        let way = field.direction(&terrain, &rows, vec2(-1.9, 0.0), anchor);
        assert!(
            way.y > 0.2,
            "way opposite the wall's middle should choose a side, got {way:?}"
        );
        let mut pos = vec2(-10.0, 0.0);
        for _ in 0..800 {
            if pos.distance(anchor) < 2.0 {
                break;
            }
            let way = field.direction(&terrain, &rows, pos, anchor);
            assert!(way.length() > 0.5, "field gave no way at {pos:?}");
            pos += way * 0.25;
            assert!(
                terrain.passable(pos, &rows),
                "field led into blocking ground at {pos:?}"
            );
        }
        assert!(
            pos.distance(anchor) < 2.0,
            "following the field stalled at {pos:?}, anchor {anchor:?}"
        );
    }
}
