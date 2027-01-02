//! M8 part 7: the shipped terrain scenarios. Each archetype has
//! one, grouped in the picker as Terrain; every spawn stands on
//! legal ground on the generated field, the objective is
//! passable, and the companies are symmetric so the ground is
//! the difference.

use std::path::Path;

use sim::battlefield::{ARCHETYPES, RiverCourse, generate};
use sim::fighter::Side;
use sim::scenario::Objective;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

const NAMES: [&str; 18] = [
    "terrain-river-bridge",
    "terrain-river-ford",
    "terrain-forest",
    "terrain-town",
    "terrain-mountain-pass",
    "terrain-cavern",
    "terrain-walled-field",
    "terrain-beach",
    "terrain-cliff-race",
    "terrain-dwarf-city",
    "terrain-elf-forest",
    "terrain-marsh-crossing",
    "terrain-snow-pass",
    "terrain-desert-ruins",
    "terrain-volcanic-field",
    "terrain-harbor-town",
    "terrain-canyon",
    "terrain-demon-volcanic",
];

#[test]
fn every_archetype_ships_a_terrain_scenario_on_legal_ground() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let tuning = Tuning::default();
    assert_eq!(NAMES.len(), ARCHETYPES.len());
    for (name, archetype) in NAMES.iter().zip(ARCHETYPES.iter()) {
        let file =
            ScenarioFile::find(Path::new(folder), name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let spec = file
            .battlefield
            .clone()
            .unwrap_or_else(|| panic!("{name} has no battlefield spec"));
        // The shipped spec is the archetype's row at its seed, so
        // the picker, the measurement and the generator agree.
        // One deliberate exception: an authored river scenario
        // pins NorthSouth, because its companies are authored on
        // the west and east banks, while the archetype's river
        // course seed-varies for generated fields.
        let mut expected = archetype.spec(spec.seed);
        if let (Some(shipped), Some(row)) = (&spec.river, &mut expected.river) {
            assert!(
                shipped.course == row.course || shipped.course == RiverCourse::NorthSouth,
                "{name} river course drifted"
            );
            row.course = shipped.course;
        }
        assert_eq!(spec, expected, "{name} spec drifted");
        let field = generate(&spec, &tuning.terrain).expect("it generates");
        let scenario = file.expand(1);
        let world = World::new(&scenario, tuning.clone(), 1);
        let terrain = world.terrain.as_ref().expect("terrain stands");
        assert_eq!(terrain.tiles(), field.terrain.tiles(), "{name} field");
        for spawn in &scenario.spawns {
            assert!(
                terrain.passable(spawn.pos, &tuning.terrain),
                "{name}: {:?} spawns in blocking ground at {:?} ({:?})",
                spawn.troop,
                spawn.pos,
                terrain.at(spawn.pos)
            );
        }
        let Objective::HoldGround { center, .. } = scenario.objective else {
            panic!("{name} has no HoldGround objective");
        };
        assert!(
            terrain.passable(center, &tuning.terrain),
            "{name}: objective in blocking ground"
        );
        assert_eq!(
            center, field.objective,
            "{name}: objective is the generated feature"
        );
        for side in [Side::Blue, Side::Red] {
            assert_eq!(
                scenario.spawns.iter().filter(|s| s.side == side).count(),
                18,
                "{name} {side:?} company"
            );
        }
        assert!(scenario.player.is_some(), "{name} has no player slot");
    }
    // The 500-soldier terrain battle ships beside mixed-500.
    let file = ScenarioFile::find(Path::new(folder), "terrain-mixed-500")
        .expect("terrain-mixed-500 loads");
    let scenario = file.expand(1);
    assert_eq!(scenario.spawns.len(), 500);
    let world = World::new(&scenario, tuning.clone(), 1);
    let terrain = world.terrain.as_ref().expect("terrain stands");
    let blocked = scenario
        .spawns
        .iter()
        .filter(|s| !terrain.passable(s.pos, &tuning.terrain))
        .count();
    assert_eq!(blocked, 0, "terrain-mixed-500 spawns in blocking ground");
}

