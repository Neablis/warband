//! Painting one roll of a battlefield (M8 part 3): features laid
//! down in a fixed order over the biome's or locale recipe's base,
//! each from the spec's numbers and the roll's dice — river with its
//! crossings, mountain ridge with its pass, forest, town, walls with
//! gaps, cavern chambers with mouths, scatter, lava channels, the
//! coast/ledge/canyon layouts, and a winding road edge to feature
//! to edge.
//! Validity is not assumed here; `validity` judges the roll and
//! `generate` re-rolls a refused one. Construction aims to make
//! refusal rare: crossings clear their approaches, wall lines carry
//! deliberate gaps, corridors are two tiles wide, spawn ground and
//! the objective are cleared last, and sealed pockets are filled
//! with the obstacle that sealed them.

use glam::Vec2;

mod anchors;
mod ask;
mod blocks;
mod course;

use super::locale::Layout;
use super::{BattlefieldSpec, DeployZone, PlacedBlock, RiverCourse};
use crate::dice::Dice;
use crate::terrain::{Terrain, TerrainKind};
use crate::tuning::TerrainTuning;
pub(super) use anchors::Anchors;
use anchors::anchors;
pub(super) use ask::Ask;
pub(super) use course::{Terminal, TerminalKind};

/// One painted roll, before validity judges it.
pub(super) struct Painted {
    pub terrain: Terrain,
    pub deploy_a: DeployZone,
    pub deploy_b: DeployZone,
    pub objective: Vec2,
    pub river_course: Option<RiverCourse>,
    pub placed_blocks: Vec<PlacedBlock>,
}

/// The tile canvas features paint on.
pub(super) struct Canvas {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) tiles: Vec<TerrainKind>,
    pub(super) heights: Vec<i8>,
}

impl Canvas {
    pub(super) fn new(width: usize, height: usize, fill: TerrainKind) -> Canvas {
        Canvas {
            width,
            height,
            tiles: vec![fill; width * height],
            heights: vec![0; width * height],
        }
    }

    pub(super) fn get(&self, x: i32, y: i32) -> Option<TerrainKind> {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            None
        } else {
            Some(self.tiles[y as usize * self.width + x as usize])
        }
    }

    pub(super) fn set(&mut self, x: i32, y: i32, kind: TerrainKind) {
        if let Some(tile) = self.tile_mut(x, y) {
            *tile = kind;
        }
    }

    pub(super) fn tile_mut(&mut self, x: i32, y: i32) -> Option<&mut TerrainKind> {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            None
        } else {
            Some(&mut self.tiles[y as usize * self.width + x as usize])
        }
    }

    pub(super) fn set_height(&mut self, x: i32, y: i32, level: i8) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.heights[y as usize * self.width + x as usize] = level;
        }
    }

    pub(super) fn height_at(&self, x: i32, y: i32) -> i8 {
        if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
            0
        } else {
            self.heights[y as usize * self.width + x as usize]
        }
    }

    /// Paints a disc where `over` accepts the ground already there.
    pub(super) fn disc(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        kind: TerrainKind,
        over: &dyn Fn(TerrainKind) -> bool,
    ) {
        let reach = radius.ceil() as i32;
        for y in cy as i32 - reach..=cy as i32 + reach {
            for x in cx as i32 - reach..=cx as i32 + reach {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                if dx * dx + dy * dy <= radius * radius && self.get(x, y).is_some_and(over) {
                    self.set(x, y, kind);
                }
            }
        }
    }
}

/// Ground a feature may paint over without erasing a stronger one.
pub(super) fn open_ground(kind: TerrainKind) -> bool {
    matches!(
        kind,
        TerrainKind::Grass
            | TerrainKind::Mud
            | TerrainKind::Forest
            | TerrainKind::Town
            | TerrainKind::Sand
            | TerrainKind::Snow
            | TerrainKind::Marsh
            | TerrainKind::Ruin
            | TerrainKind::AncientForest
    )
}

pub(super) fn below(dice: &mut Dice, n: usize) -> usize {
    if n <= 1 {
        0
    } else {
        (dice.range(0.0, n as f32) as usize).min(n - 1)
    }
}

pub(super) fn between(dice: &mut Dice, lo: f32, hi: f32) -> f32 {
    if hi <= lo { lo } else { dice.range(lo, hi) }
}

pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A winding centre line: control points every `step` rows, smoothly
/// interpolated, for a river or a ridge that bends instead of ruling
/// a straight stripe.
pub(super) struct CentreLine {
    points: Vec<f32>,
    step: f32,
}

