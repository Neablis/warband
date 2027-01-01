//! The props that stand on a tile (M8 part 6): trees, houses, the
//! bridge rail, rocks, walls, cavern stone, and the sparse dressing
//! that keeps a field from reading as a board. Painted by
//! `terrain_art`'s canvas and palette, anchored at the tile's foot.

use sim::terrain::TerrainKind;

use super::{Canvas, EAST, NORTH, OUTLINE, Rng, SOUTH, WEST, hash, kind_seed, palette, scale};

/// Whether this tile carries a prop. Walls, houses, trees and the
/// bridge rail always stand; the rest is dressing, sparse by hash
/// of the tile's place so it never crowds the fighting.
pub fn prop_present(kind: TerrainKind, x: usize, y: usize) -> bool {
    let density = match kind {
        TerrainKind::Building
        | TerrainKind::LowWall
        | TerrainKind::HighWall
        | TerrainKind::CavernWall
        | TerrainKind::Bridge => 100,
        TerrainKind::Forest => 92,
        TerrainKind::Rock => 72,
        TerrainKind::Shallow => 34,
        TerrainKind::Mud => 20,
        TerrainKind::Town => 18,
        TerrainKind::CavernFloor => 16,
        TerrainKind::Grass => 10,
        TerrainKind::Road => 10,
        TerrainKind::Deep => 8,
    };
    hash(x as u32, y as u32, 0x3d7f) % 100 < density
}

/// One prop picture: width, height and RGBA, transparent around the
/// prop. `same` is the mask of neighbours of the same kind, which
/// is how a wall knows its line and a bridge its crossing. Tall
/// props (tree, house, high wall, cavern wall) are half a tile
/// taller than the tile, anchored at its foot.
/// A prop picture's size at this tile pixel size.
pub fn prop_size(kind: TerrainKind, px: u32) -> (u32, u32) {
    let side = px.max(4);
    let tall = matches!(
        kind,
        TerrainKind::Forest
            | TerrainKind::Building
            | TerrainKind::HighWall
            | TerrainKind::CavernWall
    );
    (side, if tall { side * 3 / 2 } else { side })
}

pub fn prop(kind: TerrainKind, variant: u8, same: u8, px: u32) -> (u32, u32, Vec<u8>) {
    let (side, height) = prop_size(kind, px);
    let (side, height) = (
        i32::try_from(side).unwrap_or(32),
        i32::try_from(height).unwrap_or(32),
    );
    let mut canvas = Canvas::new(side, height);
    let mut rng = Rng(u32::from(variant) * 104729 + kind_seed(kind));
    match kind {
        TerrainKind::Forest => tree(&mut canvas, &mut rng),
        TerrainKind::Building => house(&mut canvas, variant),
        TerrainKind::Rock | TerrainKind::Deep => rocks(&mut canvas, &mut rng),
        TerrainKind::LowWall => wall(&mut canvas, same, false),
        TerrainKind::HighWall => wall(&mut canvas, same, true),
        TerrainKind::CavernWall => cavern_wall(&mut canvas, &mut rng, variant),
        TerrainKind::Bridge => rails(&mut canvas, same),
        TerrainKind::Grass => bush(&mut canvas, &mut rng),
        TerrainKind::Mud | TerrainKind::Shallow => reeds(&mut canvas, &mut rng),
        TerrainKind::Town => town_dressing(&mut canvas, variant),
        TerrainKind::Road => milestone(&mut canvas),
        TerrainKind::CavernFloor => crystals(&mut canvas, &mut rng),
    }
    (
        u32::try_from(side).unwrap_or(32),
        u32::try_from(height).unwrap_or(32),
        canvas.bytes(),
    )
}

fn tree(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width, canvas.height);
    let cx = w / 2 + rng.below(5) - 2;
    // A soft shadow at the foot, then trunk, then canopy discs with
    // the light on the north-west, as every prop is lit.
    canvas.ellipse_alpha(cx + 2, h - 3, w / 3, 3, [20, 32, 16], 110);
    canvas.rect(cx - 1, h - w / 4, 3, w / 4, [96, 64, 36]);
    canvas.rect(cx - 1, h - w / 4, 1, w / 4, [70, 46, 26]);
    let r = w * 2 / 5 + rng.below(3);
    let cy = r + 4;
    for (dx, dy, rr) in [
        (0, 0, r),
        (-r / 2, r / 2, r * 2 / 3),
        (r / 2, r / 2, r * 2 / 3),
    ] {
        canvas.ellipse(cx + dx, cy + dy, rr + 1, rr + 1, OUTLINE);
    }
    for (dx, dy, rr) in [
        (0, 0, r),
        (-r / 2, r / 2, r * 2 / 3),
        (r / 2, r / 2, r * 2 / 3),
    ] {
        canvas.ellipse(cx + dx, cy + dy, rr, rr, [46, 92, 38]);
    }
    for _ in 0..26 {
        let (x, y) = (cx - r + rng.below(2 * r), cy - r + rng.below(2 * r));
        if canvas.get(x, y) == Some([46, 92, 38]) {
            let lit = x < cx && y < cy;
            canvas.put(x, y, if lit { [92, 148, 64] } else { [62, 116, 48] });
        }
    }
}

