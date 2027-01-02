//! Locale recipes: a place asked for, as one row of generic
//! generator parameters. The shared painting code in `paint` and
//! `features` interprets every row the same way — layout, base and
//! floor kinds, feature kinds and densities, channels, elevation
//! from the layout — so a new locale is a row here, never a private
//! code path (invariant 5). Explicit spec fields raise these floors
//! exactly as biome floors work today.

use serde::{Deserialize, Serialize};

use super::blocks::BlockTag;
use super::{RiverCourse, RiverSpec};
use crate::terrain::TerrainKind;

/// The ground a battlefield is mostly made of. Identity only: which
/// kind fills the grid is the one row of data each biome carries, and
/// features (river, town, walls) paint over it. A new biome is a
/// variant plus its base kind — the rules never match on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Biome {
    #[default]
    Grassland,
    Forest,
    Town,
    Mountain,
    Cavern,
    Coast,
    Desert,
    Snowfield,
    Marshland,
    Volcanic,
}

impl Biome {
    pub const ALL: [Biome; 10] = [
        Biome::Grassland,
        Biome::Forest,
        Biome::Town,
        Biome::Mountain,
        Biome::Cavern,
        Biome::Coast,
        Biome::Desert,
        Biome::Snowfield,
        Biome::Marshland,
        Biome::Volcanic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Biome::Grassland => "grassland",
            Biome::Forest => "forest",
            Biome::Town => "town",
            Biome::Mountain => "mountain",
            Biome::Cavern => "cavern",
            Biome::Coast => "coast",
            Biome::Desert => "desert",
            Biome::Snowfield => "snowfield",
            Biome::Marshland => "marshland",
            Biome::Volcanic => "volcanic",
        }
    }

    /// The kind the generator fills the grid with before features.
    pub fn base_kind(self) -> TerrainKind {
        match self {
            Biome::Grassland | Biome::Forest | Biome::Mountain => TerrainKind::Grass,
            Biome::Town => TerrainKind::Town,
            Biome::Cavern => TerrainKind::CavernFloor,
            Biome::Coast | Biome::Desert => TerrainKind::Sand,
            Biome::Snowfield => TerrainKind::Snow,
            Biome::Marshland => TerrainKind::Marsh,
            // Rock is the identity; the generator treats a blocking
            // base as scatter over ash ground (see `paint::Ask`).
            Biome::Volcanic => TerrainKind::Rock,
        }
    }
}

/// The place a battlefield is asked to be: a beach, a dwarf city, a
/// canyon. Identity only — what a locale paints is its recipe row
/// in `locale`, interpreted by the shared generator, so a new place
/// is a variant plus a row, never private code (invariant 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Locale {
    Beach,
    CliffRace,
    DwarfCity,
    ElfForest,
    MarshCrossing,
    SnowPass,
    DesertRuins,
    VolcanicField,
    HarborTown,
    Canyon,
    DemonVolcanic,
}

impl Locale {
    pub const ALL: [Locale; 11] = [
        Locale::Beach,
        Locale::CliffRace,
        Locale::DwarfCity,
        Locale::ElfForest,
        Locale::MarshCrossing,
        Locale::SnowPass,
        Locale::DesertRuins,
        Locale::VolcanicField,
        Locale::HarborTown,
        Locale::Canyon,
        Locale::DemonVolcanic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Locale::Beach => "beach",
            Locale::CliffRace => "cliff_race",
            Locale::DwarfCity => "dwarf_city",
            Locale::ElfForest => "elf_forest",
            Locale::MarshCrossing => "marsh_crossing",
            Locale::SnowPass => "snow_pass",
            Locale::DesertRuins => "desert_ruins",
            Locale::VolcanicField => "volcanic_field",
            Locale::HarborTown => "harbor_town",
            Locale::Canyon => "canyon",
            Locale::DemonVolcanic => "demon_volcanic",
        }
    }

    pub fn from_name(name: &str) -> Option<Locale> {
        Locale::ALL.into_iter().find(|locale| locale.name() == name)
    }
}

