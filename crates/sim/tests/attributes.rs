//! A level is only attributes (ADR-005): what the scores do to the sheet, what a
//! soldier with none of their own is given, and what a soldier is worth.

use std::path::Path;

use glam::vec2;
use sim::ai::Intent;
use sim::attributes::{placed, straight};
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{FighterId, Side};
use sim::power::{points, worth};
use sim::scenario::{Scenario, Spawn};
use sim::scenario_file::ScenarioFile;
use sim::soldier::Identity;
use sim::stats::{Abilities, DerivedStats, StatField, StatModifier, derive};
use sim::troops::{Order, TroopKind};
use sim::tuning::Tuning;
use sim::world::World;

const START: Abilities = Abilities::START;

fn spawn(kind: TroopKind, level: u8, abilities: Option<Abilities>) -> Spawn {
    Spawn {
        side: Side::Blue,
        level,
        ai_skill: 0.2,
        pos: vec2(0.0, 0.0),
        stands: false,
        troop: kind,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

fn battle(spawns: Vec<Spawn>) -> Scenario {
    Scenario {
        name: "attributes".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    }
}

#[expect(clippy::expect_used, reason = "a test helper")]
fn shipped() -> Tuning {
    Tuning::from_ron(include_str!("../../../content/tuning.ron")).expect("the shipped tuning loads")
}

fn world(soldier: Spawn) -> World {
    let mut enemy = spawn(TroopKind::Warrior, 1, None);
    enemy.side = Side::Red;
    enemy.pos = vec2(60.0, 0.0);
    World::new(&battle(vec![soldier, enemy]), shipped(), 7)
}

fn sheet(kind: TroopKind, level: u8, abilities: Option<Abilities>) -> DerivedStats {
    world(spawn(kind, level, abilities)).fighters[0].stats
}

fn scores(str_: i16, dex: i16, con: i16) -> Abilities {
    Abilities {
        str_,
        dex,
        con,
        ..START
    }
}

fn near(got: f32, want: f32, off_by: f32, what: &str) {
    assert!((got - want).abs() <= off_by, "{what}: {got}, not {want}");
}

/// The fights with only level 1s, as they ended before any of this. Never
/// re-record one of these.
#[test]
fn fights_with_only_level_ones_end_where_they_always_did() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    for (name, steps, hash) in [
        ("duel", 351, 0x2ba7_57b8_981b_aec7_u64),
        ("duel-veteran", 1060, 0xa4bf_605d_8638_0fb9),
        ("duel-master", 871, 0x00e4_c6e6_f7dc_094e),
        ("still-v-three", 149, 0x5da9_649c_3c59_396c),
    ] {
        let file = ScenarioFile::find(Path::new(folder), name).expect("its file loads");
        let mut world = World::new(&file.expand(1), shipped(), 1);
        let mut driver = Driver::new(&world, 1);
        let mut events = Vec::new();
        while !world.is_over() && world.tick < 7200 {
            events.clear();
            driver.step(&mut world, Command::default(), &mut events);
        }
        assert_eq!((world.tick, world.state_hash()), (steps, hash), "{name}");
    }
}

#[test]
fn a_point_is_the_same_step_above_and_below_ten() {
    assert_eq!(straight(10, 0.02), 1.0);
    near(straight(1, 0.02), 0.82, 1e-6, "at 1");
    near(straight(99, 0.02), 2.78, 1e-6, "at 99");
    near(straight(99, 0.01), 1.89, 1e-6, "speed at 99");
    near(straight(1, 0.01), 0.91, 1e-6, "speed at 1");
}

#[test]
fn the_same_scores_at_level_1_and_20_give_the_same_sheet() {
    for kind in TroopKind::ALL {
        for given in [START, scores(15, 14, 13)] {
            let given = Some(given);
            assert_eq!(sheet(kind, 1, given), sheet(kind, 20, given), "{kind:?}");
        }
    }
}

#[test]
fn a_soldier_with_no_scores_has_4_points_a_level_charisma_first() {
    // Level, CHA, the weapon's score, CON.
    for (level, cha, arm, con) in [
        (1, 10, 10, 10),
        (3, 10, 14, 14),
        (5, 14, 16, 16),
        (6, 15, 18, 17),
        (7, 17, 19, 18),
        (8, 18, 20, 20),
        (9, 20, 21, 21),
        (12, 20, 27, 27),
        (20, 20, 43, 43),
        (255, 20, 99, 99),
    ] {
        let sword = Abilities {
            str_: arm,
            con,
            cha,
            ..START
        };
        let bow = Abilities {
            dex: arm,
            con,
            cha,
            ..START
        };
        for (kind, want) in [
            (TroopKind::Warrior, sword),
            (TroopKind::Shield, sword),
            (TroopKind::Archer, bow),
        ] {
            assert_eq!(placed(kind, level), want, "{kind:?} level {level}");
            assert_eq!(
                world(spawn(kind, level, None)).fighters[0].abilities,
                want,
                "{kind:?} level {level} in a fight"
            );
        }
    }
}

#[test]
fn worth_follows_the_plans_table() {
    // Level, points, a bow with 2 DEX and 2 CON a level, a placed sword and bow.
    for (level, ordinary, grown_bow, sword, bow) in [
        (1, 1.00, 1.00, 1.00, 1.00),
        (3, 1.17, 1.21, 1.17, 1.21),
        (5, 1.35, 1.45, 1.25, 1.33),
        (6, 1.44, 1.58, 1.32, 1.43),
        (9, 1.74, 2.02, 1.49, 1.65),
        (12, 2.07, 2.53, 1.80, 2.10),
    ] {
        let grown = 10 + 2 * (i16::from(level) - 1);
        near(points(level), ordinary, 0.005, &format!("points({level})"));
        for (what, kind, given, want) in [
            (
                "grown bow",
                TroopKind::Archer,
                scores(10, grown, grown),
                grown_bow,
            ),
            (
                "placed sword",
                TroopKind::Warrior,
                placed(TroopKind::Warrior, level),
                sword,
            ),
            (
                "placed bow",
                TroopKind::Archer,
                placed(TroopKind::Archer, level),
                bow,
            ),
        ] {
            near(worth(kind, given), want, 0.005, &format!("{what} {level}"));
        }
    }
}

/// Above 43 a point of STR, CON or a bow's DEX is worth 4.2%, and up to 43 the
/// straight 2%.
#[test]
fn the_curve_steepens_above_43() {
    for (score, health, quick, value) in [(43, 166.0, 41.5, 2.7556), (99, 401.2, 100.3, 16.10)] {
        let soldier = scores(score, 10, score);
        let d = sheet(TroopKind::Warrior, 1, Some(soldier));
        near(d.max_health, health, 0.001, "health");
        near(d.max_guard, health, 0.001, "guard");
        near(d.quick_health_damage, quick, 0.001, "quick");
        near(worth(TroopKind::Warrior, soldier), value, 0.005, "worth");
    }
}

#[test]
fn worth_comes_from_scores_and_is_on_the_sheet() {
    let mighty = scores(99, 10, 99);
    near(
        worth(TroopKind::Warrior, mighty),
        16.10,
        0.005,
        "STR and CON 99",
    );
    let all = Abilities {
        str_: 99,
        dex: 99,
        con: 99,
        int: 99,
        wis: 99,
        cha: 99,
    };
    near(
        worth(TroopKind::Warrior, all),
        30.42,
        0.005,
        "every score 99",
    );
    let others = Abilities {
        int: 99,
        wis: 99,
        cha: 99,
        ..START
    };
    for kind in TroopKind::ALL {
        assert_eq!(worth(kind, others), 1.0, "{kind:?}");
    }
    for level in [1, 20] {
        let d = sheet(TroopKind::Warrior, level, Some(mighty));
        near(d.worth, 16.10, 0.005, &format!("sheet at level {level}"));
    }
}

#[test]
fn str_and_con_move_damage_and_pools() {
    let nine = sheet(TroopKind::Warrior, 9, None);
    near(nine.max_health, 122.0, 0.001, "health");
    near(nine.max_guard, 122.0, 0.001, "guard");
    near(nine.quick_health_damage, 30.5, 0.001, "quick");
    for (str_, quick) in [(1, 20.5), (99, 100.3)] {
        let d = sheet(TroopKind::Warrior, 1, Some(scores(str_, 10, 10)));
        near(d.quick_health_damage, quick, 0.001, "quick");
    }
    let plain = sheet(TroopKind::Warrior, 1, Some(START));
    let strong = sheet(TroopKind::Warrior, 1, Some(scores(99, 10, 10)));
    for (got, was) in [
        (strong.quick_guard_damage, plain.quick_guard_damage),
        (strong.heavy_health_damage, plain.heavy_health_damage),
        (strong.heavy_guard_damage, plain.heavy_guard_damage),
    ] {
        near(got, was * 4.012, 0.001, "melee");
    }
    assert_eq!(
        (strong.quick_splash_share, strong.quick_splash_radius),
        (plain.quick_splash_share, plain.quick_splash_radius)
    );
    assert_eq!(
        (strong.heavy_splash_share, strong.heavy_splash_radius),
        (plain.heavy_splash_share, plain.heavy_splash_radius)
    );
    let stout = sheet(TroopKind::Warrior, 1, Some(scores(10, 10, 99)));
    near(stout.max_health, plain.max_health * 4.012, 0.001, "health");
    near(stout.max_guard, plain.max_guard * 4.012, 0.001, "guard");
    assert_eq!(stout.max_stamina, plain.max_stamina);
}

#[test]
fn dex_moves_speed_and_arrows_and_nothing_about_movement_or_aim() {
    let plain = sheet(TroopKind::Archer, 1, Some(START));
    let deft = sheet(TroopKind::Archer, 1, Some(scores(10, 99, 10)));
    let clumsy = sheet(TroopKind::Archer, 1, Some(scores(10, 1, 10)));
    assert_eq!((deft.quick_windup, deft.heavy_windup), (7, 22));
    assert_eq!((deft.draw_steps, clumsy.draw_steps), (40, 82));
    near(deft.arrow_damage, 100.3, 0.001, "arrow");
    near(
        deft.arrow_guard_damage,
        plain.arrow_guard_damage * 4.012,
        0.001,
        "guard",
    );
    assert!(deft.quick_recovery < plain.quick_recovery);
    assert!(deft.heavy_recovery < plain.heavy_recovery);
    assert!(deft.refire_steps < plain.refire_steps);
    for d in [deft, clumsy] {
        assert_eq!(d.walk_speed, plain.walk_speed);
        assert_eq!(d.turn_rate_deg, plain.turn_rate_deg);
        assert_eq!(d.arrow_speed, plain.arrow_speed);
        assert_eq!(d.flat_spread_mult, plain.flat_spread_mult);
        assert_eq!(d.arc_scatter_mult, plain.arc_scatter_mult);
    }
}

#[test]
fn int_and_wis_change_nothing() {
    let wise = Abilities {
        int: 99,
        wis: 99,
        ..START
    };
    for kind in TroopKind::ALL {
        assert_eq!(sheet(kind, 1, Some(wise)), sheet(kind, 1, Some(START)));
    }
}

#[test]
fn a_bows_str_dex_and_con() {
    let d = sheet(TroopKind::Archer, 1, Some(scores(20, 13, 16)));
    near(d.max_health, 89.6, 0.001, "health");
    assert_eq!(d.draw_steps, 73);
    near(d.arrow_damage, 26.5, 0.001, "arrow");
}

/// The correction channel the soldier stands in after a step, 1 being none.
fn correction(level: u8, cha: i16) -> f32 {
    let mut w = world(spawn(
        TroopKind::Warrior,
        level,
        Some(Abilities { cha, ..START }),
    ));
    let mut events = Vec::new();
    w.step(&[Command::default(), Command::default()], &mut events);
    w.aura_field(FighterId(0)).channels.correction
}

#[test]
fn charisma_alone_makes_an_aura_and_moves_nerve() {
    assert_eq!(correction(20, 12), 1.0, "a level is not an aura");
    assert_eq!(correction(1, 20), 2.0, "full Charisma, full aura");
    for (cha, nerve) in [(1, 73.0), (10, 100.0), (99, 367.0)] {
        let d = sheet(TroopKind::Warrior, 1, Some(Abilities { cha, ..START }));
        near(d.nerve, nerve, 0.001, "nerve");
    }
}

#[test]
fn scores_run_from_1_to_99() {
    let all = Abilities {
        str_: 99,
        dex: 99,
        con: 99,
        int: 99,
        wis: 99,
        cha: 99,
    };
    assert_eq!(all.validate(), Ok(()));
    for bad in [0, 100] {
        let mut out = all;
        out.con = bad;
        let why = out.validate().expect_err("out of range");
        assert!(why.contains("from 1 to 99"), "{why}");
    }
}

/// Whether a recruit hangs back from this one, a few steps into a fight.
fn hangs_back_from(other: Spawn) -> bool {
    let mut recruit = spawn(TroopKind::Warrior, 1, None);
    recruit.side = Side::Red;
    recruit.pos = vec2(6.0, 0.0);
    recruit.order = Some(Order::Advance);
    let mut other = other;
    other.stands = true;
    let mut w = World::new(&battle(vec![other, recruit]), Tuning::default(), 3);
    let mut driver = Driver::new(&w, 3);
    let mut events = Vec::new();
    for _ in 0..120 {
        events.clear();
        driver.step(&mut w, Command::default(), &mut events);
    }
    driver.minds[1].intent == Intent::HangBack
}

#[test]
fn fear_goes_by_worth_and_never_by_level() {
    let mighty = spawn(TroopKind::Warrior, 1, Some(scores(99, 10, 99)));
    assert!(hangs_back_from(mighty), "STR and CON 99 is not feared");
    let veteran = spawn(TroopKind::Warrior, 20, None);
    assert!(!hangs_back_from(veteran), "a level 20 is feared");
}

#[test]
fn own_scores_or_gear_alone_change_the_state_hash() {
    let hash = |abilities, modifiers| {
        let mut soldier = spawn(TroopKind::Warrior, 1, abilities);
        soldier.modifiers = modifiers;
        world(soldier).state_hash()
    };
    let none = hash(None, Vec::new());
    // Neither touches a pool, so only the scores and gear themselves differ.
    let keen = Abilities { int: 11, ..START };
    assert_ne!(hash(Some(keen), Vec::new()), none, "scores alone");
    let horn = StatModifier {
        field: StatField::CommandRadius,
        add: 1.0,
        mult: 1.0,
    };
    assert_ne!(hash(None, vec![horn]), none, "gear alone");
}

#[test]
fn a_skill_the_level_cannot_pick_is_refused_for_an_excepted_soldier() {
    let file = |level: u8| {
        ScenarioFile::from_ron(&format!(
            "(version: 1, groups: [
                (id: \"blue\", side: Blue, count: 1, class: Archer, at: (-5.0, 0.0),
                 levels: [7], skills: [\"Patience\"],
                 except: [(slot: 0, level: {level}, skill: (0.5, 0.5))]),
                (id: \"red\", side: Red, count: 1, at: (5.0, 0.0)),
            ])"
        ))
    };
    assert!(file(7).is_ok(), "{:?}", file(7).err());
    let why = file(1).expect_err("a level 1 has no such pick");
    assert!(why.contains("needs level"), "{why}");
}

#[test]
fn the_sheet_follows_the_tuned_guard_pool() {
    let tuning = Tuning {
        max_guard: 200.0,
        ..Tuning::default()
    };
    let d = derive(TroopKind::Warrior, 0.2, &[], START, &[], &tuning);
    assert_eq!(d.max_guard, 2.0 * tuning.classes.warrior.guard);
}