fn house(canvas: &mut Canvas, variant: u8) {
    let (w, h) = (canvas.width, canvas.height);
    let roof =
        [[150, 64, 48], [128, 72, 52], [96, 88, 104], [164, 98, 56]][usize::from(variant % 4)];
    let wall_top = h * 2 / 5;
    canvas.ellipse_alpha(w / 2 + 2, h - 2, w / 2, 3, [30, 24, 18], 100);
    // Walls, with a door and one lit window: a house, not a block.
    canvas.rect(3, wall_top, w - 6, h - wall_top - 2, [206, 188, 156]);
    canvas.rect(3, wall_top, 2, h - wall_top - 2, [178, 160, 128]);
    canvas.rect(w / 2 - 2, h - 12, 5, 10, [96, 64, 36]);
    canvas.rect(6, wall_top + 5, 5, 5, [255, 214, 120]);
    canvas.rect(w - 11, wall_top + 5, 5, 5, [70, 84, 96]);
    // The roof: a ridge across the middle, slopes to the eaves.
    for y in 2..wall_top + 3 {
        let inset = (wall_top + 3 - y) * (w / 2 - 2) / (wall_top + 1).max(1);
        let colour = if y < wall_top / 2 + 2 {
            scale(roof, 1.12)
        } else {
            roof
        };
        canvas.rect(1 + inset / 2, y, w - 2 - inset, 1, colour);
    }
    canvas.rect(w / 2 - 1, 1, 2, wall_top, scale(roof, 1.25));
    canvas.rect(w - 9, 4, 4, 7, [140, 120, 104]);
    canvas.rect(w - 9, 3, 4, 2, [104, 88, 76]);
    canvas.outline();
}

fn rocks(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 2, h - 4, w * 2 / 5, 3, [24, 24, 28], 110);
    for (cx, cy, rx, ry) in [
        (w / 3, h - w / 4, w / 4, w / 5),
        (2 * w / 3, h - w / 5, w / 5, w / 6),
        (w / 2, h - w / 3, w / 5, w / 4),
    ] {
        canvas.ellipse(cx, cy, rx + 1, ry + 1, OUTLINE);
        canvas.ellipse(cx, cy, rx, ry, [132, 128, 122]);
        canvas.ellipse(cx - rx / 3, cy - ry / 3, rx / 2, ry / 2, [164, 160, 152]);
        canvas.ellipse(cx + rx / 3, cy + ry / 3, rx / 2, ry / 3, [104, 100, 96]);
    }
    for _ in 0..8 {
        let (x, y) = (rng.below(w), h - rng.below(w / 2));
        if canvas.get(x, y).is_some() {
            canvas.put(x, y, [88, 84, 80]);
        }
    }
}

/// A wall segment along its line: the mask says where the wall
/// continues, so a run joins up and a corner turns. A lone tile is
/// a post. High walls stand taller, with merlons along the top.
fn wall(canvas: &mut Canvas, same: u8, high: bool) {
    let (w, h) = (canvas.width, canvas.height);
    let thick = if high { w * 3 / 8 } else { w / 4 + 1 };
    let band = if high { h * 3 / 8 } else { h / 3 };
    let top = h - 2 - band;
    let stone = if high {
        [138, 132, 124]
    } else {
        [150, 142, 128]
    };
    let shade = [104, 98, 90];
    canvas.ellipse_alpha(w / 2 + 2, h - 3, w / 2, 3, [24, 22, 20], 100);
    let along_x = same & (EAST | WEST) != 0;
    let along_y = same & (NORTH | SOUTH) != 0;
    let segment = |canvas: &mut Canvas, x: i32, y: i32, sw: i32, sh: i32| {
        canvas.rect(x, y, sw, sh, stone);
        canvas.rect(x, y + sh - 3, sw, 3, shade);
        canvas.rect(x, y, sw, 2, [176, 170, 158]);
        // Courses and joints.
        let mut cy = y + 5;
        while cy < y + sh - 3 {
            canvas.rect(x, cy, sw, 1, shade);
            cy += 5;
        }
        let mut cx = x + 6;
        while cx < x + sw {
            canvas.rect(cx, y, 1, sh, shade);
            cx += 8;
        }
        if high {
            // Merlons: teeth along the top edge.
            let mut mx = x;
            while mx < x + sw - 3 {
                canvas.rect(mx, y - 4, 4, 4, stone);
                mx += 8;
            }
        }
    };
    if along_x || !along_y {
        let x0 = if same & WEST != 0 { 0 } else { w / 4 };
        let x1 = if same & EAST != 0 { w } else { 3 * w / 4 };
        segment(canvas, x0, top, x1 - x0, h - top - 2);
    }
    if along_y {
        let y0 = if same & NORTH != 0 { 0 } else { top };
        segment(canvas, w / 2 - thick / 2, y0, thick, h - 2 - y0);
    }
    canvas.outline();
}

