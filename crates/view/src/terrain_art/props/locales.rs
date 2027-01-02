//! The locale props (terrain locales): a palm on the sand, a
//! snow pine, marsh reeds, an obsidian spire in the lava, broken
//! columns in the ruin. Each is neighbour-aware where the place
//! demands it — palms lean from joined sand, spires join into a
//! flow's crust, columns stand in rows where the ruin continues.

use super::super::{Canvas, EAST, Rng, WEST};
use super::masses::seal_edges;

/// Sand: mostly a palm — curved trunk, fronds, coconuts — some
/// tiles a dune mound with grass and driftwood instead, so a
/// beach is palms over sand, not a palm plantation. Palms lean
/// toward open sand (away from joined neighbours), as shore
/// palms lean from the wind off the water.
pub(crate) fn palm(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 3, h - 4, w * 2 / 5, 3, [120, 96, 56], 90);
    if variant % 4 == 3 {
        // A dune mound: lit crest, shadowed slip face, grass.
        canvas.ellipse(w / 2, h - 8, w / 2 - 2, 7, [232, 206, 152]);
        canvas.ellipse(w / 2 - 3, h - 11, w / 3, 5, [246, 228, 182]);
        canvas.ellipse(w / 2 + 5, h - 6, w / 4, 3, [206, 176, 120]);
        for _ in 0..6 {
            let x = 4 + rng.below(w - 8);
            let y = h - 10 - rng.below(5);
            canvas.put(x, y, [116, 132, 70]);
            canvas.put(x, y - 1, [140, 156, 88]);
            canvas.put(x + 1, y, [116, 132, 70]);
        }
        // Driftwood, bleached.
        canvas.rect(w / 2 - 8, h - 5, 14, 2, [196, 188, 172]);
        canvas.rect(w / 2 - 8, h - 5, 14, 1, [220, 214, 200]);
        canvas.put(w / 2 + 5, h - 7, [196, 188, 172]);
        canvas.outline();
        return;
    }
    // Lean away from the joined mass: a palm at the shore's edge
    // bends over the open side.
    let lean = (i32::from(same & WEST != 0) - i32::from(same & EAST != 0)) * 3
        + (i32::from(variant % 3) - 1) * 2;
    let foot_x = w / 2 - lean / 2;
    let foot_y = h - 3;
    let top_y = h / 4;
    // Curved trunk, ringed.
    let mut top_x = foot_x;
    for d in 0..(foot_y - top_y) {
        let t = d as f32 / (foot_y - top_y).max(1) as f32;
        let x = foot_x + (lean as f32 * t * t) as i32;
        let y = foot_y - d;
        top_x = x;
        let thick = if d < 4 { 4 } else { 3 };
        canvas.rect(x - thick / 2, y, thick, 1, [148, 112, 74]);
        canvas.put(x - thick / 2, y, [178, 142, 96]);
        if d % 4 == 3 {
            canvas.rect(x - thick / 2, y, thick, 1, [116, 86, 54]);
        }
    }
    // Fronds: arcs drooping from the crown, lit above.
    for (dx, dy, len) in [
        (-1, -1, 15),
        (1, -1, 15),
        (-1, 0, 16),
        (1, 0, 16),
        (0, -1, 13),
        (-1, 1, 12),
        (1, 1, 12),
    ] {
        for step in 0..len {
            let x = top_x + dx * step;
            let droop = step * step / 14;
            let y = top_y + dy * step / 3 + droop - 2;
            canvas.put(x, y, [58, 128, 62]);
            canvas.put(x, y - 1, [92, 164, 84]);
            if step % 3 == 2 {
                canvas.put(x, y + 1, [44, 104, 50]);
            }
        }
    }
    // Coconuts under the crown.
    for (dx, dy) in [(-2, 2), (1, 3), (3, 1)] {
        canvas.ellipse(top_x + dx, top_y + dy, 2, 2, [110, 84, 48]);
        canvas.put(top_x + dx - 1, top_y + dy - 1, [142, 112, 68]);
    }
    // Fallen frond and shells at the foot.
    canvas.rect(foot_x - 9, h - 4, 8, 1, [92, 124, 66]);
    for _ in 0..3 {
        canvas.put(3 + rng.below(w - 6), h - 3 - rng.below(3), [250, 240, 226]);
    }
}

