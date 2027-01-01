//! Procedural ground and props (M8 part 6): paints one tile texture
//! and one prop picture per terrain kind as raw RGBA, from the same
//! grid the sim fights on. The view invents no ground: every picture
//! is keyed by the tile's kind and its neighbours, so a shoreline,
//! a road edge or a wall line is drawn where the sim put it, and
//! nowhere else. No combat rules live here (invariant 2) — which
//! kind blocks or covers is the sim's tuning row, never read here.
//!
//! Pictures are painted at the tile's size in art pixels (32 for the
//! default 2 m tile) and cached by the caller; painting is a pure
//! function of kind, neighbours, variant and size, so the same
//! battlefield always looks the same.

use sim::terrain::TerrainKind;

use crate::figure::Rgb;

mod overlay;
mod props;

pub use overlay::{JOIN_DIRS, POOL_JOIN_BUCKET, bucket as overlay_bucket, overlay};
pub use props::{building_variants, canopy, canopy_alpha, prop, prop_present, prop_size};

/// How many texture variants one kind cycles through across a field,
/// so a meadow is not one stamp repeated.
pub const VARIANTS: u8 = 16;

/// Neighbour bits in `prop`'s mask, and edge order in `TileLook`:
/// north is +y (up the screen, the top row of the picture).
pub const NORTH: u8 = 1;
pub const EAST: u8 = 2;
pub const SOUTH: u8 = 4;
pub const WEST: u8 = 8;
/// Diagonal neighbour bits, for corner joins: a forest mass, a
/// rock face or a blood pool knows its corners as well as sides.
pub const NORTH_EAST: u8 = 16;
pub const SOUTH_EAST: u8 = 32;
pub const SOUTH_WEST: u8 = 64;
pub const NORTH_WEST: u8 = 128;

/// The figures' own ink, so props and troops share one outline.
const OUTLINE: Rgb = [24, 16, 28];

/// Which variant a tile wears. A hash of its place, so neighbours
/// differ and a reloaded battlefield is identical.
pub fn variant(x: usize, y: usize) -> u8 {
    (hash(x as u32, y as u32, 0x7e12) % u32::from(VARIANTS)) as u8
}

/// The colours one kind is painted from: its ground, a darker and a
/// lighter shade for texture, and one accent for detail.
#[derive(Clone, Copy)]
struct Palette {
    base: Rgb,
    dark: Rgb,
    light: Rgb,
    accent: Rgb,
}

fn palette(kind: TerrainKind) -> Palette {
    let (base, dark, light, accent) = match kind {
        // The grass the flat game has always had, so flat and
        // terrain grass are the same field.
        TerrainKind::Grass => (
            [88, 136, 56],
            [70, 114, 44],
            [120, 168, 72],
            [236, 224, 140],
        ),
        TerrainKind::Mud => ([104, 78, 50], [80, 58, 36], [130, 102, 66], [96, 118, 126]),
        TerrainKind::Shallow => (
            [92, 160, 176],
            [68, 132, 154],
            [140, 196, 202],
            [214, 240, 236],
        ),
        TerrainKind::Deep => (
            [36, 84, 140],
            [24, 62, 110],
            [64, 118, 170],
            [196, 228, 240],
        ),
        TerrainKind::Forest => ([50, 74, 34], [38, 60, 26], [66, 96, 44], [112, 88, 48]),
        TerrainKind::Rock => ([128, 124, 118], [96, 92, 88], [160, 156, 148], [70, 66, 64]),
        TerrainKind::Road => (
            [168, 140, 96],
            [138, 112, 72],
            [192, 166, 118],
            [150, 146, 138],
        ),
        TerrainKind::Bridge => ([146, 104, 62], [112, 78, 44], [172, 128, 80], [84, 58, 34]),
        TerrainKind::Town => (
            [150, 138, 116],
            [122, 110, 90],
            [174, 162, 136],
            [104, 96, 82],
        ),
        TerrainKind::Building => ([122, 106, 86], [98, 84, 66], [146, 130, 106], [84, 72, 56]),
        TerrainKind::LowWall => ([128, 112, 84], [102, 88, 64], [152, 136, 104], [88, 76, 56]),
        TerrainKind::HighWall => ([112, 106, 98], [86, 80, 74], [140, 134, 124], [66, 62, 58]),
        TerrainKind::CavernFloor => ([76, 72, 86], [56, 52, 68], [98, 94, 110], [122, 222, 222]),
        TerrainKind::CavernWall => ([54, 50, 64], [38, 36, 48], [76, 72, 90], [28, 26, 36]),
    };
    Palette {
        base,
        dark,
        light,
        accent,
    }
}

