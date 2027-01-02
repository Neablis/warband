//! Cover painting: forest gathered toward a flank and thinning
//! across the field, and a transition biome's ground fading in
//! from one edge — the gradient half of asymmetric generation.

use super::super::paint::{Canvas, between, open_ground};
use crate::dice::Dice;
use crate::terrain::TerrainKind;

/// A flank-biased column: `u` shaped toward the west or the
/// east, so discs gather on one side and thin across the field
/// instead of spreading evenly. The exponent is the gradient's
/// strength; 1 is even.
fn gradient_x(dice: &mut Dice, width: usize, west: bool, exponent: f32) -> f32 {
    let u = between(dice, 0.0, 1.0);
    let shaped = crate::maths::powf(u, exponent);
    let share = if west { shaped } else { 1.0 - shaped };
    1.0 + share * (width as f32 - 3.0)
}

/// A disc whose tiles thin with distance from the flank: near
/// it the kind stands solid, across the field it survives only
/// in scraps. Per-tile acceptance, because overlapping discs
/// alone saturate both sides and the gradient washes out.
fn gradient_disc(
    canvas: &mut Canvas,
    dice: &mut Dice,
    centre: (f32, f32),
    radius: f32,
    kind: TerrainKind,
    west: bool,
    over: &dyn Fn(TerrainKind) -> bool,
) {
    let (cx, cy) = centre;
    let reach = radius.ceil() as i32;
    for y in cy as i32 - reach..=cy as i32 + reach {
        for x in cx as i32 - reach..=cx as i32 + reach {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy);
            if dx * dx + dy * dy > radius * radius {
                continue;
            }
            let share = x as f32 / canvas.width as f32;
            let from_flank = if west { share } else { 1.0 - share };
            let keep = 0.04 + 0.96 * crate::maths::powf(1.0 - from_flank, 1.6);
            if dice.chance(keep) && canvas.get(x, y).is_some_and(over) {
                canvas.set(x, y, kind);
            }
        }
    }
}

/// The neighbouring biome's ground fading in from one flank:
/// discs gathered at that edge, thinning across the field, so
/// the field reads as the border between two places. Painted
/// first, under the field's own features.
pub(in crate::battlefield) fn transition(
    canvas: &mut Canvas,
    dice: &mut Dice,
    kind: TerrainKind,
    west: bool,
) {
    let area = (canvas.width * canvas.height) as f32;
    let discs = ((0.38 * area) / 13.0).ceil() as usize;
    for _ in 0..discs {
        let cx = gradient_x(dice, canvas.width, west, 2.3);
        let cy = between(dice, 1.0, canvas.height as f32 - 2.0);
        let radius = between(dice, 2.0, 3.8);
        gradient_disc(canvas, dice, (cx, cy), radius, kind, west, &open_ground);
    }
}

/// Forest as overlapping copses until the asked share is roughly
/// covered, gathered toward one flank and thinning away from it
/// — against a ridge, that flank is the mountain's. Inside a
/// cavern it is a grove on the floor, evenly spread.
pub(in crate::battlefield) fn forest(
    canvas: &mut Canvas,
    dice: &mut Dice,
    density: f32,
    kind: TerrainKind,
    interior: bool,
    gradient_west: bool,
) {
    let area = (canvas.width * canvas.height) as f32;
    let copses = ((density * area) / 13.0).ceil() as usize;
    // A light wood is a flank of trees; a dense one still thins,
    // but saturation keeps both sides wooded.
    let exponent = if interior {
        1.0
    } else {
        (2.0 - density * 1.4).clamp(1.25, 1.9)
    };
    for _ in 0..copses {
        let (cx, cy) = (
            gradient_x(dice, canvas.width, gradient_west, exponent),
            between(dice, 1.0, canvas.height as f32 - 2.0),
        );
        let radius = between(dice, 1.8, 3.8);
        if interior {
            canvas.disc(cx, cy, radius, kind, &|there| {
                there == TerrainKind::CavernFloor
            });
        } else {
            gradient_disc(
                canvas,
                dice,
                (cx, cy),
                radius,
                kind,
                gradient_west,
                &open_ground,
            );
        }
    }
}
