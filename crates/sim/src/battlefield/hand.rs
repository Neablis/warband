//! Hand-authored special locations: painted maps in the same spec
//! format, judged by the same validity as a generated roll.

use glam::Vec2;

use super::{
    BattlefieldSpec, DeployZone, GeneratedBattlefield, GenerationReport, HandMap, validity,
};
use crate::terrain::{Terrain, TerrainKind};
use crate::tuning::TerrainTuning;

/// A hand-authored field, judged by the same validity as a roll:
/// deployments west and east, objective the middle, nothing
/// sealed. A refused hand map is a named error for its author,
/// never a silent re-roll — the place is the point.
pub(super) fn generate_hand(
    hand: &HandMap,
    rows: &TerrainTuning,
) -> Result<GeneratedBattlefield, String> {
    let height = hand.rows.len();
    let width = hand.rows[0].chars().count();
    // Rows are written north first; the grid's y grows north, so
    // the first written row is the top.
    let mut tiles = Vec::with_capacity(width * height);
    for row in hand.rows.iter().rev() {
        for ch in row.chars() {
            tiles.push(kind_of(ch).unwrap_or_default());
        }
    }
    let terrain = Terrain::from_tiles(
        rows.tile_metres,
        width,
        height,
        tiles,
        vec![0; width * height],
    )?;
    let (lo, hi) = terrain.bounds();
    let mid_y = (lo.y + hi.y) / 2.0;
    let deploy_a = DeployZone {
        center: Vec2::new(lo.x + (hi.x - lo.x) * 0.16, mid_y),
        radius: ((hi.x - lo.x) * 0.14).min(5.0),
    };
    let deploy_b = DeployZone {
        center: Vec2::new(lo.x + (hi.x - lo.x) * 0.84, mid_y),
        radius: ((hi.x - lo.x) * 0.14).min(5.0),
    };
    let objective = (lo + hi) / 2.0;
    let spec = BattlefieldSpec {
        hand: Some(hand.clone()),
        ..BattlefieldSpec::default()
    };
    let refused = validity::rejections(&spec, &terrain, deploy_a, deploy_b, objective, rows);
    if !refused.is_empty() {
        let reasons: Vec<&str> = refused.iter().map(|reason| reason.name()).collect();
        return Err(format!(
            "battlefield: hand map refused: {}",
            reasons.join(", ")
        ));
    }
    Ok(GeneratedBattlefield {
        terrain,
        deploy_a,
        deploy_b,
        objective,
        river_course: None,
        placed_blocks: Vec::new(),
        report: GenerationReport::default(),
    })
}

/// Hand-authored special locations, as specs in the same format a
/// scenario file writes. Ordinary fields generate; these are the
/// places a campaign remembers. A new special is a painted map
/// here, judged by the same validity as any roll.
pub const SPECIALS: &[(&str, &[&str])] = &[
    (
        "old_bridge_town",
        &[
            "TTTT..........##......TTTT....",
            "TT....,.......##...T..::::HH..",
            "......,....T..##....::HH::....",
            "...........T..##....::::......",
            "..........T...##..w..::::::...",
            "..........====BB=====::::.....",
            ".......,......##...T....::....",
            "..............##......w:......",
            ".T............##..T......T....",
            "....,....T....##.......,....T.",
            "......===.....##....===.......",
            "..T...........##......T....TT.",
        ],
    ),
    (
        "dwarf_gate",
        &[
            "^^^^:::::::::DWWD:::::::::^^^^",
            "^^^^:::::::::DWWD:::::::::^^^^",
            "::::::::DDD:::WW::::DDD:::::::",
            "::::::::DDD:::WW::::DDD:::::::",
            "::::::::::::::WW::::::::::::::",
            "==============================",
            "==============================",
            "::::::::::::::WW::::::::::::::",
            "::::::::DDD:::WW::::DDD:::::::",
            "::::::::DDD:::WW::::DDD:::::::",
            "^^^^:::::::::DWWD:::::::::^^^^",
            "^^^^:::::::::DWWD:::::::::^^^^",
        ],
    ),
    (
        "elf_grove",
        &[
            "AAAA..AA...AAA.......AA..AAAA.",
            "AAAA.......AAA...........AAAA.",
            "AAAA..AA...AAA.......AA..AAAA.",
            "..............TT..............",
            "........TT..........TT........",
            "..............A.A.............",
            "==============================",
            "..............................",
            "........TT..........TT........",
            "..............TT..............",
            "AAAA..AA...AAA.......AA..AAAA.",
            "AAAA.......AAA...........AAAA.",
        ],
    ),
    (
        "beach_landing",
        &[
            "##~ssssss.....................",
            "##~ssssss...TT........HHHT....",
            "##~ssssss...TT........HHHT....",
            "##~ssssss.....................",
            "##~ssssss...........::::::::..",
            "##~ssssss.,.........::::::::..",
            "##~=================::::::::..",
            "##~ssssss...........::::::::..",
            "##~ssssss.....,...............",
            "##~ssssss...TT........HHHT....",
            "##~ssssss...TT........HHHT....",
            "##~ssssss.....................",
        ],
    ),
    (
        "demon_gate",
        &[
            ".......L.............L........",
            "...^^..L....DDDDDD...L...^^...",
            "...^^.....r.DDDDDD.......^^...",
            ".......L....DDDDDD...L........",
            "....r..L.......r.....L........",
            "==============================",
            "==============================",
            ".......L......r......L..r.....",
            ".......L....DDDDDD...L........",
            "...^^.......DDDDDDr......^^...",
            "...^^..L....DDDDDD...L...^^...",
            ".......L.............L........",
        ],
    ),
];

/// A special location's spec by name.
pub fn special(name: &str) -> Option<BattlefieldSpec> {
    SPECIALS
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, rows)| BattlefieldSpec {
            hand: Some(HandMap {
                rows: rows.iter().map(|row| (*row).to_owned()).collect(),
            }),
            ..BattlefieldSpec::default()
        })
}

pub(super) fn kind_of(ch: char) -> Option<TerrainKind> {
    Some(match ch {
        '.' => TerrainKind::Grass,
        ',' => TerrainKind::Mud,
        '~' => TerrainKind::Shallow,
        '#' => TerrainKind::Deep,
        'T' => TerrainKind::Forest,
        '^' => TerrainKind::Rock,
        '=' => TerrainKind::Road,
        'B' => TerrainKind::Bridge,
        ':' => TerrainKind::Town,
        'H' => TerrainKind::Building,
        'w' => TerrainKind::LowWall,
        'W' => TerrainKind::HighWall,
        'c' => TerrainKind::CavernFloor,
        'C' => TerrainKind::CavernWall,
        's' => TerrainKind::Sand,
        '*' => TerrainKind::Snow,
        '%' => TerrainKind::Marsh,
        'L' => TerrainKind::Lava,
        'r' => TerrainKind::Ruin,
        'A' => TerrainKind::AncientForest,
        'D' => TerrainKind::StoneHall,
        _ => return None,
    })
}
