//! The stone hall: a dwarf facade sampled from whole-building
//! coordinates, as the house is, so joined tiles make one hall
//! with one great door — granite block courses, pilasters, a
//! stepped parapet, slit windows, and gold runes carved beside
//! the door. Place identity, not a race rule: the sim's row for
//! the kind is the building row.

use super::super::super::{Canvas, OUTLINE, Rgb, hash, scale};

/// One tile of a stone hall. `variant` is the packed
/// whole-building variant from `building_variants` (shared with
/// houses: the packing is geometry, not style), so a 3x2 hall
/// paints as one facade and a lone tile as a small stronghouse.
pub(crate) fn stone_hall(canvas: &mut Canvas, variant: u16, _same: u8) {
    let (w, h) = (canvas.width, canvas.height);
    let detail = (variant & 3) as i32;
    let style = usize::from(variant >> 2 & 3);
    let col = i32::from(variant >> 4 & 7);
    let row = i32::from(variant >> 7 & 7);
    let span_x = i32::from(variant >> 10 & 7) + 1;
    let span_y = i32::from(variant >> 13 & 7) + 1;
    let s = (w / 32).max(1);
    // Granite tints by style: blue-grey, warm grey, dark basalt,
    // pale mountain stone. Runes are gold but on the basalt,
    // where they burn forge-orange.
    let stone: Rgb = [[88, 94, 110], [104, 96, 86], [58, 60, 74], [118, 122, 130]][style];
    // Gold runes on the lighter granites; on the dark fortress
    // styles they burn ember-orange, forge-light in black stone.
    let rune: Rgb = if style == 2 || style == 0 {
        [255, 150, 60]
    } else {
        [238, 186, 84]
    };
    let gw = span_x * w;
    let gh = span_y * w + h - w;
    let margin = if span_x == 1 { 3 * s } else { 2 * s };
    let x0 = margin;
    let x1 = gw - margin;
    // The parapet crest, then a slab roof band, then the facade.
    let crest = if span_y == 1 && detail == 0 {
        8 * s
    } else {
        3 * s
    };
    let facade_h = match (span_x > 1 || span_y > 1, detail) {
        (true, 2) => 38 * s,
        (true, _) => 33 * s,
        (false, 0) => 19 * s,
        (false, 2) => 29 * s,
        _ => 23 * s,
    };
    let eaves = gh - facade_h;
    let wall_bottom = gh - 2 * s;
    // One great door, centred, stepped-arch top, wider on a hall.
    let door_w = if gw >= 3 * w {
        17 * s
    } else if gw >= 2 * w {
        11 * s
    } else {
        8 * s
    };
    let door_x = gw / 2 - door_w / 2;
    let door_top = wall_bottom - 18 * s;
    // Slit windows spaced across the whole facade, warm inside.
    let mut windows: Vec<i32> = Vec::new();
    let mut wx = x0 + 8 * s;
    while wx + 3 * s <= x1 - 5 * s {
        let over_door = wx + 3 * s > door_x - 4 * s && wx < door_x + door_w + 4 * s;
        if !over_door {
            windows.push(wx);
        }
        wx += 16 * s;
    }
    // Pilasters between the windows, standing proud of the wall.
    let mut pilasters: Vec<i32> = Vec::new();
    let mut px = x0 + 4 * s;
    while px + 4 * s <= x1 - 2 * s {
        let over_door = px + 4 * s > door_x - 3 * s && px < door_x + door_w + 3 * s;
        if !over_door {
            pilasters.push(px);
        }
        px += 16 * s;
    }
    let layout = Layout {
        s,
        style,
        stone,
        rune,
        gw,
        x0,
        x1,
        crest,
        eaves,
        wall_bottom,
        door_w,
        door_x,
        door_top,
        windows,
        pilasters,
    };
    let origin_x = col * w;
    let origin_y = (span_y - 1 - row) * w;
    canvas.ellipse_alpha(w / 2 + 2, h - 2, w / 2, 3, [24, 24, 30], 110);
    for y in 0..h {
        for x in 0..w {
            let (gx, gy) = (origin_x + x, origin_y + y);
            if let Some(colour) = layout.paint(gx, gy) {
                // Outline in building coordinates, so the ink
                // follows the hall and never the tile seams.
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| layout.paint(gx + dx, gy + dy).is_none());
                canvas.put(x, y, if edge { OUTLINE } else { colour });
            }
        }
    }
}

struct Layout {
    s: i32,
    style: usize,
    stone: Rgb,
    rune: Rgb,
    gw: i32,
    x0: i32,
    x1: i32,
    crest: i32,
    eaves: i32,
    wall_bottom: i32,
    door_w: i32,
    door_x: i32,
    door_top: i32,
    windows: Vec<i32>,
    pilasters: Vec<i32>,
}

