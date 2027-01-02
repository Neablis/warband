//! What one roll asks for: biome and locale floors folded into the
//! numbers and kinds the painters read.

use super::super::blocks::BlockTag;
use super::super::locale::{Layout, recipe};
use super::super::{BattlefieldSpec, Biome, RiverSpec};
use crate::terrain::TerrainKind;
use crate::tuning::TerrainTuning;

/// What one roll asks for, with biome and locale implications
/// folded in: a forest biome is forested even at density 0, a cavern
/// biome is interior, a locale's recipe floors stand under the
/// spec's own numbers. The spec only ever raises these floors. With
/// no locale every field is what it was before locales, so old
/// fields paint byte-identically.
pub(in crate::battlefield) struct Ask {
    pub(in crate::battlefield) interior: bool,
    pub(in crate::battlefield) layout: Layout,
    /// The kind the grid fills with (before the interior override).
    pub(in crate::battlefield) base: TerrainKind,
    /// Cleared ground for spawns, the objective and a pass floor.
    pub(in crate::battlefield) floor: TerrainKind,
    pub(in crate::battlefield) patch: TerrainKind,
    pub(in crate::battlefield) cover_kind: TerrainKind,
    pub(in crate::battlefield) forest: f32,
    pub(in crate::battlefield) mountain: f32,
    pub(in crate::battlefield) town: f32,
    pub(in crate::battlefield) town_ground: TerrainKind,
    pub(in crate::battlefield) building: TerrainKind,
    pub(in crate::battlefield) road: bool,
    pub(in crate::battlefield) walls: bool,
    pub(in crate::battlefield) river: Option<RiverSpec>,
    pub(in crate::battlefield) scatter: &'static [(TerrainKind, f32)],
    pub(in crate::battlefield) channels: Option<(TerrainKind, usize)>,
    /// The neighbouring biome's ground, painted as a gradient
    /// from one flank: snow, sand, marsh, town ground or forest.
    /// A mountain or volcanic neighbour raises floors instead —
    /// its identity is a ridge and scatter, not a floor.
    pub(in crate::battlefield) transition: Option<TerrainKind>,
    /// The spec's biome, for block affinities and palettes.
    pub(in crate::battlefield) biome: Biome,
    /// The locale recipe's block request: tags it may roll and
    /// how often, the rest of the time plain.
    pub(in crate::battlefield) block_tags: &'static [BlockTag],
    pub(in crate::battlefield) block_chance: f32,
}

/// A blocking biome base (volcanic rock) cannot be stood on, so it
/// becomes scatter over ash ground instead of the fill.
const BLOCKING_BASE_SCATTER: &[(TerrainKind, f32)] =
    &[(TerrainKind::Rock, 0.15), (TerrainKind::Lava, 0.04)];

impl Ask {
    pub(in crate::battlefield) fn of(spec: &BattlefieldSpec, rows: &TerrainTuning) -> Ask {
        let interior = spec.interior || spec.biome == Biome::Cavern;
        let recipe = spec.locale.map(recipe);
        let mut base = recipe
            .as_ref()
            .map_or_else(|| spec.biome.base_kind(), |recipe| recipe.base);
        let mut scatter = recipe.as_ref().map_or(&[][..], |recipe| recipe.scatter);
        let mut mountain_floor: f32 = if spec.biome == Biome::Mountain {
            0.6
        } else {
            0.0
        };
        if rows.row(base).blocks_move && !interior {
            // Only a biome can ask this (recipes name a floor): the
            // blocking kind scatters over ash, with a ridge of it.
            scatter = BLOCKING_BASE_SCATTER;
            mountain_floor = mountain_floor.max(0.35);
            base = TerrainKind::Mud;
        }
        // A transition biome is the neighbour at the field's edge:
        // its ground fades in from one flank, and a forest,
        // mountain or town neighbour also raises that floor, so
        // the gradient has something to fade into.
        let transition = spec.transition_biome.and_then(|biome| match biome {
            Biome::Grassland | Biome::Cavern | Biome::Mountain | Biome::Volcanic => None,
            Biome::Forest => Some(TerrainKind::Forest),
            other => Some(other.base_kind()),
        });
        if spec.transition_biome == Some(Biome::Mountain) {
            mountain_floor = mountain_floor.max(0.7);
        }
        let floor = match &recipe {
            Some(recipe) => recipe.floor,
            None if interior => TerrainKind::CavernFloor,
            None => TerrainKind::Grass,
        };
        Ask {
            interior,
            layout: recipe.as_ref().map_or(Layout::Centre, |r| r.layout),
            base,
            floor,
            patch: recipe
                .as_ref()
                .map_or(TerrainKind::Mud, |recipe| recipe.patch),
            cover_kind: recipe
                .as_ref()
                .map_or(TerrainKind::Forest, |recipe| recipe.cover.0),
            forest: spec
                .forest_density
                .max(
                    if spec.biome == Biome::Forest || spec.transition_biome == Some(Biome::Forest) {
                        0.35
                    } else {
                        0.0
                    },
                )
                .max(recipe.as_ref().map_or(0.0, |recipe| recipe.cover.1)),
            mountain: spec
                .mountain
                .max(mountain_floor)
                .max(recipe.as_ref().map_or(0.0, |recipe| recipe.mountain)),
            town: spec
                .town
                .max(if spec.biome == Biome::Town {
                    0.55
                } else if spec.transition_biome == Some(Biome::Town) {
                    0.4
                } else {
                    0.0
                })
                .max(recipe.as_ref().map_or(0.0, |recipe| recipe.town)),
            town_ground: recipe
                .as_ref()
                .map_or(TerrainKind::Town, |recipe| recipe.town_ground),
            building: recipe
                .as_ref()
                .map_or(TerrainKind::Building, |recipe| recipe.building),
            road: spec.road || recipe.as_ref().is_some_and(|recipe| recipe.road),
            walls: spec.walls || recipe.as_ref().is_some_and(|recipe| recipe.walls),
            river: spec
                .river
                .or_else(|| recipe.as_ref().and_then(|recipe| recipe.river)),
            scatter,
            channels: recipe.as_ref().and_then(|recipe| recipe.channels),
            transition: if interior { None } else { transition },
            biome: spec.biome,
            block_tags: recipe.as_ref().map_or(&[][..], |recipe| recipe.block_tags),
            block_chance: recipe.as_ref().map_or(0.0, |recipe| recipe.block_chance),
        }
    }

    /// Ground a clearing paints: the locale's floor where one was
    /// asked for, else the town/interior/grass ground of old.
    pub(in crate::battlefield) fn clear_ground(&self) -> TerrainKind {
        if self.interior {
            TerrainKind::CavernFloor
        } else if self.floor != TerrainKind::Grass {
            self.floor
        } else if self.town > 0.03 {
            TerrainKind::Town
        } else {
            TerrainKind::Grass
        }
    }
}
