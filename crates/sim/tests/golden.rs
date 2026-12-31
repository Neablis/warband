//! The fights every change to `sim` is checked against. A change that only makes
//! them faster leaves every value here alone. A change to a rule moves them, and
//! so does a change to a number in the tuning, with no code touched: then the new
//! values are recorded here.

use std::path::Path;

use sim::command::Command;
use sim::driver::Driver;
use sim::scenario::{Scenario, builtin, by_name};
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
// M5 ground rules switched on (blocked blow breath 5/12, backwards
// half speed, no recovery moving fast): every fight moved once, for
// that reason. Duels end sooner (breath runs out), champion-v-twenty
// much sooner (a champion's breath does not grow with level).
const GOLDEN: [(&str, u32, u64); 8] = [
    ("duel", 351, 0xe551_45d1_fd98_f438),
    ("duel-veteran", 333, 0x0a75_6822_1f4f_7e60),
    ("duel-master", 353, 0x1e50_97cb_e0f8_7903),
    ("champions", 677, 0xeb42_2eee_1c06_1d68),
    ("one-v-three", 320, 0xa5dd_c523_b3d6_243b),
    ("champion-v-twenty", 1507, 0xa82c_fd2f_5325_05a7),
    ("still-v-three", 175, 0x854b_40d1_d237_2b8c),
    ("crowd-500", 2527, 0xfc07_bf2a_e19b_26f3),
];

/// Steps taken and `state_hash` when the fight is over or out of time.
fn end_of(scenario: &Scenario, tuning: Tuning) -> (u32, u64) {
    let mut world = World::new(scenario, tuning, SEED);
    let mut driver = Driver::new(&world, SEED);
    let mut events = Vec::new();
    while !world.is_over() && world.tick < MOST_STEPS {
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
    }
    (world.tick, world.state_hash())
}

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
        let got = end_of(&file.expand(SEED), tuning.clone());
        if got != (steps, hash) {
            wrong.push(format!(
                "{name}: {} steps, {:016x}; expected {steps} steps, {hash:016x}",
                got.0, got.1
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The eight above come out the same with the system's maths library as with
/// `libm`, on Linux at least. A turn rate of 700 does not: its turn per step is
/// an angle the two round differently, so this one notices if glam loses its
/// `libm` feature. It does not notice `sim`'s own calls leaving `libm`; the bans
/// in `clippy.toml` do.
#[test]
fn a_fight_the_system_maths_would_change_ends_in_the_same_state() {
    let tuning = Tuning {
        turn_rate: 700.0,
        ..Tuning::default()
    };
    let scenario = by_name("champion-v-twenty").expect("a built-in scenario");
    let (steps, hash) = end_of(&scenario, tuning);
    assert_eq!(
        (steps, format!("{hash:016x}")),
        (1175, "b047be3384d278ed".to_string())
    );
}
