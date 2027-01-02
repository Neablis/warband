//! Where one roll's features sit, decided before any painting:
//! the seed-placed anchors every painter reads.

use super::super::RiverCourse;
use super::super::locale::Layout;
use super::course::{Shape, Terminal, ridge_shape, river_shape};
use super::{Ask, CentreLine, Path, below, between};
use crate::dice::Dice;
use crate::tuning::TerrainTuning;

/// Where one roll's features sit, decided before any painting, in a
/// fixed dice order: course, lines, crossings, pass, town,
/// deployments, objective.
pub(in crate::battlefield) struct Anchors {
    /// The concrete course the river runs; `None` with no river.
    pub(in crate::battlefield) course: Option<RiverCourse>,
    pub(in crate::battlefield) river_path: Path,
    pub(in crate::battlefield) ridge_path: Path,
    /// Every bridge's share along the river; the objective stands
    /// on one of them, the road makes for that one.
    pub(in crate::battlefield) bridge_us: Vec<f32>,
    pub(in crate::battlefield) ford_u: f32,
    /// The pass's share along the ridge.
    pub(in crate::battlefield) pass_u: f32,
    /// The crossing the objective stands on — point and tangent —
    /// so the road can approach it squarely from either bank.
    pub(in crate::battlefield) crossing: Option<((f32, f32), (f32, f32))>,
    pub(in crate::battlefield) terminal: Option<Terminal>,
    pub(in crate::battlefield) town_center: (f32, f32),
    pub(in crate::battlefield) town_radius: f32,
    pub(in crate::battlefield) river_half: f32,
    pub(in crate::battlefield) deploy_a: (i32, i32),
    pub(in crate::battlefield) deploy_b: (i32, i32),
    pub(in crate::battlefield) objective: (i32, i32),
    /// Coast layout: which flank the water holds, and the nominal
    /// shoreline column the beach band follows.
    pub(in crate::battlefield) water_west: bool,
    pub(in crate::battlefield) shore_x: f32,
    /// Ledge layout: the row the shelf wall stands on.
    pub(in crate::battlefield) wall_y: i32,
    /// Which flank cover and a transition biome gather toward:
    /// the forest thins away from it, the neighbour biome fades
    /// in from it. Against a ridge, it is the ridge's flank, so
    /// the forest runs up against the mountain.
    pub(in crate::battlefield) gradient_west: bool,
    /// Mean place of the river and mean column of the ridge, for
    /// features that stand offset from them (wall lines).
    pub(in crate::battlefield) river_center: (f32, f32),
    pub(in crate::battlefield) ridge_centre: f32,
}

/// The course one roll runs. A pinned course is the author's and
/// costs no dice, so a pinned north–south field rolls exactly as
/// it did before courses existed. `Seed` resolves here:
/// north–south stays the common course, the rest share the
/// remainder. A cavern stream runs north–south through the
/// chambers whatever was asked — the chambers are west and east,
/// and the stream crosses them.
fn resolve_course(dice: &mut Dice, ask: &Ask) -> Option<RiverCourse> {
    let river = ask.river?;
    if ask.interior {
        return Some(RiverCourse::NorthSouth);
    }
    Some(match river.course {
        RiverCourse::Seed => {
            let roll = between(dice, 0.0, 1.0);
            if roll < 0.40 {
                RiverCourse::NorthSouth
            } else if roll < 0.55 {
                RiverCourse::EastWest
            } else if roll < 0.70 {
                RiverCourse::Bend
            } else if roll < 0.85 {
                RiverCourse::ToForest
            } else {
                RiverCourse::ToLake
            }
        }
        pinned => pinned,
    })
}

