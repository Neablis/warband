//! Battlefield generation from attributes (M8 part 3, on part 1's
//! contracts). A `BattlefieldSpec` is the shape a future overworld
//! tile will one day supply (M11); M8 hand-authors specs in scenario
//! files and picks from the archetype table below. A spec may also
//! ask for a `Locale` — a beach, a dwarf city, a canyon — which is a
//! recipe row of generic generator parameters (`locale`), never
//! private code. `generate` paints the asked features — river with
//! bridge or ford, mountain ridge with a pass, forest, town, walls
//! with gaps, cavern chambers with mouths, a winding road from edge
//! to feature to edge, and the coast/ledge/canyon layouts — then judges
//! the roll: deployments and objective reachable, crossings present
//! and wide enough, spawn ground legal, road connected, nothing
//! sealed. A refused roll is re-rolled with the next seed, bounded,
//! and the report counts the re-rolls and their reasons, so the
//! validity rate is measurable (M8 exit gate). Deterministic from
//! seed and spec; nothing reads a clock or iterates in an order that
//! can vary (invariant 4).

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::terrain::Terrain;
use crate::tuning::TerrainTuning;

mod archetypes;
pub mod blocks;
mod features;
mod finish;
mod hand;
mod locale;
mod paint;
mod startup;
mod validity;

pub use archetypes::{ARCHETYPES, BattlefieldArchetype, archetype};
pub use blocks::{
    BLOCK_SETS, BLOCKS, BlockRole, BlockSet, BlockTag, FitZone, LandscapeBlock, block,
};
pub use hand::{SPECIALS, special};
pub use locale::{Biome, Locale};
pub use startup::startup;

/// The course a river takes across the field. `Seed` lets the
/// generation seed pick — north–south stays the common course, the
/// others share the rest — and a pinned course is the author's:
/// shipped scenarios pin theirs so the fight they tuned stays the
/// fight. Deployments stand on opposite sides of the course and
/// the objective on a chosen crossing, whichever way it runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RiverCourse {
    /// The seed decides, north–south most often.
    #[default]
    Seed,
    /// In at the south edge, out at the north; armies west and east.
    NorthSouth,
    /// In at the west edge, out at the east; armies south and north.
    EastWest,
    /// In at the top, bending to leave by the right side; one army
    /// in the north-east corner the bend cuts off, one outside it.
    Bend,
    /// In at the top, ending in a forest grove inside the field;
    /// armies west and east, free to flank through the trees.
    ToForest,
    /// In from the west, ending in a lake inside the field;
    /// armies south and north of the water.
    ToLake,
}

impl RiverCourse {
    /// Every concrete course a seed can resolve to.
    pub const CONCRETE: [RiverCourse; 5] = [
        RiverCourse::NorthSouth,
        RiverCourse::EastWest,
        RiverCourse::Bend,
        RiverCourse::ToForest,
        RiverCourse::ToLake,
    ];

    pub fn name(self) -> &'static str {
        match self {
            RiverCourse::Seed => "seed",
            RiverCourse::NorthSouth => "north_south",
            RiverCourse::EastWest => "east_west",
            RiverCourse::Bend => "bend",
            RiverCourse::ToForest => "to_forest",
            RiverCourse::ToLake => "to_lake",
        }
    }
}

