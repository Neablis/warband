//! Many fights at once: threads, early draws, stopping, swapped sides.

use std::borrow::Cow;
use std::sync::atomic::Ordering;

use sim::fight::{self, Control, Draw, PerSeed, Stopped, Swapped};
use sim::fighter::Side;
use sim::scenario::{Scenario, by_name};
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;

fn jobs(jobs: usize) -> Control {
    Control {
        jobs,
        ..Control::default()
    }
}

#[test]
fn any_number_of_jobs_gives_the_same_fights_in_seed_order() {
    let duel = by_name("duel").expect("built in");
    let tuning = Tuning::default();
    let one = fight::run_each(&duel, &tuning, 1, 200, &jobs(1));
    let control = jobs(4);
    let four = fight::run_each(&duel, &tuning, 1, 200, &control);
    assert_eq!(one, four);
    assert_eq!(control.done.load(Ordering::Relaxed), 200);
    for (seed, result) in (1..).zip(&four.0).step_by(37) {
        let alone = fight::run(&duel, &tuning, seed, fight::MAX_STEPS, None);
        assert_eq!(*result, alone, "seed {seed}");
    }
    // Both sides win some of these, so every count is in the total.
    let summary = fight::run_many(&duel, &tuning, 1, 200, &control);
    assert!(summary.wins.iter().all(|&w| w > 0), "{:?}", summary.wins);
    assert_eq!(summary.fights(), 200);
}

/// Two who only guard, too far apart to reach each other.
#[expect(clippy::expect_used, reason = "a test helper")]
fn idle(extra: &str) -> ScenarioFile {
    ScenarioFile::from_ron(&format!(
        "(version: 1, {extra} groups: [\
         (id: \"a\", side: Blue, count: 1, at: (-4.0, 0.0), stands: true),\
         (id: \"b\", side: Red, count: 1, at: (4.0, 0.0), stands: true)])"
    ))
    .expect("it loads")
}

#[test]
fn twenty_seconds_without_a_blow_is_a_draw_unless_the_file_says_not() {
    let tuning = Tuning::default();
    let (results, _) = fight::run_each(&idle(""), &tuning, 1, 1, &jobs(1));
    assert_eq!(
        (results[0].draw, results[0].steps),
        (Some(Draw::NoBlows), 1200)
    );
    let file = idle("");
    let bare = file.expand(1);
    for summary in [
        fight::run_many(&file, &tuning, 1, 1, &jobs(1)),
        fight::run_many(&bare, &tuning, 1, 1, &jobs(1)),
        fight::run_many(&Swapped(&file), &tuning, 1, 1, &jobs(1)),
    ] {
        assert_eq!((summary.draws, summary.no_blows), (1, 1));
    }

    let off = idle("stalemate_draw: false,");
    let (results, _) = fight::run_each(&off, &tuning, 1, 1, &jobs(1));
    assert_eq!(
        (results[0].draw, results[0].steps),
        (Some(Draw::TimeUp), fight::MAX_STEPS)
    );
    let summary = fight::run_many(&off, &tuning, 1, 1, &jobs(1));
    assert_eq!((summary.draws, summary.time_ups), (1, 1));
    let swapped = fight::run_many(&Swapped(&off), &tuning, 1, 1, &jobs(1));
    assert_eq!(swapped.no_blows, 0);

    // The setting stays with the fight once the file is expanded.
    let bare = off.expand(1);
    let alone = fight::run(&bare, &tuning, 1, fight::MAX_STEPS, None);
    assert_eq!(alone.draw, Some(Draw::TimeUp), "expanded, run");
    let summary = fight::run_many(&bare, &tuning, 1, 1, &jobs(1));
    assert_eq!(summary.time_ups, 1, "expanded, run_many");
}

/// Wounds with no fall still count as blows.
#[test]
fn a_wound_alone_restarts_the_quiet_clock() {
    let duel = by_name("duel").expect("built in");
    // Enough health that nobody falls in the 40 seconds.
    let tough = Tuning {
        max_health: 100_000.0,
        ..Tuning::default()
    };
    let result = fight::run(&duel, &tough, 1, 2400, None);
    assert_eq!(result.standing, [1, 1]);
    assert_eq!((result.draw, result.steps), (Some(Draw::TimeUp), 2400));
}

