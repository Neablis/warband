//! Validity of a generated roll (M8 part 3): the checks a roll must
//! pass before `generate` returns it, each failure a named,
//! countable `RejectionReason`. Reachability is a flood fill over
//! passable tiles — the same ground troops will path over — so a
//! sealed deployment, objective, street or chamber is caught here,
//! not discovered at the gate.

use std::collections::VecDeque;

use glam::Vec2;

use super::locale::recipe;
use super::{BattlefieldSpec, Biome, DeployZone, RejectionReason};
use crate::terrain::{Terrain, TerrainKind};
use crate::tuning::TerrainTuning;

/// Every reason `terrain` fails the spec it was rolled for. Empty is
/// a valid battlefield.
pub(super) fn rejections(
    spec: &BattlefieldSpec,
    terrain: &Terrain,
    deploy_a: DeployZone,
    deploy_b: DeployZone,
    objective: Vec2,
    rows: &TerrainTuning,
) -> Vec<RejectionReason> {
    let mut reasons: Vec<RejectionReason> = Vec::new();
    let mut push = |reason: RejectionReason| {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    };
    let (width, height) = terrain.dims();
    let passable = |x: usize, y: usize| terrain.passable_tile(x, y, rows);

    // Legal spawns: the centre and its inner disc stand on passable
    // ground, and most of the zone is ground a squad can form on.
    for zone in [deploy_a, deploy_b] {
        let legal = terrain.tile_at(zone.center).is_some_and(|(cx, cy)| {
            let disc = (cy.saturating_sub(2)..=(cy + 2).min(height - 1))
                .all(|y| (cx.saturating_sub(2)..=(cx + 2).min(width - 1)).all(|x| passable(x, y)));
            let (mut inside, mut open) = (0usize, 0usize);
            for y in 0..height {
                for x in 0..width {
                    if terrain.tile_center(x, y).distance(zone.center) <= zone.radius {
                        inside += 1;
                        open += usize::from(passable(x, y));
                    }
                }
            }
            disc && inside > 0 && open * 2 >= inside
        });
        if !legal {
            push(RejectionReason::SpawnBlocked);
        }
    }

    if !terrain.passable(objective, rows) {
        push(RejectionReason::SealedObjective);
    }

    // Reachability: one flood from deploy_a must cover deploy_b, the
    // objective, and every passable tile — no sealed pocket of
    // street, chamber or field anywhere.
    let reached = flood(terrain, terrain.tile_at(deploy_a.center), rows);
    let covers = |pos: Vec2| {
        terrain
            .tile_at(pos)
            .is_some_and(|(x, y)| reached[y * width + x])
    };
    // The recipe's floors judge like the spec's own numbers: a
    // locale town sealed by its halls is a wall seal by name.
    let recipe = spec.locale.map(recipe);
    let walled = spec.walls
        || spec.town > 0.0
        || recipe
            .as_ref()
            .is_some_and(|recipe| recipe.walls || recipe.town > 0.0);
    if !covers(deploy_b.center) {
        push(RejectionReason::SealedDeployment);
        if walled {
            push(RejectionReason::WallSealed);
        }
    }
    if !covers(objective) {
        push(RejectionReason::SealedObjective);
        if walled {
            push(RejectionReason::WallSealed);
        }
    }
    let sealed_pocket =
        (0..height).any(|y| (0..width).any(|x| passable(x, y) && !reached[y * width + x]));
    if sealed_pocket {
        if spec.interior || spec.biome == Biome::Cavern {
            push(RejectionReason::MouthTooNarrow);
        } else if walled {
            push(RejectionReason::WallSealed);
        } else {
            push(RejectionReason::SealedDeployment);
        }
    }

    // Crossings: asked for, present, and at least two tiles wide, so
    // a squad crossing is a decision and not a traffic jam of one.
    if let Some(river) = &spec.river.or_else(|| recipe.as_ref().and_then(|r| r.river)) {
        if !river.bridge && !river.ford {
            push(RejectionReason::NoCrossing);
        }
        if !terrain.tiles().contains(&TerrainKind::Deep) {
            push(RejectionReason::NoCrossing);
        }
        for (asked, kind) in [
            (river.bridge, TerrainKind::Bridge),
            (river.ford, TerrainKind::Shallow),
        ] {
            if asked && !crossing_usable(terrain, kind) {
                // Present but a thread is too narrow; absent is no
                // crossing at all. Judged by component shape, not
                // rows, so a deck across an east–west river counts
                // the same as one across a north–south river.
                if terrain.tiles().contains(&kind) {
                    push(RejectionReason::CrossingTooNarrow);
                } else {
                    push(RejectionReason::NoCrossing);
                }
            }
        }
    }

    if (spec.road || recipe.as_ref().is_some_and(|recipe| recipe.road))
        && !road_connected(terrain, deploy_a, deploy_b, objective)
    {
        push(RejectionReason::RoadDisconnected);
    }

    // A cavern with no floor, or chambers the flood cannot join, is
    // a mouth problem by name.
    if (spec.interior || spec.biome == Biome::Cavern)
        && !terrain.tiles().contains(&TerrainKind::CavernFloor)
    {
        push(RejectionReason::MouthTooNarrow);
    }

    reasons
}