/// A kind's ground colour, for checks that troops read against it.
pub fn base_colour(kind: TerrainKind) -> Rgb {
    palette(kind).base
}

fn is_water(kind: TerrainKind) -> bool {
    matches!(kind, TerrainKind::Shallow | TerrainKind::Deep)
}

/// What one tile picture is painted from. `edges` is the kind across
/// each side in north, east, south, west order (`None` off the grid,
/// where the surround shows and no transition is owed); `level` is
/// the tile's elevation and `south_drop` how far the ground falls
/// away to the south, which is where a cliff face can be seen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileLook {
    pub kind: TerrainKind,
    pub edges: [Option<TerrainKind>; 4],
    pub variant: u8,
    pub level: i8,
    pub south_drop: i8,
}

/// One tile's texture, `px` square RGBA. Row 0 is the north edge.
pub fn tile(look: TileLook, px: u32) -> Vec<u8> {
    let side = i32::try_from(px.max(4)).unwrap_or(32);
    let pal = palette(look.kind);
    let mut canvas = Canvas::new(side, side);
    // Higher ground catches more light; a pit is in shade. One level
    // is a nudge, never a new colour, so kind still reads first.
    let shade = 1.0 + 0.07 * f32::from(look.level.clamp(-3, 3));
    canvas.fill(scale(pal.base, shade));
    texture(&mut canvas, look, pal);
    transitions(&mut canvas, look);
    if look.south_drop > 0 {
        cliff(&mut canvas, look.south_drop);
    }
    canvas.bytes()
}

/// The detail inside one kind: tufts, ruts, cobbles, cracks. Seeded
/// by the variant, so four tiles of a kind are four stamps.
fn texture(canvas: &mut Canvas, look: TileLook, pal: Palette) {
    let side = canvas.width;
    let seed = u32::from(look.variant) * 7919 + kind_seed(look.kind);
    // Flecks everywhere first: no kind is a flat fill.
    for y in 0..side {
        for x in 0..side {
            let roll = hash(x as u32, y as u32, seed) % 1000;
            if roll < 6 {
                // The accent, a few pixels a tile: foam, glints,
                // worn stone, whatever the kind keeps in reserve.
                canvas.put(x, y, pal.accent);
            } else if roll < 56 {
                canvas.put(x, y, pal.dark);
            } else if roll > 960 {
                canvas.put(x, y, pal.light);
            }
        }
    }
    let mut rng = Rng(seed);
    match look.kind {
        TerrainKind::Grass | TerrainKind::Forest => tufts(canvas, look, pal, &mut rng),
        TerrainKind::Mud => mud_texture(canvas, look, pal, &mut rng),
        TerrainKind::Shallow | TerrainKind::Deep => water_texture(canvas, look, pal, &mut rng),
        TerrainKind::Rock | TerrainKind::CavernWall => strata(canvas, look, pal, &mut rng),
        TerrainKind::Road => road_texture(canvas, look, pal, &mut rng),
        TerrainKind::Bridge => bridge_texture(canvas, look, pal, &mut rng),
        TerrainKind::Town | TerrainKind::Building => cobbles(canvas, look, pal, &mut rng),
        TerrainKind::LowWall | TerrainKind::HighWall => wall_foot(canvas, look, pal, &mut rng),
        TerrainKind::CavernFloor => cavern_floor_texture(canvas, look, pal, &mut rng),
    }
}

