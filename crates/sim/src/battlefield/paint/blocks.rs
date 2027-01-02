//! Placing landscape blocks into one roll: which pieces arrive
//! (asked by name, picked by tag, or rolled sparingly by biome
//! and locale — sometimes plain), and where each stands. Ground
//! is scored against the piece's fit zones, the piece turns and
//! mirrors to the field, and a placement is only accepted where
//! it seals nothing: deployments, objective and every passable
//! tile stay reachable with the piece standing. Entrances are
//! joined to the road once the road is laid.

use std::collections::VecDeque;

use glam::Vec2;

use super::super::blocks::{BLOCK_SETS, BLOCKS, LandscapeBlock, block};
use super::super::{BattlefieldSpec, Biome, BlockTag, PlacedBlock};
use super::{Anchors, Ask, Canvas, below, between};

mod ground;

use crate::dice::Dice;
use crate::terrain::TerrainKind;
use crate::tuning::TerrainTuning;
use ground::{Ground, clear_of_anchors, clear_of_standing, jitter, score};

/// What placement left on the field: the placed pieces for the
/// report, and their entrance tiles for the road to join.
pub(super) struct Placement {
    pub(super) placed: Vec<PlacedBlock>,
    pub(super) entrances: Vec<(i32, i32)>,
}

/// A piece already standing, for spacing and combo adjacency.
pub(super) struct Standing {
    pub(super) entry: &'static LandscapeBlock,
    pub(super) center: (f32, f32),
    pub(super) half: f32,
}

pub(super) fn place(
    canvas: &mut Canvas,
    dice: &mut Dice,
    ask: &Ask,
    anchors: &Anchors,
    spec: &BattlefieldSpec,
    rows: &TerrainTuning,
) -> Placement {
    let chosen = select(dice, ask, spec);
    let mut placement = Placement {
        placed: Vec::new(),
        entrances: Vec::new(),
    };
    if chosen.is_empty() {
        return placement;
    }
    let ground = Ground::read(canvas, anchors);
    let ctx = Ctx {
        ask,
        anchors,
        rows,
        ground: &ground,
        sealed_before: sealed_tiles(canvas, anchors, rows),
    };
    let mut standing: Vec<Standing> = Vec::new();
    for entry in chosen {
        if let Some(landed) = place_one(canvas, dice, &ctx, entry, &standing) {
            let Landed {
                placed,
                entrances,
                center,
                half,
            } = landed;
            standing.push(Standing {
                entry,
                center,
                half,
            });
            placement.placed.push(placed);
            placement.entrances.extend(entrances);
        }
    }
    placement
}

/// Which pieces arrive. Asked-for pieces always try; a tag pick
/// or a procedural roll may bring a combo partner. With nothing
/// asked, the locale recipe or the biome rolls sparingly — the
/// plain field is the common outcome.
fn select(dice: &mut Dice, ask: &Ask, spec: &BattlefieldSpec) -> Vec<&'static LandscapeBlock> {
    let mut chosen: Vec<&'static LandscapeBlock> = Vec::new();
    for name in &spec.landscape_blocks {
        if let Some(entry) = block(name) {
            chosen.push(entry);
        }
    }
    for tag in &spec.block_tags {
        if let Some(entry) = pick_tagged(dice, ask, *tag, &chosen) {
            chosen.push(entry);
            maybe_combo(dice, entry, &mut chosen);
        }
    }
    if chosen.is_empty() && !ask.interior {
        let (chance, pool) = if !ask.block_tags.is_empty() {
            (
                ask.block_chance,
                BLOCKS
                    .iter()
                    .filter(|entry| entry.tags.iter().any(|tag| ask.block_tags.contains(tag)))
                    .collect::<Vec<_>>(),
            )
        } else {
            (
                match ask.biome {
                    Biome::Grassland | Biome::Cavern => 0.0,
                    _ => 0.30,
                },
                BLOCKS
                    .iter()
                    .filter(|entry| entry.biomes.contains(&ask.biome))
                    .collect::<Vec<_>>(),
            )
        };
        if chance > 0.0 && !pool.is_empty() && dice.chance(chance) {
            let entry = pool[below(dice, pool.len())];
            chosen.push(entry);
            maybe_combo(dice, entry, &mut chosen);
        }
    }
    chosen
}

