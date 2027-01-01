//! Battlefield generation from attributes (M8 part 3, on part 1's
//! contracts). A `BattlefieldSpec` is the shape a future overworld
//! tile will one day supply (M11); M8 hand-authors specs in scenario
//! files and picks from the archetype table below. `generate` paints
//! the asked features — river with bridge or ford, mountain ridge
//! with a pass, forest, town, walls with gaps, cavern chambers with
//! mouths, a winding road from edge to feature to edge — then judges
//! the roll: deployments and objective reachable, crossings present
//! and wide enough, spawn ground legal, road connected, nothing
//! sealed. A refused roll is re-rolled with the next seed, bounded,
//! and the report counts the re-rolls and their reasons, so the
//! validity rate is measurable (M8 exit gate). Deterministic from
//! seed and spec; nothing reads a clock or iterates in an order that
//! can vary (invariant 4).

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::terrain::{Terrain, TerrainKind};
use crate::tuning::TerrainTuning;

mod features;
mod hand;

pub use hand::{SPECIALS, special};
mod finish;
mod paint;
mod validity;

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
}

impl Biome {
    pub const ALL: [Biome; 5] = [
        Biome::Grassland,
        Biome::Forest,
        Biome::Town,
        Biome::Mountain,
        Biome::Cavern,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Biome::Grassland => "grassland",
            Biome::Forest => "forest",
            Biome::Town => "town",
            Biome::Mountain => "mountain",
            Biome::Cavern => "cavern",
        }
    }

    /// The kind the generator fills the grid with before features.
    pub fn base_kind(self) -> TerrainKind {
        match self {
            Biome::Grassland | Biome::Forest | Biome::Mountain => TerrainKind::Grass,
            Biome::Town => TerrainKind::Town,
            Biome::Cavern => TerrainKind::CavernFloor,
        }
    }
}

/// A river across the field, and how it may be crossed. At least one
/// crossing is the generator's validity bar, not the spec's: a spec
/// with neither asks for an uncrossable river and `generate` refuses
/// it by name (`no_crossing`) after its bounded re-rolls.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiverSpec {
    #[serde(default = "yes")]
    pub bridge: bool,
    #[serde(default)]
    pub ford: bool,
    /// Metres of deep water across, banks excluded.
    #[serde(default = "default_river_width")]
    pub width_metres: f32,
}

impl Default for RiverSpec {
    fn default() -> Self {
        RiverSpec {
            bridge: true,
            ford: false,
            width_metres: default_river_width(),
        }
    }
}

fn yes() -> bool {
    true
}

fn default_river_width() -> f32 {
    6.0
}

fn default_size() -> (f32, f32) {
    (80.0, 80.0)
}

/// A hand-authored map in the same spec format: rows of legend
/// characters, north row first. Special locations are painted
/// once and fought on as-is; the full game generates its ordinary
/// fields from attributes and keeps hand work for places that
/// should feel authored. Legend: `.` grass, `,` mud, `~` shallow,
/// `#` deep water, `T` forest, `^` rock, `=` road, `B` bridge,
/// `:` town ground, `H` building, `w` low wall, `W` high wall,
/// `c` cavern floor, `C` cavern wall. Deployments are the west
/// and east centres, the objective the middle, and the same
/// validity checks judge it as a generated roll.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandMap {
    pub rows: Vec<String>,
}

/// What a battlefield is asked to be. Every field has a default, so a
/// scenario file writes only what it asks for:
/// `battlefield: Some((seed: 7, river: Some((bridge: true))))`.
/// Densities and prominences are shares, 0 to 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattlefieldSpec {
    /// Generation seed. Same seed and spec, same battlefield. The
    /// fight's own seed is separate and unchanged.
    #[serde(default)]
    pub seed: u64,
    /// Metres across, then deep. The grid is centred on the origin.
    #[serde(default = "default_size")]
    pub size: (f32, f32),
    #[serde(default)]
    pub biome: Biome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub river: Option<RiverSpec>,
    /// Mountain ridge prominence: 0 none, 1 a pass through rock.
    #[serde(default)]
    pub mountain: f32,
    /// Share of the field under forest cover.
    #[serde(default)]
    pub forest_density: f32,
    /// Town density: 0 none, 1 streets and buildings throughout.
    #[serde(default)]
    pub town: f32,
    /// A cohesive road: enters at an edge, winds through the
    /// crossing, town or objective, and exits or ends at a feature.
    #[serde(default)]
    pub road: bool,
    /// Wall lines with deliberate gaps or gates, never sealed.
    #[serde(default)]
    pub walls: bool,
    /// Inside terrain: cavern chambers joined by mouths. A biome,
    /// not a mode — the same movement and cover rules apply.
    #[serde(default)]
    pub interior: bool,
    /// A hand-authored special location, painted tile by tile.
    /// Where present it is the field; the attribute fields above
    /// are ignored and size comes from the rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<HandMap>,
}