/// How a field is arranged, chosen by the recipe: today's
/// centre-feature grammar, or a layout whose deployment and
/// objective follow the ground instead of west-east symmetry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Layout {
    /// West against east around a central feature.
    #[default]
    Centre,
    /// Water on one flank, beach, dunes; landings deploy at the
    /// shore, defenders inland.
    Coast,
    /// A high shelf behind a rock wall with narrow passes; both
    /// sides race up from the low ground.
    Ledge,
    /// Rock walls north and south, the fight on the floor between.
    Canyon,
}

/// One locale as data. Densities are floors: the spec's own numbers
/// only ever raise them.
pub(super) struct Recipe {
    pub(super) layout: Layout,
    /// The kind the grid fills with before features.
    pub(super) base: TerrainKind,
    /// Cleared ground: spawns, the objective, a pass floor.
    pub(super) floor: TerrainKind,
    /// The kind ground patches paint (mud unless the place says so).
    pub(super) patch: TerrainKind,
    /// Cover discs: kind and density floor.
    pub(super) cover: (TerrainKind, f32),
    pub(super) mountain: f32,
    /// Town density floor, its ground kind and its building kind.
    pub(super) town: f32,
    pub(super) town_ground: TerrainKind,
    pub(super) building: TerrainKind,
    pub(super) road: bool,
    pub(super) walls: bool,
    /// A river the place asks for when the spec names none.
    pub(super) river: Option<RiverSpec>,
    /// Scattered discs: kind and share of the field, painted before
    /// cover and town so stronger features stand over them.
    pub(super) scatter: &'static [(TerrainKind, f32)],
    /// Winding channels of a blocking kind (lava), each with gap
    /// rows a crossing can use: kind and channel count.
    pub(super) channels: Option<(TerrainKind, usize)>,
    /// Landscape-block tags this place may roll, and how often it
    /// rolls one at all — the rest of the time it is plain. A
    /// rolled piece may bring a combo partner.
    pub(super) block_tags: &'static [BlockTag],
    pub(super) block_chance: f32,
}

const BRIDGE: Option<RiverSpec> = Some(RiverSpec {
    bridge: true,
    ford: false,
    width_metres: 6.0,
    bridges: 0,
    course: RiverCourse::Seed,
});

/// The plain centre field every recipe starts from; a row names
/// only what makes its place itself.
const PLAIN: Recipe = Recipe {
    layout: Layout::Centre,
    base: TerrainKind::Grass,
    floor: TerrainKind::Grass,
    patch: TerrainKind::Mud,
    cover: (TerrainKind::Forest, 0.0),
    mountain: 0.0,
    town: 0.0,
    town_ground: TerrainKind::Town,
    building: TerrainKind::Building,
    road: false,
    walls: false,
    river: None,
    scatter: &[],
    channels: None,
    block_tags: &[],
    block_chance: 0.0,
};

