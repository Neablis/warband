//! What each stand-in does in the player's slot.

use sim::combat::Event;
use sim::fight::{self, Control, Draw, PerSeed, Swapped};
use sim::fighter::Stance;
use sim::policy::{Played, Player};
use sim::scenario::{Scenario, by_name};
use sim::scenario_file::ScenarioFile;
use sim::trace::{StepView, Trace};
use sim::tuning::Tuning;

#[expect(clippy::expect_used, reason = "a test helper")]
fn shipped(name: &str) -> Scenario {
    by_name(name).expect("built in")
}

fn trace(source: &impl PerSeed, seed: u64) -> Trace {
    Trace::of(source, &Tuning::default(), seed, fight::MAX_STEPS).1
}

/// Attacks and shoves the player began.
fn started(trace: &Trace) -> usize {
    let player = trace.player;
    trace
        .events
        .iter()
        .filter(|t| matches!(t.event, Event::WindUpStarted { who, .. } if Some(who) == player))
        .count()
}

#[test]
fn passive_never_attacks_in_400_duels() {
    let duel = shipped("duel");
    let passive = Played(&duel, Player::Passive);
    for seed in 1..=400 {
        let trace = trace(&passive, seed);
        assert_eq!(started(&trace), 0, "seed {seed}");
        let still = |c: &sim::command::Command| {
            c.mv == glam::Vec2::ZERO && !c.attack_pressed && !c.dodge_pressed && !c.shove_pressed
        };
        assert!(trace.commands.iter().all(still), "seed {seed}");
        assert!(
            trace.commands.first().is_some_and(|c| c.guard),
            "seed {seed}"
        );
    }
}

#[test]
fn absent_leaves_the_slot_empty() {
    let duel = shipped("champion-v-twenty");
    let trace = trace(&Played(&duel, Player::Absent), 1);
    assert_eq!(trace.player, None);
    assert!(trace.commands.is_empty());
    assert_eq!(trace.fighters.len(), duel.spawns.len() - 1);
    let gone = duel.player.and_then(|i| duel.spawns.get(i)).map(|s| s.pos);
    assert!(trace.fighters.iter().all(|f| Some(f.start) != gone));
}

#[test]
fn reckless_attacks_and_never_guards_or_dodges() {
    let duel = shipped("duel");
    let reckless = Played(&duel, Player::Reckless);
    for seed in 1..=100 {
        let trace = trace(&reckless, seed);
        assert!(started(&trace) > 0, "seed {seed}: never attacked");
        assert!(
            trace.commands.iter().all(|c| !c.guard && !c.dodge_pressed),
            "seed {seed}"
        );
        assert!(
            trace.samples.iter().all(|s| s.stance != Stance::Guarding),
            "seed {seed}"
        );
    }
}

/// Against one who only guards there is never an opening, so blocking first means
/// never attacking. Against a fighter it guards from the start and does strike back.
#[test]
fn cautious_blocks_first() {
    let mut dummy = shipped("duel");
    if let Some(other) = dummy.spawns.get_mut(1) {
        other.stands = true;
    }
    let trace_dummy = trace(&Played(&dummy, Player::Cautious), 1);
    assert_eq!(started(&trace_dummy), 0, "attacked a raised guard");
    assert!(trace_dummy.commands.iter().all(|c| c.guard));
    let duel = shipped("duel");
    let mut attacks = 0;
    for seed in 1..=50 {
        let trace = trace(&Played(&duel, Player::Cautious), seed);
        assert!(
            trace.commands.first().is_some_and(|c| c.guard),
            "seed {seed}"
        );
        attacks += started(&trace);
    }
    assert!(attacks > 0, "it never answered");
}

/// The AI stand-in at a fighter's own skill is that fighter, so what differs at
/// another skill, or with another stand-in, is the player and nothing else.
#[test]
fn the_ai_stand_in_at_its_own_skill_fights_as_the_fighter_would() {
    let tuning = Tuning::default();
    for name in ["duel", "champion-v-twenty"] {
        let scenario = shipped(name);
        let own = scenario.player.and_then(|i| scenario.spawns.get(i));
        let skill = own.map_or(-1.0, |s| s.ai_skill);
        for seed in 1..=10 {
            let alone = fight::run(&scenario, &tuning, seed, fight::MAX_STEPS, None);
            let stood = Played(&scenario, Player::Ai(skill));
            let stood = fight::run(&stood, &tuning, seed, fight::MAX_STEPS, None);
            assert_eq!(stood, alone, "{name}, seed {seed}");
        }
    }
}

