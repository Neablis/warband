//! Painting along a course: the ridge and its pass, the river
//! and its crossings, and what a terminal course ends in. Width
//! is distance across the path, so every painter here works
//! whichever way the course runs.

use super::super::paint::{Ask, Canvas, Path, Terminal, TerminalKind, between, open_ground};
use crate::dice::Dice;
use crate::terrain::TerrainKind;

/// A ridge along its path with one pass: rock at height 2, slopes
/// at height 1, the pass floor a level up so holding it means
/// something. Width is distance across the path, so the ridge
/// runs beside a river of any course the same way.
pub(in crate::battlefield) fn mountain(
    canvas: &mut Canvas,
    dice: &mut Dice,
    path: &Path,
    pass_u: f32,
    prominence: f32,
    floor: TerrainKind,
) {
    let half = (0.5 + prominence * 1.6).round();
    let distances = path.distance_grid(canvas.width, canvas.height, half + 1.5);
    let pass_at = path.point_at(pass_u);
    let pass_tangent = path.tangent_at(pass_u);
    for y in 0..canvas.height as i32 {
        for x in 0..canvas.width as i32 {
            let distance = distances[y as usize * canvas.width + x as usize];
            if distance > half + 1.0 {
                continue;
            }
            // The pass is a stretch of the path, judged by distance
            // along it from the pass point's neighbourhood: tiles
            // near the pass point and near the path are its floor.
            let (dx, dy) = (x as f32 + 0.5 - pass_at.0, y as f32 + 0.5 - pass_at.1);
            let in_pass = dx * dx + dy * dy <= (half + 1.5) * (half + 1.5)
                && (dx * pass_tangent.0 + dy * pass_tangent.1).abs() <= 1.5;
            if in_pass {
                if distance <= half {
                    canvas.set(x, y, floor);
                    canvas.set_height(x, y, 1);
                } else if canvas.height_at(x, y) == 0 {
                    canvas.set_height(x, y, 1);
                }
            } else if distance <= half {
                canvas.set(x, y, TerrainKind::Rock);
                canvas.set_height(x, y, 2);
            } else {
                canvas.set_height(x, y, 1);
                if prominence > 0.65 && dice.chance(0.4) {
                    canvas.set(x, y, TerrainKind::Rock);
                }
            }
        }
    }
    // Outcrops and foothills scattered off the ridge.
    let outcrops = (prominence * 10.0) as usize;
    for _ in 0..outcrops {
        let (cx, cy) = (
            between(dice, 2.0, canvas.width as f32 - 3.0),
            between(dice, 2.0, canvas.height as f32 - 3.0),
        );
        canvas.disc(
            cx,
            cy,
            between(dice, 0.9, 1.8),
            TerrainKind::Rock,
            &open_ground,
        );
    }
}

/// What a terminal course ends in, painted before the river cuts
/// into it: a grove of the field's cover trees, or a lake of deep
/// water with a shallow shore to flank around.
pub(in crate::battlefield) fn terminal(canvas: &mut Canvas, terminal: &Terminal, ask: &Ask) {
    match terminal.kind {
        TerminalKind::Grove => {
            canvas.disc(
                terminal.center.0,
                terminal.center.1,
                terminal.radius,
                ask.cover_kind,
                &open_ground,
            );
        }
        TerminalKind::Lake => {
            canvas.disc(
                terminal.center.0,
                terminal.center.1,
                terminal.radius + 1.0,
                TerrainKind::Shallow,
                &|kind| kind != TerrainKind::Bridge,
            );
            canvas.disc(
                terminal.center.0,
                terminal.center.1,
                terminal.radius,
                TerrainKind::Deep,
                &|kind| kind != TerrainKind::Bridge,
            );
            let reach = (terminal.radius + 1.0).ceil() as i32;
            for y in terminal.center.1 as i32 - reach..=terminal.center.1 as i32 + reach {
                for x in terminal.center.0 as i32 - reach..=terminal.center.0 as i32 + reach {
                    if matches!(
                        canvas.get(x, y),
                        Some(TerrainKind::Deep | TerrainKind::Shallow)
                    ) {
                        canvas.set_height(x, y, 0);
                    }
                }
            }
        }
    }
}

/// Deep water along the river's path, mud banks beside it, width
/// measured across the course. Inside a cavern the stream only
/// runs where floor was carved.
pub(in crate::battlefield) fn river_paint(
    canvas: &mut Canvas,
    path: &Path,
    half: f32,
    interior: bool,
) {
    let distances = path.distance_grid(canvas.width, canvas.height, half + 1.5);
    for y in 0..canvas.height as i32 {
        for x in 0..canvas.width as i32 {
            let distance = distances[y as usize * canvas.width + x as usize];
            if distance > half + 1.0 {
                continue;
            }
            let there = canvas.get(x, y);
            if interior && there == Some(TerrainKind::CavernWall) {
                continue;
            }
            if distance <= half {
                canvas.set(x, y, TerrainKind::Deep);
                canvas.set_height(x, y, 0);
            } else if there != Some(TerrainKind::Bridge) {
                canvas.set(x, y, TerrainKind::Mud);
                canvas.set_height(x, y, 0);
            }
        }
    }
}

/// A bridge or ford across the river at a share along its course:
/// a deck squared to the water by the path's tangent there, wide
/// along the course and long across it, with its approaches
/// cleared of blocking ground so the crossing can be used from
/// both banks whichever way the river runs.
pub(in crate::battlefield) fn crossing(
    canvas: &mut Canvas,
    path: &Path,
    at_u: f32,
    half: f32,
    kind: TerrainKind,
    rows: i32,
    ask: &Ask,
) {
    let center = path.point_at(at_u);
    let tangent = path.tangent_at(at_u);
    let normal = (-tangent.1, tangent.0);
    let reach = (half + 4.0).ceil() as i32;
    for y in center.1.floor() as i32 - reach..=center.1.floor() as i32 + reach {
        for x in center.0.floor() as i32 - reach..=center.0.floor() as i32 + reach {
            let rel = (x as f32 + 0.5 - center.0, y as f32 + 0.5 - center.1);
            let along = rel.0 * tangent.0 + rel.1 * tangent.1;
            let across = rel.0 * normal.0 + rel.1 * normal.1;
            if along.abs() > rows as f32 / 2.0 {
                continue;
            }
            let there = canvas.get(x, y);
            if ask.interior && there == Some(TerrainKind::CavernWall) {
                continue;
            }
            if across.abs() <= half + 1.0 {
                canvas.set(x, y, kind);
                canvas.set_height(x, y, 0);
            } else if across.abs() <= half + 3.0
                && matches!(
                    there,
                    Some(
                        TerrainKind::Building
                            | TerrainKind::StoneHall
                            | TerrainKind::Lava
                            | TerrainKind::Rock
                            | TerrainKind::LowWall
                            | TerrainKind::HighWall
                    )
                )
            {
                canvas.set(x, y, ask.clear_ground());
                canvas.set_height(x, y, 0);
            }
        }
    }
}
