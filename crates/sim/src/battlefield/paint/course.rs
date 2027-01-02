//! A river course's shape and the ridge that runs beside it:
//! paths built from the seed's rolls, before any painting.

use super::super::RiverCourse;
use super::{CentreLine, Path, between, lerp};
use crate::dice::Dice;

/// What a terminal course ends in: the grove a ToForest river
/// runs into, the lake a ToLake river feeds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::battlefield) enum TerminalKind {
    Grove,
    Lake,
}

pub(in crate::battlefield) struct Terminal {
    pub(in crate::battlefield) kind: TerminalKind,
    pub(in crate::battlefield) center: (f32, f32),
    pub(in crate::battlefield) radius: f32,
}

/// One course's shape: its path, its mean place, what it ends in,
/// and for a bend, where it turns.
pub(super) struct Shape {
    pub(super) path: Path,
    pub(super) centre: (f32, f32),
    pub(super) terminal: Option<Terminal>,
    pub(super) bend: Option<(f32, f32)>,
}

/// A north–south centre line as a path, running off both edges so
/// the water holds the edge rows.
fn north_south_path(line: &CentreLine, height: usize) -> Path {
    Path::new(
        (-2..=height as i32 + 1)
            .map(|y| (line.at(y as f32), y as f32 + 0.5))
            .collect(),
    )
}

/// An east–west centre line as a path, off both edges.
fn east_west_path(line: &CentreLine, width: usize) -> Path {
    Path::new(
        (-2..=width as i32 + 1)
            .map(|x| (x as f32 + 0.5, line.at(x as f32)))
            .collect(),
    )
}

pub(super) fn river_shape(
    dice: &mut Dice,
    course: RiverCourse,
    base_line: &CentreLine,
    river_centre: f32,
    width: usize,
    height: usize,
    river_half: f32,
) -> Shape {
    let (w, h) = (width as f32, height as f32);
    let bank_room = river_half + 8.0;
    match course {
        RiverCourse::Seed | RiverCourse::NorthSouth => Shape {
            path: north_south_path(base_line, height),
            centre: (river_centre, h / 2.0),
            terminal: None,
            bend: None,
        },
        RiverCourse::EastWest => {
            // The north–south grammar turned on its side: mean row
            // off centre, drifting as it runs west to east.
            let centre_y = between(dice, h * 0.36, h * 0.64).clamp(bank_room, h - bank_room);
            let drift = between(dice, -h * 0.10, h * 0.10);
            let line = CentreLine::drifting(
                dice,
                width,
                (centre_y - drift).clamp(bank_room - 2.0, h - bank_room + 2.0),
                (centre_y + drift).clamp(bank_room - 2.0, h - bank_room + 2.0),
                h * 0.05,
            );
            Shape {
                path: east_west_path(&line, width),
                centre: (w / 2.0, centre_y),
                terminal: None,
                bend: None,
            }
        }
        RiverCourse::Bend => bend_shape(dice, w, h, bank_room),
        RiverCourse::ToForest => to_forest_shape(dice, w, h),
        RiverCourse::ToLake => to_lake_shape(dice, w, h),
    }
}