/// A usable crossing of one kind: a connected deck at least two
/// tiles wide in both directions of its bounding box, whichever
/// way the river runs. A ford the road has cut in two still
/// counts by its total shallow ground.
fn crossing_usable(terrain: &Terrain, kind: TerrainKind) -> bool {
    let (width, height) = terrain.dims();
    let mut seen = vec![false; width * height];
    let mut total = 0usize;
    for y in 0..height {
        for x in 0..width {
            if seen[y * width + x] || terrain.at_tile(x, y) != Some(kind) {
                continue;
            }
            let (mut count, mut queue) = (0usize, VecDeque::from([(x, y)]));
            let (mut west, mut east, mut south, mut north) = (x, x, y, y);
            seen[y * width + x] = true;
            while let Some((cx, cy)) = queue.pop_front() {
                count += 1;
                west = west.min(cx);
                east = east.max(cx);
                south = south.min(cy);
                north = north.max(cy);
                for (nx, ny) in neighbours(cx, cy, width, height) {
                    if !seen[ny * width + nx] && terrain.at_tile(nx, ny) == Some(kind) {
                        seen[ny * width + nx] = true;
                        queue.push_back((nx, ny));
                    }
                }
            }
            total += count;
            if count >= 4 && east - west >= 1 && north - south >= 1 {
                return true;
            }
        }
    }
    kind == TerrainKind::Shallow && total >= 6
}

