//! Terrain kind identity: the names every other part keys on.
//! What a kind does is its tuning row; this is only which kinds
//! there are.

use serde::{Deserialize, Serialize};

/// One kind of ground. Identity only: the numbers live in its
/// `TerrainKindRow`, and rules read the row, never the variant. A new
/// biome or obstacle is a variant here plus a row there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerrainKind {
    #[default]
    Grass,
    Mud,
    /// Shallow water: a ford.
    Shallow,
    /// Deep water.
    Deep,
    Forest,
    /// Rock and mountain ground.
    Rock,
    Road,
    Bridge,
    /// Town ground between buildings.
    Town,
    Building,
    LowWall,
    HighWall,
    CavernFloor,
    CavernWall,
    Sand,
    Snow,
    /// Wet ground with reeds: slow, some cover.
    Marsh,
    /// Molten rock: blocks movement, no damage rule.
    Lava,
    /// Broken walls a soldier can fight through: passable cover.
    Ruin,
    /// Old-growth forest: the forest row, another place.
    AncientForest,
    /// A dwarf hall: the building row, another place.
    StoneHall,
}

impl TerrainKind {
    /// Every kind, in tuning-file order.
    pub const ALL: [TerrainKind; 21] = [
        TerrainKind::Grass,
        TerrainKind::Mud,
        TerrainKind::Shallow,
        TerrainKind::Deep,
        TerrainKind::Forest,
        TerrainKind::Rock,
        TerrainKind::Road,
        TerrainKind::Bridge,
        TerrainKind::Town,
        TerrainKind::Building,
        TerrainKind::LowWall,
        TerrainKind::HighWall,
        TerrainKind::CavernFloor,
        TerrainKind::CavernWall,
        TerrainKind::Sand,
        TerrainKind::Snow,
        TerrainKind::Marsh,
        TerrainKind::Lava,
        TerrainKind::Ruin,
        TerrainKind::AncientForest,
        TerrainKind::StoneHall,
    ];

    /// As written in tuning names, scenario tooling and the view.
    pub fn name(self) -> &'static str {
        match self {
            TerrainKind::Grass => "grass",
            TerrainKind::Mud => "mud",
            TerrainKind::Shallow => "shallow",
            TerrainKind::Deep => "deep",
            TerrainKind::Forest => "forest",
            TerrainKind::Rock => "rock",
            TerrainKind::Road => "road",
            TerrainKind::Bridge => "bridge",
            TerrainKind::Town => "town",
            TerrainKind::Building => "building",
            TerrainKind::LowWall => "low_wall",
            TerrainKind::HighWall => "high_wall",
            TerrainKind::CavernFloor => "cavern_floor",
            TerrainKind::CavernWall => "cavern_wall",
            TerrainKind::Sand => "sand",
            TerrainKind::Snow => "snow",
            TerrainKind::Marsh => "marsh",
            TerrainKind::Lava => "lava",
            TerrainKind::Ruin => "ruin",
            TerrainKind::AncientForest => "ancient_forest",
            TerrainKind::StoneHall => "stone_hall",
        }
    }

    pub fn from_name(name: &str) -> Option<TerrainKind> {
        TerrainKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}
