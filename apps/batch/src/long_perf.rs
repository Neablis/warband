//! Long-battle step-cost trend: does a step get slower as arrows,
//! blood overlay, history and other buildup accumulate? One fight
//! is timed in 30-second buckets; the verdict reads wave 0 only,
//! raw and per 100 standing, so a shrinking army cannot mask a
//! growing per-fighter cost. The scenario runs as-is (stalemate
//! draw off); if it ends early, waves restart at seed+wave to
//! fill the clock, but buildup resets per wave, so a primary
//! battle under two minutes stays inconclusive. No synthetic army
//! is substituted (the 500-soldier cost lives in `terrain_perf`).

use std::time::Instant;

use crate::{Format, runner::Spread};

mod report;
use report::{json, text};
use sim::command::Command;
use sim::commander::AiCommander;
use sim::driver::Driver;
use sim::fighter::Side;
use sim::fighter::Stance;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::{STEPS_PER_SECOND, World};

const BUCKET_STEPS: u64 = 30 * STEPS_PER_SECOND as u64; // 30s of fight
const MIN_PRIMARY_SECONDS: f64 = 120.0; // shorter cannot show a gradual leak
const MIN_STANDING_FOR_TREND: f64 = 5.0; // below this, per-fighter cost is noise
const LEAK_RATIO: f64 = 1.25; // last-third over first-third cost

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Leak,
    NoLeak,
    Inconclusive,
}

impl Verdict {
    /// The exact text line and JSON value, for CI to grep.
    fn spellings(self) -> (&'static str, &'static str) {
        match self {
            Verdict::Leak => ("VERDICT: leak", "leak"),
            Verdict::NoLeak => ("VERDICT: no leak", "no-leak"),
            Verdict::Inconclusive => ("VERDICT: inconclusive", "inconclusive"),
        }
    }
}

/// One 30 seconds of fight (less at a wave's end), timed.
struct Bucket {
    wave: u32,
    start_s: f64,      // from the start of the whole run
    wave_start_s: f64, // from the start of this wave's battle
    steps: u32,
    mean_ms: f64,
    p99_ms: f64,
    worst_ms: f64,
    mean_standing: f64, // sampled once a second, averaged
    standing_end: usize,
    down_end: usize,
    projectiles_end: usize,
    field_arrows_end: usize,
    overlay_end: Option<usize>, // blood entries; None on flat ground
    events_cumulative: u64,     // since the run began, this bucket included
}

impl Bucket {
    fn ms_per_100_standing(&self) -> Option<f64> {
        (self.mean_standing > 0.0).then_some(self.mean_ms / self.mean_standing * 100.0)
    }

    /// Bucket midpoint in wave minutes: the regression's x.
    fn mid_minutes(&self) -> f64 {
        (self.wave_start_s + f64::from(self.steps) / f64::from(STEPS_PER_SECOND) / 2.0) / 60.0
    }
}

struct Run {
    buckets: Vec<Bucket>,
    fighters: usize,
    primary_seconds: f64, // how long wave 0 actually fought
    waves: u32,
}

/// Times one scenario over `minutes` of fight and reports whether
/// step cost grows as the battle goes on (module note: early ends).
pub(crate) fn long_perf_report(
    file: &ScenarioFile,
    tuning: &Tuning,
    seed: u64,
    minutes: u32,
    format: Format,
) -> Result<String, String> {
    if minutes == 0 {
        return Err("long perf: minutes must be at least 1".to_owned());
    }
    let run = collect(file, tuning, seed, minutes)?;
    let primary: Vec<&Bucket> = run.buckets.iter().filter(|b| b.wave == 0).collect();
    let (verdict, reasons, analysis) = decide(&primary, run.primary_seconds);
    Ok(match format {
        Format::Text => text(file, seed, minutes, &run, verdict, &reasons, &analysis),
        Format::Json => json(file, seed, minutes, &run, verdict, &reasons, &analysis),
    })
}

