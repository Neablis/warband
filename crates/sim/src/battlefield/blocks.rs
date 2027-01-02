//! The landscape-block catalogue: hand-built pieces dropped into
//! procedural fields, the way a hand map's rooms would be if they
//! could travel. A block is data — template rows in the hand-map
//! legend (`.` transparent, `E` an entrance, `O` a marked place,
//! `g` cleared grass), tags, the fit zones it belongs in, biome
//! affinities and palette swaps, a landmark or supporting role,
//! the partners it composes with, and the spacing it keeps.
//! Placement (`paint::blocks`) scores ground against the fit
//! zones and turns the piece — rotation and mirror — to the
//! field it lands in. Night is metadata only for now: a tag and
//! a note for the lighting milestone, no rules.

use serde::{Deserialize, Serialize};

use super::Biome;
use crate::terrain::TerrainKind;

/// What a block is, for picking by kind instead of by name: a
/// spec asks for tags and the seed picks matching pieces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockTag {
    Forest,
    Village,
    Fortified,
    Arcane,
    Farm,
    Ruin,
    River,
    Harbor,
    Marsh,
    Desert,
    Snow,
    Volcanic,
    Mountain,
    Sacred,
    Industry,
    Memorial,
    /// Lit or storied after dark — metadata for the lighting
    /// milestone, carrying a note on the block, no rules yet.
    Night,
}

impl BlockTag {
    pub const ALL: [BlockTag; 17] = [
        BlockTag::Forest,
        BlockTag::Village,
        BlockTag::Fortified,
        BlockTag::Arcane,
        BlockTag::Farm,
        BlockTag::Ruin,
        BlockTag::River,
        BlockTag::Harbor,
        BlockTag::Marsh,
        BlockTag::Desert,
        BlockTag::Snow,
        BlockTag::Volcanic,
        BlockTag::Mountain,
        BlockTag::Sacred,
        BlockTag::Industry,
        BlockTag::Memorial,
        BlockTag::Night,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BlockTag::Forest => "forest",
            BlockTag::Village => "village",
            BlockTag::Fortified => "fortified",
            BlockTag::Arcane => "arcane",
            BlockTag::Farm => "farm",
            BlockTag::Ruin => "ruin",
            BlockTag::River => "river",
            BlockTag::Harbor => "harbor",
            BlockTag::Marsh => "marsh",
            BlockTag::Desert => "desert",
            BlockTag::Snow => "snow",
            BlockTag::Volcanic => "volcanic",
            BlockTag::Mountain => "mountain",
            BlockTag::Sacred => "sacred",
            BlockTag::Industry => "industry",
            BlockTag::Memorial => "memorial",
            BlockTag::Night => "night",
        }
    }
}

/// The ground a block belongs in. Placement scores candidate
/// ground against these; a block with several fits takes the
/// best of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FitZone {
    ForestEdge,
    ForestClearing,
    Roadside,
    Riverbank,
    TownEdge,
    MountainFoot,
    FieldEdge,
    FieldCentre,
    Shore,
    Marsh,
    OpenField,
}

impl FitZone {
    pub fn name(self) -> &'static str {
        match self {
            FitZone::ForestEdge => "forest_edge",
            FitZone::ForestClearing => "forest_clearing",
            FitZone::Roadside => "roadside",
            FitZone::Riverbank => "riverbank",
            FitZone::TownEdge => "town_edge",
            FitZone::MountainFoot => "mountain_foot",
            FitZone::FieldEdge => "field_edge",
            FitZone::FieldCentre => "field_centre",
            FitZone::Shore => "shore",
            FitZone::Marsh => "marsh",
            FitZone::OpenField => "open_field",
        }
    }
}

/// Whether a block anchors a field or supports one that does.
/// Procedural picks favour a landmark first, then its partners.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BlockRole {
    Landmark,
    Supporting,
}

/// One catalogue piece. Rows are written north first, as hand
/// maps are; heights, where present, are parallel rows of
/// `0`/`1`/`2` with `.` keeping the ground's own height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandscapeBlock {
    pub name: &'static str,
    pub rows: &'static [&'static str],
    pub heights: Option<&'static [&'static str]>,
    pub tags: &'static [BlockTag],
    pub fit: &'static [FitZone],
    /// Biomes the piece belongs in; empty is anywhere. A mismatch
    /// is a scoring penalty, not a refusal — an author may drop a
    /// lighthouse in a desert and get their lighthouse.
    pub biomes: &'static [Biome],
    /// Palette variants: in this biome, paint the second kind
    /// where the template says the first.
    pub palette: &'static [(Biome, TerrainKind, TerrainKind)],
    pub role: BlockRole,
    /// Partners this piece composes with, by name.
    pub combos: &'static [&'static str],
    /// Clear tiles to keep from another block's footprint.
    pub spacing: f32,
    /// The night note, where the piece is tagged `Night`:
    /// what lights it, for the lighting milestone.
    pub night: &'static str,
}

impl LandscapeBlock {
    /// Template size in tiles: across, then deep, unrotated.
    pub fn size(&self) -> (usize, usize) {
        (
            self.rows.first().map_or(0, |row| row.chars().count()),
            self.rows.len(),
        )
    }
}

/// A composed set: pieces that arrive together when the seed
/// rolls a combination instead of a single block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockSet {
    pub name: &'static str,
    pub blocks: &'static [&'static str],
}

mod catalogue;

pub use catalogue::BLOCKS;

/// Composed sets the seed can roll as one arrival.
pub const BLOCK_SETS: &[BlockSet] = &[
    BlockSet {
        name: "walled_town_and_tower",
        blocks: &["walled_village_gate", "wizard_tower"],
    },
    BlockSet {
        name: "lumber_camp_and_kilns",
        blocks: &["lumberjack_camp", "charcoal_burners"],
    },
    BlockSet {
        name: "harbor_and_light",
        blocks: &["harbor_quay", "lighthouse_rock", "fishing_hamlet"],
    },
    BlockSet {
        name: "oasis_and_caravanserai",
        blocks: &["desert_oasis", "caravanserai"],
    },
    BlockSet {
        name: "trappers_and_shrine",
        blocks: &["snow_trappers_camp", "ice_shrine"],
    },
    BlockSet {
        name: "mill_and_tollhouse",
        blocks: &["watermill", "bridge_tollhouse"],
    },
    BlockSet {
        name: "quarry_and_mine",
        blocks: &["quarry", "mine_headframe"],
    },
    BlockSet {
        name: "castle_and_memorial",
        blocks: &["castle_courtyard", "battlefield_memorial"],
    },
    BlockSet {
        name: "farm_and_vineyard",
        blocks: &["farmstead", "vineyard_terraces"],
    },
];

/// One catalogue piece by name.
pub fn block(name: &str) -> Option<&'static LandscapeBlock> {
    BLOCKS.iter().find(|entry| entry.name == name)
}
