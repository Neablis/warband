//! The raw measures. Hand-made traces where one rule decides the answer, and real
//! fights for what only a whole run can show.

use glam::Vec2;
use sim::combat::{Caught, Event};
use sim::command::Command;
use sim::fight::{Control, FightResult};
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::fun::{self, Facts, Measure, Profile};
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
        worth: 1.0,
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
    trace.stances = vec![Stance::Ready; 600];
    trace.samples = (0..=100)
        .map(|i| Sample {
            tick: i * 6,
            pos: Vec2::ZERO,
            facing: Vec2::X,
            stance: Stance::Ready,
            nearest_enemy: distance,
            ally_spread: 0.0,
            to_ally_centroid: 0.0,
            aura_latency: 1.0,
            aura_correction: 1.0,
            aura_sources: 0,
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

fn value(measure: Option<Measure>) -> Option<f64> {
    measure.map(|m| m.value)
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
fn waiting_is_dead_time_and_actions_are_counted_a_minute_in_reach() {
    let idle = alone(scored(&traced(6.0), None)).raw;
    assert_eq!(value(idle.dead_share), Some(1.0));
    assert_eq!(idle.decisions_a_minute, None);
    // In reach, 3 attacks in 10 seconds.
    let mut busy = traced(1.5);
    busy.events = [1, 201, 401]
        .map(|tick| {
            at(
                tick,
                Event::WindUpStarted {
                    who: ME,
                    kind: AttackKind::Quick,
                },
            )
        })
        .to_vec();
    let busy = alone(scored(&busy, None)).raw;
    assert_eq!(value(busy.dead_share), Some(0.0));
    assert_eq!(value(busy.decisions_a_minute), Some(18.0));
}

/// Attacks, shoves, guards raised and dodges: a guard or dodge held down is one, and a
/// quick held into a heavy is one heavy.
#[test]
fn the_most_used_action_is_counted_over_every_action_started() {
    let mut trace = traced(1.5);
    let wind = |tick, kind| at(tick, Event::WindUpStarted { who: ME, kind });
    trace.events = vec![
        wind(10, AttackKind::Quick),
        wind(20, AttackKind::Heavy),
        wind(100, AttackKind::Shove),
        wind(110, AttackKind::Shove),
        wind(120, AttackKind::Shove),
    ];
    for command in &mut trace.commands[200..260] {
        command.guard = true;
    }
    trace.stances[200..260].fill(Stance::Guarding);
    for step in [300, 301, 302] {
        trace.commands[step].dodge_pressed = true;
    }
    dodging(&mut trace, 300);
    let facts = scored(&trace, None);
    // Quick, heavy, shove, guard, dodge.
    assert_eq!(facts.actions, [0, 1, 3, 1, 1]);
    let raw = alone(facts).raw;
    assert_eq!(raw.top_action, Some("shove"));
    assert_eq!(value(raw.top_action_share), Some(0.5));
    assert_eq!(value(raw.decisions_a_minute), Some(36.0));

    // Nothing started out of reach counts.
    for sample in &mut trace.samples {
        sample.nearest_enemy = 6.0;
    }
    let raw = alone(scored(&trace, None)).raw;
    assert_eq!((raw.top_action, raw.top_action_share), (None, None));
}

#[test]
fn what_the_player_changes_is_measured_against_the_passive_player() {
    let fights: Vec<Facts> = (0..40)
        .map(|i| Facts {
            present: true,
            outcome: f32::from(u8::from(i % 2 == 0)),
            ..Facts::default()
        })
        .collect();
    let same = fun::profile(Player::Reckless, &fights, &fights).raw;
    assert_eq!(
        same.win_over_passive,
        Some(Measure {
            value: 0.0,
            low: 0.0,
            high: 0.0
        })
    );

    let lost = vec![Facts::default(); 40];
    let better = fun::profile(Player::Reckless, &fights, &lost).raw;
    assert_eq!(value(better.win_rate), Some(0.5));
    assert_eq!(value(better.passive_win_rate), Some(0.0));
    let delta = better.win_over_passive.expect("fights");
    assert_eq!(delta.value, 0.5);
    assert!(delta.low < 0.5 && 0.5 < delta.high, "{delta:?}");
}

#[test]
fn a_draw_is_counted_and_is_half_a_win() {
    let fights: Vec<Facts> = [None, None, Some(Side::Red), Some(Side::Blue)]
        .map(|winner| scored(&traced(1.5), winner))
        .to_vec();
    let raw = fun::profile(Player::Passive, &fights, &fights).raw;
    assert_eq!(value(raw.draw_share), Some(0.5));
    assert_eq!(value(raw.win_rate), Some(0.5));
}

/// The middle fight, or the mean of the two middle ones.
#[test]
fn the_median_fights_moments_are_reported() {
    let median = |moments: &[u32]| {
        let fights: Vec<Facts> = moments
            .iter()
            .map(|&moments| Facts {
                moments,
                ..Facts::default()
            })
            .collect();
        value(
            fun::profile(Player::Passive, &fights, &fights)
                .raw
                .median_moments,
        )
    };
    assert_eq!(median(&[9, 0, 3]), Some(3.0));
    assert_eq!(median(&[9, 0, 4, 2]), Some(3.0));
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
    assert_eq!(value(profile.raw.openings_used_share), Some(0.5));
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
fn a_death_with_no_visible_warning_is_counted_unseen() {
    let measured = |p: Profile| {
        (
            p.raw.unseen_deaths,
            value(p.raw.unseen_death_share),
            value(p.raw.unseen_damage_share),
        )
    };
    assert_eq!(
        measured(felled(Some((1.5, 0.0)))),
        (0, Some(0.0), Some(0.0))
    );
    for unseen in [None, Some((1.5, 3.0)), Some((4.0, 0.0))] {
        assert_eq!(
            measured(felled(unseen)),
            (1, Some(1.0), Some(1.0)),
            "{unseen:?}"
        );
    }
}

/// The ranges are drawn from the fights in seed order, so threads cannot move them.
#[test]
fn every_player_kind_measures_the_same_with_one_job_or_four() {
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
    let raw = absent.raw;
    assert_eq!(
        (
            raw.dead_share,
            raw.top_action_share,
            raw.openings_used_share,
            raw.unseen_damage_share
        ),
        (None, None, None, None)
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
            stamina_lost: 0.0,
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
                stamina_lost: 0.0,
            },
        )];
        assert_eq!(scored(&trace, None).moments, moments, "{kind:?}");
    }
}

#[test]
fn unseen_deaths_are_shared_over_deaths_not_over_damage() {
    let raw = alone(Facts {
        present: true,
        damage: 100.0,
        unseen_damage: 10.0,
        deaths: 10,
        unseen_deaths: 5,
        ..Facts::default()
    })
    .raw;
    assert_eq!(value(raw.unseen_death_share), Some(0.5));
    assert_eq!(value(raw.unseen_damage_share), Some(0.1));
}

/// A dodge of 20 steps that begins at this place in `stances`.
fn dodging(trace: &mut Trace, from: usize) {
    for (left, stance) in (1..=20).rev().zip(&mut trace.stances[from..]) {
        *stance = Stance::Dodging { dir: Vec2::X, left };
    }
}

#[test]
fn walking_up_to_the_enemy_is_not_waiting() {
    let mut trace = traced(20.0);
    for (i, sample) in (0u8..).zip(&mut trace.samples) {
        sample.nearest_enemy = 20.0 - 0.1 * f32::from(i.min(50));
    }
    assert_eq!(value(alone(scored(&trace, None)).raw.dead_share), Some(0.5));
}

/// Out of reach throughout, one blow taken at step 6: the 2 seconds from it are
/// the 21 samples to step 126.
fn hit_once() -> Trace {
    let mut trace = traced(6.0);
    trace.events = vec![hurt(6, ME, FOE, 25.0, Caught::Open)];
    trace
}

#[test]
fn what_happened_to_the_player_counts_for_two_seconds() {
    let raw = alone(scored(&hit_once(), None)).raw;
    assert_eq!(value(raw.dead_share), Some(0.79));
}

#[test]
fn time_spent_down_is_not_waiting() {
    let mut trace = hit_once();
    for sample in &mut trace.samples[51..] {
        sample.stance = Stance::Down;
    }
    assert_eq!(
        value(alone(scored(&trace, None)).raw.dead_share),
        Some(0.58)
    );
}

/// In reach for the first half only, or in reach throughout and down for the
/// second half, with an action started in each half.
#[test]
fn only_the_time_and_actions_in_reach_are_counted() {
    for down in [false, true] {
        let mut trace = traced(1.5);
        for sample in &mut trace.samples[51..] {
            if down {
                sample.stance = Stance::Down;
            } else {
                sample.nearest_enemy = 6.0;
            }
        }
        let wind = |tick| {
            let kind = AttackKind::Quick;
            at(tick, Event::WindUpStarted { who: ME, kind })
        };
        trace.events = vec![wind(1), wind(450)];
        let facts = scored(&trace, None);
        assert_eq!(facts.contact_steps, 306, "down: {down}");
        assert_eq!(facts.actions, [1, 0, 0, 0, 0], "down: {down}");
    }
}

/// A press that nothing came of is no action, and one that waited is one when it
/// takes.
#[test]
fn a_guard_or_dodge_is_counted_when_it_begins_not_when_it_is_pressed() {
    let guards_and_dodges = |trace: &Trace| {
        let actions = scored(trace, None).actions;
        (actions[3], actions[4])
    };
    let mut trace = traced(1.5);
    let recovering = Stance::Recovery { left: 10 };
    // Pressed while recovering and let go before free, and a dodge pressed to no
    // effect.
    trace.stances[100..130].fill(recovering);
    for command in &mut trace.commands[100..120] {
        command.guard = true;
    }
    trace.commands[110].dodge_pressed = true;
    assert_eq!(guards_and_dodges(&trace), (0, 0));

    // Held until free, raised, knocked down to a stagger and raised again: one.
    for command in &mut trace.commands[200..300] {
        command.guard = true;
    }
    trace.stances[200..220].fill(recovering);
    trace.stances[220..300].fill(Stance::Guarding);
    trace.stances[250..270].fill(Stance::Staggered { left: 10 });
    assert_eq!(guards_and_dodges(&trace), (1, 0));

    // A dodge that follows straight on another is a second one.
    dodging(&mut trace, 400);
    dodging(&mut trace, 420);
    assert_eq!(guards_and_dodges(&trace), (1, 2));
}

/// A pinned enemy struck after the pin has run out was no opening to that blow.
#[test]
fn a_pin_that_has_run_out_is_no_opening() {
    let pin_steps = u32::from(Tuning::default().pin_steps);
    for (by, after, taken) in [
        (ME, pin_steps, 1),
        (ME, pin_steps + 1, 0),
        (ALLY, pin_steps, 1),
        (ALLY, pin_steps + 1, 0),
    ] {
        let mut trace = with_an_ally();
        trace.openings = vec![open(100, Stance::Ready)];
        trace.events = vec![
            at(100, Event::Pinned { who: FOE, by: ME }),
            hurt(100 + after, FOE, by, 25.0, Caught::Open),
        ];
        assert_eq!(used(&trace), (1, taken), "{by:?} {after}");
        let caddied = u32::from(by == ALLY) * taken;
        assert_eq!(scored(&trace, None).caddied, caddied, "{by:?} {after}");
    }
}

/// A swing that lands on a later step of its active time has less of it left to
/// wait out.
#[test]
fn a_blow_late_in_a_swing_leaves_the_player_free_sooner() {
    let tuning = Tuning::default();
    let quick = &tuning.quick;
    let soonest = quick.active + quick.recovery + quick.windup;
    let late = |left| {
        let mut trace = staggered_by_me(left);
        let kind = AttackKind::Quick;
        trace
            .events
            .insert(0, at(98, Event::Swung { who: ME, kind }));
        used(&trace)
    };
    assert_eq!(late(soonest - 2), (0, 0));
    assert_eq!(late(soonest - 1), (1, 0));
}

/// Redrawing one death in forty fights gives that death or none, which would read
/// as certainty.
#[test]
fn a_share_of_a_few_events_has_a_range_as_wide_as_so_few_allow() {
    let ranges = |events: u32| {
        let mut fights = vec![Facts::default(); 40];
        fights[0] = Facts {
            deaths: events,
            unseen_deaths: events,
            kills: events,
            openings: events,
            used: events,
            actions: [events, 0, 0, 0, 0],
            ..Facts::default()
        };
        let raw = fun::profile(Player::Passive, &fights, &fights).raw;
        [
            raw.unseen_death_share,
            raw.opening_kill_share,
            raw.openings_used_share,
            raw.top_action_share,
        ]
        .map(|m| {
            let m = m.expect("an event");
            (m.low, m.high)
        })
    };
    let [unseen, kills, openings, top] = ranges(1);
    for (low, high) in [unseen, openings, top] {
        assert!(low < 0.5 && high > 0.999, "{low} {high}");
    }
    assert!(kills.0 == 0.0 && kills.1 > 0.5, "{kills:?}");
    // With many, the fights redrawn are the range.
    let [unseen, ..] = ranges(30);
    assert_eq!(unseen, (1.0, 1.0));
}

/// M6 agency proxies: a still player is a turret, verb changes count, ally
/// damage concentrated on one enemy is full focus.
#[test]
fn agency_proxies_measure_turret_verbs_and_focus() {
    let mut trace = traced(10.0);
    trace.fighters.push(entrant(FighterId(2), Side::Blue));
    trace.fighters.push(entrant(FighterId(3), Side::Red));
    for (i, command) in trace.commands.iter_mut().enumerate() {
        command.guard = i % 2 == 0;
    }
    trace.events = vec![
        hurt(60, FOE, FighterId(2), 30.0, Caught::Open),
        hurt(120, FOE, FighterId(2), 10.0, Caught::Open),
    ];
    let facts = scored(&trace, None);
    assert!(facts.still > 90, "still {}", facts.still);
    // Part 7: switches are debounced sustained intent, so guard
    // toggling every tick counts twice in 600 ticks, not 599 times.
    assert_eq!(facts.verb_switches, 2, "switches {}", facts.verb_switches);
    assert_eq!(facts.ally_damage, 40.0);
    assert_eq!(facts.ally_damage_top, 40.0);
    let raw = alone(facts).raw;
    assert!(value(raw.turret_share).is_some_and(|v| v > 0.9));
    assert_eq!(value(raw.focus_share), Some(1.0));
    assert!(value(raw.verb_switches_a_minute).is_some_and(|v| v > 0.0));
}

#[test]
fn contact_agency_counts_only_the_contact_minute() {
    // Hand-computed: contact at tick 60 (first Hurt involving player),
    // contact minute 3600 ticks. Verb switches before contact count as
    // approach, in the window as contact, after it as resolution.
    let mut trace = traced(1.0);
    trace.steps = 7200;
    trace.commands = vec![Command::default(); 7200];
    trace.stances = vec![Stance::Ready; 7200];
    trace.samples = (0..=1200)
        .map(|i| Sample {
            tick: i * 6,
            pos: Vec2::ZERO,
            facing: Vec2::X,
            stance: Stance::Ready,
            nearest_enemy: 1.0,
            ally_spread: 0.0,
            to_ally_centroid: 0.0,
            aura_latency: 1.0,
            aura_correction: 1.0,
            aura_sources: 0,
        })
        .collect();
    trace.events = vec![hurt(60, FOE, ME, 1.0, Caught::Open)];
    // One switch in approach (tick 10), two in contact (100, 200),
    // one in resolution (4000): guard on/off toggles the verb class.
    for tick in [10usize, 500, 1000, 4000] {
        trace.commands[tick - 1].guard = true;
    }
    let facts = scored(&trace, None);
    assert_eq!(facts.phase_agency, [1, 2, 1], "debounced switches by phase");
    assert!(facts.phase_live[1] > 0);
    let profile = alone(facts);
    assert!(profile.raw.contact_agency_a_minute.is_some());
    assert!(profile.raw.approach_agency_a_minute.is_some());
}

#[test]
fn command_actions_and_overrides_are_counted() {
    use sim::company::{SquadId, SquadOrder};
    let mut trace = traced(1.0);
    trace.commands[10].squad_order = Some((SquadId(0), SquadOrder::Advance));
    trace.commands[20].adopt_target = Some(FOE);
    let facts = scored(&trace, None);
    assert_eq!(facts.command_actions, 1);
    assert_eq!(facts.overrides, 2);
}

#[test]
fn gate_arms_differ_only_where_they_say() {
    use sim::fun::gate::{Arm, Seat, run_arm, source_swap_max_diff};
    let file = ScenarioFile::from_ron(include_str!("../../../content/scenarios/company-mixed.ron"))
        .expect("company-mixed loads");
    let mut tuning = Tuning::default();
    assert_eq!(source_swap_max_diff(&tuning), 0.0, "same row, same field");
    // The shipped 600 steps is longer than this fight, so committed orders
    // would never be issued in it. 180 is still far apart from spam's 10.
    tuning.gate.committed_cadence_ticks = 180;
    let on = run_arm(&file, &tuning, 1, 4, Arm::AllOn, Seat::Archer);
    let off = run_arm(&file, &tuning, 1, 4, Arm::AdoptionOff, Seat::Archer);
    assert!(on.facts.adoptions > 0, "adoption on records events");
    assert_eq!(off.facts.adoptions, 0, "adoption off records none");
    let spam = run_arm(&file, &tuning, 1, 4, Arm::OrderSpam, Seat::Command);
    let committed = run_arm(&file, &tuning, 1, 4, Arm::CommittedOrders, Seat::Command);
    assert!(
        spam.facts.command_actions > committed.facts.command_actions,
        "spam issues more: {} vs {}",
        spam.facts.command_actions,
        committed.facts.command_actions
    );
    // Recorded, not asserted: at the shipped latency an order lands
    // inside the spam cadence, so spam executes often; whether it
    // beats committed orders on outcome is the gate's question.
    assert!(spam.executed_order_changes > 0.0);
    assert!(committed.executed_order_changes > 0.0);
}

#[test]
fn formation_ablation_zeroes_correction() {
    use sim::execution::correction_mv;
    use sim::scenario::Scenario;
    use sim::world::World;
    let file = ScenarioFile::from_ron(include_str!("../../../content/scenarios/company-mixed.ron"))
        .expect("loads");
    let scenario: Scenario = file.expand(1);
    let mut world = World::new(&scenario, Tuning::default(), 1);
    let own = world.fighters[0].clone();
    let slot = own.pos + Vec2::new(3.0, 0.0);
    assert!(correction_mv(&world, &own, slot).length() > 0.0);
    world.ablations.formation = false;
    assert_eq!(correction_mv(&world, &own, slot), Vec2::ZERO);
}