impl Default for BattlefieldSpec {
    fn default() -> Self {
        BattlefieldSpec {
            seed: 0,
            size: default_size(),
            biome: Biome::default(),
            river: None,
            mountain: 0.0,
            forest_density: 0.0,
            town: 0.0,
            road: false,
            walls: false,
            interior: false,
            hand: None,
        }
    }
}

impl BattlefieldSpec {
    /// Refuses numbers no battlefield can be made from, by name.
    /// Whether a sane spec can generate a *valid* field (reachable
    /// zones, crossings, unsealed walls) is `generate`'s check,
    /// reported through `GenerationReport`, not refused here.
    pub fn validate(&self) -> Result<(), String> {
        if let Some(hand) = &self.hand {
            let width = hand.rows.first().map_or(0, |row| row.chars().count());
            if hand.rows.len() < 10 || width < 10 {
                return Err("battlefield: a hand map needs at least 10x10 tiles".to_owned());
            }
            for (y, row) in hand.rows.iter().enumerate() {
                if row.chars().count() != width {
                    return Err(format!(
                        "battlefield: hand row {y} is {} tiles, the first row is {width}",
                        row.chars().count()
                    ));
                }
                for ch in row.chars() {
                    if hand::kind_of(ch).is_none() {
                        return Err(format!("battlefield: hand legend has no '{ch}'"));
                    }
                }
            }
            return Ok(());
        }
        // Size (0, 0) is dynamic: sized from the armies and the
        // objective at generation (see `sized_for`).
        if self.size != (0.0, 0.0) {
            for (name, value) in [("size.0", self.size.0), ("size.1", self.size.1)] {
                if !(10.0..=400.0).contains(&value) {
                    return Err(format!(
                        "battlefield: {name} is {value}, but must be from 10 to 400, or (0, 0) for dynamic"
                    ));
                }
            }
        }
        for (name, value, min, max) in [
            ("mountain", self.mountain, 0.0, 1.0),
            ("forest_density", self.forest_density, 0.0, 1.0),
            ("town", self.town, 0.0, 1.0),
        ] {
            // NaN is inside no range, so this refuses it too.
            if !(min..=max).contains(&value) {
                return Err(format!(
                    "battlefield: {name} is {value}, but must be from {min} to {max}"
                ));
            }
        }
        if let Some(river) = &self.river
            && !(1.0..=40.0).contains(&river.width_metres)
        {
            return Err(format!(
                "battlefield: river.width_metres is {}, but must be from 1 to 40",
                river.width_metres
            ));
        }
        Ok(())
    }

    /// The size a dynamic spec takes for `army_total` soldiers
    /// and an objective of `objective_radius`: room to deploy,
    /// manoeuvre and rout, growing with the square root of the
    /// army so 500 do not need five times a skirmish's field.
    /// A duel stays intimate, a company battle breathes, a host
    /// gets a plain. Explicit sizes are returned unchanged.
    pub fn sized_for(&self, army_total: usize, objective_radius: f32) -> BattlefieldSpec {
        if self.size != (0.0, 0.0) || self.hand.is_some() {
            return self.clone();
        }
        let across =
            (52.0 + 4.6 * (army_total as f32).sqrt() + objective_radius * 2.0).clamp(56.0, 176.0);
        BattlefieldSpec {
            size: (across, (across * 0.78).clamp(48.0, 144.0)),
            ..self.clone()
        }
    }

    /// Tiles across and deep at the tuning's tile size, rounded up so
    /// the grid covers the asked size.
    pub fn tile_dims(&self, rows: &TerrainTuning) -> (usize, usize) {
        let across = (self.size.0 / rows.tile_metres).ceil();
        let deep = (self.size.1 / rows.tile_metres).ceil();
        // Validated sizes and tile sizes keep both small and positive;
        // the clamps keep an unvalidated spec from asking for nothing.
        (
            (across as usize).clamp(1, 1000),
            (deep as usize).clamp(1, 1000),
        )
    }
}