/// Crossing shares along the river for one roll: every bridge, the
/// one the objective stands on, and the ford clear of them all.
/// Shares, not rows, so the same rolls place crossings on a river
/// running any way; terminal courses keep crossings clear of the
/// grove or lake the river ends in.
fn crossings(
    dice: &mut Dice,
    ask: &Ask,
    course: Option<RiverCourse>,
    path_length: f32,
) -> (Vec<f32>, f32, f32) {
    // One bridge anywhere along the river, or two — one toward
    // each end. The spec may pin the count; the seed always
    // places them.
    let bridge_count = match ask.river {
        Some(river) if river.bridge && river.bridges > 0 => river.bridges as usize,
        Some(river) if river.bridge => {
            if dice.chance(0.45) {
                2
            } else {
                1
            }
        }
        _ => 0,
    };
    let terminal = matches!(course, Some(RiverCourse::ToForest | RiverCourse::ToLake));
    let scale = if terminal { 0.80 } else { 1.0 };
    let bridge_us: Vec<f32> = match bridge_count {
        0 => Vec::new(),
        1 => vec![between(dice, 0.16, 0.84) * scale],
        2 => vec![
            between(dice, 0.14, 0.38) * scale,
            between(dice, 0.62, 0.86) * scale,
        ],
        _ => vec![
            between(dice, 0.12, 0.30) * scale,
            between(dice, 0.42, 0.58) * scale,
            between(dice, 0.70, 0.88) * scale,
        ],
    };
    let bridge_u = if bridge_us.is_empty() {
        0.5
    } else {
        bridge_us[below(dice, bridge_us.len())]
    };
    // The ford stands clear of every bridge — at least a share of
    // the course and at least seven tiles of it — so the crossings
    // are separate decisions, not one wide one. Where the first
    // roll lands too close, the clearest share on a fixed grid
    // wins, so separation holds on short terminal courses too.
    let hi = 0.86 * scale;
    let min_sep = (7.0 / path_length.max(1.0)).clamp(0.18, 0.30);
    let mut ford_u = between(dice, 0.14, 0.86) * scale;
    if bridge_us
        .iter()
        .any(|bridge| (ford_u - bridge).abs() < min_sep)
    {
        let mut best = (ford_u, f32::NEG_INFINITY);
        let mut step = 0;
        while step <= 40 {
            let candidate = 0.10 + (hi - 0.10) * step as f32 / 40.0;
            let clear = bridge_us
                .iter()
                .map(|bridge| (candidate - bridge).abs())
                .fold(f32::INFINITY, f32::min);
            if clear > best.1 {
                best = (candidate, clear);
            }
            step += 1;
        }
        ford_u = best.0;
    }
    (bridge_us, bridge_u, ford_u)
}

/// The base river and ridge lines for one roll, with their mean
/// columns: both off centre and drifting, the ridge beside the
/// river when both are asked for. Rolled whatever the course, in
/// the order they always were, so a north–south field — pinned or
/// resolved — keeps its old rolls; the other courses build their
/// paths from fresh rolls after these.
fn lines(
    dice: &mut Dice,
    ask: &Ask,
    width: usize,
    height: usize,
    river_half: f32,
) -> (CentreLine, CentreLine, f32, f32) {
    let w = width as f32;
    // The river's mean column: off centre by the seed, but never
    // so far that a bank has no room to deploy on. It drifts
    // across the field as it runs, entering on one side of its
    // mean and leaving on the other.
    let bank_room = river_half + 8.0;
    let river_centre = between(dice, w * 0.36, w * 0.64).clamp(bank_room, w - bank_room);
    let drift = between(dice, -w * 0.10, w * 0.10);
    let river_line = CentreLine::drifting(
        dice,
        height,
        (river_centre - drift).clamp(bank_room - 2.0, w - bank_room + 2.0),
        (river_centre + drift).clamp(bank_room - 2.0, w - bank_room + 2.0),
        w * 0.05,
    );
    // The ridge: beside the river when both are asked for, so the
    // river runs parallel to the mountain with ground between
    // them; otherwise its own off-centre line.
    let ridge_centre = if ask.river.is_some() && ask.mountain > 0.05 {
        let side = if river_centre <= w / 2.0 { 1.0 } else { -1.0 };
        (river_centre + side * between(dice, w * 0.20, w * 0.30)).clamp(w * 0.16, w * 0.84)
    } else {
        between(dice, w * 0.34, w * 0.66)
    };
    let ridge_drift = between(dice, -w * 0.06, w * 0.06);
    let ridge_line = CentreLine::drifting(
        dice,
        height,
        (ridge_centre - ridge_drift).clamp(3.0, w - 4.0),
        (ridge_centre + ridge_drift).clamp(3.0, w - 4.0),
        w * 0.04,
    );
    (river_line, ridge_line, river_centre, ridge_centre)
}

