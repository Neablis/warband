//! Attribution: should this result be fixed by tuning a troop, or by
//! changing the scenario around it?
//!
//! Eight arms fight the same seeds. Every arm expands the scenario
//! file under the fight's seed first (`ScenarioFile::expand` may roll
//! skill and jitter per seed) and then changes only its named factor,
//! so each arm is paired seed-for-seed with the baseline and the
//! delta's confidence interval is the paired difference, not two
//! independent rates. Blue's score is win 1, draw 0.5, loss 0.
//!
//! The arms: the baseline as written; skill equalized (every
//! `ai_skill` set to the ordinary soldier's); terrain flattened (no
//! battlefield); setup neutralized (no objective, every order
//! Advance); matchup mirrored (red's troop kinds replaced by blue's
//! kind multiset, cyclically in spawn order); all four neutralizations
//! together; sides swapped (colours exchanged, x mirrored, objective
//! centre mirrored, ground left as it is); and the focus troop —
//! blue's most common class — swapped for Warrior (Shield when the
//! focus is Warrior). Counts, levels, positions and skills stay put
//! unless the named factor changes them; mirror and focus change the
//! troop kind only, so arrows, skills, abilities and modifiers ride
//! along. A player slot, if the scenario has one, is AI-driven in
//! every arm, as in a plain batch run.

use std::borrow::Cow;

use sim::combat::Event;
use sim::command::Command;
use sim::commander::AiCommander;
use sim::driver::Driver;
use sim::fight::{self, Draw, FightResult, PerSeed};
use sim::fighter::Side;
use sim::fighter::Stance;
use sim::scenario::{ORDINARY_SKILL, Objective, Scenario};
use sim::scenario_file::ScenarioFile;
use sim::troops::{Order, TroopKind};
use sim::tuning::Tuning;
use sim::world::STEPS_PER_SECOND;
use sim::world::World;

use crate::Format;

mod report;
use crate::format_json::quoted;
use report::{json, judge, text};

/// Blue scores inside this band carry no tuning signal.
const BAND: (f64, f64) = (0.40, 0.60);
/// An ablation must move the score at least this far toward 50%
/// (10 points) before it may name the factor.
const THRESHOLD: f64 = 0.10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Arm {
    Baseline,
    SkillEqualized,
    TerrainFlat,
    SetupNeutral,
    MatchupMirror,
    AllNeutral,
    SidesSwapped,
    FocusTroopSwap,
}

impl Arm {
    const ALL: [Arm; 8] = [
        Arm::Baseline,
        Arm::SkillEqualized,
        Arm::TerrainFlat,
        Arm::SetupNeutral,
        Arm::MatchupMirror,
        Arm::AllNeutral,
        Arm::SidesSwapped,
        Arm::FocusTroopSwap,
    ];

    /// The single-factor ablations that may name the verdict.
    const FACTORS: [Arm; 4] = [
        Arm::SkillEqualized,
        Arm::TerrainFlat,
        Arm::SetupNeutral,
        Arm::MatchupMirror,
    ];

    fn name(self) -> &'static str {
        match self {
            Arm::Baseline => "baseline",
            Arm::SkillEqualized => "skill-equalized",
            Arm::TerrainFlat => "terrain-flat",
            Arm::SetupNeutral => "setup-neutral",
            Arm::MatchupMirror => "matchup-mirror",
            Arm::AllNeutral => "all-neutral",
            Arm::SidesSwapped => "sides-swapped",
            Arm::FocusTroopSwap => "focus-troop-swap",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    TuneTroop,
    TuneScenario,
    TuneMatchup,
    Skill,
    NoSignal,
    Inconclusive,
}

impl Verdict {
    fn token(self) -> &'static str {
        match self {
            Verdict::TuneTroop => "tune-troop",
            Verdict::TuneScenario => "tune-scenario",
            Verdict::TuneMatchup => "tune-matchup",
            Verdict::Skill => "skill",
            Verdict::NoSignal => "no-signal",
            Verdict::Inconclusive => "inconclusive",
        }
    }
}

