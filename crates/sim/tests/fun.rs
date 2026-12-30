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

fn at(tick: u32, event: Event) -> Timed {
    Timed { tick, event }
}

fn open(tick: u32, stance: Stance) -> Opening {
    Opening {
        tick,
        who: FOE,
        stance,
    }
}

fn used(trace: &Trace) -> (u32, u32) {
    let raw = alone(scored(trace, None)).raw;
    (raw.openings, raw.openings_used)
}

const ALLY: FighterId = FighterId(2);

/// As `traced`, with a second fighter on the player's side.
fn with_an_ally() -> Trace {
    let mut trace = traced(1.5);
    trace.fighters.push(entrant(ALLY, Side::Blue));
    trace
}

#[test]
fn one_blow_uses_one_opening() {
    let mut trace = traced(1.5);
    let recovering = Stance::Recovery { left: 10 };
    trace.openings = vec![open(100, recovering), open(150, recovering)];
    trace.events = vec![hurt(160, FOE, ME, 25.0, Caught::Recovering)];
    assert_eq!(used(&trace), (2, 1));
}

/// An enemy struck while ready was no opening to that blow.
#[test]
fn a_blow_on_an_enemy_no_longer_reeling_uses_no_opening() {
    let mut trace = traced(1.5);
    trace.openings = vec![open(100, Stance::Recovery { left: 10 })];
    trace.events = vec![hurt(160, FOE, ME, 25.0, Caught::Open)];
    assert_eq!(used(&trace), (1, 0));
}

/// The player breaks the guard twice, and an ally strikes once.
#[test]
fn one_blow_of_an_ally_is_one_opening_made_good() {
    let mut trace = with_an_ally();
    trace.events = [100, 130]
        .map(|tick| at(tick, Event::GuardBroke { who: FOE, by: ME }))
        .to_vec();
    trace
        .events
        .push(hurt(150, FOE, ALLY, 25.0, Caught::GuardBroken));
    let facts = scored(&trace, None);
    assert_eq!((facts.created, facts.caddied), (2, 1));
    // Two guards broken, and the one an ally used.
    assert_eq!(facts.moments, 3);
}

#[test]
fn an_ally_striking_what_the_player_opened_uses_the_opening() {
    let mut trace = with_an_ally();
    trace.openings = vec![open(100, Stance::Broken { left: 60 })];
    trace.events = vec![
        at(100, Event::GuardBroke { who: FOE, by: ME }),
        hurt(130, FOE, ALLY, 25.0, Caught::GuardBroken),
    ];
    assert_eq!(used(&trace), (1, 1));
}

/// The player's quick at step 100 staggers the enemy for `left` steps.
fn staggered_by_me(left: u16) -> Trace {
    let mut trace = with_an_ally();
    trace.openings = vec![open(100, Stance::Staggered { left })];
    trace.events = vec![
        hurt(100, FOE, ME, 25.0, Caught::WindingUp(AttackKind::Quick)),
        at(100, Event::Staggered { who: FOE }),
    ];
    trace
}

/// The player cannot land another quick until the rest of its swing, its recovery and
/// a new wind-up are over, so a stagger gone by then was never a chance.
#[test]
fn a_stagger_too_short_for_the_player_to_use_is_no_opening() {
    let tuning = Tuning::default();
    let quick = &tuning.quick;
    // The first length that still lasts on the step the next quick lands.
    let soonest = quick.active + quick.recovery + quick.windup;
    assert_eq!(used(&staggered_by_me(tuning.stagger_steps)), (0, 0));
    assert_eq!(used(&staggered_by_me(soonest)), (0, 0));
    assert_eq!(used(&staggered_by_me(soonest + 1)), (1, 0));
    // It is still one the player made.
    assert_eq!(scored(&staggered_by_me(12), None).created, 1);

    let mut by_an_ally = staggered_by_me(12);
    by_an_ally
        .events
        .push(hurt(105, FOE, ALLY, 25.0, Caught::Staggered));
    assert_eq!(used(&by_an_ally), (1, 1));
}

/// An ally that hits after the enemy has got over it used nothing the player opened.
#[test]
fn an_allys_blow_on_an_enemy_no_longer_reeling_uses_no_opening() {
    let mut trace = staggered_by_me(12);
    trace.events.push(hurt(250, FOE, ALLY, 25.0, Caught::Open));
    assert_eq!(used(&trace), (0, 0));
    let facts = scored(&trace, None);
    // The stagger itself, and nothing for the ally.
    assert_eq!((facts.caddied, facts.moments), (0, 1));
}

