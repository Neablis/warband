//! Walking, turning, and keeping bodies out of each other.

use std::f32::consts::PI;

use glam::Vec2;

use crate::command::{self, Command};
use crate::fighter::{Fighter, FighterId, Stance};
use crate::maths;
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

/// A square of the grid: its column, then its row.
type Cell = (i32, i32);

/// Standing fighters sorted into square cells, to find neighbours without asking everyone.
#[derive(Default)]
pub struct Grid {
    cell: f32,
    /// One list, sorted by cell and then id, so that a column's cells lie end to
    /// end and filling it again allocates nothing.
    entries: Vec<(Cell, FighterId, Vec2)>,
}

impl Grid {
    /// `cell` is the side of a square in metres. The fallen are left out.
    pub fn build(fighters: &[Fighter], cell: f32) -> Grid {
        let mut grid = Grid::default();
        grid.rebuild(fighters, cell);
        grid
    }

    /// As `build`, in the room this grid already has.
    pub(crate) fn rebuild(&mut self, fighters: &[Fighter], cell: f32) {
        // A cell of no size, or NaN, would put everyone nowhere.
        self.cell = cell.max(0.1);
        self.entries.clear();
        let standing = fighters.iter().filter(|f| f.stance != Stance::Down);
        self.entries
            .extend(standing.map(|f| (cell_of(f.pos, self.cell), f.id, f.pos)));
        // No two have the same id, so an unstable sort has only one answer.
        self.entries
            .sort_unstable_by_key(|&(cell, id, _)| (cell, id));
    }

    /// Those whose centre is within `radius` metres of `pos`, in ascending id order.
    pub fn near(&self, pos: Vec2, radius: f32) -> impl Iterator<Item = FighterId> {
        let mut found = Vec::new();
        self.within(pos, radius, &mut found);
        found.into_iter().map(|(id, _)| id)
    }

    /// As `near`, with where each is, filling `found` with them.
    pub(crate) fn within(&self, pos: Vec2, radius: f32, found: &mut Vec<(FighterId, Vec2)>) {
        found.clear();
        // A backwards range of cells would find nothing sensible.
        if !(pos.is_finite() && radius >= 0.0) {
            return;
        }
        let (min_x, min_y) = cell_of(pos - Vec2::splat(radius), self.cell);
        let (max_x, max_y) = cell_of(pos + Vec2::splat(radius), self.cell);
        let mut take = |id: FighterId, at: Vec2| {
            if at.distance(pos) <= radius {
                found.push((id, at));
            }
        };
        let columns = i64::from(max_x) - i64::from(min_x);
        // A huge radius spans billions of columns, nearly all empty. Ask everyone instead.
        if usize::try_from(columns).is_ok_and(|columns| columns <= self.entries.len()) {
            for x in min_x..=max_x {
                let start = self
                    .entries
                    .partition_point(|&(cell, ..)| cell < (x, min_y));
                for &(cell, id, at) in self.entries.iter().skip(start) {
                    if cell > (x, max_y) {
                        break;
                    }
                    take(id, at);
                }
            }
        } else {
            for &(_, id, at) in &self.entries {
                take(id, at);
            }
        }
        found.sort_unstable_by_key(|(id, _)| *id);
    }
}

fn cell_of(pos: Vec2, cell: f32) -> (i32, i32) {
    // No `From` exists for this. A float-to-integer `as` stops at the ends of
    // the integer's range and turns NaN into 0, so nothing wraps.
    let index = (pos / cell).floor();
    (index.x as i32, index.y as i32)
}

/// Lists that moving and shoving fill afresh each step, kept so that they are
/// allocated once a fight rather than once a step.
#[derive(Default)]
pub(crate) struct Buffers {
    grid: Grid,
    found: Vec<(FighterId, Vec2)>,
    pushes: Vec<Vec2>,
    /// Those a knock carried on the last step, in list order.
    pub(crate) knocked: Vec<FighterId>,
}

