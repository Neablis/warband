//! The small marks round a fighter: the pinned ring, the shove
//! burst and puff, and the arrow over the person's own soldier.

use super::{
    ARROW_HEIGHT, ARROW_WIDTH, BURST_FRAMES, BURST_SIZE, Canvas, GOLD, PUFF_HEIGHT, PUFF_WIDTH,
    RING_HEIGHT, RING_WIDTH, Rgb,
};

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
