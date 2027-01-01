//! The small marks round a fighter: the pinned ring, the shove
//! burst and puff, and the arrow over the person's own soldier. Then those of
//! arrows: where they are about to land, and where they lie.

use std::collections::BTreeMap;

use super::{
    ARROW_HEIGHT, ARROW_WIDTH, BURST_FRAMES, BURST_SIZE, Canvas, GOLD, PUFF_HEIGHT, PUFF_WIDTH,
    RING_HEIGHT, RING_WIDTH, Rgb,
};

/// Width and height of the glow where arrows are about to land.
pub const PATCH_SIZE: u32 = 52;
/// How many strengths of glow there are.
pub const PATCH_LEVELS: u8 = 4;
/// Width and height of the ring where one arrow is about to land.
pub const LANDING_SIZE: u32 = 19;
pub const SPENT_WIDTH: u32 = 17;
pub const SPENT_HEIGHT: u32 = 9;

/// The thick yellow ring that lies round the feet of one who is pinned, wide enough
/// to show either side of the bars under them.
pub fn ring() -> Vec<u8> {
    let mut canvas = Canvas::new(RING_WIDTH, RING_HEIGHT);
    let (across, down) = (
        RING_WIDTH as f32 / 2.0 - 2.0,
        RING_HEIGHT as f32 / 2.0 - 2.0,
    );
    for step in 0..128u8 {
        let (sin, cos) = (f32::from(step) / 128.0 * std::f32::consts::TAU).sin_cos();
        // Two pixels thick.
        for inward in [0.0, 1.0] {
            // Inside the image, so the casts cannot wrap.
            let column = (RING_WIDTH as f32 / 2.0 + cos * (across - inward)).floor() as i32;
            let row = (RING_HEIGHT as f32 / 2.0 + sin * (down - inward)).floor() as i32;
            canvas.put(column, row, [248, 216, 64]);
        }
    }
    canvas.outlined()
}

/// The star where a shove lands, wider and emptier with each `frame`.
pub fn burst(frame: u8) -> Vec<u8> {
    let mut canvas = Canvas::new(BURST_SIZE, BURST_SIZE);
    let middle = BURST_SIZE as f32 / 2.0;
    let frame = f32::from(frame.min(BURST_FRAMES - 1));
    let (from, to) = (frame * 5.0, 8.0 + frame * 4.0);
    for spoke in 0..12u8 {
        let (sin, cos) = (f32::from(spoke) / 12.0 * std::f32::consts::TAU).sin_cos();
        // Every other spoke is short, which makes it a star.
        let end = if spoke % 2 == 0 { to } else { to - 3.0 };
        let mut out = from;
        while out <= end {
            // Inside the image, so the casts cannot wrap.
            let column = (middle + cos * out).floor() as i32;
            let row = (middle + sin * out).floor() as i32;
            let colour = if out < from + 3.0 {
                [255, 255, 255]
            } else {
                [255, 208, 64]
            };
            canvas.put(column, row, colour);
            canvas.put(column + 1, row, colour);
            canvas.put(column, row + 1, colour);
            out += 0.5;
        }
    }
    canvas.outlined()
}

/// The grey puff of a shove that found no hold.
pub fn puff() -> Vec<u8> {
    const GREY: Rgb = [176, 176, 184];
    let mut canvas = Canvas::new(PUFF_WIDTH, PUFF_HEIGHT);
    canvas.rect(1, 4, 5, 4, GREY);
    canvas.rect(5, 1, 5, 5, GREY);
    canvas.rect(9, 4, 4, 4, GREY);
    canvas.outlined()
}

/// The gold arrow that points down at the person's own soldier.
pub fn arrow() -> Vec<u8> {
    let mut canvas = Canvas::new(ARROW_WIDTH, ARROW_HEIGHT);
    for row in 0..5 {
        canvas.rect(1 + row, 1 + row, 7 - 2 * row, 1, GOLD);
    }
    canvas.outlined()
}

/// Paints a see-through picture a pixel at a time, from its column and row.
fn painted(width: u32, height: u32, pixel: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
    (0..height)
        .flat_map(|row| (0..width).map(move |column| (column, row)))
        .flat_map(|(column, row)| pixel(column, row))
        .collect()
}

/// The gold glow on ground where arrows are about to land, stronger with each
/// `level`. It fades outwards in bands, chequered where one meets the next.
pub fn patch(level: u8) -> Vec<u8> {
    const BANDS: f32 = 4.0;
    let level = level.min(PATCH_LEVELS - 1);
    let strongest = 0.3 + 0.4 * f32::from(level) / f32::from(PATCH_LEVELS - 1);
    let middle = (PATCH_SIZE - 1) as f32 / 2.0;
    painted(PATCH_SIZE, PATCH_SIZE, |column, row| {
        let out = (column as f32 - middle).hypot(row as f32 - middle) / middle;
        let inward = (1.0 - out).max(0.0) * BANDS;
        let odd = (column + row) % 2 == 1 && inward.fract() > 0.4;
        let band = inward.floor() + f32::from(u8::from(odd));
        // Blended as light, not as paint, a see-through gold shows up stronger
        // than its share. The power takes that back off.
        let strength = (strongest * band / (BANDS - 1.0)).min(0.95).powf(1.6);
        // From 0 to 234, so the cast keeps it.
        [255, 190, 50, (strength * 255.0) as u8]
    })
}

