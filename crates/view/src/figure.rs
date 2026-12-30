//! Paints the 16-pixel figures, their weapons and shields, as raw RGBA.

use sim::fighter::AttackKind;
use sim::fighter::{Side, Stance};
use sim::tuning::{AttackTuning, Tuning};

/// Pixels to a metre.
pub const PIXELS_PER_METRE: f32 = 16.0;
/// Width and height of a body image. The feet are `FEET_BELOW_CENTRE` under its middle.
pub const BODY_SIZE: u32 = 24;
pub const FEET_BELOW_CENTRE: f32 = 8.0;
/// Width and height of a weapon image, which turns about its middle.
pub const WEAPON_SIZE: u32 = 64;
/// Pixels from the middle of a weapon image to the weapon's tip.
pub const WEAPON_TIP: f32 = 22.0;
/// How many turns a weapon is painted at.
pub const WEAPON_TURNS: u8 = 32;
pub const SHIELD_WIDTH: u32 = 8;
pub const SHIELD_HEIGHT: u32 = 10;
pub const RING_WIDTH: u32 = 28;
pub const RING_HEIGHT: u32 = 12;
pub const PUFF_WIDTH: u32 = 14;
pub const PUFF_HEIGHT: u32 = 9;
pub const ARROW_WIDTH: u32 = 9;
pub const ARROW_HEIGHT: u32 = 7;
pub const BURST_SIZE: u32 = 36;
/// The pictures a shove's burst goes through as it spreads.
pub const BURST_FRAMES: u8 = 3;

pub type Rgb = [u8; 3];

const OUTLINE: Rgb = [24, 16, 28];
const DARK: Rgb = [32, 24, 32];
const STEEL: Rgb = [216, 224, 232];
const WOOD: Rgb = [128, 80, 40];
const BELT: Rgb = [64, 40, 24];
const GOLD: Rgb = [232, 192, 80];
const WHITE: Rgb = [255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pose {
    Stand,
    Walk,
    Lunge,
    Guard,
    Dodge,
    Staggered,
    Broken,
    Down,
    Shove,
    Pinned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    pub side: Side,
    pub champion: bool,
}

struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<Option<Rgb>>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Canvas {
        // Images here are a few dozen pixels, so these conversions cannot fail.
        let width = i32::try_from(width).unwrap_or(0);
        let height = i32::try_from(height).unwrap_or(0);
        Canvas {
            width,
            height,
            pixels: (0..width * height).map(|_| None).collect(),
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = (0..self.width).contains(&x) && (0..self.height).contains(&y);
        inside.then(|| usize::try_from(y * self.width + x).ok())?
    }

    fn get(&self, x: i32, y: i32) -> Option<Rgb> {
        self.index(x, y)
            .and_then(|i| self.pixels.get(i).copied().flatten())
    }

    fn put(&mut self, x: i32, y: i32, colour: Rgb) {
        if let Some(pixel) = self.index(x, y).and_then(|i| self.pixels.get_mut(i)) {
            *pixel = Some(colour);
        }
    }

    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, colour: Rgb) {
        for row in y..y + height {
            for column in x..x + width {
                self.put(column, row, colour);
            }
        }
    }

    /// RGBA bytes, with a dark outline round whatever was painted.
    fn outlined(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                let edge = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                    .iter()
                    .any(|(dx, dy)| self.get(x + dx, y + dy).is_some());
                let colour = self.get(x, y).or(edge.then_some(OUTLINE));
                match colour {
                    Some([r, g, b]) => bytes.extend([r, g, b, 255]),
                    None => bytes.extend([0, 0, 0, 0]),
                }
            }
        }
        bytes
    }
}

/// Paints everything inside the outline one colour, for a flash.
pub fn tint(rgba: &mut [u8], colour: Rgb) {
    let [r, g, b] = colour;
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let outline = pixel.starts_with(&OUTLINE);
        let [red, green, blue, alpha] = pixel;
        if *alpha > 0 && !outline {
            (*red, *green, *blue) = (r, g, b);
        }
    }
}