fn pick_tagged(
    dice: &mut Dice,
    ask: &Ask,
    tag: BlockTag,
    chosen: &[&'static LandscapeBlock],
) -> Option<&'static LandscapeBlock> {
    let pool: Vec<_> = BLOCKS
        .iter()
        .filter(|entry| entry.tags.contains(&tag))
        .collect();
    if pool.is_empty() {
        return None;
    }
    // Prefer pieces that belong in this biome, then pieces not
    // already standing, where the catalogue offers a choice.
    let at_home: Vec<_> = pool
        .iter()
        .copied()
        .filter(|entry| entry.biomes.is_empty() || entry.biomes.contains(&ask.biome))
        .collect();
    let pool = if at_home.is_empty() { pool } else { at_home };
    let fresh: Vec<_> = pool
        .iter()
        .copied()
        .filter(|entry| !chosen.iter().any(|picked| picked.name == entry.name))
        .collect();
    let pool = if fresh.is_empty() { pool } else { fresh };
    Some(pool[below(dice, pool.len())])
}

/// A picked piece may bring a partner it composes with — a
/// walled town with its wizard tower, a harbour with its light.
fn maybe_combo(
    dice: &mut Dice,
    entry: &'static LandscapeBlock,
    chosen: &mut Vec<&'static LandscapeBlock>,
) {
    if !dice.chance(0.35) {
        return;
    }
    let mut partners: Vec<&'static LandscapeBlock> =
        entry.combos.iter().filter_map(|name| block(name)).collect();
    for set in BLOCK_SETS {
        if set.blocks.contains(&entry.name) {
            for name in set.blocks {
                if let Some(partner) = block(name)
                    && !partners.iter().any(|known| known.name == partner.name)
                {
                    partners.push(partner);
                }
            }
        }
    }
    partners.retain(|partner| {
        partner.name != entry.name && !chosen.iter().any(|picked| picked.name == partner.name)
    });
    if !partners.is_empty() {
        chosen.push(partners[below(dice, partners.len())]);
    }
}

/// One candidate standing: footprint origin (south-west tile),
/// rotation, mirror, and its score.
struct Candidate {
    origin: (i32, i32),
    size: (usize, usize),
    rotation: u8,
    mirror: bool,
    score: f32,
}

struct Landed {
    placed: PlacedBlock,
    entrances: Vec<(i32, i32)>,
    center: (f32, f32),
    half: f32,
}

struct Ctx<'a> {
    ask: &'a Ask,
    anchors: &'a Anchors,
    rows: &'a TerrainTuning,
    ground: &'a Ground,
    sealed_before: usize,
}

fn place_one(
    canvas: &mut Canvas,
    dice: &mut Dice,
    ctx: &Ctx,
    entry: &'static LandscapeBlock,
    standing: &[Standing],
) -> Option<Landed> {
    let (ask, anchors, rows, ground) = (ctx.ask, ctx.anchors, ctx.rows, ctx.ground);
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    let phase = between(dice, 0.0, 1000.0) as u32;
    let mut candidates = Vec::new();
    for rotation in 0..4u8 {
        let size = rotated_size(entry, rotation);
        let half = size.0.max(size.1) as f32 / 2.0;
        for mirror in [false, true] {
            let mut cy = 2;
            while cy < h - 1 {
                let mut cx = 2;
                while cx < w - 1 {
                    let origin = (cx - size.0 as i32 / 2, cy - size.1 as i32 / 2);
                    if origin.0 >= 1
                        && origin.1 >= 1
                        && origin.0 + (size.0 as i32) < w
                        && origin.1 + (size.1 as i32) < h
                        && clear_of_anchors(anchors, (cx, cy), half)
                        && clear_of_standing(entry, standing, (cx, cy), half)
                    {
                        let score = score(entry, ask, ground, origin, size, standing)
                            + jitter(phase, cx, cy, rotation, mirror);
                        candidates.push(Candidate {
                            origin,
                            size,
                            rotation,
                            mirror,
                            score,
                        });
                    }
                    cx += 2;
                }
                cy += 2;
            }
        }
    }
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    for candidate in candidates.iter().take(160) {
        if !template_fits(canvas, ask, anchors, ground, entry, candidate) {
            continue;
        }
        // Trial on a copy: the piece stands only where it seals
        // nothing that was not sealed before it.
        let mut trial = Canvas {
            width: canvas.width,
            height: canvas.height,
            tiles: canvas.tiles.clone(),
            heights: canvas.heights.clone(),
        };
        paint_block(&mut trial, ask, entry, candidate);
        if sealed_tiles(&trial, anchors, rows) > ctx.sealed_before {
            continue;
        }
        let entrances = paint_block(canvas, ask, entry, candidate);
        let center_tile = (
            candidate.origin.0 as f32 + (candidate.size.0 as f32 - 1.0) / 2.0,
            candidate.origin.1 as f32 + (candidate.size.1 as f32 - 1.0) / 2.0,
        );
        let tile = rows.tile_metres;
        let placed = PlacedBlock {
            name: entry.name.to_owned(),
            center: Vec2::new(
                (center_tile.0 + 0.5 - canvas.width as f32 / 2.0) * tile,
                (center_tile.1 + 0.5 - canvas.height as f32 / 2.0) * tile,
            ),
            size: candidate.size,
            rotation: candidate.rotation,
        };
        return Some(Landed {
            placed,
            entrances,
            center: center_tile,
            half: candidate.size.0.max(candidate.size.1) as f32 / 2.0,
        });
    }
    None
}