/// The recipe table, one row per locale.
pub(super) fn recipe(locale: Locale) -> Recipe {
    match locale {
        Locale::Beach => Recipe {
            layout: Layout::Coast,
            base: TerrainKind::Sand,
            floor: TerrainKind::Sand,
            cover: (TerrainKind::Forest, 0.08),
            scatter: &[(TerrainKind::Rock, 0.02)],
            block_tags: &[BlockTag::Harbor],
            block_chance: 0.40,
            ..PLAIN
        },
        Locale::CliffRace => Recipe {
            layout: Layout::Ledge,
            cover: (TerrainKind::Forest, 0.10),
            scatter: &[(TerrainKind::Rock, 0.05)],
            block_tags: &[BlockTag::Mountain, BlockTag::Sacred],
            block_chance: 0.45,
            ..PLAIN
        },
        Locale::DwarfCity => Recipe {
            base: TerrainKind::Town,
            floor: TerrainKind::Town,
            patch: TerrainKind::Rock,
            town: 0.65,
            building: TerrainKind::StoneHall,
            road: true,
            walls: true,
            scatter: &[(TerrainKind::Rock, 0.08)],
            block_tags: &[BlockTag::Industry, BlockTag::Mountain],
            block_chance: 0.40,
            ..PLAIN
        },
        Locale::ElfForest => Recipe {
            cover: (TerrainKind::AncientForest, 0.50),
            block_tags: &[BlockTag::Forest, BlockTag::Sacred],
            block_chance: 0.45,
            scatter: &[(TerrainKind::Forest, 0.10)],
            ..PLAIN
        },
        Locale::MarshCrossing => Recipe {
            base: TerrainKind::Marsh,
            floor: TerrainKind::Marsh,
            cover: (TerrainKind::Forest, 0.15),
            road: true,
            river: BRIDGE,
            scatter: &[(TerrainKind::Shallow, 0.06)],
            block_tags: &[BlockTag::Marsh, BlockTag::River],
            block_chance: 0.50,
            ..PLAIN
        },
        Locale::SnowPass => Recipe {
            base: TerrainKind::Snow,
            floor: TerrainKind::Snow,
            cover: (TerrainKind::Forest, 0.12),
            mountain: 0.8,
            road: true,
            block_tags: &[BlockTag::Snow],
            block_chance: 0.50,
            ..PLAIN
        },
        Locale::DesertRuins => Recipe {
            base: TerrainKind::Sand,
            floor: TerrainKind::Sand,
            cover: (TerrainKind::Forest, 0.03),
            town: 0.5,
            town_ground: TerrainKind::Sand,
            building: TerrainKind::Ruin,
            road: true,
            block_tags: &[BlockTag::Desert, BlockTag::Ruin],
            block_chance: 0.50,
            scatter: &[(TerrainKind::Rock, 0.04)],
            ..PLAIN
        },
        Locale::VolcanicField => Recipe {
            // Ash ground: the volcanic biome's rock base is the
            // scatter and the ridge, not a floor nobody can stand on.
            base: TerrainKind::Mud,
            floor: TerrainKind::Mud,
            patch: TerrainKind::Rock,
            mountain: 0.35,
            scatter: &[(TerrainKind::Rock, 0.10), (TerrainKind::Ruin, 0.03)],
            channels: Some((TerrainKind::Lava, 1)),
            block_tags: &[BlockTag::Volcanic, BlockTag::Arcane],
            block_chance: 0.45,
            ..PLAIN
        },
        Locale::HarborTown => Recipe {
            layout: Layout::Coast,
            patch: TerrainKind::Sand,
            cover: (TerrainKind::Forest, 0.05),
            town: 0.6,
            block_tags: &[BlockTag::Harbor],
            block_chance: 0.55,
            ..PLAIN
        },
        Locale::Canyon => Recipe {
            layout: Layout::Canyon,
            base: TerrainKind::Sand,
            floor: TerrainKind::Sand,
            cover: (TerrainKind::Forest, 0.05),
            road: true,
            scatter: &[(TerrainKind::Rock, 0.04), (TerrainKind::Ruin, 0.03)],
            block_tags: &[BlockTag::Mountain, BlockTag::Ruin],
            block_chance: 0.40,
            ..PLAIN
        },
        Locale::DemonVolcanic => Recipe {
            base: TerrainKind::Mud,
            floor: TerrainKind::Mud,
            patch: TerrainKind::Rock,
            town: 0.55,
            building: TerrainKind::StoneHall,
            walls: true,
            scatter: &[(TerrainKind::Rock, 0.08), (TerrainKind::Ruin, 0.04)],
            channels: Some((TerrainKind::Lava, 2)),
            block_tags: &[BlockTag::Volcanic, BlockTag::Arcane],
            block_chance: 0.45,
            ..PLAIN
        },
    }
}
