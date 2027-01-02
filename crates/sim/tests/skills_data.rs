//! The bow's skills come from the book: a changed row changes the shot, a skill
//! tied to other gear does nothing, and the fights that use them end where they
//! did when the skills were code.

use std::path::Path;
use std::sync::Arc;

use glam::Vec2;
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{Side, Stance};
use sim::library::{Library, SkillBook, SkillId};
use sim::scenario::{Scenario, Spawn};
use sim::scenario_file::ScenarioFile;
use sim::soldier::Identity;
use sim::stats::class_base;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const SKILLS_FILE: &str = include_str!("../../../content/skills.ron");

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

fn end_of(name: &str, seed: u64) -> Result<(u32, u64), String> {
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .map_err(|why| why.to_string())?;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let file = ScenarioFile::find(Path::new(folder), name)?;
    let mut world = World::new(&file.expand(seed), tuning, seed);
    let mut driver = Driver::new(&world, seed);
    let mut events = Vec::new();
    while !world.is_over() && world.tick < MOST_STEPS {
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
    }
    Ok((world.tick, world.state_hash()))
}

#[test]
fn the_fights_end_where_they_did_when_skills_were_code() {
    let mut wrong = Vec::new();
    for (name, before) in BEFORE {
        for (seed, want) in (1..).zip(before) {
            let got = end_of(name, seed).expect("the fight runs");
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

fn skills(keys: &[&str]) -> Vec<SkillId> {
    let book = &Library::shipped().skills;
    keys.iter().filter_map(|key| book.id(key)).collect()
}

fn spawn(side: Side, troop: TroopKind, x: f32, skills: &[SkillId]) -> Spawn {
    Spawn {
        side,
        level: 7,
        ai_skill: 0.6,
        pos: Vec2::new(x, 0.0),
        stands: false,
        troop,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: skills.to_vec(),
        // The class sheet, so that the level places nothing that moves the draw.
        abilities: Some(class_base(troop)),
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

fn scenario(spawns: Vec<Spawn>) -> Scenario {
    Scenario {
        name: "skills".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    }
}

/// The step an AI archer with Steady Hands first looses on, under this book.
fn first_shot(book: SkillBook) -> u32 {
    let mut tuning = Tuning::default();
    Arc::make_mut(&mut tuning.library).skills = book;
    let hands = skills(&["SteadyHands"]);
    let fight = scenario(vec![
        spawn(Side::Blue, TroopKind::Archer, -8.0, &hands),
        spawn(Side::Red, TroopKind::Shield, 4.0, &[]),
    ]);
    let mut world = World::new(&fight, tuning, 3);
    let mut driver = Driver::new(&world, 3);
    let mut events = Vec::new();
    while world.projectiles.is_empty() && world.tick < 600 {
        driver.step(&mut world, Command::default(), &mut events);
    }
    assert!(!world.projectiles.is_empty(), "nothing was loosed");
    world.tick
}

#[test]
fn a_changed_draw_number_in_the_book_changes_the_shot() {
    let slower = SKILLS_FILE.replace("Always(Bow(Draw, Set(72)))", "Always(Bow(Draw, Set(132)))");
    assert_ne!(slower, SKILLS_FILE);
    let shipped = first_shot(SkillBook::from_ron(SKILLS_FILE).expect("shipped"));
    let slowed = first_shot(SkillBook::from_ron(&slower).expect("edited"));
    assert!(slowed >= shipped + 30, "shipped {shipped}, slowed {slowed}");
}

#[test]
fn a_skill_for_other_gear_changes_nothing_on_the_sheet() {
    let knows = skills(&["PiercingShot"]);
    let world = World::new(
        &scenario(vec![
            spawn(Side::Blue, TroopKind::Warrior, -5.0, &knows),
            spawn(Side::Blue, TroopKind::Warrior, 0.0, &[]),
            spawn(Side::Blue, TroopKind::Archer, 5.0, &knows),
            spawn(Side::Blue, TroopKind::Archer, 10.0, &[]),
        ]),
        Tuning::default(),
        1,
    );
    let [sword, plain, bow, unskilled] = [0, 1, 2, 3].map(|i| &world.fighters[i]);
    assert_eq!(sword.stats, plain.stats);
    assert_eq!(sword.arrows_left, plain.arrows_left);
    // The same skill with its own weapon in hand does count.
    assert_ne!(bow.stats, unskilled.stats);
    assert_eq!((bow.arrows_left, unskilled.arrows_left), (12, 20));
}

/// How far a fighter walks in a second with its guard up.
fn guarded_walk(guard_walk: f32) -> f32 {
    let fight = scenario(vec![
        spawn(Side::Blue, TroopKind::Shield, 0.0, &[]),
        spawn(Side::Red, TroopKind::Shield, 50.0, &[]),
    ]);
    let mut world = World::new(&fight, Tuning::default(), 1);
    world.fighters[0].live.guard_walk = guard_walk;
    let mut events = Vec::new();
    for _ in 0..60 {
        let command = Command {
            guard: true,
            mv: Vec2::X,
            face: Vec2::X,
            ..Command::default()
        };
        world.step(&[command, Command::default()], &mut events);
    }
    assert_eq!(world.fighters[0].stance, Stance::Guarding);
    world.fighters[0].pos.x
}

#[test]
fn a_live_guard_walk_share_speeds_the_walk_behind_a_guard() {
    let (plain, faster) = (guarded_walk(1.0), guarded_walk(1.5));
    assert!((faster / plain - 1.5).abs() < 0.05, "{plain} then {faster}");
}

/// Health an archer's first arrow takes from someone taking this share of arrows.
fn health_lost(arrow_taken: f32) -> f32 {
    let fight = scenario(vec![
        spawn(Side::Blue, TroopKind::Archer, -6.0, &[]),
        spawn(Side::Red, TroopKind::Warrior, 0.0, &[]),
    ]);
    let mut world = World::new(&fight, Tuning::default(), 1);
    world.fighters[1].live.arrow_taken = arrow_taken;
    let full = world.fighters[1].health;
    let mut events = Vec::new();
    for step in 0..300 {
        let command = Command {
            face: Vec2::X,
            shoot_pressed: step == 0,
            shoot_held: step < 90,
            ..Command::default()
        };
        world.step(&[command, Command::default()], &mut events);
        if world.fighters[1].health < full {
            break;
        }
    }
    full - world.fighters[1].health
}

#[test]
fn a_live_arrow_share_scales_the_health_an_arrow_takes() {
    let (plain, covered) = (health_lost(1.0), health_lost(0.5));
    assert!(plain > 0.0, "the arrow never landed");
    assert!(
        (covered - plain * 0.5).abs() < 0.01,
        "{plain} then {covered}"
    );
}

#[test]
fn a_spawns_skills_are_written_by_their_keys() {
    let spawn = spawn(Side::Blue, TroopKind::Archer, 0.0, &skills(&["Rhythm"]));
    let text = ron::to_string(&spawn).expect("writes");
    assert!(text.contains(r#"skills:["Rhythm"]"#), "{text}");
    assert_eq!(ron::from_str::<Spawn>(&text).expect("reads"), spawn);
    let gone = text.replace("Rhythm", "Forgotten");
    let why = ron::from_str::<Spawn>(&gone).expect_err("unknown");
    assert!(
        why.to_string().contains("unknown skill `Forgotten`"),
        "{why}"
    );
}

#[test]
fn a_trees_hold_in_the_book_keeps_the_ai_at_full_draw() {
    let patient = SKILLS_FILE.replace("plus: 4", "plus: 64");
    assert_ne!(patient, SKILLS_FILE);
    let shipped = first_shot(SkillBook::from_ron(SKILLS_FILE).expect("shipped"));
    let held = first_shot(SkillBook::from_ron(&patient).expect("edited"));
    assert_eq!(held, shipped + 60, "shipped {shipped}, held {held}");
}

#[test]
fn a_trees_hold_multiplies_the_draw() {
    let longer = SKILLS_FILE.replace("times: 1, over: 1, plus: 4", "times: 3, over: 1, plus: 4");
    assert_ne!(longer, SKILLS_FILE);
    let shipped = first_shot(SkillBook::from_ron(SKILLS_FILE).expect("shipped"));
    let held = first_shot(SkillBook::from_ron(&longer).expect("edited"));
    // Steady Hands draws in 72 steps, so three draws are 144 more than one.
    assert_eq!(held, shipped + 144, "shipped {shipped}, held {held}");
}

#[test]
fn a_scenario_refuses_skills_the_level_cannot_pick() {
    let file = |level: u8, keys: &str| {
        ScenarioFile::from_ron(&format!(
            "(version: 1, groups: [(id: \"a\", side: Blue, count: 1, class: Archer, \
             levels: [{level}], skills: [{keys}], at: (0.0, 0.0)), (id: \"b\", side: Red, count: 1, at: (9.0, 0.0))])"
        ))
    };
    let fine = file(5, r#""SteadyHands", "PiercingShot""#);
    assert!(fine.is_ok(), "{fine:?}");
    let early = file(4, r#""PiercingShot""#).expect_err("too early");
    assert!(early.contains("Piercing Shot needs level 5"), "{early}");
    let twice = file(3, r#""SteadyHands", "QuickFingers""#).expect_err("one pick a tier");
    assert!(twice.contains("two level 3 choices"), "{twice}");
}
