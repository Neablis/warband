//! A trace is what the battle report and the raw measures read. It must not change
//! the fight, and must not miss or make up any of it.

use sim::combat::{Caught, Event};
use sim::fight::{self, PerSeed, Swapped};
use sim::fighter::{AttackKind, FighterId, Stance};
use sim::policy::{Played, Player};
use sim::scenario::{Scenario, by_name};
use sim::scenario_file::ScenarioFile;
use sim::trace::{Entrant, SAMPLE_EVERY, StepView, Timed, Trace};
use sim::tuning::Tuning;

#[expect(clippy::expect_used, reason = "a test helper")]
fn shipped(name: &str) -> Scenario {
    by_name(name).expect("built in")
}

fn watched_is_as_unwatched(source: &impl PerSeed, seed: u64) {
    let tuning = Tuning::default();
    let alone = fight::run(source, &tuning, seed, fight::MAX_STEPS, None);
    let (watched, trace) = Trace::of(source, &tuning, seed, fight::MAX_STEPS);
    assert_eq!(watched, alone, "seed {seed}");
    assert_eq!(trace.steps, alone.steps, "seed {seed}");
}

#[test]
fn a_watched_fight_ends_in_the_same_state_as_an_unwatched_one() {
    for name in ["duel", "one-v-three", "champion-v-twenty"] {
        let scenario = shipped(name);
        for seed in 1..=4 {
            watched_is_as_unwatched(&scenario, seed);
            watched_is_as_unwatched(&Played(&scenario, Player::Cautious), seed);
        }
    }
}

/// What part 6 adds up: each blow's damage, to the last point of health.
#[test]
fn a_trace_adds_up_to_the_health_lost_and_the_fallen() {
    let scenario = shipped("champion-v-twenty");
    let tuning = Tuning::default();
    let mut trace = Trace::default();
    let mut health = Vec::new();
    let mut down = 0;
    let mut watch = |view: &StepView<'_>| {
        trace.observe(view);
        health = view.world.fighters.iter().map(|f| f.health).collect();
        let fallen = view.world.fighters.iter();
        down = fallen.filter(|f| f.stance == Stance::Down).count();
    };
    fight::run(&scenario, &tuning, 1, fight::MAX_STEPS, Some(&mut watch));
    assert_eq!(trace.fighters.len(), scenario.spawns.len());
    let damage = trace.damage();
    for (entrant, left) in trace.fighters.iter().zip(&health) {
        let taken: f32 = damage
            .iter()
            .filter(|d| d.who == entrant.id)
            .map(|d| d.amount)
            .sum();
        let lost = entrant.max_health - left;
        assert!(
            (taken - lost).abs() < 0.01,
            "{:?}: {taken} dealt, {lost} lost",
            entrant.id
        );
    }
    let fell = trace.events.iter();
    let fell = fell.filter(|t| matches!(t.event, Event::Fell { .. }));
    assert_eq!(fell.count(), down);
    assert!(down > 0);
    let hurt: Vec<_> = trace
        .events
        .iter()
        .filter_map(|t| match t.event {
            Event::Hurt { who, by, .. } => Some((t.tick, by, who)),
            _ => None,
        })
        .collect();
    let named: Vec<_> = damage.iter().map(|d| (d.tick, d.by, d.who)).collect();
    assert_eq!(named, hurt);
    let side = |id: FighterId| trace.fighters.iter().find(|f| f.id == id).map(|f| f.side);
    assert!(damage.iter().all(|d| side(d.by) != side(d.who)));
    assert!(
        trace
            .events
            .windows(2)
            .all(|w| matches!(w, [a, b] if a.tick <= b.tick))
    );
}

#[test]
fn contact_is_the_first_blow_either_way_and_none_for_one_never_reached() {
    let scenario = shipped("champion-v-twenty");
    let (_, trace) = Trace::of(&scenario, &Tuning::default(), 1, fight::MAX_STEPS);
    let first = trace.damage().first().copied().expect_blow();
    for who in [first.by, first.who] {
        assert!(trace.first_contact(who).is_some_and(|t| t <= first.tick));
    }
    let nobody = FighterId(1000);
    assert_eq!(trace.first_contact(nobody), None);
    // Too short for anyone to have crossed the field.
    let (_, early) = Trace::of(&scenario, &Tuning::default(), 1, 30);
    assert!((0..21).all(|id| early.first_contact(FighterId(id)).is_none()));
}

trait ExpectBlow<T> {
    fn expect_blow(self) -> T;
}

impl<T> ExpectBlow<T> for Option<T> {
    #[expect(clippy::expect_used, reason = "a test helper")]
    fn expect_blow(self) -> T {
        self.expect("a blow landed")
    }
}