/// A two-fighter scenario carrying `battlefield`, for startup tests.
#[expect(clippy::expect_used, reason = "a test helper")]
fn duel(
    battlefield: &str,
    objective: &str,
    blue_at: &str,
    red_at: &str,
) -> sim::scenario::Scenario {
    let text = format!(
        "(
            version: 1, line_fight: true,
            objective: {objective},
            battlefield: {battlefield},
            groups: [
                (id: \"blue\", side: Blue, count: 1, at: {blue_at}),
                (id: \"red\", side: Red, count: 1, at: {red_at}),
            ],
        )"
    );
    ScenarioFile::from_ron(&text)
        .expect("the duel loads")
        .expand(1)
}

/// A present spec that cannot generate at the actual tile size is a
/// named failure at battle startup, never a silent flat field: a
/// 10x10m spec passes file validation, but at 2m tiles it is a 5x5
/// grid, too small to deploy on.
#[test]
#[should_panic(expected = "too small to deploy on")]
fn a_present_battlefield_that_cannot_generate_is_named_not_flat() {
    let scenario = duel(
        "Some((seed: 7, size: (10.0, 10.0)))",
        "None",
        "(-3.0, 0.0)",
        "(3.0, 0.0)",
    );
    let _world = World::new(&scenario, Tuning::default(), 1);
}

/// Retuning `tile_metres` regenerates the field, so the ring must
/// follow the generated objective (the bridge), not stay on the
/// position authored for the seed-7 field at 2m tiles.
#[test]
fn retuning_tile_metres_moves_the_ring_to_the_generated_objective() {
    let scenario = duel(
        "Some((seed: 7, river: Some((bridge: true, ford: false, width_metres: 6.0)), forest_density: 0.12, road: true))",
        "HoldGround(center: (-3.0, -5.0), radius: 6.0, hold_steps: 1800)",
        "(-23.0, 1.0)",
        "(23.0, 1.0)",
    );
    let mut tuning = Tuning::default();
    tuning.terrain.tile_metres = 4.0;
    let spec = scenario.battlefield.clone().expect("a spec");
    let generated = generate(&spec, &tuning.terrain).expect("it generates at 4m tiles");
    assert_ne!(generated.objective, glam::Vec2::new(-3.0, -5.0));
    let world = World::new(&scenario, tuning, 1);
    let Objective::HoldGround { center, .. } = world.objective else {
        panic!("the ring is gone");
    };
    assert_eq!(center, generated.objective, "ring on the generated bridge");
}

/// Retuning `tile_metres` rescales a hand map; spawns authored for
/// the old scale that land off the field are a named failure, not a
/// battle fought from outside the grid.
#[test]
#[should_panic(expected = "spawn")]
fn retuning_tile_metres_that_strands_a_spawn_is_named() {
    let rows = ["\"....................\""; 10].join(", ");
    let scenario = duel(
        &format!("Some((hand: Some((rows: [{rows}]))))"),
        "None",
        "(-15.0, 0.0)",
        "(15.0, 0.0)",
    );
    let mut tuning = Tuning::default();
    tuning.terrain.tile_metres = 1.0;
    let _world = World::new(&scenario, tuning, 1);
}

/// `try_new` is the reporting path for the same startup refusal:
/// absent battlefield is flat (`Ok`, no terrain), a present spec
/// that cannot generate at the actual tuning is `Err` by name, and
/// the same spec at a tile size that fits it generates — the actual
/// terrain tuning decides, not the default.
#[test]
fn try_new_propagates_generation_failure_and_only_absent_is_flat() {
    let flat = duel("None", "None", "(-3.0, 0.0)", "(3.0, 0.0)");
    let world = World::try_new(&flat, Tuning::default(), 1).expect("absent is flat");
    assert!(world.terrain.is_none());

    let small = duel(
        "Some((seed: 7, size: (10.0, 10.0)))",
        "None",
        "(-3.0, 0.0)",
        "(3.0, 0.0)",
    );
    let why = World::try_new(&small, Tuning::default(), 1)
        .err()
        .expect("5x5 at 2m tiles is refused");
    assert!(why.contains("too small to deploy on"), "{why}");
    let mut fine = Tuning::default();
    fine.terrain.tile_metres = 0.5;
    let world = World::try_new(&small, fine, 1).expect("20x20 at 0.5m tiles generates");
    assert!(world.terrain.is_some());
}

/// A spawn the generated field puts in deep water is refused by
/// name at startup, with the ground and the tile size that did it.
#[test]
fn try_new_names_a_spawn_standing_in_deep_water() {
    let scenario = duel(
        "Some((seed: 7, river: Some((bridge: true, ford: false, width_metres: 6.0)), forest_density: 0.12, road: true))",
        "None",
        "(-11.0, 0.0)",
        "(23.0, 1.0)",
    );
    let why = World::try_new(&scenario, Tuning::default(), 1)
        .err()
        .expect("blue spawns in the river");
    assert!(why.contains("spawn 0"), "{why}");
    assert!(why.contains("deep"), "{why}");
    assert!(why.contains("tile_metres"), "{why}");
}
