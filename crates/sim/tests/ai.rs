//! The opponent: what it may know, and what it does with it.

use std::collections::BTreeMap;

use glam::{Vec2, vec2};
use sim::ai::{self, Intent, Mind};
use sim::combat::Event;
use sim::command::Command;
use sim::driver::Driver;
use sim::fight;
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::scenario::{self, Scenario, Spawn};
use sim::tuning::Tuning;
use sim::world::World;

/// The AI under test.
const AI: FighterId = FighterId(0);
/// The fighter the test drives.
const FOE: FighterId = FighterId(1);

fn world(skill: f32, distance: f32, seed: u64) -> World {
    let spawn = |side, ai_skill, x| Spawn {
        side,
        level: 1,
        ai_skill,
        pos: vec2(x, 0.0),
    };
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: vec![
            spawn(Side::Blue, skill, 0.0),
            spawn(Side::Red, 0.5, distance),
        ],
        player: None,
    };
    World::new(&scenario, Tuning::default(), seed)
}

/// Turns toward the AI and does `then`.
fn facing_ai(w: &World, then: Command) -> Command {
    let between = w.fighters[0].pos - w.fighters[1].pos;
    Command {
        face: between,
        ..then
    }
}

/// Runs `steps` steps with `foe` driving the other fighter. Returns every event.
fn play(
    w: &mut World,
    driver: &mut Driver,
    steps: u32,
    mut foe: impl FnMut(&World) -> Command,
) -> Vec<Event> {
    driver.possessed = Some(FOE);
    let mut events = Vec::new();
    for _ in 0..steps {
        let command = foe(w);
        events.extend(driver.step(w, command));
    }
    events
}

/// The AI's command for each step against a foe who does what `foe` says, told the
/// steps since `start`.
fn ai_commands(seed: u64, start: u32, foe: fn(u32) -> Command) -> Vec<Command> {
    // Out of the reach of both attacks, but near enough that it has choices to make.
    let mut w = world(1.0, 2.3, seed);
    let mut mind = Mind::new(seed, AI);
    (0u32..60)
        .map(|step| {
            let command = ai::decide(&w, AI, &mut mind);
            let theirs = step.checked_sub(start).map_or_else(Command::default, foe);
            w.step(&BTreeMap::from([(AI, command), (FOE, theirs)]));
            // Held where it started, or it would walk into reach and be hit.
            w.fighters[0].pos = Vec2::ZERO;
            command
        })
        .collect()
}

fn nothing(_: u32) -> Command {
    Command::default()
}

fn quick_at_0(step: u32) -> Command {
    Command {
        attack_pressed: step == 0,
        ..Command::default()
    }
}

fn heavy_at_0(step: u32) -> Command {
    Command {
        attack_held: true,
        ..quick_at_0(step)
    }
}

/// The two foes look the same until `apart` steps after their attacks start. Over 100
/// seeds, and every point of the AI's six step thinking cycle, the AI must ask the same
/// of its fighter for a further 15 steps, and somewhere after that stop doing so.
fn assert_blind_for_a_reaction(apart: u32, a: fn(u32) -> Command, b: fn(u32) -> Command) {
    let mut ever_differed = false;
    for seed in 0..100 {
        for start in 0..6 {
            let one = ai_commands(seed, start, a);
            let other = ai_commands(seed, start, b);
            let first = (0u32..)
                .zip(one.iter().zip(&other))
                .find(|(_, (x, y))| x != y);
            if let Some((first, _)) = first {
                ever_differed = true;
                let earliest = start + apart + 16;
                assert!(
                    first >= earliest,
                    "seed {seed}: the AI answered on step {first}, before step {earliest}"
                );
            }
        }
    }
    assert!(
        ever_differed,
        "the AI never answered, so this proves nothing"
    );
}

#[test]
fn cannot_react_faster_than_a_person() {
    assert_blind_for_a_reaction(0, nothing, quick_at_0);
}

#[test]
fn cannot_know_a_heavy_before_its_tell() {
    // They part at the tell, a quick wind-up's length after they start.
    assert_blind_for_a_reaction(14, quick_at_0, heavy_at_0);
}

