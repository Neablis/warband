//! The commander reads the ground (M8 part 5). Three terrain
//! decisions ride on the orders the commander already gives, in
//! the same `SquadOrder` language (invariant 3):
//!
//! - **Crossings.** Where blocking ground (deep water, rock, a
//!   wall) bars the straight way to the enemy or the objective,
//!   an advance becomes a `MoveTo` anchor on the far side, so the
//!   squad's flow field files it over the bridge, ford, pass or
//!   gap the cheapest route uses — including a bridge placed
//!   there by the overlay. The log names the barrier and the
//!   crossing kind.
//! - **Cover.** Archers holding or firing on open ground move to
//!   nearby cover or high ground (forest, behind a wall, a hill)
//!   where it does not take them out of range or into the enemy.
//! - **Avoid slow ground.** Where the straight way wades through
//!   mud or shallow water and a routed way (a road, a bridge) is
//!   genuinely faster by route cost, the order is a waypoint on
//!   that route; the next cadence re-reads the ground from there.
//!
//! All of it reads terrain rows and overlay state, never kind
//! identity for behaviour (invariant 5): a barrier is a tile whose
//! row blocks movement and no bridge deck stands on it, slow is a
//! pace share, cover is a cover share. Kind names appear only in
//! the log detail, for the person reading it. Flat ground has no
//! `Ground` and the commander is exactly the M7 commander.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::Vec2;

use super::DecisionReason as Reason;
use super::{Desired, Field, SquadView, quantized, want};
use crate::company::{Anchor, SquadOrder};
use crate::terrain::{OverlayKind, Terrain, TerrainKind};
use crate::tuning::TerrainTuning;
use SquadOrder::*;

/// Pace share below which ground counts as slow going worth
/// routing around: mud (0.55) and shallow water (0.5) are under
/// it, forest (0.75) is not — forest is cover, not a bog.
const SLOW_PACE: f32 = 0.7;
/// Metres of slow going on the straight way before a detour is
/// even considered; a puddle is waded.
const SLOW_METRES: f32 = 5.0;
/// A routed way must beat the straight cost by this share, so
/// the commander does not detour for a rounding error.
const DETOUR_WORTH: f32 = 0.92;
/// How far archers will walk for cover, and the cover share that
/// counts as cover worth having.
const COVER_SEARCH_METRES: f32 = 12.0;
const COVER_WORTH: f32 = 0.35;
/// Archers staging across a barrier stop this far from the enemy
/// centroid: in bow range, not in the enemy's laps.
const ARCHER_STAGE_METRES: f32 = 22.0;

pub(super) struct Ground<'a> {
    terrain: &'a Terrain,
    rows: &'a TerrainTuning,
}