/// One arm's fights, added up. `delta` and its interval are the
/// paired per-seed score difference against the baseline, as shares
/// (0.10 is 10 points).
#[derive(Clone, Copy, Debug)]
pub(super) struct ArmStat {
    arm: Arm,
    blue_wins: u32,
    red_wins: u32,
    draws: u32,
    score: f64,
    delta: f64,
    ci_low: f64,
    ci_high: f64,
    median_seconds: f64,
}

impl ArmStat {
    fn fights(&self) -> u32 {
        self.blue_wins + self.red_wins + self.draws
    }

    fn blue_win_rate(&self) -> f64 {
        f64::from(self.blue_wins) / f64::from(self.fights().max(1))
    }

    /// Paired movement of at least the threshold in the direction
    /// of 50%, with an interval that excludes no change. Overshoot
    /// past 50% still qualifies: the arm passed through even on
    /// its way to the other side, so the factor over-explains
    /// rather than failing to explain.
    fn qualifies(&self, baseline: f64) -> bool {
        let toward = (baseline > 0.5 && self.delta < 0.0) || (baseline < 0.5 && self.delta > 0.0);
        toward && self.delta.abs() >= THRESHOLD - 1e-9 && (self.ci_low > 0.0 || self.ci_high < 0.0)
    }
}

pub(crate) fn attribute_report(
    file: &ScenarioFile,
    tuning: &Tuning,
    seed: u64,
    fights: u32,
    jobs: usize,
    format: Format,
) -> Result<String, String> {
    if fights == 0 {
        return Err(format!(
            "{}: attribution needs at least one fight",
            file.name
        ));
    }
    let first = file.expand(seed);
    let count = |side: Side| first.spawns.iter().filter(|s| s.side == side).count();
    let (blue, red) = (count(Side::Blue), count(Side::Red));
    if blue == 0 || red == 0 {
        return Err(format!(
            "{}: attribution needs fighters on both sides (blue {blue}, red {red})",
            file.name
        ));
    }
    let Some(focus) = focus_troop(&first) else {
        return Err(format!("{}: no blue troop to focus on", file.name));
    };
    let results = run_arms(file, tuning, seed, fights, jobs.max(1), focus);
    let stats = summarise(&results);
    let (verdict, why) = judge(&stats, focus);
    Ok(match format {
        Format::Text => text(file, seed, fights, focus, &stats, verdict, &why),
        Format::Json => json(file, seed, fights, focus, &stats, verdict, &why),
    })
}

/// The scenario file with one arm's change applied after expansion,
/// so the per-seed rolls are the baseline's own.
struct ArmSource<'a> {
    file: &'a ScenarioFile,
    arm: Arm,
    focus: TroopKind,
}

impl PerSeed for ArmSource<'_> {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        let mut scenario = self.file.expand(seed);
        apply_arm(&mut scenario, self.arm, self.focus);
        Cow::Owned(scenario)
    }

    fn stalemate_draw(&self) -> bool {
        self.file.stalemate_draw
    }
}

fn apply_arm(scenario: &mut Scenario, arm: Arm, focus: TroopKind) {
    match arm {
        Arm::Baseline => {}
        Arm::SkillEqualized => equalize_skill(scenario),
        Arm::TerrainFlat => scenario.battlefield = None,
        Arm::SetupNeutral => neutral_setup(scenario),
        Arm::MatchupMirror => mirror_matchup(scenario),
        Arm::AllNeutral => {
            equalize_skill(scenario);
            scenario.battlefield = None;
            neutral_setup(scenario);
            mirror_matchup(scenario);
        }
        Arm::SidesSwapped => swap_sides(scenario),
        Arm::FocusTroopSwap => swap_focus(scenario, focus),
    }
}