/// Turns and walks everyone by one step, and notes those a knock carried.
pub(crate) fn move_fighters(
    fighters: &mut [Fighter],
    commands: &[Command],
    tuning: &Tuning,
    knocked: &mut Vec<FighterId>,
) {
    knocked.clear();
    let seconds = 1.0 / f32::from(STEPS_PER_SECOND);
    for f in fighters {
        let max_turn = f.stats.turn_rate_deg.to_radians() * seconds;
        let command = command::of(commands, f.id);
        let pinned = f.pinned_left > 0;
        match f.stance {
            _ if pinned => {}
            Stance::Ready
            | Stance::Guarding
            | Stance::WindUp { .. }
            | Stance::Recovery { .. }
            | Stance::Drawing { .. }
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
        // The derived sheet carries class, tuning, abilities and gear.
        let mut walk = f.stats.walk_speed;
        if f.slowed_left > 0 {
            walk *= tuning.arrow_slow_speed;
            f.slowed_left -= 1;
        }
        let velocity = match f.stance {
            _ if pinned => Vec2::ZERO,
            Stance::Ready => mv * walk,
            Stance::Guarding | Stance::WindUp { .. } => {
                mv * (tuning.guard_speed * walk / tuning.walk_speed.max(0.1))
            }
            Stance::Dodging { dir, .. } => dir * tuning.dodge_speed,
            Stance::Drawing { .. } => {
                let share = crate::skills::profile(&f.skills, f.level).move_draw_share;
                mv * walk * share
            }
            Stance::Active { .. }
            | Stance::Recovery { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => Vec2::ZERO,
        };
        let mut velocity = velocity;
        // Walking backwards is slower: the backward component of the
        // walk is scaled, sideways untouched, so the change between
        // sideways and backwards is smooth. A dodge is a burst, not a
        // walk, and keeps its speed; to get away at full pace you turn
        // your back, which a guard does not cover.
        if !matches!(f.stance, Stance::Dodging { .. }) {
            let forward = velocity.dot(f.facing);
            if forward < 0.0 {
                velocity -= f.facing * forward * (1.0 - tuning.backward_speed_share);
            }
        }
        let engagement = tuning.engagement;
        if f.engaged && !f.routed && mv.dot(f.facing) < engagement.give_ground_dot {
            // Giving ground in contact is slow and invites a hit.
            velocity *= engagement.give_ground_speed;
            if f.opportunity_left == 0 && mv.length() > engagement.opportunity_min_move {
                f.health = (f.health - engagement.opportunity_damage).max(0.0);
                f.opportunity_left = engagement.opportunity_cooldown;
                if f.health <= 0.0 {
                    f.stance = Stance::Down;
                }
            }
        }
        f.move_speed = velocity.length();
        f.pos += velocity * seconds;
        // Whatever they are doing, unless a blow has felled them on the way.
        if f.knock_left > 0 && f.stance != Stance::Down {
            f.pos += f.knock;
            f.knock_left -= 1;
            knocked.push(f.id);
        }
    }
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
pub(crate) fn separate(fighters: &mut [Fighter], radius: f32, buffers: &mut Buffers) {
    for _ in 0..PASSES {
        push_apart(fighters, radius, buffers);
    }
}

/// Moves everyone by the mean of what each neighbour asks of them, half the overlap each.
/// The sum overshoots in a crowd and never dies down. A pair with different numbers of
/// neighbours therefore does not move equally.
fn push_apart(fighters: &mut [Fighter], radius: f32, buffers: &mut Buffers) {
    let apart = 2.0 * radius;
    let Buffers {
        grid,
        found,
        pushes,
        ..
    } = buffers;
    grid.rebuild(fighters, apart);
    // Every push is worked out before any is made, so list order favours no one.
    pushes.clear();
    pushes.extend(fighters.iter().map(|f| {
        if f.stance == Stance::Down {
            return Vec2::ZERO;
        }
        grid.within(f.pos, apart, found);
        let (sum, count) = found
            .iter()
            .copied()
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
    }));
    for (f, &push) in fighters.iter_mut().zip(pushes.iter()) {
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
