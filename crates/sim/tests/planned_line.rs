//! What the command seat shows of a line before the soldiers are there: that
//! it is where they then stand, and that it says truly what the line stops.

use glam::Vec2;
use sim::command::Command;
use sim::company::{Anchor, SquadId, SquadOrder};
use sim::driver::Driver;
use sim::execution::dressed_slot;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World;

/// Ten shields before a 6 m pass through a ridge.
#[expect(clippy::expect_used, reason = "a test helper")]
fn at_the_pass() -> (World, SquadId) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let file = ScenarioFile::find(std::path::Path::new(folder), "shield-wall-pass");
    let scenario = file.expect("its file loads").expand(1);
    let world = World::new(&scenario, Tuning::default(), 1);
    let squad = world.squad_of(world.fighters[0].id).expect("a squad");
    (world, squad)
}

fn across_the_pass(width: f32) -> Anchor {
    Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width,
        shape: Default::default(),
    }
}

/// As `at_the_pass`, with the shields sent forward and so no wall.
fn advancing_at_the_pass() -> (World, SquadId) {
    let (mut world, squad) = at_the_pass();
    world.start_battle();
    world.issue_squad_order(squad, SquadOrder::Advance);
    let mut driver = Driver::new(&world, 1);
    while world.executed_order(squad) != Some(SquadOrder::Advance) {
        assert!(world.tick < 300, "the order never landed");
        driver.step(&mut world, Command::default(), &mut Vec::new());
    }
    (world, squad)
}

/// How far across `closed` reaches in one piece, from its low end to its high.
fn unbroken(closed: &[(Vec2, Vec2)]) -> Option<(f32, f32)> {
    let joined = closed.windows(2).all(|w| w[0].1.distance(w[1].0) < 0.01);
    let ys = || closed.iter().flat_map(|(a, b)| [a.y, b.y]);
    joined.then(|| {
        (
            ys().fold(f32::INFINITY, f32::min),
            ys().fold(f32::NEG_INFINITY, f32::max),
        )
    })
}

#[test]
fn a_wall_across_a_pass_is_shown_closed_from_rock_to_rock_and_a_loose_line_is_not() {
    let (mut world, squad) = advancing_at_the_pass();
    let loose = world.planned_line(squad, across_the_pass(6.0));
    assert!(loose.closed.is_empty(), "loose: {:?}", loose.closed);

    assert!(world.issue_squad_order(squad, SquadOrder::ShieldWall(true)));
    let wall = world.planned_line(squad, across_the_pass(6.0));
    let (low, high) = unbroken(&wall.closed).unwrap_or((0.0, 0.0));
    assert!(low <= -3.0 && high >= 3.0, "closed from {low} to {high}");

    // A wall drawn too short leaves a way round, and the bar stops with it.
    let short = world.planned_line(squad, across_the_pass(2.7));
    let (low, high) = unbroken(&short.closed).unwrap_or((-9.0, 9.0));
    assert!(low > -3.0 && high < 3.0, "closed from {low} to {high}");
}

#[test]
fn a_line_sent_somewhere_keeps_the_places_the_preview_showed() {
    for walled in [false, true] {
        let (mut world, squad) = advancing_at_the_pass();
        world.issue_squad_order(squad, SquadOrder::ShieldWall(walled));
        let anchor = Anchor {
            pos: Vec2::new(-4.0, 0.0),
            ..across_the_pass(5.4)
        };
        let shown = world.planned_line(squad, anchor);
        world.issue_squad_order(squad, SquadOrder::MoveTo(anchor));
        let mut driver = Driver::new(&world, 1);
        while world.executed_order(squad) != Some(SquadOrder::MoveTo(anchor)) {
            assert!(world.tick < 600, "the order never landed");
            driver.step(&mut world, Command::default(), &mut Vec::new());
        }
        // The walls of a step are formed before its orders land.
        driver.step(&mut world, Command::default(), &mut Vec::new());
        // Who takes which place depends on where they were.
        for (_, place) in &shown.places {
            let near = world.fighters[..10]
                .iter()
                .map(|f| dressed_slot(&world, f).distance(*place))
                .fold(f32::INFINITY, f32::min);
            assert!(near < 0.1, "wall {walled}: {place} is {near} m from any");
        }
    }
}