/// Where a pose puts the parts, in pixels from standing. Right is forward.
struct Parts {
    torso: (i32, i32),
    head: (i32, i32),
    /// Each leg as x, y, width, height.
    legs: [[i32; 4]; 2],
    /// Each arm's lift from hanging: back, then front.
    arms: (i32, i32),
}

fn parts(pose: Pose) -> Parts {
    let standing = [[5, 13, 2, 3], [9, 13, 2, 3]];
    let (torso, head, legs, arms) = match pose {
        Pose::Stand | Pose::Down => ((0, 0), (0, 0), standing, (0, 0)),
        Pose::Walk => ((0, -1), (0, -1), [[3, 12, 2, 3], [10, 13, 2, 3]], (-1, 1)),
        Pose::Lunge => ((2, 1), (3, 1), [[3, 13, 2, 3], [11, 13, 3, 3]], (0, 1)),
        Pose::Guard => ((0, 1), (-1, 2), [[4, 14, 2, 2], [10, 14, 2, 2]], (0, 2)),
        Pose::Dodge => ((3, 2), (4, 3), [[3, 14, 3, 2], [7, 14, 3, 2]], (1, 1)),
        Pose::Staggered => ((-1, 0), (-3, 1), [[4, 13, 2, 3], [11, 13, 2, 3]], (3, 3)),
        Pose::Broken => ((0, 3), (2, 5), [[3, 15, 4, 1], [9, 14, 3, 2]], (-2, -2)),
        // Weight thrown forward off the back leg.
        Pose::Shove => ((2, 1), (2, 2), [[2, 13, 3, 3], [10, 13, 2, 3]], (0, 3)),
        // Feet held wide, arms out for balance.
        Pose::Pinned => ((0, 2), (0, 2), [[2, 15, 3, 1], [11, 15, 3, 1]], (2, 2)),
    };
    Parts {
        torso,
        head,
        legs,
        arms,
    }
}

/// One figure, 24 by 24, upright and facing right. Facing left, it is mirrored.
pub fn body(look: Look, pose: Pose) -> Vec<u8> {
    let (skin, cloth): (Rgb, Rgb) = match look.side {
        Side::Blue => ([232, 176, 136], [56, 104, 192]),
        Side::Red => ([96, 152, 64], [168, 48, 40]),
    };
    let parts = parts(pose);
    // The figure is drawn in a 16-pixel box, 4 in from the image's edges.
    let mut canvas = Canvas::new(BODY_SIZE, BODY_SIZE);
    let mut paint = |x: i32, y: i32, w: i32, h: i32, colour: Rgb| {
        canvas.rect(x + 4, y + 4, w, h, colour);
    };
    for [x, y, w, h] in parts.legs {
        paint(x, y, w, h, DARK);
    }
    let (tx, ty) = parts.torso;
    // A broken or ducking torso hides the tops of the legs.
    paint(4 + tx, 8 + ty, 8, 6 - ty.clamp(0, 2), cloth);
    paint(4 + tx, 11 + ty.min(2), 8, 1, BELT);
    let (back, front) = parts.arms;
    paint(3 + tx, 9 + ty - back, 1, 3, skin);
    paint(12 + tx, 9 + ty - front, 1, 3, skin);
    if pose == Pose::Guard {
        paint(12 + tx, 9 + ty, 3, 2, skin);
    }
    // Both hands out in front.
    if pose == Pose::Shove {
        paint(12 + tx, 7 + ty, 4, 2, skin);
        paint(12 + tx, 10 + ty, 4, 2, skin);
    }
    if look.champion {
        paint(4 + tx, 8 + ty, 2, 1, GOLD);
        paint(10 + tx, 8 + ty, 2, 1, GOLD);
    }
    let (hx, hy) = parts.head;
    paint(5 + hx, 2 + hy, 6, 6, skin);
    match look.side {
        Side::Blue => {
            let hair = [176, 72, 32];
            paint(5 + hx, 1 + hy, 6, 2, hair);
            paint(5 + hx, 3 + hy, 1, 3, hair);
        }
        Side::Red => {
            paint(5 + hx, 1 + hy, 6, 3, [88, 80, 72]);
            paint(4 + hx, 3 + hy, 8, 1, [60, 56, 50]);
            paint(8 + hx, 7 + hy, 1, 1, [248, 248, 232]);
            paint(10 + hx, 7 + hy, 1, 1, [248, 248, 232]);
        }
    }
    if look.champion {
        paint(7 + hx, hy, 2, 2, GOLD);
    }
    paint(8 + hx, 5 + hy, 1, 1, DARK);
    paint(10 + hx, 5 + hy, 1, 1, DARK);
    if pose == Pose::Down {
        canvas = lying(&canvas);
    }
    canvas.outlined()
}

