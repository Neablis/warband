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

mod ask;

use super::locale::Layout;
use super::{BattlefieldSpec, DeployZone};
use crate::dice::Dice;
use crate::terrain::{Terrain, TerrainKind};
use crate::tuning::TerrainTuning;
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
        let step = (height as f32 / 5.0).max(2.0);
        let count = (height as f32 / step).ceil() as usize + 1;
        let points = (0..count)
            .map(|_| centre + between(dice, -wander, wander))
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

/// Where one roll's features sit, decided before any painting, in a
/// fixed dice order: crossings, pass, town, deployments, objective.
pub(super) struct Anchors {
    pub(super) river_line: CentreLine,
    pub(super) ridge_line: CentreLine,
    pub(super) bridge_y: f32,
    pub(super) ford_y: f32,
    pub(super) pass_y: f32,
    pub(super) town_center: (f32, f32),
    pub(super) town_radius: f32,
    pub(super) river_half: f32,
    pub(super) deploy_a: (i32, i32),
    pub(super) deploy_b: (i32, i32),
    pub(super) objective: (i32, i32),
    /// Coast layout: which flank the water holds, and the nominal
    /// shoreline column the beach band follows.
    pub(super) water_west: bool,
    pub(super) shore_x: f32,
}

fn anchors(
    rows: &TerrainTuning,
    ask: &Ask,
    width: usize,
    height: usize,
    dice: &mut Dice,
) -> Anchors {
    let (w, h) = (width as f32, height as f32);
    let river_line = CentreLine::new(dice, height, w / 2.0, w * 0.07);
    let ridge_line = CentreLine::new(dice, height, w / 2.0, w * 0.05);
    let margin = (h * 0.18).clamp(2.0, h * 0.4);
    let bridge_y = between(dice, h * 0.38, h * 0.62);
    let ford_side = if dice.chance(0.5) { 1.0 } else { -1.0 };
    let ford_y = if ask.river.is_some_and(|r| r.bridge && r.ford) {
        (bridge_y + ford_side * h * 0.28).clamp(margin, h - margin)
    } else {
        between(dice, h * 0.38, h * 0.62)
    };
    // The pass meets the crossing, so a river through a ridge can
    // still be crossed where the road goes.
    let pass_y = match ask.river {
        Some(river) if river.bridge => bridge_y,
        Some(river) if river.ford => ford_y,
        _ => between(dice, h * 0.38, h * 0.62),
    };
    let town_radius = (0.16 + 0.22 * ask.town) * w.min(h);
    let town_side = if dice.chance(0.5) { 1.0 } else { -1.0 };
    let river_half = ask
        .river
        .map_or(0.0, |r| (r.width_metres / rows.tile_metres) / 2.0);
    let town_cx = if ask.river.is_some() {
        (w / 2.0 + town_side * (river_half + town_radius * 0.75 + 2.0)).clamp(3.0, w - 4.0)
    } else {
        (w / 2.0 + between(dice, -w * 0.1, w * 0.1)).clamp(3.0, w - 4.0)
    };
    let mut town_center = (
        town_cx,
        (h / 2.0 + between(dice, -h * 0.14, h * 0.14)).clamp(3.0, h - 4.0),
    );
    // Deployment a quarter in from each side, pushed out of a wide
    // river's reach; the objective is the feature worth holding.
    let mut deploy_a = ((w * 0.22) as i32, (h / 2.0) as i32);
    let mut deploy_b = ((w * 0.78) as i32, (h / 2.0) as i32);
    if ask.river.is_some() {
        let west_bank = (0..height)
            .map(|y| river_line.at(y as f32))
            .fold(w, f32::min)
            - river_half;
        let east_bank = (0..height)
            .map(|y| river_line.at(y as f32))
            .fold(0.0, f32::max)
            + river_half;
        deploy_a.0 = deploy_a.0.min(west_bank as i32 - 4).max(2);
        deploy_b.0 = deploy_b.0.max(east_bank as i32 + 4).min(width as i32 - 3);
    }
    let mut objective = match ask.river {
        Some(river) if river.bridge => (river_line.at(bridge_y) as i32, bridge_y as i32),
        Some(river) if river.ford => (river_line.at(ford_y) as i32, ford_y as i32),
        _ if ask.town > 0.03 => (town_center.0 as i32, town_center.1 as i32),
        _ if ask.mountain > 0.05 => (ridge_line.at(pass_y) as i32, pass_y as i32),
        _ => (
            (w / 2.0 + between(dice, -w * 0.06, w * 0.06)) as i32,
            (h / 2.0 + between(dice, -h * 0.1, h * 0.1)) as i32,
        ),
    };
    // Layouts place deployments and the objective by their ground.
    // Centre spends no dice here, so old fields anchor as before.
    let mut water_west = true;
    let shore_x = w * 0.20;
    match ask.layout {
        Layout::Centre => {}
        Layout::Coast => {
            water_west = dice.chance(0.5);
            let inland = |from_shore: f32| {
                if water_west {
                    shore_x + from_shore
                } else {
                    w - 1.0 - shore_x - from_shore
                }
            };
            deploy_a = (inland(5.0) as i32, (h / 2.0) as i32);
            deploy_b = (
                if water_west { w * 0.82 } else { w * 0.18 } as i32,
                (h / 2.0) as i32,
            );
            if ask.town > 0.03 {
                town_center.0 = inland(town_radius * 0.75).clamp(3.0, w - 4.0);
                objective = (town_center.0 as i32, town_center.1 as i32);
            } else {
                objective = (inland(w * 0.20) as i32, (h / 2.0) as i32);
            }
        }
        Layout::Ledge => {
            deploy_a = ((w * 0.22) as i32, (h * 0.32) as i32);
            deploy_b = ((w * 0.78) as i32, (h * 0.32) as i32);
            objective = ((w / 2.0) as i32, (h * 0.80) as i32);
            if ask.town > 0.03 {
                town_center = (objective.0 as f32, objective.1 as f32);
            }
        }
        Layout::Canyon => {
            deploy_a = ((w * 0.14) as i32, (h / 2.0) as i32);
            deploy_b = ((w * 0.86) as i32, (h / 2.0) as i32);
            objective = ((w / 2.0) as i32, (h / 2.0) as i32);
            if ask.town > 0.03 {
                town_center = (w / 2.0, h / 2.0);
            }
        }
    }
    Anchors {
        river_line,
        ridge_line,
        bridge_y,
        ford_y,
        pass_y,
        town_center,
        town_radius,
        river_half,
        deploy_a,
        deploy_b,
        objective,
        water_west,
        shore_x,
    }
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
            super::features::forest(canvas, dice, ask.forest, ask.cover_kind, true);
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
        super::features::mud_patches(canvas, dice, ask.patch);
        for &(kind, density) in ask.scatter {
            super::features::scatter(canvas, dice, kind, density);
        }
        if ask.forest > 0.0 {
            super::features::forest(canvas, dice, ask.forest, ask.cover_kind, false);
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
            Layout::Ledge => super::features::ledge(canvas, dice, ask.floor),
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
            super::features::crossing(
                canvas,
                &anchors.river_line,
                anchors.bridge_y,
                anchors.river_half,
                TerrainKind::Bridge,
                2,
                ask,
            );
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