/// A pinned enemy stands ready, and is open all the same, to the player and to an ally.
#[test]
fn a_pinned_enemy_struck_is_an_opening_used() {
    for by in [ME, ALLY] {
        let mut trace = with_an_ally();
        trace.openings = vec![open(100, Stance::Ready)];
        trace.events = vec![
            at(100, Event::Pinned { who: FOE, by: ME }),
            hurt(130, FOE, by, 25.0, Caught::Open),
        ];
        assert_eq!(used(&trace), (1, 1), "{by:?}");
    }
}

/// The short stagger is left out unless used, so which opening the one blow took
/// shows in the count.
#[test]
fn a_blow_uses_the_latest_opening_before_it() {
    let mut trace = staggered_by_me(12);
    trace
        .openings
        .push(open(150, Stance::Recovery { left: 16 }));
    trace
        .events
        .push(hurt(160, FOE, ME, 25.0, Caught::Recovering));
    assert_eq!(used(&trace), (1, 1));
}

#[test]
fn a_blow_uses_no_opening_of_another_enemy() {
    let other = FighterId(2);
    let mut trace = traced(1.5);
    trace.fighters.push(entrant(other, Side::Red));
    trace.openings = vec![open(100, Stance::Recovery { left: 16 })];
    trace.events = vec![hurt(130, other, ME, 25.0, Caught::Recovering)];
    assert_eq!(used(&trace), (1, 0));
}

/// The player's heavy at step 100, blocked or not, staggers the enemy for `left` steps.
fn heavy_stagger(left: u16, blocked: bool) -> Trace {
    let kind = AttackKind::Heavy;
    let blow = if blocked {
        Event::Blocked {
            who: FOE,
            by: ME,
            kind,
            guard_lost: 25.0,
        }
    } else {
        Event::Hurt {
            who: FOE,
            by: ME,
            kind,
            amount: 25.0,
            caught: Caught::Open,
        }
    };
    let mut trace = traced(1.5);
    trace.openings = vec![open(100, Stance::Staggered { left })];
    trace.events = vec![at(100, blow), at(100, Event::Staggered { who: FOE })];
    trace
}

#[test]
fn a_stagger_from_a_blocked_heavy_is_one_the_player_made() {
    assert_eq!(scored(&heavy_stagger(60, true), None).created, 1);
}

/// A heavy takes longer to get over than a quick, and a blocked blow longer still by
/// its recoil.
#[test]
fn how_soon_the_player_can_strike_again_depends_on_the_blow() {
    let tuning = Tuning::default();
    let heavy = &tuning.heavy;
    let soonest = heavy.active + heavy.recovery + tuning.quick.windup;
    assert_eq!(used(&heavy_stagger(soonest, false)), (0, 0));
    assert_eq!(used(&heavy_stagger(soonest + 1, false)), (1, 0));

    let mut recoiling = tuning.clone();
    recoiling.heavy.block_recoil = 10;
    let counted = |left, blocked| {
        let trace = heavy_stagger(left, blocked);
        let result = FightResult {
            winner: None,
            draw: None,
            steps: trace.steps,
            standing: [1, 1],
            state_hash: 0,
        };
        fun::facts(&trace, &result, Side::Blue, &recoiling).openings
    };
    assert_eq!(counted(soonest + 10, true), 0);
    assert_eq!(counted(soonest + 11, true), 1);
    assert_eq!(counted(soonest + 1, false), 1);
}

#[test]
fn a_blocked_heavy_is_a_moment_and_a_blocked_quick_is_not() {
    for (kind, moments) in [(AttackKind::Heavy, 1), (AttackKind::Quick, 0)] {
        let mut trace = traced(1.5);
        trace.events = vec![at(
            100,
            Event::Blocked {
                who: ME,
                by: FOE,
                kind,
                guard_lost: 25.0,
            },
        )];
        assert_eq!(scored(&trace, None).moments, moments, "{kind:?}");
    }
}

