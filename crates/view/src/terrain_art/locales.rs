//! The locale grounds (terrain locales): dune ripples and
//! shells, snow drifts, marsh pools, lava crust, broken
//! flagstones, silver leaf litter, granite slabs. Painted by
//! `terrain_art`'s canvas and palette, neighbour-aware where
//! the place demands it — wet sand at the waterline, pools
//! reaching open water, cracks running to joined lava.

use sim::terrain::TerrainKind;

use super::{Canvas, Palette, Rng, TileLook, hash, is_water};

pub(super) fn sand_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Dune ripples: wavy crest lines whose phase follows the
    // variant, so a beach is wind-worked, not stippled. Against
    // water the sand is wet and flat instead — no crests, a
    // darker sheen and foam flecks on the water side.
    let wet = look.edges.iter().any(|e| e.is_some_and(is_water));
    if wet {
        for _ in 0..5 {
            let (x, y) = (rng.below(side), rng.below(side));
            canvas.ellipse(x, y, 6, 2, pal.dark);
        }
        for (edge, neighbour) in look.edges.iter().enumerate() {
            if neighbour.is_some_and(is_water) {
                for at in 0..side {
                    let (x, y) = match edge {
                        0 => (at, 1),
                        1 => (side - 2, at),
                        2 => (at, side - 2),
                        _ => (1, at),
                    };
                    if hash(x as u32, y as u32, 0x5a17) % 100 < 45 {
                        canvas.put(x, y, [240, 248, 244]);
                    }
                }
            }
        }
    } else {
        for row in 0..4 {
            let base_y = 4 + row * side / 4;
            for x in 0..side {
                let wave = ((x + i32::from(look.variant) * 3 + row * 5) % 12) - 6;
                let y = base_y + wave.abs() / 3 - 1;
                canvas.put(x, y, pal.light);
                canvas.put(x, y + 1, pal.dark);
            }
        }
        // Dune-grass flecks on some variants, away from the shore.
        if look.variant % 3 == 0 {
            for _ in 0..4 {
                let (x, y) = (2 + rng.below(side - 4), 2 + rng.below(side - 4));
                canvas.put(x, y, [116, 132, 70]);
                canvas.put(x, y - 1, [140, 156, 88]);
                canvas.put(x + 1, y, [116, 132, 70]);
            }
        }
    }
    // Shells: little pale fans with a pink hinge, the beach's
    // signature at a glance.
    for _ in 0..3 {
        let (x, y) = (3 + rng.below(side - 6), 3 + rng.below(side - 6));
        canvas.rect(x - 1, y, 3, 1, pal.accent);
        canvas.rect(x, y + 1, 1, 1, [232, 172, 160]);
        canvas.put(x - 1, y + 1, pal.accent);
        canvas.put(x + 1, y + 1, pal.accent);
    }
}

pub(super) fn snow_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Drifts: broad soft mounds, lit on top with a blue shadow
    // crescent under each, banked deeper where the snow meets
    // rock or a wall to pile against.
    let banked = look.edges.iter().any(|e| {
        matches!(
            e,
            Some(
                TerrainKind::Rock
                    | TerrainKind::HighWall
                    | TerrainKind::LowWall
                    | TerrainKind::StoneHall
                    | TerrainKind::Building
            )
        )
    });
    let drifts = if banked { 5 } else { 3 };
    for _ in 0..drifts {
        let (x, y) = (rng.below(side), rng.below(side));
        let rx = 7 + rng.below(6);
        canvas.ellipse(x, y + 2, rx, 3, pal.dark);
        canvas.ellipse(x, y, rx, 3, pal.light);
        canvas.ellipse(x - rx / 3, y - 1, rx / 2, 2, [255, 255, 255]);
    }
    // Wind crust lines and ice sparkle.
    for row in 0..3 {
        let y = 5 + row * side / 3 + i32::from(look.variant % 3);
        let start = rng.below(8);
        let mut x = start;
        while x < side - 5 {
            canvas.rect(x, y.min(side - 1), 5, 1, pal.accent);
            x += 10 + rng.below(6);
        }
    }
    for _ in 0..6 {
        canvas.put(rng.below(side), rng.below(side), [255, 255, 255]);
    }
    // A trampled variant: boot-dark hollows where a path crosses.
    if look.variant % 4 == 1 {
        for step in 0..5 {
            let x = 4 + step * side / 5;
            let y = side / 2 + if step % 2 == 0 { -2 } else { 2 };
            canvas.ellipse(x, y, 2, 1, pal.dark);
        }
    }
}

