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
const MOST_STEPS: u32 = 7200;

/// Name, steps taken and `state_hash` at the end, under the shipped tuning,
/// each read from its file in `content/scenarios`.
///
/// `state_hash` uses the standard library's `DefaultHasher`, which may change with
/// Rust. The compiler is pinned, so a new compiler may need new values here even
/// though no fight changed: check the steps still match before rewriting hashes.
// M6 close: dash keeps its feared-enemy place and AI no longer
// dashes at a feared enemy; archer target validity and routed
// troops ignoring orders until rally. Champions hash moved,
// champion-v-twenty and crowd-500 re-measured below.
// M6 playtest fixes: orders-reward buffs coherent squads, nerve
// routing/escape ends crowd fights instead of straggler chases, priced
// arc multishot. Champion-v-twenty and crowd-500 end far sooner for
// those reasons; still-v-three steps unchanged, hash moved.
// M6 part 5 execution: shipped groups carry their purpose as data
// (Advance/Hold orders), macro AI purpose-choosing is stripped, verb
// timing and aura channels resolve in the step. Every fight moved
// once, for that reason: duels run longer (the advance gate hands to
// the duel brain at danger range instead of pressing), champion
// fights end sooner (dash timing), crowd-500 longer (lines execute
// the advance instead of inventing rescues). MOST_STEPS is the fight
// cap, so crowd-500 records its end, not the cap.
const GOLDEN: [(&str, u32, u64); 8] = [
    ("duel", 757, 0x2630_7e7e_e38a_6086),
    ("duel-veteran", 628, 0x3732_868e_d8d5_c48f),
    ("duel-master", 549, 0x3d66_f312_dbbf_82bc),
    ("champions", 453, 0xe9e0_da49_0596_f680),
    ("one-v-three", 270, 0xb43a_fb8b_4447_458a),
    ("champion-v-twenty", 904, 0x3836_e6c0_3ca0_5729),
    ("still-v-three", 174, 0x2074_f42f_c5cf_c6da),
    ("crowd-500", 152, 0x292d_d1f9_9eba_1146),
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
        (975, "a72ddf0405852e97".to_string())
    );
}
