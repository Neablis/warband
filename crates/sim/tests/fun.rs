//! The four scores. Hand-made traces where one rule decides the answer, and real
//! fights for what only a whole run can show.

use std::path::Path;

use glam::Vec2;
use sim::combat::{Caught, Event};
use sim::command::Command;
use sim::fight::{Control, FightResult};
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::fun::{self, Facts, Profile};
use sim::policy::Player;
use sim::scenario_file::ScenarioFile;
use sim::trace::{Entrant, Opening, Sample, Timed, Trace, Warning};
use sim::tuning::Tuning;

const ME: FighterId = FighterId(0);
const FOE: FighterId = FighterId(1);

fn entrant(id: FighterId, side: Side) -> Entrant {
    Entrant {
        id,
        side,
        level: 1,
        ai_skill: 0.5,
        start: Vec2::ZERO,
        max_health: 100.0,
        absent: false,
        group: None,
    }
}

/// One against one, 600 steps long, with the player `distance` from the enemy.
fn traced(distance: f32) -> Trace {
    let mut trace = Trace::default();
    trace.fighters = vec![entrant(ME, Side::Blue), entrant(FOE, Side::Red)];
    trace.player = Some(ME);
    trace.steps = 600;
    trace.commands = vec![Command::default(); 600];
    trace.samples = (0..=100)
        .map(|i| Sample {
            tick: i * 6,
            pos: Vec2::ZERO,
            facing: Vec2::X,
            stance: Stance::Ready,
            nearest_enemy: distance,
        })
        .collect();
    trace
}

fn scored(trace: &Trace, winner: Option<Side>) -> Facts {
    let result = FightResult {
        winner,
        draw: None,
        steps: trace.steps,
        standing: [1, 1],
        state_hash: 0,
    };
    fun::facts(trace, &result, Side::Blue, &Tuning::default())
}

fn alone(facts: Facts) -> Profile {
    fun::profile(Player::Passive, &[facts], &[facts])
}

fn hurt(tick: u32, who: FighterId, by: FighterId, amount: f32, caught: Caught) -> Timed {
    Timed {
        tick,
        event: Event::Hurt {
            who,
            by,
            kind: AttackKind::Quick,
            amount,
            caught,
        },
    }
}

#[test]
fn doing_nothing_but_wait_scores_worst_on_waiting() {
    let idle = alone(scored(&traced(6.0), None));
    // In reach, attacking 18 times a minute.
    let mut busy = traced(1.5);
    busy.events = [1, 201, 401]
        .map(|tick| Timed {
            tick,
            event: Event::WindUpStarted {
                who: ME,
                kind: AttackKind::Quick,
            },
        })
        .to_vec();
    let busy = alone(scored(&busy, None));
    let waiting = |p: Profile| p.waiting.expect("a player").value;
    assert_eq!(waiting(idle), 0.0, "{idle:?}");
    assert_eq!(waiting(busy), 100.0, "{busy:?}");
    assert_eq!(idle.raw.dead_share, Some(1.0));
}

/// Won by 1.5 to 0 moments and all, but no more often than by the passive player.
#[test]
fn a_player_whose_choices_change_nothing_scores_nothing_on_mattering() {
    let fights: Vec<Facts> = (0..40)
        .map(|i| Facts {
            present: true,
            outcome: f32::from(u8::from(i % 2 == 0)),
            moments: 5,
            ..Facts::default()
        })
        .collect();
    let matters = fun::profile(Player::Reckless, &fights, &fights)
        .matters
        .expect("fights");
    assert_eq!((matters.value, matters.low, matters.high), (0.0, 0.0, 0.0));

    let lost: Vec<Facts> = fights
        .iter()
        .map(|f| Facts { outcome: 0.0, ..*f })
        .collect();
    let better = fun::profile(Player::Reckless, &fights, &lost)
        .matters
        .expect("fights");
    assert_eq!(better.value, 100.0);
    assert!(better.low <= better.value && better.value <= better.high);
}

