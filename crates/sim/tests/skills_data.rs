//! The bow's skills come from the book: a changed row changes the shot, and a
//! skill tied to other gear does nothing.

use std::sync::Arc;

use glam::Vec2;
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{Side, Stance};
use sim::library::{Library, SkillBook, SkillId};
use sim::scenario::{Scenario, Spawn};
use sim::scenario_file::ScenarioFile;
use sim::soldier::Identity;
use sim::stats::Abilities;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const SKILLS_FILE: &str = include_str!("../../../content/skills.ron");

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
        // The starting scores, so that the level places nothing that moves the draw.
        abilities: Some(Abilities::START),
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
    first_shot_at(book, Abilities::START).0
}

/// The same for an archer of these scores, and her steps to a full aim.
fn first_shot_at(book: SkillBook, abilities: Abilities) -> (u32, u16) {
    let mut tuning = Tuning::default();
    Arc::make_mut(&mut tuning.library).skills = book;
    let hands = skills(&["SteadyHands"]);
    let fight = scenario(vec![
        Spawn {
            abilities: Some(abilities),
            ..spawn(Side::Blue, TroopKind::Archer, -8.0, &hands)
        },
        spawn(Side::Red, TroopKind::Shield, 4.0, &[]),
    ]);
    let mut world = World::new(&fight, tuning, 3);
    let mut driver = Driver::new(&world, 3);
    let mut events = Vec::new();
    while world.projectiles.is_empty() && world.tick < 600 {
        driver.step(&mut world, Command::default(), &mut events);
    }
    assert!(!world.projectiles.is_empty(), "nothing was loosed");
    (world.tick, world.fighters[0].stats.aim_steps)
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
fn a_trees_hold_multiplies_the_aim_time() {
    let longer = SKILLS_FILE.replace("times: 1, over: 1, plus: 4", "times: 3, over: 1, plus: 4");
    assert_ne!(longer, SKILLS_FILE);
    // A quick aim, so three of them end before she lets go by herself, 240
    // steps past a full draw.
    let quick = Abilities {
        dex: 20,
        ..Abilities::START
    };
    let book = |text: &str| SkillBook::from_ron(text).expect("reads");
    let (shipped, aim) = first_shot_at(book(SKILLS_FILE), quick);
    let (held, _) = first_shot_at(book(&longer), quick);
    // Three aim times are two more than one.
    assert_eq!(
        held,
        shipped + 2 * u32::from(aim),
        "shipped {shipped}, held {held}"
    );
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