fn equalize_skill(scenario: &mut Scenario) {
    for spawn in &mut scenario.spawns {
        spawn.ai_skill = ORDINARY_SKILL;
    }
}

fn neutral_setup(scenario: &mut Scenario) {
    scenario.objective = Objective::None;
    for spawn in &mut scenario.spawns {
        spawn.order = Some(Order::Advance);
    }
}

/// Red keeps its counts, levels, skills, positions and orders; only
/// its troop kinds become blue's, in blue's spawn order, cycling
/// when red is the larger side and truncating when it is smaller.
fn mirror_matchup(scenario: &mut Scenario) {
    let blue_kinds: Vec<TroopKind> = scenario
        .spawns
        .iter()
        .filter(|s| s.side == Side::Blue)
        .map(|s| s.troop)
        .collect();
    if blue_kinds.is_empty() {
        return;
    }
    let mut next = blue_kinds.iter().cycle();
    for spawn in scenario.spawns.iter_mut().filter(|s| s.side == Side::Red) {
        if let Some(kind) = next.next() {
            spawn.troop = *kind;
        }
    }
}

/// Colours exchanged and x mirrored, objective centre included, so
/// the swapped fight is the same fight from the other end. The
/// battlefield spec is untouched: the ground stays where it was,
/// which is what makes the arm read end advantage.
fn swap_sides(scenario: &mut Scenario) {
    for spawn in &mut scenario.spawns {
        spawn.side = spawn.side.other();
        spawn.pos.x = -spawn.pos.x;
    }
    if let Objective::HoldGround { center, .. } = &mut scenario.objective {
        center.x = -center.x;
    }
}

/// Blue's most common class. Ties go to the earlier kind in
/// `TroopKind::ALL`, so the focus never depends on spawn order.
fn focus_troop(scenario: &Scenario) -> Option<TroopKind> {
    let mut best: Option<(TroopKind, usize)> = None;
    for kind in TroopKind::ALL {
        let count = scenario
            .spawns
            .iter()
            .filter(|s| s.side == Side::Blue && s.troop == kind)
            .count();
        if count > 0 && best.is_none_or(|(_, most)| count > most) {
            best = Some((kind, count));
        }
    }
    best.map(|(kind, _)| kind)
}

pub(super) fn replacement_for(focus: TroopKind) -> TroopKind {
    match focus {
        TroopKind::Warrior => TroopKind::Shield,
        TroopKind::Shield | TroopKind::Archer => TroopKind::Warrior,
    }
}

fn swap_focus(scenario: &mut Scenario, focus: TroopKind) {
    let replacement = replacement_for(focus);
    for spawn in scenario
        .spawns
        .iter_mut()
        .filter(|s| s.side == Side::Blue && s.troop == focus)
    {
        spawn.troop = replacement;
    }
}

/// Every arm on every seed, chunked over `jobs` threads. Results
/// come back per arm in seed order whatever order threads finish
/// in, so the report is the same for any job count.
fn run_arms(
    file: &ScenarioFile,
    tuning: &Tuning,
    seed: u64,
    fights: u32,
    jobs: usize,
    focus: TroopKind,
) -> Vec<Vec<FightResult>> {
    let per_arm = fights as usize;
    let total = Arm::ALL.len() * per_arm;
    let chunk = total.div_ceil(jobs.min(total).max(1)).max(1);
    let chunks: Vec<Vec<usize>> = (0..total)
        .collect::<Vec<_>>()
        .chunks(chunk)
        .map(<[usize]>::to_vec)
        .collect();
    let mut done: Vec<(usize, FightResult)> = std::thread::scope(|scope| {
        let handles: Vec<_> = chunks
            .iter()
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|&at| {
                            let arm = Arm::ALL[at / per_arm];
                            let fight_seed = seed.wrapping_add((at % per_arm) as u64);
                            let result = run_one(file, tuning, fight_seed, arm, focus);
                            (at, result)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|e| std::panic::resume_unwind(e))
            })
            .collect()
    });
    done.sort_unstable_by_key(|&(at, _)| at);
    let mut arms: Vec<Vec<FightResult>> = Arm::ALL.iter().map(|_| Vec::new()).collect();
    for (at, result) in done {
        arms[at / per_arm].push(result);
    }
    arms
}

