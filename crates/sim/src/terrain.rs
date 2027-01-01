//! The ground under a battle (M8 part 1): a tile grid of kinds, and
//! the lookups every later part reads — pace, passability, cover,
//! height, sight. What a kind *does* is its row in
//! `tuning::TerrainTuning`; this module holds identity and geometry
//! only, and no rule matches on a kind (invariant 5).
//!
//! A battle with no terrain is flat and exactly the battle it always
//! was: `World::terrain` is `None`, and nothing here is read. Where
//! terrain stands, cover, projectile blocking, sight and height
//! range are read here (part 4); movement lands in part 2. What
//! the battle does to the ground — blood, churned tiles, a movable
//! bridge — is the sparse overlay in `overlay`, read through the
//! same pace/passable/cover lookups.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::tuning::{TerrainKindRow, TerrainTuning};

mod overlay;

pub use overlay::{OverlayEntry, OverlayKind, OverlayRow};

/// Metres one discrete elevation level stands for (M8 decision 2's
/// recommendation: levels, not a heightmap). A level is about a
/// soldier's height, so one level up sees over a low wall's row
/// height and two over a high wall's.
pub const HEIGHT_LEVEL_METRES: f32 = 1.5;

/// Metres above its ground level a soldier's eyes sit, for sight.
pub const EYE_HEIGHT_METRES: f32 = 1.5;

/// Metres above its ground level a flat arrow flies. A flat shot
/// stops at an obstacle whose top reaches this line; from a hill
/// the line rises with the ground, so height shoots over walls.
pub const ARROW_HEIGHT_METRES: f32 = 1.2;

/// Share of bow range one elevation level above the target adds,
/// and one below takes away (M8 part 4: height extends archer
/// range, never damage). A tenth a level: two levels up, the
/// 40 m arc reaches 48 m and the 20 m flat shot 24 m.
pub const HEIGHT_RANGE_SHARE_PER_LEVEL: f32 = 0.10;

/// The bow-range multiplier for shooting `levels_above` elevation
/// levels above the target, capped so a cliff is not a catapult
/// and a pit is not disarmed.
pub fn height_range_mult(levels_above: f32) -> f32 {
    (1.0 + levels_above * HEIGHT_RANGE_SHARE_PER_LEVEL).clamp(0.5, 1.5)
}

/// One kind of ground. Identity only: the numbers live in its
/// `TerrainKindRow`, and rules read the row, never the variant. A new
/// biome or obstacle is a variant here plus a row there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerrainKind {
    #[default]
    Grass,
    Mud,
    /// Shallow water: a ford.
    Shallow,
    /// Deep water.
    Deep,
    Forest,
    /// Rock and mountain ground.
    Rock,
    Road,
    Bridge,
    /// Town ground between buildings.
    Town,
    Building,
    LowWall,
    HighWall,
    CavernFloor,
    CavernWall,
}

impl TerrainKind {
    /// Every kind, in tuning-file order.
    pub const ALL: [TerrainKind; 14] = [
        TerrainKind::Grass,
        TerrainKind::Mud,
        TerrainKind::Shallow,
        TerrainKind::Deep,
        TerrainKind::Forest,
        TerrainKind::Rock,
        TerrainKind::Road,
        TerrainKind::Bridge,
        TerrainKind::Town,
        TerrainKind::Building,
        TerrainKind::LowWall,
        TerrainKind::HighWall,
        TerrainKind::CavernFloor,
        TerrainKind::CavernWall,
    ];