impl<'a> Ground<'a> {
    pub(super) fn of(world: &'a crate::world::World) -> Option<Ground<'a>> {
        world.terrain.as_ref().map(|terrain| Ground {
            terrain,
            rows: &world.tuning.terrain,
        })
    }

    /// The terrain reading of one desired order. Emergencies
    /// (breaking, falling back, intercepting) are not second-
    /// guessed except that a `MoveTo` across a barrier is logged
    /// as the crossing it is.
    pub(super) fn adjust(&self, field: &Field, view: &SquadView, desired: Desired) -> Desired {
        let (squad, order, reason, detail) = desired;
        match order {
            HoldRank | FireAtWill if !view.melee => self
                .cover(field, view)
                .unwrap_or_else(|| want(squad, order, reason, detail)),
            Advance | Charge => {
                let target = field.enemy_centroid;
                let anchor_pos = if view.melee {
                    quantized(target)
                } else {
                    staging(view.centroid, target)
                };
                if let Some(barrier) = self.barrier(view.centroid, anchor_pos) {
                    return self.crossing(view, anchor_pos, target, barrier);
                }
                if order == Advance
                    && let Some(avoid) = self.avoid_slow(view, anchor_pos, target)
                {
                    return avoid;
                }
                want(squad, order, reason, detail)
            }
            MoveTo(anchor) => {
                if let Some(barrier) = self.barrier(view.centroid, anchor.pos) {
                    // The anchor already stands on the far side;
                    // the flow field does the filing. Name it.
                    let crossing = self
                        .route(view.centroid, anchor.pos)
                        .and_then(|route| route.crossing)
                        .map_or_else(
                            || "the gap".to_owned(),
                            |(_, kind)| format!("the {}", label(kind)),
                        );
                    return want(
                        squad,
                        order,
                        Reason::TerrainCrossing,
                        format!(
                            "{} bars the way; crossing at {crossing} — {detail}",
                            label(barrier)
                        ),
                    );
                }
                if reason == Reason::Objective
                    && let Some(avoid) = self.avoid_slow(view, anchor.pos, field.enemy_centroid)
                {
                    return avoid;
                }
                want(squad, order, reason, detail)
            }
            _ => want(squad, order, reason, detail),
        }
    }

    /// An advance across a barrier, as a far-side anchor the flow
    /// field can route to over the cheapest crossing.
    fn crossing(
        &self,
        view: &SquadView,
        anchor_pos: Vec2,
        target: Vec2,
        barrier: TerrainKind,
    ) -> Desired {
        let route = self.route(view.centroid, anchor_pos);
        let crossing = route.as_ref().and_then(|route| route.crossing).map_or_else(
            || "the gap".to_owned(),
            |(at, kind)| format!("the {} at ({:.0}, {:.0})", label(kind), at.x, at.y),
        );
        // Stage beyond the crossing, short of the enemy: an anchor
        // on the enemy puts him within the leash of the dressed
        // slot, and the duel brain walks straight at him into the
        // bank instead of filing over the bridge to the slot.
        let anchor_pos = route
            .as_ref()
            .and_then(|route| route.beyond_crossing(target))
            .unwrap_or(anchor_pos);
        let anchor = Anchor::line(anchor_pos, target - view.centroid, view.width.max(2.4));
        want(
            view.id,
            MoveTo(anchor),
            Reason::TerrainCrossing,
            format!("{} bars the way; crossing at {crossing}", label(barrier)),
        )
    }

    /// A waypoint on the faster route around slow ground, where
    /// the straight way wades and the detour genuinely wins.
    fn avoid_slow(&self, view: &SquadView, target_pos: Vec2, facing: Vec2) -> Option<Desired> {
        let straight = self.straight(view.centroid, target_pos);
        if straight.slow_metres < SLOW_METRES || !straight.cost.is_finite() {
            return None;
        }
        let route = self.route(view.centroid, target_pos)?;
        if route.cost >= straight.cost * DETOUR_WORTH {
            return None;
        }
        // A waypoint partway along the route: far enough to commit
        // the line to the detour, near enough that the next
        // cadence re-reads the ground before the anchor is stale.
        let waypoint = route.waypoint(14.0);
        if waypoint.distance(view.centroid) < 3.0 {
            return None;
        }
        let anchor = Anchor::toward(quantized(waypoint), facing, view.width.max(2.4));
        let fast = route.fast_kind.map_or_else(
            || "firmer ground".to_owned(),
            |kind| format!("the {}", label(kind)),
        );
        Some(want(
            view.id,
            MoveTo(anchor),
            Reason::TerrainAvoidSlow,
            format!(
                "{} on the straight way ({:.0}m of slow going); routing by {fast}",
                label(straight.slow_kind?),
                straight.slow_metres
            ),
        ))
    }

    /// Archers into nearby cover or onto high ground.
    fn cover(&self, field: &Field, view: &SquadView) -> Option<Desired> {
        let terrain = self.terrain;
        let current_cover = terrain.cover(view.centroid, self.rows);
        let current_height = terrain.height(view.centroid);
        let enemy_dist = view.centroid.distance(field.enemy_centroid);
        let (width, height) = terrain.dims();
        let tile = terrain.tile_metres();
        let reach = (COVER_SEARCH_METRES / tile).ceil() as i64;
        let (cx, cy) = terrain.tile_at(view.centroid)?;
        let mut best: Option<(f32, Vec2, TerrainKind, f32, i8)> = None;
        for y in cy as i64 - reach..=cy as i64 + reach {
            for x in cx as i64 - reach..=cx as i64 + reach {
                let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
                    continue;
                };
                if x >= width || y >= height || !terrain.passable_tile(x, y, self.rows) {
                    continue;
                }
                let at = terrain.tile_center(x, y);
                let dist = at.distance(view.centroid);
                if !(2.0..=COVER_SEARCH_METRES).contains(&dist) {
                    continue;
                }
                // Not into the enemy, not out of the fight, and
                // not off an objective the squad is holding.
                let cand_enemy = at.distance(field.enemy_centroid);
                if cand_enemy < 12.0 || cand_enemy > enemy_dist + COVER_SEARCH_METRES {
                    continue;
                }
                if let Some((center, radius)) = field.objective
                    && view.centroid.distance(center) <= radius
                    && at.distance(center) > radius
                {
                    continue;
                }
                let cover = terrain.cover(at, self.rows);
                let level = terrain.height(at);
                let better_cover = cover >= COVER_WORTH && cover >= current_cover + 0.25;
                let higher = level > current_height && cover >= current_cover;
                if !better_cover && !higher {
                    continue;
                }
                let pace = terrain.move_mult(at, self.rows);
                let score = cover * 24.0 + f32::from(level - current_height) * 3.0
                    - dist * 0.8
                    - if pace < SLOW_PACE { 2.0 } else { 0.0 };
                if best
                    .as_ref()
                    .is_none_or(|(best_score, ..)| score > *best_score)
                {
                    best = Some((score, at, self.kind_at(at), cover, level));
                }
            }
        }
        let (_, at, kind, cover, level) = best?;
        let anchor = Anchor::toward(quantized(at), field.enemy_centroid, view.width.max(2.4));
        let detail = if level > current_height && cover < COVER_WORTH {
            format!(
                "high ground (level {level}) {}m away; archers onto it",
                at.distance(view.centroid) as i32
            )
        } else {
            format!(
                "{} cover {:.0}% {}m away; archers into cover",
                label(kind),
                cover * 100.0,
                at.distance(view.centroid) as i32
            )
        };
        Some(want(view.id, MoveTo(anchor), Reason::TerrainCover, detail))
    }

