//! Finishing one battlefield roll (M8 part 3): sealed pockets
//! filled, the winding road laid edge to feature to edge, spawn
//! ground and the objective cleared. Runs after every feature has
//! painted, so the road can cut its gates through all of them.

use std::collections::VecDeque;

use super::paint::{Anchors, Ask, Canvas, between, path_tiles};
use crate::dice::Dice;
use crate::terrain::TerrainKind;
use crate::tuning::TerrainTuning;

/// Passable ground the flood from deploy_a cannot reach, while both
/// deployments and the objective can, is a pocket sealed by its
/// obstacles: fill it with the kind that sealed it, so no street or
/// chamber is a trap with no way in. A roll where a deployment or
/// the objective itself is sealed is left for validity to refuse.
pub(super) fn fill_sealed_pockets(
    canvas: &mut Canvas,
    rows: &TerrainTuning,
    anchors: &Anchors,
    interior: bool,
) {
    let (width, height) = (canvas.width, canvas.height);
    let passable =
        |canvas: &Canvas, x: usize, y: usize| !rows.row(canvas.tiles[y * width + x]).blocks_move;
    let mut reached = vec![false; width * height];
    let mut queue = VecDeque::new();
    let start = (anchors.deploy_a.0 as usize, anchors.deploy_a.1 as usize);
    if passable(canvas, start.0, start.1) {
        reached[start.1 * width + start.0] = true;
        queue.push_back(start);
    }
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx < width && ny < height && !reached[ny * width + nx] && passable(canvas, nx, ny) {
                reached[ny * width + nx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    let covers = |p: (i32, i32)| reached[p.1 as usize * width + p.0 as usize];
    if !covers(anchors.deploy_b) || !covers(anchors.objective) {
        return;
    }
    let mut fills = Vec::new();
    for y in 0..height {
        for x in 0..width {
            if passable(canvas, x, y) && !reached[y * width + x] {
                let neighbour = [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ]
                .into_iter()
                .filter(|&(nx, ny)| nx < width && ny < height)
                .map(|(nx, ny)| canvas.tiles[ny * width + nx])
                .find(|kind| rows.row(*kind).blocks_move);
                let fill = if interior {
                    TerrainKind::CavernWall
                } else {
                    match neighbour {
                        Some(TerrainKind::Building) => TerrainKind::Building,
                        Some(TerrainKind::StoneHall) => TerrainKind::StoneHall,
                        Some(TerrainKind::Lava) => TerrainKind::Lava,
                        Some(TerrainKind::Deep) => TerrainKind::Deep,
                        Some(TerrainKind::LowWall | TerrainKind::HighWall) => TerrainKind::HighWall,
                        _ => TerrainKind::Rock,
                    }
                };
                fills.push((x, y, fill));
            }
        }
    }
    for (x, y, fill) in fills {
        canvas.set(x as i32, y as i32, fill);
        canvas.set_height(
            x as i32,
            y as i32,
            if fill == TerrainKind::Rock { 2 } else { 0 },
        );
    }
}

/// The road: in at the edge nearest one deployment, through that
/// deployment, squarely over the objective crossing, through the
/// other deployment and out at a different edge. It cuts gates
/// through walls and streets through buildings rather than
/// stopping at them, and where it crosses deep water it is bridge,
/// so the road network is one piece by construction — whichever
/// way the river runs and whichever sides the armies stand on.
pub(super) fn road(canvas: &mut Canvas, dice: &mut Dice, anchors: &Anchors, has_town: bool) {
    let (w, h) = (canvas.width as f32, canvas.height as f32);
    let deploy_a = (
        anchors.deploy_a.0 as f32 + 0.5,
        anchors.deploy_a.1 as f32 + 0.5,
    );
    let deploy_b = (
        anchors.deploy_b.0 as f32 + 0.5,
        anchors.deploy_b.1 as f32 + 0.5,
    );
    let objective = (
        anchors.objective.0 as f32 + 0.5,
        anchors.objective.1 as f32 + 0.5,
    );
    // Each deployment's edge: the nearest edge point whose stretch
    // to the deployment does not cross the river (a road that
    // bridges the water twice is two crossings, not one road).
    // The two ends use different edges.
    let edge_point = |deploy: (f32, f32), taken: Option<usize>| -> (usize, (f32, f32)) {
        let candidates = [
            (deploy.0, h - 0.5),
            (w - 0.5, deploy.1),
            (deploy.0, 0.5),
            (0.5, deploy.1),
        ];
        let mut best = (usize::MAX, candidates[0], f32::INFINITY);
        for (edge, point) in candidates.iter().enumerate() {
            if taken == Some(edge) {
                continue;
            }
            let (dx, dy) = (point.0 - deploy.0, point.1 - deploy.1);
            let mut score = (dx * dx + dy * dy).sqrt();
            if anchors.river_path.crosses_segment(*point, deploy) {
                score += 1000.0;
            }
            if score < best.2 {
                best = (edge, *point, score);
            }
        }
        (best.0, best.1)
    };
    let (edge_a, entry_a) = edge_point(deploy_a, None);
    let (_, entry_b) = edge_point(deploy_b, Some(edge_a));

    // Approach points square to the crossing on each bank, so the
    // road meets the deck head-on instead of wandering across the
    // water somewhere else and bridging it a second time.
    let approaches = anchors.crossing.map(|(center, tangent)| {
        let normal = (-tangent.1, tangent.0);
        let approach = |deploy: (f32, f32)| {
            let side = (deploy.0 - center.0) * normal.0 + (deploy.1 - center.1) * normal.1;
            let sign = if side < 0.0 { -1.0 } else { 1.0 };
            (
                (center.0 + normal.0 * sign * (anchors.river_half + 3.5)).clamp(1.0, w - 2.0),
                (center.1 + normal.1 * sign * (anchors.river_half + 3.5)).clamp(1.0, h - 2.0),
            )
        };
        (approach(deploy_a), approach(deploy_b))
    });

    // The town joins the road on its own side of the crossing, so
    // routing through it never bridges the river twice either.
    let town = has_town.then_some(anchors.town_center);
    let town_with_a = town.is_some_and(|town| {
        let dist2 = |a: (f32, f32), b: (f32, f32)| {
            let (dx, dy) = (a.0 - b.0, a.1 - b.1);
            dx * dx + dy * dy
        };
        let to_a = dist2(town, deploy_a);
        let to_b = dist2(town, deploy_b);
        to_a <= to_b
    });

    let mut waypoints = vec![entry_a, deploy_a];
    if town_with_a && let Some(town) = town {
        waypoints.push(town);
    }
    if let Some((approach_a, _)) = approaches {
        waypoints.push(approach_a);
    }
    waypoints.push(objective);
    if let Some((_, approach_b)) = approaches {
        waypoints.push(approach_b);
    }
    if !town_with_a && let Some(town) = town {
        waypoints.push(town);
    }
    waypoints.push(deploy_b);
    waypoints.push(entry_b);

    let bow = between(dice, 0.8, 2.0);
    let phase = between(dice, 0.0, std::f32::consts::TAU);
    for (index, pair) in waypoints.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let length = {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            (dx * dx + dy * dy).sqrt()
        };
        // Short stretches and the crossing approaches run true;
        // only the long hauls wind.
        let segment_bow = if length < 9.0 { 0.0 } else { bow };
        for (x, y) in path_tiles(&[a, b], segment_bow, phase + index as f32, 0.75, canvas) {
            let there = canvas.tiles[y * canvas.width + x];
            match there {
                TerrainKind::Bridge => {}
                TerrainKind::Deep => {
                    canvas.set(x as i32, y as i32, TerrainKind::Bridge);
                    canvas.set_height(x as i32, y as i32, 0);
                }
                TerrainKind::Rock
                | TerrainKind::Building
                | TerrainKind::StoneHall
                | TerrainKind::Lava
                | TerrainKind::LowWall
                | TerrainKind::HighWall
                | TerrainKind::CavernWall => {
                    canvas.set(x as i32, y as i32, TerrainKind::Road);
                    canvas.set_height(x as i32, y as i32, 0);
                }
                _ => canvas.set(x as i32, y as i32, TerrainKind::Road),
            }
        }
    }
}

/// Spawn ground: a cleared disc a squad can form on, whatever the
/// features painted there. Road and bridge through it stay. The
/// company footprint reaches past the disc (archers 4.5 m back, a
/// 12-wide warrior line 6.6 m to each flank), so blocking kinds in
/// that rectangle clear too — passable ground there is left as
/// painted, so a forest deployment still deploys in trees.
pub(super) fn clear_spawn(canvas: &mut Canvas, at: (i32, i32), ask: &Ask) {
    let ground = ask.clear_ground();
    for y in at.1 - 4..=at.1 + 4 {
        for x in at.0 - 3..=at.0 + 3 {
            let (dx, dy) = (x - at.0, y - at.1);
            let disc = dx * dx + dy * dy <= 9;
            match canvas.get(x, y) {
                Some(TerrainKind::Road | TerrainKind::Bridge) => {}
                Some(kind)
                    if disc
                        || matches!(
                            kind,
                            TerrainKind::Deep
                                | TerrainKind::Lava
                                | TerrainKind::Rock
                                | TerrainKind::Building
                                | TerrainKind::StoneHall
                                | TerrainKind::LowWall
                                | TerrainKind::HighWall
                                | TerrainKind::CavernWall
                        ) =>
                {
                    canvas.set(x, y, ground);
                    canvas.set_height(x, y, 0);
                }
                _ => {}
            }
        }
    }
}

/// Clearing the objective's 3x3 must not convert deep water: on a
/// two-row bridge the tiles beside the deck are the river, and
/// grassing them would paint a second, wider crossing nobody asked
/// for. Other blocking kinds still clear; an objective standing in
/// deep water itself is left for validity to refuse by name
/// (`sealed_objective`), not rescued into a ford.
pub(super) fn clear_objective(canvas: &mut Canvas, at: (i32, i32), ask: &Ask) {
    for y in at.1 - 1..=at.1 + 1 {
        for x in at.0 - 1..=at.0 + 1 {
            if matches!(
                canvas.get(x, y),
                Some(
                    TerrainKind::Building
                        | TerrainKind::StoneHall
                        | TerrainKind::Rock
                        | TerrainKind::LowWall
                        | TerrainKind::HighWall
                        | TerrainKind::CavernWall
                )
            ) {
                // The locale's floor, or grass/cavern floor as
                // before locales. Lava, like deep water, is not
                // cleared: an objective in it is refused by name.
                canvas.set(x, y, ask.floor);
                canvas.set_height(x, y, 0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battlefield::paint::Canvas;

    fn ask() -> Ask {
        Ask {
            interior: false,
            layout: super::super::locale::Layout::Centre,
            base: TerrainKind::Grass,
            floor: TerrainKind::Grass,
            patch: TerrainKind::Mud,
            cover_kind: TerrainKind::Forest,
            forest: 0.0,
            mountain: 0.0,
            town: 0.0,
            town_ground: TerrainKind::Town,
            building: TerrainKind::Building,
            road: false,
            walls: false,
            river: None,
            scatter: &[],
            channels: None,
            transition: None,
            biome: super::super::Biome::Grassland,
            block_tags: &[],
            block_chance: 0.0,
        }
    }

    /// A valid two-row bridge over a three-wide river, objective on
    /// the deck: clearing must keep the deep water beside the deck
    /// deep, or the 3x3 paints an extra crossing next to the bridge.
    #[test]
    fn clearing_the_objective_keeps_the_river_beside_the_bridge() {
        let mut canvas = Canvas::new(9, 9, TerrainKind::Grass);
        for y in 0..9 {
            for x in 3..=5 {
                canvas.set(x, y, TerrainKind::Deep);
            }
        }
        for y in 4..=5 {
            for x in 3..=5 {
                canvas.set(x, y, TerrainKind::Bridge);
            }
        }
        canvas.set(5, 5, TerrainKind::Building);
        clear_objective(&mut canvas, (4, 4), &ask());
        for x in 3..=5 {
            assert_eq!(
                canvas.get(x, 3),
                Some(TerrainKind::Deep),
                "deep water beside the bridge at ({x}, 3) was cleared"
            );
        }
        assert_eq!(canvas.get(4, 4), Some(TerrainKind::Bridge));
        // Other blocking kinds in the 3x3 still clear.
        assert_eq!(canvas.get(5, 5), Some(TerrainKind::Grass));
    }

    /// An objective in deep water stays deep: validity refuses the
    /// roll (`sealed_objective`) instead of the clearing rescuing it.
    #[test]
    fn clearing_the_objective_does_not_rescue_one_in_deep_water() {
        let mut canvas = Canvas::new(9, 9, TerrainKind::Deep);
        clear_objective(&mut canvas, (4, 4), &ask());
        assert_eq!(canvas.get(4, 4), Some(TerrainKind::Deep));
    }
}