/// The standing figure turned on its back, head behind, feet on the same ground.
fn lying(standing: &Canvas) -> Canvas {
    let mut turned = Canvas::new(BODY_SIZE, BODY_SIZE);
    for y in 0..standing.height {
        for x in 0..standing.width {
            if let Some(colour) = standing.get(x, y) {
                turned.put(y, standing.height - 1 - x + 4, colour);
            }
        }
    }
    turned
}

/// A weapon pointing at `turn` thirty-seconds of a circle anticlockwise from the
/// right. It is painted turned, so that its pixels stay square.
pub fn weapon(look: Look, turn: u8, tip_flash: bool) -> Vec<u8> {
    let angle = f32::from(turn) / f32::from(WEAPON_TURNS) * std::f32::consts::TAU;
    let (sin, cos) = angle.sin_cos();
    let mut canvas = Canvas::new(WEAPON_SIZE, WEAPON_SIZE);
    let middle = canvas.width / 2;
    // Half pixels along and across the weapon, finely enough to leave no holes.
    let mut stroke = |from: f32, to: f32, low: f32, high: f32, colour: Rgb| {
        let mut along = from;
        while along <= to {
            let mut across = low;
            while across <= high {
                let x = along * cos - across * sin;
                let y = along * sin + across * cos;
                // Within 32 of zero, so the casts cannot wrap.
                let (column, row) = (x.floor() as i32, (-y).floor() as i32);
                canvas.put(middle + column, middle + row, colour);
                across += 0.25;
            }
            along += 0.25;
        }
    };
    let tip = WEAPON_TIP - 0.25;
    let metal = if tip_flash { WHITE } else { STEEL };
    match look.side {
        Side::Blue => {
            stroke(5.0, 10.0, 0.0, 0.0, WOOD);
            let guard = if look.champion { GOLD } else { DARK };
            stroke(10.0, 10.5, -2.0, 2.0, guard);
            stroke(11.0, tip, 0.0, 0.0, metal);
        }
        Side::Red => {
            stroke(5.0, tip, 0.0, 0.0, WOOD);
            stroke(tip - 4.0, tip, 0.0, 2.5, metal);
        }
    }
    if tip_flash {
        stroke(tip - 4.0, tip, -1.75, 1.75, WHITE);
        stroke(tip - 2.5, tip - 1.5, -4.0, 4.0, WHITE);
    }
    canvas.outlined()
}

pub fn shield(look: Look) -> Vec<u8> {
    let face = match look.side {
        Side::Blue => [88, 144, 232],
        Side::Red => [168, 48, 40],
    };
    let mut canvas = Canvas::new(SHIELD_WIDTH, SHIELD_HEIGHT);
    canvas.rect(1, 1, 6, 8, STEEL);
    canvas.rect(3, 3, 2, 4, face);
    if look.champion {
        canvas.rect(3, 4, 2, 2, GOLD);
    }
    canvas.outlined()
}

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

/// Where a stance puts the weapon and shield.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// Radians from the facing, positive towards the top of the screen.
    pub weapon_angle: f32,
    /// Metres from the fighter to the weapon's tip.
    pub weapon_reach: f32,
    /// Metres the shield is held out in front.
    pub shield_out: f32,
    pub tip_flash: bool,
}