/// Where the town stands: offset from the river onto one bank,
/// whichever way the river runs, then pushed clear of the water
/// if the roll still puts it in the current.
fn town_center(
    dice: &mut Dice,
    course: Option<RiverCourse>,
    shape: Option<&Shape>,
    river_center: (f32, f32),
    river_half: f32,
    town_radius: f32,
    dims: (usize, usize),
) -> (f32, f32) {
    let (w, h) = (dims.0 as f32, dims.1 as f32);
    let side = if dice.chance(0.5) { 1.0 } else { -1.0 };
    let mut center = match (course, shape) {
        (Some(RiverCourse::EastWest | RiverCourse::ToLake), Some(shape)) => (
            between(dice, w * 0.26, w * 0.74).clamp(3.0, w - 4.0),
            (shape.centre.1 + side * (river_half + town_radius * 0.75 + 2.0)).clamp(3.0, h - 4.0),
        ),
        (Some(RiverCourse::Bend), _) if side > 0.0 => (
            between(dice, w * 0.62, w * 0.84),
            between(dice, h * 0.62, h * 0.84),
        ),
        (Some(RiverCourse::Bend), _) => (
            between(dice, w * 0.16, w * 0.34),
            between(dice, h * 0.16, h * 0.34),
        ),
        _ => {
            let cx = if course.is_some() {
                (river_center.0 + side * (river_half + town_radius * 0.75 + 2.0))
                    .clamp(3.0, w - 4.0)
            } else {
                between(dice, w * 0.30, w * 0.70).clamp(3.0, w - 4.0)
            };
            (cx, between(dice, h * 0.26, h * 0.74).clamp(3.0, h - 4.0))
        }
    };
    if let Some(shape) = shape {
        let (distance, near) = shape.path.nearest(center);
        let clear = river_half + 2.0;
        if distance < clear && distance > 0.01 {
            let push = (clear - distance) / distance;
            center.0 = (center.0 + (center.0 - near.0) * push).clamp(3.0, w - 4.0);
            center.1 = (center.1 + (center.1 - near.1) * push).clamp(3.0, h - 4.0);
        }
    }
    center
}

/// Deployments on opposite sides of the course, at independently
/// rolled places, pushed out of the water's reach so spawn
/// clearing never notches a crossing into the bank.
fn deployments(
    dice: &mut Dice,
    course: Option<RiverCourse>,
    shape: Option<&Shape>,
    river_half: f32,
    width: usize,
    height: usize,
) -> ((i32, i32), (i32, i32)) {
    let (w, h) = (width as f32, height as f32);
    let bounds = shape.map(|shape| shape.path.bounds());
    match course {
        Some(RiverCourse::EastWest) => {
            let (_, _, south, north) = bounds.unwrap_or((0.0, w, h / 2.0, h / 2.0));
            let a = (
                between(dice, w * 0.34, w * 0.66) as i32,
                ((h * 0.22) as i32)
                    .min((south - river_half) as i32 - 4)
                    .max(2),
            );
            let b = (
                between(dice, w * 0.34, w * 0.66) as i32,
                ((h * 0.78) as i32)
                    .max((north + river_half) as i32 + 4)
                    .min(height as i32 - 3),
            );
            (a, b)
        }
        Some(RiverCourse::Bend) => {
            let (x0, bend_y) = shape
                .and_then(|shape| shape.bend)
                .unwrap_or((w * 0.38, h * 0.45));
            // Outside the bend, south-west; inside it, north-east.
            let a = (
                (between(dice, w * 0.14, w * 0.26) as i32)
                    .min((x0 - river_half) as i32 - 4)
                    .max(2),
                (between(dice, h * 0.16, h * 0.30) as i32)
                    .min((bend_y - river_half) as i32 - 4)
                    .max(2),
            );
            let b = (
                (between(dice, w * 0.74, w * 0.86) as i32)
                    .max((x0 + river_half) as i32 + 4)
                    .min(width as i32 - 3),
                (between(dice, h * 0.70, h * 0.84) as i32)
                    .max((bend_y + river_half) as i32 + 4)
                    .min(height as i32 - 3),
            );
            (a, b)
        }
        Some(RiverCourse::ToLake) => {
            let a = (
                between(dice, w * 0.24, w * 0.44) as i32,
                between(dice, h * 0.14, h * 0.24) as i32,
            );
            let b = (
                between(dice, w * 0.24, w * 0.44) as i32,
                between(dice, h * 0.76, h * 0.86) as i32,
            );
            (a, b)
        }
        _ => {
            // West and east, at heights the seed picks
            // independently — the armies need not face each other
            // across a mirror line. A wide or offset river pushes
            // its bank's deployment out of the water's reach.
            let mut a = ((w * 0.22) as i32, between(dice, h * 0.34, h * 0.66) as i32);
            let mut b = ((w * 0.78) as i32, between(dice, h * 0.34, h * 0.66) as i32);
            if let Some((west, east, _, _)) = bounds {
                a.0 = a.0.min((west - river_half) as i32 - 4).max(2);
                b.0 =
                    b.0.max((east + river_half) as i32 + 4)
                        .min(width as i32 - 3);
            }
            (a, b)
        }
    }
}

