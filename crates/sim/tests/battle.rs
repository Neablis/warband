//! The whole-battle report: what it adds up, and what it may and may not name.

use glam::Vec2;
use sim::battle::{self, Fought, Odd, Report};
use sim::combat::{Caught, Event};
use sim::fight::{self, Control, Draw, FightResult};
use sim::fighter::{AttackKind, FighterId, Side};
use sim::policy::{Played, Player};
use sim::scenario_file::ScenarioFile;
use sim::trace::{Entrant, StepView, Timed, Trace};
use sim::tuning::Tuning;

/// `count` a side in mirrored lines.
#[expect(clippy::expect_used, reason = "a test helper")]
fn mirror(count: u16) -> ScenarioFile {
    ScenarioFile::from_ron(&format!(
        "(version: 1, player: Some((group: \"blue\", slot: 1)), groups: [\
         (id: \"blue\", side: Blue, count: {count}, at: (-3.0, 0.0)),\
         (id: \"red\", side: Red, count: {count}, at: (3.0, 0.0))])"
    ))
    .expect("a scenario")
}

fn jobs(jobs: usize) -> Control {
    Control {
        jobs,
        ..Control::default()
    }
}

fn report(file: &ScenarioFile, fights: u32, threads: usize) -> Report {
    battle::run(file, &Tuning::default(), 1, fights, &jobs(threads))
}

/// A trace of fighters with 100 health, one level and side each, and these blows
/// as (tick, by, on, amount).
fn made_up(fighters: &[(Side, u8)], blows: &[(u32, u32, u32, f32)]) -> Trace {
    let mut trace = Trace::default();
    trace.fighters = (0..)
        .zip(fighters)
        .map(|(id, &(side, level))| Entrant {
            id: FighterId(id),
            side,
            level,
            ai_skill: 0.2,
            start: Vec2::ZERO,
            max_health: 100.0,
            absent: false,
            group: None,
        })
        .collect();
    trace.events = blows
        .iter()
        .map(|&(tick, by, who, amount)| Timed {
            tick,
            event: Event::Hurt {
                who: FighterId(who),
                by: FighterId(by),
                kind: AttackKind::Quick,
                amount,
                caught: Caught::Open,
            },
        })
        .collect();
    trace
}

fn ended(winner: Option<Side>, steps: u32) -> FightResult {
    FightResult {
        winner,
        draw: winner.is_none().then_some(Draw::TimeUp),
        steps,
        standing: [0, 0],
        state_hash: 0,
    }
}

const BLUE: (Side, u8) = (Side::Blue, 1);
const RED: (Side, u8) = (Side::Red, 1);

#[test]
fn two_mirrored_sides_bring_equal_input() {
    let report = report(&mirror(10), 5, 1);
    let [blue, red] = report.sides;
    assert_eq!((blue.fighters, blue.points), (10.0, 10.0));
    assert_eq!((red.fighters, red.points), (10.0, 10.0));
    assert!((blue.skill - red.skill).abs() < 1e-6);
    let names: Vec<&str> = report.groups.iter().map(|g| g.0.as_str()).collect();
    assert_eq!(names, ["blue", "red"]);
    assert_eq!(report.levels.len(), 1);
    assert!((report.levels[0].1.points - 20.0).abs() < 1e-6);
}

#[test]
fn a_mirror_match_names_nobody_over_400_seeds() {
    let report = report(&mirror(10), 400, 4);
    assert_eq!(report.fights, 400);
    assert_eq!(report.odd, []);
}

