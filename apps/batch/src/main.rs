//! Runs fights with no graphics and prints who wins and how long it takes.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use sim::fight::{self, Summary};
use sim::scenario::{self, Scenario};
use sim::tuning::Tuning;

#[derive(Parser)]
struct Args {
    /// Which fight, such as `duel`.
    #[arg(long)]
    scenario: String,
    /// How many to run.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    fights: u32,
    /// The first fight's seed. Each later fight takes the next one.
    #[arg(long)]
    seed: u64,
    /// The combat numbers.
    #[arg(long, default_value = "content/tuning.ron")]
    tuning: PathBuf,
    /// A second tuning file to run on the same seeds, for comparison.
    #[arg(long)]
    compare: Option<PathBuf>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let Some(scenario) = scenario::by_name(&args.scenario) else {
        let names: Vec<String> = scenario::builtin().into_iter().map(|s| s.name).collect();
        eprintln!(
            "unknown scenario `{}`; the scenarios are {}",
            args.scenario,
            names.join(", ")
        );
        return ExitCode::from(2);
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
            report(&scenario, &tunings, args.seed, args.fights);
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

/// Prints one column of results for each tuning.
fn report(scenario: &Scenario, tunings: &[(&Path, Tuning)], seed: u64, fights: u32) {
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
