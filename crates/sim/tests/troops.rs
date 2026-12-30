//! M4: the first three troops. Numbers are the design's starting values, with
//! M3's tuning as the baseline they scale from; nothing here is tuned to a band.

use glam::Vec2;
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::troops::{Order, TroopKind, troop};
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, kind: TroopKind, x: f32, y: f32) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.2,
        pos: Vec2::new(x, y),
        stands: false,
        troop: kind,
        order: None,
        fire_anyway: false,
    }
}

fn world(spawns: Vec<Spawn>) -> World {
    let scenario = Scenario {
        name: "test".into(),
        spawns,
        player: None,
        stalemate_draw: true,
    };
    World::new(&scenario, Tuning::default(), 7)
}

/// Steps with the archer (id 0) shooting flat at whoever is in front, the rest
/// holding guard, until `steps` pass.
fn shoot_at(world: &mut World, steps: u32) {
    let mut events = Vec::new();
    for step in 0..steps {
        let commands: Vec<Command> = world
            .fighters
            .iter()
            .map(|f| {
                if f.id == FighterId(0) {
                    Command {
                        face: Vec2::X,
                        shoot_pressed: step == 0,
                        ..Command::default()
                    }
                } else {
                    Command {
                        face: Vec2::NEG_X,
                        guard: true,
                        ..Command::default()
                    }
                }
            })
            .collect();
        world.step(&commands, &mut events);
    }
}

#[test]
fn the_three_types_carry_the_design_numbers() {
    let shield = troop(TroopKind::Shield);
    assert_eq!((shield.health, shield.guard), (100.0, 150.0));
    assert_eq!(shield.guard_arc_deg, 160.0);
    assert!(shield.guard_stops_arrows);
    assert_eq!(shield.walk_speed, 2.4);
    assert_eq!((shield.quick_health, shield.quick_guard), (15.0, 20.0));
    assert_eq!(shield.heavy, Some((25.0, 35.0)));
    assert!(shield.bow.is_none());

    let warrior = troop(TroopKind::Warrior);
    assert_eq!((warrior.health, warrior.guard), (100.0, 100.0));
    assert_eq!(warrior.guard_arc_deg, 120.0);
    assert!(!warrior.guard_stops_arrows);
    assert_eq!(warrior.walk_speed, 3.0);
    assert_eq!((warrior.quick_health, warrior.quick_guard), (25.0, 25.0));
    // M3's tuning wins over the design table's 50/60 where they differ.
    assert_eq!(warrior.heavy, Some((50.0, 60.0)));

    let archer = troop(TroopKind::Archer);
    assert_eq!((archer.health, archer.guard), (80.0, 60.0));
    assert_eq!(archer.heavy, None);
    let bow = archer.bow.expect("archers carry a bow");
    assert_eq!(bow.arrows, 20);
    assert_eq!(bow.damage, 25.0);
    assert_eq!(bow.guard_damage, 5.0);
}

#[test]
fn a_shields_guard_stops_an_arrow_and_a_warriors_does_not() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    let shield = &w.fighters[1];
    assert_eq!(shield.health, 100.0, "the arrow reached health");
    assert!(shield.guard < 150.0 && shield.guard >= 145.0, "guard {}", shield.guard);

    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 0.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    assert_eq!(w.fighters[1].health, 75.0);
}

#[test]
fn a_friendly_arrow_does_half_damage_and_is_counted() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Blue, TroopKind::Warrior, 0.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 30.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    assert_eq!(w.fighters[1].health, 87.5);
    assert_eq!(w.friendly_hits, vec![(FighterId(0), FighterId(1))]);
}

#[test]
fn arrows_run_out() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    let mut events = Vec::new();
    for _ in 0..(20 * 160) {
        let commands = vec![
            Command { face: Vec2::X, shoot_pressed: true, ..Command::default() },
            Command { face: Vec2::NEG_X, guard: true, ..Command::default() },
        ];
        world_step(&mut w, &commands, &mut events);
    }
    assert_eq!(w.fighters[0].arrows_left, 0);
    assert!(w.projectiles.is_empty());
}

fn world_step(w: &mut World, commands: &[Command], events: &mut Vec<sim::combat::Event>) {
    w.step(commands, events);
}

#[test]
fn an_archer_ai_holds_fire_with_a_friend_in_the_lane() {
    // Friend between archer and enemy: no shot while holding fire (the default).
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Blue, TroopKind::Warrior, -5.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 0.0, 0.0),
    ]);
    w.fighters[1].stands = true;
    w.fighters[2].stands = true;
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    for _ in 0..300 {
        driver.step(&mut w, Command::default(), &mut events);
    }
    // It may sidestep to a clear lane and shoot then; it must never hit the friend.
    assert!(w.friendly_hits.is_empty(), "{:?}", w.friendly_hits);
    assert_eq!(w.fighters[1].health, 100.0);
}

#[test]
fn orders_hold_advance_and_fall_back_move_a_type() {
    for (order, sign) in [(Order::Advance, 1.0), (Order::FallBack, -1.0)] {
        let mut w = world(vec![
            spawn(Side::Blue, TroopKind::Warrior, -12.0, 0.0),
            spawn(Side::Red, TroopKind::Shield, 12.0, 0.0),
        ]);
        w.fighters[1].stands = true;
        w.set_order(Side::Blue, TroopKind::Warrior, order);
        let mut driver = Driver::new(&w, 7);
        let mut events = Vec::new();
        for _ in 0..120 {
            driver.step(&mut w, Command::default(), &mut events);
        }
        assert!(
            (w.fighters[0].pos.x + 12.0) * sign > 2.0,
            "{order:?} left them at {}",
            w.fighters[0].pos.x
        );
    }
    // Hold: a warrior who would chase stays near where they started.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Warrior, -12.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 12.0, 0.0),
    ]);
    w.fighters[1].stands = true;
    w.set_order(Side::Blue, TroopKind::Warrior, Order::Hold);
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    for _ in 0..300 {
        driver.step(&mut w, Command::default(), &mut events);
    }
    assert!(w.fighters[0].pos.x < -8.0, "held warrior chased to {}", w.fighters[0].pos.x);
    assert_ne!(w.fighters[0].stance, Stance::Down);
}