/// Layouts place deployments and the objective by their ground,
/// at seed-rolled depths and heights rather than fixed shares —
/// where no river has already placed them by its course.
struct LayoutPlaces {
    water_west: bool,
    town_center: (f32, f32),
    deploy_a: (i32, i32),
    deploy_b: (i32, i32),
    objective: (i32, i32),
}

fn layout_anchors(
    dice: &mut Dice,
    ask: &Ask,
    dims: (f32, f32),
    shore_x: f32,
    wall_y: i32,
    town_radius: f32,
    places: &mut LayoutPlaces,
) {
    let (w, h) = dims;
    let LayoutPlaces {
        water_west,
        town_center,
        deploy_a,
        deploy_b,
        objective,
    } = places;
    match ask.layout {
        Layout::Centre => {}
        Layout::Coast => {
            *water_west = dice.chance(0.5);
            let inland = |from_shore: f32| {
                if *water_west {
                    shore_x + from_shore
                } else {
                    w - 1.0 - shore_x - from_shore
                }
            };
            *deploy_a = (inland(5.0) as i32, between(dice, h * 0.34, h * 0.66) as i32);
            *deploy_b = (
                if *water_west { w * 0.82 } else { w * 0.18 } as i32,
                between(dice, h * 0.34, h * 0.66) as i32,
            );
            if ask.town > 0.03 {
                town_center.0 = inland(town_radius * 0.75).clamp(3.0, w - 4.0);
                *objective = (town_center.0 as i32, town_center.1 as i32);
            } else {
                *objective = (
                    inland(w * 0.20) as i32,
                    between(dice, h * 0.32, h * 0.68) as i32,
                );
            }
        }
        Layout::Ledge => {
            *deploy_a = (
                (w * 0.22) as i32,
                (wall_y as f32 - h * between(dice, 0.24, 0.38)) as i32,
            );
            *deploy_b = (
                (w * 0.78) as i32,
                (wall_y as f32 - h * between(dice, 0.24, 0.38)) as i32,
            );
            *objective = (
                between(dice, w * 0.36, w * 0.64) as i32,
                (wall_y as f32 + h * between(dice, 0.10, 0.20)).min(h - 3.0) as i32,
            );
            if ask.town > 0.03 {
                *town_center = (objective.0 as f32, objective.1 as f32);
            }
        }
        Layout::Canyon => {
            *deploy_a = ((w * 0.14) as i32, between(dice, h * 0.36, h * 0.64) as i32);
            *deploy_b = ((w * 0.86) as i32, between(dice, h * 0.36, h * 0.64) as i32);
            *objective = (
                between(dice, w * 0.40, w * 0.60) as i32,
                between(dice, h * 0.38, h * 0.62) as i32,
            );
            if ask.town > 0.03 {
                *town_center = (objective.0 as f32, objective.1 as f32);
            }
        }
    }
}