fn cavern_wall(canvas: &mut Canvas, rng: &mut Rng, variant: u8) {
    let (w, h) = (canvas.width, canvas.height);
    let pal = palette(TerrainKind::CavernWall);
    canvas.rect(0, 0, w, h, pal.base);
    let mut y = 5;
    while y < h {
        canvas.rect(0, y, w, 1, pal.dark);
        y += 7;
    }
    // Stalactites from the top, lit tips where the floor light hits.
    for _ in 0..4 {
        let x = 2 + rng.below(w - 4);
        let len = 5 + rng.below(7);
        for d in 0..len {
            let half = (len - d) / 3;
            canvas.rect(x - half, d, 2 * half + 1, 1, pal.light);
        }
    }
    for _ in 0..3 {
        let (mut x, mut y) = (rng.below(w), rng.below(h / 2));
        while y < h {
            canvas.put(x, y, pal.accent);
            x = (x + rng.below(3) - 1).clamp(0, w - 1);
            y += 1;
        }
    }
    if variant == 1 {
        canvas.put(w / 2, h - 6, [122, 222, 222]);
        canvas.put(w / 2 + 1, h - 5, [122, 222, 222]);
    }
    // The foot meets the floor in shadow.
    canvas.rect(0, h - 3, w, 3, pal.accent);
}

fn rails(canvas: &mut Canvas, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    let along_x = same & (EAST | WEST) != 0;
    let post = [84, 58, 34];
    let rail = [116, 82, 48];
    if along_x {
        for y in [2, h - 4] {
            canvas.rect(0, y, w, 2, rail);
            let mut x = 2;
            while x < w {
                canvas.rect(x, y - 1, 2, 4, post);
                x += 10;
            }
        }
    } else {
        for x in [2, w - 4] {
            canvas.rect(x, 0, 2, h, rail);
            let mut y = 2;
            while y < h {
                canvas.rect(x - 1, y, 4, 2, post);
                y += 10;
            }
        }
    }
}

fn bush(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 1, h - 6, 7, 2, [20, 32, 16], 90);
    for (dx, dy, r) in [(0, 0, 6), (-5, 2, 4), (5, 2, 4)] {
        canvas.ellipse(w / 2 + dx, h - 11 + dy, r + 1, r, OUTLINE);
        canvas.ellipse(w / 2 + dx, h - 11 + dy, r, r - 1, [58, 108, 44]);
    }
    for _ in 0..6 {
        let (x, y) = (w / 2 - 6 + rng.below(12), h - 16 + rng.below(9));
        canvas.put(x, y, [236, 224, 140]);
    }
}

fn reeds(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width, canvas.height);
    for _ in 0..7 {
        let x = 4 + rng.below(w - 8);
        let tall = 7 + rng.below(5);
        for d in 0..tall {
            canvas.put(x + d / 6, h - 4 - d, [72, 122, 62]);
        }
        canvas.rect(x + tall / 6 - 1, h - 6 - tall, 2, 4, [110, 76, 40]);
    }
}

fn town_dressing(canvas: &mut Canvas, variant: u8) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 1, h - 5, 8, 2, [30, 26, 20], 90);
    if variant % 2 == 0 {
        // Crates and a barrel by the street.
        canvas.rect(w / 2 - 9, h - 14, 9, 9, [146, 108, 64]);
        canvas.rect(w / 2 - 9, h - 14, 9, 2, [116, 84, 48]);
        canvas.rect(w / 2 - 5, h - 14, 1, 9, [116, 84, 48]);
        canvas.rect(w / 2 + 1, h - 12, 7, 7, [128, 92, 52]);
        canvas.ellipse(w / 2 + 7, h - 9, 4, 5, [104, 72, 40]);
        canvas.rect(w / 2 + 4, h - 11, 6, 1, [70, 50, 30]);
    } else {
        // A lamp post, lit: the town reads inhabited. Kept near a
        // fighter's height, not a tree's.
        canvas.rect(w / 2 - 1, h - 16, 2, 11, [52, 48, 52]);
        canvas.rect(w / 2 - 3, h - 21, 6, 5, [255, 214, 120]);
        canvas.rect(w / 2 - 4, h - 22, 8, 2, [52, 48, 52]);
    }
    canvas.outline();
}

fn milestone(canvas: &mut Canvas) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 1, h - 6, 5, 2, [30, 26, 20], 90);
    canvas.rect(w / 2 - 3, h - 15, 6, 10, [164, 158, 148]);
    canvas.rect(w / 2 - 3, h - 15, 6, 2, [190, 184, 172]);
    canvas.rect(w / 2 - 1, h - 12, 2, 4, [96, 92, 86]);
    canvas.outline();
}

fn crystals(canvas: &mut Canvas, rng: &mut Rng) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2, h - 5, 8, 2, [16, 14, 24], 110);
    for (dx, tall) in [(-4, 9), (0, 14), (4, 7)] {
        let x = w / 2 + dx + rng.below(3) - 1;
        for d in 0..tall {
            let half = (tall - d) / 5;
            let colour = if d > tall * 2 / 3 {
                [186, 244, 244]
            } else {
                [86, 188, 196]
            };
            canvas.rect(x - half, h - 5 - d, 2 * half + 1, 1, colour);
        }
    }
}