    /// As written in tuning names, scenario tooling and the view.
    pub fn name(self) -> &'static str {
        match self {
            TerrainKind::Grass => "grass",
            TerrainKind::Mud => "mud",
            TerrainKind::Shallow => "shallow",
            TerrainKind::Deep => "deep",
            TerrainKind::Forest => "forest",
            TerrainKind::Rock => "rock",
            TerrainKind::Road => "road",
            TerrainKind::Bridge => "bridge",
            TerrainKind::Town => "town",
            TerrainKind::Building => "building",
            TerrainKind::LowWall => "low_wall",
            TerrainKind::HighWall => "high_wall",
            TerrainKind::CavernFloor => "cavern_floor",
            TerrainKind::CavernWall => "cavern_wall",
        }
    }

    pub fn from_name(name: &str) -> Option<TerrainKind> {
        TerrainKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

/// A tile grid under a battle. Tiles are row-major, `y` rows of
/// `width`; `heights` is the discrete elevation level of each tile,
/// parallel to `tiles`. The grid is centred on the origin unless
/// built with `with_origin`; outside it the ground is flat grass, so
/// a soldier pushed off the edge is never trapped by the edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terrain {
    tile_metres: f32,
    width: usize,
    height: usize,
    /// The grid's minimum corner, in world metres.
    origin: Vec2,
    tiles: Vec<TerrainKind>,
    heights: Vec<i8>,
    /// Dynamic changes over the painted tiles (blood, churned
    /// ground, placed bridges), sparse and sorted; see `overlay`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    overlays: Vec<OverlayEntry>,
    /// Bumps on any overlay change (the view's sparse respawn).
    #[serde(default, skip_serializing_if = "is_zero")]
    overlay_revision: u64,
    /// Bumps only where routing ground changes (flow fields).
    #[serde(default, skip_serializing_if = "is_zero")]
    routing_revision: u64,
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl Terrain {
    /// A grid of `fill`, centred on the origin.
    pub fn new(tile_metres: f32, width: usize, height: usize, fill: TerrainKind) -> Terrain {
        let origin = Vec2::new(
            -(width as f32) * tile_metres / 2.0,
            -(height as f32) * tile_metres / 2.0,
        );
        Terrain::with_origin(tile_metres, width, height, origin, fill)
    }

    pub fn with_origin(
        tile_metres: f32,
        width: usize,
        height: usize,
        origin: Vec2,
        fill: TerrainKind,
    ) -> Terrain {
        Terrain {
            tile_metres,
            width,
            height,
            origin,
            tiles: vec![fill; width * height],
            heights: vec![0; width * height],
            overlays: Vec::new(),
            overlay_revision: 0,
            routing_revision: 0,
        }
    }

    /// A grid from painted tiles and levels, centred on the origin.
    /// The generator's way in; refuses a count that is not the grid.
    pub fn from_tiles(
        tile_metres: f32,
        width: usize,
        height: usize,
        tiles: Vec<TerrainKind>,
        heights: Vec<i8>,
    ) -> Result<Terrain, String> {
        if tile_metres.is_nan() || tile_metres <= 0.0 || width == 0 || height == 0 {
            return Err(format!(
                "terrain: tile {tile_metres} m on a {width}x{height} grid cannot be fought on"
            ));
        }
        if tiles.len() != width * height || heights.len() != width * height {
            return Err(format!(
                "terrain: {} tiles and {} heights for a {width}x{height} grid",
                tiles.len(),
                heights.len()
            ));
        }
        let mut terrain = Terrain::new(tile_metres, width, height, TerrainKind::Grass);
        terrain.tiles = tiles;
        terrain.heights = heights;
        Ok(terrain)
    }

    pub fn tile_metres(&self) -> f32 {
        self.tile_metres
    }

    /// Tiles across, then tiles deep.
    pub fn dims(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub fn origin(&self) -> Vec2 {
        self.origin
    }

    /// Row-major kinds, for the view and the generator's checks.
    pub fn tiles(&self) -> &[TerrainKind] {
        &self.tiles
    }

    /// Row-major elevation levels, parallel to `tiles`.
    pub fn heights(&self) -> &[i8] {
        &self.heights
    }

    fn index(&self, x: usize, y: usize) -> Option<usize> {
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    pub fn contains(&self, pos: Vec2) -> bool {
        self.tile_at(pos).is_some()
    }

    /// The tile under a place, or `None` off the grid.
    pub fn tile_at(&self, pos: Vec2) -> Option<(usize, usize)> {
        let local = (pos - self.origin) / self.tile_metres;
        if !(local.x >= 0.0 && local.y >= 0.0) {
            return None;
        }
        // Both are non-negative here, so truncation is the floor.
        let (x, y) = (local.x as usize, local.y as usize);
        (x < self.width && y < self.height).then_some((x, y))
    }

    /// The world place of a tile's middle.
    pub fn tile_center(&self, x: usize, y: usize) -> Vec2 {
        self.origin
            + Vec2::new(
                (x as f32 + 0.5) * self.tile_metres,
                (y as f32 + 0.5) * self.tile_metres,
            )
    }

    pub fn at_tile(&self, x: usize, y: usize) -> Option<TerrainKind> {
        self.index(x, y).map(|i| self.tiles[i])
    }

    pub fn height_at_tile(&self, x: usize, y: usize) -> Option<i8> {
        self.index(x, y).map(|i| self.heights[i])
    }

    /// Paints one tile. False where there is no such tile.
    pub fn set_tile(&mut self, x: usize, y: usize, kind: TerrainKind) -> bool {
        match self.index(x, y) {
            Some(i) => {
                self.tiles[i] = kind;
                self.routing_revision = self.routing_revision.wrapping_add(1);
                true
            }
            None => false,
        }
    }

    /// Sets one tile's elevation level. False where there is no tile.
    pub fn set_height(&mut self, x: usize, y: usize, level: i8) -> bool {
        match self.index(x, y) {
            Some(i) => {
                self.heights[i] = level;
                self.routing_revision = self.routing_revision.wrapping_add(1);
                true
            }
            None => false,
        }
    }

    /// The kind under a place. Off the grid, flat grass.
    pub fn at(&self, pos: Vec2) -> TerrainKind {
        self.tile_at(pos)
            .and_then(|(x, y)| self.at_tile(x, y))
            .unwrap_or_default()
    }

    /// The row of the kind under a place: every rule's one lookup.
    pub fn row<'a>(&self, pos: Vec2, rows: &'a TerrainTuning) -> &'a TerrainKindRow {
        rows.row(self.at(pos))
    }

    /// Elevation level at a place; 0 off the grid and on flat ground.
    pub fn height(&self, pos: Vec2) -> i8 {
        self.tile_at(pos)
            .and_then(|(x, y)| self.height_at_tile(x, y))
            .unwrap_or(0)
    }

    pub fn blocks_sight(&self, pos: Vec2, rows: &TerrainTuning) -> bool {
        self.row(pos, rows).blocks_sight
    }

    pub fn blocks_projectiles(&self, pos: Vec2, rows: &TerrainTuning) -> bool {
        self.row(pos, rows).blocks_projectiles
    }

    /// Metres above the flat datum the ground at a place stands:
    /// its elevation level in metres. 0 off the grid.
    pub fn ground_metres(&self, pos: Vec2) -> f32 {
        f32::from(self.height(pos)) * HEIGHT_LEVEL_METRES
    }

    /// The top of the obstacle on a tile, in metres above the
    /// datum: its elevation level plus its row's height.
    fn top_at_tile(&self, x: usize, y: usize, rows: &TerrainTuning) -> f32 {
        let level = self.height_at_tile(x, y).unwrap_or(0);
        let height = self.at_tile(x, y).map_or(0.0, |kind| rows.row(kind).height);
        f32::from(level) * HEIGHT_LEVEL_METRES + height
    }

    /// The bow-range multiplier for a shot from `from` to `to`:
    /// height above the target reaches further, height below it
    /// falls short (`height_range_mult`).
    pub fn range_mult(&self, from: Vec2, to: Vec2) -> f32 {
        height_range_mult(f32::from(self.height(from)) - f32::from(self.height(to)))
    }

    /// Cover a soldier at `target` has against a shot from `from`,
    /// as the share of the projectile's effect removed (M8 part 4).
    /// The tile he stands in counts (forest), and so does the last
    /// tile the shot crosses before his own — just behind a low
    /// wall, a forest edge or a building. Strongest only, never
    /// stacked, and the shooter's own tile is never the shield. A
    /// shielding obstacle whose top is at or below the target's
    /// feet (a low wall under his hill) shields nothing; a kind
    /// with no obstacle height, like forest, is canopy and always
    /// counts. Cover a tile further off is not cover: stand next
    /// to the wall or do without.
    pub fn cover_against(&self, from: Vec2, target: Vec2, rows: &TerrainTuning) -> f32 {
        let start = self.tile_at(from);
        let end = self.tile_at(target);
        let mut shielding = None;
        let mut previous = None;
        self.crossed(from, target, |tile, _, _| {
            if end.is_some() && tile == end {
                shielding = previous;
                return false;
            }
            if tile.is_some() && tile != start {
                previous = tile;
            }
            true
        });
        if end.is_none() {
            shielding = previous;
        }
        let shield = shielding
            .and_then(|(x, y)| {
                let row = rows.row(self.at_tile(x, y)?);
                let sunk =
                    row.height > 0.0 && self.top_at_tile(x, y, rows) <= self.ground_metres(target);
                (!sunk).then_some(self.cover_tile(x, y, rows))
            })
            .unwrap_or(0.0);
        self.cover(target, rows).max(shield).clamp(0.0, 1.0)
    }

    /// Whether a flat shot from `from` to `to` stops on terrain:
    /// a tile between the two whose row blocks projectiles and
    /// whose top reaches the arrow's line, the shooter's ground
    /// plus `ARROW_HEIGHT_METRES`. Low walls and forest never
    /// stop it; a high wall or building does, until the shooter
    /// stands high enough to shoot over it. The endpoints' own
    /// tiles never block the prediction.
    pub fn flat_blocked(&self, from: Vec2, to: Vec2, rows: &TerrainTuning) -> bool {
        self.obstacle_reaches(
            from,
            to,
            rows,
            self.ground_metres(from) + ARROW_HEIGHT_METRES,
        )
    }

    /// The apex of an arcing shot from `from` to `to`, in metres
    /// above the datum: the ground between the two, plus a quarter
    /// of the distance, as the flight's parabola peaks.
    pub fn arc_apex(&self, from: Vec2, to: Vec2) -> f32 {
        (self.ground_metres(from) + self.ground_metres(to)) / 2.0 + from.distance(to) / 4.0
    }

    /// Whether an arcing shot from `from` to `to` stops on
    /// terrain: a tile between the two whose row blocks
    /// projectiles and whose top reaches the arc's apex. Below
    /// the apex it clears, wherever along the shot it stands —
    /// apex against obstacle height is the whole rule, so a
    /// longer arc is a higher one and clears more.
    pub fn arc_blocked(&self, from: Vec2, to: Vec2, rows: &TerrainTuning) -> bool {
        self.obstacle_reaches(from, to, rows, self.arc_apex(from, to))
    }

    /// Whether any tile between `from` and `to` blocks projectiles
    /// up to `threshold` metres: the shared half of the flat and
    /// arcing rules, which differ only in the height judged.
    fn obstacle_reaches(&self, from: Vec2, to: Vec2, rows: &TerrainTuning, threshold: f32) -> bool {
        let start = self.tile_at(from);
        let end = self.tile_at(to);
        let mut blocked = false;
        self.crossed(from, to, |tile, _, _| {
            if tile != start
                && tile != end
                && let Some((x, y)) = tile
                && self
                    .at_tile(x, y)
                    .is_some_and(|kind| rows.row(kind).blocks_projectiles)
                && self.top_at_tile(x, y, rows) >= threshold
            {
                blocked = true;
                return false;
            }
            true
        });
        blocked
    }

    /// Where along one flight step `from`..`to` an arrow at
    /// `threshold` metres stops on terrain, as a share of the
    /// step: the entry to the first tile that blocks projectiles
    /// up to that height, skipping the `exempt` tiles (the shot's
    /// own start, and an arc's landing). This is the flight's
    /// half of the rule `flat_blocked` and `arc_blocked` predict
    /// with, judged at the same threshold, so a shot the targeting
    /// calls clear is clear and a blocked one stops at the wall.
    pub fn blocked_step(
        &self,
        from: Vec2,
        to: Vec2,
        rows: &TerrainTuning,
        threshold: f32,
        exempt: &[Option<(usize, usize)>],
    ) -> Option<f32> {
        let mut stopped = None;
        self.crossed(from, to, |tile, entered, _| {
            if !exempt.contains(&tile)
                && let Some((x, y)) = tile
                && self
                    .at_tile(x, y)
                    .is_some_and(|kind| rows.row(kind).blocks_projectiles)
                && self.top_at_tile(x, y, rows) >= threshold
            {
                stopped = Some(entered.clamp(0.0, 1.0));
                return false;
            }
            true
        });
        stopped
    }

    /// Whether eyes at `a` can see a soldier at `b`. Tiles between
    /// the two (the endpoints' own tiles never block) stop sight
    /// where their row says so and their top — elevation level plus
    /// row height — rises above the sight line between the two eye
    /// heights, so height sees over walls. Forest and low walls
    /// never block: they are cover. A graze exactly along a tile
    /// corner passes.
    pub fn line_of_sight(&self, a: Vec2, b: Vec2, rows: &TerrainTuning) -> bool {
        let eye = |pos: Vec2| self.ground_metres(pos) + EYE_HEIGHT_METRES;
        let (eye_a, eye_b) = (eye(a), eye(b));
        let start = self.tile_at(a);
        let end = self.tile_at(b);
        if start == end {
            return true;
        }
        let mut clear = true;
        self.crossed(a, b, |tile, entered, leaves| {
            if tile != start
                && tile != end
                && let Some((x, y)) = tile
                && self
                    .at_tile(x, y)
                    .is_some_and(|kind| rows.row(kind).blocks_sight)
            {
                let mid = (entered + leaves.min(1.0)) / 2.0;
                if self.top_at_tile(x, y, rows) > eye_a + (eye_b - eye_a) * mid {
                    clear = false;
                    return false;
                }
            }
            true
        });
        clear
    }

    /// Visits each tile the segment `a`..`b` crosses, in order,
    /// with the share of the segment where it enters and leaves
    /// the tile; `None` off the grid. Returning false stops the
    /// walk. Sight, cover and projectile blocking all read the
    /// same tiles through here, so they cannot disagree about
    /// what stands between two soldiers.
    fn crossed(
        &self,
        a: Vec2,
        b: Vec2,
        mut visit: impl FnMut(Option<(usize, usize)>, f32, f32) -> bool,
    ) {
        // Grid traversal (Amanatides and Woo): each tile the segment
        // crosses, with the parameter where it leaves the tile.
        let delta = b - a;
        let local = (a - self.origin) / self.tile_metres;
        let mut tile = (local.x.floor() as i64, local.y.floor() as i64);
        let step = (
            if delta.x > 0.0 { 1i64 } else { -1 },
            if delta.y > 0.0 { 1i64 } else { -1 },
        );
        let boundary = |axis: usize| {
            let (here, d) = if axis == 0 {
                (local.x, delta.x / self.tile_metres)
            } else {
                (local.y, delta.y / self.tile_metres)
            };
            if d == 0.0 {
                f32::INFINITY
            } else if d > 0.0 {
                (here.floor() + 1.0 - here) / d
            } else {
                (here - here.floor()) / -d
            }
        };
        let step_t = (
            if delta.x == 0.0 {
                f32::INFINITY
            } else {
                (self.tile_metres / delta.x).abs()
            },
            if delta.y == 0.0 {
                f32::INFINITY
            } else {
                (self.tile_metres / delta.y).abs()
            },
        );
        let mut next = (boundary(0), boundary(1));
        let mut entered = 0.0f32;
        // The walk ends where the segment does; the bound is the
        // most tiles a segment this long can cross, plus the ends.
        let most = ((delta.x.abs() + delta.y.abs()) / self.tile_metres) as usize + 2;
        for _ in 0..most {
            let leaves = next.0.min(next.1);
            let here = match (usize::try_from(tile.0), usize::try_from(tile.1)) {
                (Ok(x), Ok(y)) if x < self.width && y < self.height => Some((x, y)),
                _ => None,
            };
            if !visit(here, entered, leaves) || leaves >= 1.0 {
                return;
            }
            // A corner graze steps diagonally, past both side tiles.
            if next.0 < next.1 {
                tile.0 += step.0;
                entered = next.0;
                next.0 += step_t.0;
            } else if next.1 < next.0 {
                tile.1 += step.1;
                entered = next.1;
                next.1 += step_t.1;
            } else {
                tile.0 += step.0;
                tile.1 += step.1;
                entered = next.0;
                next.0 += step_t.0;
                next.1 += step_t.1;
            }
        }
    }
}