/// Steps wave after wave until `minutes` of fight are timed or a
/// wave ends before it starts (one side empty); no restart fixes that.
fn collect(file: &ScenarioFile, tuning: &Tuning, seed: u64, minutes: u32) -> Result<Run, String> {
    let target_steps = u64::from(minutes) * 60 * u64::from(STEPS_PER_SECOND);
    let mut run = Run {
        buckets: Vec::new(),
        fighters: 0,
        primary_seconds: 0.0,
        waves: 0,
    };
    let (mut done_steps, mut events_cumulative) = (0u64, 0u64);
    while done_steps < target_steps {
        let wave = run.waves;
        let wave_seed = seed.wrapping_add(u64::from(wave));
        let mut scenario = file.expand(wave_seed);
        // A quiet fight must not be called a draw mid-measurement.
        scenario.stalemate_draw = false;
        if wave == 0 {
            run.fighters = scenario.spawns.len();
            if run.fighters == 0 {
                return Err(format!("long perf: {} has no fighters", file.name));
            }
        }
        let mut world = World::try_new(&scenario, tuning.clone(), wave_seed)
            .map_err(|why| format!("long perf: {}: {why}", file.name))?;
        let mut driver = Driver::new(&world, wave_seed);
        // Line fights are commanded in the game; without commanders
        // Hold orders never move and nothing builds up.
        let mut commanders = scenario
            .line_fight
            .then(|| (AiCommander::new(Side::Blue), AiCommander::new(Side::Red)));
        let wave_steps = collect_wave(
            &mut world,
            &mut driver,
            commanders.as_mut(),
            wave,
            target_steps - done_steps,
            done_steps,
            &mut events_cumulative,
            &mut run.buckets,
        );
        run.waves += 1;
        if wave == 0 {
            run.primary_seconds = wave_steps as f64 / f64::from(STEPS_PER_SECOND);
        }
        done_steps += wave_steps;
        if wave_steps == 0 {
            break;
        }
    }
    Ok(run)
}

/// Times one battle into buckets, at most `budget` steps; returns steps fought.
#[allow(clippy::too_many_arguments)] // one wave's whole context
fn collect_wave(
    world: &mut World,
    driver: &mut Driver,
    mut commanders: Option<&mut (AiCommander, AiCommander)>,
    wave: u32,
    budget: u64,
    run_steps_before: u64,
    events_cumulative: &mut u64,
    buckets: &mut Vec<Bucket>,
) -> u64 {
    let mut events = Vec::new();
    let mut fought: u64 = 0;
    while fought < budget && !world.is_over() {
        let mut times = Vec::new();
        let mut standing_samples = vec![standing(world) as f64];
        while fought + (times.len() as u64) < budget
            && (times.len() as u64) < BUCKET_STEPS
            && !world.is_over()
        {
            events.clear();
            let start = Instant::now();
            if let Some((blue, red)) = commanders.as_deref_mut() {
                let blue_decision = blue.decide(world);
                let red_decision = red.decide(world);
                blue.apply(world, &blue_decision);
                red.apply(world, &red_decision);
            }
            driver.step(world, Command::default(), &mut events);
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            *events_cumulative += events.len() as u64;
            if world.tick.is_multiple_of(u32::from(STEPS_PER_SECOND)) {
                standing_samples.push(standing(world) as f64);
            }
        }
        let steps = times.len() as u32;
        let Some(spread) = Spread::of(&mut times) else {
            break;
        };
        buckets.push(Bucket {
            wave,
            start_s: (run_steps_before + fought) as f64 / f64::from(STEPS_PER_SECOND),
            wave_start_s: fought as f64 / f64::from(STEPS_PER_SECOND),
            steps,
            mean_ms: spread.mean,
            p99_ms: spread.p99,
            worst_ms: spread.worst,
            mean_standing: standing_samples.iter().sum::<f64>() / standing_samples.len() as f64,
            standing_end: standing(world),
            down_end: world.fighters.len() - standing(world),
            projectiles_end: world.projectiles.len(),
            field_arrows_end: world.field_arrows.len(),
            overlay_end: world.terrain.as_ref().map(|t| t.overlays().len()),
            events_cumulative: *events_cumulative,
        });
        fought += u64::from(steps);
    }
    fought
}

fn standing(world: &World) -> usize {
    world
        .fighters
        .iter()
        .filter(|f| f.stance != Stance::Down)
        .count()
}

/// A weighted least-squares line, with the slope's standard error.
#[derive(Clone, Copy)]
struct Regression {
    slope: f64,
    slope_se: f64,
    r2: f64,
    points: usize,
}

impl Regression {
    /// Approximate 95% interval for the slope (normal, not t).
    fn slope_ci95(&self) -> (f64, f64) {
        (
            self.slope - 1.96 * self.slope_se,
            self.slope + 1.96 * self.slope_se,
        )
    }
}