    /// The first blocking kind on the straight way, where one
    /// bars it. A bridge deck over deep water is not a barrier.
    fn barrier(&self, from: Vec2, to: Vec2) -> Option<TerrainKind> {
        let dist = from.distance(to);
        let steps = (dist / (self.terrain.tile_metres() / 2.0)).ceil() as usize;
        for step in 1..steps {
            let at = from.lerp(to, step as f32 / steps.max(1) as f32);
            if self.terrain.contains(at) && !self.terrain.passable(at, self.rows) {
                return Some(self.terrain.at(at));
            }
        }
        None
    }

    /// The straight way priced: cost in pace-metres, slow metres
    /// waded, and the first slow kind met.
    fn straight(&self, from: Vec2, to: Vec2) -> Straight {
        let dist = from.distance(to);
        let steps = (dist / 0.5).ceil().max(1.0) as usize;
        let step_metres = dist / steps as f32;
        let (mut cost, mut slow_metres, mut slow_kind) = (0.0, 0.0, None);
        for step in 0..steps {
            let at = from.lerp(to, (step as f32 + 0.5) / steps as f32);
            if self.terrain.contains(at) && !self.terrain.passable(at, self.rows) {
                return Straight {
                    cost: f32::INFINITY,
                    slow_metres,
                    slow_kind,
                };
            }
            let pace = self.terrain.move_mult(at, self.rows).max(0.01);
            cost += step_metres / pace;
            if pace < SLOW_PACE {
                slow_metres += step_metres;
                slow_kind.get_or_insert_with(|| self.kind_at(at));
            }
        }
        Straight {
            cost,
            slow_metres,
            slow_kind,
        }
    }

    /// The kind a person would name at a place: a placed bridge
    /// over deep water is a bridge, whatever was painted.
    fn kind_at(&self, pos: Vec2) -> TerrainKind {
        if self.terrain.overlay_at(pos, OverlayKind::Bridge) > 0 {
            TerrainKind::Bridge
        } else {
            self.terrain.at(pos)
        }
    }

