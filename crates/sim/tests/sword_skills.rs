//! The sword's six skills and the engine that runs them (`effects`): each by
//! what it does and where it stops, and nothing at all with another weapon in
//! hand. Fighters stand still but for the commands a test gives them.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "helpers of a test: a panic is a failing test"
)]

use std::sync::Arc;

use glam::Vec2;
use sim::ai::{Mind, decide};
use sim::combat::{Event, VerbState, VerbTuning, advance_verbs, apply_verb};
use sim::command::Command;
use sim::company::Verb;
use sim::fighter::{AttackKind, FighterId, Stance};
use sim::library::{Library, NextBlow};
use sim::scenario::by_name;
use sim::stats::examine;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const ME: usize = 0;

/// `n` fighters: the first with these skills and this weapon, facing the
/// others, who are warriors with none standing close ahead.
fn arena_with(tuning: Tuning, skills: &[&str], gear: TroopKind, others: usize) -> World {
    let mut scenario = by_name("duel").expect("built in");
    let mut first = scenario.spawns[0].clone();
    first.troop = gear;
    first.level = 7;
    first.skills = skills
        .iter()
        .map(|key| tuning.library.skills.id(key).expect("a skill"))
        .collect();
    let mut other = scenario.spawns[1].clone();
    other.troop = TroopKind::Warrior;
    other.level = 7;
    other.skills.clear();
    scenario.spawns = vec![first];
    scenario.spawns.resize(1 + others, other);
    let mut world = World::new(&scenario, tuning, 3);
    place(&mut world, ME, Vec2::ZERO, Vec2::X);
    for at in 1..=others {
        // Far off until a test wants them.
        place(
            &mut world,
            at,
            Vec2::new(30.0, 3.0 * at as f32),
            Vec2::NEG_X,
        );
    }
    world
}

fn arena(skills: &[&str]) -> World {
    arena_with(Tuning::default(), skills, TroopKind::Warrior, 1)
}

fn place(world: &mut World, at: usize, pos: Vec2, facing: Vec2) {
    let f = &mut world.fighters[at];
    (f.pos, f.prev_pos, f.facing) = (pos, pos, facing);
}

/// Puts `who` straight in front of the first fighter, healthy and ready.
fn ahead(world: &mut World, who: usize) {
    place(world, who, Vec2::new(1.2, 0.0), Vec2::NEG_X);
    let f = &mut world.fighters[who];
    f.stance = Stance::Ready;
    (f.health, f.guard, f.stamina) = (f.stats.max_health, f.stats.max_guard, f.stats.max_stamina);
}

fn step(world: &mut World, mine: Command, guarding: &[usize]) -> Vec<Event> {
    let mut commands = vec![Command::default(); world.fighters.len()];
    commands[ME] = mine;
    for &at in guarding {
        commands[at].guard = true;
    }
    let mut events = Vec::new();
    world.step(&commands, &mut events);
    events
}

fn rest(world: &mut World, steps: u32) {
    for _ in 0..steps {
        step(world, Command::default(), &[]);
    }
}

/// One swing from ready to ready, with those in `guarding` holding their
/// guard. The events of all its steps.
fn swing(world: &mut World, heavy: bool, guarding: &[usize]) -> Vec<Event> {
    let press = Command {
        attack_pressed: true,
        attack_held: heavy,
        ..Command::default()
    };
    let held = Command {
        attack_held: heavy,
        ..Command::default()
    };
    let mut events = step(world, press, guarding);
    for _ in 0..300 {
        if world.fighters[ME].stance == Stance::Ready {
            return events;
        }
        events.extend(step(world, held, guarding));
    }
    panic!("the swing never ended");
}

/// Steps from the press of a quick to its swing.
fn windup(world: &mut World) -> u32 {
    let press = Command {
        attack_pressed: true,
        ..Command::default()
    };
    let mut command = press;
    for at in 0..300 {
        let events = step(world, command, &[]);
        if events.iter().any(|e| matches!(e, Event::Swung { .. })) {
            return at;
        }
        command = Command::default();
    }
    panic!("no swing");
}

fn guard_lost(events: &[Event]) -> f32 {
    let lost: Vec<f32> = events
        .iter()
        .filter_map(|e| match *e {
            Event::Blocked { guard_lost, .. } => Some(guard_lost),
            _ => None,
        })
        .collect();
    assert_eq!(lost.len(), 1, "one blocked blow: {events:?}");
    lost[0]
}

