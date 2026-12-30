//! Runs fights with no graphics and prints who wins and how long it takes.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use sim::command::Command;
use sim::driver::Driver;
use sim::fight::{self, Summary};
use sim::fighter::Stance;
use sim::scenario::Scenario;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::{STEPS_PER_SECOND, World};

/// Steps `--timing` times: the first 60 seconds of a fight.
const TIMED_STEPS: u32 = 60 * STEPS_PER_SECOND as u32;

#[derive(Parser)]
struct Args {
    /// Which fight: the name of a file in `--scenarios`, or a path to a `.ron` file.
    #[arg(long)]
    scenario: String,
    /// Where the scenario files are.
    #[arg(long, default_value = "content/scenarios")]
    scenarios: PathBuf,
    /// How many to run.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..), required_unless_present = "timing")]
    fights: Option<u32>,
    /// The first fight's seed. Each later fight takes the next one. 1 with `--timing`.
    #[arg(long, required_unless_present = "timing")]
    seed: Option<u64>,
    /// Times each step of one fight's first 60 seconds instead of running many.
    #[arg(long, conflicts_with_all = ["fights", "compare"])]
    timing: bool,
    /// The combat numbers.
    #[arg(long, default_value = "content/tuning.ron")]
    tuning: PathBuf,
    /// A second tuning file to run on the same seeds, for comparison.
    #[arg(long)]
    compare: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let scenario = match ScenarioFile::find(&args.scenarios, &args.scenario) {
        Ok(scenario) => scenario,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let mut paths = vec![args.tuning.as_path()];
    paths.extend(args.compare.as_deref());
    // Every file is read before any fight, so a bad one is known at once.
    let tunings: Result<Vec<(&Path, Tuning)>, String> = paths
        .into_iter()
        .map(|path| Ok((path, load(path)?)))
        .collect();
    match tunings {
        Ok(tunings) => {
            let seed = args.seed.unwrap_or(1);
            match args.fights {
                Some(fights) => report(&scenario, &tunings, seed, fights),
                None => {
                    for (path, tuning) in tunings {
                        time_steps(&scenario.expand(seed), path, tuning, seed);
                    }
                }
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn load(path: &Path) -> Result<Tuning, String> {
    let shown = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
    Tuning::from_ron(&text).map_err(|e| format!("{shown}: {e}"))
}

/// Prints how long the steps of one fight took.
fn time_steps(scenario: &Scenario, path: &Path, tuning: Tuning, seed: u64) {
    let mut world = World::new(scenario, tuning, seed);
    let mut driver = Driver::new(&world, seed);
    let mut times = Vec::new();
    let mut events = Vec::new();
    while !world.is_over() && world.tick < TIMED_STEPS {
        events.clear();
        let start = Instant::now();
        driver.step(&mut world, Command::default(), &mut events);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let standing = world.fighters.iter().filter(|f| f.stance != Stance::Down);
    println!(
        "{}: {} steps from seed {seed}, {} of {} standing at the end, tuning {}",
        scenario.name,
        times.len(),
        standing.count(),
        world.fighters.len(),
        path.display()
    );
    let Some(spread) = Spread::of(&mut times) else {
        return;
    };
    println!("mean step       {:.3} ms", spread.mean);
    println!("99th percentile {:.3} ms", spread.p99);
    println!("worst step      {:.3} ms", spread.worst);
    println!("final state     {:016x}", world.state_hash());
}

/// What a list of times comes to.
struct Spread {
    mean: f64,
    /// The smallest time that 99 in 100 are at or under.
    p99: f64,
    worst: f64,
}

impl Spread {
    /// `None` for no times. Sorts them.
    fn of(times: &mut [f64]) -> Option<Spread> {
        times.sort_unstable_by(f64::total_cmp);
        let worst = *times.last()?;
        let rank = (times.len() * 99).div_ceil(100);
        let p99 = *times.get(rank.saturating_sub(1))?;
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        Some(Spread { mean, p99, worst })
    }
}

/// Prints one column of results for each tuning.
fn report(scenario: &ScenarioFile, tunings: &[(&Path, Tuning)], seed: u64, fights: u32) {
    let results: Vec<(String, Summary, f64)> = tunings
        .iter()
        .map(|(path, tuning)| {
            let start = Instant::now();
            let summary = fight::run_many(scenario, tuning, seed, fights);
            let rate = f64::from(fights) / start.elapsed().as_secs_f64();
            (path.display().to_string(), summary, rate)
        })
        .collect();
    println!("{}: {fights} fights from seed {seed}", scenario.name);
    let row = |name: &str, value: &dyn Fn(&(String, Summary, f64)) -> String| {
        let cells: String = results
            .iter()
            .map(|r| format!("{:>24}", value(r)))
            .collect();
        println!("{name:<16}{cells}");
    };
    let share = |n: u32| format!("{n} ({:.1}%)", 100.0 * f64::from(n) / f64::from(fights));
    row("tuning", &|r| r.0.clone());
    row("blue wins", &|r| share(r.1.wins[0]));
    row("red wins", &|r| share(r.1.wins[1]));
    row("draws", &|r| share(r.1.draws));
    row("median seconds", &|r| format!("{:.1}", r.1.median_seconds));
    row("fights/second", &|r| format!("{:.0}", r.2));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_99th_percentile_leaves_one_in_a_hundred_above() -> Result<(), &'static str> {
        let mut times: Vec<f64> = (1..=200).rev().map(f64::from).collect();
        let spread = Spread::of(&mut times).ok_or("no times")?;
        assert!((spread.p99 - 198.0).abs() < 1e-9, "{}", spread.p99);
        assert!((spread.worst - 200.0).abs() < 1e-9, "{}", spread.worst);
        assert!((spread.mean - 100.5).abs() < 1e-9, "{}", spread.mean);
        Ok(())
    }

    /// A file dropped in a folder is fought by name, with no Rust for it.
    #[test]
    fn a_new_file_is_fought_by_name() -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("warband-batch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let args = Args::parse_from([
            "batch",
            "--scenario",
            "ten-v-ten",
            "--scenarios",
            &folder.display().to_string(),
            "--fights",
            "1",
            "--seed",
            "1",
        ]);
        std::fs::write(
            folder.join("ten-v-ten.ron"),
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 10, at: (-4.0, 0.0)),\
             (id: \"b\", side: Red, count: 10, at: (4.0, 0.0))])",
        )
        .map_err(|e| e.to_string())?;
        let found = ScenarioFile::find(&args.scenarios, &args.scenario);
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        let found = found?;
        assert_eq!(found.name, "ten-v-ten");
        assert_eq!(found.expand(1).spawns.len(), 20);
        Ok(())
    }
}