    /// The cheapest passable route between two places, priced by
    /// effective pace (overlay included), with the crossing tile
    /// and the fast kind the route uses. Dijkstra over tiles,
    /// fixed neighbour order: deterministic (invariant 4). Run
    /// per squad per cadence at most, over a battlefield grid —
    /// the flow fields already pay this per anchor.
    fn route(&self, from: Vec2, to: Vec2) -> Option<Route> {
        let terrain = self.terrain;
        let (width, height) = terrain.dims();
        let start = self.nearest_passable(from)?;
        let goal = self.nearest_passable(to)?;
        let index = |x: usize, y: usize| y * width + x;
        let mut cost = vec![f32::INFINITY; width * height];
        let mut parent = vec![usize::MAX; width * height];
        let mut heap: BinaryHeap<Reverse<(Cost, usize)>> = BinaryHeap::new();
        cost[index(start.0, start.1)] = 0.0;
        heap.push(Reverse((Cost(0.0), index(start.0, start.1))));
        while let Some(Reverse((Cost(here), at))) = heap.pop() {
            if here > cost[at] {
                continue;
            }
            if at == index(goal.0, goal.1) {
                break;
            }
            let (x, y) = (at % width, at / width);
            for (dx, dy) in WAYS {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                let (Ok(nx), Ok(ny)) = (usize::try_from(nx), usize::try_from(ny)) else {
                    continue;
                };
                if nx >= width || ny >= height || !terrain.passable_tile(nx, ny, self.rows) {
                    continue;
                }
                // No cutting a corner through blocking ground,
                // as the flow field rules it.
                if dx != 0 && dy != 0 {
                    let side_a = terrain.passable_tile((x as i64 + dx) as usize, y, self.rows);
                    let side_b = terrain.passable_tile(x, (y as i64 + dy) as usize, self.rows);
                    if !side_a || !side_b {
                        continue;
                    }
                }
                let step = Vec2::new(dx as f32, dy as f32).length() * terrain.tile_metres();
                let pace = terrain.move_mult_tile(nx, ny, self.rows).max(0.01);
                let next = here + step / pace;
                if next < cost[index(nx, ny)] {
                    cost[index(nx, ny)] = next;
                    parent[index(nx, ny)] = at;
                    heap.push(Reverse((Cost(next), index(nx, ny))));
                }
            }
        }
        let total = cost[index(goal.0, goal.1)];
        if !total.is_finite() {
            return None;
        }
        let mut tiles = vec![goal];
        let mut at = index(goal.0, goal.1);
        while at != index(start.0, start.1) {
            at = parent[at];
            if at == usize::MAX {
                return None;
            }
            tiles.push((at % width, at / width));
        }
        tiles.reverse();
        let path: Vec<Vec2> = tiles
            .iter()
            .map(|&(x, y)| terrain.tile_center(x, y))
            .collect();
        // The crossing: the path tile with the most blocking
        // neighbours — a bridge tile between banks, a pass tile
        // in a ridge, a gap tile in a wall line.
        let mut crossing = None;
        let mut most_blocking = 0;
        for &(x, y) in &tiles {
            let blocking = [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter(|&&(dx, dy)| {
                    let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                    match (usize::try_from(nx), usize::try_from(ny)) {
                        (Ok(nx), Ok(ny)) if nx < width && ny < height => {
                            !terrain.passable_tile(nx, ny, self.rows)
                        }
                        _ => false,
                    }
                })
                .count();
            if blocking > most_blocking {
                most_blocking = blocking;
                crossing = Some((
                    terrain.tile_center(x, y),
                    self.kind_at(terrain.tile_center(x, y)),
                ));
            }
        }
        let fast_kind = tiles
            .iter()
            .map(|&(x, y)| terrain.tile_center(x, y))
            .find(|&at| terrain.move_mult(at, self.rows) > 1.0)
            .map(|at| self.kind_at(at));
        Some(Route {
            cost: total,
            path,
            crossing: (most_blocking > 0).then_some(crossing).flatten(),
            fast_kind,
        })
    }

    /// The nearest passable tile to a place, ring by ring in a
    /// fixed order, so a target in the river routes to its bank.
    fn nearest_passable(&self, pos: Vec2) -> Option<(usize, usize)> {
        let terrain = self.terrain;
        let (width, height) = terrain.dims();
        let clamped = Vec2::new(
            pos.x.clamp(
                terrain.origin().x,
                terrain.origin().x + width as f32 * terrain.tile_metres() - 0.01,
            ),
            pos.y.clamp(
                terrain.origin().y,
                terrain.origin().y + height as f32 * terrain.tile_metres() - 0.01,
            ),
        );
        let (cx, cy) = terrain.tile_at(clamped)?;
        if terrain.passable_tile(cx, cy, self.rows) {
            return Some((cx, cy));
        }
        for ring in 1..=(width.max(height) as i64) {
            let mut best: Option<(f32, (usize, usize))> = None;
            for y in cy as i64 - ring..=cy as i64 + ring {
                for x in cx as i64 - ring..=cx as i64 + ring {
                    if (x - cx as i64).abs() != ring && (y - cy as i64).abs() != ring {
                        continue;
                    }
                    let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else {
                        continue;
                    };
                    if x >= width || y >= height || !terrain.passable_tile(x, y, self.rows) {
                        continue;
                    }
                    let dist = terrain.tile_center(x, y).distance(pos);
                    if best.is_none_or(|(best_dist, _)| dist < best_dist) {
                        best = Some((dist, (x, y)));
                    }
                }
            }
            if let Some((_, tile)) = best {
                return Some(tile);
            }
        }
        None
    }
}

const WAYS: [(i64, i64); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

#[derive(Clone, Copy, PartialEq)]
struct Cost(f32);

impl Eq for Cost {}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Cost) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Cost) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