fn damage(events: &[Event]) -> Vec<f32> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Hurt { amount, .. } => Some(amount),
            _ => None,
        })
        .collect()
}

/// A swing at a guard that holds, and what it took off it.
fn blocked(world: &mut World, heavy: bool) -> f32 {
    ahead(world, 1);
    world.fighters[1].guard = 500.0;
    world.fighters[ME].stamina = 100.0;
    guard_lost(&swing(world, heavy, &[1]))
}

/// A quick that breaks the other's guard.
fn break_guard(world: &mut World) {
    ahead(world, 1);
    world.fighters[1].guard = 1.0;
    let events = swing(world, false, &[1]);
    assert!(
        events.iter().any(|e| matches!(e, Event::GuardBroke { .. })),
        "{events:?}"
    );
}

#[test]
fn wide_swing_reaches_two_more_and_costs_twice_the_stamina() {
    let run = |skills: &[&str]| {
        let mut world = arena_with(Tuning::default(), skills, TroopKind::Warrior, 6);
        // Six within a heavy's reach and arc, no two overlapping.
        let spots = [
            (0.8, -0.37),
            (0.8, 0.37),
            (1.45, 0.0),
            (1.5, -0.75),
            (1.5, 0.75),
            (2.1, 0.36),
        ];
        for (at, (x, y)) in spots.into_iter().enumerate() {
            place(&mut world, at + 1, Vec2::new(x, y), Vec2::NEG_X);
        }
        let events = swing(&mut world, true, &[]);
        let spent = world.fighters[ME].stats.max_stamina - world.fighters[ME].stamina;
        (damage(&events).len(), spent, world.fighters[ME].stats)
    };
    let (hit, spent, plain) = run(&[]);
    let (wide_hit, wide_spent, wide) = run(&["WideSwing"]);
    assert_eq!((hit, wide_hit), (3, 5));
    let heavy = Tuning::default().heavy.stamina;
    assert_eq!(
        wide.heavy_splash_max_targets,
        plain.heavy_splash_max_targets + 2
    );
    // What was spent had begun to come back by the end of the swing, in both.
    assert!(
        (wide_spent - spent - heavy).abs() < 0.001,
        "{spent} then {wide_spent}"
    );
}

#[test]
fn heavy_hand_takes_thirty_more_from_a_guard_and_twenty_less_from_health() {
    let mut plain = arena(&[]);
    let mut hand = arena(&["HeavyHand"]);
    let (p, h) = (blocked(&mut plain, true), blocked(&mut hand, true));
    assert!((h - p - 30.0).abs() < 0.001, "guard {p} then {h}");
    // The limit: a quick is as it was.
    let (p, h) = (blocked(&mut plain, false), blocked(&mut hand, false));
    assert_eq!(p, h);
    ahead(&mut plain, 1);
    ahead(&mut hand, 1);
    let p = damage(&swing(&mut plain, true, &[]));
    let h = damage(&swing(&mut hand, true, &[]));
    assert!(
        (p[0] - h[0] - 20.0).abs() < 0.001,
        "health {p:?} then {h:?}"
    );
}

/// Stamina gained by felling each of `falls` in turn, over an unskilled twin
/// doing the same. `waits` are quiet steps before each fall.
fn gains(waits: &[u32]) -> Vec<f32> {
    let falls = waits.len();
    let mut plain = arena_with(Tuning::default(), &[], TroopKind::Warrior, falls);
    let mut keen = arena_with(Tuning::default(), &["Momentum"], TroopKind::Warrior, falls);
    waits
        .iter()
        .enumerate()
        .map(|(at, &wait)| {
            let after = |world: &mut World| {
                rest(world, wait);
                ahead(world, at + 1);
                world.fighters[at + 1].health = 1.0;
                world.fighters[ME].stamina = 30.0;
                let events = swing(world, false, &[]);
                assert!(
                    events.iter().any(|e| matches!(e, Event::Fell { .. })),
                    "{events:?}"
                );
                world.fighters[ME].stamina
            };
            let (p, k) = (after(&mut plain), after(&mut keen));
            ((k - p) * 1000.0).round() / 1000.0
        })
        .collect()
}

