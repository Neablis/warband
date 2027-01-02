//! The props that stand on a tile (M8 part 6): trees, houses, the
//! bridge rail, rocks, walls, cavern stone, and the sparse dressing
//! that keeps a field from reading as a board. Painted by
//! `terrain_art`'s canvas and palette, anchored at the tile's foot.

use sim::terrain::TerrainKind;

use super::{Canvas, EAST, NORTH, OUTLINE, Rng, SOUTH, WEST, hash, kind_seed, palette};

mod locales;
mod masses;

use masses::{ancient_canopy, ancient_tree, house, seal_edges, stone_hall, tree};
pub use masses::{building_variants, canopy_alpha};

/// Whether this tile carries a prop. Walls, houses, halls, trees and the
/// bridge rail always stand — a forest tile without its floor and
/// canopy would show as a bright square in the wood; the rest is
/// dressing, sparse by hash
/// of the tile's place so it never crowds the fighting.
pub fn prop_present(kind: TerrainKind, x: usize, y: usize) -> bool {
    let density = match kind {
        TerrainKind::Building
        | TerrainKind::LowWall
        | TerrainKind::HighWall
        | TerrainKind::CavernWall
        | TerrainKind::Bridge
        | TerrainKind::StoneHall => 100,
        TerrainKind::Forest | TerrainKind::AncientForest => 100,
        TerrainKind::Rock => 72,
        TerrainKind::Ruin => 46,
        TerrainKind::Marsh => 58,
        TerrainKind::Lava => 34,
        TerrainKind::Snow => 24,
        TerrainKind::Sand => 18,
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
            | TerrainKind::AncientForest
            | TerrainKind::Building
            | TerrainKind::StoneHall
            | TerrainKind::HighWall
            | TerrainKind::CavernWall
            | TerrainKind::Sand
            | TerrainKind::Snow
            | TerrainKind::Ruin
    );
    (side, if tall { side * 3 / 2 } else { side })
}

/// `variant` is the tile's own variant for most kinds; for a
/// building it is the packed whole-building variant from
/// `building_variants`, so joined tiles sample one big house.
pub fn prop(kind: TerrainKind, variant: u16, same: u8, px: u32) -> (u32, u32, Vec<u8>) {
    let (side, height) = prop_size(kind, px);
    let (side, height) = (
        i32::try_from(side).unwrap_or(32),
        i32::try_from(height).unwrap_or(32),
    );
    let mut canvas = Canvas::new(side, height);
    let small = (variant & 0xff) as u8;
    // A packed building variant is wide; wrap, never overflow.
    let mut rng = Rng(u32::from(variant).wrapping_mul(104729) + kind_seed(kind));
    match kind {
        TerrainKind::Forest => tree(&mut canvas, &mut rng, small, same),
        TerrainKind::Building => house(&mut canvas, variant, same),
        TerrainKind::Rock => rocks(&mut canvas, &mut rng, small, same),
        TerrainKind::Deep => rocks(&mut canvas, &mut rng, small, 0),
        TerrainKind::LowWall => wall(&mut canvas, small, same, false),
        TerrainKind::HighWall => wall(&mut canvas, small, same, true),
        TerrainKind::CavernWall => cavern_wall(&mut canvas, &mut rng, small),
        TerrainKind::Bridge => rails(&mut canvas, same),
        TerrainKind::Grass => bush(&mut canvas, &mut rng),
        TerrainKind::Mud | TerrainKind::Shallow => reeds(&mut canvas, &mut rng),
        TerrainKind::Town => town_dressing(&mut canvas, small),
        TerrainKind::Road => milestone(&mut canvas),
        TerrainKind::CavernFloor => crystals(&mut canvas, &mut rng),
        TerrainKind::Sand => locales::palm(&mut canvas, &mut rng, small, same),
        TerrainKind::Snow => locales::snow_pine(&mut canvas, &mut rng, small, same),
        TerrainKind::Marsh => locales::marsh_reeds(&mut canvas, &mut rng, small, same),
        TerrainKind::Lava => locales::lava_spire(&mut canvas, &mut rng, small, same),
        TerrainKind::Ruin => locales::ruin_columns(&mut canvas, &mut rng, small, same),
        TerrainKind::AncientForest => ancient_tree(&mut canvas, &mut rng, small, same),
        TerrainKind::StoneHall => stone_hall(&mut canvas, variant, same),
    }
    (
        u32::try_from(side).unwrap_or(32),
        u32::try_from(height).unwrap_or(32),
        canvas.bytes(),
    )
}

/// One forest tile's canopy, the layer over the fighters: same
/// size and anchoring as the forest prop, so the two sprites
/// stack into one wood. Faded by `canopy_alpha` where troops
/// stand, so the fight under the leaves stays readable.
pub fn canopy(variant: u8, same: u8, px: u32) -> (u32, u32, Vec<u8>) {
    canopy_for(TerrainKind::Forest, variant, same, px)
}