/// Snow: a tiered pine under snow load, or a drift banked round
/// rocks where the variant says the wind won. Pines in a joined
/// snowfield stand in a loose wood; a lone pine is the landmark.
pub(crate) fn snow_pine(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 2, h - 4, w * 2 / 5, 3, [150, 170, 196], 100);
    if variant % 4 == 2 {
        // Drift mound over half-buried rocks.
        for (cx, rx) in [(w / 3, 7), (2 * w / 3, 6)] {
            canvas.ellipse(cx, h - 7, rx, 5, [128, 130, 134]);
            canvas.ellipse(cx - 2, h - 9, rx - 2, 3, [156, 158, 162]);
        }
        canvas.ellipse(w / 2, h - 6, w / 2 - 1, 6, [240, 246, 252]);
        canvas.ellipse(w / 2 - 4, h - 10, w / 3, 4, [252, 253, 255]);
        canvas.ellipse(w / 2 + 6, h - 5, w / 4, 2, [206, 220, 236]);
        for _ in 0..5 {
            canvas.put(rng.below(w), h - 12 + rng.below(7), [255, 255, 255]);
        }
        canvas.outline();
        return;
    }
    let cx = w / 2 + (i32::from(variant % 3) - 1) * 2;
    // Trunk, mostly buried.
    canvas.rect(cx - 2, h - 12, 4, 9, [92, 64, 42]);
    canvas.rect(cx - 2, h - 12, 1, 9, [122, 90, 58]);
    // Tiered boughs: dark blue-green triangles, snow on top of
    // each tier, wider where the wood is joined (sheltered).
    let spread = if same.count_ones() >= 3 { 2 } else { 0 };
    let tiers = 4;
    for tier in 0..tiers {
        let top = 2 + tier * (h - 14) / tiers;
        let bottom = top + (h - 10) / tiers + 3;
        let half = 4 + tier * 3 + spread;
        for y in top..bottom {
            let t = (y - top) as f32 / (bottom - top).max(1) as f32;
            let hw = (half as f32 * t) as i32 + 1;
            for x in cx - hw..=cx + hw {
                let shade = if x < cx { [44, 88, 70] } else { [34, 72, 58] };
                canvas.put(x, y, shade);
            }
        }
        // Snow load along the tier's upper edge.
        for x in cx - half / 2..=cx + half / 2 {
            canvas.put(x, top + (x - cx).abs() / 3, [246, 250, 254]);
        }
        for _ in 0..4 {
            let x = cx - half + rng.below(2 * half + 1);
            canvas.put(x, bottom - 2 - rng.below(3), [232, 240, 248]);
        }
    }
    // Snow cap on the leader.
    canvas.ellipse(cx, 3, 3, 2, [252, 253, 255]);
    // Drift at the foot, deeper on the sheltered side.
    canvas.ellipse(cx, h - 4, w / 3, 3, [244, 248, 252]);
    canvas.ellipse(cx - 4, h - 6, w / 5, 2, [252, 253, 255]);
}