#[test]
fn momentum_gives_stamina_three_times_in_a_row_and_again_after_a_lull() {
    assert_eq!(gains(&[0, 0, 0, 0]), [15.0, 15.0, 15.0, 0.0]);
    assert_eq!(gains(&[0, 0, 0, 0, 300]), [15.0, 15.0, 15.0, 0.0, 15.0]);
}

/// How long after a fall the next one still counts as in the same row.
#[test]
fn momentum_counts_a_row_until_five_quiet_seconds() {
    // The fall is on a fixed step of a swing, so a wait is the gap less one swing.
    let mut world = arena(&[]);
    ahead(&mut world, 1);
    world.fighters[1].health = 1.0;
    let mut swing_steps = 0;
    let press = Command {
        attack_pressed: true,
        ..Command::default()
    };
    let mut command = press;
    while swing_steps == 0 || world.fighters[ME].stance != Stance::Ready {
        step(&mut world, command, &[]);
        command = Command::default();
        swing_steps += 1;
    }
    let short = 300 - swing_steps - 1;
    assert_eq!(gains(&[0, 0, 0, short])[3], 0.0);
    assert_eq!(gains(&[0, 0, 0, short + 1])[3], 15.0);
}

#[test]
fn press_makes_the_blow_after_a_blocked_quick_hit_a_guard_half_again_as_hard() {
    let mut world = arena(&["Press"]);
    let plain = blocked(&mut world, false);
    let next = blocked(&mut world, false);
    assert!((next - plain * 1.5).abs() < 0.001, "{plain} then {next}");
}

#[test]
fn press_runs_out_after_two_seconds() {
    // Steps between the blocked blow and the press of the next quick.
    let after = |steps: u32| {
        let mut world = arena(&["Press"]);
        ahead(&mut world, 1);
        world.fighters[1].guard = 500.0;
        let press = Command {
            attack_pressed: true,
            ..Command::default()
        };
        let mut command = press;
        let mut plain = None;
        while plain.is_none() {
            let events = step(&mut world, command, &[1]);
            plain = events.iter().find_map(|e| match *e {
                Event::Blocked { guard_lost, .. } => Some(guard_lost),
                _ => None,
            });
            command = Command::default();
        }
        for _ in 1..steps {
            step(&mut world, Command::default(), &[1]);
        }
        assert_eq!(world.fighters[ME].stance, Stance::Ready);
        blocked(&mut world, false) / plain.expect("blocked")
    };
    assert_eq!(after(120), 1.5);
    assert_eq!(after(121), 1.0);
}

/// Stamina gained on each of `steps` steps, from nearly none each time.
fn breath(world: &mut World, steps: u32) -> Vec<f32> {
    (0..steps)
        .map(|_| {
            world.fighters[ME].stamina = 10.0;
            world.fighters[ME].since_stamina_use = u16::MAX;
            step(world, Command::default(), &[]);
            ((world.fighters[ME].stamina - 10.0) * 1000.0).round() / 1000.0
        })
        .collect()
}

#[test]
fn second_wind_doubles_the_breath_for_ten_seconds_once_a_battle() {
    let mut world = arena(&["SecondWind"]);
    let full = world.fighters[ME].stats.max_health;
    world.fighters[ME].health = full * 0.25;
    let usual = breath(&mut world, 1)[0];
    assert!(usual > 0.0, "nothing comes back to double");
    assert_eq!(breath(&mut world, 1)[0], usual, "a quarter is not under it");
    world.fighters[ME].health = full * 0.2;
    let gained = breath(&mut world, 602);
    assert!((gained[0] - usual * 2.0).abs() < 0.002, "{}", gained[0]);
    assert!((gained[599] - usual * 2.0).abs() < 0.002, "{}", gained[599]);
    assert_eq!(gained[600], usual, "ten seconds are up");
    world.fighters[ME].health = full;
    breath(&mut world, 1);
    world.fighters[ME].health = full * 0.1;
    assert_eq!(breath(&mut world, 2), [usual, usual], "it happens once");
}

#[test]
fn follow_through_halves_the_next_wind_up_after_a_broken_guard() {
    let mut world = arena(&["FollowThrough"]);
    let usual = windup(&mut world);
    rest(&mut world, 60);
    break_guard(&mut world);
    place(&mut world, 1, Vec2::new(30.0, 0.0), Vec2::NEG_X);
    let quick = windup(&mut world);
    let full = u32::from(world.fighters[ME].stats.quick_windup);
    assert_eq!((usual, quick), (full, full.div_ceil(2)));
    // The limit: only the next one.
    rest(&mut world, 60);
    assert_eq!(windup(&mut world), usual);
}

