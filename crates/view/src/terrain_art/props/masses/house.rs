//! The house: joined building tiles sample one big house
//! painted in whole-building coordinates.

use super::super::super::{Canvas, OUTLINE, Rgb, hash, scale};

/// The packed variant one building tile paints from: this tile's
/// detail and the building's style in the low bits, then the
/// tile's column and row-from-the-south inside its building, then
/// the building's span in tiles. A plain small variant (a lone
/// house in a test) decodes as a 1x1 building.
fn pack_building(
    style: u8,
    detail: u8,
    col: usize,
    row: usize,
    span_x: usize,
    span_y: usize,
) -> u16 {
    u16::from(detail & 3)
        | u16::from(style & 3) << 2
        | (col.min(7) as u16) << 4
        | (row.min(7) as u16) << 7
        | ((span_x.saturating_sub(1).min(7)) as u16) << 10
        | ((span_y.saturating_sub(1).min(7)) as u16) << 13
}

/// One packed variant per tile of the grid: joined building tiles
/// share their building's style, detail and span, and know their
/// place inside it, so the whole footprint paints as one big
/// house. Non-building tiles get 0. Deterministic in the grid.
pub fn building_variants(
    width: usize,
    height: usize,
    is_building: impl Fn(usize, usize) -> bool,
) -> Vec<u16> {
    let mut variants = vec![0u16; width * height];
    let mut seen = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            if seen[y * width + x] || !is_building(x, y) {
                continue;
            }
            let mut tiles = Vec::new();
            let mut stack = vec![(x, y)];
            seen[y * width + x] = true;
            while let Some((cx, cy)) = stack.pop() {
                tiles.push((cx, cy));
                for (dx, dy) in [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)] {
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if let (Ok(nx), Ok(ny)) = (usize::try_from(nx), usize::try_from(ny))
                        && nx < width
                        && ny < height
                        && !seen[ny * width + nx]
                        && is_building(nx, ny)
                    {
                        seen[ny * width + nx] = true;
                        stack.push((nx, ny));
                    }
                }
            }
            let min_x = tiles.iter().map(|t| t.0).min().unwrap_or(x);
            let max_x = tiles.iter().map(|t| t.0).max().unwrap_or(x);
            let min_y = tiles.iter().map(|t| t.1).min().unwrap_or(y);
            let max_y = tiles.iter().map(|t| t.1).max().unwrap_or(y);
            let seed = hash(min_x as u32, min_y as u32, 0xb011_d1e5);
            let style = (seed % 4) as u8;
            let detail = ((seed >> 4) % 4) as u8;
            for (tx, ty) in tiles {
                variants[ty * width + tx] = pack_building(
                    style,
                    detail,
                    tx - min_x,
                    ty - min_y,
                    max_x - min_x + 1,
                    max_y - min_y + 1,
                );
            }
        }
    }
    variants
}

