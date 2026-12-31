//! Movement and bodies, through the same `Command`s players and AI send.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use glam::{Vec2, vec2};
use sim::bodies::Grid;
use sim::command::{Command, orders};
use sim::dice::Dice;
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, level: u8, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level,
        ai_skill: 0.5,
        pos,
        stands: false,
        troop: Default::default(),
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
    }
}

fn world_of(spawns: Vec<Spawn>) -> World {
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
    };
    World::new(&scenario, Tuning::default(), 1)
}

/// Two level 1 fighters facing each other on the x axis.
fn duel_at(distance: f32) -> World {
    world_of(vec![
        spawn(Side::Blue, 1, vec2(0.0, 0.0)),
        spawn(Side::Red, 1, vec2(distance, 0.0)),
    ])
}

fn only(id: u32, command: Command) -> Vec<Command> {
    orders([(FighterId(id), command)])
}

fn none() -> Vec<Command> {
    Vec::new()
}

fn walk(mv: Vec2) -> Command {
    Command {
        mv,
        ..Command::default()
    }
}

/// How far fighter 0 gets in a second.
fn metres_in_a_second(w: &mut World, command: Command) -> f32 {
    let start = w.fighters[0].pos;
    for _ in 0..60 {
        w.step(&only(0, command), &mut Vec::new());
    }
    w.fighters[0].pos.distance(start)
}

#[test]
fn walks_at_tuned_speed() {
    let mut w = duel_at(10.0);
    let moved = metres_in_a_second(&mut w, walk(vec2(0.0, 1.0)));
    assert!((moved - 3.0).abs() < 0.05, "moved {moved}");
}

#[test]
fn diagonal_is_not_faster() {
    let mut w = duel_at(10.0);
    let moved = metres_in_a_second(&mut w, walk(vec2(1.0, 1.0)));
    assert!((moved - 3.0).abs() < 0.05, "moved {moved}");
}

#[test]
fn a_move_that_is_not_a_number_is_ignored() {
    let mut w = duel_at(10.0);
    let moved = metres_in_a_second(&mut w, walk(vec2(f32::NAN, 1.0)));
    assert_eq!(moved, 0.0);
    assert!(w.fighters[0].pos.is_finite());
}

#[test]
fn stance_decides_speed() {
    let forward = vec2(0.0, 1.0);
    let dodge = vec2(1.0, 0.0);
    let kind = AttackKind::Quick;
    let stances = [
        Stance::Ready,
        Stance::Guarding,
        Stance::WindUp { kind, elapsed: 0 },
        Stance::Active { kind, left: 200 },
        Stance::Recovery { left: 200 },
        Stance::Staggered { left: 200 },
        Stance::Dodging {
            dir: dodge,
            left: 200,
        },
        Stance::Broken { left: 200 },
        Stance::Down,
    ];
    for stance in stances {
        // Metres a second.
        let velocity = match stance {
            Stance::Ready => forward * 3.0,
            Stance::Guarding | Stance::WindUp { .. } => forward * 1.5,
            Stance::Dodging { .. } => dodge * 7.0,
            Stance::Active { .. }
            | Stance::Recovery { .. }
            | Stance::Staggered { .. }
            | Stance::Drawing { .. }
            | Stance::Broken { .. }
            | Stance::Down => Vec2::ZERO,
        };
        let mut w = duel_at(10.0);
        w.fighters[0].stance = stance;
        let command = Command {
            guard: stance == Stance::Guarding,
            ..walk(forward)
        };
        w.step(&only(0, command), &mut Vec::new());
        let moved = w.fighters[0].pos;
        assert!(
            moved.distance(velocity / 60.0) < 1e-5,
            "{stance:?} moved {moved}"
        );
    }
}

