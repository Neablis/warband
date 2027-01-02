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

use super::locale::Layout;
use super::{BattlefieldSpec, DeployZone};
use crate::dice::Dice;
use crate::terrain::{Terrain, TerrainKind};
use crate::tuning::TerrainTuning;
pub(super) use anchors::Anchors;
use anchors::anchors;
pub(super) use ask::Ask;

/// One painted roll, before validity judges it.
pub(super) struct Painted {
    pub terrain: Terrain,
    pub deploy_a: DeployZone,
    pub deploy_b: DeployZone,
    pub objective: Vec2,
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
    if ask.road {
        super::finish::road(&mut canvas, &mut dice, &anchors, ask.town > 0.03);
    }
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
                &anchors.ridge_line,
                anchors.pass_y,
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
        super::features::river_paint(
            canvas,
            &anchors.river_line,
            anchors.river_half,
            ask.interior,
        );
        if river.bridge {
            for &bridge_y in &anchors.bridge_ys {
                super::features::crossing(
                    canvas,
                    &anchors.river_line,
                    bridge_y,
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
                &anchors.river_line,
                anchors.ford_y,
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