fn rotated_size(entry: &LandscapeBlock, rotation: u8) -> (usize, usize) {
    let (w, h) = entry.size();
    if rotation % 2 == 0 { (w, h) } else { (h, w) }
}

/// Template tiles against the ground already painted: never over
/// a bridge, never land in deep water, never through a building
/// or the road's route. A dug harbour basin and a mill channel
/// may paint water over soft shore ground.
fn template_fits(
    canvas: &Canvas,
    ask: &Ask,
    anchors: &Anchors,
    ground: &Ground,
    entry: &LandscapeBlock,
    candidate: &Candidate,
) -> bool {
    for (tile, kind, _) in template_tiles(entry, candidate) {
        let Some(there) = canvas.get(tile.0, tile.1) else {
            return false;
        };
        if there == TerrainKind::Bridge {
            return false;
        }
        if there == TerrainKind::Deep && !matches!(kind, TerrainKind::Deep | TerrainKind::Shallow) {
            return false;
        }
        if kind == TerrainKind::Deep
            && !matches!(
                there,
                TerrainKind::Deep
                    | TerrainKind::Shallow
                    | TerrainKind::Sand
                    | TerrainKind::Mud
                    | TerrainKind::Marsh
            )
        {
            return false;
        }
        if matches!(
            there,
            TerrainKind::Building
                | TerrainKind::StoneHall
                | TerrainKind::Rock
                | TerrainKind::Lava
                | TerrainKind::HighWall
                | TerrainKind::CavernWall
        ) && kind != there
        {
            return false;
        }
        if there == TerrainKind::Road && kind != TerrainKind::Road {
            return false;
        }
        if ask.road && kind != TerrainKind::Road && ground.route_at(tile.0, tile.1) < 2.0 {
            return false;
        }
        let (dx, dy) = (tile.0 - anchors.objective.0, tile.1 - anchors.objective.1);
        if dx * dx + dy * dy <= 4 {
            return false;
        }
    }
    true
}

/// The template's painted tiles at a candidate: tile, kind
/// (entrances as road, the marked place as town ground), and
/// height where the template sets one.
fn template_tiles(
    entry: &LandscapeBlock,
    candidate: &Candidate,
) -> Vec<((i32, i32), TerrainKind, Option<i8>)> {
    let (tw, th) = entry.size();
    let mut out = Vec::new();
    for (row, line) in entry.rows.iter().enumerate() {
        for (col, ch) in line.chars().enumerate() {
            let Some(kind) = legend(ch) else {
                continue;
            };
            // Local east/north, mirrored, then turned clockwise.
            let (mut u, v) = (col as i32, th as i32 - 1 - row as i32);
            if candidate.mirror {
                u = tw as i32 - 1 - u;
            }
            let (u, v) = match candidate.rotation {
                0 => (u, v),
                1 => (v, tw as i32 - 1 - u),
                2 => (tw as i32 - 1 - u, th as i32 - 1 - v),
                _ => (th as i32 - 1 - v, u),
            };
            let height = entry.heights.and_then(|heights| {
                heights[row].chars().nth(col).and_then(|digit| match digit {
                    '0' => Some(0),
                    '1' => Some(1),
                    '2' => Some(2),
                    _ => None,
                })
            });
            out.push((
                (candidate.origin.0 + u, candidate.origin.1 + v),
                kind,
                height,
            ));
        }
    }
    out
}

fn legend(ch: char) -> Option<TerrainKind> {
    Some(match ch {
        '.' => return None,
        'E' | '=' => TerrainKind::Road,
        'O' | ':' => TerrainKind::Town,
        'g' => TerrainKind::Grass,
        ',' => TerrainKind::Mud,
        '~' => TerrainKind::Shallow,
        '#' => TerrainKind::Deep,
        'T' => TerrainKind::Forest,
        'A' => TerrainKind::AncientForest,
        '^' => TerrainKind::Rock,
        'B' => TerrainKind::Bridge,
        'H' => TerrainKind::Building,
        'w' => TerrainKind::LowWall,
        'W' => TerrainKind::HighWall,
        's' => TerrainKind::Sand,
        '*' => TerrainKind::Snow,
        '%' => TerrainKind::Marsh,
        'L' => TerrainKind::Lava,
        'r' => TerrainKind::Ruin,
        'D' => TerrainKind::StoneHall,
        _ => return None,
    })
}