#[test]
fn each_stand_in_gives_the_same_fights_on_1_job_and_on_4() {
    let duel = shipped("duel");
    let tuning = Tuning::default();
    for player in [
        Player::Ai(0.5),
        Player::Passive,
        Player::Absent,
        Player::Reckless,
        Player::Cautious,
    ] {
        let run = |jobs| {
            let control = Control {
                jobs,
                ..Control::default()
            };
            fight::run_each(&Played(&duel, player), &tuning, 1, 100, &control)
        };
        assert_eq!(run(1), run(4), "{player}");
    }
}

#[test]
fn a_stand_in_is_read_by_its_name() {
    for player in [
        Player::Ai(0.8),
        Player::Passive,
        Player::Absent,
        Player::Reckless,
        Player::Cautious,
    ] {
        assert_eq!(player.to_string().parse(), Ok(player));
    }
    assert!("ai:1.5".parse::<Player>().is_err());
    assert!("timid".parse::<Player>().is_err());
}

/// The player's slot is the only one a stand-in touches.
#[test]
fn a_stand_in_leaves_everyone_else_as_they_were() {
    let scenario = shipped("champion-v-twenty");
    let played = Played(&scenario, Player::Ai(0.9)).per_seed(1).into_owned();
    let changed: Vec<u32> = (0u32..)
        .zip(played.spawns.iter().zip(&scenario.spawns))
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| i)
        .collect();
    let player = scenario.player.and_then(|i| u32::try_from(i).ok());
    assert_eq!(changed, player.into_iter().collect::<Vec<_>>());
}

/// The two that walk at the enemy turn to it, and first swing from just within reach,
/// neither short of it nor from too far.
#[test]
#[expect(clippy::expect_used, reason = "the file is written here")]
fn reckless_and_cautious_walk_into_reach_facing_the_enemy() {
    let file = ScenarioFile::from_ron(
        "(version: 1, player: Some((group: \"a\", slot: 0)), groups: [\
         (id: \"a\", side: Blue, count: 1, at: (-4.0, 0.0)),\
         (id: \"b\", side: Red, count: 1, at: (2.0, 3.0), stands: true)])",
    );
    let file = file.expect("a scenario");
    let tuning = Tuning::default();
    let reach = tuning.quick.reach + tuning.body_radius - 0.1;
    for player in [Player::Reckless, Player::Cautious] {
        let mut apart = Vec::new();
        let mut off = f32::MAX;
        let mut watch = |view: &StepView<'_>| {
            if let [own, enemy] = view.world.fighters.as_slice() {
                let toward = enemy.pos - own.pos;
                apart.push(toward.length());
                off = own.facing.angle_to(toward).abs();
            }
        };
        let played = Played(&file, player);
        fight::run(&played, &tuning, 1, 300, Some(&mut watch));
        let last = apart.last().copied().unwrap_or(f32::MAX);
        // One step's walk is under a tenth of a metre.
        assert!(
            last <= reach && last > reach - 0.1,
            "{player}: stopped {last} off"
        );
        assert!(off < 0.1, "{player}: faced {off} radians away");
    }
}

/// A stand-in stays when the sides are exchanged, and keeps the file's rule on a
/// fight with no blows.
#[test]
#[expect(clippy::expect_used, reason = "the file is written here")]
fn a_stand_in_lasts_through_a_swap_and_keeps_the_stalemate_rule() {
    for (rule, draw) in [(true, Draw::NoBlows), (false, Draw::TimeUp)] {
        let file = ScenarioFile::from_ron(&format!(
            "(version: 1, stalemate_draw: {rule}, player: Some((group: \"a\", slot: 0)), groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-4.0, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: (4.0, 0.0), stands: true)])"
        ));
        let file = file.expect("a scenario");
        let stood = Played(&file, Player::Passive);
        let tuning = Tuning::default();
        for result in [
            fight::run(&stood, &tuning, 1, 30 * 60, None),
            fight::run(&Swapped(&stood), &tuning, 1, 30 * 60, None),
        ] {
            // A passive player never walks over, so nobody is ever hurt.
            assert_eq!(result.draw, Some(draw), "rule {rule}");
        }
        assert_eq!(Swapped(&stood).player(), Some(Player::Passive));
    }
}

#[test]
fn an_absent_player_past_the_last_fighter_removes_nobody() {
    let mut duel = shipped("duel");
    duel.player = Some(duel.spawns.len());
    let played = Played(&duel, Player::Absent).per_seed(1).into_owned();
    assert_eq!(played.spawns, duel.spawns);
}