/// Real fights, with one fighter's blows made ten times as heavy in the record.
#[test]
fn a_fighter_given_ten_times_the_damage_is_named() {
    let file = mirror(10);
    let tuning = Tuning::default();
    let strong = FighterId(13);
    let fights: Vec<Fought> = (1..=100)
        .map(|seed| {
            let (result, mut trace) = Trace::of(&file, &tuning, seed, fight::MAX_STEPS);
            for timed in &mut trace.events {
                if let Event::Hurt { by, amount, .. } = &mut timed.event
                    && *by == strong
                {
                    *amount *= 10.0;
                }
            }
            Fought::of(seed, &result, &trace)
        })
        .collect();
    let report = Report::of(&fights, &[]);
    let named: Vec<FighterId> = report
        .odd
        .iter()
        .filter(|a| matches!(a.odd, Odd::OftenBest { .. }))
        .map(|a| a.fighter)
        .collect();
    assert_eq!(named, [strong], "{:?}", report.odd);
    let seed = report.odd[0].seed;
    let watch = fights.iter().find(|f| f.seed == seed).expect("that fight");
    let most = fights
        .iter()
        .map(|f| f.fighters[13].output)
        .fold(0.0, f32::max);
    assert!((watch.fighters[13].output - most).abs() < 1e-6);
}

/// One fight in 200 where one of ten did all the work.
#[test]
fn a_fight_far_beyond_the_others_is_named_with_its_seed() {
    let file = mirror(10);
    let tuning = Tuning::default();
    let mut fights: Vec<Fought> = (1..=200)
        .map(|seed| {
            let (result, trace) = Trace::of(&file, &tuning, seed, fight::MAX_STEPS);
            Fought::of(seed, &result, &trace)
        })
        .collect();
    let before = Report::of(&fights, &[]);
    assert_eq!(before.odd, []);
    for (i, f) in fights[76].fighters.iter_mut().enumerate().take(10) {
        f.output = if i == 6 { 9.0 } else { 0.0 };
    }
    let report = Report::of(&fights, &[]);
    let [only] = report.odd[..] else {
        panic!("{:?}", report.odd);
    };
    assert!(matches!(only.odd, Odd::Standout { .. }), "{only:?}");
    assert_eq!((only.fighter, only.seed), (FighterId(6), 77));
    let top = report.top.expect("a top fighter");
    assert_eq!(top.seed, 77);
    assert!(top.median < top.p99 && top.p99 < top.most, "{top:?}");
}

#[test]
fn a_sides_output_is_the_points_the_other_side_lost() {
    let champion = ScenarioFile::from_ron(
        "(version: 1, groups: [\
         (id: \"a\", side: Blue, count: 1, levels: [9], skill: (0.8, 0.8), at: (-4.0, 0.0)),\
         (id: \"b\", side: Red, count: 12, levels: [1, 3], at: (3.0, 0.0),\
          shape: Column(files: 4, spacing: 1.2))])",
    )
    .expect("a scenario");
    let tuning = Tuning::default();
    for seed in 1..=8 {
        let mut trace = Trace::default();
        let mut lost = [0.0f32; 2];
        let mut watch = |view: &StepView<'_>| {
            trace.observe(view);
            lost = [0.0; 2];
            for (f, entrant) in view.world.fighters.iter().zip(&trace.fighters) {
                let share = (entrant.max_health - f.health) / entrant.max_health;
                lost[usize::from(f.side == Side::Red)] += share * entrant.points();
            }
        };
        let result = fight::run(&champion, &tuning, seed, fight::MAX_STEPS, Some(&mut watch));
        let report = Report::of(&[Fought::of(seed, &result, &trace)], &[]);
        let [blue, red] = report.sides;
        assert!(blue.output > 0.0 && red.output > 0.0, "seed {seed}");
        assert!((blue.output - lost[1]).abs() < 1e-3, "seed {seed}");
        assert!((red.output - lost[0]).abs() < 1e-3, "seed {seed}");
        assert_eq!((blue.own, red.own), (0.0, 0.0));
    }
}

/// Nothing hurts its own side yet. Arrows will.
#[test]
fn damage_to_its_own_side_is_counted_apart() {
    let trace = made_up(&[BLUE, BLUE, RED], &[(1, 0, 1, 40.0), (2, 0, 2, 30.0)]);
    let fought = Fought::of(1, &ended(None, 10), &trace);
    let report = Report::of(&[fought], &[]);
    let [blue, red] = report.sides;
    assert!((blue.own - 0.4).abs() < 1e-6, "{blue:?}");
    assert!((blue.output - 0.3).abs() < 1e-6, "{blue:?}");
    assert_eq!((red.output, red.own), (0.0, 0.0));
    assert_eq!(report.time_ups, 1);
}

