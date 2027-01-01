//! Running the fights batch was asked for: alarms, battles, fun measures,
//! and timing. Printing what came back is `format_text`/`format_json`.

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use sim::alarm::{Alarm, Baseline, Finding, Verdict};
use sim::battle::{self, Report};
use sim::command::Command;
use sim::driver::Driver;
use sim::fight::{self, Control, PerSeed, Stopped, Swapped};
use sim::fighter::Stance;
use sim::fun;
use sim::policy::Played;
use sim::scenario::Scenario;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::{STEPS_PER_SECOND, World};

use crate::format_json::{battle_json, gate_json, profile_json, quoted};
use crate::format_text::{Unit, battle_text, fun_text, gate_text, measure_text, swap_note};
use crate::{Args, Column, Format};

/// Steps `--timing` times: the first 60 seconds of a fight.
const TIMED_STEPS: u32 = 60 * STEPS_PER_SECOND as u32;

/// `--alarms`: what they say of each scenario, and whether all is well.
pub(crate) fn alarms(args: &Args, path: &Path) -> Result<(String, bool), String> {
    let shown = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
    let baseline = Baseline::from_ron(&text).map_err(|e| format!("{shown}: {e}"))?;
    let players = baseline.player_kinds()?;
    let tuning = load(&args.tuning)?;
    let mut names = Vec::new();
    for file in ScenarioFile::load_folder(&args.scenarios)? {
        names.push(file?.name);
    }
    let mut out = format!(
        "alarms: players {}, {} fights from seed {}, tuning {}\n",
        baseline.players.join(" "),
        baseline.fights,
        baseline.seed,
        args.tuning.display()
    );
    let mut passed = true;
    for name in baseline.uncovered(&names) {
        passed = false;
        out += &format!("{name}: FAILS, it is neither listed nor left out in {shown}\n");
    }
    for listed in &baseline.scenarios {
        let file = ScenarioFile::find(&args.scenarios, &listed.name)?;
        let (profiles, _) = fun::run(
            &file,
            &players,
            &tuning,
            baseline.seed,
            baseline.fights,
            &control(args),
        )
        .map_err(|e| format!("{}: {e}", listed.name))?;
        for (player, profile) in baseline.players.iter().zip(profiles) {
            out += &format!("{} {player}\n", listed.name);
            for finding in listed.findings(player, &profile.raw) {
                passed &= !finding.fails();
                out += &alarm_line(finding);
            }
        }
    }
    for left in &baseline.left_out {
        out += &format!("{}: left out: {}\n", left.name, left.reason);
    }
    out += if passed {
        "no line is crossed without a reason\n"
    } else {
        "FAILED: see FAILS above\n"
    };
    Ok((out, passed))
}

fn alarm_line(finding: Finding) -> String {
    let said = match (finding.verdict, finding.reason) {
        (Verdict::Clear, None) => "clear".to_owned(),
        (Verdict::Clear, Some(_)) => "clear, so its written reason can go".to_owned(),
        (Verdict::CannotTell, _) => "cannot tell".to_owned(),
        (Verdict::NoMeasure, _) => "nothing to measure".to_owned(),
        (Verdict::Crossed, Some(reason)) => format!("over the line, known: {reason}"),
        (Verdict::Crossed, None) => "FAILS, over the line with no reason written".to_owned(),
    };
    // Its line is zero, which a whole percent rounds a small win rate to.
    let measured = match (finding.alarm, finding.measure) {
        (Alarm::WinOverPassive, Some(m)) => {
            let of = |v: f64| format!("{:.1}%", v * 100.0);
            format!("{} ({} to {})", of(m.value), of(m.low), of(m.high))
        }
        _ => measure_text(Unit::Share, finding.measure),
    };
    format!(
        "  {:<20}{measured:<26}{said}\n",
        finding.alarm.measure_name()
    )
}