#[test]
fn stance_decides_turning() {
    let kind = AttackKind::Quick;
    let stances = [
        Stance::Ready,
        Stance::Guarding,
        Stance::WindUp { kind, elapsed: 0 },
        Stance::Active { kind, left: 200 },
        Stance::Recovery { left: 200 },
        Stance::Staggered { left: 200 },
        Stance::Dodging {
            dir: vec2(1.0, 0.0),
            left: 200,
        },
        Stance::Broken { left: 200 },
        Stance::Down,
    ];
    for stance in stances {
        let turns = match stance {
            Stance::Ready
            | Stance::Guarding
            | Stance::WindUp { .. }
            | Stance::Recovery { .. }
            | Stance::Drawing { .. }
            | Stance::Dodging { .. } => true,
            Stance::Active { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => false,
        };
        let mut w = duel_at(10.0);
        w.fighters[0].stance = stance;
        let before = w.fighters[0].facing;
        let command = Command {
            face: vec2(0.0, 1.0),
            guard: stance == Stance::Guarding,
            ..Command::default()
        };
        w.step(&only(0, command), &mut Vec::new());
        assert_eq!(w.fighters[0].facing != before, turns, "{stance:?}");
    }
}

#[test]
fn a_step_counts_itself_and_remembers_where_everyone_was() {
    let mut w = duel_at(10.0);
    w.step(&only(0, walk(vec2(0.0, 1.0))), &mut Vec::new());
    let before = w.fighters[0].pos;
    w.step(&only(0, walk(vec2(0.0, 1.0))), &mut Vec::new());
    assert_eq!(w.tick, 2);
    assert_eq!(w.fighters[0].prev_pos, before);
    assert_ne!(w.fighters[0].pos, before);
}

#[test]
fn the_fallen_do_not_turn() {
    let mut w = duel_at(10.0);
    w.fighters[0].stance = Stance::Down;
    let before = w.fighters[0].facing;
    let up = Command {
        face: vec2(0.0, 1.0),
        ..Command::default()
    };
    w.step(&only(0, up), &mut Vec::new());
    assert_eq!(w.fighters[0].facing, before);
}

#[test]
fn half_a_turn_takes_a_quarter_second() {
    let mut w = duel_at(10.0);
    let back = Command {
        face: vec2(-1.0, 0.0),
        ..Command::default()
    };
    for _ in 0..14 {
        w.step(&only(0, back), &mut Vec::new());
    }
    assert!(w.fighters[0].facing.distance(vec2(-1.0, 0.0)) > 0.1);
    w.step(&only(0, back), &mut Vec::new());
    w.step(&only(0, back), &mut Vec::new());
    assert!(w.fighters[0].facing.distance(vec2(-1.0, 0.0)) < 1e-4);
}

#[test]
fn an_exact_half_turn_always_goes_the_same_way() {
    let turned = |y: f32| {
        let mut w = duel_at(10.0);
        let command = Command {
            face: vec2(1.0, y),
            ..Command::default()
        };
        // Fighter 1 faces -x, where the two zeroes would turn opposite ways.
        w.step(&only(1, command), &mut Vec::new());
        w.fighters[1].facing
    };
    assert!(turned(0.0).distance(turned(-0.0)) < 1e-6);
}

#[test]
fn no_face_keeps_the_facing() {
    let mut w = duel_at(10.0);
    let before = w.fighters[0].facing;
    w.step(&only(0, Command::default()), &mut Vec::new());
    assert_eq!(w.fighters[0].facing, before);
}

#[test]
fn facing_is_locked_during_a_swing() {
    let mut w = duel_at(10.0);
    w.fighters[0].stance = Stance::Active {
        kind: AttackKind::Quick,
        left: 200,
    };
    let before = w.fighters[0].facing;
    let up = Command {
        face: vec2(0.0, 1.0),
        ..Command::default()
    };
    w.step(&only(0, up), &mut Vec::new());
    assert_eq!(w.fighters[0].facing, before);
}

#[test]
fn bodies_do_not_overlap() {
    let mut w = duel_at(0.5);
    for _ in 0..30 {
        w.step(&none(), &mut Vec::new());
    }
    assert!(w.fighters[0].pos.distance(w.fighters[1].pos) >= 0.69);
}

#[test]
fn overlapping_bodies_are_pushed_equally() {
    let mut w = duel_at(0.5);
    w.step(&none(), &mut Vec::new());
    let middle = (w.fighters[0].pos + w.fighters[1].pos) * 0.5;
    assert!(middle.distance(vec2(0.25, 0.0)) < 1e-5, "{middle}");
}

#[test]
fn identical_positions_separate_cleanly() {
    let mut w = duel_at(0.0);
    for _ in 0..60 {
        w.step(&none(), &mut Vec::new());
    }
    assert!(w.fighters.iter().all(|f| f.pos.is_finite()));
    assert!(w.fighters[0].pos.distance(w.fighters[1].pos) >= 0.69);
}

#[test]
fn a_crowd_walking_inward_comes_to_rest() {
    // The champion and twenty recruits, all pressing toward one point.
    let mut dice = Dice::new(11);
    let spawns = (0..21)
        .map(|_| {
            let pos = vec2(dice.range(-3.0, 3.0), dice.range(-3.0, 3.0));
            spawn(Side::Blue, 1, pos)
        })
        .collect();
    let mut w = world_of(spawns);
    for _ in 0..540 {
        w.step(&converge(&w), &mut Vec::new());
    }
    for step in 540..600 {
        w.step(&converge(&w), &mut Vec::new());
        for f in &w.fighters {
            // A walking step is 0.05 m.
            let moved = f.pos.distance(f.prev_pos);
            assert!(moved < 0.02, "step {step}: {:?} moved {moved}", f.id);
            for other in w.fighters.iter().filter(|o| o.id > f.id) {
                let apart = f.pos.distance(other.pos);
                assert!(apart > 0.5, "step {step}: centres {apart} apart");
            }
        }
    }
}

#[test]
fn five_hundred_pressing_together_do_not_thrash() {
    let mut dice = Dice::new(11);
    let spawns = (0..500)
        .map(|_| {
            let pos = vec2(dice.range(-10.0, 10.0), dice.range(-10.0, 10.0));
            spawn(Side::Blue, 1, pos)
        })
        .collect();
    let mut w = world_of(spawns);
    for _ in 0..540 {
        w.step(&converge(&w), &mut Vec::new());
    }
    for step in 540..600 {
        w.step(&converge(&w), &mut Vec::new());
        for f in &w.fighters {
            // A walking step.
            let moved = f.pos.distance(f.prev_pos);
            assert!(moved < 0.05, "step {step}: {:?} moved {moved}", f.id);
        }
    }
}

#[test]
fn a_pile_on_one_spot_is_not_thrown_apart() {
    let mut w = world_of(vec![spawn(Side::Blue, 1, Vec2::ZERO); 30]);
    for _ in 0..60 {
        w.step(&none(), &mut Vec::new());
        for f in &w.fighters {
            // Two body widths.
            let moved = f.pos.distance(f.prev_pos);
            assert!(moved < 1.4, "moved {moved}");
        }
    }
}

#[test]
fn the_fallen_do_not_collide() {
    let mut w = duel_at(0.2);
    w.fighters[1].stance = Stance::Down;
    for _ in 0..30 {
        w.step(&none(), &mut Vec::new());
    }
    assert_eq!(w.fighters[0].pos, vec2(0.0, 0.0));
    assert_eq!(w.fighters[1].pos, vec2(0.2, 0.0));
}

#[test]
fn a_side_with_no_one_standing_loses() {
    let mut w = duel_at(10.0);
    assert_eq!(w.winner(), None);
    assert!(!w.is_over());
    w.fighters[1].stance = Stance::Down;
    assert_eq!(w.winner(), Some(Side::Blue));
    assert!(w.is_over());
    w.fighters[0].stance = Stance::Down;
    assert_eq!(w.winner(), None);
}

#[test]
fn champion_has_four_times_the_health_but_equal_stamina() {
    let w = world_of(vec![spawn(Side::Blue, 9, Vec2::ZERO)]);
    let champion = &w.fighters[0];
    assert!((champion.health - 400.0).abs() < 1e-2);
    assert!((champion.guard - 400.0).abs() < 1e-2);
    assert_eq!(champion.stamina, 100.0);
}

#[test]
fn grid_matches_brute_force() {
    let mut dice = Dice::new(7);
    let spawns = (0..200)
        .map(|_| {
            let pos = vec2(dice.range(-10.0, 10.0), dice.range(-10.0, 10.0));
            spawn(Side::Blue, 1, pos)
        })
        .collect();
    let mut w = world_of(spawns);
    w.fighters[3].stance = Stance::Down;
    let grid = Grid::build(&w.fighters, 1.0);
    let mut found = 0;
    for query in 0..20 {
        // The first query stands on the fallen fighter.
        let pos = if query == 0 {
            w.fighters[3].pos
        } else {
            vec2(dice.range(-10.0, 10.0), dice.range(-10.0, 10.0))
        };
        let radius = dice.range(0.5, 4.0);
        let expected: Vec<FighterId> = w
            .fighters
            .iter()
            .filter(|f| f.stance != Stance::Down && f.pos.distance(pos) <= radius)
            .map(|f| f.id)
            .collect();
        let got: Vec<FighterId> = grid.near(pos, radius).collect();
        assert_eq!(got, expected, "at {pos} within {radius}");
        found += got.len();
    }
    assert!(found > 0);
}

#[test]
fn a_boundless_search_finds_everyone_promptly() {
    let w = duel_at(10.0);
    let grid = Grid::build(&w.fighters, 1.0);
    let (done, answer) = mpsc::channel();
    // On another thread, so that a search walking every square fails instead of hanging.
    thread::spawn(move || {
        let found = [1.0e9, f32::INFINITY].map(|radius| grid.near(Vec2::ZERO, radius).count());
        done.send(found)
    });
    assert_eq!(answer.recv_timeout(Duration::from_secs(10)), Ok([2, 2]));
}

/// Thirty fighters, to be walked at and turned toward the middle.
fn crowd() -> World {
    let mut dice = Dice::new(11);
    let spawns = (0..30)
        .map(|i| {
            let side = if i % 2 == 0 { Side::Blue } else { Side::Red };
            spawn(side, 1, vec2(dice.range(-3.0, 3.0), dice.range(-3.0, 3.0)))
        })
        .collect();
    world_of(spawns)
}

fn converge(w: &World) -> Vec<Command> {
    orders(w.fighters.iter().map(|f| {
        let inward = -f.pos;
        (
            f.id,
            Command {
                face: inward,
                ..walk(inward)
            },
        )
    }))
}

#[test]
fn same_seed_same_hash() {
    let mut a = crowd();
    let mut b = crowd();
    for step in 0..300 {
        let commands = converge(&a);
        a.step(&commands, &mut Vec::new());
        b.step(&commands, &mut Vec::new());
        assert_eq!(a.state_hash(), b.state_hash(), "step {step}");
    }
}

#[test]
fn the_hash_sees_any_change() {
    let base = duel_at(10.0).state_hash();
    let changed = |change: fn(&mut World)| {
        let mut w = duel_at(10.0);
        change(&mut w);
        w.state_hash()
    };
    assert_ne!(changed(|w| w.fighters[1].pos.x += 0.001), base);
    assert_ne!(changed(|w| w.fighters[1].pos.y += 0.001), base);
    assert_ne!(changed(|w| w.fighters[1].health -= 1.0), base);
    assert_ne!(changed(|w| w.fighters[1].stance = Stance::Guarding), base);
    assert_ne!(
        changed(|w| w.fighters[1].stance = Stance::Recovery { left: 3 }),
        changed(|w| w.fighters[1].stance = Stance::Recovery { left: 4 })
    );
    assert_ne!(changed(|w| w.tick += 1), base);
    assert_ne!(changed(|w| w.fighters[1].struck.push(FighterId(0))), base);
    assert_ne!(changed(|w| w.fighters[1].slipped.push(FighterId(0))), base);
    assert_ne!(changed(|w| w.fighters[1].recoil = 8), base);
    assert_ne!(changed(|w| w.fighters[1].target = Some(FighterId(0))), base);
    assert_ne!(changed(|w| w.fighters[1].knock.x = 0.1), base);
    assert_ne!(changed(|w| w.fighters[1].knock.y = 0.1), base);
    assert_ne!(changed(|w| w.fighters[1].knock_left = 3), base);
}
