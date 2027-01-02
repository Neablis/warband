//! The whole-battle report: what it adds up, and what it may and may not name.

use glam::Vec2;
use sim::battle::{self, Check, Fought, Odd, Report, Why};
use sim::combat::{Caught, Event};
use sim::fight::{self, Control, Draw, FightResult, Swapped};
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
         (id: \"blue\", side: Blue, count: {count}, order: Some(Advance), at: (-3.0, 0.0)),\
         (id: \"red\", side: Red, count: {count}, order: Some(Advance), at: (3.0, 0.0))])"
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
            worth: sim::power::points(level),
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

/// One block of seeds. Measured over many blocks, the share of mirror reports
/// (10 a side) naming anything was 4 of 200 at 100 fights, 1 of 50 at 400 and
/// none of 10 at 2000; 3, 6, 20 and 40 a side, and mixed levels, stayed as low.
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
    // Damage past a victim's health counts for nothing, so ten times the damage
    // makes it the best of its ten about one fight in four, against one in ten.
    let fights: Vec<Fought> = (1..=400)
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
         (id: \"a\", side: Blue, count: 1, order: Some(Advance), levels: [9], skill: (0.8, 0.8), at: (-4.0, 0.0),\
          abilities: Some((str: 99, dex: 10, con: 99, int: 10, wis: 10, cha: 20))),\
         (id: \"b\", side: Red, count: 12, order: Some(Advance), levels: [1, 3], at: (3.0, 0.0),\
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
/// the report says so without being told which is strong. That it is also the
/// best of everyone is no oddity: nobody there is like it.
#[test]
fn a_level_that_returns_under_its_points_is_named() {
    let twelve = ScenarioFile::from_ron(
        "(version: 1, groups: [\
         (id: \"a\", side: Blue, count: 1, order: Some(Advance), levels: [9], skill: (0.8, 0.8), at: (-4.0, 0.0),\
          abilities: Some((str: 99, dex: 10, con: 99, int: 10, wis: 10, cha: 20))),\
         (id: \"b\", side: Red, count: 12, order: Some(Advance), at: (3.0, 0.0),\
          shape: Column(files: 5, spacing: 1.2))])",
    )
    .expect("a scenario");
    let report = report(&twelve, 100, 4);
    let low = anomalies(&report, |odd| matches!(odd, Odd::Return { .. }));
    assert_eq!(low.len(), 1, "one line for the pair: {:?}", report.odd);
    assert_eq!(low[0].0, 0);
    let champion = report.places[0].all.returned().expect("points");
    let recruits = report.sides[1].returned().expect("points");
    assert!(champion < 0.8 * recruits, "{champion} {recruits}");
    let about_best = anomalies(&report, |odd| matches!(odd, Odd::OftenBest { .. }));
    assert!(about_best.iter().all(|a| a.0 != 0), "{:?}", report.odd);
    let (fighter, share, has_peer) = report.most_best.expect("a best");
    assert_eq!((fighter, has_peer), (FighterId(0), false));
    assert!(share > 0.5, "{share}");
}

/// The champion kills the one recruit, all there is, for a quarter of its
/// points. The recruit takes down more for each point, and could have.
#[test]
fn a_side_that_took_down_every_enemy_is_never_under() {
    let trace = made_up(
        // Level 26 is worth four recruits.
        &[(Side::Blue, 26), RED],
        &[(1, 1, 0, 12.5), (2, 0, 1, 100.0)],
    );
    let fights: Vec<Fought> = (1..=40)
        .map(|seed| Fought::of(seed, &ended(Some(Side::Blue), 10), &trace))
        .collect();
    let report = Report::of(&fights, &[]);
    let [champion, recruit] = report.sides.map(|s| s.returned().expect("points"));
    assert!(champion < 0.8 * recruit, "{champion} {recruit}");
    assert_eq!(anomalies(&report, |o| matches!(o, Odd::Return { .. })), []);
}

/// A level 11, worth two recruits, that takes its one man down one fight in five returns under the
/// recruit on average, but 30 such fights could easily be luck.
#[test]
fn a_level_is_not_named_on_luck() {
    let fight = |seed: u64| {
        let mut blows = vec![(1, 0, 1, 100.0 / 15.0)];
        if seed.is_multiple_of(5) {
            blows.push((2, 1, 0, 100.0));
        }
        let trace = made_up(&[BLUE, (Side::Red, 11)], &blows);
        Fought::of(seed, &ended(None, 10), &trace)
    };
    let report = Report::of(&(0..30).map(fight).collect::<Vec<_>>(), &[]);
    let [blue, red] = report.sides.map(|s| s.returned().expect("points"));
    assert!(red < 0.8 * blue, "{red} {blue}");
    assert_eq!(anomalies(&report, |o| matches!(o, Odd::Return { .. })), []);
}

/// Everything here would be named over 30 fights: the champion under its points,
/// and one of the recruits always the best of them.
#[test]
fn too_few_fights_are_not_judged_rather_than_clean() {
    let fighters = [(Side::Blue, 5), RED, RED];
    let trace = made_up(&fighters, &[(1, 1, 0, 25.0)]);
    let fights = |n: u64| -> Vec<Fought> {
        let fight = |seed| Fought::of(seed, &ended(None, 10), &trace);
        (0..n).map(fight).collect()
    };
    let few = Report::of(&fights(29), &fights(29));
    assert_eq!(few.odd, []);
    let needs: Vec<(Check, Why)> = few.unjudged.iter().map(|u| (u.check, u.why)).collect();
    assert_eq!(
        needs,
        [
            (Check::OftenBest, Why::Fewer(30)),
            (Check::Standout, Why::Fewer(100)),
            (Check::Return, Why::Fewer(30)),
            (Check::Untouched, Why::Fewer(30)),
            (Check::Colour, Why::Fewer(30)),
            (Check::TimedOut, Why::Fewer(30)),
        ]
    );
    let enough = Report::of(&fights(30), &fights(30));
    assert!(!enough.odd.is_empty());
}

/// Fights of ten a side whose best fighter did `ratio` times its side's average.
fn with_best_of(ratios: impl Iterator<Item = f32>) -> Vec<Fought> {
    let fighters: Vec<(Side, u8)> = (0..20).map(|i| if i < 10 { BLUE } else { RED }).collect();
    let trace = made_up(&fighters, &[]);
    (0u64..)
        .zip(ratios)
        .map(|(seed, ratio)| {
            let mut fought = Fought::of(seed, &ended(None, 10), &trace);
            for (i, f) in fought.fighters.iter_mut().take(10).enumerate() {
                f.output = if i == 0 { ratio } else { (10.0 - ratio) / 9.0 };
                f.in_contact = true;
            }
            fought
        })
        .collect()
}

/// Three fights in ten at 2.25, four at 2.5 and three at 2.75, and one at `last`.
fn usual_and_one(n: u32, last: f32) -> Report {
    let usual = (0..n - 1).map(|i| match i % 10 {
        0..3 => 2.25,
        3..7 => 2.5,
        _ => 2.75,
    });
    Report::of(&with_best_of(usual.chain([last])), &[])
}

fn standouts(report: &Report) -> usize {
    anomalies(report, |o| matches!(o, Odd::Standout { .. })).len()
}

/// The median is 2.5 and the middle half 0.5 wide, so over 100 fights the bar is
/// 2.5 + 0.5 * (2 + 0.75 ln 100) = 5.23, and over 2000 it is 6.35.
#[test]
fn the_bar_for_a_standout_rises_with_the_fights_compared() {
    assert_eq!(standouts(&usual_and_one(100, 5.1)), 0);
    assert_eq!(standouts(&usual_and_one(100, 5.4)), 1);
    assert_eq!(standouts(&usual_and_one(2000, 5.4)), 0);
    assert_eq!(standouts(&usual_and_one(2000, 6.5)), 1);
}

/// One man taking the only tenth of an enemy his side got is not domination.
#[test]
fn a_side_that_took_down_under_one_fighters_worth_has_no_best_fighter() {
    let run = |only: f32| {
        let usual = (0..101).map(|i| match i % 10 {
            0..3 => 2.25,
            3..7 => 2.5,
            _ => 2.75,
        });
        let mut fights = with_best_of(usual);
        for (i, f) in fights[100].fighters.iter_mut().enumerate().take(10) {
            f.output = if i == 6 { only } else { 0.0 };
        }
        standouts(&Report::of(&fights, &[]))
    };
    assert_eq!(run(0.9), 0);
    assert_eq!(run(1.0), 1);
}

/// Where best fighters vary this much the spread alone would put the bar past
/// 10, which is all that one of ten can do.
#[test]
fn one_fighter_doing_everything_is_named_however_wide_the_usual_spread() {
    let usual = (0..99).map(|i| match i % 10 {
        0..3 => 1.8,
        3..7 => 2.5,
        _ => 3.2,
    });
    let report = Report::of(&with_best_of(usual.chain([10.0])), &[]);
    assert_eq!(standouts(&report), 1, "{:?}", report.odd);
}

#[test]
fn total_domination_is_named_in_one_fight_in_200_and_in_one_in_20() {
    let file = mirror(10);
    let tuning = Tuning::default();
    let fights: Vec<Fought> = (1..=400)
        .map(|seed| {
            let (result, trace) = Trace::of(&file, &tuning, seed, fight::MAX_STEPS);
            Fought::of(seed, &result, &trace)
        })
        .collect();
    for every in [200, 20] {
        let mut planted = fights.clone();
        for fought in planted.iter_mut().step_by(every) {
            for (i, f) in fought.fighters.iter_mut().enumerate().take(10) {
                f.output = if i == 6 { 9.0 } else { 0.0 };
            }
        }
        let report = Report::of(&planted, &[]);
        let named: Vec<(u32, u32)> = report
            .odd
            .iter()
            .filter_map(|a| match a.odd {
                Odd::Standout { fights, .. } => Some((a.fighter.0, fights)),
                _ => None,
            })
            .collect();
        assert_eq!(named, [(6, 400 / every as u32)], "one in {every}");
    }
}

/// In a side of three, one doing everything happens without anything being odd.
#[test]
fn a_side_too_small_for_a_standout_is_not_judged() {
    let report = report(&mirror(3), 100, 4);
    assert_eq!(standouts(&report), 0);
    let small = report
        .unjudged
        .iter()
        .any(|u| (u.check, u.why) == (Check::Standout, Why::SmallSides));
    assert!(small, "{:?}", report.unjudged);
}

/// One starting place in ten is best of its peers in 18 fights in 100. Over 2000
/// fights that is far beyond chance, even for a place half again as good, and
/// still not twice its share. At 20 in 100 it is.
#[test]
fn a_place_a_little_ahead_of_its_peers_is_not_named() {
    let named = |lucky| {
        let report = Report::of(&one_often(2000, lucky, false), &[]);
        anomalies(&report, |o| matches!(o, Odd::OftenBest { .. })).len()
    };
    assert_eq!(named(360), 0);
    assert_eq!(named(400), 1);
}

/// Ten alike on Blue: place 3 is the best in `lucky` of the fights, and with
/// `tie` it shares one more. The other nine take turns at the rest.
fn one_often(fights: u64, lucky: u64, tie: bool) -> Vec<Fought> {
    let fighters: Vec<(Side, u8)> = (0..20).map(|i| if i < 10 { BLUE } else { RED }).collect();
    (0..fights)
        .map(|seed| {
            let other = (seed % 9) as u32;
            let by = if seed < lucky {
                3
            } else {
                other + u32::from(other >= 3)
            };
            let mut blows = vec![(1, by, 10, 50.0)];
            if tie && seed == lucky {
                blows = vec![(1, by, 10, 50.0), (1, 3, 11, 50.0)];
            }
            let trace = made_up(&fighters, &blows);
            Fought::of(seed, &ended(None, 10), &trace)
        })
        .collect()
}

/// Ten of 40 would happen to a place named alone about five times in a thousand,
/// but to one of ten far more often. A shared fight counts half: eleven and a
/// half is not yet twelve.
#[test]
fn a_place_is_judged_as_one_of_many() {
    let best = |odd| matches!(odd, Odd::OftenBest { .. });
    for (lucky, tie) in [(10, false), (11, true)] {
        let report = Report::of(&one_often(40, lucky, tie), &[]);
        assert_eq!(anomalies(&report, best), [], "{lucky} {tie}");
    }
    let many = Report::of(&one_often(40, 14, false), &[]);
    assert_eq!(anomalies(&many, best), [(3, 0)]);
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
    let run = |with_both: u64| {
        let fights: Vec<Fought> = (1..=40)
            .map(|seed| fight(seed, if seed <= with_both { &both } else { &one }))
            .collect();
        Report::of(&fights, &[])
    };
    let half = run(20);
    assert_eq!(anomalies(&half, missed), []);
    assert_eq!(half.places[1].untouched, 20);
    assert_eq!(anomalies(&run(10), missed), [(1, 11)]);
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
    let both: Vec<Fought> = (1..=30).map(|s| won(s, Side::Blue, 0, 1)).collect();
    let report = Report::of(&both, &both);
    let colours = report.colours.expect("swapped");
    assert_eq!((colours.as_blue, colours.as_red), (30, 0));
    assert_eq!(anomalies(&report, colour), [(0, 1)]);
    assert!(report.odd.iter().any(|a| a.odd
        == Odd::Colour {
            favours: Side::Blue
        }));
    // The same army wins in either colour.
    let red: Vec<Fought> = (1..=30).map(|s| won(s, Side::Red, 1, 0)).collect();
    let fair = Report::of(&both, &red);
    assert_eq!(anomalies(&fair, colour), []);
}

/// A draw in a hundred happens to even sides, so only more of them are odd.
#[test]
fn many_draws_by_time_are_named_with_a_fight_to_watch() {
    let trace = made_up(&[BLUE, RED], &[(1, 1, 0, 10.0)]);
    let run = |fights: u64, draws: u64| {
        let fights: Vec<Fought> = (1..=fights)
            .map(|seed| {
                let winner = (seed > draws).then_some(Side::Red);
                Fought::of(seed, &ended(winner, 10), &trace)
            })
            .collect();
        Report::of(&fights, &[])
    };
    let timed = |odd| matches!(odd, Odd::TimedOut { .. });
    assert_eq!(anomalies(&run(400, 1), timed), []);
    assert_eq!(anomalies(&run(40, 4), timed), [(1, 1)]);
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

/// A run cut short reports only on seeds fought both ways: here the budget lasts
/// for three fights, so one seed was fought only as written.
#[test]
fn a_report_cut_short_says_so() {
    let file = mirror(2);
    let tuning = Tuning::default();
    let steps = |seed, swapped: bool| {
        let (result, _) = if swapped {
            Trace::of(&Swapped(&file), &tuning, seed, fight::MAX_STEPS)
        } else {
            Trace::of(&file, &tuning, seed, fight::MAX_STEPS)
        };
        u64::from(result.steps)
    };
    let control = Control {
        step_budget: Some(steps(7, false) + steps(7, true) + steps(8, false)),
        ..Control::default()
    };
    let report = battle::run(&file, &tuning, 7, 10, &control);
    assert_eq!(report.fights, 1);
    assert_eq!(report.colours.map(|c| c.fights), Some(1));
    assert_eq!(report.stopped, Some(fight::Stopped::StepBudget));
    assert_eq!(report.first_seed, 7);
}

/// Blue is ahead by 1 point in 40 after the first blow, which decides nothing.
#[test]
fn a_lead_under_one_in_twenty_decides_nothing() {
    let trace = made_up(
        &[BLUE, BLUE, RED, RED],
        &[(10, 0, 2, 10.0), (60, 1, 2, 90.0)],
    );
    let fought = Fought::of(1, &ended(Some(Side::Blue), 100), &trace);
    assert_eq!(fought.decided, Some(0.6));
}

/// Ten a side with these levels in turn, mirrored.
#[expect(clippy::expect_used, reason = "a test helper")]
fn mixed_mirror(groups: &[(&str, u16, f32)]) -> ScenarioFile {
    let mut text = String::from("(version: 1, groups: [");
    for (side, x) in [("Blue", -1.0), ("Red", 1.0)] {
        for (i, (levels, count, at)) in groups.iter().enumerate() {
            text += &format!(
                "(id: \"{side}{i}\", side: {side}, count: {count}, order: Some(Advance), levels: [{levels}], \
                 at: ({:?}, 0.0)),",
                x * *at
            );
        }
    }
    ScenarioFile::from_ron(&(text + "])")).expect("a scenario")
}

/// Each side has one level 5 just behind nine recruits. The level 5 really
/// does return about as much per point as they do (measured 0.71 against
/// 0.69 over these seeds), which is over the 0.8 the report calls odd, so
/// naming it is a false alarm. Measured over seeds in blocks of 30 fights.
/// The level 5 stood 2 m behind the recruit front until warrior pace 4:
/// there the line engages and the fight is decided before it arrives, its
/// return falls to 0.65 of the recruits', and naming it is no false alarm.
#[test]
fn a_mirror_of_mixed_levels_raises_few_false_alarms_in_blocks_of_30() {
    let file = mixed_mirror(&[("5", 1, 4.5), ("1", 9, 3.0)]);
    let tuning = Tuning::default();
    let fights: Vec<Fought> = (1..=1200)
        .map(|seed| {
            let (result, trace) = Trace::of(&file, &tuning, seed, fight::MAX_STEPS);
            Fought::of(seed, &result, &trace)
        })
        .collect();
    let blocks = fights.chunks(30);
    let flagged = blocks
        .filter(|b| !Report::of(b, &[]).odd.is_empty())
        .count();
    println!("{flagged} of 40 reports named something");
    assert!(flagged <= 2, "{flagged} of 40 reports named something");
}

/// A level at 0.85 of the others is not under by the report's own measure, and
/// one at 0.7 is.
#[test]
fn a_level_is_named_only_when_it_is_under_the_share_the_report_calls_odd() {
    let trace = made_up(&[BLUE, (Side::Red, 3)], &[]);
    let run = |share: f32| {
        let fights: Vec<Fought> = (1..=100)
            .map(|seed| {
                let mut fought = Fought::of(seed, &ended(None, 10), &trace);
                for f in &mut fought.fighters {
                    let of = if f.level == 3 { share } else { 1.0 };
                    f.output = 0.5 * of * f.points;
                }
                fought
            })
            .collect();
        anomalies(&Report::of(&fights, &[]), |o| {
            matches!(o, Odd::Return { .. })
        })
        .len()
    };
    assert_eq!(run(0.85), 0);
    assert_eq!(run(0.7), 1);
}

/// A level at 0.7 of the others on average, whose fights swing by `swing` either
/// way: the wider the swing, the more of that shortfall luck could give. At 0.5
/// it is about 2 standard errors short, at 0.285 about 3.5.
#[test]
fn a_level_under_its_points_is_named_only_past_the_luck_of_its_swing() {
    let trace = made_up(&[BLUE, (Side::Red, 3)], &[]);
    let run = |swing: f32| {
        let fights: Vec<Fought> = (1..=100)
            .map(|seed: u64| {
                let mut fought = Fought::of(seed, &ended(None, 10), &trace);
                let share = if seed.is_multiple_of(2) {
                    0.7 + swing
                } else {
                    0.7 - swing
                };
                for f in &mut fought.fighters {
                    let of = if f.level == 3 { share } else { 1.0 };
                    f.output = 0.5 * of * f.points;
                }
                fought
            })
            .collect();
        anomalies(&Report::of(&fights, &[]), |o| {
            matches!(o, Odd::Return { .. })
        })
        .len()
    };
    assert_eq!(run(0.5), 0);
    assert_eq!(run(0.285), 1);
}

/// 24 bests in 100 for one of ten alike is over twice its share, and could still
/// be luck for a place that truly takes half again its share.
#[test]
fn a_place_is_named_only_when_luck_cannot_explain_it_as_a_little_ahead() {
    let named = |lucky| {
        let report = Report::of(&one_often(100, lucky, false), &[]);
        anomalies(&report, |o| matches!(o, Odd::OftenBest { .. })).len()
    };
    assert_eq!(named(24), 0);
    assert_eq!(named(30), 1);
}

fn why(report: &Report, check: Check) -> Vec<Why> {
    let about = report.unjudged.iter().filter(|u| u.check == check);
    about.map(|u| u.why).collect()
}

/// Most best fighters doing exactly the same leaves no usual spread: a bar at the
/// median would name the four fights in a hundred that are a little higher.
#[test]
fn best_fighters_with_no_spread_are_not_judged() {
    let usual = (0..100).map(|i| if i % 25 == 0 { 5.0 } else { 2.5 });
    let report = Report::of(&with_best_of(usual), &[]);
    assert_eq!(standouts(&report), 0, "{:?}", report.odd);
    assert_eq!(why(&report, Check::Standout), [Why::NoSpread]);
    assert_eq!(report.top.and_then(|t| t.fence), None);

    // Not even one fighter doing all of its side's work is named without a bar.
    let usual = (0..100).map(|i| if i % 25 == 0 { 10.0 } else { 5.0 });
    let report = Report::of(&with_best_of(usual), &[]);
    assert_eq!(standouts(&report), 0, "{:?}", report.odd);
    assert_eq!(why(&report, Check::Standout), [Why::NoSpread]);
}

/// The middle half is so wide that one of ten doing everything is not far from
/// ordinary, so nothing could be named, and the report says that.
#[test]
fn everything_done_by_one_is_not_named_where_it_is_near_ordinary() {
    let usual = (0..99).map(|i| match i % 10 {
        0..3 => 1.7,
        3..7 => 2.5,
        _ => 3.3,
    });
    let report = Report::of(&with_best_of(usual.chain([10.0])), &[]);
    assert_eq!(standouts(&report), 0, "{:?}", report.odd);
    assert_eq!(why(&report, Check::Standout), [Why::SmallSides]);
}

/// 120 fights ran, but nothing was taken down past the first `with_blows`.
#[test]
fn a_check_with_too_few_usable_fights_is_not_judged() {
    let run = |with_blows: usize| {
        let mut fights = with_best_of((0..120).map(|i| match i % 10 {
            0..3 => 2.25,
            3..7 => 2.5,
            _ => 2.75,
        }));
        for (n, fought) in fights.iter_mut().enumerate() {
            for (i, f) in fought.fighters.iter_mut().enumerate() {
                // Red's ten do an average share each.
                if i >= 10 {
                    f.output = 1.0;
                }
                if n >= with_blows {
                    f.output = 0.0;
                }
            }
        }
        Report::of(&fights, &[])
    };
    let few = run(20);
    assert_eq!(why(&few, Check::Standout), [Why::FewerUsable(100)]);
    assert_eq!(why(&few, Check::OftenBest), [Why::FewerUsable(30)]);
    let some = run(60);
    assert_eq!(why(&some, Check::Standout), [Why::FewerUsable(100)]);
    assert_eq!(why(&some, Check::OftenBest), []);
    assert_eq!(why(&run(100), Check::Standout), []);
}

/// Red's ten are judged and Blue's are not, and the report says which.
#[test]
fn a_class_of_places_left_unjudged_is_named_beside_those_that_were_judged() {
    let run = |blue: usize, red: usize| {
        let mut fights = with_best_of((0..120).map(|_| 2.5));
        for (n, fought) in fights.iter_mut().enumerate() {
            for (i, f) in fought.fighters.iter_mut().enumerate() {
                let (share, until) = if i < 10 { (f.output, blue) } else { (1.0, red) };
                f.output = if n < until { share } else { 0.0 };
            }
        }
        let report = Report::of(&fights, &[]);
        let about = report.unjudged.iter();
        about
            .filter(|u| u.check == Check::OftenBest)
            .map(|u| u.like)
            .collect::<Vec<_>>()
    };
    assert_eq!(run(20, 120), [Some(FighterId(0))]);
    assert_eq!(run(20, 20), [None]);
    assert_eq!(run(120, 120), []);
}

/// A level 3 whose man is never touched in 29 fights of 100 is all there is to
/// compare levels by.
#[test]
fn levels_with_too_few_usable_fights_are_not_judged() {
    let fought = |blows: &[(u32, u32, u32, f32)], seed| {
        let trace = made_up(&[BLUE, (Side::Red, 3)], blows);
        Fought::of(seed, &ended(None, 10), &trace)
    };
    let run = |with_blows: u64| {
        let fights: Vec<Fought> = (1..=100)
            .map(|seed| {
                let blows: &[_] = if seed <= with_blows {
                    &[(1, 0, 1, 100.0)]
                } else {
                    &[]
                };
                fought(blows, seed)
            })
            .collect();
        why(&Report::of(&fights, &[]), Check::Return)
    };
    assert_eq!(run(29), [Why::FewerUsable(30)]);
    assert_eq!(run(30), []);
}

/// Of 30 seeds the two colours disagree on, 21 to 9 could be luck and 23 to 7
/// is not.
#[test]
fn a_colour_is_named_only_past_what_luck_gives() {
    let trace = made_up(&[BLUE, RED], &[(1, 0, 1, 100.0)]);
    let won = |seed, side| Fought::of(seed, &ended(Some(side), 10), &trace);
    let named = |ahead: u64| {
        // The army that is Blue as written wins as Blue in `ahead` seeds and as
        // Red in the other ones.
        let written: Vec<Fought> = (1..=30)
            .map(|s| won(s, if s <= ahead { Side::Blue } else { Side::Red }))
            .collect();
        let swapped: Vec<Fought> = (1..=30)
            .map(|s| won(s, if s <= ahead { Side::Blue } else { Side::Red }))
            .collect();
        let report = Report::of(&written, &swapped);
        anomalies(&report, |o| matches!(o, Odd::Colour { .. })).len()
    };
    assert_eq!(named(21), 0);
    assert_eq!(named(23), 1);
}

/// One against one, neither has anyone like it, and that is said.
#[test]
fn fighters_with_no_peer_are_not_judged_for_being_best() {
    let trace = made_up(&[(Side::Blue, 5), RED], &[(1, 0, 1, 50.0)]);
    let fights: Vec<Fought> = (1..=30)
        .map(|seed| Fought::of(seed, &ended(None, 10), &trace))
        .collect();
    assert_eq!(
        why(&Report::of(&fights, &[]), Check::OftenBest),
        [Why::NoPeers]
    );
    // Two alike on a side are enough to compare.
    let trace = made_up(&[BLUE, BLUE, RED], &[(1, 0, 2, 50.0)]);
    let fights: Vec<Fought> = (1..=30)
        .map(|seed| Fought::of(seed, &ended(None, 10), &trace))
        .collect();
    assert_eq!(why(&Report::of(&fights, &[]), Check::OftenBest), []);
}
