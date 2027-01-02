//! A level is only attributes (ADR-005): what the scores do to the sheet, and
//! what a soldier with none of their own is given.

use glam::vec2;
use sim::command::Command;
use sim::fighter::{FighterId, Side};
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::stats::{Abilities, DerivedStats, StatField, StatModifier, class_base, derive};
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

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

#[expect(clippy::expect_used, reason = "a test helper")]
fn world(soldier: Spawn) -> World {
    let mut enemy = spawn(TroopKind::Warrior, 1, None);
    enemy.side = Side::Red;
    enemy.pos = vec2(60.0, 0.0);
    let scenario = Scenario {
        name: "attributes".into(),
        spawns: vec![soldier, enemy],
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .expect("the shipped tuning loads");
    World::new(&scenario, tuning, 7)
}

fn sheet(kind: TroopKind, level: u8, abilities: Option<Abilities>) -> DerivedStats {
    world(spawn(kind, level, abilities)).fighters[0].stats
}

fn scores(str_: i16, dex: i16, con: i16) -> Abilities {
    Abilities {
        str_,
        dex,
        con,
        ..class_base(TroopKind::Archer)
    }
}

#[test]
fn the_same_scores_at_any_level_give_the_same_sheet() {
    for kind in TroopKind::ALL {
        let base = Some(class_base(kind));
        assert_eq!(sheet(kind, 1, base), sheet(kind, 20, base), "{kind:?}");
    }
}

#[test]
fn eight_points_of_str_double_quick_and_heavy_damage() {
    let base = class_base(TroopKind::Warrior);
    let strong = Abilities {
        str_: base.str_ + 8,
        ..base
    };
    let plain = sheet(TroopKind::Warrior, 1, Some(base));
    let strong = sheet(TroopKind::Warrior, 1, Some(strong));
    assert_eq!(strong.quick_health_damage, 2.0 * plain.quick_health_damage);
    assert_eq!(strong.quick_guard_damage, 2.0 * plain.quick_guard_damage);
    assert_eq!(strong.heavy_health_damage, 2.0 * plain.heavy_health_damage);
    assert_eq!(strong.heavy_guard_damage, 2.0 * plain.heavy_guard_damage);
}

#[test]
fn eight_points_of_con_double_health_and_guard_and_leave_stamina() {
    let base = class_base(TroopKind::Warrior);
    let stout = Abilities {
        con: base.con + 8,
        ..base
    };
    let plain = sheet(TroopKind::Warrior, 1, Some(base));
    let stout = sheet(TroopKind::Warrior, 1, Some(stout));
    assert_eq!(stout.max_stamina, plain.max_stamina);
    assert_eq!(stout.max_health, 2.0 * plain.max_health);
    assert_eq!(stout.max_guard, 2.0 * plain.max_guard);
}

#[test]
fn a_soldier_with_no_scores_of_their_own_has_two_a_level_placed() {
    let nine = world(spawn(TroopKind::Warrior, 9, None));
    let a = nine.fighters[0].abilities;
    assert_eq!((a.str_, a.con), (30, 28));
    assert_eq!(a.dex, class_base(TroopKind::Warrior).dex);
    let one = sheet(TroopKind::Warrior, 1, None);
    let nine = nine.fighters[0].stats;
    assert_eq!(nine.max_health, 4.0 * one.max_health);
    assert_eq!(nine.quick_health_damage, 4.0 * one.quick_health_damage);
    assert_eq!(nine.heavy_health_damage, 4.0 * one.heavy_health_damage);

    let bow = world(spawn(TroopKind::Archer, 9, None)).fighters[0].abilities;
    let base = class_base(TroopKind::Archer);
    assert_eq!((bow.str_, bow.dex, bow.con), (base.str_, 32, 26));
    let shield = world(spawn(TroopKind::Shield, 9, None)).fighters[0].abilities;
    assert_eq!((shield.str_, shield.dex, shield.con), (30, 8, 32));
}

#[test]
fn veterans_are_given_the_charisma_their_aura_needs() {
    for (level, cha) in [
        (1, 12),
        (4, 12),
        (5, 14),
        (6, 15),
        (7, 17),
        (8, 18),
        (9, 20),
        (20, 20),
    ] {
        let given = world(spawn(TroopKind::Warrior, level, None)).fighters[0].abilities;
        assert_eq!(given.cha, cha, "level {level}");
    }
}

#[test]
fn a_bows_scores_decide_its_health_and_draw() {
    let bow = sheet(TroopKind::Archer, 1, Some(scores(20, 13, 16)));
    assert!((bow.max_health - 134.5).abs() < 0.05, "{}", bow.max_health);
    assert_eq!(bow.draw_steps, 82);
    let human = sheet(TroopKind::Archer, 1, Some(scores(10, 20, 15)));
    assert!(
        (human.max_health - 123.0).abs() < 0.5,
        "{}",
        human.max_health
    );
    assert_eq!(human.draw_steps, 67);
}

#[test]
fn eight_points_of_dex_double_arrow_damage() {
    let base = class_base(TroopKind::Archer);
    let deft = Abilities {
        dex: base.dex + 8,
        ..base
    };
    let plain = sheet(TroopKind::Archer, 1, Some(base));
    let deft = sheet(TroopKind::Archer, 1, Some(deft));
    assert_eq!(deft.arrow_damage, 2.0 * plain.arrow_damage);
    assert_eq!(deft.arrow_guard_damage, 2.0 * plain.arrow_guard_damage);
}

#[test]
fn every_score_at_99_stays_finite_and_huge() {
    let all = Abilities {
        str_: 99,
        dex: 99,
        con: 99,
        int: 99,
        wis: 99,
        cha: 99,
    };
    assert_eq!(all.validate(), Ok(()));
    let mut over = all;
    over.con = 100;
    let why = over.validate().expect_err("past the top");
    assert!(why.contains("from 1 to 99"), "{why}");
    let d = sheet(TroopKind::Archer, 1, Some(all));
    for (name, value) in [
        ("health", d.max_health),
        ("guard", d.max_guard),
        ("quick", d.quick_health_damage),
        ("heavy", d.heavy_health_damage),
        ("arrow", d.arrow_damage),
        ("arrow guard", d.arrow_guard_damage),
    ] {
        assert!((1_000.0..=100_000.0).contains(&value), "{name}: {value}");
    }
}

/// The correction channel the soldier stands in after a step, 1 being none.
fn correction(level: u8, cha: i16) -> f32 {
    let base = class_base(TroopKind::Warrior);
    let mut w = world(spawn(
        TroopKind::Warrior,
        level,
        Some(Abilities { cha, ..base }),
    ));
    let mut events = Vec::new();
    w.step(&[Command::default(), Command::default()], &mut events);
    w.aura_field(FighterId(0)).channels.correction
}

#[test]
fn charisma_alone_makes_an_aura_whatever_the_level() {
    assert_eq!(correction(20, 12), 1.0, "a level is not an aura");
    assert_eq!(correction(1, 20), 2.0, "full Charisma, full aura");
}

#[test]
fn the_tuned_guard_pool_wis_and_dex_still_reach_the_sheet() {
    let base = class_base(TroopKind::Warrior);
    let tuning = Tuning {
        max_guard: 200.0,
        ..Tuning::default()
    };
    let read = |abilities| derive(TroopKind::Warrior, 0.2, &[], abilities, &[], &tuning);
    let plain = read(base);
    assert_eq!(plain.max_guard, 2.0 * tuning.classes.warrior.guard);
    let wise = read(Abilities {
        wis: base.wis + 5,
        ..base
    });
    assert_eq!(wise.guard_arc_deg, plain.guard_arc_deg + 5.0);
    let deft = read(Abilities {
        dex: base.dex + 25,
        ..base
    });
    // 2% a point: 50% faster.
    assert_eq!(
        f32::from(deft.quick_recovery),
        (f32::from(plain.quick_recovery) / 1.5).round()
    );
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
    let base = class_base(TroopKind::Warrior);
    let keen = Abilities {
        int: base.int + 1,
        ..base
    };
    assert_ne!(hash(Some(keen), Vec::new()), none, "scores alone");
    let horn = StatModifier {
        field: StatField::CommandRadius,
        add: 1.0,
        mult: 1.0,
    };
    assert_ne!(hash(None, vec![horn]), none, "gear alone");
}