/// Fits y against x over `(x, y, weight)`; `None` under 3 points or no x spread.
fn regress(points: &[(f64, f64, f64)]) -> Option<Regression> {
    let weight: f64 = points.iter().map(|p| p.2).sum();
    if points.len() < 3 || weight <= 0.0 {
        return None;
    }
    let mean_x = points.iter().map(|p| p.2 * p.0).sum::<f64>() / weight;
    let mean_y = points.iter().map(|p| p.2 * p.1).sum::<f64>() / weight;
    let sxx: f64 = points.iter().map(|p| p.2 * (p.0 - mean_x).powi(2)).sum();
    if sxx <= 0.0 {
        return None;
    }
    let sxy: f64 = points
        .iter()
        .map(|p| p.2 * (p.0 - mean_x) * (p.1 - mean_y))
        .sum();
    let slope = sxy / sxx;
    let intercept = mean_y - slope * mean_x;
    let sse: f64 = points
        .iter()
        .map(|p| p.2 * (p.1 - intercept - slope * p.0).powi(2))
        .sum();
    let syy: f64 = points.iter().map(|p| p.2 * (p.1 - mean_y).powi(2)).sum();
    // Residual variance per point; weights here are step counts,
    // so scale by mean weight to keep the error in bucket units.
    let dof = (points.len() - 2) as f64;
    let mean_weight = weight / points.len() as f64;
    let slope_se = (sse / dof / mean_weight / sxx).sqrt();
    Some(Regression {
        slope,
        slope_se,
        r2: if syy > 0.0 { 1.0 - sse / syy } else { 0.0 },
        points: points.len(),
    })
}

/// One cost series read three ways: slope, thirds, monotonicity.
#[derive(Clone, Copy)]
struct Trend {
    regression: Regression,
    first_third: f64,
    last_third: f64,
    ratio: f64,
    monotonic_share: f64, // share of adjacent bucket pairs that rose
}

fn trend(points: &[(f64, f64, f64)]) -> Option<Trend> {
    let regression = regress(points)?;
    let third = (points.len() / 3).max(1);
    let weighted_mean = |slice: &[(f64, f64, f64)]| {
        slice.iter().map(|p| p.2 * p.1).sum::<f64>() / slice.iter().map(|p| p.2).sum::<f64>()
    };
    let first_third = weighted_mean(&points[..third]);
    let last_third = weighted_mean(&points[points.len() - third..]);
    if first_third <= 0.0 {
        return None;
    }
    let rises = points
        .windows(2)
        .filter(|pair| pair[1].1 > pair[0].1)
        .count();
    Some(Trend {
        regression,
        first_third,
        last_third,
        ratio: last_third / first_third,
        monotonic_share: rises as f64 / (points.len() - 1) as f64,
    })
}

struct Analysis {
    buckets_used: usize,
    warmup_dropped: bool,
    raw: Option<Trend>,
    per_100_standing: Option<Trend>,
    short_ms: Option<f64>, // first 60s of wave 0
    long_ms: Option<f64>,  // minute 5 of wave 0 on
    short_per_100: Option<f64>,
    long_per_100: Option<f64>,
}

fn analyse(primary: &[&Bucket]) -> Analysis {
    // The first bucket pays one-off warmup (allocations, first
    // flow fields); with enough buckets it is not trend evidence.
    let warmup_dropped = primary.len() >= 6;
    let used: &[&Bucket] = if warmup_dropped {
        &primary[1..]
    } else {
        primary
    };
    let raw_points: Vec<_> = used
        .iter()
        .map(|b| (b.mid_minutes(), b.mean_ms, f64::from(b.steps)))
        .collect();
    let norm_points: Vec<(f64, f64, f64)> = used
        .iter()
        .filter_map(|b| {
            b.ms_per_100_standing()
                .map(|y| (b.mid_minutes(), y, f64::from(b.steps)))
        })
        .collect();
    let window = |keep: &dyn Fn(&Bucket) -> bool, value: &dyn Fn(&Bucket) -> Option<f64>| {
        let (sum, weight) = primary
            .iter()
            .filter(|b| keep(b))
            .filter_map(|b| value(b).map(|y| (y * f64::from(b.steps), f64::from(b.steps))))
            .fold((0.0, 0.0), |(s, w), (y, steps)| (s + y, w + steps));
        (weight > 0.0).then_some(sum / weight)
    };
    Analysis {
        buckets_used: used.len(),
        warmup_dropped,
        raw: trend(&raw_points),
        per_100_standing: trend(&norm_points),
        short_ms: window(&|b| b.wave_start_s < 60.0, &|b| Some(b.mean_ms)),
        long_ms: window(&|b| b.wave_start_s >= 300.0, &|b| Some(b.mean_ms)),
        short_per_100: window(&|b| b.wave_start_s < 60.0, &|b| b.ms_per_100_standing()),
        long_per_100: window(&|b| b.wave_start_s >= 300.0, &|b| b.ms_per_100_standing()),
    }
}

