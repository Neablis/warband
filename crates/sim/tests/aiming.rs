//! A held draw steadies: the aim time, the cone and the circle, what disturbs
//! them, and how the computer's archers use them.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test helper that panics is a failing test"
)]

use glam::{Vec2, vec2};
use sim::ai::{Mind, decide};
use sim::arrows::{aim, preview_shot};
use sim::command::{Command, orders};
use sim::execution::bow_target_shootable;
use sim::fighter::{FighterId, Side, Stance};
use sim::library::{Library, SkillId};
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::stats::{Abilities, derive};
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

fn skills(keys: &[&str]) -> Vec<SkillId> {
    let book = &Library::shipped().skills;
    keys.iter()
        .map(|key| book.id(key).expect("a shipped skill"))
        .collect()
}

fn spawn(side: Side, troop: TroopKind, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.6,
        pos,
        stands: false,
        troop,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

fn world_with(spawns: Vec<Spawn>, tuning: Tuning, seed: u64) -> World {
    let scenario = Scenario {
        name: "aiming".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, tuning, seed)
}

/// Blue archer 0 at the origin and a red warrior `enemy` metres east.
fn range(archer: Spawn, enemy: f32) -> World {
    world_with(
        vec![
            archer,
            spawn(Side::Red, TroopKind::Warrior, vec2(enemy, 0.0)),
        ],
        Tuning::default(),
        7,
    )
}

fn archer() -> Spawn {
    spawn(Side::Blue, TroopKind::Archer, Vec2::ZERO)
}

fn archer_with(dex: i16, keys: &[&str]) -> Spawn {
    Spawn {
        abilities: Some(Abilities {
            dex,
            ..Abilities::START
        }),
        skills: skills(keys),
        ..archer()
    }
}

fn drawing(arcing: bool, at: Vec2, drawn: u16) -> Stance {
    Stance::Drawing {
        left: 0,
        arcing,
        aim: at,
        drawn,
        held: 0,
    }
}

fn cone_degrees(world: &World, drawn: u16) -> f32 {
    aim::cone(world, &world.fighters[0], drawn).to_degrees()
}

fn circle(world: &World, drawn: u16, distance: f32) -> f32 {
    let f = &world.fighters[0];
    let bow = world.tuning.bow(f.troop).expect("a bow");
    aim::circle(world, f, &bow, drawn, distance)
}

fn near(got: f32, want: f32) {
    assert!((got - want).abs() < 0.005, "got {got}, want {want}");
}

#[test]
fn the_aim_time_is_the_skills_draw_and_nine_per_cent_a_point_of_dex() {
    let tuning = Tuning::default();
    let steps = |dex, keys: &[&str]| {
        let abilities = Abilities {
            dex,
            ..Abilities::START
        };
        derive(
            TroopKind::Archer,
            0.5,
            &skills(keys),
            abilities,
            &[],
            &tuning,
        )
        .aim_steps
    };
    // DEX 42 and 99 are held at the soldier's own draw.
    for (dex, want) in [
        (10, 180),
        (18, 105),
        (26, 74),
        (42, 57),
        (21, 90),
        (99, 40),
        (1, 947),
    ] {
        assert_eq!(steps(dex, &[]), want, "DEX {dex}");
    }
    assert_eq!(steps(10, &["QuickFingers"]), 125);
}

#[test]
fn the_cone_tightens_fast_and_then_slowly() {
    let green = range(archer(), 60.0);
    near(cone_degrees(&green, 0), 30.0);
    near(cone_degrees(&green, 72), 14.0);
    near(cone_degrees(&green, 180), 5.0);
    near(cone_degrees(&green, 400), 5.0);
    let quick = range(archer_with(26, &[]), 60.0);
    near(cone_degrees(&quick, 37), 11.25);
    near(cone_degrees(&quick, 74), 5.0);
    // A skill changes only the fully aimed size.
    let steady = range(archer_with(10, &["SteadyHands"]), 60.0);
    near(cone_degrees(&steady, 0), 30.0);
    near(cone_degrees(&steady, 400), 2.5);
}

#[test]
fn a_level_with_the_same_dex_aims_no_differently() {
    let veteran = Spawn {
        level: 20,
        ..archer_with(10, &[])
    };
    let young = range(archer_with(10, &[]), 60.0);
    let old = range(veteran, 60.0);
    for drawn in 0..=200 {
        assert_eq!(
            cone_degrees(&young, drawn),
            cone_degrees(&old, drawn),
            "step {drawn}"
        );
    }
}

#[test]
fn the_circle_shrinks_while_held_and_never_grows() {
    let world = range(archer(), 60.0);
    near(circle(&world, 0, 25.0), 1.60);
    near(circle(&world, 180, 25.0), 1.05);
    // Through the preview, where the ring is still sweeping out to 25 m.
    let mut held = range(archer(), 60.0);
    let mut last = f32::MAX;
    for drawn in 0..=260 {
        held.fighters[0].stance = drawing(true, vec2(25.0, 0.0), drawn);
        let shot = preview_shot(&held, FighterId(0)).expect("a preview");
        assert_eq!(shot.cone, 0.0);
        if drawn == 0 {
            // Sized by where she aims, not by how far the ring has swept.
            near(shot.scatter, 1.594);
        }
        assert!(shot.scatter <= last, "grew at {drawn}: {}", shot.scatter);
        last = shot.scatter;
    }
    near(last, 1.05);
}

#[test]
fn pressure_and_no_breath_shake_the_aim() {
    near(cone_degrees(&range(archer(), 6.9), 180), 15.0);
    near(cone_degrees(&range(archer(), 7.1), 180), 5.0);
    near(circle(&range(archer(), 6.9), 180, 25.0), 1.575);
    let mut spent = range(archer(), 60.0);
    spent.fighters[0].stamina = 1.0;
    near(cone_degrees(&spent, 180), 20.0);
    near(circle(&spent, 180, 25.0), 2.10);
    let mut both = range(archer(), 6.9);
    both.fighters[0].stamina = 1.0;
    near(cone_degrees(&both, 180), 30.0);
    near(circle(&both, 180, 25.0), 3.15);
    near(cone_degrees(&both, 0), 45.0);
}

/// The angles, in degrees off her facing, of `count` flat arrows loosed after
/// `drawn` steps, and the cone the preview showed for them.
fn loose_flat(seed: u64, drawn: u16, count: u32) -> (Vec<f32>, f32) {
    let mut world = world_with(
        vec![
            archer(),
            spawn(Side::Red, TroopKind::Warrior, vec2(60.0, 0.0)),
        ],
        Tuning::default(),
        seed,
    );
    let mut angles = Vec::new();
    let mut shown = 0.0;
    for _ in 0..count {
        world.fighters[0].arrows_left = 20;
        world.fighters[0].stamina = 100.0;
        world.fighters[0].stance = drawing(false, vec2(20.0, 0.0), drawn);
        shown = preview_shot(&world, FighterId(0))
            .expect("a preview")
            .cone
            .to_degrees();
        let facing = world.fighters[0].facing;
        let mut events = Vec::new();
        world.step(&orders([(FighterId(0), Command::default())]), &mut events);
        let arrow = world.projectiles.pop().expect("an arrow");
        angles.push(facing.angle_to(arrow.vel).to_degrees());
        world.projectiles.clear();
    }
    (angles, shown)
}

#[test]
fn every_arrow_falls_inside_the_cone_the_preview_showed() {
    for (drawn, width) in [(179, 5.0), (71, 14.0)] {
        let (angles, shown) = loose_flat(11, drawn, 2000);
        near(shown, width);
        let half = width / 2.0;
        let low = angles.iter().copied().fold(f32::MAX, f32::min);
        let high = angles.iter().copied().fold(f32::MIN, f32::max);
        assert!(low >= -half - 0.001 && high <= half + 0.001, "{low} {high}");
        // Both outer tenths of it.
        assert!(low < -half * 0.8 && high > half * 0.8, "{low} {high}");
    }
    assert_eq!(loose_flat(11, 179, 50).0, loose_flat(11, 179, 50).0);
}

#[test]
fn an_arc_lands_inside_the_circle_the_preview_showed() {
    for (drawn, looses) in [(200, 2000), (60, 300)] {
        let mut world = world_with(
            vec![
                archer(),
                spawn(Side::Red, TroopKind::Warrior, vec2(60.0, 0.0)),
            ],
            Tuning::default(),
            5,
        );
        // How far from the centre each of the three arrows ever fell.
        let mut furthest = [0.0f32; 3];
        let mut radius = 0.0;
        for _ in 0..looses {
            world.fighters[0].arrows_left = 20;
            world.fighters[0].arc_left = 0;
            world.fighters[0].stamina = 100.0;
            world.fighters[0].stance = drawing(true, vec2(25.0, 0.0), drawn);
            let shot = preview_shot(&world, FighterId(0)).expect("a preview");
            radius = shot.scatter;
            let mut events = Vec::new();
            world.step(&orders([(FighterId(0), Command::default())]), &mut events);
            assert_eq!(world.projectiles.len(), 3);
            for (n, arrow) in world.projectiles.drain(..).enumerate() {
                // Before the ring arrives the arrow still lands where it was.
                furthest[n] = furthest[n].max(arrow.landing.distance(shot.landing));
            }
        }
        for (n, far) in furthest.into_iter().enumerate() {
            assert!(
                far <= radius + 0.001 && far > radius * 0.9,
                "drawn {drawn}, arrow {n}: furthest {far}, radius {radius}"
            );
        }
    }
}

/// Steps of aim gained over 100 steps past full draw.
fn aim_gained(keys: &[&str], walking: bool) -> u16 {
    let mut world = range(archer_with(10, keys), 60.0);
    let full = world.fighters[0].stats.draw_steps;
    world.fighters[0].stance = drawing(false, vec2(20.0, 0.0), full);
    let command = Command {
        shoot_held: true,
        mv: if walking { vec2(0.0, 1.0) } else { Vec2::ZERO },
        ..Command::default()
    };
    for _ in 0..100 {
        let mut events = Vec::new();
        world.step(&orders([(FighterId(0), command)]), &mut events);
    }
    match world.fighters[0].stance {
        Stance::Drawing { drawn, held, .. } => {
            assert_eq!(held, 100, "every step is held");
            drawn - full
        }
        ref other => panic!("not drawing: {other:?}"),
    }
}

#[test]
fn a_walking_archer_steadies_only_for_her_walking_share() {
    assert_eq!(aim_gained(&[], false), 100);
    assert_eq!(aim_gained(&[], true), 18);
    assert_eq!(aim_gained(&["MovingDraw"], true), 78);
}

/// The draw a computer archer has when she lets go at a man 15 m off.
fn computer_looses_at(keys: &[&str]) -> u16 {
    let mut world = range(archer_with(10, keys), 15.0);
    let mut mind = Mind::new(7, FighterId(0));
    let mut places = vec![0u8; world.fighters.len()];
    for _ in 0..600 {
        let command = decide(&world, FighterId(0), &mut mind, &mut places);
        if let Stance::Drawing { drawn, .. } = world.fighters[0].stance
            && !command.shoot_held
        {
            return drawn;
        }
        let mut events = Vec::new();
        world.step(&orders([(FighterId(0), command)]), &mut events);
    }
    panic!("never loosed");
}

#[test]
fn a_computer_archer_holds_her_trees_share_of_the_aim_time() {
    assert_eq!(computer_looses_at(&[]), 180);
    assert_eq!(computer_looses_at(&["QuickFingers"]), 75);
}

#[test]
fn a_computer_archer_looses_before_she_runs_dry() {
    for (stamina, keeps) in [(11.0, true), (10.0, false)] {
        let mut world = range(archer(), 15.0);
        for _ in 0..30 {
            world.step(
                &orders([(FighterId(0), Command::default())]),
                &mut Vec::new(),
            );
        }
        let past = world.fighters[0].stats.draw_steps + 1;
        world.fighters[0].stance = drawing(false, vec2(15.0, 0.0), past);
        world.fighters[0].stamina = stamina;
        let mut mind = Mind::new(7, FighterId(0));
        let mut places = vec![0u8; world.fighters.len()];
        let command = decide(&world, FighterId(0), &mut mind, &mut places);
        assert_eq!(command.shoot_held, keeps, "stamina {stamina}");
    }
}

#[test]
fn an_archer_steps_off_the_line_of_a_bow_two_fifths_aimed() {
    // 0.4 of 180 steps is 72.
    for (drawn, dodges) in [(71, false), (72, true)] {
        let mut world = world_with(
            vec![
                archer(),
                spawn(Side::Red, TroopKind::Archer, vec2(15.0, 0.0)),
            ],
            Tuning::default(),
            7,
        );
        for _ in 0..30 {
            world.step(
                &orders([(FighterId(0), Command::default())]),
                &mut Vec::new(),
            );
        }
        world.fighters[1].stance = drawing(false, vec2(-15.0, 0.0), drawn);
        // Whether she does is a roll, so ask many minds.
        let dodged = (0..200).any(|seed| {
            let mut mind = Mind::new(seed, FighterId(0));
            let mut places = vec![0u8; world.fighters.len()];
            decide(&world, FighterId(0), &mut mind, &mut places).dodge_pressed
        });
        assert_eq!(dodged, dodges, "drawn {drawn}");
    }
}

#[test]
fn an_arc_is_aimed_as_she_stood_before_paying_for_it() {
    // The price leaves her at no breath, which must not widen the circle shown.
    let mut world = world_with(
        vec![
            archer(),
            spawn(Side::Red, TroopKind::Warrior, vec2(60.0, 0.0)),
        ],
        Tuning::default(),
        5,
    );
    for _ in 0..100 {
        world.fighters[0].arrows_left = 20;
        world.fighters[0].arc_left = 0;
        world.fighters[0].stamina = 18.0;
        world.fighters[0].stance = drawing(true, vec2(25.0, 0.0), 50);
        let shot = preview_shot(&world, FighterId(0)).expect("a preview");
        world.step(
            &orders([(FighterId(0), Command::default())]),
            &mut Vec::new(),
        );
        for arrow in world.projectiles.drain(..) {
            assert!(arrow.landing.distance(shot.landing) <= shot.scatter + 0.001);
        }
    }
}

/// Blue archer 0, a red warrior `target` metres down the lane and a blue
/// friend at `friend`.
fn with_friend(target: f32, friend: Vec2) -> World {
    let mut world = world_with(
        vec![
            archer(),
            spawn(Side::Red, TroopKind::Warrior, vec2(target, 0.0)),
            spawn(Side::Blue, TroopKind::Warrior, friend),
        ],
        Tuning::default(),
        7,
    );
    for _ in 0..30 {
        world.step(
            &orders([(FighterId(0), Command::default())]),
            &mut Vec::new(),
        );
    }
    world
}

fn shootable(world: &World) -> bool {
    bow_target_shootable(world, &world.fighters[0], &world.fighters[1], false)
}

fn shoots(world: &World) -> bool {
    let mut mind = Mind::new(7, FighterId(0));
    let mut places = vec![0u8; world.fighters.len()];
    decide(world, FighterId(0), &mut mind, &mut places).shoot_pressed
}

/// Asks about the friend as the computer does, then with archer 0 in a
/// person's hands, then under an order to fire anyway.
fn friend_blocks(world: &mut World, clear: bool, shown: &str) {
    assert_eq!(shootable(world), clear, "computer, {shown}");
    assert_eq!(shoots(world), clear, "computer, {shown}");
    world.possessed = Some(FighterId(0));
    // Your own soldier keeps the old room: the gap is not asked of her.
    assert!(shootable(world), "your own soldier, {shown}");
    assert!(shoots(world), "your own soldier, {shown}");
    world.possessed = None;
}

#[test]
fn a_friend_is_in_the_way_as_far_as_the_cone_and_the_gap_reach() {
    // At 15 m a full aim's cone reaches 1.0 m, and the gap 0.35 more.
    for (aside, clear) in [(1.3, false), (1.4, true)] {
        let mut world = with_friend(20.0, vec2(15.0, aside));
        // The arc is on its cooldown, so only the flat shot is asked about.
        world.fighters[0].arc_left = 100;
        friend_blocks(&mut world, clear, &format!("{aside} m aside"));
    }
}

#[test]
fn an_arc_keeps_twice_its_circle_a_hit_and_the_gap_clear_of_friends() {
    // 30 m is past the flat range. The circle there is 1.26 m, so twice it and
    // a hit are 3.22 m, and with the gap 3.57.
    for (past, clear) in [(3.5, false), (3.65, true)] {
        let mut world = with_friend(30.0, vec2(30.0 + past, 0.0));
        friend_blocks(&mut world, clear, &format!("{past} m past"));
    }
}

#[test]
fn an_order_to_fire_anyway_ignores_the_gap() {
    // One friend beside a flat shot, with the arc on its cooldown; one behind
    // a target too far off for a flat shot.
    for (target, friend, arc_left) in [(20.0, vec2(15.0, 1.3), 100), (30.0, vec2(33.5, 0.0), 0)] {
        let mut world = world_with(
            vec![
                Spawn {
                    fire_anyway: true,
                    ..archer()
                },
                spawn(Side::Red, TroopKind::Warrior, vec2(target, 0.0)),
                spawn(Side::Blue, TroopKind::Warrior, friend),
            ],
            Tuning::default(),
            7,
        );
        for _ in 0..30 {
            world.step(
                &orders([(FighterId(0), Command::default())]),
                &mut Vec::new(),
            );
        }
        world.fighters[0].arc_left = arc_left;
        assert!(shootable(&world), "friend at {friend}");
        assert!(shoots(&world), "friend at {friend}");
    }
}

#[test]
fn a_tuning_file_without_aim_rows_loads_the_shipped_ones() {
    let text = Tuning::default().to_ron();
    let start = text.find("aim: (").expect("an aim block");
    let end = start + text[start..].find("),").expect("its end") + 2;
    let old = format!("{}{}", &text[..start], &text[end..]);
    let loaded = Tuning::from_ron(&old).expect("an old file loads");
    assert_eq!(loaded.archery.aim, Tuning::default().archery.aim);
}

/// `cargo test -p sim --profile sim-test --test aiming -- --ignored --nocapture`
#[test]
#[ignore = "a table to read, not a check"]
fn hit_rate_table() {
    println!("kind | distance | level (DEX) | 0.5 s | 1.2 s | 3.0 s");
    for (kind, arcing, distance) in [
        ("direct", false, 10.0),
        ("direct", false, 20.0),
        ("arc", true, 20.0),
        ("arc", true, 25.0),
        ("arc", true, 30.0),
    ] {
        for (level, dex) in [(1, 10), (5, 18), (9, 26)] {
            let cells: Vec<String> = [30, 72, 180]
                .into_iter()
                .map(|steps| format!("{:.0}%", hit_rate(arcing, distance, level, dex, steps)))
                .collect();
            println!(
                "{kind} | {distance} m | {level} ({dex}) | {}",
                cells.join(" | ")
            );
        }
    }
}

/// Percent of 2000 arrows that hurt a warrior standing still.
fn hit_rate(arcing: bool, distance: f32, level: u8, dex: i16, steps: u16) -> f32 {
    let shooter = Spawn {
        level,
        ..archer_with(dex, &[])
    };
    let mut world = world_with(
        vec![
            shooter,
            spawn(Side::Red, TroopKind::Warrior, vec2(distance, 0.0)),
        ],
        Tuning::default(),
        3,
    );
    let (mut loosed, mut hits) = (0u32, 0u32);
    while loosed < 2000 {
        // A hit knocks him back; put him where he stood.
        let target = vec2(distance, 0.0);
        world.fighters[1].pos = target;
        world.fighters[0].arrows_left = 20;
        world.fighters[0].arc_left = 0;
        world.fighters[0].stamina = 100.0;
        world.fighters[0].facing = Vec2::X;
        world.fighters[1].health = world.fighters[1].stats.max_health;
        world.fighters[1].stance = Stance::Ready;
        world.fighters[1].facing = Vec2::NEG_X;
        let at = target - world.fighters[0].pos;
        // The loose counts one more step of draw.
        world.fighters[0].stance = drawing(arcing, at, steps - 1);
        let mut events = Vec::new();
        world.step(&orders([(FighterId(0), Command::default())]), &mut events);
        let arrows = std::mem::take(&mut world.projectiles);
        for arrow in arrows {
            world.fighters[1].pos = target;
            let before = world.fighters[1].health;
            world.projectiles = vec![arrow];
            while !world.projectiles.is_empty() {
                world.step(
                    &orders([(FighterId(0), Command::default())]),
                    &mut Vec::new(),
                );
            }
            loosed += 1;
            hits += u32::from(world.fighters[1].health < before);
            world.fighters[1].health = world.fighters[1].stats.max_health;
            world.fighters[1].stance = Stance::Ready;
        }
        world.field_arrows.clear();
    }
    100.0 * hits as f32 / loosed as f32
}