/// Paints the piece, palette-swapped for the biome, and returns
/// its entrance tiles.
fn paint_block(
    canvas: &mut Canvas,
    ask: &Ask,
    entry: &LandscapeBlock,
    candidate: &Candidate,
) -> Vec<(i32, i32)> {
    let mut entrances = Vec::new();
    for (tile, kind, height) in template_tiles(entry, candidate) {
        let kind = entry
            .palette
            .iter()
            .find(|(biome, from, _)| *biome == ask.biome && *from == kind)
            .map_or(kind, |(_, _, to)| *to);
        canvas.set(tile.0, tile.1, kind);
        if let Some(height) = height {
            canvas.set_height(tile.0, tile.1, height);
        }
        // Entrance tiles are the template's road tiles on its
        // boundary; interior road rows are the piece's own street.
        if kind == TerrainKind::Road
            && (tile.0 == candidate.origin.0
                || tile.1 == candidate.origin.1
                || tile.0 == candidate.origin.0 + candidate.size.0 as i32 - 1
                || tile.1 == candidate.origin.1 + candidate.size.1 as i32 - 1)
        {
            entrances.push(tile);
        }
    }
    entrances
}

/// Passable tiles the flood from deployment A cannot reach,
/// counting a sealed deployment or objective as sealed ground.
/// Zero on a clean field; a placement may not raise it.
fn sealed_tiles(canvas: &Canvas, anchors: &Anchors, rows: &TerrainTuning) -> usize {
    let (width, height) = (canvas.width, canvas.height);
    let passable = |x: usize, y: usize| !rows.row(canvas.tiles[y * width + x]).blocks_move;
    let mut seen = vec![false; width * height];
    let mut queue = VecDeque::new();
    let start = (anchors.deploy_a.0 as usize, anchors.deploy_a.1 as usize);
    if start.0 < width && start.1 < height && passable(start.0, start.1) {
        seen[start.1 * width + start.0] = true;
        queue.push_back(start);
    }
    while let Some((x, y)) = queue.pop_front() {
        for (nx, ny) in [
            (x.wrapping_sub(1), y),
            (x + 1, y),
            (x, y.wrapping_sub(1)),
            (x, y + 1),
        ] {
            if nx < width && ny < height && !seen[ny * width + nx] && passable(nx, ny) {
                seen[ny * width + nx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    let mut sealed = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .filter(|&(x, y)| passable(x, y) && !seen[y * width + x])
        .count();
    // A deployment or objective the flood cannot cover is sealed
    // ground in itself, however small the pocket.
    for at in [anchors.deploy_b, anchors.objective] {
        if at.0 < 0
            || at.1 < 0
            || at.0 as usize >= width
            || at.1 as usize >= height
            || !seen[at.1 as usize * width + at.0 as usize]
        {
            sealed += width * height;
        }
    }
    sealed
}

/// Joins each entrance to the road network — or to the objective
/// where no road was asked for — by the shortest passable path,
/// painted as road. A gate nobody can reach is scenery; this is
/// what makes it a place.
pub(super) fn connect_entrances(
    canvas: &mut Canvas,
    entrances: &[(i32, i32)],
    objective: (i32, i32),
    rows: &TerrainTuning,
) {
    let (width, height) = (canvas.width, canvas.height);
    let passable =
        |canvas: &Canvas, x: usize, y: usize| !rows.row(canvas.tiles[y * width + x]).blocks_move;
    for &entrance in entrances {
        if entrance.0 < 0 || entrance.1 < 0 {
            continue;
        }
        let start = (entrance.0 as usize, entrance.1 as usize);
        let mut parent: Vec<Option<(usize, usize)>> = vec![None; width * height];
        let mut seen = vec![false; width * height];
        let mut queue = VecDeque::from([start]);
        seen[start.1 * width + start.0] = true;
        let mut goal = None;
        while let Some((x, y)) = queue.pop_front() {
            let kind = canvas.tiles[y * width + x];
            if (x, y) != start
                && (matches!(kind, TerrainKind::Road | TerrainKind::Bridge)
                    || (x as i32, y as i32) == objective)
            {
                goal = Some((x, y));
                break;
            }
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < width && ny < height && !seen[ny * width + nx] && passable(canvas, nx, ny) {
                    seen[ny * width + nx] = true;
                    parent[ny * width + nx] = Some((x, y));
                    queue.push_back((nx, ny));
                }
            }
        }
        let mut at = goal;
        while let Some((x, y)) = at {
            if canvas.tiles[y * width + x] != TerrainKind::Bridge {
                canvas.set(x as i32, y as i32, TerrainKind::Road);
                canvas.set_height(x as i32, y as i32, 0);
            }
            at = parent[y * width + x];
        }
    }
}