/// In reach the whole fight of 10 seconds, starting `actions` attacks.
fn waiting_with(actions: u32) -> f32 {
    let mut trace = traced(1.5);
    trace.events = (0..actions)
        .map(|i| {
            at(
                1 + i * 50,
                Event::WindUpStarted {
                    who: ME,
                    kind: AttackKind::Quick,
                },
            )
        })
        .collect();
    alone(scored(&trace, None))
        .waiting
        .map_or(f32::NAN, |s| s.value)
}

/// The design's band for actions a minute: red under 6, 12 to 30 in a melee. Too
/// many falls as fast, for its size, as too few: to nothing at twice 30.
#[test]
fn too_few_and_too_many_actions_both_count_against_waiting() {
    assert_eq!(waiting_with(0), 0.0);
    assert_eq!(waiting_with(1), 0.0);
    assert_eq!(waiting_with(2), 100.0);
    assert_eq!(waiting_with(5), 100.0);
    assert!((waiting_with(8) - 40.0).abs() < 1e-3);
    assert_eq!(waiting_with(10), 0.0);
}

/// Forty fights the player wins and the passive one loses, each with `moments`.
fn matters_with(moments: u32) -> f32 {
    let fights = vec![
        Facts {
            present: true,
            outcome: 1.0,
            moments,
            ..Facts::default()
        };
        40
    ];
    let lost = vec![Facts::default(); 40];
    let profile = fun::profile(Player::Reckless, &fights, &lost);
    profile.matters.map_or(f32::NAN, |s| s.value)
}

#[test]
fn winning_with_no_moments_of_its_own_is_not_mattering() {
    assert_eq!(matters_with(0), 0.0);
    assert_eq!(matters_with(3), 100.0);
}

#[test]
fn unseen_deaths_count_against_fairness_when_the_damage_was_mostly_seen() {
    let profile = alone(Facts {
        present: true,
        damage: 100.0,
        unseen_damage: 10.0,
        deaths: 10,
        unseen_deaths: 5,
        ..Facts::default()
    });
    assert_eq!(profile.fairness.expect("a blow").value, 0.0);
}

#[test]
fn the_composite_is_half_the_lowest_score_and_half_the_mean() {
    let score = |value| {
        Some(fun::Score {
            value,
            low: value,
            high: value,
        })
    };
    let mut profile = alone(Facts::default());
    profile.waiting = score(20.0);
    profile.matters = score(40.0);
    profile.openings = score(60.0);
    profile.fairness = score(80.0);
    assert_eq!(profile.composite(), Some(35.0));
}

/// M3's gate box for the scorer is not met. The duel is the fight it has to put
/// first, and ten times the health is level with it: 26.2 against 25.8 over 400
/// fights each, both with nothing for waiting, so openings and fairness decide it.
/// What does hold is that instant kills and one recruit among forty a side rank
/// below the duel for the ordinary player. That the slog beats it on openings is
/// asserted so that a change is noticed.
#[test]
fn instant_kills_and_the_ignored_recruit_rank_below_the_duel_and_the_slog_is_open() {
    let control = Control {
        jobs: std::thread::available_parallelism().map_or(1, usize::from),
        ..Control::default()
    };
    // Fewer of the big fight, which costs far more and is far behind.
    let anchor = |name: &str, max_health: f32, fights: u32| {
        let file = ScenarioFile::find(Path::new("../../content/scenarios"), name).expect(name);
        let tuning = Tuning {
            max_health,
            ..Tuning::default()
        };
        let (profiles, _) =
            fun::run(&file, &[Player::Ai(0.5)], &tuning, 1, fights, &control).expect("a player");
        profiles[0]
    };
    let composite = |p: Profile| p.composite().expect("all four scores");
    let health = Tuning::default().max_health;
    let duel = anchor("duel", health, 400);
    for (name, other) in [
        ("instant kills", anchor("duel", 1.0, 400)),
        (
            "one recruit in forty",
            anchor("recruit-in-forty", health, 40),
        ),
    ] {
        assert!(
            composite(duel) > composite(other) + 5.0,
            "{name}: {:.1}, the duel {:.1}",
            composite(other),
            composite(duel)
        );
    }
    let slog = anchor("duel", 10.0 * health, 400);
    let openings = |p: Profile| p.openings.expect("a player");
    assert!(
        openings(slog).low > openings(duel).high,
        "the slog {:?}, the duel {:?}",
        openings(slog),
        openings(duel)
    );
}