/// Blue is ahead, then Red, then Blue for good from step 60 of 100.
#[test]
fn a_fight_tells_who_led_when_it_was_decided_and_what_was_left() {
    let trace = made_up(
        &[BLUE, BLUE, RED, RED],
        &[
            (10, 0, 2, 50.0),
            (20, 2, 0, 80.0),
            (60, 1, 2, 50.0),
            (100, 1, 3, 100.0),
        ],
    );
    let fought = Fought::of(1, &ended(Some(Side::Blue), 100), &trace);
    assert_eq!(fought.lead_changes, 2);
    assert_eq!(fought.decided, Some(0.6));
    let left = fought.winner_left.expect("a winner");
    assert!((left - 0.6).abs() < 1e-6, "{left}");
    // The same, seen from Red, which never leads after step 60.
    let drawn = Fought::of(1, &ended(None, 100), &trace);
    assert_eq!((drawn.decided, drawn.winner_left), (None, None));
}

/// Ahead from the first step, by the points it brought.
#[test]
fn a_fight_won_by_the_points_brought_was_decided_at_the_start() {
    let trace = made_up(&[(Side::Blue, 5), RED], &[(9, 0, 1, 100.0)]);
    let fought = Fought::of(1, &ended(Some(Side::Blue), 10), &trace);
    assert_eq!(fought.decided, Some(0.0));
}

fn anomalies(report: &Report, is: impl Fn(Odd) -> bool) -> Vec<(u32, u64)> {
    let found = report.odd.iter().filter(|a| is(a.odd));
    found.map(|a| (a.fighter.0, a.seed)).collect()
}

/// Against twelve the champion takes down less for each point than they do, and
/// the report says so without being told which is strong.
#[test]
fn a_level_that_returns_under_its_points_is_named() {
    let twelve = ScenarioFile::from_ron(
        "(version: 1, groups: [\
         (id: \"a\", side: Blue, count: 1, levels: [9], skill: (0.8, 0.8), at: (-4.0, 0.0)),\
         (id: \"b\", side: Red, count: 12, at: (3.0, 0.0),\
          shape: Column(files: 5, spacing: 1.2))])",
    )
    .expect("a scenario");
    let report = report(&twelve, 100, 4);
    let low = anomalies(&report, |odd| matches!(odd, Odd::Return { level: 9, .. }));
    assert_eq!(low.len(), 1, "{:?}", report.odd);
    assert_eq!(low[0].0, 0);
    let champion = report.places[0].all.returned().expect("points");
    let recruits = report.sides[1].returned().expect("points");
    assert!(champion < 0.8 * recruits, "{champion} {recruits}");
}

#[test]
fn a_place_left_out_of_most_fights_is_named() {
    let fighters = [BLUE, BLUE, RED];
    let fight = |seed, blows: &[(u32, u32, u32, f32)]| {
        let trace = made_up(&fighters, blows);
        Fought::of(seed, &ended(None, 10), &trace)
    };
    let both = [(1, 0, 2, 10.0), (2, 2, 1, 10.0)];
    let one = [(1, 0, 2, 10.0)];
    let missed = |odd| matches!(odd, Odd::Untouched { .. });
    let half = Report::of(&[fight(1, &both), fight(2, &one)], &[]);
    assert_eq!(anomalies(&half, missed), []);
    assert_eq!(half.places[1].untouched, 1);
    let most = Report::of(&[fight(1, &both), fight(2, &one), fight(3, &one)], &[]);
    assert_eq!(anomalies(&most, missed), [(1, 2)]);
}