fn seed_course(course: &RiverCourse) -> bool {
    *course == RiverCourse::Seed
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
    /// Bridges to paint: 0 lets the seed decide (one, or two —
    /// one toward the top, one toward the bottom), 1 to 3 pins
    /// the count. Where they stand is always the seed's: a bridge
    /// need not hold the middle of the field.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bridges: u8,
    /// Which way the river runs. `Seed` (the default, never
    /// written to a file) lets the seed pick among the courses;
    /// pinning one keeps a tuned scenario's river running the
    /// way its author fought it.
    #[serde(default, skip_serializing_if = "seed_course")]
    pub course: RiverCourse,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

impl Default for RiverSpec {
    fn default() -> Self {
        RiverSpec {
            bridge: true,
            ford: false,
            width_metres: default_river_width(),
            bridges: 0,
            course: RiverCourse::Seed,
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
/// `c` cavern floor, `C` cavern wall, `s` sand, `*` snow,
/// `%` marsh, `L` lava, `r` ruin, `A` ancient forest, `D` stone
/// hall. Deployments are the west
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
    /// The neighbouring biome this field stands at the edge of: a
    /// forest running up against a mountain, snow taking one
    /// flank of a grassland. Its ground and cover paint as a
    /// gradient from one flank (the seed picks which) and fade
    /// across the field, instead of the whole field being one
    /// biome evenly. `None` is one biome throughout, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition_biome: Option<Biome>,
    /// The place asked for, as a recipe of generator parameters.
    /// `None` is the field the spec's own numbers describe, exactly
    /// as before locales; old scenario files load unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<Locale>,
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
    /// Landscape blocks asked for by catalogue name, dropped into
    /// the field where they fit. Empty is none asked for; the
    /// seed may still roll one from the biome or locale.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub landscape_blocks: Vec<String>,
    /// Landscape blocks asked for by tag: the seed picks a
    /// matching catalogue piece per tag, so a repeated tag asks
    /// for two. A picked piece may bring a combo partner.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub block_tags: Vec<BlockTag>,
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
        if let Some(river) = &self.river
            && river.bridges > 3
        {
            return Err(format!(
                "battlefield: river.bridges is {}, but must be 0 (the seed decides) or 1 to 3",
                river.bridges
            ));
        }
        if self.landscape_blocks.len() + self.block_tags.len() > 8 {
            return Err("battlefield: at most 8 landscape blocks may be asked for".to_owned());
        }
        for name in &self.landscape_blocks {
            if block(name).is_none() {
                return Err(format!(
                    "battlefield: no landscape block named '{name}' in the catalogue"
                ));
            }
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
    /// An asked-for landscape block found no ground it fits.
    BlockUnplaced,
}

impl RejectionReason {
    pub const ALL: [RejectionReason; 9] = [
        RejectionReason::SealedDeployment,
        RejectionReason::SealedObjective,
        RejectionReason::NoCrossing,
        RejectionReason::CrossingTooNarrow,
        RejectionReason::SpawnBlocked,
        RejectionReason::RoadDisconnected,
        RejectionReason::WallSealed,
        RejectionReason::MouthTooNarrow,
        RejectionReason::BlockUnplaced,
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
            RejectionReason::BlockUnplaced => "block_unplaced",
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

/// One landscape block as it landed: catalogue name, centre in
/// metres, footprint in tiles after rotation, and the quarter
/// turns clockwise it was turned by. Mirror is a placement
/// detail the painted tiles already carry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlacedBlock {
    pub name: String,
    pub center: Vec2,
    pub size: (usize, usize),
    pub rotation: u8,
}

/// A generated battlefield: the grid the sim and the view share, both
/// deployment zones, the objective place, and the report.
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedBattlefield {
    pub terrain: Terrain,
    pub deploy_a: DeployZone,
    pub deploy_b: DeployZone,
    pub objective: Vec2,
    /// The concrete course the river ran, resolved from the seed
    /// where the spec left it to the seed. `None` where there is
    /// no river, and on a hand-authored field.
    pub river_course: Option<RiverCourse>,
    /// Landscape blocks placed on the field, in placement order.
    pub placed_blocks: Vec<PlacedBlock>,
    pub report: GenerationReport,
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
        let mut refused = validity::rejections(
            spec,
            &painted.terrain,
            painted.deploy_a,
            painted.deploy_b,
            painted.objective,
            rows,
        );
        let asked = spec.landscape_blocks.len() + spec.block_tags.len();
        if painted.placed_blocks.len() < asked {
            refused.push(RejectionReason::BlockUnplaced);
        }
        if refused.is_empty() {
            return Ok(GeneratedBattlefield {
                terrain: painted.terrain,
                deploy_a: painted.deploy_a,
                deploy_b: painted.deploy_b,
                objective: painted.objective,
                river_course: painted.river_course,
                placed_blocks: painted.placed_blocks,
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