/// The canopy over one wooded tile, by kind: the common wood's
/// green crowns or the ancient wood's silver-gold. Other kinds
/// have no canopy and paint the common wood's, which no caller
/// asks for — the draw layer only spawns canopy over woods.
pub fn canopy_for(kind: TerrainKind, variant: u8, same: u8, px: u32) -> (u32, u32, Vec<u8>) {
    let (side, height) = prop_size(TerrainKind::Forest, px);
    let (side, height) = (
        i32::try_from(side).unwrap_or(32),
        i32::try_from(height).unwrap_or(48),
    );
    let mut canvas = Canvas::new(side, height);
    let mut rng = Rng(u32::from(variant) * 104729 + kind_seed(kind) + 0xca40);
    if kind == TerrainKind::AncientForest {
        ancient_canopy(&mut canvas, &mut rng, variant, same);
    } else {
        masses::canopy(&mut canvas, &mut rng, variant, same);
    }
    (
        u32::try_from(side).unwrap_or(32),
        u32::try_from(height).unwrap_or(48),
        canvas.bytes(),
    )
}

/// Rock: a boulder cluster alone, a joined massif with neighbours.
/// The massif's top is a lit plateau with strata that line up
/// across seams; an exposed south side is a cliff face — dark,
/// streaked, with a lip of light along its top — so a rock wall
/// reads as a wall, not a row of separate stones.
fn rocks(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    if same == 0 {
        canvas.ellipse_alpha(w / 2 + 2, h - 4, w * 2 / 5, 3, [24, 24, 28], 110);
        let big = w / 4 + i32::from(variant % 3);
        for (cx, cy, rx, ry) in [
            (w / 3, h - w / 4, big, w / 5),
            (2 * w / 3, h - w / 5, w / 5, w / 6),
            (w / 2, h - w / 3, w / 5, w / 4),
        ] {
            canvas.ellipse(cx, cy, rx + 1, ry + 1, OUTLINE);
            canvas.ellipse(cx, cy, rx, ry, [132, 128, 122]);
            canvas.ellipse(cx - rx / 3, cy - ry / 3, rx / 2, ry / 2, [164, 160, 152]);
            canvas.ellipse(cx + rx / 3, cy + ry / 3, rx / 2, ry / 3, [104, 100, 96]);
        }
        return;
    }
    let plateau = [134, 130, 122];
    let face = [96, 92, 88];
    let face_dark = [70, 66, 64];
    let x0 = if same & WEST != 0 { 0 } else { 2 };
    let x1 = if same & EAST != 0 { w } else { w - 2 };
    let top = if same & NORTH != 0 { 0 } else { 3 };
    // Where the plateau ends and the cliff face begins. A joined
    // south side has no face here; the face is on the front tile.
    let lip = if same & SOUTH != 0 { h } else { h / 2 };
    canvas.ellipse_alpha(w / 2 + 2, h - 3, w / 2, 3, [24, 24, 28], 100);
    // Plateau with fixed strata bands, so courses continue across
    // the seam instead of restarting per tile.
    canvas.rect(x0, top, x1 - x0, lip - top, plateau);
    for y in [6, 13, 20, 27] {
        if y > top && y < lip {
            canvas.rect(x0, y, x1 - x0, 1, [120, 116, 110]);
        }
    }
    // Embedded boulders and cracks, varied by tile.
    for _ in 0..2 {
        let (cx, cy) = (
            x0 + 4 + rng.below((x1 - x0 - 8).max(1)),
            top + 4 + rng.below((lip - top - 6).max(1)),
        );
        canvas.ellipse(cx, cy, 4, 3, [152, 148, 140]);
        canvas.ellipse(cx + 1, cy + 1, 3, 2, [122, 118, 112]);
    }
    for _ in 0..1 {
        let (mut x, mut y) = (x0 + rng.below((x1 - x0).max(1)), top);
        while y < lip - 4 {
            canvas.put(x, y, face_dark);
            x = (x + rng.below(3) - 1).clamp(x0, x1 - 1);
            y += 1;
        }
    }
    if lip < h {
        // The cliff face: a bright lip, then dark streaked stone
        // down to talus at the foot.
        canvas.rect(x0, lip, x1 - x0, 2, [178, 174, 164]);
        canvas.rect(x0, lip + 2, x1 - x0, h - lip - 2, face);
        let mut x = x0 + 3 + i32::from(variant % 4);
        while x < x1 {
            canvas.rect(x, lip + 2, 2, h - lip - 4, face_dark);
            x += 7;
        }
        for _ in 0..6 {
            let tx = x0 + rng.below((x1 - x0).max(1));
            canvas.ellipse(tx, h - 3, 3, 2, [122, 118, 112]);
        }
    }
    // Exposed sides slope: a light rim north, shade east and west.
    if same & NORTH == 0 {
        canvas.rect(x0, top, x1 - x0, 2, [178, 174, 164]);
    }
    if same & WEST == 0 {
        canvas.rect(x0, top, 2, h - top - 2, [164, 160, 152]);
    }
    if same & EAST == 0 {
        canvas.rect(x1 - 2, top, 2, h - top - 2, face_dark);
    }
    canvas.outline();
    seal_edges(canvas, same, plateau);
    if lip < h {
        for y in lip..h - 1 {
            if same & WEST != 0 {
                canvas.put(0, y, face);
            }
            if same & EAST != 0 {
                canvas.put(w - 1, y, face);
            }
        }
    }
}