pub(super) fn marsh_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Standing pools among the tussocks; a pool reaches toward
    // open water where the marsh meets it, so the crossing
    // reads as one wet place, not green tiles by a river.
    for (edge, neighbour) in look.edges.iter().enumerate() {
        if neighbour.is_some_and(is_water) {
            let (x, y) = match edge {
                0 => (side / 2, 2),
                1 => (side - 3, side / 2),
                2 => (side / 2, side - 3),
                _ => (2, side / 2),
            };
            canvas.ellipse(x, y, 8, 4, pal.accent);
            canvas.ellipse(x - 2, y - 1, 4, 2, [128, 178, 170]);
        }
    }
    for _ in 0..3 {
        let (x, y) = (6 + rng.below(side - 12), 6 + rng.below(side - 12));
        canvas.ellipse(x, y, 5 + rng.below(4), 3, pal.accent);
        canvas.ellipse(x - 1, y - 1, 3, 1, [140, 190, 180]);
        // A lily pad or two on the still water.
        if rng.below(2) == 0 {
            canvas.ellipse(x + 2, y + 1, 2, 1, [74, 128, 66]);
            canvas.put(x + 2, y + 1, [236, 196, 210]);
        }
    }
    // Tussock mounds and reed flecks in the wet grass.
    for _ in 0..6 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 4, 2, pal.dark);
        canvas.ellipse(x, y - 1, 3, 1, pal.light);
    }
    for _ in 0..10 {
        let (x, y) = (1 + rng.below(side - 2), 2 + rng.below(side - 3));
        canvas.put(x, y, [86, 130, 66]);
        canvas.put(x, y - 1, [104, 148, 78]);
    }
}

pub(super) fn lava_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Cooled crust plates: dark slabs with lit rims, split by
    // glowing cracks. Cracks run to joined lava edges at fixed
    // places so a flow's veins continue across seams; against
    // other ground the crust cools to a dark rim.
    for _ in 0..6 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 7 + rng.below(5), 5 + rng.below(3), pal.dark);
        canvas.ellipse(x - 1, y - 1, 6, 4, pal.base);
        canvas.ellipse(x - 2, y - 2, 4, 2, pal.light);
        canvas.ellipse(x - 3, y - 3, 2, 1, [116, 96, 92]);
    }
    let glow = |canvas: &mut Canvas, x: i32, y: i32| {
        canvas.put(x, y, [255, 150, 48]);
    };
    // One wandering crack with a yellow-hot heart, and a
    // shorter branch on some variants.
    for crack in 0..2 {
        if crack == 1 && look.variant % 2 == 0 {
            break;
        }
        let (mut x, mut y) = (rng.below(side), 0);
        while y < side {
            glow(canvas, x, y);
            if y % 3 == 0 {
                canvas.put(x, y, [255, 205, 80]);
            }
            if rng.below(4) == 0 {
                glow(canvas, x + 1, y);
            }
            x = (x + rng.below(3) - 1).clamp(0, side - 1);
            y += 1;
        }
    }
    // Veins reaching joined edges, cooled rims on exposed ones.
    for (edge, neighbour) in look.edges.iter().enumerate() {
        match neighbour {
            Some(TerrainKind::Lava) => {
                for at in [side / 2] {
                    for d in 0..3 {
                        let (x, y) = match edge {
                            0 => (at, d),
                            1 => (side - 1 - d, at),
                            2 => (at, side - 1 - d),
                            _ => (d, at),
                        };
                        canvas.put(x, y, [214, 96, 36]);
                    }
                }
            }
            Some(_) => {
                for at in 0..side {
                    let (x, y) = match edge {
                        0 => (at, 0),
                        1 => (side - 1, at),
                        2 => (at, side - 1),
                        _ => (0, at),
                    };
                    if hash(x as u32, y as u32, 0x1a7a) % 100 < 75 {
                        canvas.put(x, y, pal.dark);
                    }
                }
            }
            None => {}
        }
    }
    // Embers resting on the crust.
    for _ in 0..5 {
        canvas.put(rng.below(side), rng.below(side), [255, 170, 64]);
    }
}

