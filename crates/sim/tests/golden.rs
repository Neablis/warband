//! The fights every change to `sim` is checked against. A change that only makes
//! them faster leaves every value here alone; a change to a rule moves them.

use std::path::Path;

use sim::command::Command;
use sim::driver::Driver;
use sim::scenario::builtin;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

const SEED: u64 = 1;
const MOST_STEPS: u32 = 3600;

/// Name, steps taken and `state_hash` at the end, under the shipped tuning,
/// each read from its file in `content/scenarios`.
///
/// `state_hash` uses the standard library's `DefaultHasher`, which may change with
/// Rust. The compiler is pinned, so a new compiler may need new values here even
/// though no fight changed: check the steps still match before rewriting hashes.
const GOLDEN: [(&str, u32, u64); 8] = [
    ("duel", 325, 0x4620_c41a_f62f_402a),
    ("duel-veteran", 793, 0x80b1_3147_cf76_4f06),
    ("duel-master", 443, 0x5996_0185_0f77_3e17),
    ("champions", 493, 0x002d_010e_a84d_8656),
    ("one-v-three", 256, 0xfb17_01a3_1ff8_449f),
    ("champion-v-twenty", 1626, 0xecae_c15d_edc4_dd64),
    ("still-v-three", 175, 0x9ac6_3c32_d025_284c),
    ("crowd-500", 3600, 0x57c0_3dc3_d88b_0770),
];

#[test]
fn every_builtin_scenario_is_listed() {
    let listed: Vec<_> = GOLDEN.iter().map(|(name, ..)| *name).collect();
    let built: Vec<_> = builtin().into_iter().map(|s| s.name).collect();
    assert_eq!(listed, built);
}

/// The shipped file rather than `Tuning::default()`: it is what the programs play.
#[test]
fn the_same_fights_end_in_the_same_state() {
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .expect("the shipped tuning loads");
    let mut wrong = Vec::new();
    for (name, steps, hash) in GOLDEN {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
        let file = ScenarioFile::find(Path::new(folder), name).expect("its file loads");
        let scenario = file.expand(SEED);
        let mut world = World::new(&scenario, tuning.clone(), SEED);
        let mut driver = Driver::new(&world, SEED);
        let mut events = Vec::new();
        while !world.is_over() && world.tick < MOST_STEPS {
            events.clear();
            driver.step(&mut world, Command::default(), &mut events);
        }
        let got = (world.tick, world.state_hash());
        if got != (steps, hash) {
            wrong.push(format!(
                "{name}: {} steps, {:016x}; expected {steps} steps, {hash:016x}",
                got.0, got.1
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