/// One arm's fight. Line fights get an AI commander on both sides,
/// as the terrain measure does: their orders are Hold and nobody
/// would ever move, so every arm would draw at the quiet cutoff and
/// attribute nothing. Other scenarios fight as plain batch runs do.
fn run_one(
    file: &ScenarioFile,
    tuning: &Tuning,
    seed: u64,
    arm: Arm,
    focus: TroopKind,
) -> FightResult {
    let source = ArmSource { file, arm, focus };
    let scenario = &*source.per_seed(seed);
    if !scenario.line_fight {
        return fight::run(&source, tuning, seed, fight::MAX_STEPS, None);
    }
    let mut world = World::new(scenario, tuning.clone(), seed);
    let mut driver = Driver::new(&world, seed);
    let mut blue = AiCommander::new(Side::Blue);
    let mut red = AiCommander::new(Side::Red);
    let mut events = Vec::new();
    let mut last_blow = 0;
    let mut quiet = false;
    while !world.is_over() && world.tick < fight::MAX_STEPS && !quiet {
        let blue_decision = blue.decide(&world);
        let red_decision = red.decide(&world);
        blue.apply(&mut world, &blue_decision);
        red.apply(&mut world, &red_decision);
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
        if events
            .iter()
            .any(|e| matches!(e, Event::Hurt { .. } | Event::Fell { .. }))
        {
            last_blow = world.tick;
        }
        quiet = scenario.stalemate_draw && world.tick - last_blow >= 20 * STEPS_PER_SECOND as u32;
    }
    let standing = [Side::Blue, Side::Red].map(|side| {
        let up = world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down);
        u32::try_from(up.count()).unwrap_or(u32::MAX)
    });
    let winner = world.winner();
    FightResult {
        winner,
        draw: match winner {
            Some(_) => None,
            None if world.is_over() => Some(Draw::BothFell),
            None if quiet => Some(Draw::NoBlows),
            None => Some(Draw::TimeUp),
        },
        steps: world.tick,
        standing,
        state_hash: world.state_hash(),
    }
}

fn score_of(result: &FightResult) -> f64 {
    match result.winner {
        Some(Side::Blue) => 1.0,
        Some(Side::Red) => 0.0,
        None => 0.5,
    }
}

