//! The line between two shields of a formed wall, which no enemy in front
//! crosses. Keeping bodies apart is not enough for that: a lunge or a dash
//! lands beyond the gap it jumped.

use glam::Vec2;

use super::{Buffers, separate};
use crate::fighter::{Fighter, FighterId, Side, Stance, WallPlace};
use crate::pathing;
use crate::terrain::Terrain;
use crate::tuning::Tuning;

/// Two neighbours hold the gap between them up to this many times the
/// wall's own spacing. Further apart there is a way through.
const WIDEST_GAP: f32 = 1.7;

/// How far behind the line the longest jump of one step can land, and so
/// how far from it those who crossed are looked for.
const JUMP: f32 = 3.0;

/// What the walls of one step are held by.
#[derive(Default)]
pub(super) struct Walls {
    /// Where everyone stood when the step began. Empty with no wall formed.
    starts: Vec<Vec2>,
    /// Places in the list of fighters of those holding, neighbours together.
    holding: Vec<usize>,
    spans: Vec<Span>,
    /// How far each fighter is put back.
    back: Vec<Vec2>,
    near: Vec<(FighterId, Vec2)>,
}

/// Whether a shield in a formed wall is on its feet and keeping its place.
/// A broken guard or a fall opens the wall.
pub(crate) fn holds(f: &Fighter) -> bool {
    !f.routed
        && !matches!(
            f.stance,
            Stance::Broken { .. } | Stance::Dodging { .. } | Stance::Down
        )
}

/// Whether two neighbours in a rank are near enough to close the gap between them.
pub(crate) fn close_enough(a: Vec2, b: Vec2, tuning: &Tuning) -> bool {
    a.distance(b) <= tuning.orders.shield_wall_spacing * WIDEST_GAP
}

/// Where the gap ends that the end man of a wall holds against a rock or a
/// bank that way of him. `None` in the open.
pub(crate) fn rock_beside(
    terrain: Option<&Terrain>,
    tuning: &Tuning,
    from: Vec2,
    way: Vec2,
) -> Option<Vec2> {
    let end = from + way * tuning.orders.shield_wall_spacing;
    pathing::segment_blocked(terrain?, &tuning.terrain, from, end).then_some(end)
}

/// Whether `f` stands in a wall that is toward `from`: nothing from there
/// drives it back.
pub(crate) fn wall_faces(f: &Fighter, from: Vec2) -> bool {
    f.wall
        .is_some_and(|place| holds(f) && (from - f.pos).dot(place.facing) > 0.0)
}

/// Whether its shield is between it and the front. In a formed wall a spear
/// works over the shield, so a thrust does not lower it as a swing would.
pub(crate) fn shielded(f: &Fighter) -> bool {
    match f.stance {
        Stance::Guarding => true,
        Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. } => f.wall.is_some(),
        Stance::Ready
        | Stance::Staggered { .. }
        | Stance::Dodging { .. }
        | Stance::Broken { .. }
        | Stance::Down
        | Stance::Drawing { .. } => false,
    }
}

impl Buffers {
    /// Notes where everyone stands before anything in the step moves them.
    pub(crate) fn note_starts(&mut self, fighters: &[Fighter]) {
        let starts = &mut self.walls.starts;
        starts.clear();
        if fighters.iter().any(|f| f.wall.is_some()) {
            // A verb may already have moved `pos`, and never `prev_pos`.
            starts.extend(fighters.iter().map(|f| f.prev_pos));
        }
    }
}

/// Ends a step's movement: bodies apart, and nobody through a wall.
pub(crate) fn settle(
    fighters: &mut [Fighter],
    tuning: &Tuning,
    terrain: Option<&Terrain>,
    buffers: &mut Buffers,
) {
    let ground = terrain.map(|terrain| (terrain, &tuning.terrain));
    separate(fighters, tuning.body_radius, ground, buffers);
    hold_walls(fighters, tuning, terrain, buffers);
}