/// Where one side may deploy: a centre and a radius, in metres. The
/// generator guarantees legal, reachable ground inside it; placing
/// squads in it is the scenario's and part 7's work.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeployZone {
    pub center: Vec2,
    pub radius: f32,
}

/// Why a generated roll was rejected. Countable, so the validity rate
/// and its reasons are measurable (M8 exit gate).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RejectionReason {
    /// A deployment zone cannot reach the objective or the other side.
    SealedDeployment,
    /// The objective cannot be reached.
    SealedObjective,
    /// A river with no usable bridge or ford.
    NoCrossing,
    /// A crossing narrower than the generator's minimum width.
    CrossingTooNarrow,
    /// Deployment ground in water, buildings or other blocking kinds.
    SpawnBlocked,
    /// The road does not connect edge to crossing, town or objective.
    RoadDisconnected,
    /// Walls or buildings seal a zone or a street.
    WallSealed,
    /// A cavern mouth too narrow, or chambers unjoined.
    MouthTooNarrow,
}

impl RejectionReason {
    pub const ALL: [RejectionReason; 8] = [
        RejectionReason::SealedDeployment,
        RejectionReason::SealedObjective,
        RejectionReason::NoCrossing,
        RejectionReason::CrossingTooNarrow,
        RejectionReason::SpawnBlocked,
        RejectionReason::RoadDisconnected,
        RejectionReason::WallSealed,
        RejectionReason::MouthTooNarrow,
    ];

    pub fn name(self) -> &'static str {
        match self {
            RejectionReason::SealedDeployment => "sealed_deployment",
            RejectionReason::SealedObjective => "sealed_objective",
            RejectionReason::NoCrossing => "no_crossing",
            RejectionReason::CrossingTooNarrow => "crossing_too_narrow",
            RejectionReason::SpawnBlocked => "spawn_blocked",
            RejectionReason::RoadDisconnected => "road_disconnected",
            RejectionReason::WallSealed => "wall_sealed",
            RejectionReason::MouthTooNarrow => "mouth_too_narrow",
        }
    }
}

/// What generation cost: re-rolls taken and why rolls were refused,
/// one entry per reason per refused roll, in roll order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct GenerationReport {
    pub rerolls: u32,
    pub rejections: Vec<RejectionReason>,
}

/// A generated battlefield: the grid the sim and the view share, both
/// deployment zones, the objective place, and the report.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedBattlefield {
    pub terrain: Terrain,
    pub deploy_a: DeployZone,
    pub deploy_b: DeployZone,
    pub objective: Vec2,
    pub report: GenerationReport,
}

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
/// makes it itself.
const PLAIN: BattlefieldSpec = BattlefieldSpec {
    seed: 0,
    size: (80.0, 80.0),
    biome: Biome::Grassland,
    river: None,
    mountain: 0.0,
    forest_density: 0.0,
    town: 0.0,
    road: false,
    walls: false,
    interior: false,
    hand: None,
};

const BRIDGE: Option<RiverSpec> = Some(RiverSpec {
    bridge: true,
    ford: false,
    width_metres: 6.0,
});
const FORD: Option<RiverSpec> = Some(RiverSpec {
    bridge: false,
    ford: true,
    width_metres: 8.0,
});

/// The archetype table, in picker order.
pub const ARCHETYPES: [BattlefieldArchetype; 7] = [
    BattlefieldArchetype {
        name: "river_bridge",
        spec: BattlefieldSpec {
            river: BRIDGE,
            forest_density: 0.12,
            road: true,
            ..PLAIN
        },
    },
    BattlefieldArchetype {
        name: "river_ford",
        spec: BattlefieldSpec {
            river: FORD,
            forest_density: 0.15,
            ..PLAIN
        },
    },
    BattlefieldArchetype {
        name: "forest",
        spec: BattlefieldSpec {
            biome: Biome::Forest,
            forest_density: 0.45,
            road: true,
            ..PLAIN
        },
    },
    BattlefieldArchetype {
        name: "town",
        spec: BattlefieldSpec {
            biome: Biome::Town,
            forest_density: 0.05,
            town: 0.6,
            road: true,
            ..PLAIN
        },
    },
    BattlefieldArchetype {
        name: "mountain_pass",
        spec: BattlefieldSpec {
            biome: Biome::Mountain,
            mountain: 0.8,
            forest_density: 0.15,
            road: true,
            ..PLAIN
        },
    },
    BattlefieldArchetype {
        name: "cavern",
        spec: BattlefieldSpec {
            biome: Biome::Cavern,
            interior: true,
            ..PLAIN
        },
    },
    BattlefieldArchetype {
        name: "walled_field",
        spec: BattlefieldSpec {
            forest_density: 0.12,
            road: true,
            walls: true,
            ..PLAIN
        },
    },
];

