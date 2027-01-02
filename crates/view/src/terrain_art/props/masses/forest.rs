//! The forest: floor under the fighters, canopy over them,
//! faded where they stand.

use super::super::super::{
    Canvas, EAST, NORTH, NORTH_EAST, NORTH_WEST, OUTLINE, Rgb, Rng, SOUTH, SOUTH_EAST, SOUTH_WEST,
    WEST, scale,
};

/// How opaque the canopy over one forest tile paints, given the
/// nearest standing fighter's distance in metres. Empty woods are
/// nearly solid; where troops pass, the leaves thin to a veil so
/// the fight stays readable under them. The fade is wide and
/// smooth, so a marching squad opens a soft clearing that closes
/// behind it rather than popping tiles on and off.
pub fn canopy_alpha(nearest_metres: f32) -> f32 {
    const VEIL: f32 = 0.34;
    const SOLID: f32 = 0.94;
    // Wide, so neighbouring tiles differ by a shade, not a step:
    // the clearing is a gradient across several tiles.
    let t = ((nearest_metres - 2.0) / 9.0).clamp(0.0, 1.0);
    let smooth = t * t * (3.0 - 2.0 * t);
    VEIL + (SOLID - VEIL) * smooth
}

/// The wood's floor: trunks to pass between, roots, ferns and
/// saplings, a fallen log now and then, and dappled shade. Mostly
/// transparent — the ground tile shows through, which is what
/// makes it a place troops move through rather than a picture
/// they move over. Exposed south edges get the big trunks; inside
/// the wood the trunks are slimmer and the undergrowth thicker.
pub(crate) fn tree(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    tree_kind(canvas, rng, variant, same, false);
}

/// The ancient wood's floor: the same grown mass, silver-barked
/// and taller-feeling — pale straight trunks, gold ferns, motes
/// of light. Elf forest, not a recoloured copse: the bark, the
/// litter and the canopy above all change together.
pub(crate) fn ancient_tree(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    tree_kind(canvas, rng, variant, same, true);
}

fn tree_kind(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8, ancient: bool) {
    let (w, h) = (canvas.width, canvas.height);
    let joined = same.count_ones();
    let pick = |common: Rgb, ancient_colour: Rgb| [common, ancient_colour][usize::from(ancient)];
    let bark = pick([96, 64, 36], [166, 176, 170]);
    let bark_lit = pick([128, 90, 52], [204, 214, 206]);
    let bark_dark = pick([66, 42, 24], [128, 138, 136]);
    let shade_pool = pick([22, 36, 18], [18, 40, 34]);
    // Dappled shade pools on the floor, heavier inside the wood.
    let shade = if joined >= 4 { 7 } else { 4 };
    for _ in 0..shade {
        let (x, y) = (rng.below(w), h / 3 + rng.below(2 * h / 3));
        canvas.ellipse_alpha(x, y, 5 + rng.below(6), 2 + rng.below(2), shade_pool, 90);
    }
    // A fallen log on some tiles, mossy side up.
    if variant % 5 == 2 {
        let y = h - 8 - rng.below(8);
        let x = 3 + rng.below(6);
        canvas.rect(x, y, w - 8, 4, [96, 70, 44]);
        canvas.rect(x, y, w - 8, 1, [122, 92, 58]);
        canvas.rect(x, y + 3, w - 8, 1, [70, 50, 30]);
        for _ in 0..5 {
            canvas.put(x + rng.below(w - 8), y, [86, 116, 52]);
        }
        canvas.ellipse(x + 1, y + 2, 2, 2, [150, 118, 78]);
    }
    // Trunks: two or three a tile, placed by variant so a wood is
    // not a plantation grid. Each stands on roots with a lit west
    // face; the south row of the wood grows the thick ones.
    let thick = if same & SOUTH == 0 { 4 } else { 3 } + i32::from(ancient);
    let trunks = 2 + i32::from(variant % 2);
    for i in 0..trunks {
        let tx = 4 + rng.below(w - 8);
        let foot = h - 2 - rng.below(h / 4);
        let top = foot - h / 2 - rng.below(h / 4);
        let tw = thick - i32::from(i == trunks - 1 && joined > 0);
        canvas.ellipse_alpha(tx + 2, foot, 6, 2, [20, 32, 16], 110);
        canvas.rect(tx - tw / 2, top, tw, foot - top, bark);
        canvas.rect(tx - tw / 2, top, 1, foot - top, bark_lit);
        canvas.rect(tx + tw / 2 - 1, top, 1, foot - top, bark_dark);
        // Bark furrows and a root flare at the foot.
        for y in (top + 3..foot - 2).step_by(4) {
            canvas.put(tx, y, bark_dark);
        }
        canvas.rect(tx - tw / 2 - 2, foot - 2, tw + 4, 2, bark_dark);
        canvas.put(tx - tw / 2 - 3, foot - 1, bark_dark);
        canvas.put(tx + tw / 2 + 2, foot - 1, bark_dark);
        // A low branch stub reaching out of the trunk.
        if rng.below(2) == 0 {
            let dir = if i % 2 == 0 { 1 } else { -1 };
            for step in 0..5 {
                canvas.put(tx + dir * (tw / 2 + step), top + 6 - step / 2, bark_dark);
            }
        }
    }
    // Ferns and saplings between the trunks: low green the troops
    // wade through, never tall enough to hide a fighter.
    for _ in 0..6 {
        let (x, y) = (2 + rng.below(w - 4), h / 2 + rng.below(h / 2 - 2));
        for (dx, dy) in [(-3, 0), (-2, -2), (0, -3), (2, -2), (3, 0), (0, -1)] {
            canvas.put(x + dx, y + dy, pick([58, 104, 44], [150, 164, 84]));
        }
        canvas.put(x, y, pick([40, 76, 32], [104, 138, 76]));
    }
    if variant % 3 == 0 {
        // A sapling: thin stem, small bright crown at knee height
        // in picture terms — under the canopy layer, over nothing.
        let x = 4 + rng.below(w - 8);
        let foot = h - 4 - rng.below(6);
        canvas.rect(x, foot - 9, 2, 9, bark);
        canvas.ellipse(x + 1, foot - 12, 5, 4, pick([66, 118, 48], [120, 168, 128]));
        canvas.ellipse(x - 1, foot - 14, 3, 2, pick([92, 146, 62], [216, 196, 120]));
    }
    // Leaf litter flecks where the light gets in.
    for _ in 0..10 {
        let litter = pick([140, 112, 62], [216, 196, 120]);
        canvas.put(rng.below(w), h / 3 + rng.below(2 * h / 3), litter);
    }
    if ancient {
        // Motes drifting in the light between the trunks.
        for _ in 0..8 {
            canvas.put(rng.below(w), rng.below(h), [248, 232, 170]);
        }
    }
}