fn tufts(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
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

fn mud_texture(canvas: &mut Canvas, _look: TileLook, pal: Palette, rng: &mut Rng) {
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

fn water_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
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

fn strata(canvas: &mut Canvas, _look: TileLook, pal: Palette, rng: &mut Rng) {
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

fn road_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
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

fn bridge_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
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

fn cobbles(canvas: &mut Canvas, _look: TileLook, pal: Palette, _rng: &mut Rng) {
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

fn wall_foot(canvas: &mut Canvas, _look: TileLook, pal: Palette, rng: &mut Rng) {
    let side = canvas.width;
    // Trodden dirt at the wall's foot; the wall is the prop.
    for _ in 0..6 {
        let (x, y) = (rng.below(side), rng.below(side));
        canvas.ellipse(x, y, 3, 2, pal.dark);
    }
}

fn cavern_floor_texture(canvas: &mut Canvas, look: TileLook, pal: Palette, rng: &mut Rng) {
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

/// Where two kinds meet, neither stops dead: a dithered fringe of
/// the neighbour's ground reaches in, with a shoreline, a road rim
/// or a wall's shadow where the meeting has a name.
fn transitions(canvas: &mut Canvas, look: TileLook) {
    let side = canvas.width;
    let depth = (side / 8).clamp(2, 6);
    for (edge, neighbour) in look.edges.iter().enumerate() {
        let Some(other) = *neighbour else { continue };
        if other == look.kind {
            continue;
        }
        let (fringe, rim) = meeting(look.kind, other);
        for d in 0..depth {
            // The fringe thins as it reaches in.
            let keep = 100 - (d * 100 / depth) * 3 / 4;
            for at in 0..side {
                let (x, y) = match edge {
                    0 => (at, d),
                    1 => (side - 1 - d, at),
                    2 => (at, side - 1 - d),
                    _ => (d, at),
                };
                if hash(x as u32, y as u32, 0x51ab + edge as u32) % 100 < keep as u32 {
                    canvas.put(x, y, fringe);
                }
            }
        }
        if let Some(rim) = rim {
            for at in 0..side {
                let (x, y) = match edge {
                    0 => (at, 0),
                    1 => (side - 1, at),
                    2 => (at, side - 1),
                    _ => (0, at),
                };
                // A broken rim, not a ruled line.
                if hash(x as u32, y as u32, 0x9c3d + edge as u32) % 100 < 80 {
                    canvas.put(x, y, rim);
                }
            }
        }
    }
}

/// The fringe colour and rim line where `kind` meets `other`.
fn meeting(kind: TerrainKind, other: TerrainKind) -> (Rgb, Option<Rgb>) {
    let sand = [196, 178, 128];
    if is_water(kind) && !is_water(other) && other != TerrainKind::Bridge {
        // Foam where the water laps the bank.
        (sand, Some([222, 244, 240]))
    } else if !is_water(kind) && is_water(other) {
        // Wet sand on the bank.
        (sand, None)
    } else if kind == TerrainKind::Bridge && is_water(other) {
        // The deck's dark edge over the water; the rail is the prop.
        (palette(kind).dark, Some([70, 48, 28]))
    } else if matches!(kind, TerrainKind::Road | TerrainKind::Bridge)
        && !matches!(other, TerrainKind::Road | TerrainKind::Bridge)
    {
        // A road keeps its edge against the field.
        (palette(other).base, Some(palette(kind).dark))
    } else if kind == TerrainKind::CavernFloor && other == TerrainKind::CavernWall {
        // Shadow pooled at the cavern wall's foot.
        (palette(other).dark, None)
    } else {
        (palette(other).base, None)
    }
}

/// The face of a drop to the south: strata and a dark lip, so height
/// reads from the one side the camera can see.
fn cliff(canvas: &mut Canvas, drop: i8) {
    let side = canvas.width;
    let face = (3 + 3 * i32::from(drop)).min(side / 3).max(2);
    for d in 0..face {
        let y = side - 1 - d;
        let colour = if d == face - 1 {
            [52, 42, 34]
        } else if d % 3 == 0 {
            [118, 96, 70]
        } else {
            [140, 116, 84]
        };
        canvas.rect(0, y, side, 1, colour);
    }
}

fn kind_seed(kind: TerrainKind) -> u32 {
    TerrainKind::ALL
        .iter()
        .position(|k| *k == kind)
        .unwrap_or(0) as u32
        * 131
}

/// A small deterministic hash: same place, same picture, every run.
fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = seed ^ x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

struct Rng(u32);

impl Rng {
    /// A number below `below`, or 0 where there is no room.
    fn below(&mut self, below: i32) -> i32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        if below <= 0 {
            0
        } else {
            i32::try_from((self.0 >> 16) % u32::try_from(below).unwrap_or(1)).unwrap_or(0)
        }
    }
}

fn scale(colour: Rgb, by: f32) -> Rgb {
    colour.map(|c| (f32::from(c) * by).clamp(0.0, 255.0) as u8)
}

/// An RGBA canvas, transparent until painted.
struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<Option<(Rgb, u8)>>,
}

impl Canvas {
    fn new(width: i32, height: i32) -> Canvas {
        Canvas {
            width,
            height,
            pixels: vec![None; usize::try_from(width * height).unwrap_or(0)],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        inside.then(|| usize::try_from(y * self.width + x).ok())?
    }

    fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        self.index(x, y)
            .and_then(|i| self.pixels.get(i).copied().flatten())
            .map(|(colour, _)| colour)
    }

    fn put(&mut self, x: i32, y: i32, colour: Rgb) {
        self.put_alpha(x, y, colour, 255);
    }

    fn put_alpha(&mut self, x: i32, y: i32, colour: Rgb, alpha: u8) {
        if let Some(pixel) = self.index(x, y).and_then(|i| self.pixels.get_mut(i)) {
            *pixel = Some((colour, alpha));
        }
    }

    fn fill(&mut self, colour: Rgb) {
        self.pixels.fill(Some((colour, 255)));
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Rgb) {
        for row in y..y + height {
            for column in x..x + width {
                self.put(column, row, colour);
            }
        }
    }

    fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, colour: Rgb) {
        self.ellipse_alpha(cx, cy, rx, ry, colour, 255);
    }

    fn ellipse_alpha(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, colour: Rgb, alpha: u8) {
        for y in cy - ry..=cy + ry {
            for x in cx - rx..=cx + rx {
                let (dx, dy) = (
                    (x - cx) as f32 / rx.max(1) as f32,
                    (y - cy) as f32 / ry.max(1) as f32,
                );
                if dx * dx + dy * dy <= 1.0 {
                    self.put_alpha(x, y, colour, alpha);
                }
            }
        }
    }

    /// A dark outline round whatever is painted, the figures' own
    /// outline, so props and troops share one ink.
    fn outline(&mut self) {
        // Only opaque paint earns an outline; a prop's soft shadow
        // must not grow a dark ring round itself.
        let painted: Vec<bool> = self
            .pixels
            .iter()
            .map(|pixel| matches!(pixel, Some((_, 255))))
            .collect();
        for y in 0..self.height {
            for x in 0..self.width {
                if self
                    .index(x, y)
                    .and_then(|i| painted.get(i).copied())
                    .unwrap_or(false)
                {
                    continue;
                }
                let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| {
                    self.index(x + dx, y + dy)
                        .and_then(|i| painted.get(i).copied())
                        .unwrap_or(false)
                });
                if near {
                    self.put(x, y, OUTLINE);
                }
            }
        }
    }

    fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.pixels.len() * 4);
        for pixel in &self.pixels {
            match pixel {
                Some(([r, g, b], a)) => bytes.extend([*r, *g, *b, *a]),
                None => bytes.extend([0, 0, 0, 0]),
            }
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(kind: TerrainKind) -> TileLook {
        TileLook {
            kind,
            edges: [None; 4],
            variant: 1,
            level: 0,
            south_drop: 0,
        }
    }

    fn painted(data: &[u8]) -> usize {
        data.chunks(4).filter(|p| p[3] != 0).count()
    }

    #[test]
    fn every_kind_paints_a_full_distinct_tile() {
        let tiles: Vec<Vec<u8>> = TerrainKind::ALL
            .iter()
            .map(|&kind| tile(look(kind), 32))
            .collect();
        for (kind, data) in TerrainKind::ALL.iter().zip(&tiles) {
            assert_eq!(data.len(), 32 * 32 * 4, "{kind:?}");
            assert_eq!(painted(data), 32 * 32, "{kind:?} has holes");
            // Texture, not a flat fill: several colours in play.
            let mut colours: Vec<&[u8]> = data.chunks(4).collect();
            colours.sort_unstable();
            colours.dedup();
            assert!(colours.len() >= 4, "{kind:?} is {} colours", colours.len());
        }
        for (i, first) in tiles.iter().enumerate() {
            for second in tiles.iter().skip(i + 1) {
                let different = first
                    .chunks(4)
                    .zip(second.chunks(4))
                    .filter(|(a, b)| a != b)
                    .count();
                assert!(
                    different > 512,
                    "two kinds differ by only {different} pixels"
                );
            }
        }
    }

    #[test]
    fn variants_and_neighbours_change_the_picture() {
        let plain = tile(look(TerrainKind::Grass), 32);
        let mut other_variant = look(TerrainKind::Grass);
        other_variant.variant = 2;
        assert_ne!(plain, tile(other_variant, 32), "variants are one stamp");
        // A shoreline: grass against deep water to the north wears
        // sand on that edge, and only that edge.
        let mut shore = look(TerrainKind::Grass);
        shore.edges[0] = Some(TerrainKind::Deep);
        let shore = tile(shore, 32);
        let sand = [196, 178, 128, 255];
        let north_sand = shore.chunks(4).take(32).filter(|p| *p == sand).count();
        let south_sand = shore.chunks(4).skip(31 * 32).filter(|p| *p == sand).count();
        assert!(north_sand >= 8, "no shoreline: {north_sand} sand pixels");
        assert_eq!(south_sand, 0, "sand on the wrong edge");
        // Water against land foams; water against water does not.
        let mut foam = look(TerrainKind::Shallow);
        foam.edges[2] = Some(TerrainKind::Grass);
        let foam = tile(foam, 32);
        assert!(
            foam.chunks(4).any(|p| p == [222, 244, 240, 255]),
            "no foam at the bank"
        );
    }

    #[test]
    fn height_shades_and_a_drop_shows_a_cliff() {
        let flat = tile(look(TerrainKind::Grass), 32);
        let mut high = look(TerrainKind::Grass);
        high.level = 2;
        high.south_drop = 2;
        let high = tile(high, 32);
        assert_ne!(flat, high);
        // The cliff face owns the south rows.
        let lip = [52, 42, 34, 255];
        assert!(
            high.chunks(4).skip(20 * 32).any(|p| p == lip),
            "no cliff lip on the south face"
        );
        assert!(!flat.chunks(4).any(|p| p == lip), "cliff on flat ground");
    }

    #[test]
    fn every_kind_has_a_prop_that_reads() {
        for kind in TerrainKind::ALL {
            let (w, h, data) = prop(kind, 1, EAST | WEST, 32);
            assert_eq!(data.len(), (w * h * 4) as usize, "{kind:?}");
            assert!(
                painted(&data) >= 40,
                "{kind:?} prop is only {} pixels",
                painted(&data)
            );
        }
        // Tall props stand over their tile; the rest stay in it.
        assert_eq!(prop(TerrainKind::Forest, 0, 0, 32).1, 48);
        assert_eq!(prop(TerrainKind::Building, 0, 0, 32).1, 48);
        assert_eq!(prop(TerrainKind::Grass, 0, 0, 32).1, 32);
        // A wall along its line is a different picture from a post,
        // and a corner from both.
        let post = prop(TerrainKind::LowWall, 0, 0, 32).2;
        let run = prop(TerrainKind::LowWall, 0, EAST | WEST, 32).2;
        let corner = prop(TerrainKind::LowWall, 0, EAST | NORTH, 32).2;
        assert_ne!(post, run);
        assert_ne!(run, corner);
        // A bridge's rails follow its crossing.
        assert_ne!(
            prop(TerrainKind::Bridge, 0, EAST | WEST, 32).2,
            prop(TerrainKind::Bridge, 0, NORTH | SOUTH, 32).2
        );
    }

    #[test]
    fn dressing_is_sparse_and_the_built_kinds_always_stand() {
        let count = |kind| {
            (0..40)
                .flat_map(|y| (0..40).map(move |x| (x, y)))
                .filter(|&(x, y)| prop_present(kind, x, y))
                .count()
        };
        for kind in [
            TerrainKind::Building,
            TerrainKind::LowWall,
            TerrainKind::HighWall,
            TerrainKind::CavernWall,
            TerrainKind::Bridge,
        ] {
            assert_eq!(count(kind), 1600, "{kind:?} sometimes missing");
        }
        for kind in [TerrainKind::Grass, TerrainKind::Town, TerrainKind::Road] {
            let n = count(kind);
            assert!((40..480).contains(&n), "{kind:?} dressing on {n}/1600");
        }
        assert!(count(TerrainKind::Forest) > 1200, "forest without trees");
    }

    fn pixel(data: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        let i = (y * w + x) * 4;
        [data[i], data[i + 1], data[i + 2], data[i + 3]]
    }

    #[test]
    fn joined_props_reach_the_edge_without_an_outline_seam() {
        let outline = [OUTLINE[0], OUTLINE[1], OUTLINE[2], 255];
        // Forest floor: trunks and undergrowth over open ground,
        // never a solid slab troops would walk on top of.
        let all = NORTH | EAST | SOUTH | WEST | NORTH_EAST | SOUTH_EAST | SOUTH_WEST | NORTH_WEST;
        let (w, h, forest) = prop(TerrainKind::Forest, 5, all, 32);
        let (w, h) = (w as usize, h as usize);
        let floor = painted(&forest);
        assert!(
            floor < w * h * 3 / 5,
            "forest floor is a slab: {floor}/{} painted",
            w * h
        );
        assert!(floor > 150, "forest floor is bare: {floor} painted");
        // The canopy over it reaches the joined sides without an
        // outline seam, but keeps light gaps: a wood of crowns,
        // not a hedge.
        let (cw, ch, leaves_pic) = canopy(5, all, 32);
        let (cw, ch) = (cw as usize, ch as usize);
        for (x, y) in [(0, ch / 2), (cw - 1, ch / 2), (cw / 2, 0)] {
            let px = pixel(&leaves_pic, cw, x, y);
            assert_eq!(px[3], 255, "canopy gap at joined side {x},{y}");
            assert_ne!(px, outline, "canopy outline seam at {x},{y}");
        }
        let leaves = painted(&leaves_pic);
        assert!(
            leaves < cw * ch * 19 / 20,
            "canopy has no light gaps: {leaves}/{}",
            cw * ch
        );
        // A forest edge (south exposed) is a different picture from
        // the interior: border crowns and thick trunks.
        let edge = canopy(5, NORTH | EAST | WEST, 32).2;
        assert_ne!(leaves_pic, edge);
        // The fade: solid over an empty wood, a veil where troops
        // stand, smooth between.
        assert!(canopy_alpha(f32::INFINITY) > 0.9);
        assert!(canopy_alpha(0.0) < 0.4);
        assert!(canopy_alpha(3.0) < canopy_alpha(6.0));
        // One tile of a joined building: its slice of the big
        // house runs to the joined edges; a standalone house
        // keeps its margin.
        let pair = building_variants(2, 1, |_, _| true);
        let (w, h, terrace) = prop(TerrainKind::Building, pair[0], EAST, 32);
        let (w, h) = (w as usize, h as usize);
        for (x, y) in [(w - 1, h / 3), (w - 1, h - 4)] {
            let px = pixel(&terrace, w, x, y);
            assert_eq!(px[3], 255, "big-house slice gap at joined edge {x},{y}");
            assert_ne!(px, outline, "big-house outline seam at {x},{y}");
        }
        let alone = prop(TerrainKind::Building, 5, 0, 32).2;
        assert_eq!(
            pixel(&alone, w, 0, h / 3)[3],
            0,
            "standalone house fills its tile"
        );
        // Standalone houses vary in size by variant.
        let sizes: Vec<usize> = (0..4)
            .map(|v| painted(&prop(TerrainKind::Building, v * 4 + v, 0, 32).2))
            .collect();
        assert!(
            sizes.iter().max().unwrap() - sizes.iter().min().unwrap() > 80,
            "houses are one stamp: {sizes:?}"
        );
        // Rock massif joins sideways and shows a cliff face south.
        let (w, h, rock) = prop(TerrainKind::Rock, 5, EAST | WEST | NORTH, 32);
        let (w, h) = (w as usize, h as usize);
        for (x, y) in [(0, h / 2), (w - 1, h / 2)] {
            let px = pixel(&rock, w, x, y);
            assert_eq!(px[3], 255, "rock gap at {x},{y}");
            assert_ne!(px, outline, "rock outline seam at {x},{y}");
        }
        let face = pixel(&rock, w, w / 2, h - 3);
        let top = pixel(&rock, w, w / 2, 3);
        assert!(
            face[0] < top[0],
            "no darker cliff face: {face:?} vs {top:?}"
        );
        // A wall run reaches both joined edges across its band; a
        // corner reaches north and east; an end cap does not leak
        // past its post.
        let (w, h, run) = prop(TerrainKind::LowWall, 5, EAST | WEST, 32);
        let (w, h) = (w as usize, h as usize);
        assert_eq!(pixel(&run, w, 0, h - 6)[3], 255, "wall run west gap");
        assert_eq!(pixel(&run, w, w - 1, h - 6)[3], 255, "wall run east gap");
        assert_ne!(pixel(&run, w, 0, h - 6), outline, "wall outline seam");
        let corner = prop(TerrainKind::LowWall, 5, NORTH | EAST, 32).2;
        assert_eq!(pixel(&corner, w, w / 2, 0)[3], 255, "wall corner north gap");
        assert_eq!(
            pixel(&corner, w, w - 1, h - 6)[3],
            255,
            "wall corner east gap"
        );
        let end = prop(TerrainKind::LowWall, 5, EAST, 32).2;
        assert_eq!(pixel(&end, w, 0, h - 6)[3], 0, "wall end leaks west");
    }

    #[test]
    fn a_joined_building_paints_as_one_big_house() {
        // A 3x2 block of building tiles, composited as the game
        // stacks them: each tile's picture anchored at its foot,
        // rows overlapping north by half a tile.
        let variants = building_variants(3, 2, |_, _| true);
        let (tw, th) = (32usize, 48usize);
        let (gw, gh) = (3 * tw, 2 * tw + th - tw);
        let mut sheet = vec![[0u8; 4]; gw * gh];
        for row in 0..2 {
            for col in 0..3 {
                let same = NORTH | EAST | SOUTH | WEST;
                let (_, _, data) = prop(TerrainKind::Building, variants[row * 3 + col], same, 32);
                let top = (1 - row) * tw;
                for y in 0..th {
                    for x in 0..tw {
                        let px = pixel(&data, tw, x, y);
                        if px[3] == 255 {
                            sheet[(top + y) * gw + col * tw + x] = px;
                        }
                    }
                }
            }
        }
        // One door: the door-brown columns on the facade's bottom
        // rows form a single run near the building's centre, not
        // one door a tile.
        let door = [96, 64, 36, 255];
        let door_cols: Vec<usize> = (0..gw)
            .filter(|&x| (gh - 12..gh - 3).any(|y| sheet[y * gw + x] == door))
            .collect();
        assert!(!door_cols.is_empty(), "the big house has no door");
        let span = door_cols.last().unwrap() - door_cols.first().unwrap();
        assert!(
            span <= 16,
            "doors span {span} columns: a terrace, not one house"
        );
        let centre = (door_cols.first().unwrap() + door_cols.last().unwrap()) / 2;
        assert!(
            centre.abs_diff(gw / 2) <= 6,
            "door at {centre}, building centre {}",
            gw / 2
        );
        // One roof: the ridge row is continuous across the whole
        // width, with no per-tile gable peaks breaking it.
        let ridge_gaps = (8..gw - 8).filter(|&x| sheet[3 * gw + x][3] == 0).count();
        assert_eq!(ridge_gaps, 0, "the roof breaks at tile seams");
    }

    #[test]
    fn painting_is_deterministic() {
        assert_eq!(
            tile(look(TerrainKind::Town), 32),
            tile(look(TerrainKind::Town), 32)
        );
        assert_eq!(variant(7, 9), variant(7, 9));
        assert!(variant(7, 9) < VARIANTS);
    }
}