/// One tile of a house, sampled from the whole building's picture.
/// The building is laid out once in its own coordinates — one hip
/// or gable roof with a single ridge, one door under a porch,
/// windows spaced across the whole facade, chimneys on the ridge
/// — and this tile paints the slice that falls on it, so joined
/// tiles make one big house and a lone tile makes a cottage.
/// Style varies the roof and walls (tile, timber-framed, stone,
/// thatch); detail varies the size and furnishing.
pub(crate) fn house(canvas: &mut Canvas, variant: u16, _same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    let detail = (variant & 3) as i32;
    let style = usize::from(variant >> 2 & 3);
    let col = i32::from(variant >> 4 & 7);
    let row = i32::from(variant >> 7 & 7);
    let span_x = i32::from(variant >> 10 & 7) + 1;
    let span_y = i32::from(variant >> 13 & 7) + 1;
    // Art pixels per 32px tile, so geometry scales with the tile.
    let s = (w / 32).max(1);
    let roof = [[150, 64, 48], [128, 72, 52], [96, 88, 104], [172, 138, 78]][style];
    let walls = [
        [206, 188, 156],
        [214, 196, 168],
        [168, 160, 148],
        [198, 176, 142],
    ][style];
    // The whole building's picture: span_x tiles wide, span_y
    // tiles deep plus the half-tile the roof grows north.
    let gw = span_x * w;
    let gh = span_y * w + h - w;
    let margin = if span_x == 1 {
        [5, 4, 2, 3][detail as usize] * s
    } else {
        3 * s
    };
    let x0 = margin;
    let x1 = gw - margin;
    let roof_top = if span_y == 1 && detail == 0 {
        7 * s
    } else {
        2 * s
    };
    let facade_h = match (span_x > 1 || span_y > 1, detail) {
        (true, 2) => 30 * s,
        (true, _) => 25 * s,
        (false, 0) => 17 * s,
        (false, 2) => 27 * s,
        _ => 21 * s,
    };
    let eaves = gh - facade_h;
    let wall_bottom = gh - 2 * s;
    // One door, centred on the building, wider on a big house,
    // under a little porch roof on posts.
    let door_w = if gw >= 3 * w { 11 * s } else { 6 * s };
    let door_x = gw / 2 - door_w / 2;
    let door_top = wall_bottom - 13 * s;
    // Windows spaced across the whole facade, lit by a hash of
    // their place in the building, never a per-tile stamp.
    let win_rows: &[i32] = if facade_h >= 25 * s {
        &[eaves + 5 * s, eaves + 15 * s]
    } else {
        &[eaves + 6 * s]
    };
    let mut windows: Vec<(i32, i32, bool)> = Vec::new();
    let mut wx = x0 + 7 * s;
    while wx + 6 * s <= x1 - 4 * s {
        for &wy in win_rows {
            let over_door = wx + 6 * s > door_x - 3 * s
                && wx < door_x + door_w + 3 * s
                && wy + 6 * s > door_top - 4 * s;
            if !over_door {
                let lit = hash(wx as u32, wy as u32, 0x11fe + style as u32) % 2 == 0;
                windows.push((wx, wy, lit));
            }
        }
        wx += 17 * s;
    }
    // Chimneys on the ridge: one on a cottage, two on a hall.
    let chimneys: Vec<i32> = if gw >= 3 * w {
        vec![x0 + gw / 5, x1 - gw / 5 - 5 * s]
    } else {
        vec![x1 - 11 * s]
    };
    // Dormers break the south slope of a deep or tall house.
    let dormers: Vec<i32> = if eaves - roof_top > 20 * s && detail % 2 == 1 {
        let mut spots = Vec::new();
        let mut dx = x0 + 12 * s;
        while dx + 8 * s < x1 - 6 * s {
            spots.push(dx);
            dx += 26 * s;
        }
        spots
    } else {
        Vec::new()
    };

    let layout = Layout {
        s,
        style,
        roof,
        walls,
        gw,
        x0,
        x1,
        roof_top,
        eaves,
        wall_bottom,
        door_w,
        door_x,
        door_top,
        windows,
        chimneys,
        dormers,
    };
    // This tile's window into the building: columns run west to
    // east, rows from the south; the picture grows north over the
    // tile behind, as every tall prop does.
    let origin_x = col * w;
    let origin_y = (span_y - 1 - row) * w;
    canvas.ellipse_alpha(w / 2 + 2, h - 2, w / 2, 3, [30, 24, 18], 100);
    for y in 0..h {
        for x in 0..w {
            let (gx, gy) = (origin_x + x, origin_y + y);
            if let Some(colour) = layout.paint(gx, gy) {
                // Outline in building coordinates, so the ink
                // follows the house and never the tile seams.
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| layout.paint(gx + dx, gy + dy).is_none());
                canvas.put(x, y, if edge { OUTLINE } else { colour });
            }
        }
    }
}

/// One whole building laid out in its own coordinates, sampled
/// tile by tile. The seams agree because the function is one.
struct Layout {
    s: i32,
    style: usize,
    roof: Rgb,
    walls: Rgb,
    gw: i32,
    x0: i32,
    x1: i32,
    roof_top: i32,
    eaves: i32,
    wall_bottom: i32,
    door_w: i32,
    door_x: i32,
    door_top: i32,
    windows: Vec<(i32, i32, bool)>,
    chimneys: Vec<i32>,
    dormers: Vec<i32>,
}

impl Layout {
    fn paint(&self, gx: i32, gy: i32) -> Option<Rgb> {
        let Layout {
            s,
            roof,
            walls,
            roof_top,
            eaves,
            ..
        } = *self;
        let chimneys = &self.chimneys;
        let dormers = &self.dormers;
        // Chimneys stand on the ridge, over the roof.
        for &cx in chimneys {
            if (cx..cx + 4 * s).contains(&gx) && (roof_top - 2 * s..roof_top + 9 * s).contains(&gy)
            {
                return Some(if gy < roof_top {
                    [104, 88, 76]
                } else if gx == cx {
                    [156, 136, 116]
                } else {
                    [140, 120, 104]
                });
            }
        }
        // Dormers: a little gabled window in the slope.
        for &dx in dormers {
            let dy = eaves - 12 * s;
            if (dx..dx + 8 * s).contains(&gx) && (dy..dy + 8 * s).contains(&gy) {
                if gy < dy + 3 * s {
                    let inset = (gy - dy) * s;
                    if gx >= dx - s + inset && gx < dx + 9 * s - inset {
                        return Some(scale(roof, 0.85));
                    }
                } else if (dx + 2 * s..dx + 6 * s).contains(&gx)
                    && (dy + 4 * s..dy + 8 * s).contains(&gy)
                {
                    return Some([255, 214, 120]);
                } else {
                    return Some(walls);
                }
            }
        }
        self.roof_paint(gx, gy)
            .or_else(|| self.facade_paint(gx, gy))
    }