impl CentreLine {
    pub(super) fn new(dice: &mut Dice, height: usize, centre: f32, wander: f32) -> CentreLine {
        CentreLine::drifting(dice, height, centre, centre, wander)
    }

    /// A line that enters at one place and leaves at another: a
    /// river that starts toward the west and ends toward the
    /// east, instead of ruling the same column top to bottom.
    pub(super) fn drifting(
        dice: &mut Dice,
        height: usize,
        from: f32,
        to: f32,
        wander: f32,
    ) -> CentreLine {
        let step = (height as f32 / 5.0).max(2.0);
        let count = (height as f32 / step).ceil() as usize + 1;
        let points = (0..count)
            .map(|i| {
                let t = i as f32 / (count - 1).max(1) as f32;
                lerp(from, to, t) + between(dice, -wander, wander)
            })
            .collect();
        CentreLine { points, step }
    }

    pub(super) fn at(&self, y: f32) -> f32 {
        let t = (y / self.step).clamp(0.0, (self.points.len() - 1) as f32);
        let i = (t as usize).min(self.points.len() - 2);
        let frac = t - i as f32;
        let smooth = frac * frac * (3.0 - 2.0 * frac);
        lerp(self.points[i], self.points[i + 1], smooth)
    }
}

/// A feature's course as a polyline in tile coordinates (a tile
/// centre is at half-integers): a river bending out a side, a ridge
/// running beside it. Crossings and passes stand at a share `u`
/// along its length, so the same placement rolls work whichever
/// way the course runs; painting brushes by distance to the line,
/// so width is measured across the course, not across the grid.
pub(super) struct Path {
    points: Vec<(f32, f32)>,
    /// Cumulative length at each point.
    lengths: Vec<f32>,
    total: f32,
}

impl Path {
    pub(super) fn empty() -> Path {
        Path {
            points: Vec::new(),
            lengths: Vec::new(),
            total: 0.0,
        }
    }

    pub(super) fn new(points: Vec<(f32, f32)>) -> Path {
        let mut lengths = Vec::with_capacity(points.len());
        let mut total = 0.0;
        for pair in points.windows(2) {
            lengths.push(total);
            total += dist(pair[0], pair[1]);
        }
        lengths.push(total);
        Path {
            points,
            lengths,
            total,
        }
    }

    pub(super) fn length(&self) -> f32 {
        self.total
    }

    /// The point a share `u` (0 to 1) along the course.
    pub(super) fn point_at(&self, u: f32) -> (f32, f32) {
        if self.points.is_empty() {
            return (0.0, 0.0);
        }
        let want = u.clamp(0.0, 1.0) * self.total;
        let i = self
            .lengths
            .partition_point(|length| *length < want)
            .saturating_sub(1)
            .min(self.points.len() - 2);
        let span = self.lengths[i + 1] - self.lengths[i];
        let t = if span > 0.0 {
            (want - self.lengths[i]) / span
        } else {
            0.0
        };
        (
            lerp(self.points[i].0, self.points[i + 1].0, t),
            lerp(self.points[i].1, self.points[i + 1].1, t),
        )
    }

    /// The direction of travel a share `u` along the course,
    /// smoothed over the neighbouring stretch so a crossing near
    /// a bend still squares itself to the water.
    pub(super) fn tangent_at(&self, u: f32) -> (f32, f32) {
        let back = self.point_at(u - 0.03);
        let ahead = self.point_at(u + 0.03);
        let (dx, dy) = (ahead.0 - back.0, ahead.1 - back.1);
        let length = (dx * dx + dy * dy).sqrt();
        if length > 0.0 {
            (dx / length, dy / length)
        } else {
            (0.0, 1.0)
        }
    }