/// Longer than 20 seconds, with blows all the way.
#[test]
fn a_long_fight_with_blows_is_not_cut_short() {
    let scenario = by_name("champion-v-ten").expect("built in");
    let result = fight::run(&scenario, &Tuning::default(), 1, fight::MAX_STEPS, None);
    // 844 steps at M7 close: warrior pace 4.0 (was 3.0) closes it
    // faster than M6 close (904), which ordered advance and verb
    // timing had already brought down from M5's 1507. M9 part 3: the champion
    // now has STR 99 and CON 99 where it had a level, and above 43 a point is
    // worth 4.2%.
    assert_eq!((result.draw, result.steps), (None, 844));
}

/// Cancels the run as the fifth seed is set up.
struct CancelAtFive<'a>(Scenario, &'a Control);

impl PerSeed for CancelAtFive<'_> {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        if seed == 5 {
            self.1.cancel.store(true, Ordering::Relaxed);
        }
        Cow::Borrowed(&self.0)
    }
}

#[test]
fn a_cancelled_run_stops_early_and_says_so() {
    let control = jobs(1);
    let duel = CancelAtFive(by_name("duel").expect("built in"), &control);
    let summary = fight::run_many(&duel, &Tuning::default(), 1, 50, &control);
    assert_eq!(
        (summary.fights(), summary.stopped),
        (5, Some(Stopped::Cancelled))
    );
    assert_eq!(control.done.load(Ordering::Relaxed), 5);
}

#[test]
fn a_step_budget_keeps_the_first_fights_that_fit() {
    let duel = by_name("duel").expect("built in");
    let tuning = Tuning::default();
    let (all, stopped) = fight::run_each(&duel, &tuning, 1, 40, &jobs(1));
    assert_eq!(stopped, None);
    let three: u64 = all.iter().take(3).map(|r| u64::from(r.steps)).sum();
    for n in [1, 4] {
        let control = Control {
            step_budget: Some(three),
            ..jobs(n)
        };
        let (kept, stopped) = fight::run_each(&duel, &tuning, 1, 40, &control);
        assert_eq!(stopped, Some(Stopped::StepBudget), "{n} jobs");
        assert_eq!(kept, all[..3], "{n} jobs");
        let ran = control.done.load(Ordering::Relaxed);
        assert!(ran < 40, "{ran} fights ran past the budget, {n} jobs");
    }
}

#[test]
fn swapping_sides_swaps_the_wins() {
    let uneven = ScenarioFile::from_ron(
        "(version: 1, stalemate_draw: false, groups: [\
         (id: \"a\", side: Blue, count: 1, order: Some(Advance), levels: [9], skill: (0.8, 0.8), at: (-3.0, 0.0)),\
         (id: \"b\", side: Red, count: 1, order: Some(Advance), at: (4.0, 0.0))])",
    )
    .expect("it loads");
    let tuning = Tuning::default();
    let as_written = fight::run_many(&uneven, &tuning, 1, 40, &jobs(4));
    let swapped = fight::run_many(&Swapped(&uneven), &tuning, 1, 40, &jobs(4));
    assert!(as_written.wins[0] >= 36, "{:?}", as_written.wins);
    assert!(swapped.wins[1] >= 36, "{:?}", swapped.wins);

    let after = Swapped(&uneven).per_seed(1).into_owned();
    let start: Vec<_> = after.spawns.iter().map(|s| (s.side, s.pos.x)).collect();
    assert_eq!(start, [(Side::Red, 3.0), (Side::Blue, -4.0)]);
}

#[test]
fn fifty_in_a_hundred_is_somewhere_from_40_to_60() {
    let (low, high) = fight::wilson(50, 100).expect("there are trials");
    assert!((low - 0.4038).abs() < 1e-4, "{low}");
    assert!((high - 0.5962).abs() < 1e-4, "{high}");
    let (low, high) = fight::wilson(0, 10).expect("there are trials");
    assert!(
        low.abs() < 1e-9 && (high - 0.2775).abs() < 1e-4,
        "{low} {high}"
    );
    assert_eq!(fight::wilson(0, 0), None);
}