#[test]
fn an_army_that_wins_more_as_one_colour_is_named() {
    let won = |seed, side, by, on| {
        let trace = made_up(&[BLUE, RED], &[(1, by, on, 100.0)]);
        Fought::of(seed, &ended(Some(side), 10), &trace)
    };
    let colour = |odd| matches!(odd, Odd::Colour { .. });
    // Blue wins whichever army it is, so the army that is Blue as written wins
    // only while it is Blue.
    let both: Vec<Fought> = (1..=20).map(|s| won(s, Side::Blue, 0, 1)).collect();
    let report = Report::of(&both, &both);
    let colours = report.colours.expect("swapped");
    assert_eq!((colours.as_blue, colours.as_red), (20, 0));
    assert_eq!(anomalies(&report, colour), [(0, 1)]);
    assert!(report.odd.iter().any(|a| a.odd
        == Odd::Colour {
            favours: Side::Blue
        }));
    // The same army wins in either colour.
    let red: Vec<Fought> = (1..=20).map(|s| won(s, Side::Red, 1, 0)).collect();
    let fair = Report::of(&both, &red);
    assert_eq!(anomalies(&fair, colour), []);
}

#[test]
fn draws_by_time_are_named_with_a_fight_to_watch() {
    let trace = made_up(&[BLUE, RED], &[(1, 1, 0, 10.0)]);
    let won = Fought::of(1, &ended(Some(Side::Red), 10), &trace);
    let drawn = Fought::of(2, &ended(None, 10), &trace);
    let report = Report::of(&[won, drawn], &[]);
    let timed = |odd| {
        odd == Odd::TimedOut {
            draw: Draw::TimeUp,
            fights: 1,
        }
    };
    assert_eq!(anomalies(&report, timed), [(1, 2)]);
}

#[test]
fn the_report_is_the_same_with_one_job_and_four() {
    let file = mirror(6);
    assert_eq!(report(&file, 40, 1), report(&file, 40, 4));
}

/// The slot is empty, so it brings nothing and is never the one left out.
#[test]
fn an_absent_player_counts_for_nothing() {
    let file = mirror(3);
    let played = Played(&file, Player::Absent);
    let report = battle::run(&played, &Tuning::default(), 1, 40, &jobs(1));
    let [blue, red] = report.sides;
    assert_eq!((blue.fighters, blue.points), (2.0, 2.0));
    assert_eq!((red.fighters, red.points), (3.0, 3.0));
    let ids: Vec<u32> = report.places.iter().map(|p| p.id.0).collect();
    assert_eq!(ids, [0, 2, 3, 4, 5]);
    let groups: Vec<&str> = report.places.iter().map(|p| p.group.as_str()).collect();
    assert_eq!(groups, ["blue", "blue", "red", "red", "red"]);
    let about_it = report.odd.iter().filter(|a| a.fighter == FighterId(1));
    assert_eq!(about_it.count(), 0, "{:?}", report.odd);
    assert!(report.top.is_some_and(|t| t.most.is_finite()));
}

/// A run cut short reports only on seeds fought both ways.
#[test]
fn a_report_cut_short_says_so() {
    let file = mirror(2);
    let control = Control {
        step_budget: Some(1),
        ..Control::default()
    };
    let report = battle::run(&file, &Tuning::default(), 7, 10, &control);
    assert_eq!(report.fights, 0);
    assert_eq!(report.stopped, Some(fight::Stopped::StepBudget));
    assert_eq!(report.first_seed, 7);
}

/// Seven of 40 for one place in twenty would happen to a place named alone about
/// three times in a thousand, but to one of twenty far more often.
#[test]
fn a_place_is_judged_as_one_of_many() {
    let fighters: Vec<(Side, u8)> = (0..20).map(|i| if i < 10 { BLUE } else { RED }).collect();
    // Place 3 is the best in `lucky` fights, and the others take turns.
    let fights = |lucky: u64| -> Vec<Fought> {
        (0..40u64)
            .map(|seed| {
                let other = (seed % 19) as u32;
                let by = if seed < lucky {
                    3
                } else {
                    other + u32::from(other >= 3)
                };
                let trace = made_up(&fighters, &[(1, by, (by + 10) % 20, 100.0)]);
                Fought::of(seed, &ended(None, 10), &trace)
            })
            .collect()
    };
    let best = |odd| matches!(odd, Odd::OftenBest { .. });
    let few = Report::of(&fights(7), &[]);
    assert_eq!(anomalies(&few, best), []);
    let many = Report::of(&fights(14), &[]);
    assert_eq!(anomalies(&many, best), [(3, 0)]);
}