#[test]
fn follow_through_runs_out_after_three_seconds() {
    let after = |steps: u32| {
        let mut world = arena(&["FollowThrough"]);
        ahead(&mut world, 1);
        world.fighters[1].guard = 1.0;
        let press = Command {
            attack_pressed: true,
            ..Command::default()
        };
        let mut command = press;
        loop {
            let events = step(&mut world, command, &[1]);
            command = Command::default();
            if events.iter().any(|e| matches!(e, Event::GuardBroke { .. })) {
                break;
            }
        }
        place(&mut world, 1, Vec2::new(30.0, 0.0), Vec2::NEG_X);
        rest(&mut world, steps - 1);
        windup(&mut world)
    };
    assert!(after(180) < after(181), "{} {}", after(180), after(181));
}

#[test]
fn a_heavy_can_still_be_held_for_while_following_through() {
    let mut world = arena(&["FollowThrough"]);
    break_guard(&mut world);
    ahead(&mut world, 1);
    let events = swing(&mut world, true, &[]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Swung {
                kind: AttackKind::Heavy,
                ..
            }
        )),
        "{events:?}"
    );
}

const SIX: [&str; 6] = [
    "WideSwing",
    "HeavyHand",
    "Momentum",
    "Press",
    "SecondWind",
    "FollowThrough",
];

/// A fight that gives every trigger its chance, and what is left of the first
/// fighter's sheet and pools.
fn script(skill: &[&str], gear: TroopKind) -> String {
    let mut world = arena_with(Tuning::default(), skill, gear, 3);
    let mut out = format!("{:?}", world.fighters[ME].stats);
    let full = world.fighters[ME].stats.max_health;
    world.fighters[ME].health = full * 0.2;
    // Blocked, then a broken guard, then a fall, then a heavy.
    for (who, guard, health, heavy) in [
        (1, 500.0, 100.0, false),
        (2, 0.5, 100.0, false),
        (3, 100.0, 0.5, false),
        (1, 500.0, 100.0, true),
    ] {
        ahead(&mut world, who);
        (world.fighters[who].guard, world.fighters[who].health) = (guard, health);
        let guarding: &[usize] = if health < 1.0 { &[] } else { &[who] };
        let events = swing(&mut world, heavy, guarding);
        let me = &world.fighters[ME];
        out += &format!("\n{events:?} {} {:?}", me.stamina, me.live);
        place(&mut world, who, Vec2::new(30.0, who as f32), Vec2::NEG_X);
    }
    out
}

#[test]
fn nothing_happens_with_a_shield_or_a_bow_in_hand() {
    for gear in [TroopKind::Shield, TroopKind::Archer] {
        let plain = script(&[], gear);
        for skill in SIX {
            assert_eq!(script(&[skill], gear), plain, "{skill} with {gear:?}");
        }
    }
    // The script is one that each of them changes with a sword.
    let plain = script(&[], TroopKind::Warrior);
    for skill in SIX {
        assert_ne!(script(&[skill], TroopKind::Warrior), plain, "{skill}");
    }
}

#[test]
fn a_person_and_the_ai_get_the_same_from_the_same_commands() {
    let run = |possessed| {
        let mut world = arena(&["Momentum", "FollowThrough", "HeavyHand"]);
        world.possessed = possessed;
        break_guard(&mut world);
        ahead(&mut world, 1);
        world.fighters[1].health = 1.0;
        swing(&mut world, false, &[]);
        (world.state_hash(), world.fighters[ME].stamina)
    };
    assert_eq!(run(Some(FighterId(0))), run(None));
}

#[test]
fn what_a_skill_remembers_is_part_of_the_state() {
    // Two falls a row apart: the same pools, but not the same count.
    let run = |skills: &[&str]| {
        let mut world = arena_with(Tuning::default(), skills, TroopKind::Warrior, 1);
        ahead(&mut world, 1);
        world.fighters[1].health = 1.0;
        swing(&mut world, false, &[]);
        world
    };
    let mut keen = run(&["Momentum"]);
    let before = keen.state_hash();
    keen.fighters[ME].effects = Default::default();
    assert_ne!(keen.state_hash(), before);
}