/// Marsh: a dense reed bed with cattails over standing water,
/// lily pads at its foot. Joined marsh reads as one bed — reeds
/// reach the joined edges; an exposed edge thins to open pool.
pub(crate) fn marsh_reeds(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    // The pool the reeds stand in.
    canvas.ellipse(w / 2, h - 5, w / 2 - 1, 4, [70, 128, 122]);
    canvas.ellipse(w / 2 - 3, h - 6, w / 4, 2, [128, 178, 170]);
    for (dx, dy) in [(-9, -3), (8, -2), (3, -6)] {
        if (i32::from(variant) + dx) % 2 == 0 {
            canvas.ellipse(w / 2 + dx, h + dy, 3, 2, [74, 128, 66]);
            canvas.put(w / 2 + dx, h + dy, [236, 196, 210]);
        }
    }
    let x0 = if same & WEST != 0 { 1 } else { 4 };
    let x1 = if same & EAST != 0 { w - 2 } else { w - 5 };
    let reeds = 11 + i32::from(variant % 4);
    for i in 0..reeds {
        let x = x0 + rng.below((x1 - x0).max(1));
        let tall = 12 + rng.below(10);
        let lean = rng.below(3) - 1;
        for d in 0..tall {
            let colour = if d > tall * 2 / 3 {
                [104, 148, 78]
            } else {
                [72, 122, 62]
            };
            canvas.put(x + lean * d / 8, h - 4 - d, colour);
            if i % 3 == 0 {
                canvas.put(x + 1 + lean * d / 8, h - 4 - d, [86, 134, 70]);
            }
        }
        // Cattail heads on some stems.
        if i % 3 == 1 {
            let hx = x + lean * tall / 8;
            canvas.rect(hx - 1, h - 6 - tall, 2, 5, [110, 76, 40]);
            canvas.put(hx, h - 8 - tall, [150, 120, 72]);
        }
    }
    // A frog's-eye glint: two pale dots on a pad, now and then.
    if variant % 5 == 0 {
        canvas.put(w / 2 - 8, h - 7, [168, 196, 92]);
        canvas.put(w / 2 - 6, h - 7, [168, 196, 92]);
    }
    seal_edges(canvas, same, [72, 122, 62]);
}

/// Lava: black obsidian spires and glassy shards over the crust,
/// a glowing vent at their foot. In a joined flow the spires
/// cluster into a crust ridge reaching the joined edges; alone,
/// one horn of glass. Demon country: the stone is black and
/// sharp, the light only from below.
pub(crate) fn lava_spire(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    // Glow pooled under the spires, not a soft shadow.
    canvas.ellipse_alpha(w / 2, h - 4, w / 4, 2, [255, 110, 32], 90);
    let joined = same.count_ones();
    let spires: &[(i32, i32, i32)] = if joined >= 1 {
        &[(-9, 15, 5), (-2, 22, 6), (6, 17, 5), (11, 11, 4)]
    } else {
        &[(-6, 13, 5), (2, 21, 6), (9, 10, 4)]
    };
    for &(dx, tall, half) in spires {
        let cx = w / 2 + dx + rng.below(3) - 1;
        let tall = tall + i32::from(variant % 3) * 2;
        for d in 0..tall {
            let t = d as f32 / tall.max(1) as f32;
            let hw = ((half as f32) * (1.0 - t)) as i32;
            let lean = (t * t * 3.0) as i32 * if dx < 0 { -1 } else { 1 };
            for x in cx - hw + lean..=cx + hw + lean {
                // Obsidian: near-black glass, a cold blue-grey
                // facet on the lit side, ember light at the base.
                let colour = if d < 3 {
                    [92, 48, 40]
                } else if x < cx + lean {
                    [52, 54, 68]
                } else {
                    [30, 30, 40]
                };
                canvas.put(x, h - 4 - d, colour);
            }
            // A glassy glint running up one facet.
            if d % 4 == 1 {
                canvas.put(cx - hw / 2 + lean, h - 4 - d, [150, 168, 196]);
            }
        }
        canvas.put(
            cx + if dx < 0 { -3 } else { 3 },
            h - 4 - tall,
            [190, 205, 228],
        );
    }
    // Shards and cooled bombs round the foot, cracks glowing
    // between them toward joined lava.
    for _ in 0..5 {
        let (x, y) = (3 + rng.below(w - 6), h - 3 - rng.below(4));
        canvas.ellipse(x, y, 3, 2, [36, 34, 44]);
        canvas.put(x - 1, y - 1, [92, 100, 120]);
    }
    // Embers rising off the vent.
    for _ in 0..6 {
        canvas.put(
            w / 2 - 8 + rng.below(16),
            h - 10 - rng.below(h - 12),
            [255, 176, 72],
        );
    }
    canvas.outline();
    seal_edges(canvas, same, [44, 42, 54]);
}