fn decide(primary: &[&Bucket], primary_seconds: f64) -> (Verdict, Vec<String>, Analysis) {
    let analysis = analyse(primary);
    let mut reasons = Vec::new();
    if primary_seconds < MIN_PRIMARY_SECONDS || primary.len() < 4 {
        reasons.push(format!(
            "the battle ended after {primary_seconds:.0}s; under {:.0}s a gradual \
             leak cannot be told from noise. Run a bigger or longer scenario \
             (more fighters, or one that stays undecided), not just more minutes: \
             extra minutes only add restart waves, where buildup resets.",
            MIN_PRIMARY_SECONDS
        ));
        return (Verdict::Inconclusive, reasons, analysis);
    }
    let Some(norm) = analysis.per_100_standing else {
        reasons.push("too few usable buckets to fit a trend".to_owned());
        return (Verdict::Inconclusive, reasons, analysis);
    };
    let third = (primary.len() / 3).max(1);
    let last_standing = primary[primary.len() - third..]
        .iter()
        .map(|b| b.mean_standing)
        .sum::<f64>()
        / third as f64;
    if last_standing < MIN_STANDING_FOR_TREND {
        reasons.push(format!(
            "only {last_standing:.1} fighters stand on average in the last third; \
             per-fighter cost there is noise, so no verdict"
        ));
        return (Verdict::Inconclusive, reasons, analysis);
    }
    let slope_believed = norm.regression.slope_ci95().0 > 0.0 || norm.monotonic_share >= 0.65;
    let raw = analysis.raw;
    let raw_leak = raw.is_some_and(|r| {
        r.ratio > LEAK_RATIO
            && r.regression.slope > 0.0
            && (r.regression.slope_ci95().0 > 0.0 || r.monotonic_share >= 0.65)
    });
    // Masked: raw cost flat while the army shrinks means buildup ate
    // the saving casualties should have brought. Per-standing alone
    // overstates it (corpses are still processed), so demand a large
    // normalized rise and no raw fall.
    let masked = norm.ratio > 2.5
        && raw.is_some_and(|r| r.ratio >= 1.0)
        && norm.regression.slope > 0.0
        && slope_believed;
    if raw_leak || masked {
        reasons.push(format!(
            "cost per 100 standing rose {:.2}x from first to last third \
             (slope {:+.4} ms/min per 100 standing, monotonic share {:.2})",
            norm.ratio, norm.regression.slope, norm.monotonic_share
        ));
        (Verdict::Leak, reasons, analysis)
    } else {
        reasons.push(format!(
            "cost per 100 standing moved {:.2}x from first to last third \
             (slope {:+.4} ms/min per 100 standing, monotonic share {:.2}); \
             a leak needs over {LEAK_RATIO:.2}x with a slope noise cannot explain",
            norm.ratio, norm.regression.slope, norm.monotonic_share
        ));
        (Verdict::NoLeak, reasons, analysis)
    }
}