    /// Distance from a place to the course, and the nearest point.
    pub(super) fn nearest(&self, at: (f32, f32)) -> (f32, (f32, f32)) {
        let mut best = (f32::INFINITY, at);
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let span = dx * dx + dy * dy;
            let t = if span > 0.0 {
                (((at.0 - a.0) * dx + (at.1 - a.1) * dy) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let near = (a.0 + dx * t, a.1 + dy * t);
            let distance = dist(at, near);
            if distance < best.0 {
                best = (distance, near);
            }
        }
        best
    }

    /// Whether the straight stretch `a` to `b` crosses the course.
    pub(super) fn crosses_segment(&self, a: (f32, f32), b: (f32, f32)) -> bool {
        self.points
            .windows(2)
            .any(|pair| segments_cross(a, b, pair[0], pair[1]))
    }

    /// The course's extent: west, east, south, north.
    pub(super) fn bounds(&self) -> (f32, f32, f32, f32) {
        self.points.iter().fold(
            (
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
            ),
            |(west, east, south, north), point| {
                (
                    west.min(point.0),
                    east.max(point.0),
                    south.min(point.1),
                    north.max(point.1),
                )
            },
        )
    }

    /// Every tile's distance to the course, capped at `cap`:
    /// samples every half tile brush a disc, so a painter reads
    /// width across the course in one pass over the grid.
    pub(super) fn distance_grid(&self, width: usize, height: usize, cap: f32) -> Vec<f32> {
        let mut grid = vec![cap; width * height];
        if self.points.is_empty() {
            return grid;
        }
        let steps = (self.total * 2.0).ceil().max(1.0) as usize;
        let reach = cap.ceil() as i32;
        for step in 0..=steps {
            let (cx, cy) = self.point_at(step as f32 / steps as f32);
            for y in cy.floor() as i32 - reach..=cy.floor() as i32 + reach {
                for x in cx.floor() as i32 - reach..=cx.floor() as i32 + reach {
                    if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                        continue;
                    }
                    let distance = dist((x as f32 + 0.5, y as f32 + 0.5), (cx, cy));
                    let cell = &mut grid[y as usize * width + x as usize];
                    if distance < *cell {
                        *cell = distance;
                    }
                }
            }
        }
        grid
    }
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}

fn segments_cross(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> bool {
    let side = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let (s1, s2) = (side(a, b, c), side(a, b, d));
    let (s3, s4) = (side(c, d, a), side(c, d, b));
    s1 * s2 < 0.0 && s3 * s4 < 0.0
}

/// Tiles a brushed path covers: samples along each segment, bowed
/// sideways between waypoints so a road or corridor winds, with the
/// brush radius deciding its width. Waypoints themselves are exact,
/// so a road routed to a bridge arrives at the bridge.
pub(super) fn path_tiles(
    waypoints: &[(f32, f32)],
    bow: f32,
    phase: f32,
    radius: f32,
    canvas: &Canvas,
) -> Vec<(usize, usize)> {
    let mut covered = vec![false; canvas.width * canvas.height];
    let mut out = Vec::new();
    for pair in waypoints.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = (dx * dx + dy * dy).sqrt();
        let steps = (length * 3.0).ceil().max(1.0) as usize;
        let side = if length > 0.0 {
            (-(b.1 - a.1) / length, (b.0 - a.0) / length)
        } else {
            (0.0, 0.0)
        };
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let bowed = bow
                * crate::maths::sin(std::f32::consts::PI * t)
                * crate::maths::sin(phase + t * 4.0);
            let cx = lerp(a.0, b.0, t) + side.0 * bowed;
            let cy = lerp(a.1, b.1, t) + side.1 * bowed;
            let reach = radius.ceil() as i32;
            for y in cy.round() as i32 - reach..=cy.round() as i32 + reach {
                for x in cx.round() as i32 - reach..=cx.round() as i32 + reach {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    if dx * dx + dy * dy <= radius * radius + 0.01
                        && x >= 0
                        && y >= 0
                        && (x as usize) < canvas.width
                        && (y as usize) < canvas.height
                    {
                        let i = y as usize * canvas.width + x as usize;
                        if !covered[i] {
                            covered[i] = true;
                            out.push((x as usize, y as usize));
                        }
                    }
                }
            }
        }
    }
    out
}

/// Paints one roll. Deterministic in `seed` and `spec`.
pub(super) fn paint(spec: &BattlefieldSpec, rows: &TerrainTuning, seed: u64) -> Painted {
    let (width, height) = spec.tile_dims(rows);
    let ask = Ask::of(spec, rows);
    let mut dice = Dice::new(seed);
    let base = if ask.interior {
        TerrainKind::CavernWall
    } else {
        ask.base
    };
    let mut canvas = Canvas::new(width, height, base);
    let mut anchors = anchors(rows, &ask, width, height, &mut dice);
    paint_features(&mut canvas, &mut dice, &ask, &mut anchors);
    super::finish::fill_sealed_pockets(&mut canvas, rows, &anchors, ask.interior);
    // Landscape blocks stand on the finished ground, clear of the
    // road's route; the road then runs, and entrances join it.
    let placement = blocks::place(&mut canvas, &mut dice, &ask, &anchors, spec, rows);
    if ask.road {
        super::finish::road(&mut canvas, &mut dice, &anchors, ask.town > 0.03);
    }
    blocks::connect_entrances(&mut canvas, &placement.entrances, anchors.objective, rows);
    super::finish::clear_spawn(&mut canvas, anchors.deploy_a, &ask);
    super::finish::clear_spawn(&mut canvas, anchors.deploy_b, &ask);
    super::finish::clear_objective(&mut canvas, anchors.objective, &ask);

    let tile = rows.tile_metres;
    let (w, h) = (width as f32, height as f32);
    let place = |tile_xy: (i32, i32)| {
        Vec2::new(
            (tile_xy.0 as f32 + 0.5 - w / 2.0) * tile,
            (tile_xy.1 as f32 + 0.5 - h / 2.0) * tile,
        )
    };
    let radius = (spec.size.0.min(spec.size.1) * 0.12).clamp(4.0, 10.0);
    let terrain = Terrain::from_tiles(tile, width, height, canvas.tiles, canvas.heights)
        .unwrap_or_else(|_| Terrain::new(tile, width, height, base));
    Painted {
        terrain,
        deploy_a: DeployZone {
            center: place(anchors.deploy_a),
            radius,
        },
        deploy_b: DeployZone {
            center: place(anchors.deploy_b),
            radius,
        },
        objective: place(anchors.objective),
        river_course: anchors.course,
        placed_blocks: placement.placed,
    }
}

