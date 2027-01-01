//! Runs fights with no graphics and prints who wins and how long it takes.

mod attribute;
mod format_json;
mod format_text;
mod long_perf;
mod runner;
mod terrain;

use format_json::json;
use format_text::text;
use runner::{alarms, fun_report, gate_report, load, run, time_steps, whole_battle};

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use sim::fight::{PerSeed, Stopped, Summary, Swapped};
use sim::policy::{Played, Player};
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;

#[derive(Parser)]
pub(crate) struct Args {
    /// Which fight: the name of a file in `--scenarios`, or a path to a `.ron` file.
    #[arg(long, required_unless_present_any = ["list_scenarios", "alarms", "terrain"])]
    pub(crate) scenario: Option<String>,
    /// Where the scenario files are.
    #[arg(long, default_value = "content/scenarios")]
    pub(crate) scenarios: PathBuf,
    /// Prints the names in `--scenarios` and stops.
    #[arg(long)]
    pub(crate) list_scenarios: bool,
    /// How many to run.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..),
          required_unless_present_any = ["timing", "list_scenarios", "alarms", "terrain", "long_perf"])]
    pub(crate) fights: Option<u32>,
    /// The first fight's seed. Each later fight takes the next one. 1 with `--timing`.
    #[arg(long, required_unless_present_any = ["timing", "list_scenarios", "alarms", "terrain", "long_perf"])]
    pub(crate) seed: Option<u64>,
    /// Threads to fight on, all the machine has if not given. Results do not change.
    #[arg(long, conflicts_with = "timing", value_parser = clap::value_parser!(u32).range(1..))]
    pub(crate) jobs: Option<u32>,
    /// Each side takes the other's colour and end of the field.
    #[arg(long)]
    pub(crate) swap_sides: bool,
    /// Who stands in for the scenario's player: passive, absent, reckless, cautious
    /// or ai:SKILL. Not given, that fighter's own AI fights it.
    #[arg(long, conflicts_with = "timing")]
    pub(crate) player_policy: Option<Player>,
    /// Most steps the fights of one tuning may take together, or with `--fun` the
    /// fights of each player kind. Past it, what fit is printed and batch fails.
    #[arg(long, conflicts_with = "timing")]
    pub(crate) step_budget: Option<u64>,
    /// Reports on the whole battle: how even, what each side got for its points
    /// and what is odd. Each seed is also fought with the colours exchanged.
    #[arg(long, conflicts_with = "timing")]
    pub(crate) battle: bool,
    /// Reports raw measures of the player's slot (waiting, what the player's choices
    /// change, openings and fairness) with ranges, for each player kind or the one
    /// `--player-policy` names.
    #[arg(long, conflicts_with_all = ["timing", "battle"])]
    pub(crate) fun: bool,
    /// The M6 agency gate table: ablation arms, seats, naive baseline,
    /// order spam vs committed, preset vs hand, aura arms.
    #[arg(long, conflicts_with_all = ["timing", "battle", "fun"])]
    pub(crate) gate: bool,
    /// Asks the five alarms of every scenario a baseline file lists, with the
    /// seeds, fights and player kinds it names, and fails on a line crossed with
    /// no reason written there for that kind.
    #[arg(long, conflicts_with_all = [
        "scenario", "fights", "seed", "timing", "battle", "fun", "gate", "player_policy",
        "swap_sides", "step_budget", "list_scenarios", "compare", "format",
    ])]
    pub(crate) alarms: Option<PathBuf>,
    /// How the results are printed.
    #[arg(long, conflicts_with = "timing", value_enum, default_value_t = Format::Text)]
    pub(crate) format: Format,
    /// Times each step of one fight's first 60 seconds instead of running many.
    #[arg(long, conflicts_with_all = ["fights", "compare"])]
    pub(crate) timing: bool,
    /// M8 terrain measurement: validity sample, archetype win
    /// rates commanded and naive, 500-soldier step cost. Fights
    /// and seed default to 20 and 1.
    #[arg(long, conflicts_with_all = [
        "scenario", "timing", "battle", "fun", "gate", "player_policy",
        "swap_sides", "step_budget", "list_scenarios", "compare", "alarms",
    ])]
    pub(crate) terrain: bool,
    /// Attribution: paired-seed ablations (skill, terrain, setup,
    /// matchup, troop) saying whether to tune the troop or the scenario.
    #[arg(long, conflicts_with_all = ["timing", "battle", "fun", "gate", "terrain", "alarms", "compare"])]
    pub(crate) attribute: bool,
    /// Long-battle perf: step cost in 30-second buckets over many
    /// minutes, with entity counts, to catch gradual buildup leaks.
    /// Value is minutes of sim time.
    #[arg(long, conflicts_with_all = ["timing", "battle", "fun", "gate", "terrain", "alarms", "compare", "attribute", "fights"])]
    pub(crate) long_perf: Option<u32>,
    /// The combat numbers.
    #[arg(long, default_value = "content/tuning.ron")]
    pub(crate) tuning: PathBuf,
    /// A second tuning file to run on the same seeds, for comparison.
    #[arg(long)]
    pub(crate) compare: Option<PathBuf>,
}

