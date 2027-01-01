//! Feature painting for one battlefield roll (M8 part 3): river and
//! crossings, ridge and pass, forest, town, walls with gaps, cavern
//! chambers with mouths. Each feature paints from the spec's numbers
//! over the canvas `paint` prepares; none of them judges validity.

use super::BattlefieldSpec;
use super::paint::{Anchors, Ask, Canvas, CentreLine, below, between, open_ground, path_tiles};
use crate::dice::Dice;
use crate::terrain::TerrainKind;

pub(super) fn mud_patches(canvas: &mut Canvas, dice: &mut Dice) {
    for _ in 0..3 + below(dice, 4) {
        let (cx, cy) = (
            between(dice, 2.0, canvas.width as f32 - 3.0),
            between(dice, 2.0, canvas.height as f32 - 3.0),
        );
        canvas.disc(
            cx,
            cy,
            between(dice, 1.5, 3.2),
            TerrainKind::Mud,
            &open_ground,
        );
    }
}

/// Forest as overlapping copses until the asked share is roughly
/// covered. Inside a cavern it is a grove on the floor.
pub(super) fn forest(canvas: &mut Canvas, dice: &mut Dice, density: f32, interior: bool) {
    let area = (canvas.width * canvas.height) as f32;
    let copses = ((density * area) / 13.0).ceil() as usize;
    for _ in 0..copses {
        let (cx, cy) = (
            between(dice, 1.0, canvas.width as f32 - 2.0),
            between(dice, 1.0, canvas.height as f32 - 2.0),
        );
        let radius = between(dice, 1.8, 3.8);
        if interior {
            canvas.disc(cx, cy, radius, TerrainKind::Forest, &|kind| {
                kind == TerrainKind::CavernFloor
            });
        } else {
            canvas.disc(cx, cy, radius, TerrainKind::Forest, &open_ground);
        }
    }
}