/// What the raw measures read of the player.
#[test]
fn a_trace_follows_the_player() {
    let duel = shipped("duel");
    let tuning = Tuning::default();
    let (mut openings, mut warnings, mut attacks) = (0, 0, 0);
    for seed in 1..=10 {
        let played = Played(&duel, Player::Ai(0.8));
        let (result, trace) = Trace::of(&played, &tuning, seed, fight::MAX_STEPS);
        assert_eq!(trace.player, Some(FighterId(0)));
        assert_eq!(trace.commands.len(), result.steps as usize);
        assert_eq!(trace.stances.len(), result.steps as usize);
        for sample in trace.samples.iter().skip(1) {
            let after = trace.stances.get(sample.tick as usize - 1);
            assert_eq!(after, Some(&sample.stance), "step {}", sample.tick);
        }
        let ticks: Vec<u32> = trace.samples.iter().map(|s| s.tick).collect();
        let every: Vec<u32> = (0..=result.steps).step_by(SAMPLE_EVERY as usize).collect();
        assert_eq!(ticks, every);
        assert!(trace.samples.iter().all(|s| s.nearest_enemy > 0.0));
        assert!(trace.openings.iter().all(|o| o.who == FighterId(1)));
        assert!(
            trace
                .warnings
                .iter()
                .all(|w| w.by == FighterId(1) && w.distance > 0.0 && w.off_facing >= 0.0)
        );
        openings += trace.openings.len();
        warnings += trace.warnings.len();
        attacks += trace.commands.iter().filter(|c| c.attack_pressed).count();
    }
    assert!(openings > 0, "no opening seen");
    assert!(warnings > 0, "no wind-up seen");
    assert!(attacks > 0, "the player never pressed attack");
}

/// The slot is named even when its own AI fights it, as it does with no stand-in,
/// and what it did is what that AI chose.
#[test]
fn with_no_stand_in_the_slot_is_still_followed() {
    let duel = shipped("duel");
    let tuning = Tuning::default();
    let (result, trace) = Trace::of(&duel, &tuning, 1, fight::MAX_STEPS);
    assert_eq!(trace.player, Some(FighterId(0)));
    assert!(!trace.samples.is_empty());
    let own = duel.player.and_then(|i| duel.spawns.get(i));
    let skill = own.map_or(-1.0, |s| s.ai_skill);
    let stood = Played(&duel, Player::Ai(skill));
    let (same, stood) = Trace::of(&stood, &tuning, 1, fight::MAX_STEPS);
    assert_eq!(result, same);
    assert_eq!(trace.commands, stood.commands);
    assert!(trace.commands.iter().any(|c| c.attack_pressed));
}

/// Two blows on one step take what was left between them, by their size, so the one
/// with the higher id is not left with nothing.
#[test]
fn blows_that_overshoot_on_one_step_share_what_was_left() {
    let (_, mut trace) = Trace::of(&shipped("champion-v-twenty"), &Tuning::default(), 1, 0);
    let (victim, first, second) = (FighterId(0), FighterId(1), FighterId(2));
    let hurt = |tick, by, amount| Timed {
        tick,
        event: Event::Hurt {
            who: victim,
            by,
            kind: AttackKind::Quick,
            amount,
            caught: Caught::Open,
        },
    };
    if let Some(entrant) = trace.fighters.first_mut() {
        entrant.max_health = 30.0;
    }
    trace.events = vec![
        hurt(1, first, 20.0),
        hurt(2, first, 20.0),
        hurt(2, second, 45.0),
    ];
    let got: Vec<_> = trace.damage().iter().map(|d| (d.by, d.amount)).collect();
    let want = [
        (first, 20.0),
        (first, 10.0 * 20.0 / 65.0),
        (second, 10.0 * 45.0 / 65.0),
    ];
    assert_eq!(got.len(), want.len());
    for ((by, amount), (who, wanted)) in got.iter().zip(want) {
        assert_eq!(*by, who);
        assert!((amount - wanted).abs() < 1e-4, "{got:?}");
    }
}

#[test]
fn an_entrant_carries_its_scenario_group() {
    let file = ScenarioFile::from_ron(
        "(version: 1, player: Some((group: \"a\", slot: 0)), groups: [\
         (id: \"a\", side: Blue, count: 2, at: (-3.0, 0.0)),\
         (id: \"b\", side: Red, count: 3, at: (3.0, 0.0))])",
    )
    .expect("a scenario");
    let stood = Played(&file, Player::Absent);
    let tuning = Tuning::default();
    for (_, trace) in [
        Trace::of(&file, &tuning, 1, 1),
        Trace::of(&Swapped(&stood), &tuning, 1, 1),
    ] {
        let groups: Vec<_> = trace.fighters.iter().map(|f| trace.group(f.id)).collect();
        let want = ["a", "a", "b", "b", "b"].map(Some);
        assert_eq!(groups, want);
    }
    let (_, unfiled) = Trace::of(&shipped("duel"), &tuning, 1, 1);
    assert_eq!(unfiled.group(FighterId(0)), None);
}