/// The weapon at rest.
const REST_ANGLE: f32 = 0.6;
const REST_REACH: f32 = 1.05;
/// The furthest a quick, and then a heavy, is drawn back.
const QUICK_BACK: f32 = 1.9;
const HEAVY_BACK: f32 = 2.7;
/// Steps over which a heavy is pulled right back, and of each blink of its tip.
const HEAVY_PULL: f32 = 8.0;
const BLINK: u16 = 4;

pub fn hold(stance: &Stance, tuning: &Tuning) -> Hold {
    let rest = Hold {
        weapon_angle: REST_ANGLE,
        weapon_reach: REST_REACH,
        shield_out: 0.3,
        tip_flash: false,
    };
    match *stance {
        Stance::Ready | Stance::Dodging { .. } | Stance::Down => rest,
        // Drawing a bow: weapon levelled at the target, shield out of the way.
        Stance::Drawing { .. } => Hold {
            weapon_angle: 0.0,
            weapon_reach: 0.9,
            shield_out: 0.1,
            ..rest
        },
        Stance::WindUp {
            kind: AttackKind::Arrow,
            ..
        } => rest,
        Stance::Guarding => Hold {
            weapon_angle: 1.5,
            shield_out: 0.6,
            ..rest
        },
        // The weapon is kept out of the way, and the shield is drawn in and
        // then driven out.
        Stance::WindUp {
            kind: AttackKind::Shove,
            elapsed,
        } => Hold {
            weapon_angle: between(REST_ANGLE, -1.6, fraction(elapsed, tuning.shove.windup)),
            shield_out: between(0.3, 0.1, fraction(elapsed, tuning.shove.windup)),
            ..rest
        },
        Stance::Active {
            kind: AttackKind::Shove,
            ..
        } => Hold {
            weapon_angle: -1.6,
            shield_out: tuning.shove.reach,
            ..rest
        },
        Stance::WindUp {
            kind: AttackKind::Quick,
            elapsed,
        } => {
            let part = fraction(elapsed, tuning.quick.windup);
            Hold {
                weapon_angle: between(REST_ANGLE, QUICK_BACK, part),
                weapon_reach: between(REST_REACH, 0.85, part),
                ..rest
            }
        }
        Stance::WindUp {
            kind: AttackKind::Heavy,
            elapsed,
        } => {
            // The tell begins where a quick would have swung.
            let told = elapsed.saturating_sub(tuning.quick.windup);
            let part = (f32::from(told) / HEAVY_PULL).min(1.0);
            Hold {
                weapon_angle: between(QUICK_BACK + 0.2, HEAVY_BACK, part),
                weapon_reach: 0.8,
                tip_flash: (told / BLINK).is_multiple_of(2),
                ..rest
            }
        }
        Stance::Active { kind, left } => {
            let numbers = attack(tuning, kind);
            // The sweep crosses the arc the blow covers.
            let half = numbers.arc_deg.to_radians() / 2.0;
            let done = 1.0 - fraction(left.saturating_sub(1), numbers.active);
            Hold {
                weapon_angle: between(half, -half, done),
                weapon_reach: numbers.reach,
                ..rest
            }
        }
        Stance::Recovery { left } => Hold {
            weapon_angle: between(REST_ANGLE, -0.9, fraction(left, tuning.quick.recovery)),
            ..rest
        },
        Stance::Staggered { .. } => Hold {
            weapon_angle: 2.2,
            shield_out: 0.15,
            ..rest
        },
        Stance::Broken { .. } => Hold {
            weapon_angle: -1.3,
            weapon_reach: 0.9,
            shield_out: 0.05,
            ..rest
        },
    }
}

/// `part` of `whole`, no more than 1.
fn fraction(part: u16, whole: u16) -> f32 {
    (f32::from(part) / f32::from(whole.max(1))).min(1.0)
}

fn between(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part
}

