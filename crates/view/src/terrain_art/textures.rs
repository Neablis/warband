//! The common grounds' textures (M8 part 6): tufts, mud,
/// water, strata, road ruts, bridge planks, cobbles, wall
/// feet, cavern floor. The locale grounds live in `locales`.
use sim::terrain::TerrainKind;

use super::{Canvas, Palette, Rng, TileLook};

pub(super) fn tufts(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    for _ in 0..14 {
        let (x, y) = (rng.below(side - 2), rng.below(side - 2) + 1);
        canvas.put(x, y, pal.light);
        canvas.put(x + 1, y, pal.light);
        canvas.put(x, y - 1, pal.light);
    }
    if look.kind == TerrainKind::Forest {
        // Leaf litter under the trees.
        for _ in 0..8 {
            let (x, y) = (rng.below(side - 3), rng.below(side - 1));
            canvas.rect(x, y, 3, 1, pal.accent);
        }
    } else {
        // Worn patches and the odd flower, sparse enough to
        // stay grass.
        for _ in 0..3 {
            let (x, y) = (rng.below(side), rng.below(side));
            canvas.ellipse(x, y, 4, 2, pal.dark);
        }
        for _ in 0..3 {
            let (x, y) = (rng.below(side), rng.below(side));
            canvas.put(x, y, pal.accent);
        }
    }
}

pub(super) fn mud_texture(canvas: &mut Canvas, _look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    for _ in 0..5 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 4 + rng.below(4), 2 + rng.below(2), pal.dark);
    }
    // One puddle catching the sky.
    let (x, y) = (6 + rng.below(side - 12), 6 + rng.below(side - 12));
    canvas.ellipse(x, y, 5, 3, pal.accent);
    canvas.ellipse(x - 1, y - 1, 2, 1, [168, 196, 204]);
}

pub(super) fn water_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Wave dashes, staggered by row so the water moves
    // sideways in the eye even standing still.
    let rows = if look.kind == TerrainKind::Shallow {
        5
    } else {
        4
    };
    for row in 0..rows {
        let y = 3 + row * (side - 6) / rows.max(1);
        let start = rng.below(10);
        let mut x = start;
        while x < side - 4 {
            canvas.rect(x, y, 4, 1, pal.light);
            x += 9 + rng.below(6);
        }
    }
    if look.kind == TerrainKind::Deep {
        for _ in 0..3 {
            let (x, y) = (rng.below(side), rng.below(side));
            canvas.put(x, y, pal.accent);
        }
    }
}

pub(super) fn strata(canvas: &mut Canvas, _look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Strata bands at fixed heights, so courses line up across
    // tile seams, and a crack or two for variation.
    for y in [6, 13, 20, 27] {
        if y < side {
            canvas.rect(0, y, side, 1, pal.dark);
        }
    }
    for _ in 0..2 {
        let (mut x, mut y) = (rng.below(side), 0);
        while y < side {
            canvas.put(x, y, pal.accent);
            x = (x + rng.below(3) - 1).clamp(0, side - 1);
            y += 1;
        }
    }
    canvas.rect(0, 0, side, 2, pal.light);
}

pub(super) fn road_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Wheel ruts along the road's own direction, read from
    // where the road continues; a crossroads gets neither.
    let along_x = matches!(look.edges[1], Some(TerrainKind::Road))
        || matches!(look.edges[3], Some(TerrainKind::Road));
    let along_y = matches!(look.edges[0], Some(TerrainKind::Road))
        || matches!(look.edges[2], Some(TerrainKind::Road));
    if along_x != along_y {
        for off in [side / 3, 2 * side / 3] {
            if along_x {
                canvas.rect(0, off, side, 2, pal.dark);
            } else {
                canvas.rect(off, 0, 2, side, pal.dark);
            }
        }
    }
    for _ in 0..6 {
        let (x, y) = (rng.below(side - 1), rng.below(side - 1));
        canvas.rect(x, y, 2, 1, pal.accent);
    }
}

pub(super) fn bridge_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Planks across the crossing: seams run across the way
    // over, so the deck itself points across the river.
    let along_x = matches!(look.edges[1], Some(TerrainKind::Bridge))
        || matches!(look.edges[3], Some(TerrainKind::Bridge));
    let mut at = 3;
    while at < side {
        if along_x {
            canvas.rect(at, 0, 1, side, pal.dark);
        } else {
            canvas.rect(0, at, side, 1, pal.dark);
        }
        at += 5;
    }
    for _ in 0..8 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.put(x, y, pal.accent);
    }
}

pub(super) fn cobbles(canvas: &mut Canvas, _look: TileLook, pal: Palette, _rng: &mut Rng) {
    let side = canvas.width;
    // Cobbles in offset courses.
    let course = (side / 6).max(3);
    let mut y = 0;
    let mut row = 0;
    while y < side {
        canvas.rect(0, y, side, 1, pal.dark);
        let mut x = if row % 2 == 0 { 0 } else { course / 2 };
        while x < side {
            canvas.rect(x, y, 1, course, pal.dark);
            x += course;
        }
        y += course;
        row += 1;
    }
}

pub(super) fn wall_foot(canvas: &mut Canvas, _look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Trodden dirt at the wall's foot; the wall is the prop.
    for _ in 0..6 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 3, 2, pal.dark);
    }
}

pub(super) fn cavern_floor_texture(
    canvas: &mut Canvas,
    look: TileLook,
    pal: Palette,
    rng: &mut Rng,
) {
    let side = canvas.width;
    for _ in 0..2 {
        let (mut x, mut y) = (rng.below(side), rng.below(side / 2));
        for _ in 0..10 {
            canvas.put(x, y, pal.dark);
            x = (x + rng.below(3) - 1).clamp(0, side - 1);
            y = (y + 1).min(side - 1);
        }
    }
    if look.variant == 3 {
        // A crystal glint in the floor.
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.put(x, y, pal.accent);
        canvas.put(x + 1, y, pal.accent);
    }
}