pub(super) fn anchors(
    rows: &TerrainTuning,
    ask: &Ask,
    width: usize,
    height: usize,
    dice: &mut Dice,
) -> Anchors {
    let (w, h) = (width as f32, height as f32);
    let river_half = ask
        .river
        .map_or(0.0, |r| (r.width_metres / rows.tile_metres) / 2.0);
    let course = resolve_course(dice, ask);
    let (river_line, ridge_line, river_centre, ridge_centre) =
        lines(dice, ask, width, height, river_half);
    let shape = course.map(|course| {
        river_shape(
            dice,
            course,
            &river_line,
            river_centre,
            width,
            height,
            river_half,
        )
    });
    let (ridge_path, pass_range) =
        ridge_shape(dice, course, shape.as_ref(), &ridge_line, width, height);
    let path_length = shape.as_ref().map_or(h, |shape| shape.path.length());
    let (bridge_us, bridge_u, ford_u) = crossings(dice, ask, course, path_length);
    let pass_u = between(dice, pass_range.0, pass_range.1);
    let town_radius = (0.16 + 0.22 * ask.town) * w.min(h);
    let river_center = shape
        .as_ref()
        .map_or((river_centre, h / 2.0), |shape| shape.centre);
    let mut town_center = town_center(
        dice,
        course,
        shape.as_ref(),
        river_center,
        river_half,
        town_radius,
        (width, height),
    );
    let (mut deploy_a, mut deploy_b) =
        deployments(dice, course, shape.as_ref(), river_half, width, height);
    // The objective stands on a chosen crossing where the river
    // offers one; the town, the pass and the open field follow.
    let crossing_u = match ask.river {
        Some(river) if river.bridge => Some(bridge_u),
        Some(river) if river.ford => Some(ford_u),
        _ => None,
    };
    let crossing = crossing_u.and_then(|u| {
        shape
            .as_ref()
            .map(|shape| (shape.path.point_at(u), shape.path.tangent_at(u)))
    });
    let mut objective = match crossing {
        Some((point, _)) => (point.0.floor() as i32, point.1.floor() as i32),
        _ if ask.town > 0.03 => (town_center.0 as i32, town_center.1 as i32),
        _ if ask.mountain > 0.05 => {
            let point = ridge_path.point_at(pass_u);
            (point.0.floor() as i32, point.1.floor() as i32)
        }
        _ => (
            between(dice, w * 0.38, w * 0.62) as i32,
            between(dice, h * 0.30, h * 0.70) as i32,
        ),
    };
    // Cover and a transition biome gather toward one flank. With a
    // north–south ridge, that flank is the ridge's, so forest runs
    // up against the mountain and thins away from it.
    let gradient_west = if ask.mountain > 0.05
        && matches!(
            course,
            None | Some(RiverCourse::NorthSouth | RiverCourse::ToForest)
        ) {
        ridge_centre < w / 2.0
    } else {
        dice.chance(0.5)
    };
    // Layouts place deployments and the objective by their ground,
    // at seed-rolled depths and heights rather than fixed shares —
    // where no river has already placed them by its course.
    let mut water_west = true;
    let shore_x = between(dice, w * 0.14, w * 0.30);
    let wall_y = between(dice, h * 0.54, h * 0.72).round() as i32;
    if course.is_none() {
        let mut places = LayoutPlaces {
            water_west,
            town_center,
            deploy_a,
            deploy_b,
            objective,
        };
        layout_anchors(dice, ask, (w, h), shore_x, wall_y, town_radius, &mut places);
        water_west = places.water_west;
        town_center = places.town_center;
        deploy_a = places.deploy_a;
        deploy_b = places.deploy_b;
        objective = places.objective;
    }
    let (river_path, terminal, river_center) = match shape {
        Some(shape) => (shape.path, shape.terminal, shape.centre),
        None => (Path::empty(), None, river_center),
    };
    Anchors {
        course,
        river_path,
        ridge_path,
        bridge_us,
        ford_u,
        pass_u,
        crossing,
        terminal,
        town_center,
        town_radius,
        river_half,
        deploy_a,
        deploy_b,
        objective,
        water_west,
        shore_x,
        wall_y,
        gradient_west,
        river_center,
        ridge_centre,
    }
}