fn ratio(long: Option<f64>, short: Option<f64>) -> Option<f64> {
    long.zip(short)
        .and_then(|(l, s)| (s > 0.0).then_some(l / s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bucket(wave_start_s: f64, mean_ms: f64, mean_standing: f64) -> Bucket {
        Bucket {
            wave: 0,
            start_s: wave_start_s,
            wave_start_s,
            steps: 1800,
            mean_ms,
            p99_ms: mean_ms,
            worst_ms: mean_ms,
            mean_standing,
            standing_end: mean_standing as usize,
            down_end: 0,
            projectiles_end: 0,
            field_arrows_end: 0,
            overlay_end: None,
            events_cumulative: 0,
        }
    }

    fn series(mean_ms: &[f64], standing: &[f64]) -> Vec<Bucket> {
        mean_ms
            .iter()
            .zip(standing)
            .enumerate()
            .map(|(i, (ms, up))| bucket(i as f64 * 30.0, *ms, *up))
            .collect()
    }

    fn verdict_of(buckets: &[Bucket], seconds: f64) -> Verdict {
        let refs: Vec<&Bucket> = buckets.iter().collect();
        decide(&refs, seconds).0
    }

    #[test]
    fn regression_recovers_an_exact_line() {
        let points: Vec<(f64, f64, f64)> = (0..6)
            .map(|i| (f64::from(i), 1.0 + 0.5 * f64::from(i), 1800.0))
            .collect();
        let fit = regress(&points).unwrap();
        assert!((fit.slope - 0.5).abs() < 1e-9, "slope {}", fit.slope);
        assert!(fit.slope_se < 1e-9, "se {}", fit.slope_se);
        assert!((fit.r2 - 1.0).abs() < 1e-9);
    }

    #[test]
    fn regression_of_flat_cost_has_no_slope() {
        let points: Vec<(f64, f64, f64)> = (0..8).map(|i| (f64::from(i), 2.0, 1800.0)).collect();
        let fit = regress(&points).unwrap();
        assert!(fit.slope.abs() < 1e-12);
        assert!(regress(&points[..2]).is_none());
    }

    #[test]
    fn thirds_ratio_reads_first_against_last() {
        let points: Vec<(f64, f64, f64)> = [1.0, 1.0, 1.0, 1.5, 1.5, 1.5, 2.0, 2.0, 2.0]
            .iter()
            .enumerate()
            .map(|(i, y)| (i as f64, *y, 1.0))
            .collect();
        let read = trend(&points).unwrap();
        assert!((read.ratio - 2.0).abs() < 1e-9);
        assert!((read.monotonic_share - 0.25).abs() < 1e-9);
    }

    #[test]
    fn steadily_rising_cost_is_a_leak() {
        let ms: Vec<f64> = (0..10).map(|i| 1.0 + 0.15 * f64::from(i)).collect();
        let buckets = series(&ms, &[100.0; 10]);
        assert_eq!(verdict_of(&buckets, 300.0), Verdict::Leak);
    }

    #[test]
    fn flat_noisy_cost_is_no_leak() {
        let ms = [1.0, 1.1, 0.95, 1.05, 1.0, 1.08, 0.97, 1.02, 1.0, 1.04];
        let buckets = series(&ms, &[100.0; 10]);
        assert_eq!(verdict_of(&buckets, 300.0), Verdict::NoLeak);
    }

    #[test]
    fn flat_raw_cost_with_a_shrinking_army_still_leaks_per_fighter() {
        // Raw ms never moves, but the army halves: each standing
        // fighter costs twice as much by the end. Buildup masked
        // by casualties is exactly what normalization is for.
        let standing: Vec<f64> = (0..10).map(|i| 200.0 - 17.0 * f64::from(i)).collect();
        let buckets = series(&[2.0; 10], &standing);
        assert_eq!(verdict_of(&buckets, 300.0), Verdict::Leak);
    }

    #[test]
    fn a_short_battle_is_inconclusive_however_it_trends() {
        let ms: Vec<f64> = (0..3).map(|i| 1.0 + f64::from(i)).collect();
        let buckets = series(&ms, &[100.0; 3]);
        assert_eq!(verdict_of(&buckets, 90.0), Verdict::Inconclusive);
    }

    #[test]
    fn verdict_spellings_are_the_greppable_ones() {
        assert_eq!(Verdict::Leak.spellings(), ("VERDICT: leak", "leak"));
        assert_eq!(Verdict::NoLeak.spellings(), ("VERDICT: no leak", "no-leak"));
        assert_eq!(
            Verdict::Inconclusive.spellings(),
            ("VERDICT: inconclusive", "inconclusive")
        );
    }

    #[test]
    fn a_real_short_fight_reports_inconclusive_in_both_formats() {
        let mut file =
            ScenarioFile::from_ron(include_str!("../../../content/scenarios/duel.ron")).unwrap();
        file.name = "duel".to_owned();
        let tuning = Tuning::default();
        let text = long_perf_report(&file, &tuning, 1, 1, Format::Text).unwrap();
        assert!(text.contains("\nVERDICT: inconclusive\n"), "{text}");
        let json = long_perf_report(&file, &tuning, 1, 1, Format::Json).unwrap();
        assert!(json.contains(r#""verdict":"inconclusive""#), "{json}");
        assert!(json.contains(r#""buckets":[{"wave":0"#), "{json}");
        assert!(long_perf_report(&file, &tuning, 1, 0, Format::Text).is_err());
    }
}