struct Straight {
    cost: f32,
    slow_metres: f32,
    slow_kind: Option<TerrainKind>,
}

struct Route {
    cost: f32,
    path: Vec<Vec2>,
    crossing: Option<(Vec2, TerrainKind)>,
    fast_kind: Option<TerrainKind>,
}

impl Route {
    /// A staging place beyond the crossing: far enough past it
    /// that the squad re-dresses on the far side, short enough of
    /// the target that the enemy stays outside the slot leash.
    fn beyond_crossing(&self, target: Vec2) -> Option<Vec2> {
        let (crossing_at, _) = self.crossing?;
        let start = self
            .path
            .iter()
            .position(|at| at.distance(crossing_at) < 0.01)?;
        let mut walked = 0.0;
        let mut staged = None;
        for pair in self.path[start..].windows(2) {
            walked += pair[0].distance(pair[1]);
            if walked >= 6.0 && staged.is_none() {
                staged = Some(pair[1]);
            }
            if walked >= 3.0 && pair[1].distance(target) >= 8.0 {
                staged = Some(pair[1]);
            }
            if pair[1].distance(target) < 8.0 {
                break;
            }
        }
        staged.map(quantized)
    }

    /// The path place `metres` along the route, or its end.
    fn waypoint(&self, metres: f32) -> Vec2 {
        let mut walked = 0.0;
        for pair in self.path.windows(2) {
            let step = pair[0].distance(pair[1]);
            if walked + step >= metres {
                return pair[1];
            }
            walked += step;
        }
        self.path.last().copied().unwrap_or(Vec2::ZERO)
    }
}

/// Where archers stage toward a target: in range, not on top of it.
fn staging(from: Vec2, target: Vec2) -> Vec2 {
    let dist = from.distance(target);
    if dist <= ARCHER_STAGE_METRES {
        return quantized(from);
    }
    quantized(from.lerp(target, (dist - ARCHER_STAGE_METRES) / dist))
}

/// A kind as a person reads it in a log line.
fn label(kind: TerrainKind) -> String {
    match kind {
        TerrainKind::Deep => "deep water".to_owned(),
        TerrainKind::Shallow => "the ford".to_owned(),
        other => other.name().replace('_', " "),
    }
}