#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Format {
    Text,
    Json,
}

/// The results of one tuning.
pub(crate) struct Column {
    pub(crate) tuning: String,
    pub(crate) summary: Summary,
    pub(crate) fights_per_second: f64,
}

fn main() -> ExitCode {
    let args = Args::parse();
    if args.list_scenarios {
        return list(&args.scenarios);
    }
    if let Some(path) = &args.alarms {
        return match alarms(&args, path) {
            Ok((text, passed)) => {
                print!("{text}");
                if passed {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("{error}");
                ExitCode::from(2)
            }
        };
    }
    if args.terrain {
        let tuning = match load(&args.tuning) {
            Ok(tuning) => tuning,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        };
        let report = match terrain::terrain_report(
            &tuning,
            args.fights.unwrap_or(20),
            args.seed.unwrap_or(1),
            args.jobs,
            args.format,
        ) {
            Ok(report) => report,
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        };
        print!("{report}");
        if matches!(args.format, Format::Json) {
            println!();
        }
        return ExitCode::SUCCESS;
    }
    // Clap asks for it whenever the list is not wanted.
    let wanted = args.scenario.as_deref().unwrap_or_default();
    let scenario = match ScenarioFile::find(&args.scenarios, wanted) {
        Ok(scenario) => scenario,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    if args.player_policy.is_some() && scenario.player.is_none() {
        eprintln!("{}: it has no player to stand in for", scenario.name);
        return ExitCode::from(2);
    }
    let mut paths = vec![args.tuning.as_path()];
    paths.extend(args.compare.as_deref());
    // Every file is read before any fight, so a bad one is known at once.
    let tunings: Result<Vec<(&Path, Tuning)>, String> = paths
        .into_iter()
        .map(|path| Ok((path, load(path)?)))
        .collect();
    let tunings = match tunings {
        Ok(tunings) => tunings,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let seed = args.seed.unwrap_or(1);
    if args.attribute || args.long_perf.is_some() {
        return attribute_or_long_perf(&args, &scenario, &tunings, seed);
    }
    let Some(fights) = args.fights else {
        let start = if args.swap_sides {
            Swapped(&scenario).per_seed(seed).into_owned()
        } else {
            scenario.expand(seed)
        };
        for (path, tuning) in tunings {
            time_steps(&start, path, tuning, seed, args.swap_sides);
        }
        return ExitCode::SUCCESS;
    };
    if args.fun {
        return fun_report(&args, &scenario, &tunings, seed, fights);
    }
    if args.gate {
        return gate_report(&args, &scenario, &tunings, seed, fights);
    }
    if args.battle {
        return whole_battle(&args, &scenario, &tunings, seed, fights);
    }
    let columns = match args.player_policy {
        Some(player) => run(&args, &Played(&scenario, player), &tunings, seed, fights),
        None => run(&args, &scenario, &tunings, seed, fights),
    };
    match args.format {
        Format::Text => {
            if let Some(player) = args.player_policy {
                println!("player: {player}");
            }
            print!(
                "{}",
                text(&scenario.name, &columns, seed, fights, args.swap_sides)
            );
        }
        Format::Json => println!("{}", json(&scenario.name, &columns, seed, fights, &args)),
    }
    if columns
        .iter()
        .any(|c| c.summary.stopped == Some(Stopped::StepBudget))
    {
        eprintln!("the step budget ran out before every fight was fought");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// `--attribute` / `--long-perf`: one tuning, one report.
fn attribute_or_long_perf(
    args: &Args,
    scenario: &ScenarioFile,
    tunings: &[(&Path, Tuning)],
    seed: u64,
) -> ExitCode {
    let Some((_, tuning)) = tunings.first() else {
        return ExitCode::FAILURE;
    };
    let jobs = args.jobs.map_or_else(
        || std::thread::available_parallelism().map_or(1, usize::from),
        |jobs| jobs as usize,
    );
    let report = if args.attribute {
        attribute::attribute_report(
            scenario,
            tuning,
            seed,
            args.fights.unwrap_or(200),
            jobs,
            args.format,
        )
    } else {
        long_perf::long_perf_report(
            scenario,
            tuning,
            seed,
            args.long_perf.unwrap_or(10),
            args.format,
        )
    };
    match report {
        Ok(text) => {
            print!("{text}");
            if matches!(args.format, Format::Json) {
                println!();
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Prints the name of every scenario in `folder`, and what is wrong with any
/// that does not load.
fn list(folder: &Path) -> ExitCode {
    let files = match ScenarioFile::load_folder(folder) {
        Ok(files) => files,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let mut code = ExitCode::SUCCESS;
    for file in files {
        match file {
            Ok(file) => println!("{}", file.name),
            Err(error) => {
                eprintln!("{error}");
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