impl Layout {
    fn paint(&self, gx: i32, gy: i32) -> Option<Rgb> {
        let s = self.s;
        // The stepped parapet: merlons at fixed places along the
        // whole crest, a taller rune-stone over the door.
        if (self.x0..self.x1).contains(&gx) && gy >= self.crest && gy < self.eaves {
            let centre = (gx - self.gw / 2).abs();
            if centre < 5 * s && gy < self.crest + 10 * s {
                // The rune-stone: a raised slab with one gold mark.
                if gy < self.crest + 2 * s {
                    return Some(scale(self.stone, 1.18));
                }
                if centre <= s && (self.crest + 3 * s..self.crest + 8 * s).contains(&gy) {
                    return Some(self.rune);
                }
                if centre == 2 * s && gy == self.crest + 4 * s {
                    return Some(self.rune);
                }
                return Some(scale(self.stone, 1.05));
            }
            if gy < self.crest + 5 * s {
                // Merlons: teeth with gaps, marching across seams.
                if (gx / (8 * s)) % 2 == 0 {
                    return Some(if gy < self.crest + s {
                        scale(self.stone, 1.25)
                    } else {
                        scale(self.stone, 0.95)
                    });
                }
                return None;
            }
            // The slab roof under the parapet: great stone slabs
            // in offset courses, a raised spine down the middle,
            // ember vents, and a gold rune ring at its heart, so
            // a deep hall's roof is a place, not a dark slab.
            if gy < self.eaves - 2 * s {
                let slab_y = (gy - self.crest) / (12 * s);
                let joint =
                    (gy - self.crest) % (12 * s) == 0 || (gx + slab_y * 8 * s) % (16 * s) == 0;
                if joint {
                    return Some(scale(self.stone, 0.68));
                }
                if centre < 2 * s {
                    return Some(scale(self.stone, 1.14));
                }
                // Ember vents at fixed places on the roof.
                let vent_x = (gx - self.x0) % (32 * s);
                let vent_y = (gy - self.crest) % (36 * s);
                if (14 * s..18 * s).contains(&vent_x) && (16 * s..21 * s).contains(&vent_y) {
                    if vent_y < 18 * s {
                        return Some([255, 150, 60]);
                    }
                    return Some(scale(self.stone, 0.6));
                }
                // The rune ring over the hall's heart.
                let ring_cy = (self.crest + self.eaves) / 2;
                let dist = ((gx - self.gw / 2).pow(2) + (gy - ring_cy).pow(2)) as f32;
                let ring_r = (10 * s) as f32;
                if (dist.sqrt() - ring_r).abs() < 1.5 * s as f32
                    && (gx / (3 * s) + gy / (3 * s)) % 2 == 0
                {
                    return Some(self.rune);
                }
                let checker = if (slab_y + gx / (16 * s)) % 2 == 0 {
                    0.96
                } else {
                    0.88
                };
                return Some(scale(self.stone, checker));
            }
            // A gold-inlaid string course over the facade.
            if gy == self.eaves - 2 * s && (gx / (6 * s)) % 2 == 0 {
                return Some(self.rune);
            }
            return Some(scale(self.stone, 1.12));
        }
        self.facade_paint(gx, gy)
    }

    fn facade_paint(&self, gx: i32, gy: i32) -> Option<Rgb> {
        let s = self.s;
        if !(self.x0..self.x1).contains(&gx) || !(self.eaves..self.wall_bottom).contains(&gy) {
            return None;
        }
        // The great door: dark iron-bound timber under a stepped
        // arch, gold studs, runes carved down both jambs.
        let arch = if gy < self.door_top + 3 * s {
            (self.door_top + 3 * s - gy) / s
        } else {
            0
        };
        if (self.door_x + arch..self.door_x + self.door_w - arch).contains(&gx)
            && (self.door_top..self.wall_bottom).contains(&gy)
        {
            if gx == self.door_x + self.door_w / 2 {
                return Some([40, 34, 30]);
            }
            if gy % (5 * s) == 4 * s {
                return Some([52, 46, 42]);
            }
            if (gx == self.door_x + 2 * s || gx == self.door_x + self.door_w - 3 * s)
                && (gy / (3 * s)) % 2 == 0
            {
                return Some(self.rune);
            }
            return Some([46, 40, 44]);
        }
        // Rune jambs flanking the door.
        for jamb in [self.door_x - 3 * s, self.door_x + self.door_w + 2 * s] {
            if gx == jamb && (self.door_top..self.wall_bottom).contains(&gy) {
                return Some(if (gy / (2 * s)) % 3 == 0 {
                    self.rune
                } else {
                    scale(self.stone, 0.9)
                });
            }
            if (gx == jamb - s || gx == jamb + s)
                && (self.door_top - s..self.wall_bottom).contains(&gy)
            {
                return Some(scale(self.stone, 1.15));
            }
        }
        // Slit windows, lit from the forge inside.
        for &wx in &self.windows {
            if (wx..wx + 3 * s).contains(&gx)
                && (self.eaves + 6 * s..self.eaves + 13 * s).contains(&gy)
            {
                if gx == wx || gx == wx + 2 * s {
                    return Some(scale(self.stone, 0.7));
                }
                let lit = hash(wx as u32, self.style as u32, 0xd00f) % 3 != 0;
                return Some(if lit { [255, 164, 72] } else { [36, 42, 56] });
            }
        }
        // Pilasters with capitals.
        for &px in &self.pilasters {
            if (px..px + 4 * s).contains(&gx) {
                if gy < self.eaves + 3 * s {
                    return Some(scale(self.stone, 1.22));
                }
                if gx == px {
                    return Some(scale(self.stone, 1.18));
                }
                if gx == px + 3 * s {
                    return Some(scale(self.stone, 0.72));
                }
                return Some(scale(self.stone, 1.02));
            }
        }
        // Buttressed ends.
        if gx < self.x0 + 3 * s || gx >= self.x1 - 3 * s {
            return Some(scale(self.stone, 0.88));
        }
        // Plinth at the foot.
        if gy >= self.wall_bottom - 3 * s {
            return Some(scale(self.stone, 0.78));
        }
        // Great block courses: joints offset course by course.
        let course = (gy - self.eaves) / (6 * s);
        if (gy - self.eaves) % (6 * s) == 0 || (gx + course * 7 * s) % (14 * s) == 0 {
            return Some(scale(self.stone, 0.74));
        }
        if (gy - self.eaves) % (6 * s) == s {
            return Some(scale(self.stone, 1.08));
        }
        Some(self.stone)
    }
}