/// An archetype by name, for scenario tooling and the picker.
pub fn archetype(name: &str) -> Option<&'static BattlefieldArchetype> {
    ARCHETYPES.iter().find(|archetype| archetype.name == name)
}

/// Rolls a spec may take before `generate` names it unmakeable.
/// Construction makes refusal rare; the bound is what turns a bad
/// spec into an error instead of a hang.
const MAX_ROLLS: u32 = 24;

/// Makes the battlefield a spec asks for. Deterministic from seed and
/// spec: the first roll is the seed itself, each re-roll the next
/// seed in a fixed stride, and the report says what the refusals
/// cost. A spec no roll can satisfy — an uncrossable river, a field
/// too small for its features — is a named error, not a hang.
pub fn generate(
    spec: &BattlefieldSpec,
    rows: &TerrainTuning,
) -> Result<GeneratedBattlefield, String> {
    spec.validate()?;
    if let Some(hand) = &spec.hand {
        return hand::generate_hand(hand, rows);
    }
    // An unresolved dynamic spec generates at the company size;
    // callers who know the armies resolve it with `sized_for`.
    let resolved;
    let spec = if spec.size == (0.0, 0.0) {
        resolved = spec.sized_for(72, 6.0);
        &resolved
    } else {
        spec
    };
    let (width, height) = spec.tile_dims(rows);
    if width < 10 || height < 10 {
        return Err(format!(
            "battlefield: a {width}x{height} tile grid is too small to deploy on; \
             ask for a larger size or smaller tiles"
        ));
    }
    let mut rejections = Vec::new();
    for roll in 0..MAX_ROLLS {
        let seed = spec
            .seed
            .wrapping_add(u64::from(roll).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let painted = paint::paint(spec, rows, seed);
        let refused = validity::rejections(
            spec,
            &painted.terrain,
            painted.deploy_a,
            painted.deploy_b,
            painted.objective,
            rows,
        );
        if refused.is_empty() {
            return Ok(GeneratedBattlefield {
                terrain: painted.terrain,
                deploy_a: painted.deploy_a,
                deploy_b: painted.deploy_b,
                objective: painted.objective,
                report: GenerationReport {
                    rerolls: roll,
                    rejections,
                },
            });
        }
        rejections.extend(refused);
    }
    let reasons: Vec<String> = RejectionReason::ALL
        .iter()
        .filter_map(|reason| {
            let count = rejections.iter().filter(|r| *r == reason).count();
            (count > 0).then(|| format!("{} x{count}", reason.name()))
        })
        .collect();
    Err(format!(
        "battlefield: no valid field in {MAX_ROLLS} rolls for seed {}: {}",
        spec.seed,
        reasons.join(", ")
    ))
}

/// The terrain a scenario's spec makes, if it has one. A spec that
/// cannot generate gives `None` — flat — rather than failing a
/// constructor that cannot error; files are refused at load by
/// `ScenarioFile::validate` for numbers, and a spec whose features
/// cannot make a valid field is `generate`'s named error for
/// callers that can report it.
/// The terrain a scenario fights on, sized for its armies and
/// objective where the spec asks dynamic.
pub fn terrain_for_scenario(
    scenario: &crate::scenario::Scenario,
    rows: &TerrainTuning,
) -> Option<Terrain> {
    terrain_of(
        scenario.battlefield.as_ref(),
        rows,
        scenario.spawns.len(),
        match scenario.objective {
            crate::scenario::Objective::HoldGround { radius, .. } => radius,
            crate::scenario::Objective::None => 0.0,
        },
    )
}

pub fn terrain_of(
    spec: Option<&BattlefieldSpec>,
    rows: &TerrainTuning,
    army_total: usize,
    objective_radius: f32,
) -> Option<Terrain> {
    spec.and_then(|spec| generate(&spec.sized_for(army_total, objective_radius), rows).ok())
        .map(|generated| generated.terrain)
}