/// One tile of canopy, drawn over the fighters and faded by
/// `canopy_alpha` where they stand. Individual crowns with lit
/// north-west faces and dark undersides, gaps where light falls
/// through to the floor, and scalloped borders where the wood
/// ends — a wood of trees, not a hedge. Joined sides carry crowns
/// across the seam; the fade, not opacity, is what keeps troops
/// inside it readable.
pub fn canopy(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    canopy_kind(canvas, rng, variant, same, false);
}

/// The ancient canopy: silver-green crowns with gold clusters,
/// the same joined mass and light gaps as the common wood.
pub fn ancient_canopy(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    canopy_kind(canvas, rng, variant, same, true);
}

fn canopy_kind(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8, ancient: bool) {
    let (w, h) = (canvas.width, canvas.height);
    let joined = same.count_ones();
    // Crowns: one main crown offset by variant, companions beside
    // it, and one reaching toward each joined neighbour so the
    // mass flows across seams. Exposed edges get smaller scallop
    // crowns, so the border reads as tree tops.
    let cx = w / 2 + (i32::from(variant % 5) - 2) * 2;
    let cy = h * 2 / 5 + (i32::from(variant / 5 % 3) - 1) * 3;
    let mut crowns: Vec<(i32, i32, i32, i32)> = vec![
        (cx, cy, w / 2 - 1, h / 3),
        (cx - w / 4, cy + 5, w / 4, h / 5),
        (cx + w / 4, cy + 4, w / 4, h / 5),
        (cx + 2, cy - h / 5, w / 3, h / 6),
    ];
    if same & NORTH != 0 {
        crowns.push((cx - 3, 1, w / 3, h / 6));
    }
    if same & SOUTH != 0 {
        crowns.push((cx + 3, h - 6, w / 3, h / 6));
    }
    if same & EAST != 0 {
        crowns.push((w - 1, cy + 2, w / 5, h / 4));
    }
    if same & WEST != 0 {
        crowns.push((1, cy - 2, w / 5, h / 4));
    }
    for (bit, x, y) in [
        (NORTH_EAST, w - 2, 2),
        (SOUTH_EAST, w - 2, h - 8),
        (SOUTH_WEST, 2, h - 8),
        (NORTH_WEST, 2, 2),
    ] {
        if same & bit != 0 {
            crowns.push((x, y, w / 5, h / 7));
        }
    }
    if joined > 0 {
        if same & SOUTH == 0 {
            for x in [w / 5, w / 2, 4 * w / 5] {
                crowns.push((x + rng.below(3) - 1, h - 14, w / 5, 6));
            }
        }
        if same & NORTH == 0 {
            for x in [w / 4, 3 * w / 4] {
                crowns.push((x, 6, w / 5, 6));
            }
        }
        if same & EAST == 0 {
            crowns.push((w - 5, h / 2, 5, h / 5));
        }
        if same & WEST == 0 {
            crowns.push((5, h / 2, 5, h / 5));
        }
    }
    // Light gaps: holes punched through the crowns where sun
    // reaches the floor. Fewer inside a deep wood, more at its
    // edge and over a lone tree.
    let gaps: Vec<(i32, i32, i32, i32)> = (0..if joined >= 6 { 5 } else { 6 })
        .map(|_| {
            (
                4 + rng.below(w - 8),
                4 + rng.below(h - 12),
                3 + rng.below(3),
                2 + rng.below(3),
            )
        })
        .collect();
    let in_ellipse = |x: i32, y: i32, e: &(i32, i32, i32, i32), pad: i32| {
        let (dx, dy) = (
            (x - e.0) as f32 / (e.2 + pad).max(1) as f32,
            (y - e.1) as f32 / (e.3 + pad).max(1) as f32,
        );
        dx * dx + dy * dy <= 1.0
    };
    let inside = |x: i32, y: i32, pad: i32| {
        crowns.iter().any(|e| in_ellipse(x, y, e, pad))
            && !gaps.iter().any(|e| in_ellipse(x, y, e, -pad))
    };
    let base: Rgb = [[49, 95, 39], [62, 116, 86]][usize::from(ancient)];
    for y in 0..h {
        for x in 0..w {
            if !inside(x, y, 0) {
                if inside(x, y, 1) {
                    canvas.put(x, y, OUTLINE);
                }
                continue;
            }
            // Crown shading: each pixel takes the light of the
            // crown it belongs to — lit toward its north-west,
            // dark at its underside — so crowns stay round and
            // separate inside the mass instead of flattening.
            let mut shade = 0.82f32;
            for e in &crowns {
                if in_ellipse(x, y, e, 0) {
                    let dx = (x - e.0) as f32 / e.2.max(1) as f32;
                    let dy = (y - e.1) as f32 / e.3.max(1) as f32;
                    shade = shade.max(1.24 - 0.52 * (dx * 0.6 + dy * 0.8 + 0.6));
                }
            }
            canvas.put(x, y, scale(base, shade.clamp(0.52, 1.3)));
        }
    }
    // Leaf clusters: bright tufts on the lit side, dark pockets
    // in the hollows, a few pale new leaves at the crown edges.
    for _ in 0..90 {
        let (x, y) = (rng.below(w), rng.below(h));
        if inside(x, y, 0) {
            let lit = x < cx && y < cy;
            canvas.put(x, y, scale(base, if lit { 1.5 } else { 1.22 }));
        }
    }
    if ancient {
        ancient_clusters(canvas, rng, &inside);
    }
    for _ in 0..5 {
        let (bx, by) = (rng.below(w), rng.below(h));
        for y in by - 2..=by + 2 {
            for x in bx - 3..=bx + 3 {
                if inside(x, y, 0) && (x - bx) * (x - bx) / 3 + (y - by) * (y - by) <= 5 {
                    canvas.put(x, y, scale(base, 0.72));
                }
            }
        }
    }
    // Seal joined edges: canopy, not outline, crosses the seam.
    seal_edges(canvas, same, scale(base, 0.9));
}