#[test]
fn openings_are_counted_as_seen_and_as_taken_in_time() {
    let mut trace = traced(1.5);
    trace.openings = [100, 300]
        .map(|tick| Opening {
            tick,
            who: FOE,
            stance: Stance::Recovery { left: 10 },
        })
        .to_vec();
    // The first is struck at once, the second a step after it has lapsed.
    trace.events = vec![
        hurt(110, FOE, ME, 25.0, Caught::Recovering),
        hurt(481, FOE, ME, 25.0, Caught::Recovering),
    ];
    let profile = alone(scored(&trace, None));
    assert_eq!((profile.raw.openings, profile.raw.openings_used), (2, 1));
    assert_eq!(profile.openings.expect("a player").value, 50.0);
}

/// The player is felled at step 100, after the wind-up described, if any.
fn felled(warning: Option<(f32, f32)>) -> Profile {
    let mut trace = traced(1.5);
    trace.events = vec![
        hurt(100, ME, FOE, 100.0, Caught::Open),
        Timed {
            tick: 100,
            event: Event::Fell {
                who: ME,
                by: FOE,
                kind: AttackKind::Quick,
                caught: Caught::Open,
            },
        },
    ];
    trace.warnings = warning
        .map(|(distance, off_facing)| Warning {
            tick: 86,
            by: FOE,
            kind: AttackKind::Quick,
            distance,
            off_facing,
        })
        .into_iter()
        .collect();
    alone(scored(&trace, Some(Side::Red)))
}

#[test]
fn a_death_with_no_visible_warning_counts_against_fairness() {
    let fairness = |p: Profile| p.fairness.expect("a blow").value;
    assert_eq!(fairness(felled(Some((1.5, 0.0)))), 100.0);
    for unseen in [None, Some((1.5, 3.0)), Some((4.0, 0.0))] {
        let profile = felled(unseen);
        assert_eq!(fairness(profile), 0.0, "{unseen:?}");
        assert_eq!(profile.raw.unseen_deaths, 1, "{unseen:?}");
    }
}

/// The ranges are drawn from the fights in seed order, so threads cannot move them.
#[test]
fn every_player_kind_scores_the_same_with_one_job_or_four() {
    let file = ScenarioFile::from_ron(
        "(version: 1, player: Some((group: \"a\", slot: 0)), groups: [\
         (id: \"a\", side: Blue, count: 1, at: (-3.0, 0.0)),\
         (id: \"b\", side: Red, count: 1, at: (3.0, 0.0))])",
    )
    .expect("a scenario");
    let tuning = Tuning::default();
    let with = |jobs| {
        let control = Control {
            jobs,
            ..Control::default()
        };
        fun::run(&file, &fun::PLAYERS, &tuning, 1, 24, &control).expect("a player")
    };
    let (one, _) = with(1);
    assert_eq!(one, with(4).0);
    let absent = one.iter().find(|p| p.player == Player::Absent);
    let absent = absent.expect("reported");
    assert_eq!(
        (absent.waiting, absent.openings, absent.fairness),
        (None, None, None)
    );
}

/// The duel is the fight the scores have to put first: above ten times the health,
/// instant kills and one recruit among forty a side, for the ordinary player. It
/// is first by 3 points over the slog, which beats it on openings, so this says
/// the order has not turned and no more.
#[test]
fn the_duel_ranks_above_the_slog_instant_kills_and_the_ignored_recruit() {
    let control = Control {
        jobs: std::thread::available_parallelism().map_or(1, usize::from),
        ..Control::default()
    };
    // Fewer of the big fight, which costs far more and is far behind.
    let composite = |name: &str, max_health: f32, fights: u32| {
        let file = ScenarioFile::find(Path::new("../../content/scenarios"), name).expect(name);
        let tuning = Tuning {
            max_health,
            ..Tuning::default()
        };
        let (profiles, _) =
            fun::run(&file, &[Player::Ai(0.5)], &tuning, 1, fights, &control).expect("a player");
        profiles[0].composite().expect("all four scores")
    };
    let health = Tuning::default().max_health;
    let duel = composite("duel", health, 400);
    for (anchor, other) in [
        (
            "ten times the health",
            composite("duel", 10.0 * health, 400),
        ),
        ("instant kills", composite("duel", 1.0, 400)),
        (
            "one recruit in forty",
            composite("recruit-in-forty", health, 40),
        ),
    ] {
        assert!(duel > other, "{anchor}: {other:.1}, the duel {duel:.1}");
    }
}