pub(super) fn ruin_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Broken flagstones: big offset slabs, some missing to dark
    // earth, moss in the joints. The variant chooses which
    // stones are gone, so no two ruin tiles break the same way.
    let course = (side / 4).max(4);
    let mut y = 0;
    let mut row = 0;
    while y < side {
        let mut x = if row % 2 == 0 { 0 } else { -course / 2 };
        while x < side {
            let gone = hash(
                (x / course.max(1)) as u32,
                row as u32,
                0x9e17 + u32::from(look.variant),
            ) % 100
                < 18;
            if gone {
                canvas.rect(x, y, course, course, [84, 72, 52]);
                canvas.ellipse(x + course / 2, y + course / 2, 3, 2, pal.accent);
            } else {
                canvas.rect(x, y, course, 1, pal.dark);
                canvas.rect(x, y, 1, course, pal.dark);
                canvas.rect(x + 1, y + 1, course - 2, 1, pal.light);
            }
            x += course;
        }
        y += course;
        row += 1;
    }
    // Cracks and moss creeping over the stone.
    for _ in 0..2 {
        let (mut x, mut y) = (rng.below(side), rng.below(side / 2));
        for _ in 0..9 {
            canvas.put(x, y, pal.dark);
            x = (x + rng.below(3) - 1).clamp(0, side - 1);
            y = (y + 1).min(side - 1);
        }
    }
    for _ in 0..5 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 3, 2, pal.accent);
        canvas.put(x, y, [122, 156, 88]);
    }
}

pub(super) fn ancient_forest_texture(
    canvas: &mut Canvas,
    _look: TileLook,
    pal: Palette,
    rng: &mut Rng,
) {
    let side = canvas.width;
    // Silver leaf litter and gold flecks under the tall trees,
    // mossy hummocks, pale roots crossing the floor. Brighter
    // and cooler than the common wood's brown litter.
    for _ in 0..8 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 4, 2, pal.dark);
        canvas.ellipse(x, y - 1, 3, 1, pal.light);
    }
    for _ in 0..12 {
        let (x, y) = (rng.below(side - 2), rng.below(side));
        canvas.rect(x, y, 2, 1, [196, 204, 196]);
    }
    for _ in 0..6 {
        canvas.put(rng.below(side), rng.below(side), pal.accent);
    }
    // A pale root snaking across some tiles.
    let (mut x, mut y) = (0, rng.below(side));
    while x < side {
        canvas.put(x, y, [172, 178, 170]);
        canvas.put(x, y + 1, [140, 148, 142]);
        y = (y + rng.below(3) - 1).clamp(0, side - 2);
        x += 1;
    }
    for _ in 0..6 {
        let (x, y) = (2 + rng.below(side - 4), 2 + rng.below(side - 4));
        canvas.put(x, y, [150, 178, 110]);
        canvas.put(x, y - 1, pal.accent);
        canvas.put(x + 1, y, [120, 156, 92]);
    }
}

pub(super) fn stone_hall_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Great granite slabs with tight joints — dwarf paving, not
    // town cobbles — and a gold rune inlaid in some, worn bright
    // where feet pass.
    let course = (side / 3).max(5);
    let mut y = 0;
    let mut row = 0;
    while y < side {
        canvas.rect(0, y, side, 1, pal.dark);
        let mut x = if row % 2 == 0 { 0 } else { course / 2 };
        while x < side {
            canvas.rect(x, y, 1, course, pal.dark);
            canvas.rect(x + 1, y + 1, course - 2, 1, pal.light);
            x += course;
        }
        y += course;
        row += 1;
    }
    if look.variant % 3 == 0 {
        // One angular rune, gold in the stone.
        let (x, y) = (side / 2, side / 2);
        canvas.rect(x, y - 4, 1, 9, pal.accent);
        canvas.put(x + 1, y - 3, pal.accent);
        canvas.put(x + 2, y - 2, pal.accent);
        canvas.put(x + 1, y + 1, pal.accent);
        canvas.put(x + 2, y + 2, pal.accent);
    }
    for _ in 0..4 {
        canvas.put(rng.below(side), rng.below(side), pal.accent);
    }
}
