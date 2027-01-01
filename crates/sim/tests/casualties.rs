//! Who was killed, who was wounded, who ran: every soldier's record, and
//! that the beaten get off the field alive and on their feet.

use sim::casualties::{Decision, Fate, SoldierRecord, Tally};
use sim::combat::Event;
use sim::command::Command;
use sim::commander::AiCommander;
use sim::driver::Driver;
use sim::fighter::{FighterId, Side, Stance};
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

const FOREST: &str = include_str!("../../../content/scenarios/terrain-forest.ron");

fn forest() -> Result<World, String> {
    let scenario = ScenarioFile::from_ron(FOREST)?.expand(1);
    Ok(World::new(&scenario, Tuning::default(), 1))
}

fn steps(world: &mut World, driver: &mut Driver, count: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..count {
        driver.step(world, Command::default(), &mut events);
    }
    events
}

/// The fight of 2027-01-01: red holds the ring, blue never leaves its own
/// line, far from any enemy. They used to drop dead where they stood.
#[test]
fn an_army_that_loses_the_ring_runs_off_the_field_alive() {
    let mut world = forest().unwrap();
    let mut driver = Driver::new(&world, 1);
    world.objective_winner = Some(Side::Red);
    assert_eq!(world.decided_by(), Some(Decision::HeldGround));
    steps(&mut world, &mut driver, 60);
    let blue = |world: &World| Tally::of(&world.soldier_records(), Side::Blue);
    let soon = blue(&world);
    assert_eq!((soon.ran, soon.escaped), (18, 0), "gone within a second");

    steps(&mut world, &mut driver, 900);
    let after = blue(&world);
    assert_eq!((after.escaped, after.killed), (18, 0), "{after:?}");
    assert_eq!(after.broke, 0, "the flight of a beaten army is not nerve");
    let edge = world.terrain.as_ref().unwrap().bounds().0.x;
    let over = world
        .fighters
        .iter()
        .filter(|f| f.side == Side::Blue && f.pos.x < edge)
        .count();
    assert!(over >= 16, "only {over} of 18 ran off the edge");
}

#[test]
fn every_soldier_who_gets_away_is_told_once() {
    let mut world = forest().unwrap();
    let mut driver = Driver::new(&world, 1);
    world.objective_winner = Some(Side::Red);
    let events = steps(&mut world, &mut driver, 1000);
    let mut away: Vec<FighterId> = events
        .iter()
        .filter_map(|e| match e {
            Event::Escaped { who } => Some(*who),
            _ => None,
        })
        .collect();
    away.sort_unstable();
    assert_eq!(away, (0..18).map(FighterId).collect::<Vec<_>>());
}

/// A whole battle, both sides commanded: each record has to agree with the
/// events that made it, and every soldier is counted exactly once.
#[test]
fn the_records_agree_with_the_events_of_a_whole_battle() {
    let mut world = forest().unwrap();
    let mut driver = Driver::new(&world, 1);
    let mut commanders = [Side::Blue, Side::Red].map(AiCommander::new);
    let mut events = Vec::new();
    while !world.is_over() && world.tick < 7200 {
        for commander in &mut commanders {
            let orders = commander.decide(&world);
            commander.apply(&mut world, &orders);
        }
        driver.step(&mut world, Command::default(), &mut events);
    }
    let records = world.soldier_records();
    let count = |hit: &dyn Fn(&Event) -> bool| events.iter().filter(|e| hit(e)).count();
    let of = |hit: &dyn Fn(&SoldierRecord) -> usize| records.iter().map(hit).sum::<usize>();

    let fell = count(&|e| matches!(e, Event::Fell { .. }));
    assert!(fell > 0, "nobody was killed, so this proves nothing");
    let named = |r: &SoldierRecord| usize::from(matches!(r.fate, Fate::Killed { by: Some(_), .. }));
    assert_eq!(of(&named), fell);
    assert_eq!(
        of(&|r| usize::from(r.escaped())),
        count(&|e| matches!(e, Event::Escaped { .. }))
    );
    let hurt = count(&|e| matches!(e, Event::Hurt { .. }));
    assert_eq!(of(&|r| usize::from(r.hits_taken)), hurt);
    for side in [Side::Blue, Side::Red] {
        let tally = Tally::of(&records, side);
        assert_eq!(tally.total, 18);
        assert_eq!(tally.fighting + tally.ran + tally.killed, 18, "{tally:?}");
    }
}

#[test]
fn a_wounded_man_who_runs_is_both_and_a_dead_one_is_neither() {
    let mut world = forest().unwrap();
    world.fighters[0].health = 40.0;
    world.fighters[0].routed = true;
    world.fighters[1].health = 0.0;
    world.fighters[1].stance = Stance::Down;
    let records = world.soldier_records();
    assert!(records[0].wounded() && records[0].ran() && !records[0].killed());
    assert!(records[1].killed() && !records[1].wounded() && !records[1].ran());
    let tally = Tally::of(&records, Side::Blue);
    assert_eq!((tally.killed, tally.wounded, tally.ran), (1, 1, 1));
}