#[test]
fn the_guard_numbers_of_the_live_sheet_are_read_by_the_rules() {
    // No heavy stagger, on a heavy taken to the body and on one blocked hard.
    let staggered = |immune: bool, guarding: bool| {
        let mut world = arena(&[]);
        ahead(&mut world, 1);
        world.fighters[1].live.no_heavy_stagger = immune;
        let mut tuning = world.tuning.clone();
        tuning.stagger_threshold = 0.1;
        world.tuning = tuning;
        let guard: &[usize] = if guarding { &[1] } else { &[] };
        swing(&mut world, true, guard)
            .iter()
            .any(|e| matches!(e, Event::Staggered { .. }))
    };
    for guarding in [false, true] {
        assert!(staggered(false, guarding), "guarding {guarding}");
        assert!(!staggered(true, guarding), "guarding {guarding}");
    }

    // A guard that drains stamina instead, and breaks when that is gone.
    let stopped = |stamina: f32| {
        let mut world = arena(&[]);
        ahead(&mut world, 1);
        world.fighters[1].live.guard_to_stamina = Some(0.5);
        world.fighters[1].stamina = stamina;
        world.fighters[1].guard = 5.0;
        let events = swing(&mut world, false, &[1]);
        let broke = events.iter().any(|e| matches!(e, Event::GuardBroke { .. }));
        (broke, world.fighters[1].guard, events)
    };
    let (broke, guard, events) = stopped(100.0);
    assert!(!broke, "{events:?}");
    assert_eq!(guard, 5.0);
    let paid = events.iter().find_map(|e| match *e {
        Event::Blocked {
            guard_lost,
            stamina_lost,
            ..
        } => Some((guard_lost, stamina_lost)),
        _ => None,
    });
    let quick = Tuning::default().blocked_quick_stamina;
    let blow = blocked(&mut arena(&[]), false);
    assert_eq!(paid, Some((0.0, quick + blow * 0.5)));
    assert!(stopped(1.0).0);

    // Guard comes back faster.
    let regained = |share: f32| {
        let mut world = arena(&[]);
        world.fighters[1].guard = 10.0;
        world.fighters[1].live.guard_regen = share;
        rest(&mut world, 1);
        world.fighters[1].guard - 10.0
    };
    assert!(regained(1.0) > 0.0);
    assert!((regained(2.0) - regained(1.0) * 2.0).abs() < 0.001);
}

#[test]
fn shoves_read_the_live_sheet() {
    let shove = |set: &dyn Fn(&mut World)| {
        let mut world = arena(&[]);
        ahead(&mut world, 1);
        set(&mut world);
        let press = Command {
            shove_pressed: true,
            ..Command::default()
        };
        let mut command = press;
        for _ in 0..120 {
            let events = step(&mut world, command, &[]);
            command = Command::default();
            let pinned = world.fighters[1].pinned_left;
            if events
                .iter()
                .any(|e| matches!(e, Event::Pinned { .. } | Event::ShoveResisted { .. }))
            {
                return (pinned, world.fighters[ME].live.next_blow);
            }
        }
        panic!("no shove");
    };
    let usual = Tuning::default().pin_steps;
    assert_eq!(shove(&|_| {}).0, usual);
    assert_eq!(shove(&|w| w.fighters[1].live.no_shove = true).0, 0);
    let long = NextBlow {
        guard: 1.0,
        windup: 1.0,
        pin: Some(usual + 30),
        within: 60,
    };
    assert_eq!(
        shove(&|w| w.fighters[ME].live.next_blow = Some(long)),
        (usual + 30, None)
    );
    // A blade's blow leaves a waiting shove alone, and winds up as it would.
    let usual_windup = windup(&mut arena(&[]));
    let mut world = arena(&[]);
    world.fighters[ME].live.next_blow = Some(NextBlow {
        windup: 0.5,
        ..long
    });
    assert_eq!(windup(&mut world), usual_windup);
    rest(&mut world, 30);
    assert!(world.fighters[ME].live.next_blow.is_some());
}

/// The shipped book with one more shield skill at tier 3, and nothing else.
fn book_with(key: &str, effect: &str) -> Tuning {
    let row = format!(
        r#"(key: "{key}", name: "{key}", tree: "Wall", tier: 3, stage: Experimental,
        worth: 1.0, text: "test", effects: [{effect}]),"#
    );
    let skills = include_str!("../../../content/skills.ron")
        .replace("skills: [", &format!("skills: [{row}"));
    let growth = include_str!("../../../content/growth.ron");
    Tuning {
        library: Arc::new(Library::from_ron(&skills, growth).expect("test book")),
        ..Tuning::default()
    }
}