fn summarise(results: &[Vec<FightResult>]) -> Vec<ArmStat> {
    let baseline: Vec<f64> = results
        .first()
        .map(|arm| arm.iter().map(score_of).collect())
        .unwrap_or_default();
    Arm::ALL
        .iter()
        .zip(results)
        .map(|(&arm, fights)| {
            let scores: Vec<f64> = fights.iter().map(score_of).collect();
            let (delta, ci_low, ci_high) = paired_diff(&scores, &baseline);
            let mut seconds: Vec<f64> = fights
                .iter()
                .map(|r| f64::from(r.steps) / f64::from(STEPS_PER_SECOND))
                .collect();
            ArmStat {
                arm,
                blue_wins: fights
                    .iter()
                    .filter(|r| r.winner == Some(Side::Blue))
                    .count() as u32,
                red_wins: fights
                    .iter()
                    .filter(|r| r.winner == Some(Side::Red))
                    .count() as u32,
                draws: fights.iter().filter(|r| r.winner.is_none()).count() as u32,
                score: mean(&scores),
                delta,
                ci_low,
                ci_high,
                median_seconds: median(&mut seconds),
            }
        })
        .collect()
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// The mean paired difference and its 95% interval,
/// mean ± 1.96 · sd/√n over the per-seed differences (sample sd).
/// One fight, or identical arms, gives a zero-width interval.
fn paired_diff(arm: &[f64], baseline: &[f64]) -> (f64, f64, f64) {
    let diffs: Vec<f64> = arm.iter().zip(baseline).map(|(a, b)| a - b).collect();
    if diffs.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mean = mean(&diffs);
    let sd = if diffs.len() < 2 {
        0.0
    } else {
        let squares: f64 = diffs.iter().map(|d| (d - mean) * (d - mean)).sum();
        (squares / (diffs.len() - 1) as f64).sqrt()
    };
    let half = 1.96 * sd / (diffs.len() as f64).sqrt();
    (mean, mean - half, mean + half)
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    let middle = values.len() / 2;
    match (values.get(middle), values.len().is_multiple_of(2)) {
        (Some(&upper), true) => match middle.checked_sub(1).and_then(|i| values.get(i)) {
            Some(&lower) => (lower + upper) / 2.0,
            None => upper,
        },
        (Some(&upper), false) => upper,
        (None, _) => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use sim::scenario::Spawn;
    use sim::soldier::Identity;

    fn spawn(side: Side, troop: TroopKind, x: f32) -> Spawn {
        Spawn {
            side,
            level: 1,
            ai_skill: 0.9,
            pos: Vec2::new(x, 0.0),
            stands: false,
            troop,
            order: Some(Order::Hold),
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
            identity: Identity::default(),
        }
    }

    fn scenario(spawns: Vec<Spawn>) -> Scenario {
        Scenario {
            name: "test".to_owned(),
            spawns,
            player: None,
            stalemate_draw: true,
            line_fight: false,
            objective: Objective::HoldGround {
                center: Vec2::new(5.0, 0.0),
                radius: 6.0,
                hold_steps: 1800,
            },
            battlefield: None,
        }
    }

    fn kinds(scenario: &Scenario, side: Side) -> Vec<TroopKind> {
        scenario
            .spawns
            .iter()
            .filter(|s| s.side == side)
            .map(|s| s.troop)
            .collect()
    }

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn mirror_replaces_red_kinds_with_blues_cyclically() {
        let mut fight = scenario(vec![
            spawn(Side::Blue, TroopKind::Archer, -5.0),
            spawn(Side::Blue, TroopKind::Shield, -4.0),
            spawn(Side::Red, TroopKind::Warrior, 4.0),
            spawn(Side::Red, TroopKind::Warrior, 5.0),
            spawn(Side::Red, TroopKind::Warrior, 6.0),
        ]);
        fight.spawns[3].level = 7;
        mirror_matchup(&mut fight);
        assert_eq!(
            kinds(&fight, Side::Red),
            [TroopKind::Archer, TroopKind::Shield, TroopKind::Archer]
        );
        assert_eq!(
            kinds(&fight, Side::Blue),
            [TroopKind::Archer, TroopKind::Shield]
        );
        // Only the kind changes: level and place stay red's own.
        assert_eq!(fight.spawns[3].level, 7);
        close(f64::from(fight.spawns[3].pos.x), 5.0);
    }

    #[test]
    fn mirror_truncates_when_red_is_smaller() {
        let mut fight = scenario(vec![
            spawn(Side::Blue, TroopKind::Shield, -5.0),
            spawn(Side::Blue, TroopKind::Archer, -4.0),
            spawn(Side::Blue, TroopKind::Warrior, -3.0),
            spawn(Side::Red, TroopKind::Archer, 4.0),
        ]);
        mirror_matchup(&mut fight);
        assert_eq!(kinds(&fight, Side::Red), [TroopKind::Shield]);
    }

    #[test]
    fn focus_is_blues_most_common_class_with_a_stable_tie_break() {
        let fight = scenario(vec![
            spawn(Side::Blue, TroopKind::Warrior, -5.0),
            spawn(Side::Blue, TroopKind::Archer, -4.0),
            spawn(Side::Blue, TroopKind::Archer, -3.0),
            spawn(Side::Red, TroopKind::Shield, 4.0),
            spawn(Side::Red, TroopKind::Shield, 5.0),
            spawn(Side::Red, TroopKind::Shield, 6.0),
        ]);
        assert_eq!(focus_troop(&fight), Some(TroopKind::Archer));
        let tied = scenario(vec![
            spawn(Side::Blue, TroopKind::Warrior, -5.0),
            spawn(Side::Blue, TroopKind::Shield, -4.0),
        ]);
        // Shield precedes Warrior in TroopKind::ALL.
        assert_eq!(focus_troop(&tied), Some(TroopKind::Shield));
        assert_eq!(replacement_for(TroopKind::Warrior), TroopKind::Shield);
        assert_eq!(replacement_for(TroopKind::Archer), TroopKind::Warrior);
        assert_eq!(replacement_for(TroopKind::Shield), TroopKind::Warrior);
    }

    #[test]
    fn focus_swap_replaces_only_blue_focus_troops() {
        let mut fight = scenario(vec![
            spawn(Side::Blue, TroopKind::Archer, -5.0),
            spawn(Side::Blue, TroopKind::Shield, -4.0),
            spawn(Side::Red, TroopKind::Archer, 4.0),
        ]);
        swap_focus(&mut fight, TroopKind::Archer);
        assert_eq!(
            kinds(&fight, Side::Blue),
            [TroopKind::Warrior, TroopKind::Shield]
        );
        assert_eq!(kinds(&fight, Side::Red), [TroopKind::Archer]);
    }

    #[test]
    fn sides_swapped_mirrors_colour_place_and_objective() {
        let mut fight = scenario(vec![
            spawn(Side::Blue, TroopKind::Warrior, -5.0),
            spawn(Side::Red, TroopKind::Archer, 4.0),
        ]);
        swap_sides(&mut fight);
        assert_eq!(fight.spawns[0].side, Side::Red);
        close(f64::from(fight.spawns[0].pos.x), 5.0);
        assert_eq!(fight.spawns[1].side, Side::Blue);
        close(f64::from(fight.spawns[1].pos.x), -4.0);
        let Objective::HoldGround { center, .. } = fight.objective else {
            panic!("objective lost");
        };
        close(f64::from(center.x), -5.0);
    }

    #[test]
    fn all_neutral_applies_all_four_changes() {
        let mut fight = scenario(vec![
            spawn(Side::Blue, TroopKind::Archer, -5.0),
            spawn(Side::Red, TroopKind::Warrior, 4.0),
        ]);
        apply_arm(&mut fight, Arm::AllNeutral, TroopKind::Archer);
        assert!(fight.spawns.iter().all(|s| s.ai_skill == ORDINARY_SKILL));
        assert!(fight.spawns.iter().all(|s| s.order == Some(Order::Advance)));
        assert_eq!(fight.objective, Objective::None);
        assert_eq!(kinds(&fight, Side::Red), [TroopKind::Archer]);
    }

    #[test]
    fn paired_diff_is_mean_and_interval_of_per_seed_differences() {
        // Differences [1, 1, 0, 0]: mean 0.5, sample sd sqrt(1/3),
        // half-width 1.96 * sd / 2.
        let (mean, low, high) = paired_diff(&[1.0, 1.0, 0.0, 0.5], &[0.0, 0.0, 0.0, 0.5]);
        close(mean, 0.5);
        let half = 1.96 * (1.0_f64 / 3.0).sqrt() / 2.0;
        close(low, 0.5 - half);
        close(high, 0.5 + half);
        // Identical arms and a single fight have no width.
        assert_eq!(paired_diff(&[1.0, 0.5], &[1.0, 0.5]), (0.0, 0.0, 0.0));
        assert_eq!(paired_diff(&[1.0], &[0.0]), (1.0, 1.0, 1.0));
        assert_eq!(paired_diff(&[], &[]), (0.0, 0.0, 0.0));
    }

    #[test]
    fn median_takes_the_middle_or_the_mean_of_two() {
        close(median(&mut [3.0, 1.0, 2.0]), 2.0);
        close(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.5);
        close(median(&mut []), 0.0);
    }

    /// Stats for every arm at the baseline score, with the named
    /// arms overridden as (arm, score, delta, ci_low, ci_high).
    fn stats(baseline: f64, overrides: &[(Arm, f64, f64, f64, f64)]) -> Vec<ArmStat> {
        Arm::ALL
            .iter()
            .map(|&arm| {
                let (_, score, delta, ci_low, ci_high) = overrides
                    .iter()
                    .find(|(a, ..)| *a == arm)
                    .copied()
                    .unwrap_or((arm, baseline, 0.0, 0.0, 0.0));
                ArmStat {
                    arm,
                    blue_wins: 0,
                    red_wins: 0,
                    draws: 0,
                    score: if arm == Arm::Baseline {
                        baseline
                    } else {
                        score
                    },
                    delta,
                    ci_low,
                    ci_high,
                    median_seconds: 30.0,
                }
            })
            .collect()
    }

    fn verdict_of(baseline: f64, overrides: &[(Arm, f64, f64, f64, f64)]) -> Verdict {
        judge(&stats(baseline, overrides), TroopKind::Archer).0
    }

    #[test]
    fn an_in_band_baseline_is_no_signal_whatever_the_arms_do() {
        let verdict = verdict_of(
            0.55,
            &[
                (Arm::SkillEqualized, 0.20, -0.35, -0.40, -0.30),
                (Arm::AllNeutral, 0.10, -0.45, -0.50, -0.40),
            ],
        );
        assert_eq!(verdict, Verdict::NoSignal);
        assert_eq!(verdict_of(0.40, &[]), Verdict::NoSignal);
        assert_eq!(verdict_of(0.60, &[]), Verdict::NoSignal);
    }

    #[test]
    fn the_largest_qualifying_factor_names_the_verdict() {
        // Skill moves 30 pts toward 50%, terrain 15: skill wins.
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::SkillEqualized, 0.55, -0.30, -0.38, -0.22),
                    (Arm::TerrainFlat, 0.70, -0.15, -0.20, -0.10),
                    (Arm::AllNeutral, 0.52, -0.33, -0.40, -0.26),
                ],
            ),
            Verdict::Skill
        );
        assert_eq!(
            verdict_of(
                0.20,
                &[
                    (Arm::TerrainFlat, 0.45, 0.25, 0.15, 0.35),
                    (Arm::AllNeutral, 0.48, 0.28, 0.18, 0.38),
                ],
            ),
            Verdict::TuneScenario
        );
        assert_eq!(
            verdict_of(
                0.80,
                &[
                    (Arm::SetupNeutral, 0.55, -0.25, -0.32, -0.18),
                    (Arm::AllNeutral, 0.50, -0.30, -0.38, -0.22),
                ],
            ),
            Verdict::TuneScenario
        );
    }

    #[test]
    fn a_matchup_alone_is_tune_matchup_not_tune_troop() {
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::MatchupMirror, 0.52, -0.33, -0.40, -0.26),
                    (Arm::AllNeutral, 0.50, -0.35, -0.42, -0.28),
                    (Arm::FocusTroopSwap, 0.80, -0.05, -0.10, 0.0),
                ],
            ),
            Verdict::TuneMatchup
        );
    }

    #[test]
    fn a_matchup_with_a_focus_swap_that_explains_is_tune_troop() {
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::MatchupMirror, 0.52, -0.33, -0.40, -0.26),
                    (Arm::AllNeutral, 0.50, -0.35, -0.42, -0.28),
                    (Arm::FocusTroopSwap, 0.60, -0.25, -0.32, -0.18),
                ],
            ),
            Verdict::TuneTroop
        );
    }

    #[test]
    fn an_overshooting_arm_still_explains() {
        // Focus swap crashes blue from 75% to 5%: it passed through
        // even, so the focus class over-explains, not fails to.
        assert_eq!(
            verdict_of(
                0.75,
                &[
                    (Arm::MatchupMirror, 0.70, -0.05, -0.32, 0.22),
                    (Arm::AllNeutral, 0.70, -0.05, -0.32, 0.22),
                    (Arm::FocusTroopSwap, 0.05, -0.70, -0.91, -0.49),
                ],
            ),
            Verdict::TuneTroop
        );
        // Same for a factor arm ranked against a smaller mover.
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::SkillEqualized, 0.10, -0.75, -0.85, -0.65),
                    (Arm::TerrainFlat, 0.55, -0.30, -0.38, -0.22),
                    (Arm::AllNeutral, 0.50, -0.35, -0.42, -0.28),
                ],
            ),
            Verdict::Skill
        );
    }

    #[test]
    fn all_neutral_off_band_is_tune_troop_even_without_a_factor() {
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::SkillEqualized, 0.82, -0.03, -0.08, 0.02),
                    (Arm::AllNeutral, 0.78, -0.07, -0.12, -0.02),
                    (Arm::FocusTroopSwap, 0.83, -0.02, -0.06, 0.02),
                ],
            ),
            Verdict::TuneTroop
        );
        // And when the matchup moves it but the residue stays.
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::MatchupMirror, 0.70, -0.15, -0.20, -0.10),
                    (Arm::AllNeutral, 0.68, -0.17, -0.22, -0.12),
                ],
            ),
            Verdict::TuneTroop
        );
    }

    #[test]
    fn no_factor_and_all_neutral_in_band_is_inconclusive() {
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::SkillEqualized, 0.78, -0.07, -0.12, -0.02),
                    (Arm::TerrainFlat, 0.79, -0.06, -0.10, -0.02),
                    (Arm::AllNeutral, 0.55, -0.30, -0.38, -0.22),
                ],
            ),
            Verdict::Inconclusive
        );
    }

    #[test]
    fn a_move_whose_interval_includes_zero_does_not_qualify() {
        // 15 pts toward 50%, but the paired interval crosses 0.
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::SkillEqualized, 0.70, -0.15, -0.35, 0.05),
                    (Arm::AllNeutral, 0.55, -0.30, -0.38, -0.22),
                ],
            ),
            Verdict::Inconclusive
        );
        // Under the 10-pt threshold, however tight the interval.
        assert_eq!(
            verdict_of(
                0.85,
                &[
                    (Arm::SkillEqualized, 0.77, -0.08, -0.10, -0.06),
                    (Arm::AllNeutral, 0.55, -0.30, -0.38, -0.22),
                ],
            ),
            Verdict::Inconclusive
        );
    }

    #[test]
    fn reports_carry_the_exact_verdict_line_and_json_field() {
        let file = ScenarioFile::from_ron(
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 1, levels: [1], skill: (0.5, 0.5), at: (-3.0, 0.0)), \
             (id: \"b\", side: Red, count: 1, levels: [1], skill: (0.2, 0.2), at: (3.0, 0.0))])",
        )
        .unwrap_or_else(|e| panic!("scenario file: {e}"));
        let rows = stats(
            0.85,
            &[
                (Arm::MatchupMirror, 0.52, -0.33, -0.40, -0.26),
                (Arm::AllNeutral, 0.50, -0.35, -0.42, -0.28),
            ],
        );
        let (verdict, why) = judge(&rows, TroopKind::Archer);
        let printed = text(&file, 1, 100, TroopKind::Archer, &rows, verdict, &why);
        assert!(
            printed.lines().any(|line| line == "VERDICT: tune-matchup"),
            "{printed}"
        );
        let printed = json(&file, 1, 100, TroopKind::Archer, &rows, verdict, &why);
        assert!(
            printed.contains("\"verdict\":\"tune-matchup\""),
            "{printed}"
        );
        assert!(printed.contains("\"arm\":\"baseline\""), "{printed}");
    }
}