/// The ring where one arrow is about to land, with a dot in the middle. Its dark
/// rim shows it over a crowd.
pub fn landing() -> Vec<u8> {
    let middle = (LANDING_SIZE - 1) as f32 / 2.0;
    painted(LANDING_SIZE, LANDING_SIZE, |column, row| {
        let out = (column as f32 - middle).hypot(row as f32 - middle);
        if out < 1.5 || (6.5..7.5).contains(&out) {
            [255, 200, 60, 255]
        } else if (7.5..8.5).contains(&out) {
            [40, 20, 0, 190]
        } else {
            [0; 4]
        }
    })
}

/// An arrow lying on the ground to be picked up: a bright shaft over a dark one,
/// and two ticks of fletching at the tail.
pub fn spent_arrow() -> Vec<u8> {
    const FLETCHING: [(u32, u32); 5] = [(1, 3), (2, 4), (0, 7), (1, 7), (2, 6)];
    painted(SPENT_WIDTH, SPENT_HEIGHT, |column, row| {
        // The shaft climbs a pixel in every three.
        let shaft = 6_u32.saturating_sub(column.saturating_sub(2) / 3);
        if FLETCHING.contains(&(column, row)) {
            [255, 120, 80, 255]
        } else if column >= 3 && row + 1 == shaft {
            [255, 214, 90, 255]
        } else if column >= 3 && row == shaft {
            [20, 15, 10, 230]
        } else {
            [0; 4]
        }
    })
}

/// Width and height of a pile of arrows. Both are odd, so it has a middle pixel.
pub fn pile_size(big: bool) -> (u32, u32) {
    if big { (41, 29) } else { (29, 21) }
}

/// Arrows lying across each other, each like `spent_arrow`: five, or a heap.
pub fn arrow_pile(big: bool) -> Vec<u8> {
    // For each, how far its middle is from the pile's, across and down, and its
    // angle in radians.
    const FEW: [(f32, f32, f32); 5] = [
        (-4.0, 2.0, 0.35),
        (3.0, -2.0, -0.5),
        (5.0, 3.0, 0.15),
        (-3.0, -3.0, -0.2),
        (0.0, 1.0, 1.0),
    ];
    const HEAP: [(f32, f32, f32); 13] = [
        (-8.0, 4.0, 0.3),
        (8.0, 4.0, -0.25),
        (-6.0, -2.0, -0.4),
        (7.0, -2.0, 0.5),
        (0.0, 6.0, 0.1),
        (-2.0, -5.0, 0.7),
        (4.0, 1.0, -0.9),
        (-4.0, 2.0, 1.1),
        (2.0, -3.0, 0.2),
        (0.0, 2.0, -0.3),
        (6.0, -6.0, -0.6),
        (-9.0, 0.0, 0.05),
        (1.0, -7.0, 1.3),
    ];
    /// How far along and across the shaft each pixel of the fletching is.
    const FLETCHING: [(f32, f32); 5] = [
        (-6.0, -2.0),
        (-5.0, -1.0),
        (-7.0, 2.0),
        (-6.0, 2.0),
        (-5.0, 1.0),
    ];
    let (width, height) = pile_size(big);
    let middle = ((width / 2) as f32, (height / 2) as f32);
    let mut painted = BTreeMap::new();
    for &(x, y, angle) in if big { &HEAP[..] } else { &FEW[..] } {
        let (sin, cos) = angle.sin_cos();
        let mut dot = |along: f32, across: f32, lower: f32, colour: [u8; 4]| {
            let column = middle.0 + x + cos * along + sin * across;
            let row = middle.1 + y - sin * along + cos * across + lower;
            // One off the picture is a place that is never asked for.
            painted.insert((column.round() as i32, row.round() as i32), colour);
        };
        for (lower, colour) in [(1.0, [20, 15, 10, 230]), (0.0, [255, 214, 90, 255])] {
            for half in 0..=24u8 {
                dot(f32::from(half) / 2.0 - 5.0, 0.0, lower, colour);
            }
        }
        for (along, across) in FLETCHING {
            dot(along, across, 0.0, [255, 120, 80, 255]);
        }
    }
    self::painted(width, height, |column, row| {
        let at = (column as i32, row as i32);
        painted.get(&at).copied().unwrap_or_default()
    })
}