#[test]
fn a_trigger_on_my_own_block_fires_for_the_one_who_blocked() {
    let tuning = book_with(
        "Answer",
        "When(IBlocked(Quick), Me, NextBlow((pin: Some(90), within: 60)), Every)",
    );
    let mut world = arena_with(tuning, &["Answer"], TroopKind::Shield, 1);
    ahead(&mut world, 1);
    let guard = Command {
        guard: true,
        ..Command::default()
    };
    let attack = Command {
        guard: false,
        attack_pressed: true,
        ..Command::default()
    };
    for at in 0..60 {
        let mut events = Vec::new();
        let theirs = if at == 0 { attack } else { Command::default() };
        world.step(&[guard, theirs], &mut events);
        if events.iter().any(|e| matches!(e, Event::Blocked { .. })) {
            let waiting = world.fighters[ME].live.next_blow.expect("a shove waits");
            assert_eq!(waiting.pin, Some(90));
            assert_eq!(world.fighters[1].live.next_blow, None);
            return;
        }
    }
    panic!("nothing was blocked");
}

#[test]
fn a_while_effect_holds_only_while_its_condition_does() {
    let tuning = book_with(
        "Still",
        "While(StillBehindGuard(30), Me, Immune(HeavyStagger))",
    );
    let mut world = arena_with(tuning, &["Still"], TroopKind::Shield, 1);
    let guard = Command {
        guard: true,
        ..Command::default()
    };
    let immune = |world: &World| world.fighters[ME].live.no_heavy_stagger;
    for _ in 0..30 {
        step(&mut world, guard, &[]);
    }
    assert!(!immune(&world), "not still for long enough");
    for _ in 0..2 {
        step(&mut world, guard, &[]);
    }
    assert!(immune(&world));
    rest(&mut world, 2);
    assert!(!immune(&world), "the guard is down");
}

#[test]
fn two_limited_skills_keep_their_own_counts() {
    let mut world = arena(&["Momentum", "SecondWind"]);
    ahead(&mut world, 1);
    world.fighters[1].health = 1.0;
    swing(&mut world, false, &[]);
    // Momentum has counted one; Second Wind has not yet had its turn.
    world.fighters[ME].health = world.fighters[ME].stats.max_health * 0.2;
    rest(&mut world, 2);
    assert_eq!(world.fighters[ME].live.stamina_regen, 2.0);
}

#[test]
fn every_live_share_multiplies_its_own_number() {
    let tuning = book_with(
        "Shares",
        "While(StillBehindGuard(0), Me, Live(ArrowTaken, 0.5)),
         While(StillBehindGuard(0), Me, Live(GuardRegen, 3.0)),
         While(StillBehindGuard(0), Me, Live(GuardWalk, 1.5))",
    );
    let mut world = arena_with(tuning, &["Shares"], TroopKind::Shield, 1);
    let guard = Command {
        guard: true,
        ..Command::default()
    };
    for _ in 0..2 {
        step(&mut world, guard, &[]);
    }
    let live = world.fighters[ME].live;
    assert_eq!(
        (live.arrow_taken, live.guard_regen, live.guard_walk),
        (0.5, 3.0, 1.5)
    );
}

#[test]
fn press_works_on_a_heavy_too() {
    let mut world = arena(&["Press"]);
    let plain = blocked(&mut arena(&[]), true);
    blocked(&mut world, false);
    let next = blocked(&mut world, true);
    assert!((next - plain * 1.5).abs() < 0.001, "{plain} then {next}");
}

/// Steps from the press of a held heavy to its swing.
fn heavy_windup(world: &mut World) -> u32 {
    let mut command = Command {
        attack_pressed: true,
        attack_held: true,
        ..Command::default()
    };
    for at in 0..300 {
        let events = step(world, command, &[]);
        if let Some(kind) = events.iter().find_map(|e| match *e {
            Event::Swung { kind, .. } => Some(kind),
            _ => None,
        }) {
            assert_eq!(kind, AttackKind::Heavy);
            return at;
        }
        command.attack_pressed = false;
    }
    panic!("no swing");
}

