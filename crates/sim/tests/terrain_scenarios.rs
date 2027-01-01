//! M8 part 7: the shipped terrain scenarios. Each archetype has
//! one, grouped in the picker as Terrain; every spawn stands on
//! legal ground on the generated field, the objective is
//! passable, and the companies are symmetric so the ground is
//! the difference.

use std::path::Path;

use sim::battlefield::{ARCHETYPES, generate};
use sim::fighter::Side;
use sim::scenario::Objective;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

const NAMES: [&str; 7] = [
    "terrain-river-bridge",
    "terrain-river-ford",
    "terrain-forest",
    "terrain-town",
    "terrain-mountain-pass",
    "terrain-cavern",
    "terrain-walled-field",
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
        assert_eq!(spec, archetype.spec(spec.seed), "{name} spec drifted");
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