/// A wall segment along its line: the mask says where the wall
/// continues, so a run joins up edge to edge, a corner turns round
/// a post, a T or cross grows a tower post, and an end caps in a
/// buttress. Courses and capstones sit at fixed heights and
/// merlons at fixed places, so a long wall is one wall. High walls
/// stand taller, with merlons along the top.
fn wall(canvas: &mut Canvas, variant: u8, same: u8, high: bool) {
    let (w, h) = (canvas.width, canvas.height);
    let thick = if high { w * 3 / 8 } else { w / 3 };
    let top = if high { h * 3 / 8 } else { h / 2 };
    let stone = if high {
        [138, 132, 124]
    } else {
        [150, 142, 128]
    };
    let shade = [104, 98, 90];
    let cap = [182, 176, 164];
    canvas.ellipse_alpha(w / 2 + 2, h - 3, w / 2, 3, [24, 22, 20], 100);
    let along_x = same & (EAST | WEST) != 0;
    let along_y = same & (NORTH | SOUTH) != 0;
    // One arm of the wall, from (x, y) spanning (sw, sh), with
    // courses, joints offset by variant, and a capstone top.
    let arm = |canvas: &mut Canvas, x: i32, y: i32, sw: i32, sh: i32| {
        canvas.rect(x, y, sw, sh, stone);
        canvas.rect(x, y + sh - 3, sw, 3, shade);
        canvas.rect(x, y, sw, 2, cap);
        let mut cy = y + 5;
        while cy < y + sh - 3 {
            canvas.rect(x, cy, sw, 1, shade);
            cy += 5;
        }
        let mut cx = x + 3 + i32::from(variant % 5);
        while cx < x + sw {
            canvas.rect(cx, y + 2, 1, sh - 2, shade);
            cx += 8;
        }
        if high {
            // Merlons at fixed places along the arm, so a run's
            // teeth march evenly across seams.
            let mut mx = x - x % 8;
            while mx < x + sw - 3 {
                if mx >= x {
                    canvas.rect(mx, y - 4, 4, 4, stone);
                    canvas.rect(mx, y - 4, 4, 1, cap);
                }
                mx += 8;
            }
        }
    };
    if along_x || !along_y {
        let x0 = if same & WEST != 0 { 0 } else { w / 4 };
        let x1 = if same & EAST != 0 { w } else { 3 * w / 4 };
        arm(canvas, x0, top, x1 - x0, h - top - 2);
    }
    if along_y {
        let y0 = if same & NORTH != 0 { 0 } else { top };
        let y1 = if same & SOUTH != 0 { h } else { h - 2 };
        arm(canvas, w / 2 - thick / 2, y0, thick, y1 - y0);
    }
    // A post where the wall turns, ends or stands alone: slightly
    // wider than the arm, capped, so corners and ends read as
    // built things rather than cut-off runs.
    let turns = along_x && along_y;
    let ends = same.count_ones() <= 1;
    if turns || ends {
        let post = thick + 4;
        let px = w / 2 - post / 2;
        canvas.rect(px, top - 3, post, h - top - 2 + 3, stone);
        canvas.rect(px, top - 3, post, 3, cap);
        canvas.rect(px, h - 5, post, 3, shade);
        canvas.rect(px + 2, top + 2, 1, h - top - 6, shade);
        canvas.rect(px + post - 3, top + 2, 1, h - top - 6, shade);
        if high {
            canvas.rect(px - 1, top - 7, post + 2, 4, stone);
            canvas.rect(px - 1, top - 7, post + 2, 1, cap);
        }
    }
    canvas.outline();
    seal_edges(canvas, same, stone);
    // Capstones seal in cap colour along the top of joined arms.
    if same & EAST != 0 {
        canvas.put(w - 1, top, cap);
        canvas.put(w - 1, top + 1, cap);
    }
    if same & WEST != 0 {
        canvas.put(0, top, cap);
        canvas.put(0, top + 1, cap);
    }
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