#[test]
fn follow_through_halves_a_heavy_wind_up_too() {
    let mut world = arena(&["FollowThrough"]);
    break_guard(&mut world);
    place(&mut world, 1, Vec2::new(30.0, 0.0), Vec2::NEG_X);
    world.fighters[ME].stamina = 100.0;
    let full = f32::from(world.fighters[ME].stats.heavy_windup);
    assert_eq!(heavy_windup(&mut world), (full * 0.5).round() as u32);
}

/// A dash-strike at a raised guard with this waiting on the next blow: what it
/// took off the guard, and what still waits.
fn dash_at_a_guard(waiting: Option<NextBlow>) -> (f32, Option<NextBlow>) {
    let mut world = arena(&[]);
    ahead(&mut world, 1);
    world.fighters[1].stance = Stance::Guarding;
    world.fighters[1].guard = 500.0;
    world.fighters[ME].live.next_blow = waiting;
    let tuning = world.tuning.clone();
    let verbs = VerbTuning::default();
    let mut states = vec![VerbState::default(); world.fighters.len()];
    let mut events = Vec::new();
    apply_verb(
        &mut world.fighters,
        &mut states,
        FighterId(0),
        Verb::DashStrike { dir: Vec2::X },
        &tuning,
        &verbs,
        &mut events,
    )
    .expect("a dash");
    for _ in 0..verbs.dash_steps {
        advance_verbs(
            &mut world.fighters,
            &mut states,
            &tuning,
            &verbs,
            None,
            &mut events,
        );
    }
    (guard_lost(&events), world.fighters[ME].live.next_blow)
}

#[test]
fn a_dash_strike_is_the_next_blow_for_a_share_of_guard_damage() {
    let harder = NextBlow {
        guard: 1.5,
        windup: 1.0,
        pin: None,
        within: 60,
    };
    let (plain, _) = dash_at_a_guard(None);
    let (pressed, left) = dash_at_a_guard(Some(harder));
    assert!((pressed - plain * 1.5).abs() < 0.001, "{plain} {pressed}");
    assert_eq!(left, None);
    // It has no wind-up, and shoves nobody: those go on waiting.
    let quicker = NextBlow {
        guard: 1.0,
        windup: 0.5,
        ..harder
    };
    let shove = NextBlow {
        pin: Some(90),
        ..harder
    };
    for waits in [quicker, shove] {
        assert_eq!(dash_at_a_guard(Some(waits)), (plain, Some(waits)));
    }
}

#[test]
fn the_ai_starts_no_heavy_it_cannot_pay_for_with_wide_swing() {
    // The stamina it has when it first holds an attack for a heavy.
    let starts_at = |skills: &[&str], stamina: f32| {
        let mut world = arena(skills);
        // A small pool, so that the least a heavy takes is not yet spent out.
        world.fighters[ME].stats.max_stamina = 100.0;
        ahead(&mut world, 1);
        let mut mind = Mind::new(3, FighterId(0));
        (0..600).any(|_| {
            // Stepped, so that the guard is there to be seen.
            ahead(&mut world, 1);
            world.fighters[1].guard = 500.0;
            step(&mut world, Command::default(), &[1]);
            let me = &mut world.fighters[ME];
            (me.stance, me.health, me.stamina) = (Stance::Ready, me.stats.max_health, stamina);
            let command = decide(&world, FighterId(0), &mut mind, &mut [0, 0]);
            command.attack_pressed && command.attack_held
        })
    };
    let heavy = Tuning::default().heavy.stamina;
    assert!(starts_at(&[], heavy));
    assert!(!starts_at(&["WideSwing"], heavy * 2.0 - 1.0));
    assert!(starts_at(&["WideSwing"], heavy * 2.0));
}

#[test]
fn the_sheet_counts_wide_heavies_at_their_own_cost() {
    let line = |skills: &[&str]| {
        let world = arena(skills);
        let panel = examine(&world.fighters[ME], &world.tuning);
        let row = panel
            .groups
            .iter()
            .flat_map(|(_, lines)| lines)
            .find(|line| line.label == "stamina")
            .expect("a stamina line");
        (row.plain.clone(), world.fighters[ME].stats.max_stamina)
    };
    let heavy = Tuning::default().heavy.stamina;
    for (skills, cost) in [(&[][..], heavy), (&["WideSwing"][..], heavy * 2.0)] {
        let (plain, pool) = line(skills);
        assert_eq!(plain, format!("{} heavies in a row", (pool / cost).ceil()));
    }
}
