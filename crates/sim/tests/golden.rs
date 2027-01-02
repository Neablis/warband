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
// champion-v-ten and crowd-500 re-measured below.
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
// M7 close, rebaked: warrior pace 4.0 (was 3.0), per-class arrow
// armor (warrior 4x, archer 2.4x, shield 0.35 front / 1.2 flank),
// and empty-quiver archers scavenging on their own, on top of the
// M7 command work since the M6 values above were recorded. Every
// fight moved; champion-v-ten's 844 matches fight.rs's long
// fight under default tuning.
const GOLDEN: [(&str, u32, u64); 8] = [
    ("duel", 351, 0x2ba7_57b8_981b_aec7),
    ("duel-veteran", 1060, 0xa4bf_605d_8638_0fb9),
    ("duel-master", 871, 0x00e4_c6e6_f7dc_094e),
    ("champions", 621, 0x7f6e_d4b7_dc07_2379),
    // M9 part 3: the level 5 soldier's aura is Charisma 14 now (0.25 of full), where
    // the level aura gave 0.2. Nothing else about this fight moved.
    ("one-v-three", 306, 0x389c_d85d_86af_eeb8),
    ("champion-v-ten", 844, 0xa8f3_34f1_69ff_6b6b),
    ("still-v-three", 149, 0x5da9_649c_3c59_396c),
    // M9 part 3: the level 9 champions have the Charisma 20 that carries their
    // aura, so their nerve and command radius are higher than at Charisma 12.
    ("crowd-500", 117, 0x27ec_3da1_61ad_0c82),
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

/// Companies with bows, kept apart from the table above, which is the fights built
/// into the program and has almost no archers. Who a bow may shoot, and past whom,
/// is where speeding `sim` up is likeliest to change a fight.
// Re-recorded when shields took up the spear and holding in line became a wall.
#[test]
fn companies_with_archers_end_in_the_same_state() {
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .expect("the shipped tuning loads");
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    for (name, steps, hash) in [
        // M9 part 3: level 3 bows have DEX 20 and so draw and move faster, bow melee
        // no longer grows with level, and level 5 soldiers' auras are Charisma's.
        ("company-mixed", 1993, "b9c8d2d7227dee9a"),
        // M9 part 3: the same, for its level 3 bows and level 5 shields.
        ("company-archers-hold", 1148, "8b211162950d6ce1"),
    ] {
        let file = ScenarioFile::find(Path::new(folder), name).expect("its file loads");
        let (took, end) = end_of(&file.expand(SEED), tuning.clone());
        assert_eq!(
            (took, format!("{end:016x}").as_str()),
            (steps, hash),
            "{name}"
        );
    }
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
    let scenario = by_name("champion-v-ten").expect("a built-in scenario");
    let (steps, hash) = end_of(&scenario, tuning);
    assert_eq!(
        (steps, format!("{hash:016x}")),
        // Rebaked with the table above at M7 close, same reasons.
        (1010, "a09864ed1f51881e".to_string())
    );
}