    fn roof_paint(&self, gx: i32, gy: i32) -> Option<Rgb> {
        let Layout {
            s,
            style,
            roof,
            gw,
            x0,
            x1,
            roof_top,
            eaves,
            ..
        } = *self;
        if (x0..x1).contains(&gx) && (roof_top..eaves).contains(&gy) {
            // The roof: one slope from ridge to eaves, hip ends
            // turning the corners (a gable on the timber style),
            // shingle courses running the building's whole width.
            let slope = (gy - roof_top) as f32 / (eaves - roof_top).max(1) as f32;
            let hip = if style == 1 {
                2 * s
            } else {
                ((eaves - roof_top) * 4 / 5).min(gw / 4)
            };
            let from_west = gx - x0;
            let from_east = x1 - 1 - gx;
            let side = if from_west < hip
                && from_west < (gy - roof_top) * hip / (eaves - roof_top).max(1)
            {
                0.82
            } else if from_east < hip
                && from_east < (gy - roof_top) * hip / (eaves - roof_top).max(1)
            {
                0.7
            } else {
                1.28 - 0.52 * slope
            };
            let course = if gy % (5 * s) == 4 * s { 0.72 } else { 1.0 };
            let seam = if (gx + gy / (5 * s) * 7 * s) % (11 * s) == 0 {
                0.94
            } else {
                1.0
            };
            if gy < roof_top + 2 * s && from_west >= hip / 2 && from_east >= hip / 2 {
                return Some(scale(roof, 1.32));
            }
            if gy >= eaves - s {
                return Some(scale(roof, 0.6));
            }
            return Some(scale(roof, side * course * seam));
        }
        None
    }

    fn facade_paint(&self, gx: i32, gy: i32) -> Option<Rgb> {
        let Layout {
            s,
            style,
            roof,
            walls,
            x0,
            x1,
            eaves,
            wall_bottom,
            door_w,
            door_x,
            door_top,
            ..
        } = *self;
        let windows = &self.windows;
        if !(x0..x1).contains(&gx) || !(eaves..wall_bottom).contains(&gy) {
            return None;
        }
        // The facade. The door first, then its porch.
        if (door_x..door_x + door_w).contains(&gx) && (door_top..wall_bottom).contains(&gy) {
            if gx == door_x + door_w / 2 && door_w > 7 * s {
                return Some([70, 46, 26]);
            }
            if gy < door_top + 2 * s {
                return Some([70, 46, 26]);
            }
            if (gx == door_x + door_w - 2 * s || gx == door_x + s) && gy == door_top + 6 * s {
                return Some([220, 190, 110]);
            }
            return Some([96, 64, 36]);
        }
        let porch_y = door_top - 4 * s;
        if gy == porch_y && gx >= door_x - 3 * s && gx < door_x + door_w + 3 * s {
            return Some(scale(roof, 0.9));
        }
        if gy == porch_y + s && gx >= door_x - 2 * s && gx < door_x + door_w + 2 * s {
            return Some(scale(roof, 0.7));
        }
        for &post in &[door_x - 2 * s, door_x + door_w + s] {
            if gx == post && (porch_y..wall_bottom).contains(&gy) {
                return Some([96, 64, 36]);
            }
        }
        for &(wx, wy, lit) in windows {
            if (wx..wx + 6 * s).contains(&gx) && (wy..wy + 6 * s).contains(&gy) {
                if gx == wx + 3 * s || gy == wy + 3 * s {
                    return Some(scale(walls, 0.66));
                }
                return Some(if lit { [255, 214, 120] } else { [70, 84, 96] });
            }
            // Shutters in the roof's colour.
            if ((wx - s..wx).contains(&gx) || (wx + 6 * s..wx + 7 * s).contains(&gx))
                && (wy..wy + 6 * s).contains(&gy)
            {
                return Some(scale(roof, 0.8));
            }
        }
        // Stone foot along the street.
        if gy >= wall_bottom - 3 * s {
            return Some(if (gx / (7 * s) + gy) % 2 == 0 {
                [140, 130, 112]
            } else {
                [128, 118, 102]
            });
        }
        // Wall material by style: timber framing, stone courses,
        // or plain plaster with a shaded west end.
        Some(match style {
            1 if gx % (16 * s) < 2 * s || gy == eaves + 2 * s || gy == wall_bottom - 5 * s => {
                [96, 64, 36]
            }
            2 if gy % (6 * s) == 0 || (gx + gy / (6 * s) * 5 * s) % (12 * s) == 0 => {
                scale(walls, 0.82)
            }
            _ if gx < x0 + 2 * s => scale(walls, 0.86),
            _ => walls,
        })
    }
}
