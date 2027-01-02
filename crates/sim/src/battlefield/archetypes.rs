//! The archetype table: named battlefield shapes as data, one row
//! per shape including one per locale. The generator treats every
//! row through the same painting and validity rules.

use std::sync::LazyLock;

use super::{BattlefieldSpec, Biome, Locale, RiverCourse, RiverSpec};

/// One named battlefield shape, as data: a spec with the seed left
/// to the caller. Archetypes carry no code of their own (invariant
/// 5) — a new one is a row here, and the generator treats every row
/// through the same painting and validity rules. The seven the M8
/// plan recommends ship; combinations are specs, not archetypes.
#[derive(Clone, Debug, PartialEq)]
pub struct BattlefieldArchetype {
    pub name: &'static str,
    pub spec: BattlefieldSpec,
}

impl BattlefieldArchetype {
    /// This archetype's spec at a seed.
    pub fn spec(&self, seed: u64) -> BattlefieldSpec {
        BattlefieldSpec {
            seed,
            ..self.spec.clone()
        }
    }

    /// This archetype sized for the armies that will fight on it:
    /// the same attributes, a field that fits them.
    pub fn spec_for(&self, seed: u64, army_total: usize, objective_radius: f32) -> BattlefieldSpec {
        BattlefieldSpec {
            seed,
            size: (0.0, 0.0),
            ..self.spec.clone()
        }
        .sized_for(army_total, objective_radius)
    }
}

/// The ground every archetype starts from; a row names only what
/// makes it itself. A function, not a constant: a spec carries
/// vectors now (its landscape-block asks), so the table is built
/// once at first use instead of at compile time.
fn plain() -> BattlefieldSpec {
    BattlefieldSpec {
        seed: 0,
        size: (80.0, 80.0),
        biome: Biome::Grassland,
        transition_biome: None,
        locale: None,
        river: None,
        mountain: 0.0,
        forest_density: 0.0,
        town: 0.0,
        road: false,
        walls: false,
        interior: false,
        landscape_blocks: Vec::new(),
        block_tags: Vec::new(),
        hand: None,
    }
}

const BRIDGE: Option<RiverSpec> = Some(RiverSpec {
    bridge: true,
    ford: false,
    width_metres: 6.0,
    bridges: 0,
    course: RiverCourse::Seed,
});
const FORD: Option<RiverSpec> = Some(RiverSpec {
    bridge: false,
    ford: true,
    width_metres: 8.0,
    bridges: 0,
    course: RiverCourse::Seed,
});

/// The archetype table, in picker order.
pub static ARCHETYPES: LazyLock<Vec<BattlefieldArchetype>> = LazyLock::new(|| {
    vec![
        BattlefieldArchetype {
            name: "river_bridge",
            spec: BattlefieldSpec {
                river: BRIDGE,
                forest_density: 0.12,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "river_ford",
            spec: BattlefieldSpec {
                river: FORD,
                forest_density: 0.15,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "forest",
            spec: BattlefieldSpec {
                biome: Biome::Forest,
                forest_density: 0.45,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "town",
            spec: BattlefieldSpec {
                biome: Biome::Town,
                forest_density: 0.05,
                town: 0.6,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "mountain_pass",
            spec: BattlefieldSpec {
                biome: Biome::Mountain,
                mountain: 0.8,
                forest_density: 0.15,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "cavern",
            spec: BattlefieldSpec {
                biome: Biome::Cavern,
                interior: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "walled_field",
            spec: BattlefieldSpec {
                forest_density: 0.12,
                road: true,
                walls: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "beach",
            spec: BattlefieldSpec {
                biome: Biome::Coast,
                locale: Some(Locale::Beach),
                forest_density: 0.08,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "cliff_race",
            spec: BattlefieldSpec {
                biome: Biome::Grassland,
                locale: Some(Locale::CliffRace),
                forest_density: 0.10,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "dwarf_city",
            spec: BattlefieldSpec {
                biome: Biome::Town,
                locale: Some(Locale::DwarfCity),
                town: 0.65,
                road: true,
                walls: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "elf_forest",
            spec: BattlefieldSpec {
                biome: Biome::Forest,
                locale: Some(Locale::ElfForest),
                forest_density: 0.50,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "marsh_crossing",
            spec: BattlefieldSpec {
                biome: Biome::Marshland,
                locale: Some(Locale::MarshCrossing),
                river: BRIDGE,
                forest_density: 0.15,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "snow_pass",
            spec: BattlefieldSpec {
                biome: Biome::Snowfield,
                locale: Some(Locale::SnowPass),
                mountain: 0.8,
                forest_density: 0.12,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "desert_ruins",
            spec: BattlefieldSpec {
                biome: Biome::Desert,
                locale: Some(Locale::DesertRuins),
                town: 0.5,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "volcanic_field",
            spec: BattlefieldSpec {
                biome: Biome::Volcanic,
                locale: Some(Locale::VolcanicField),
                mountain: 0.35,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "harbor_town",
            spec: BattlefieldSpec {
                biome: Biome::Coast,
                locale: Some(Locale::HarborTown),
                town: 0.6,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "canyon",
            spec: BattlefieldSpec {
                biome: Biome::Desert,
                locale: Some(Locale::Canyon),
                forest_density: 0.05,
                road: true,
                ..plain()
            },
        },
        BattlefieldArchetype {
            name: "demon_volcanic",
            spec: BattlefieldSpec {
                biome: Biome::Volcanic,
                locale: Some(Locale::DemonVolcanic),
                town: 0.55,
                walls: true,
                ..plain()
            },
        },
    ]
});

/// An archetype by name, for scenario tooling and the picker.
pub fn archetype(name: &str) -> Option<&'static BattlefieldArchetype> {
    ARCHETYPES.iter().find(|archetype| archetype.name == name)
}