/// Repaint the boundary rows and columns on joined sides with the
/// prop's own colour, so two tiles of one mass meet without a dark
/// outline seam between them. Only pixels already painted are
/// touched, so the silhouette is unchanged.
pub(crate) fn seal_edges(canvas: &mut Canvas, same: u8, colour: Rgb) {
    let (w, h) = (canvas.width, canvas.height);
    let seal = |canvas: &mut Canvas, x: i32, y: i32| {
        if canvas.get(x, y).is_some() {
            canvas.put(x, y, colour);
        }
    };
    if same & NORTH != 0 {
        for x in 0..w {
            seal(canvas, x, 0);
        }
    }
    if same & SOUTH != 0 {
        for x in 0..w {
            seal(canvas, x, h - 1);
        }
    }
    if same & EAST != 0 {
        for y in 0..h {
            seal(canvas, w - 1, y);
        }
    }
    if same & WEST != 0 {
        for y in 0..h {
            seal(canvas, 0, y);
        }
    }
}

/// Gold blossom clusters and silvered leaf tips in the ancient
/// canopy, only where leaves already are.
fn ancient_clusters(canvas: &mut Canvas, rng: &mut Rng, inside: &impl Fn(i32, i32, i32) -> bool) {
    let (w, h) = (canvas.width, canvas.height);
    for (count, colour) in [(22, [232, 198, 104]), (14, [206, 226, 206])] {
        for _ in 0..count {
            let (x, y) = (rng.below(w), rng.below(h));
            if inside(x, y, 0) {
                canvas.put(x, y, colour);
            }
        }
    }
}