/// Road connectivity: the road network (road and bridge tiles)
/// through the objective reaches both deployments and at least
/// two different field edges — in one side and out another,
/// whichever sides the course put the armies on.
fn road_connected(
    terrain: &Terrain,
    deploy_a: DeployZone,
    deploy_b: DeployZone,
    objective: Vec2,
) -> bool {
    let (width, height) = terrain.dims();
    let on_road = |x: usize, y: usize| {
        matches!(
            terrain.at_tile(x, y),
            Some(TerrainKind::Road | TerrainKind::Bridge)
        )
    };
    let Some(start) = terrain.tile_at(objective) else {
        return false;
    };
    if !on_road(start.0, start.1) {
        return false;
    }
    let mut seen = vec![false; width * height];
    let mut queue = VecDeque::from([start]);
    seen[start.1 * width + start.0] = true;
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in neighbours(x, y, width, height) {
            if !seen[ny * width + nx] && on_road(nx, ny) {
                seen[ny * width + nx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    let edges = [
        (0..width).any(|x| seen[(height - 1) * width + x]),
        (0..height).any(|y| seen[y * width + width - 1]),
        (0..width).any(|x| seen[x]),
        (0..height).any(|y| seen[y * width]),
    ];
    let covers = |zone: DeployZone| {
        terrain
            .tile_at(zone.center)
            .is_some_and(|(x, y)| seen[y * width + x])
    };
    edges.iter().filter(|edge| **edge).count() >= 2 && covers(deploy_a) && covers(deploy_b)
}

/// Passable tiles reachable from `start` (all false without one).
fn flood(terrain: &Terrain, start: Option<(usize, usize)>, rows: &TerrainTuning) -> Vec<bool> {
    let (width, height) = terrain.dims();
    let mut seen = vec![false; width * height];
    let mut queue = VecDeque::new();
    if let Some((x, y)) = start
        && terrain.passable_tile(x, y, rows)
    {
        seen[y * width + x] = true;
        queue.push_back((x, y));
    }
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in neighbours(x, y, width, height) {
            if !seen[ny * width + nx] && terrain.passable_tile(nx, ny, rows) {
                seen[ny * width + nx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    seen
}

fn neighbours(x: usize, y: usize, width: usize, height: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::with_capacity(4);
    if x > 0 {
        out.push((x - 1, y));
    }
    if x + 1 < width {
        out.push((x + 1, y));
    }
    if y > 0 {
        out.push((x, y - 1));
    }
    if y + 1 < height {
        out.push((x, y + 1));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battlefield::RiverSpec;

    fn field(walls: &[(usize, usize, TerrainKind)]) -> (Terrain, DeployZone, DeployZone, Vec2) {
        let mut terrain = Terrain::new(2.0, 12, 12, TerrainKind::Grass);
        for &(x, y, kind) in walls {
            assert!(terrain.set_tile(x, y, kind));
        }
        let zone = |x: usize| DeployZone {
            center: terrain.tile_center(x, 6),
            radius: 6.0,
        };
        let objective = terrain.tile_center(6, 6);
        let (a, b) = (zone(2), zone(9));
        (terrain, a, b, objective)
    }

    #[test]
    fn a_sealed_wall_line_is_named() {
        let line: Vec<_> = (0..12).map(|y| (6, y, TerrainKind::HighWall)).collect();
        let (terrain, a, b, objective) = field(&line);
        let spec = BattlefieldSpec {
            walls: true,
            ..BattlefieldSpec::default()
        };
        let reasons = rejections(&spec, &terrain, a, b, objective, &TerrainTuning::default());
        assert!(
            reasons.contains(&RejectionReason::WallSealed),
            "{reasons:?}"
        );
        assert!(
            reasons.contains(&RejectionReason::SealedDeployment),
            "{reasons:?}"
        );
    }

    #[test]
    fn a_wall_with_a_gap_is_valid() {
        let line: Vec<_> = (0..12)
            .filter(|y| !(5..=7).contains(y))
            .map(|y| (6, y, TerrainKind::LowWall))
            .collect();
        let (terrain, a, b, objective) = field(&line);
        let spec = BattlefieldSpec {
            walls: true,
            ..BattlefieldSpec::default()
        };
        assert!(rejections(&spec, &terrain, a, b, objective, &TerrainTuning::default()).is_empty());
    }

    #[test]
    fn an_uncrossable_river_and_a_broken_road_are_named() {
        let river: Vec<_> = (0..12).map(|y| (6, y, TerrainKind::Deep)).collect();
        let (terrain, a, b, objective) = field(&river);
        let spec = BattlefieldSpec {
            river: Some(RiverSpec {
                bridge: false,
                ford: false,
                width_metres: 2.0,
                bridges: 0,
                course: super::super::RiverCourse::NorthSouth,
            }),
            road: true,
            ..BattlefieldSpec::default()
        };
        let reasons = rejections(&spec, &terrain, a, b, objective, &TerrainTuning::default());
        assert!(
            reasons.contains(&RejectionReason::NoCrossing),
            "{reasons:?}"
        );
        assert!(
            reasons.contains(&RejectionReason::RoadDisconnected),
            "{reasons:?}"
        );
    }

    /// The objective clearing preserves deep water, so an objective
    /// standing in it must be refused here by name, not passed.
    #[test]
    fn an_objective_in_deep_water_is_named() {
        let (terrain, a, b, objective) = field(&[(6, 6, TerrainKind::Deep)]);
        let reasons = rejections(
            &BattlefieldSpec::default(),
            &terrain,
            a,
            b,
            objective,
            &TerrainTuning::default(),
        );
        assert!(
            reasons.contains(&RejectionReason::SealedObjective),
            "{reasons:?}"
        );
    }

    #[test]
    fn spawn_ground_in_a_building_is_named() {
        let (terrain, a, b, objective) = field(&[(2, 6, TerrainKind::Building)]);
        let reasons = rejections(
            &BattlefieldSpec::default(),
            &terrain,
            a,
            b,
            objective,
            &TerrainTuning::default(),
        );
        assert!(
            reasons.contains(&RejectionReason::SpawnBlocked),
            "{reasons:?}"
        );
    }
}