/// Puts every enemy who was in front of a wall when the step began, and is
/// now in its line or past it, back out in front.
fn hold_walls(
    fighters: &mut [Fighter],
    tuning: &Tuning,
    terrain: Option<&Terrain>,
    buffers: &mut Buffers,
) {
    let Buffers { grid, walls, .. } = buffers;
    let Walls {
        starts,
        holding,
        spans,
        back,
        near,
    } = walls;
    if starts.len() != fighters.len() {
        return;
    }
    holding.clear();
    holding.extend((0..fighters.len()).filter(|&at| {
        fighters
            .get(at)
            .is_some_and(|f| f.wall.is_some() && holds(f))
    }));
    let place = |at: usize| self::place(fighters, at);
    // No two share a squad, rank and file, so there is only one order.
    holding.sort_unstable_by_key(|&at| place(at).map(|p| (p.squad, p.rank, p.file)));
    grid.rebuild(fighters, JUMP);
    back.clear();
    back.resize(fighters.len(), Vec2::ZERO);
    spans.clear();
    for (i, &at) in holding.iter().enumerate() {
        let (Some(f), Some(place), Some(&start)) = (fighters.get(at), place(at), starts.get(at))
        else {
            continue;
        };
        let beside = |other: Option<&usize>, file: Option<usize>| {
            let &other = other?;
            let (next, its) = (fighters.get(other)?, self::place(fighters, other)?);
            let joined = (its.squad, its.rank, Some(its.file)) == (place.squad, place.rank, file)
                && close_enough(f.pos, next.pos, tuning);
            joined.then_some((next.pos, *starts.get(other)?))
        };
        let rock = |way: Vec2| {
            rock_beside(terrain, tuning, f.pos, way).map(|end| (end, start + (end - f.pos)))
        };
        let across = place.facing.perp();
        let before = i.checked_sub(1).and_then(|i| holding.get(i));
        // The gap to the one before is that one's to list.
        let left = match beside(before, place.file.checked_sub(1)) {
            Some(_) => None,
            None => rock(-across),
        };
        let right = beside(holding.get(i + 1), Some(place.file + 1)).or_else(|| rock(across));
        for (end, end_start) in [left, right].into_iter().flatten() {
            let now = Line::between(f.pos, end, place.facing);
            let began = Line::between(start, end_start, place.facing);
            if let (Some(now), Some(began)) = (now, began) {
                spans.push(Span {
                    side: f.side,
                    now,
                    began,
                });
            }
        }
    }
    let standoff = tuning.orders.shield_wall_standoff;
    for Span { side, now, began } in spans.iter() {
        grid.within(now.from + now.along * (now.length * 0.5), JUMP, near);
        for &(id, _) in near.iter() {
            let Some(at) = usize::try_from(id.0).ok() else {
                continue;
            };
            let (Some(f), Some(&start)) = (fighters.get(at), starts.get(at)) else {
                continue;
            };
            if f.side == *side || began.ahead(start) < 0.0 {
                continue;
            }
            let along = (f.pos - now.from).dot(now.along);
            let short = standoff - now.ahead(f.pos);
            if !(0.0..=now.length).contains(&along) || short <= 0.0 {
                continue;
            }
            // Two walls that meet share the ground between them.
            let share = if wall_faces(f, now.from) { 0.5 } else { 1.0 };
            let push = now.out * (short * share);
            if let Some(most) = back.get_mut(at)
                && push.length_squared() > most.length_squared()
            {
                *most = push;
            }
        }
    }
    for (f, &push) in fighters.iter_mut().zip(back.iter()) {
        if push == Vec2::ZERO {
            continue;
        }
        f.pos += match terrain {
            Some(terrain) => pathing::slide(terrain, &tuning.terrain, f.pos, push),
            None => push,
        };
        if let Some(terrain) = terrain
            && !f.routed
        {
            f.pos = terrain.clamp_inside(f.pos, tuning.body_radius);
        }
    }
}

fn place(fighters: &[Fighter], at: usize) -> Option<WallPlace> {
    fighters.get(at).and_then(|f| f.wall)
}

/// A gap no enemy in front crosses, as it is now and as the step began.
struct Span {
    side: Side,
    now: Line,
    began: Line,
}

/// The line from one shield to the next, or to the rock beside it.
struct Line {
    from: Vec2,
    along: Vec2,
    length: f32,
    /// The way the wall faces, square to the line.
    out: Vec2,
}

impl Line {
    /// `None` for two on one spot, or one behind the other, who have no line
    /// across the way they face.
    fn between(a: Vec2, b: Vec2, facing: Vec2) -> Option<Line> {
        let along = (b - a).try_normalize()?;
        let out = along.perp();
        let toward = out.dot(facing);
        (toward.abs() > 0.5).then(|| Line {
            from: a,
            along,
            length: a.distance(b),
            out: out * toward.signum(),
        })
    }

    /// Metres in front of the line, and less than 0 behind it.
    fn ahead(&self, at: Vec2) -> f32 {
        (at - self.from).dot(self.out)
    }
}