/// The fights of each tuning, with the sides and the budget `args` ask for.
pub(crate) fn run(
    args: &Args,
    scenario: &(impl PerSeed + Sync),
    tunings: &[(&Path, Tuning)],
    seed: u64,
    fights: u32,
) -> Vec<Column> {
    tunings
        .iter()
        .map(|(path, tuning)| {
            let control = control(args);
            let start = Instant::now();
            let summary = if args.swap_sides {
                fight::run_many(&Swapped(scenario), tuning, seed, fights, &control)
            } else {
                fight::run_many(scenario, tuning, seed, fights, &control)
            };
            let rate = f64::from(summary.fights()) / start.elapsed().as_secs_f64();
            Column {
                tuning: path.display().to_string(),
                summary,
                fights_per_second: rate,
            }
        })
        .collect()
}

fn control(args: &Args) -> Control {
    let jobs = args.jobs.map_or_else(
        || std::thread::available_parallelism().map_or(1, usize::from),
        |jobs| jobs as usize,
    );
    Control {
        jobs,
        step_budget: args.step_budget,
        ..Control::default()
    }
}

/// `--battle`: one report for each tuning.
pub(crate) fn whole_battle(
    args: &Args,
    file: &ScenarioFile,
    tunings: &[(&Path, Tuning)],
    seed: u64,
    fights: u32,
) -> ExitCode {
    let reports: Vec<(String, Report)> = tunings
        .iter()
        .map(|(path, tuning)| {
            let report = match args.player_policy {
                Some(player) => report(args, &Played(file, player), tuning, seed, fights),
                None => report(args, file, tuning, seed, fights),
            };
            (path.display().to_string(), report)
        })
        .collect();
    match args.format {
        Format::Text => {
            if let Some(player) = args.player_policy {
                println!("player: {player}");
            }
            for (tuning, report) in &reports {
                let name = format!("{}{}", file.name, swap_note(args.swap_sides));
                print!("{}", battle_text(&name, tuning, report));
            }
        }
        Format::Json => {
            let runs: Vec<String> = reports
                .iter()
                .map(|(tuning, report)| battle_json(tuning, report))
                .collect();
            println!(
                r#"{{"scenario":{},"first_seed":{seed},"fights_asked":{fights},"sides_swapped":{},"player_policy":{},"runs":[{}]}}"#,
                quoted(&file.name),
                args.swap_sides,
                args.player_policy
                    .map_or_else(|| "null".to_owned(), |p| quoted(&p.to_string())),
                runs.join(",")
            );
        }
    }
    if reports
        .iter()
        .any(|(_, r)| r.stopped == Some(Stopped::StepBudget))
    {
        eprintln!("the step budget ran out before every fight was fought");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn report(
    args: &Args,
    scenario: &(impl PerSeed + Sync),
    tuning: &Tuning,
    seed: u64,
    fights: u32,
) -> Report {
    let control = control(args);
    if args.swap_sides {
        battle::run(&Swapped(scenario), tuning, seed, fights, &control)
    } else {
        battle::run(scenario, tuning, seed, fights, &control)
    }
}

/// `--fun`: the measures of each player kind under each tuning.
pub(crate) fn fun_report(
    args: &Args,
    file: &ScenarioFile,
    tunings: &[(&Path, Tuning)],
    seed: u64,
    fights: u32,
) -> ExitCode {
    let players = args
        .player_policy
        .map_or_else(|| fun::PLAYERS.to_vec(), |player| vec![player]);
    let mut runs = Vec::new();
    let mut short = false;
    for (path, tuning) in tunings {
        let control = control(args);
        let measured = if args.swap_sides {
            fun::run(&Swapped(file), &players, tuning, seed, fights, &control)
        } else {
            fun::run(file, &players, tuning, seed, fights, &control)
        };
        let (profiles, stopped) = match measured {
            Ok(measured) => measured,
            Err(error) => {
                eprintln!("{}: {error}", file.name);
                return ExitCode::from(2);
            }
        };
        short |= stopped == Some(Stopped::StepBudget);
        runs.push((path.display().to_string(), profiles));
    }
    match args.format {
        Format::Text => {
            for (tuning, profiles) in &runs {
                let name = format!("{}{}", file.name, swap_note(args.swap_sides));
                print!("{}", fun_text(&name, tuning, profiles, seed, fights));
            }
        }
        Format::Json => {
            let runs: Vec<String> = runs
                .iter()
                .map(|(tuning, profiles)| {
                    let players: Vec<String> = profiles.iter().map(profile_json).collect();
                    format!(
                        r#"{{"tuning":{},"players":[{}]}}"#,
                        quoted(tuning),
                        players.join(",")
                    )
                })
                .collect();
            println!(
                r#"{{"scenario":{},"first_seed":{seed},"fights_asked":{fights},"sides_swapped":{},"runs":[{}]}}"#,
                quoted(&file.name),
                args.swap_sides,
                runs.join(",")
            );
        }
    }
    if short {
        eprintln!("the step budget ran out before every fight was fought");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

pub(crate) fn load(path: &Path) -> Result<Tuning, String> {
    let shown = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
    Tuning::from_ron(&text).map_err(|e| format!("{shown}: {e}"))
}

/// Prints how long the steps of one fight took.
pub(crate) fn time_steps(
    scenario: &Scenario,
    path: &Path,
    tuning: Tuning,
    seed: u64,
    swapped: bool,
) {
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
        "{}{}: {} steps from seed {seed}, {} of {} standing at the end, tuning {}",
        scenario.name,
        swap_note(swapped),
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
pub(crate) struct Spread {
    pub(crate) mean: f64,
    /// The smallest time that 99 in 100 are at or under.
    pub(crate) p99: f64,
    pub(crate) worst: f64,
}

impl Spread {
    /// `None` for no times. Sorts them.
    pub(crate) fn of(times: &mut [f64]) -> Option<Spread> {
        times.sort_unstable_by(f64::total_cmp);
        let worst = *times.last()?;
        let rank = (times.len() * 99).div_ceil(100);
        let p99 = *times.get(rank.saturating_sub(1))?;
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        Some(Spread { mean, p99, worst })
    }
}

/// `--gate`: the M6 agency gate table for one composition: ablation
/// arms in the archer seat (adoption is read there), every seat all-on,
/// naive, spam vs committed, preset vs hand, and the aura arms.
pub(crate) fn gate_report(
    args: &Args,
    file: &ScenarioFile,
    tunings: &[(&Path, Tuning)],
    seed: u64,
    fights: u32,
) -> ExitCode {
    use sim::fun::gate::{Arm, Seat, run_arm, source_swap_max_diff};
    let Some((_, tuning)) = tunings.first() else {
        return ExitCode::FAILURE;
    };
    let mut wanted: Vec<(Arm, Seat)> = Arm::ABLATIONS
        .iter()
        .map(|&arm| (arm, Seat::Archer))
        .collect();
    wanted.extend([Seat::Warrior, Seat::Shield, Seat::Command].map(|seat| (Arm::AllOn, seat)));
    wanted.extend(
        [
            Arm::NaiveBaseline,
            Arm::OrderSpam,
            Arm::CommittedOrders,
            Arm::PresetPlacement,
            Arm::HandPlacement,
            Arm::RookiesAlone,
            Arm::RookiesWithSource,
            Arm::AllVeterans,
        ]
        .map(|arm| (arm, Seat::Command)),
    );
    // Rows in parallel; results in row order whatever the job count.
    let jobs = control(args).jobs.max(1);
    let rows: Vec<_> = std::thread::scope(|scope| {
        let chunks: Vec<_> = wanted
            .chunks(wanted.len().div_ceil(jobs).max(1))
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|&(arm, seat)| {
                            (arm, seat, run_arm(file, tuning, seed, fights, arm, seat))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        chunks
            .into_iter()
            .flat_map(|handle| handle.join().unwrap_or_default())
            .collect()
    });
    match args.format {
        Format::Text => {
            print!("{}", gate_text(&file.name, &rows, tuning, seed, fights));
            println!(
                "source-swap max channel diff (veteran/banner/high-CHA, same row): {:.6}",
                source_swap_max_diff(tuning)
            );
        }
        Format::Json => println!("{}", gate_json(&file.name, &rows, seed, fights)),
    }
    ExitCode::SUCCESS
}