#[test]
fn breaks_a_guard_that_never_drops() {
    let broke = (0..100)
        .filter(|&seed| {
            let mut w = world(0.5, 4.0, seed);
            let mut driver = Driver::new(&w, seed);
            let guard = Command {
                guard: true,
                ..Command::default()
            };
            play(&mut w, &mut driver, 1200, |w| facing_ai(w, guard))
                .iter()
                .any(|e| matches!(e, Event::GuardBroke { who: FOE, .. }))
        })
        .count();
    assert!(broke >= 90, "broke the guard in {broke} of 100 fights");
}

#[test]
fn sometimes_guards_before_a_quick_lands() {
    let blocked = (0..100)
        .filter(|&seed| {
            let mut w = world(1.0, 4.0, seed);
            let mut driver = Driver::new(&w, seed);
            play(&mut w, &mut driver, 600, |w| {
                let attack = w.fighters[1].stance == Stance::Ready
                    && w.fighters[1].pos.distance(w.fighters[0].pos) < 1.85;
                let walk = (w.fighters[0].pos - w.fighters[1].pos).normalize_or_zero();
                facing_ai(
                    w,
                    Command {
                        mv: walk,
                        attack_pressed: attack,
                        ..Command::default()
                    },
                )
            })
            .iter()
            .any(|e| {
                matches!(
                    e,
                    Event::Blocked {
                        who: AI,
                        kind: AttackKind::Quick,
                        ..
                    }
                )
            })
        })
        .count();
    assert!(blocked >= 1, "never blocked a quick in 100 fights");
}

#[test]
fn punishes_a_broken_guard() {
    for seed in 0..100 {
        let mut w = world(1.0, 2.5, seed);
        let mut driver = Driver::new(&w, seed);
        w.fighters[1].stance = Stance::Broken { left: 60 };
        let mut struck = false;
        for _ in 0..30 {
            play(&mut w, &mut driver, 1, |_| Command::default());
            struck |= matches!(driver.minds[0].intent, Intent::Strike | Intent::Punish);
        }
        assert!(struck, "seed {seed}: never went for the broken guard");
    }
}

#[test]
fn backs_off_when_exhausted() {
    for seed in 0..100 {
        let mut w = world(1.0, 2.0, seed);
        let mut driver = Driver::new(&w, seed);
        w.fighters[0].stamina = 10.0;
        let mut backed = 0;
        for _ in 0..30 {
            play(&mut w, &mut driver, 1, |_| Command::default());
            backed += u32::from(driver.minds[0].intent == Intent::BackOff);
        }
        // A wrong choice now and then is allowed; at full skill, 5 in 100.
        assert!(
            backed >= 18,
            "seed {seed}: backed off on {backed} of 30 steps"
        );
    }
}

#[test]
fn possessed_fighter_obeys_only_the_player() {
    let mut w = world(1.0, 3.0, 1);
    let mut driver = Driver::new(&w, 1);
    driver.possessed = Some(AI);
    for _ in 0..600 {
        driver.step(&mut w, Command::default());
        assert_eq!(w.fighters[0].pos, Vec2::ZERO);
        // Its foe may knock it about, but it starts nothing of its own.
        assert!(matches!(
            w.fighters[0].stance,
            Stance::Ready | Stance::Staggered { .. }
        ));
        // The other one is its AI's, and the player has no health to lose to it here.
        w.fighters[0].health = 100.0;
    }
    assert_ne!(w.fighters[1].pos, vec2(3.0, 0.0), "the AI never moved");
}

#[test]
fn full_ai_duel_is_repeatable() {
    let duel = scenario::by_name("duel").unwrap();
    for seed in 0..20 {
        let run = || {
            let mut w = World::new(&duel, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            while !w.is_over() && w.tick < fight::MAX_STEPS {
                driver.step(&mut w, Command::default());
            }
            (w.state_hash(), w.tick)
        };
        assert_eq!(run(), run(), "seed {seed}");
    }
}

#[test]
fn duel_always_ends() {
    let duel = scenario::by_name("duel").unwrap();
    for seed in 0..100 {
        let result = fight::run(&duel, &Tuning::default(), seed, 120 * 60);
        assert!(
            result.standing.contains(&0),
            "seed {seed}: both still up after {} steps",
            result.steps
        );
    }
}