/// Openings, warnings and samples against what the world showed, in a melee where
/// enemies are pinned, staggered, felled and left behind.
#[test]
fn the_players_openings_warnings_and_nearest_enemy_are_the_worlds() {
    let file = ScenarioFile::from_ron(
        "(version: 1, player: Some((group: \"a\", slot: 2)), groups: [\
         (id: \"a\", side: Blue, count: 6, at: (-3.0, 0.0)),\
         (id: \"b\", side: Red, count: 6, at: (3.0, 0.0))])",
    )
    .expect("a scenario");
    let tuning = Tuning::default();
    let reach = tuning.heavy.reach + tuning.body_radius;
    let mut pinned_alone = 0;
    let mut pinned_guarding = 0;
    for seed in 1..=10 {
        let mut trace = Trace::default();
        let mut openings = Vec::new();
        let mut warnings = Vec::new();
        let mut samples = Vec::new();
        let mut was = [false; 12];
        let mut watch = |view: &StepView<'_>| {
            trace.observe(view);
            let tick = view.world.tick;
            let fighters = &view.world.fighters;
            let own = view
                .player
                .and_then(|p| fighters.iter().find(|f| f.id == p));
            let own = own.expect("a player");
            let enemies = || fighters.iter().filter(|f| f.side != own.side);
            if tick.is_multiple_of(SAMPLE_EVERY) {
                let up = enemies().filter(|f| f.stance != Stance::Down);
                let near = up.map(|f| f.pos.distance(own.pos));
                samples.push(near.fold(f32::INFINITY, f32::min));
            }
            if own.stance == Stance::Down {
                return;
            }
            for (f, was) in fighters.iter().zip(&mut was) {
                let reeling = matches!(
                    f.stance,
                    Stance::Recovery { .. } | Stance::Staggered { .. } | Stance::Broken { .. }
                );
                let pinned = f.pinned_left > 0 && f.stance != Stance::Guarding;
                pinned_guarding += u32::from(f.pinned_left > 0 && f.stance == Stance::Guarding);
                let open =
                    f.side != own.side && (reeling || pinned) && f.pos.distance(own.pos) <= reach;
                if open && !*was {
                    openings.push((tick, f.id));
                    pinned_alone += u32::from(!reeling);
                }
                *was = open;
            }
            for event in view.events {
                if let Event::WindUpStarted { who, .. } = *event
                    && let Some(by) = enemies().find(|f| f.id == who)
                {
                    let toward = by.pos - own.pos;
                    let off = own.facing.angle_to(toward).abs();
                    warnings.push((tick, who, toward.length(), off));
                }
            }
        };
        fight::run(&file, &tuning, seed, fight::MAX_STEPS, Some(&mut watch));
        let seen: Vec<_> = trace.openings.iter().map(|o| (o.tick, o.who)).collect();
        assert_eq!(seen, openings, "seed {seed}");
        let near: Vec<f32> = trace.samples.iter().map(|s| s.nearest_enemy).collect();
        assert_eq!(near, samples, "seed {seed}");
        assert_eq!(trace.warnings.len(), warnings.len(), "seed {seed}");
        for (got, (tick, who, distance, off)) in trace.warnings.iter().zip(&warnings) {
            assert_eq!((got.tick, got.by), (*tick, *who), "seed {seed}");
            assert!((got.distance - distance).abs() < 1e-4, "seed {seed}");
            assert!((got.off_facing - off).abs() < 1e-3, "seed {seed}");
        }
    }
    assert!(pinned_alone > 0, "no enemy was open only for being pinned");
    assert!(pinned_guarding > 0, "no enemy was pinned with its guard up");
}

#[test]
fn an_entrant_is_worth_its_levels_points() {
    let (_, trace) = Trace::of(&shipped("champion-v-twenty"), &Tuning::default(), 1, 1);
    let points: Vec<f32> = trace.fighters.iter().map(Entrant::points).collect();
    let levels = trace.fighters.iter().map(|f| sim::power::points(f.level));
    assert_eq!(points, levels.collect::<Vec<_>>());
    assert!(points.iter().any(|&p| p > 1.0));
}