/// In at the top west of centre, south, then bending to leave by
/// the right side: the north-east corner is cut off from the rest
/// of the field by the water.
fn bend_shape(dice: &mut Dice, w: f32, h: f32, bank_room: f32) -> Shape {
    // In at the top west of centre, south, then bending to
    // leave by the right side: the north-east corner is cut
    // off from the rest of the field by the water.
    let x0 = between(dice, w * 0.32, w * 0.44).clamp(bank_room + 2.0, w * 0.55);
    let bend_y = between(dice, h * 0.38, h * 0.52);
    let corner = between(dice, 3.0, 5.0);
    let phase_a = between(dice, 0.0, std::f32::consts::TAU);
    let phase_b = between(dice, 0.0, std::f32::consts::TAU);
    let wander = w.min(h) * 0.025;
    let mut points = Vec::new();
    let mut y = h + 1.0;
    while y > bend_y + corner {
        let fade = ((y - bend_y - corner) / 6.0).clamp(0.0, 1.0);
        points.push((
            x0 + crate::maths::sin(y * 0.18 + phase_a) * wander * fade,
            y,
        ));
        y -= 1.0;
    }
    // The corner itself: a quarter arc, so the bend is a
    // bend and not a kink crossings square badly to.
    for step in 0..=6 {
        let angle = std::f32::consts::PI + (step as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
        points.push((
            x0 + corner + corner * crate::maths::cos(angle),
            bend_y + corner + corner * crate::maths::sin(angle),
        ));
    }
    let mut x = x0 + corner + 1.0;
    while x <= w + 1.0 {
        let fade = ((x - x0 - corner) / 6.0).clamp(0.0, 1.0);
        points.push((
            x,
            bend_y + crate::maths::sin(x * 0.18 + phase_b) * wander * fade,
        ));
        x += 1.0;
    }
    Shape {
        path: Path::new(points),
        centre: ((x0 + w) / 2.0, (bend_y + h) / 2.0),
        terminal: None,
        bend: Some((x0, bend_y)),
    }
}

/// In at the top, running south into a grove inside the field.
/// The water ends there; the trees are the flank, not a wall.
fn to_forest_shape(dice: &mut Dice, w: f32, h: f32) -> Shape {
    // In at the top, running south into a grove inside the
    // field. The water ends there; the trees are the
    // flank, not a wall.
    let x0 = between(dice, w * 0.38, w * 0.58);
    let xt = (x0 + between(dice, -w * 0.12, w * 0.12)).clamp(w * 0.30, w * 0.70);
    let yt = between(dice, h * 0.30, h * 0.42);
    let radius = (w.min(h) * 0.14).clamp(3.5, 7.0);
    let phase = between(dice, 0.0, std::f32::consts::TAU);
    let points = (0..=40)
        .map(|step| {
            let t = step as f32 / 40.0;
            (
                lerp(x0, xt, t)
                    + crate::maths::sin(t * 5.0 + phase)
                        * w
                        * 0.03
                        * crate::maths::sin(std::f32::consts::PI * t),
                lerp(h + 1.0, yt, t),
            )
        })
        .collect();
    Shape {
        path: Path::new(points),
        centre: ((x0 + xt) / 2.0, (h + yt) / 2.0),
        terminal: Some(Terminal {
            kind: TerminalKind::Grove,
            center: (xt, yt),
            radius,
        }),
        bend: None,
    }
}

/// In from the west, running east into a lake inside the field,
/// with shore to flank around on the far side.
fn to_lake_shape(dice: &mut Dice, w: f32, h: f32) -> Shape {
    // In from the west, running east into a lake inside the
    // field, with shore to flank around on the far side.
    let y0 = between(dice, h * 0.56, h * 0.70);
    let xl = between(dice, w * 0.64, w * 0.74);
    let yl = between(dice, h * 0.40, h * 0.56);
    let radius = (w.min(h) * 0.13).clamp(3.5, 6.5);
    let phase = between(dice, 0.0, std::f32::consts::TAU);
    let points = (0..=40)
        .map(|step| {
            let t = step as f32 / 40.0;
            (
                lerp(-1.0, xl, t),
                lerp(y0, yl, t)
                    + crate::maths::sin(t * 5.0 + phase)
                        * h
                        * 0.03
                        * crate::maths::sin(std::f32::consts::PI * t),
            )
        })
        .collect();
    Shape {
        path: Path::new(points),
        centre: (xl / 2.0, (y0 + yl) / 2.0),
        terminal: Some(Terminal {
            kind: TerminalKind::Lake,
            center: (xl, yl),
            radius,
        }),
        bend: None,
    }
}

/// The ridge's path and the share range its pass may stand in.
/// Beside the river where the course allows a parallel ridge — so
/// the mountain is a second decision, never a seal across the
/// crossing — and the old north–south line otherwise.
pub(super) fn ridge_shape(
    dice: &mut Dice,
    course: Option<RiverCourse>,
    shape: Option<&Shape>,
    base_line: &CentreLine,
    width: usize,
    height: usize,
) -> (Path, (f32, f32)) {
    let (w, h) = (width as f32, height as f32);
    match (course, shape) {
        (Some(RiverCourse::EastWest | RiverCourse::ToLake), Some(shape)) => {
            // A ridge running east–west beside the river, on the
            // side with room. On a lake course the pass stays west
            // of the lake, where the water cannot flood it.
            let centre_y = shape.centre.1;
            let side = if centre_y <= h / 2.0 { 1.0 } else { -1.0 };
            let ridge_y =
                (centre_y + side * between(dice, h * 0.20, h * 0.30)).clamp(h * 0.14, h * 0.86);
            let drift = between(dice, -h * 0.06, h * 0.06);
            let line = CentreLine::drifting(
                dice,
                width,
                (ridge_y - drift).clamp(3.0, h - 4.0),
                (ridge_y + drift).clamp(3.0, h - 4.0),
                h * 0.04,
            );
            let pass_range = match &shape.terminal {
                Some(terminal) => (
                    0.14,
                    ((terminal.center.0 - terminal.radius - 4.0) / w).max(0.30),
                ),
                None => (0.16, 0.84),
            };
            (east_west_path(&line, width), pass_range)
        }
        (Some(RiverCourse::Bend), Some(shape)) => {
            // The bend's own shape offset into the corner it cuts
            // off: a ridge the corner army must pass or flank,
            // its pass on the upright arm clear of the water.
            let (x0, bend_y) = shape.bend.unwrap_or((w * 0.38, h * 0.45));
            let offset = between(dice, w * 0.18, w * 0.26);
            let ridge_x = (x0 + offset).min(w - 6.0);
            let mut points = Vec::new();
            let mut y = h + 1.0;
            while y > bend_y {
                points.push((ridge_x, y));
                y -= 1.0;
            }
            let mut x = ridge_x;
            while x <= w + 1.0 {
                points.push((x, bend_y));
                x += 1.0;
            }
            let upright = h + 1.0 - bend_y;
            let total = upright + (w + 1.0 - ridge_x);
            let pass_hi = ((upright - 4.0) / total).clamp(0.20, 0.84);
            (Path::new(points), (0.10, pass_hi))
        }
        _ => (north_south_path(base_line, height), (0.16, 0.84)),
    }
}