/// A ridge edge to edge with one pass: rock at height 2, slopes at
/// height 1, the pass floor a level up so holding it means something.
pub(super) fn mountain(
    canvas: &mut Canvas,
    dice: &mut Dice,
    line: &CentreLine,
    pass_y: f32,
    prominence: f32,
) {
    let half = (0.5 + prominence * 1.6).round() as i32;
    for y in 0..canvas.height as i32 {
        let cx = line.at(y as f32).round() as i32;
        let in_pass = (y as f32 - pass_y).abs() <= 1.5;
        for x in cx - half - 1..=cx + half + 1 {
            let core = (x - cx).abs() <= half;
            if in_pass {
                if core {
                    canvas.set(x, y, TerrainKind::Grass);
                    canvas.set_height(x, y, 1);
                } else if canvas.height_at(x, y) == 0 {
                    canvas.set_height(x, y, 1);
                }
            } else if core {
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

pub(super) fn rock_pillars(canvas: &mut Canvas, dice: &mut Dice, prominence: f32) {
    for _ in 0..(prominence * 12.0) as usize {
        let (cx, cy) = (
            between(dice, 2.0, canvas.width as f32 - 3.0),
            between(dice, 2.0, canvas.height as f32 - 3.0),
        );
        canvas.disc(
            cx,
            cy,
            between(dice, 0.8, 1.5),
            TerrainKind::Rock,
            &|kind| kind == TerrainKind::CavernFloor,
        );
    }
}

/// Town ground with building blocks on a street grid: blocks never
/// touch, so streets always connect, and the plaza at the objective
/// stays open. Buildings are blocking cover, never entered.
pub(super) fn town(
    canvas: &mut Canvas,
    dice: &mut Dice,
    center: (f32, f32),
    radius: f32,
    density: f32,
    anchors: &Anchors,
) {
    canvas.disc(center.0, center.1, radius, TerrainKind::Town, &|kind| {
        open_ground(kind) || kind == TerrainKind::CavernFloor
    });
    let step = 5i32;
    let offset_x = below(dice, step as usize) as i32;
    let offset_y = below(dice, step as usize) as i32;
    let chance = 0.3 + 0.6 * density;
    let mut by = center.1 as i32 - radius as i32 + offset_y;
    while by < center.1 as i32 + radius as i32 {
        let mut bx = center.0 as i32 - radius as i32 + offset_x;
        while bx < center.0 as i32 + radius as i32 {
            let (mx, my) = (bx + 1, by + 1);
            let (dx, dy) = (mx as f32 - center.0, my as f32 - center.1);
            let from_center = (dx * dx + dy * dy).sqrt();
            let near = |p: (i32, i32), r: i32| (mx - p.0).abs() <= r && (my - p.1).abs() <= r;
            if from_center <= radius * 0.92
                && !near(anchors.objective, 3)
                && !near(anchors.deploy_a, 5)
                && !near(anchors.deploy_b, 5)
                && canvas.height_at(mx, my) == 0
                && dice.chance(chance)
            {
                for y in by..by + 3 {
                    for x in bx..bx + 3 {
                        if matches!(
                            canvas.get(x, y),
                            Some(TerrainKind::Town | TerrainKind::Grass | TerrainKind::CavernFloor)
                        ) {
                            canvas.set(x, y, TerrainKind::Building);
                            canvas.set_height(x, y, 0);
                        }
                    }
                }
            }
            bx += step;
        }
        by += step;
    }
}

/// Deep water edge to edge along the centre line, mud banks beside
/// it. Inside a cavern the stream only runs where floor was carved.
pub(super) fn river_paint(canvas: &mut Canvas, line: &CentreLine, half: f32, interior: bool) {
    for y in 0..canvas.height as i32 {
        let cx = line.at(y as f32);
        let from = (cx - half - 2.0).floor() as i32;
        let to = (cx + half + 2.0).ceil() as i32;
        for x in from..=to {
            let distance = (x as f32 + 0.5 - cx).abs();
            let there = canvas.get(x, y);
            if interior && there == Some(TerrainKind::CavernWall) {
                continue;
            }
            if distance <= half {
                canvas.set(x, y, TerrainKind::Deep);
                canvas.set_height(x, y, 0);
            } else if distance <= half + 1.0 && there != Some(TerrainKind::Bridge) {
                canvas.set(x, y, TerrainKind::Mud);
                canvas.set_height(x, y, 0);
            }
        }
    }
}

/// A bridge or ford of `rows` width across the river, with its
/// approaches cleared of blocking ground so the crossing can be used
/// from both banks.
pub(super) fn crossing(
    canvas: &mut Canvas,
    line: &CentreLine,
    at_y: f32,
    half: f32,
    kind: TerrainKind,
    rows: i32,
    ask: &Ask,
) {
    let top = (at_y as i32 - rows / 2).clamp(0, canvas.height as i32 - rows);
    for y in top..top + rows {
        let cx = line.at(y as f32);
        let from = (cx - half - 3.0).floor() as i32;
        let to = (cx + half + 3.0).ceil() as i32;
        for x in from..=to {
            let distance = (x as f32 + 0.5 - cx).abs();
            let there = canvas.get(x, y);
            if ask.interior && there == Some(TerrainKind::CavernWall) {
                continue;
            }
            if distance <= half + 1.0 {
                canvas.set(x, y, kind);
                canvas.set_height(x, y, 0);
            } else if matches!(
                there,
                Some(
                    TerrainKind::Building
                        | TerrainKind::Rock
                        | TerrainKind::LowWall
                        | TerrainKind::HighWall
                )
            ) {
                canvas.set(
                    x,
                    y,
                    if ask.town > 0.03 {
                        TerrainKind::Town
                    } else if ask.interior {
                        TerrainKind::CavernFloor
                    } else {
                        TerrainKind::Grass
                    },
                );
                canvas.set_height(x, y, 0);
            }
        }
    }
}

/// Wall lines with deliberate gaps: one long line across the field
/// (offset when a river or ridge already holds the centre), plus
/// short field walls. Gaps are at least three tiles, one of them on
/// the objective's row, so a wall is cover to fight around, never a
/// seal.
pub(super) fn walls(
    canvas: &mut Canvas,
    dice: &mut Dice,
    spec: &BattlefieldSpec,
    ask: &Ask,
    anchors: &Anchors,
) {
    let (w, h) = (canvas.width as f32, canvas.height as f32);
    let base_x = if spec.river.is_some() || ask.mountain > 0.05 {
        if dice.chance(0.5) { w * 0.3 } else { w * 0.7 }
    } else {
        w / 2.0 + between(dice, -w * 0.08, w * 0.08)
    };
    let gaps = [
        anchors.objective.1 as f32,
        between(dice, h * 0.2, h * 0.42),
        between(dice, h * 0.58, h * 0.82),
    ];
    let phase = between(dice, 0.0, std::f32::consts::TAU);
    let mut segment_kind = TerrainKind::LowWall;
    for y in (h * 0.1) as i32..(h * 0.9) as i32 {
        if y % 6 == 0 {
            segment_kind = if dice.chance(0.3) {
                TerrainKind::HighWall
            } else {
                TerrainKind::LowWall
            };
        }
        if gaps.iter().any(|gap| (y as f32 - gap).abs() <= 1.5) {
            continue;
        }
        let x = (base_x + crate::maths::sin(y as f32 * 0.22 + phase) * 1.4).round() as i32;
        paint_wall(canvas, x, y, segment_kind, ask);
    }
    for _ in 0..4 + below(dice, 4) {
        let (cx, cy) = (
            between(dice, 3.0, w - 4.0) as i32,
            between(dice, 3.0, h - 4.0) as i32,
        );
        if (cx - anchors.deploy_a.0).abs() <= 5 && (cy - anchors.deploy_a.1).abs() <= 5 {
            continue;
        }
        if (cx - anchors.deploy_b.0).abs() <= 5 && (cy - anchors.deploy_b.1).abs() <= 5 {
            continue;
        }
        if (cx - anchors.objective.0).abs() <= 3 && (cy - anchors.objective.1).abs() <= 3 {
            continue;
        }
        let length = 4 + below(dice, 6) as i32;
        let horizontal = dice.chance(0.5);
        for i in 0..length {
            let (x, y) = if horizontal {
                (cx + i - length / 2, cy)
            } else {
                (cx, cy + i - length / 2)
            };
            paint_wall(canvas, x, y, TerrainKind::LowWall, ask);
        }
    }
}

fn paint_wall(canvas: &mut Canvas, x: i32, y: i32, kind: TerrainKind, ask: &Ask) {
    let there = canvas.get(x, y);
    let paintable = if ask.interior {
        there == Some(TerrainKind::CavernFloor)
    } else {
        there.is_some_and(open_ground) && canvas.height_at(x, y) == 0
    };
    if paintable {
        canvas.set(x, y, kind);
    }
}

/// Chambers joined by mouths: deployment chambers west and east, the
/// objective chamber between them, side chambers off it, corridors
/// two tiles wide. Returns the three anchor tiles.
pub(super) fn carve_cavern(
    canvas: &mut Canvas,
    dice: &mut Dice,
    deploy_a: (i32, i32),
    deploy_b: (i32, i32),
) -> ((i32, i32), (i32, i32), (i32, i32)) {
    let (w, h) = (canvas.width as f32, canvas.height as f32);
    let small = w.min(h);
    let chamber_r = (small * 0.17).clamp(3.5, 7.0);
    let centre = (
        (w / 2.0 + between(dice, -w * 0.05, w * 0.05)) as i32,
        (h / 2.0 + between(dice, -h * 0.08, h * 0.08)) as i32,
    );
    let a = (
        deploy_a
            .0
            .clamp(chamber_r as i32 + 1, canvas.width as i32 - 2),
        (deploy_a.1 + between(dice, -h * 0.1, h * 0.1) as i32).clamp(3, canvas.height as i32 - 4),
    );
    let b = (
        deploy_b
            .0
            .clamp(1, canvas.width as i32 - chamber_r as i32 - 2),
        (deploy_b.1 + between(dice, -h * 0.1, h * 0.1) as i32).clamp(3, canvas.height as i32 - 4),
    );
    let mut chambers = vec![(a, chamber_r), (centre, chamber_r + 1.0), (b, chamber_r)];
    for i in 0..2 + below(dice, 3) {
        let north = i % 2 == 0;
        let at = (
            between(dice, w * 0.3, w * 0.7) as i32,
            if north {
                between(dice, h * 0.14, h * 0.26) as i32
            } else {
                between(dice, h * 0.74, h * 0.86) as i32
            },
        );
        chambers.push((at, chamber_r * between(dice, 0.6, 0.85)));
    }
    for &(at, radius) in &chambers {
        canvas.disc(
            at.0 as f32,
            at.1 as f32,
            radius,
            TerrainKind::CavernFloor,
            &|_| true,
        );
    }
    // Corridors: the chain through the centre, side chambers to the
    // centre, so every chamber joins and every mouth is two wide.
    let links: Vec<((i32, i32), (i32, i32))> = chambers
        .iter()
        .enumerate()
        .filter_map(|(i, &(at, _))| match i {
            0 => Some((at, centre)),
            2 => Some((centre, at)),
            1 => None,
            _ => Some((at, centre)),
        })
        .collect();
    for (from, to) in links {
        let mid = (
            (from.0 + to.0) as f32 / 2.0 + between(dice, -2.0, 2.0),
            (from.1 + to.1) as f32 / 2.0 + between(dice, -2.0, 2.0),
        );
        let waypoints = [
            (from.0 as f32, from.1 as f32),
            mid,
            (to.0 as f32, to.1 as f32),
        ];
        let phase = between(dice, 0.0, std::f32::consts::TAU);
        for (x, y) in path_tiles(&waypoints, 0.8, phase, 0.9, canvas) {
            canvas.set(x as i32, y as i32, TerrainKind::CavernFloor);
        }
    }
    (a, b, centre)
}
