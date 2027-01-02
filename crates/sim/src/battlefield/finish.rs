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

/// The road: in at the west edge, winding through deployment, town
/// and objective (the bridge or pass among them), out at the east
/// edge. It cuts gates through walls and streets through buildings
/// rather than stopping at them, and where it crosses deep water it
/// is bridge, so the road network is one piece by construction.
pub(super) fn road(canvas: &mut Canvas, dice: &mut Dice, anchors: &Anchors, has_town: bool) {
    let (w, h) = (canvas.width as f32, canvas.height as f32);
    let west_y =
        (anchors.objective.1 as f32 + between(dice, -h * 0.16, h * 0.16)).clamp(1.0, h - 2.0);
    let east_y =
        (anchors.objective.1 as f32 + between(dice, -h * 0.16, h * 0.16)).clamp(1.0, h - 2.0);
    let mut middle = vec![
        (anchors.deploy_a.0 as f32, anchors.deploy_a.1 as f32),
        (anchors.objective.0 as f32, anchors.objective.1 as f32),
        (anchors.deploy_b.0 as f32, anchors.deploy_b.1 as f32),
    ];
    if has_town {
        middle.push(anchors.town_center);
    }
    middle.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut waypoints = vec![(0.0, west_y)];
    waypoints.extend(middle);
    waypoints.push((w - 1.0, east_y));
    let bow = between(dice, 0.8, 2.0);
    let phase = between(dice, 0.0, std::f32::consts::TAU);
    for (x, y) in path_tiles(&waypoints, bow, phase, 0.75, canvas) {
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