/// The feature order: ground and cover first, then the river cuts
/// through, crossings restore it, walls last among obstacles. The
/// road and the clearing run after, in `finish`.
fn paint_features(canvas: &mut Canvas, dice: &mut Dice, ask: &Ask, anchors: &mut Anchors) {
    let small = (canvas.width as f32).min(canvas.height as f32);
    if ask.interior {
        let chambers =
            super::features::carve_cavern(canvas, dice, anchors.deploy_a, anchors.deploy_b);
        anchors.deploy_a = chambers.0;
        anchors.deploy_b = chambers.1;
        anchors.objective = chambers.2;
        if ask.forest > 0.0 {
            super::features::forest(canvas, dice, ask.forest, ask.cover_kind, true, true);
        }
        if ask.town > 0.03 {
            let centre = (anchors.objective.0 as f32, anchors.objective.1 as f32);
            let radius = anchors.town_radius.min(small * 0.22);
            super::features::town(canvas, dice, centre, radius, ask.town, ask, anchors);
        }
        if ask.mountain > 0.05 {
            super::features::rock_pillars(canvas, dice, ask.mountain);
        }
    } else {
        if let Some(kind) = ask.transition {
            super::features::transition(canvas, dice, kind, anchors.gradient_west);
        }
        super::features::mud_patches(canvas, dice, ask.patch);
        for &(kind, density) in ask.scatter {
            super::features::scatter(canvas, dice, kind, density);
        }
        if ask.forest > 0.0 {
            super::features::forest(
                canvas,
                dice,
                ask.forest,
                ask.cover_kind,
                false,
                anchors.gradient_west,
            );
        }
        if ask.mountain > 0.05 {
            super::features::mountain(
                canvas,
                dice,
                &anchors.ridge_path,
                anchors.pass_u,
                ask.mountain,
                ask.floor,
            );
        }
        match ask.layout {
            Layout::Centre => {}
            Layout::Coast => super::features::coast(canvas, dice, anchors),
            Layout::Ledge => super::features::ledge(canvas, dice, ask.floor, anchors.wall_y),
            Layout::Canyon => super::features::canyon(canvas, dice),
        }
        if let Some((kind, count)) = ask.channels {
            super::features::channels(canvas, dice, kind, count, anchors.objective.1);
        }
        if ask.town > 0.03 {
            super::features::town(
                canvas,
                dice,
                anchors.town_center,
                anchors.town_radius,
                ask.town,
                ask,
                anchors,
            );
        }
    }
    if let Some(river) = &ask.river {
        // The grove or lake the course ends in first, so the river
        // cuts into it and the crossings restore their decks over
        // its rim.
        if let Some(terminal) = &anchors.terminal {
            super::features::terminal(canvas, terminal, ask);
        }
        super::features::river_paint(
            canvas,
            &anchors.river_path,
            anchors.river_half,
            ask.interior,
        );
        if river.bridge {
            for &bridge_u in &anchors.bridge_us {
                super::features::crossing(
                    canvas,
                    &anchors.river_path,
                    bridge_u,
                    anchors.river_half,
                    TerrainKind::Bridge,
                    2,
                    ask,
                );
            }
        }
        if river.ford {
            super::features::crossing(
                canvas,
                &anchors.river_path,
                anchors.ford_u,
                anchors.river_half,
                TerrainKind::Shallow,
                3,
                ask,
            );
        }
    }
    if ask.walls {
        super::features::walls(canvas, dice, ask, anchors);
    }
}