/// Ruin: broken columns — one standing tall with its capital,
/// one snapped, one fallen in drums — over rubble. In a joined
/// ruin the columns keep a row's spacing toward the joined
/// sides, the ghost of a colonnade; alone, a single broken
/// pillar in the grass of the place.
pub(crate) fn ruin_columns(canvas: &mut Canvas, rng: &mut Rng, variant: u8, same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    canvas.ellipse_alpha(w / 2 + 2, h - 3, w * 2 / 5, 3, [52, 48, 38], 100);
    let stone = [160, 152, 134];
    let stone_dark = [110, 102, 88];
    let stone_lit = [190, 182, 164];
    // Rubble first: angular chunks, moss on the shaded side.
    for _ in 0..7 {
        let (x, y) = (3 + rng.below(w - 6), h - 3 - rng.below(6));
        let rw = 3 + rng.below(4);
        canvas.rect(x, y, rw, 2, stone_dark);
        canvas.rect(x, y, rw, 1, stone);
        if rng.below(2) == 0 {
            canvas.put(x + rw - 1, y, [96, 128, 72]);
        }
    }
    let column = |canvas: &mut Canvas, cx: i32, tall: i32, capital: bool, broken: bool| {
        let foot = h - 4;
        // Plinth.
        canvas.rect(cx - 4, foot - 2, 9, 2, stone_dark);
        canvas.rect(cx - 4, foot - 2, 9, 1, stone_lit);
        // Fluted shaft.
        for y in foot - 2 - tall..foot - 2 {
            canvas.rect(cx - 3, y, 7, 1, stone);
            canvas.rect(cx - 3, y, 1, 1, stone_lit);
            canvas.rect(cx + 3, y, 1, 1, stone_dark);
            canvas.put(cx - 1, y, stone_dark);
            canvas.put(cx + 1, y, stone_dark);
        }
        // Drum joints.
        let mut y = foot - 8;
        while y > foot - 2 - tall {
            canvas.rect(cx - 3, y, 7, 1, stone_dark);
            y -= 7;
        }
        if capital {
            canvas.rect(cx - 5, foot - 5 - tall, 11, 3, stone);
            canvas.rect(cx - 5, foot - 5 - tall, 11, 1, stone_lit);
            canvas.rect(cx - 4, foot - 2 - tall, 9, 1, stone_dark);
        } else if broken {
            // A jagged snap, moss in the break.
            for (dx, dy) in [(-3, 0), (-1, -2), (1, -1), (3, 0)] {
                canvas.put(cx + dx, foot - 2 - tall + dy, stone_lit);
            }
            canvas.put(cx, foot - 3 - tall, [96, 128, 72]);
        }
    };
    let joined_x = same & (EAST | WEST) != 0;
    match variant % 4 {
        0 => {
            column(canvas, w / 2 - 4, 27, true, false);
        }
        1 => {
            column(canvas, w / 2, 30, false, true);
            // A fallen drum beside it.
            canvas.ellipse(w / 2 + 9, h - 6, 4, 3, stone);
            canvas.ellipse(w / 2 + 9, h - 6, 2, 2, stone_dark);
        }
        2 => {
            // An arch fragment: two stubs and a lintel, one end
            // dropped.
            column(canvas, w / 2 - 9, 18, false, false);
            column(canvas, w / 2 + 9, 11, false, true);
            for x in w / 2 - 13..=w / 2 + 4 {
                let drop = (x - (w / 2 - 13)) / 6;
                canvas.rect(x, h - 27 + drop, 1, 4, stone);
                canvas.put(x, h - 27 + drop, stone_lit);
            }
        }
        _ => {
            column(canvas, w / 2 + 5, 23, true, false);
            column(canvas, w / 2 - 9, 10, false, true);
        }
    }
    if joined_x && variant % 2 == 0 {
        // The colonnade continues: a stub at the joined edge,
        // on some tiles only, so the row reads without clutter.
        if same & EAST != 0 {
            column(canvas, w - 2, 9, false, true);
        }
        if same & WEST != 0 {
            column(canvas, 1, 9, false, true);
        }
    }
    // Ivy climbing one shaft.
    for _ in 0..8 {
        let y = h - 6 - rng.below(16);
        canvas.put(w / 2 - 8 + rng.below(4), y, [84, 124, 64]);
    }
    canvas.outline();
    seal_edges(canvas, same, stone_dark);
}