fn attack(tuning: &Tuning, kind: AttackKind) -> &AttackTuning {
    match kind {
        AttackKind::Quick => &tuning.quick,
        AttackKind::Heavy => &tuning.heavy,
        AttackKind::Shove | AttackKind::Arrow => &tuning.shove,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POSES: [Pose; 10] = [
        Pose::Stand,
        Pose::Walk,
        Pose::Lunge,
        Pose::Guard,
        Pose::Dodge,
        Pose::Staggered,
        Pose::Broken,
        Pose::Down,
        Pose::Shove,
        Pose::Pinned,
    ];

    #[test]
    fn poses_are_distinct() {
        for side in [Side::Blue, Side::Red] {
            let look = Look {
                side,
                champion: false,
            };
            let painted: Vec<(Pose, Vec<u8>)> = POSES.iter().map(|&p| (p, body(look, p))).collect();
            for (i, (a, first)) in painted.iter().enumerate() {
                for (b, second) in painted.iter().skip(i + 1) {
                    let different = first
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(second.as_chunks::<4>().0)
                        .filter(|(x, y)| x != y)
                        .count();
                    assert!(
                        different >= 12,
                        "{side:?} {a:?} and {b:?} differ by only {different} pixels"
                    );
                }
            }
        }
    }

    #[test]
    fn every_frame_of_the_burst_has_something_in_it() {
        for frame in 0..BURST_FRAMES {
            let picture = burst(frame);
            assert!(picture.chunks(4).any(|p| p[3] != 0), "frame {frame}");
        }
    }

    #[test]
    fn a_shove_drives_the_shield_out() {
        let tuning = Tuning::default();
        let shove = Stance::Active {
            kind: AttackKind::Shove,
            left: 1,
        };
        let driven = hold(&shove, &tuning).shield_out;
        let resting = hold(&Stance::Ready, &tuning).shield_out;
        assert!(driven > resting, "driven {driven}, resting {resting}");
    }

    #[test]
    fn a_heavy_looks_different_from_its_tell() {
        let tuning = Tuning::default();
        // At step 13 it can still be a quick; at 14, held, it has become a heavy.
        let before = hold(
            &Stance::WindUp {
                kind: AttackKind::Quick,
                elapsed: 13,
            },
            &tuning,
        );
        let told = hold(
            &Stance::WindUp {
                kind: AttackKind::Heavy,
                elapsed: 14,
            },
            &tuning,
        );
        assert!(!before.tip_flash, "the tip flashes before the tell");
        assert!(told.tip_flash, "the tell does not flash the tip");
        assert!(
            told.weapon_angle > before.weapon_angle,
            "the weapon does not go further back: {} then {}",
            before.weapon_angle,
            told.weapon_angle
        );
        let look = Look {
            side: Side::Red,
            champion: false,
        };
        assert_ne!(weapon(look, 0, false), weapon(look, 0, true));
    }

    #[test]
    fn the_swing_reaches_as_far_as_it_hits() {
        let tuning = Tuning::default();
        for (kind, numbers) in [
            (AttackKind::Quick, &tuning.quick),
            (AttackKind::Heavy, &tuning.heavy),
        ] {
            for left in 1..=numbers.active {
                let reach = hold(&Stance::Active { kind, left }, &tuning).weapon_reach;
                assert!(
                    (reach - numbers.reach).abs() < 1e-6,
                    "{kind:?} is drawn reaching {reach} m and hits at {} m",
                    numbers.reach
                );
            }
        }
        // The picture's tip is where `WEAPON_TIP` says, which the drawing relies on.
        for side in [Side::Blue, Side::Red] {
            let look = Look {
                side,
                champion: false,
            };
            let painted = weapon(look, 0, false);
            let width = WEAPON_SIZE as usize;
            let furthest = painted
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, p)| p.ends_with(&[255]) && !p.starts_with(&OUTLINE))
                .map(|(i, _)| i % width + 1)
                .max()
                .unwrap_or(0);
            let tip = furthest as f32 - (width / 2) as f32;
            assert!(
                (tip - WEAPON_TIP).abs() <= 1.0,
                "{side:?} tip is painted {tip} px out, not {WEAPON_TIP}"
            );
        }
    }
}
