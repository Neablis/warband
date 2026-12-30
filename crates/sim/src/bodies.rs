//! Walking, turning, and keeping bodies out of each other.

use std::collections::BTreeMap;
use std::f32::consts::PI;

use glam::Vec2;

use crate::command::Command;
use crate::fighter::{Fighter, FighterId, Stance};
use crate::maths;
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

/// Standing fighters sorted into square cells, to find neighbours without asking everyone.
pub struct Grid {
    cell: f32,
    cells: BTreeMap<(i32, i32), Vec<(FighterId, Vec2)>>,
}

impl Grid {
    /// `cell` is the side of a square in metres. The fallen are left out.
    pub fn build(fighters: &[Fighter], cell: f32) -> Grid {
        // A cell of no size, or NaN, would put everyone nowhere.
        let cell = cell.max(0.1);
        let mut cells: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for f in fighters.iter().filter(|f| f.stance != Stance::Down) {
            cells
                .entry(cell_of(f.pos, cell))
                .or_default()
                .push((f.id, f.pos));
        }
        Grid { cell, cells }
    }

    /// Those whose centre is within `radius` metres of `pos`, in ascending id order.
    pub fn near(&self, pos: Vec2, radius: f32) -> impl Iterator<Item = FighterId> {
        self.within(pos, radius).into_iter().map(|(id, _)| id)
    }

    fn within(&self, pos: Vec2, radius: f32) -> Vec<(FighterId, Vec2)> {
        let mut found = Vec::new();
        // A backwards range of cells would end the program.
        if !(pos.is_finite() && radius >= 0.0) {
            return found;
        }
        let (min_x, min_y) = cell_of(pos - Vec2::splat(radius), self.cell);
        let (max_x, max_y) = cell_of(pos + Vec2::splat(radius), self.cell);
        let near = |bucket: &[(FighterId, Vec2)], found: &mut Vec<_>| {
            found.extend(bucket.iter().filter(|(_, p)| p.distance(pos) <= radius));
        };
        let columns = i64::from(max_x) - i64::from(min_x);
        // A huge radius spans billions of columns, nearly all empty. Ask every cell instead.
        if usize::try_from(columns).is_ok_and(|columns| columns <= self.cells.len()) {
            for x in min_x..=max_x {
                for (_, bucket) in self.cells.range((x, min_y)..=(x, max_y)) {
                    near(bucket, &mut found);
                }
            }
        } else {
            for bucket in self.cells.values() {
                near(bucket, &mut found);
            }
        }
        found.sort_unstable_by_key(|(id, _)| *id);
        found
    }
}

fn cell_of(pos: Vec2, cell: f32) -> (i32, i32) {
    // No `From` exists for this. A float-to-integer `as` stops at the ends of
    // the integer's range and turns NaN into 0, so nothing wraps.
    let index = (pos / cell).floor();
    (index.x as i32, index.y as i32)
}

/// Turns and walks everyone by one step. Returns those a knock carried, in list order.
pub(crate) fn move_fighters(
    fighters: &mut [Fighter],
    commands: &BTreeMap<FighterId, Command>,
    tuning: &Tuning,
) -> Vec<FighterId> {
    // Empty, and so never allocated, unless a knock is under way.
    let mut knocked = Vec::new();
    let seconds = 1.0 / f32::from(STEPS_PER_SECOND);
    let max_turn = tuning.turn_rate.to_radians() * seconds;
    for f in fighters {
        let command = commands.get(&f.id).copied().unwrap_or_default();
        let pinned = f.pinned_left > 0;
        match f.stance {
            _ if pinned => {}
            Stance::Ready
            | Stance::Guarding
            | Stance::WindUp { .. }
            | Stance::Recovery { .. }
            | Stance::Dodging { .. } => f.facing = turn(f.facing, command.face, max_turn),
            // A swing is committed, and the knocked cannot act.
            Stance::Active { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => {}
        }
        let mv = if command.mv.is_finite() {
            command.mv.clamp_length_max(1.0)
        } else {
            Vec2::ZERO
        };
        let velocity = match f.stance {
            _ if pinned => Vec2::ZERO,
            Stance::Ready => mv * tuning.walk_speed,
            Stance::Guarding | Stance::WindUp { .. } => mv * tuning.guard_speed,
            Stance::Dodging { dir, .. } => dir * tuning.dodge_speed,
            Stance::Active { .. }
            | Stance::Recovery { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => Vec2::ZERO,
        };
        f.pos += velocity * seconds;
        // Whatever they are doing, unless a blow has felled them on the way.
        if f.knock_left > 0 && f.stance != Stance::Down {
            f.pos += f.knock;
            f.knock_left -= 1;
            knocked.push(f.id);
        }
    }
    knocked
}

/// `facing` turned toward `face` by at most `max` radians.
fn turn(facing: Vec2, face: Vec2, max: f32) -> Vec2 {
    let Some(target) = face.try_normalize() else {
        return facing;
    };
    let mut angle = maths::atan2(facing.perp_dot(target), facing.dot(target));
    // Straight behind, rounding noise would pick the side. Always pick the same one.
    if angle.abs() > PI - 1e-4 {
        angle = PI;
    }
    if angle.abs() <= max {
        target
    } else {
        Vec2::from_angle(max.copysign(angle))
            .rotate(facing)
            .normalize_or_zero()
    }
}

/// Times a step that bodies are pushed apart. Once leaves a press of bodies deeply overlapped.
const PASSES: u8 = 4;

/// Pushes overlapping bodies apart.
pub(crate) fn separate(fighters: &mut [Fighter], radius: f32) {
    for _ in 0..PASSES {
        push_apart(fighters, radius);
    }
}

/// Moves everyone by the mean of what each neighbour asks of them, half the overlap each.
/// The sum overshoots in a crowd and never dies down. A pair with different numbers of
/// neighbours therefore does not move equally.
fn push_apart(fighters: &mut [Fighter], radius: f32) {
    let apart = 2.0 * radius;
    let grid = Grid::build(fighters, apart);
    // Every push is worked out before any is made, so list order favours no one.
    let pushes: Vec<Vec2> = fighters
        .iter()
        .map(|f| {
            if f.stance == Stance::Down {
                return Vec2::ZERO;
            }
            let (sum, count) = grid
                .within(f.pos, apart)
                .into_iter()
                // Those only touching ask nothing, and would water down the mean.
                .filter(|&(other, pos)| other != f.id && f.pos.distance(pos) < apart)
                .map(|(other, pos)| {
                    let gap = f.pos - pos;
                    let distance = gap.length();
                    let away = if distance > 1e-6 {
                        gap / distance
                    } else {
                        out_of_one_spot(f.id, other)
                    };
                    away * (apart - distance) * 0.5
                })
                .fold((Vec2::ZERO, 0.0), |(sum, count), push| {
                    (sum + push, count + 1.0)
                });
            if count > 0.0 { sum / count } else { sum }
        })
        .collect();
    for (f, push) in fighters.iter_mut().zip(pushes) {
        f.pos += push;
    }
}

/// Which way `me` leaves a spot shared exactly with `other`. `other` goes the opposite way.
fn out_of_one_spot(me: FighterId, other: FighterId) -> Vec2 {
    let (low, high) = (me.min(other), me.max(other));
    let degrees = low.0.wrapping_mul(137).wrapping_add(high.0) % 360;
    let angle = u16::try_from(degrees).map_or(0.0, f32::from).to_radians();
    let toward_high = Vec2::from_angle(angle);
    if me == high {
        toward_high
    } else {
        -toward_high
    }
}
