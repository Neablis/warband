//! The bow's skills come from the book: a changed row changes the shot, a skill
//! tied to other gear does nothing, and the fights that use them end where they
//! did when the skills were code.

use std::path::Path;

use sim::command::Command;
use sim::driver::Driver;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

const MOST_STEPS: u32 = 7200;

/// Steps taken and `state_hash` at the end, at seeds 1 to 5, recorded before the
/// skills moved into the book. Never re-record a value to make this pass.
const BEFORE: [(&str, [(u32, u64); 5]); 4] = [
    (
        "deadeye-v-skirmisher",
        [
            (1482, 0xd92c_5eb0_c2dc_8010),
            (1063, 0x44a2_4fbf_80ac_35a5),
            (1049, 0xd00f_c3c6_779e_95b8),
            (1076, 0xd8db_0171_f9b0_5499),
            (1062, 0x8d9b_69b0_b82f_3a5b),
        ],
    ),
    (
        "archer-mirror",
        [
            (263, 0xaa54_9bd5_a2d4_809c),
            (263, 0x33c7_f201_de5b_6f01),
            (263, 0xe4da_f308_86d5_2ceb),
            (263, 0x89e6_5f2f_3460_21a1),
            (263, 0xe75f_539f_c622_52ad),
        ],
    ),
    (
        "company-mixed",
        [
            (1410, 0xc92a_9aa4_5edb_700e),
            (2005, 0x06aa_6939_9f71_85a9),
            (1191, 0xf00f_2df1_f3e6_500a),
            (1638, 0x29bc_36a7_2fa9_434c),
            (2101, 0x365f_ace8_d28c_7539),
        ],
    ),
    (
        "terrain-forest",
        [
            (7200, 0x3880_e89d_46e6_abf7),
            (7200, 0x3880_e89d_46e6_abf7),
            (7200, 0x3880_e89d_46e6_abf7),
            (7200, 0x3880_e89d_46e6_abf7),
            (7200, 0x3880_e89d_46e6_abf7),
        ],
    ),
];

fn end_of(name: &str, seed: u64) -> (u32, u64) {
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .expect("the shipped tuning loads");
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let file = ScenarioFile::find(Path::new(folder), name).expect("its file loads");
    let mut world = World::new(&file.expand(seed), tuning, seed);
    let mut driver = Driver::new(&world, seed);
    let mut events = Vec::new();
    while !world.is_over() && world.tick < MOST_STEPS {
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
    }
    (world.tick, world.state_hash())
}

#[test]
fn the_fights_end_where_they_did_when_skills_were_code() {
    let mut wrong = Vec::new();
    for (name, before) in BEFORE {
        for (seed, want) in (1..).zip(before) {
            let got = end_of(name, seed);
            if got != want {
                wrong.push(format!(
                    "{name} seed {seed}: ({}, 0x{:016x}), expected ({}, 0x{:016x})",
                    got.0, got.1, want.0, want.1
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
