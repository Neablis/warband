//! A trace is what the battle report and the fun scores read. It must not change
//! the fight, and must not miss or make up any of it.

use sim::combat::Event;
use sim::fight::{self, PerSeed};
use sim::fighter::{FighterId, Stance};
use sim::policy::{Played, Player};
use sim::scenario::{Scenario, by_name};
use sim::trace::{SAMPLE_EVERY, StepView, Trace};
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

/// What part 7's four scores read of the player.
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

/// The slot is named even when its own AI fights it, as it does with no stand-in.
#[test]
fn with_no_stand_in_the_slot_is_still_followed() {
    let duel = shipped("duel");
    let (_, trace) = Trace::of(&duel, &Tuning::default(), 1, fight::MAX_STEPS);
    assert_eq!(trace.player, Some(FighterId(0)));
    assert!(!trace.samples.is_empty());
}