#[test]
fn placed_before_the_battle_they_stand_where_the_preview_put_them() {
    for walled in [false, true] {
        let (mut world, squad) = at_the_pass();
        // No longer on hold, so that only the order says if they are a wall.
        assert!(world.place_squad_before_battle(squad, across_the_pass(3.0)));
        world.issue_squad_order(squad, SquadOrder::ShieldWall(walled));
        let shown = world.planned_line(squad, across_the_pass(6.0));
        assert!(world.place_squad_before_battle(squad, across_the_pass(6.0)));
        for (who, place) in &shown.places {
            let f = world.fighters.iter().find(|f| f.id == *who);
            assert_eq!(f.map(|f| f.pos), Some(*place), "wall {walled}");
        }
        assert_eq!(world.standing_line(squad), shown, "wall {walled}");
    }
}

#[test]
fn shields_who_do_not_fit_in_a_pass_stand_behind_and_not_beyond_the_rocks() {
    let (mut world, squad) = at_the_pass();
    world.issue_squad_order(squad, SquadOrder::ShieldWall(true));
    for width in [6.0, 8.1] {
        let line = world.planned_line(squad, across_the_pass(width));
        assert_eq!(line.places.len(), 10);
        for (who, place) in &line.places {
            assert!(
                place.x <= 0.01 && place.y.abs() < 3.0,
                "{width} m: {who:?} is sent to {place}"
            );
        }
        let (low, high) = unbroken(&line.closed).unwrap_or((0.0, 0.0));
        assert!(low <= -3.0 && high >= 3.0, "closed from {low} to {high}");
    }
}

#[test]
fn shields_holding_as_a_wall_stay_one_when_a_line_is_drawn() {
    for started in [false, true] {
        let (mut world, squad) = at_the_pass();
        let anchor = Anchor {
            pos: Vec2::new(-4.0, 0.0),
            ..across_the_pass(5.4)
        };
        let shown = world.planned_line(squad, anchor);
        assert!(!shown.closed.is_empty(), "started {started}: shown loose");
        if started {
            world.start_battle();
            world.issue_squad_order(squad, SquadOrder::MoveTo(anchor));
        } else {
            assert!(world.place_squad_before_battle(squad, anchor));
        }
        assert!(
            world.ordered_shield_wall(squad),
            "started {started}: the wall is off"
        );
        let mut driver = Driver::new(&world, 1);
        for _ in 0..90 {
            driver.step(&mut world, Command::default(), &mut Vec::new());
        }
        assert_eq!(
            world.executed_order(squad),
            Some(SquadOrder::MoveTo(anchor))
        );
        let formed = world.fighters[..10].iter().filter(|f| f.wall.is_some());
        assert_eq!(formed.count(), 10, "started {started}");

        // Turned off it stays off, whatever is drawn next.
        world.issue_squad_order(squad, SquadOrder::ShieldWall(false));
        let next = across_the_pass(6.0);
        assert!(world.planned_line(squad, next).closed.is_empty());
        world.issue_squad_order(squad, SquadOrder::MoveTo(next));
        assert!(!world.ordered_shield_wall(squad));
    }
}

#[test]
fn a_wall_drawn_as_a_wedge_is_a_wedge() {
    let (mut world, squad) = at_the_pass();
    let wedge = Anchor {
        shape: sim::company::Formation::Wedge,
        ..across_the_pass(5.4)
    };
    assert!(world.planned_line(squad, wedge).closed.is_empty());
    world.start_battle();
    world.issue_squad_order(squad, SquadOrder::MoveTo(wedge));
    assert!(!world.ordered_shield_wall(squad));
}
