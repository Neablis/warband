//! Runs fights with no graphics and prints who wins and how long it takes.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, ValueEnum};
use sim::alarm::{Alarm, Baseline, Finding, Verdict};
use sim::battle::{self, Anomaly, Check, Odd, Party, Report, Unjudged, Why};
use sim::command::Command;
use sim::driver::Driver;
use sim::fight::{self, Control, Draw, PerSeed, Stopped, Summary, Swapped};
use sim::fighter::{FighterId, Stance};
use sim::fun::{self, Measure, Profile, Raw};
use sim::policy::{Played, Player};
use sim::scenario::Scenario;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::{STEPS_PER_SECOND, World};

/// Steps `--timing` times: the first 60 seconds of a fight.
const TIMED_STEPS: u32 = 60 * STEPS_PER_SECOND as u32;

#[derive(Parser)]
struct Args {
    /// Which fight: the name of a file in `--scenarios`, or a path to a `.ron` file.
    #[arg(long, required_unless_present_any = ["list_scenarios", "alarms"])]
    scenario: Option<String>,
    /// Where the scenario files are.
    #[arg(long, default_value = "content/scenarios")]
    scenarios: PathBuf,
    /// Prints the names in `--scenarios` and stops.
    #[arg(long)]
    list_scenarios: bool,
    /// How many to run.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..),
          required_unless_present_any = ["timing", "list_scenarios", "alarms"])]
    fights: Option<u32>,
    /// The first fight's seed. Each later fight takes the next one. 1 with `--timing`.
    #[arg(long, required_unless_present_any = ["timing", "list_scenarios", "alarms"])]
    seed: Option<u64>,
    /// Threads to fight on, all the machine has if not given. Results do not change.
    #[arg(long, conflicts_with = "timing", value_parser = clap::value_parser!(u32).range(1..))]
    jobs: Option<u32>,
    /// Each side takes the other's colour and end of the field.
    #[arg(long)]
    swap_sides: bool,
    /// Who stands in for the scenario's player: passive, absent, reckless, cautious
    /// or ai:SKILL. Not given, that fighter's own AI fights it.
    #[arg(long, conflicts_with = "timing")]
    player_policy: Option<Player>,
    /// Most steps the fights of one tuning may take together, or with `--fun` the
    /// fights of each player kind. Past it, what fit is printed and batch fails.
    #[arg(long, conflicts_with = "timing")]
    step_budget: Option<u64>,
    /// Reports on the whole battle: how even, what each side got for its points
    /// and what is odd. Each seed is also fought with the colours exchanged.
    #[arg(long, conflicts_with = "timing")]
    battle: bool,
    /// Reports raw measures of the player's slot (waiting, what the player's choices
    /// change, openings and fairness) with ranges, for each player kind or the one
    /// `--player-policy` names.
    #[arg(long, conflicts_with_all = ["timing", "battle"])]
    fun: bool,
    /// Asks the five alarms of every scenario a baseline file lists, with the
    /// seeds, fights and player kinds it names, and fails on a line crossed with
    /// no reason written there for that kind.
    #[arg(long, conflicts_with_all = [
        "scenario", "fights", "seed", "timing", "battle", "fun", "player_policy",
        "swap_sides", "step_budget", "list_scenarios", "compare", "format",
    ])]
    alarms: Option<PathBuf>,
    /// How the results are printed.
    #[arg(long, conflicts_with = "timing", value_enum, default_value_t = Format::Text)]
    format: Format,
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

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

/// The results of one tuning.
struct Column {
    tuning: String,
    summary: Summary,
    fights_per_second: f64,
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

/// `--alarms`: what they say of each scenario, and whether all is well.
fn alarms(args: &Args, path: &Path) -> Result<(String, bool), String> {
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
fn run(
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
fn whole_battle(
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
fn fun_report(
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

/// A raw number to `places` decimals, or a dash for none.
fn number(value: Option<f64>, places: usize) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format!("{v:.places$}"))
}

fn rate(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format!("{:.0}%", 100.0 * v))
}

/// How a measure is written in text.
#[derive(Clone, Copy)]
enum Unit {
    Share,
    Number(usize),
}

/// Each ranged measure under the name it has in both formats.
fn measures(r: &Raw) -> [(&'static str, Unit, Option<Measure>); 19] {
    use Unit::{Number, Share};
    [
        ("dead_share", Share, r.dead_share),
        ("decisions_a_minute", Number(1), r.decisions_a_minute),
        ("top_action_share", Share, r.top_action_share),
        ("mop_up_share", Share, r.mop_up_share),
        ("seconds_to_contact", Number(1), r.seconds_to_contact),
        ("win_rate", Share, r.win_rate),
        ("passive_win_rate", Share, r.passive_win_rate),
        ("win_over_passive", Share, r.win_over_passive),
        ("margin_over_passive", Number(2), r.margin_over_passive),
        ("draw_share", Share, r.draw_share),
        ("median_moments", Number(1), r.median_moments),
        ("openings_a_minute", Number(1), r.openings_a_minute),
        ("openings_used_share", Share, r.openings_used_share),
        ("opening_kill_share", Share, r.opening_kill_share),
        ("unseen_death_share", Share, r.unseen_death_share),
        ("unseen_damage_share", Share, r.unseen_damage_share),
        ("warning_steps", Number(0), r.warning_steps),
        ("too_tired_a_fight", Number(1), r.too_tired_a_fight),
        ("own_damage_a_fight", Number(1), r.own_damage_a_fight),
    ]
}

fn counts(r: &Raw) -> [(&'static str, u32); 7] {
    [
        ("openings", r.openings),
        ("openings_used", r.openings_used),
        ("openings_created", r.openings_created),
        ("caddied", r.caddied),
        ("deaths", r.deaths),
        ("unseen_deaths", r.unseen_deaths),
        ("burst_deaths", r.burst_deaths),
    ]
}

fn measure_text(unit: Unit, measure: Option<Measure>) -> String {
    measure.map_or_else(
        || "-".to_owned(),
        |m| {
            let of = |v| match unit {
                Unit::Share => rate(Some(v)),
                Unit::Number(places) => number(Some(v), places),
            };
            format!("{} ({} to {})", of(m.value), of(m.low), of(m.high))
        },
    )
}

fn fun_text(name: &str, tuning: &str, profiles: &[Profile], seed: u64, fights: u32) -> String {
    let mut out = format!(
        "{name}: {fights} fights from seed {seed}, tuning {tuning}\n\
         Raw measures with 95% ranges. Evidence from scripted players, not a verdict.\n"
    );
    for p in profiles {
        out += &format!(
            "player {}, {} of {fights} fights measured\n",
            p.player, p.fights
        );
        for (key, unit, measure) in measures(&p.raw) {
            out += &format!("  {key:<22}{}\n", measure_text(unit, measure));
        }
        out += &format!(
            "  {:<22}{}\n",
            "top_action",
            p.raw.top_action.unwrap_or("-")
        );
        out += &format!(
            "  {:<22}{:.1}\n",
            "longest_lull_seconds", p.raw.longest_lull_seconds
        );
        for (key, count) in counts(&p.raw) {
            out += &format!("  {key:<22}{count}\n");
        }
    }
    let wins = |player| {
        let found = profiles.iter().find(|p| p.player == player);
        found.and_then(|p| p.raw.win_rate).map(|m| m.value)
    };
    if let (Some(low), Some(high)) = (wins(Player::Ai(0.3)), wins(Player::Ai(0.8))) {
        out += &format!(
            "skill slope: ai:0.8 wins {:.0} points more than ai:0.3\n",
            100.0 * (high - low)
        );
    }
    out
}

fn profile_json(p: &Profile) -> String {
    let ranged = measures(&p.raw).map(|(key, _, measure)| {
        let measure = measure.map_or_else(
            || "null".to_owned(),
            |m| {
                format!(
                    r#"{{"value":{},"low":{},"high":{}}}"#,
                    m.value, m.low, m.high
                )
            },
        );
        format!(r#""{key}":{measure}"#)
    });
    let top = p.raw.top_action.map_or_else(|| "null".to_owned(), quoted);
    let rest = [
        format!(r#""top_action":{top}"#),
        format!(r#""longest_lull_seconds":{}"#, p.raw.longest_lull_seconds),
    ];
    let counted = counts(&p.raw).map(|(key, count)| format!(r#""{key}":{count}"#));
    let raw: Vec<String> = ranged.into_iter().chain(rest).chain(counted).collect();
    format!(
        r#"{{"player":{},"fights":{},"raw":{{{}}}}}"#,
        quoted(&p.player.to_string()),
        p.fights,
        raw.join(",")
    )
}

/// Anomalies printed in text. JSON has them all.
const SHOWN: usize = 12;

fn per_cent(share: Option<f32>) -> String {
    share.map_or_else(|| "-".to_owned(), |s| format!("{:.0}%", 100.0 * s))
}

/// `most` is the most that each point could return, where that is known.
fn party_row(label: &str, party: &Party, most: Option<f32>) -> String {
    let returned = party
        .returned()
        .map_or_else(|| "-".to_owned(), |r| format!("{r:.2}"));
    let most = most.map_or_else(|| "-".to_owned(), |m| format!("{m:.2}"));
    format!(
        "{label:<16}{:>9.0}{:>9.1}{:>7.2}{:>9.1}{returned:>8}{most:>9}{:>8.1}\n",
        party.fighters, party.points, party.skill, party.output, party.own
    )
}

/// Who an anomaly is about.
fn name_of(report: &Report, fighter: FighterId) -> String {
    let id = fighter.0;
    let Some(place) = report.places.iter().find(|p| p.id == fighter) else {
        return format!("fighter {id}");
    };
    let group = if place.group.is_empty() {
        String::new()
    } else {
        format!(" of {}", place.group)
    };
    format!(
        "fighter {id}{group} ({:?}, level {})",
        place.side, place.level
    )
}

fn what(odd: Odd, fights: u32) -> String {
    match odd {
        Odd::OftenBest { share, expected } => format!(
            "took down the most of those like it (same side, group and level) in {} of fights; by chance it would be {}",
            per_cent(Some(share)),
            per_cent(Some(expected))
        ),
        Odd::Standout {
            ratio,
            fence,
            fights: times,
        } => format!(
            "in {times} of {fights} fights did far more than a best fighter usually does: up to {ratio:.1} times its side's average for each point, where over {fence:.1} is unusual"
        ),
        Odd::Return {
            level,
            returned,
            rest,
            reached,
        } => format!(
            "level {level} took down {returned:.2} points of enemy for each point it brought, the other levels {rest:.2}; that is {} of what was there for it",
            per_cent(Some(reached))
        ),
        Odd::Untouched { fights: missed } => {
            format!("never struck an enemy nor was struck by one in {missed} of {fights} fights")
        }
        Odd::Colour { favours } => {
            format!("its army wins more when it is {favours:?} than when it is the other colour")
        }
        Odd::TimedOut {
            draw,
            fights: times,
        } => {
            let why = if draw == Draw::NoBlows {
                "no blow for 20 s"
            } else {
                "time ran out"
            };
            format!(
                "{times} of {fights} fights were drawn because {why}; this is who did best in one of them"
            )
        }
    }
}

fn not_judged(unjudged: Unjudged) -> String {
    let check = match unjudged.check {
        Check::OftenBest => "one place often being best",
        Check::Standout => "a fight where one fighter did far more than usual",
        Check::Return => "a level taking down little for its points",
        Check::Untouched => "a fighter never in the fighting",
        Check::Colour => "one colour winning more",
        Check::TimedOut => "too many fights running out of time",
    };
    let why = match unjudged.why {
        Why::Fewer(needs) => format!("needs {needs} fights"),
        Why::FewerUsable(needs) => {
            format!("needs {needs} fights in which enough was taken down")
        }
        Why::NoSpread => "most best fighters did exactly the same".to_owned(),
        Why::NoPeers => "no two fighters are alike".to_owned(),
        Why::SmallSides => {
            "the sides are so small that one fighter doing everything is ordinary".to_owned()
        }
    };
    format!("  not judged: {check}: {why}\n")
}

fn battle_text(name: &str, tuning: &str, r: &Report) -> String {
    let of = r.fights;
    let [blue, red] = r.wins;
    let mut out = format!(
        "{name}: {of} fights from seed {}, tuning {tuning}\n",
        r.first_seed
    );
    let mut row = |label: &str, value: String| out += &format!("{label:<16}{value}\n");
    row("blue wins", share(blue, of));
    row("red wins", share(red, of));
    row("draws", share(r.draws, of));
    row("  no blows 20 s", share(r.no_blows, of));
    row("  time up", share(r.time_ups, of));
    row(
        "length",
        format!("{:.1} s (the middle fight)", r.median_seconds),
    );
    row(
        "winner has left",
        format!(
            "{} of its strength (points times health), in the middle fight; draws are left out",
            per_cent(r.winner_left)
        ),
    );
    let changes = if of == 0 {
        "-".to_owned()
    } else {
        format!("{:.1} a fight on average", r.lead_changes)
    };
    row("lead changes", changes);
    row(
        "decided at",
        format!(
            "{} of the way through, in the middle fight; draws are left out. From then on the winner stayed ahead by over 5% of all the strength still standing",
            per_cent(r.decided)
        ),
    );
    if let Some(c) = r.colours {
        row(
            "colours swapped",
            format!(
                "Blue's army wins {} of {} as Blue, {} as Red",
                c.as_blue, c.fights, c.as_red
            ),
        );
    }
    if let Some(top) = r.top {
        row(
            "best fighter",
            format!(
                "took down {:.1} times its side's average for each point in the middle fight; 99 fights in 100 stay under {:.1}; the most was {:.1} (seed {})",
                top.median, top.p99, top.most, top.seed
            ),
        );
    }
    if let Some((fighter, share, has_peer)) = r.most_best {
        let alone = if has_peer {
            ""
        } else {
            "; nobody is like it, so this is not judged as odd"
        };
        out += &format!(
            "{:<16}{}, in {} of fights{alone}\n",
            "most often best",
            name_of(r, fighter),
            per_cent(Some(share))
        );
    }
    out += &format!(
        "{:<16}{:>9}{:>9}{:>7}{:>9}{:>8}{:>9}{:>8}\n",
        "a fight", "fighters", "points", "skill", "output", "return", "at most", "own"
    );
    let [b, r_side] = r.sides;
    for (label, party, enemy) in [("blue", b, r_side), ("red", r_side, b)] {
        let most = (party.points > 0.0).then_some(enemy.points / party.points);
        out += &party_row(label, &party, most);
    }
    for (group, party) in &r.groups {
        out += &party_row(&format!("group {group}"), party, None);
    }
    for (level, party) in &r.levels {
        out += &party_row(&format!("level {level}"), party, None);
    }
    out += "  points: what it brought. output: points of enemy it took down. return: output for each point.\n  at most: the return if it took down every enemy. own: points of its own side it took down.\n  skill: how well its AI fights, 0 to 1. All are averages for one fight.\n";
    if !r.odd.is_empty() {
        out += &format!("odd: {}\n", r.odd.len());
    } else if r.unjudged.is_empty() {
        out += "odd: nothing\n";
    } else {
        out += "odd: nothing in what was judged\n";
    }
    for anomaly in r.odd.iter().take(SHOWN) {
        out += &format!(
            "  seed {}: {}: {}\n",
            anomaly.seed,
            name_of(r, anomaly.fighter),
            what(anomaly.odd, of)
        );
    }
    if r.odd.len() > SHOWN {
        out += &format!("  and {} more, all in --format json\n", r.odd.len() - SHOWN);
    }
    if !r.odd.is_empty() {
        out += "  to watch one: open the scenario in the sandbox, type the number in the Seed box, press Restart, then V to watch only.\n";
    }
    for &unjudged in &r.unjudged {
        out += &not_judged(unjudged);
    }
    out
}

/// A number, or `null` for none.
fn or_null(value: Option<f32>) -> String {
    value.map_or_else(|| "null".to_owned(), |v| v.to_string())
}

fn party_json(party: &Party) -> String {
    format!(
        r#""fighters":{},"points":{},"skill":{},"output":{},"return":{},"own":{}"#,
        party.fighters,
        party.points,
        party.skill,
        party.output,
        or_null(party.returned()),
        party.own
    )
}

fn odd_json(anomaly: &Anomaly) -> String {
    let what = match anomaly.odd {
        Odd::OftenBest { share, expected } => {
            format!(r#""kind":"often best","share":{share},"expected":{expected}"#)
        }
        Odd::Standout {
            ratio,
            fence,
            fights,
        } => {
            format!(r#""kind":"standout","ratio":{ratio},"fence":{fence},"fights":{fights}"#)
        }
        Odd::Return {
            level,
            returned,
            rest,
            reached,
        } => format!(
            r#""kind":"return","level":{level},"return":{returned},"rest":{rest},"reached":{reached}"#
        ),
        Odd::Untouched { fights } => format!(r#""kind":"never in contact","fights":{fights}"#),
        Odd::Colour { favours } => {
            format!(
                r#""kind":"colour","favours":{}"#,
                quoted(&format!("{favours:?}"))
            )
        }
        Odd::TimedOut { draw, fights } => {
            let why = quoted(&format!("{draw:?}"));
            format!(r#""kind":"timed out","draw":{why},"fights":{fights}"#)
        }
    };
    format!(
        r#"{{{what},"fighter":{},"seed":{}}}"#,
        anomaly.fighter.0, anomaly.seed
    )
}

fn unjudged_json(unjudged: &Unjudged) -> String {
    let why = match unjudged.why {
        Why::Fewer(needs) => format!(r#""why":"too few fights","needs":{needs}"#),
        Why::FewerUsable(needs) => {
            format!(r#""why":"too few usable fights","needs":{needs}"#)
        }
        Why::NoSpread => r#""why":"no spread""#.to_owned(),
        Why::NoPeers => r#""why":"no peers""#.to_owned(),
        Why::SmallSides => r#""why":"small sides""#.to_owned(),
    };
    format!(
        r#"{{"check":{},{why}}}"#,
        quoted(&format!("{:?}", unjudged.check))
    )
}

fn battle_json(tuning: &str, r: &Report) -> String {
    let of = r.fights;
    let list = |items: Vec<String>| format!("[{}]", items.join(","));
    let sides = ["blue", "red"].iter().zip(&r.sides);
    let sides = list(
        sides
            .map(|(side, p)| format!(r#"{{"side":"{side}",{}}}"#, party_json(p)))
            .collect(),
    );
    let groups = list(
        r.groups
            .iter()
            .map(|(g, p)| format!(r#"{{"group":{},{}}}"#, quoted(g), party_json(p)))
            .collect(),
    );
    let levels = list(
        r.levels
            .iter()
            .map(|(level, p)| format!(r#"{{"level":{level},{}}}"#, party_json(p)))
            .collect(),
    );
    let places = list(r
        .places
        .iter()
        .map(|p| {
            format!(
                r#"{{"fighter":{},"side":{},"group":{},"level":{},{},"best":{},"untouched":{}}}"#,
                p.id.0,
                quoted(&format!("{:?}", p.side)),
                quoted(&p.group),
                p.level,
                party_json(&p.all),
                p.best,
                p.untouched
            )
        })
        .collect());
    let top = r.top.map_or_else(
        || "null".to_owned(),
        |t| {
            format!(
                r#"{{"median":{},"p99":{},"most":{},"seed":{},"fence":{}}}"#,
                t.median,
                t.p99,
                t.most,
                t.seed,
                or_null(t.fence)
            )
        },
    );
    let colours = r.colours.map_or_else(
        || "null".to_owned(),
        |c| {
            format!(
                r#"{{"fights":{},"as_blue":{},"as_red":{}}}"#,
                c.fights, c.as_blue, c.as_red
            )
        },
    );
    let stopped = match r.stopped {
        None => "null",
        Some(Stopped::Cancelled) => r#""cancelled""#,
        Some(Stopped::StepBudget) => r#""step budget""#,
    };
    format!(
        concat!(
            r#"{{"tuning":{},"fights":{},"blue_wins":{},"red_wins":{},"draws":{},"#,
            r#""no_blows":{},"time_ups":{},"median_seconds":{},"winner_left":{},"#,
            r#""lead_changes":{},"decided":{},"top":{},"colours":{},"sides":{},"#,
            r#""groups":{},"levels":{},"places":{},"odd":{},"not_judged":{},"stopped":{}}}"#
        ),
        quoted(tuning),
        of,
        counted(r.wins[0], of),
        counted(r.wins[1], of),
        counted(r.draws, of),
        counted(r.no_blows, of),
        counted(r.time_ups, of),
        r.median_seconds,
        or_null(r.winner_left),
        r.lead_changes,
        or_null(r.decided),
        top,
        colours,
        sides,
        groups,
        levels,
        places,
        list(r.odd.iter().map(odd_json).collect()),
        list(r.unjudged.iter().map(unjudged_json).collect()),
        stopped
    )
}

fn load(path: &Path) -> Result<Tuning, String> {
    let shown = path.display();
    let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
    Tuning::from_ron(&text).map_err(|e| format!("{shown}: {e}"))
}

/// Prints how long the steps of one fight took.
fn time_steps(scenario: &Scenario, path: &Path, tuning: Tuning, seed: u64, swapped: bool) {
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

/// `n` of `of`, its share, and the 95% range of the true rate, in per cent.
fn share(n: u32, of: u32) -> String {
    let Some((low, high)) = fight::wilson(n, of) else {
        return n.to_string();
    };
    format!(
        "{n} ({:.1}%, {:.0} to {:.0})",
        100.0 * f64::from(n) / f64::from(of),
        100.0 * low,
        100.0 * high
    )
}

/// Said after a scenario's name, so that swapped results are not read as others.
fn swap_note(swapped: bool) -> &'static str {
    if swapped { " (sides swapped)" } else { "" }
}

/// One column of results for each tuning.
fn text(name: &str, columns: &[Column], seed: u64, fights: u32, swapped: bool) -> String {
    let note = swap_note(swapped);
    let mut out = format!("{name}{note}: {fights} fights from seed {seed}\n");
    let mut row = |label: &str, value: &dyn Fn(&Column) -> String| {
        let cells: String = columns
            .iter()
            .map(|c| format!("{:>30}", value(c)))
            .collect();
        out += &format!("{label:<16}{cells}\n");
    };
    let of = |n: u32, c: &Column| share(n, c.summary.fights());
    row("tuning", &|c| c.tuning.clone());
    if columns.iter().any(|c| c.summary.stopped.is_some()) {
        row("fights run", &|c| c.summary.fights().to_string());
    }
    row("blue wins", &|c| of(c.summary.wins[0], c));
    row("red wins", &|c| of(c.summary.wins[1], c));
    row("draws", &|c| of(c.summary.draws, c));
    row("  no blows 20 s", &|c| of(c.summary.no_blows, c));
    row("  time up", &|c| of(c.summary.time_ups, c));
    row("median seconds", &|c| {
        format!("{:.1}", c.summary.median_seconds)
    });
    row("fights/second", &|c| format!("{:.0}", c.fights_per_second));
    out
}

/// `text` as a JSON string, quotes and all.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out += "\\\"",
            '\\' => out += "\\\\",
            c if c < ' ' => out += &format!("\\u{:04x}", u32::from(c)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A count out of `of`, with its rate and 95% range from 0 to 1.
fn counted(n: u32, of: u32) -> String {
    let (rate, low, high) = fight::wilson(n, of).map_or_else(
        || ("null".to_owned(), "null".to_owned(), "null".to_owned()),
        |(low, high)| {
            let rate = f64::from(n) / f64::from(of);
            (rate.to_string(), low.to_string(), high.to_string())
        },
    );
    format!(r#"{{"count":{n},"rate":{rate},"low":{low},"high":{high}}}"#)
}

fn json(name: &str, columns: &[Column], seed: u64, fights: u32, args: &Args) -> String {
    let swapped = args.swap_sides;
    let player = args
        .player_policy
        .map_or_else(|| "null".to_owned(), |p| quoted(&p.to_string()));
    let runs: Vec<String> = columns
        .iter()
        .map(|c| {
            let s = &c.summary;
            let of = s.fights();
            let stopped = match s.stopped {
                None => "null",
                Some(Stopped::Cancelled) => r#""cancelled""#,
                Some(Stopped::StepBudget) => r#""step budget""#,
            };
            format!(
                concat!(
                    r#"{{"tuning":{},"fights":{},"blue_wins":{},"red_wins":{},"draws":{},"#,
                    r#""no_blows":{},"time_ups":{},"median_seconds":{},"#,
                    r#""fights_per_second":{:.0},"stopped":{}}}"#
                ),
                quoted(&c.tuning),
                of,
                counted(s.wins[0], of),
                counted(s.wins[1], of),
                counted(s.draws, of),
                counted(s.no_blows, of),
                counted(s.time_ups, of),
                s.median_seconds,
                c.fights_per_second,
                stopped
            )
        })
        .collect();
    format!(
        r#"{{"scenario":{},"first_seed":{seed},"fights_asked":{fights},"sides_swapped":{swapped},"player_policy":{player},"runs":[{}]}}"#,
        quoted(name),
        runs.join(",")
    )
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
        let wanted = args.scenario.ok_or("no scenario")?;
        let found = ScenarioFile::find(&args.scenarios, &wanted);
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        let found = found?;
        assert_eq!(found.name, "ten-v-ten");
        assert_eq!(found.expand(1).spawns.len(), 20);
        Ok(())
    }

    #[test]
    fn fifty_wins_in_a_hundred_prints_40_to_60() {
        assert_eq!(share(50, 100), "50 (50.0%, 40 to 60)");
        assert_eq!(share(0, 0), "0");
    }

    /// Both formats carry the ranges, and a path with a quote stays valid JSON.
    #[test]
    fn json_and_text_give_each_rate_its_range() {
        let columns = [Column {
            tuning: r#"a "b" \c"#.to_owned(),
            summary: Summary {
                wins: [50, 30],
                draws: 20,
                no_blows: 15,
                time_ups: 5,
                median_seconds: 2.5,
                stopped: Some(Stopped::StepBudget),
            },
            fights_per_second: 10.0,
        }];
        let args = Args::parse_from([
            "batch",
            "--scenario",
            "duel",
            "--fights",
            "200",
            "--seed",
            "1",
            "--swap-sides",
            "--player-policy",
            "ai:0.5",
        ]);
        let out = json("duel", &columns, 1, 200, &args);
        assert!(
            out.contains(r#""sides_swapped":true,"player_policy":"ai:0.5","#),
            "{out}"
        );
        assert!(
            out.contains(r#""tuning":"a \"b\" \\c","fights":100,"#),
            "{out}"
        );
        assert!(
            out.contains(r#""blue_wins":{"count":50,"rate":0.5,"low":0.40"#),
            "{out}"
        );
        assert!(out.ends_with(r#""stopped":"step budget"}]}"#), "{out}");
        let table = text("duel", &columns, 1, 200, false);
        assert!(!table.contains("swapped"), "{table}");
        let swapped = text("duel", &columns, 1, 200, true);
        assert!(
            swapped.starts_with("duel (sides swapped): 200 fights"),
            "{swapped}"
        );
        assert!(table.contains("fights run"), "{table}");
        for range in ["40 to 60", "22 to 40", "13 to 29", "9 to 23", "2 to 11"] {
            assert!(table.contains(range), "no {range} in {table}");
        }
    }

    #[test]
    fn the_swap_and_budget_flags_reach_the_fights() -> Result<(), String> {
        let uneven = ScenarioFile::from_ron(
            "(version: 1, stalemate_draw: false, groups: [\
             (id: \"a\", side: Blue, count: 1, levels: [9], skill: (0.8, 0.8), at: (-3.0, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: (4.0, 0.0))])",
        )?;
        let tunings = [(Path::new("default"), Tuning::default())];
        let summary = |flags: &[&str]| {
            let mut line = vec!["batch", "--scenario", "x", "--fights", "8", "--seed", "1"];
            line.extend(flags);
            let columns = run(&Args::parse_from(line), &uneven, &tunings, 1, 8);
            columns.first().map(|c| c.summary).ok_or("no column")
        };
        let as_written = summary(&[])?;
        assert!(as_written.wins[0] > as_written.wins[1], "{as_written:?}");
        let swapped = summary(&["--swap-sides"])?;
        assert!(swapped.wins[1] > swapped.wins[0], "{swapped:?}");
        let short = summary(&["--step-budget", "1"])?;
        assert_eq!(short.stopped, Some(Stopped::StepBudget), "{short:?}");
        Ok(())
    }

    /// A budget can stop each player kind at a different fight.
    #[test]
    fn a_short_run_says_how_many_fights_each_player_was_measured_on() -> Result<(), String> {
        let file = ScenarioFile::from_ron(
            "(version: 1, player: Some((group: \"a\", slot: 0)), groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-3.0, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: (3.0, 0.0))])",
        )?;
        let control = Control {
            step_budget: Some(1500),
            ..Control::default()
        };
        let players = [Player::Passive, Player::Reckless];
        let (profiles, stopped) = fun::run(&file, &players, &Tuning::default(), 1, 100, &control)?;
        assert_eq!(stopped, Some(Stopped::StepBudget));
        let text = fun_text("pair", "default", &profiles, 1, 100);
        for p in &profiles {
            assert!((1..100).contains(&p.fights), "{}", p.fights);
            let line = format!("player {}, {} of 100 fights measured\n", p.player, p.fights);
            assert!(text.contains(&line), "no {line:?} in {text}");
            let json = profile_json(p);
            assert!(
                json.contains(&format!(r#""fights":{},"#, p.fights)),
                "{json}"
            );
        }
        Ok(())
    }

    /// Two that only guard, far apart: nobody strikes, so it waits, draws and
    /// changes nothing.
    #[test]
    fn a_broken_minute_fails_until_a_reason_is_written() -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("warband-alarms-{}", std::process::id()));
        let scenarios = folder.join("scenarios");
        std::fs::create_dir_all(&scenarios).map_err(|e| e.to_string())?;
        let write = |path: &Path, text: &str| std::fs::write(path, text).map_err(|e| e.to_string());
        write(
            &scenarios.join("apart.ron"),
            "(version: 1, player: Some((group: \"a\", slot: 0)), groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-8.0, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: (8.0, 0.0), stands: true)])",
        )?;
        let path = folder.join("baselines.ron");
        let run = |scenarios_listed: &str| {
            write(
                &path,
                &format!(
                    "(seed: 1, fights: 4, players: [\"passive\"], scenarios: [{scenarios_listed}])"
                ),
            )?;
            let line = [
                "batch",
                "--alarms",
                &path.display().to_string(),
                "--scenarios",
                &scenarios.display().to_string(),
                "--tuning",
                "../../content/tuning.ron",
            ];
            alarms(&Args::parse_from(line), &path)
        };
        let (text, passed) = run("(name: \"apart\")")?;
        assert!(!passed, "{text}");
        for measure in ["dead_share", "win_over_passive", "draw_share"] {
            let failed = text
                .lines()
                .any(|l| l.trim_start().starts_with(measure) && l.contains("FAILS, over the line"));
            assert!(failed, "{measure} did not fail in {text}");
        }
        let (text, passed) = run("(name: \"apart\", known: [\
             (alarm: DeadShare, players: [\"passive\"], reason: \"planted\"),\
             (alarm: WinOverPassive, players: [\"passive\"], reason: \"planted\"),\
             (alarm: DrawShare, players: [\"passive\"], reason: \"planted\")])")?;
        assert!(passed, "{text}");
        let (text, passed) = run("")?;
        assert!(!passed && text.contains("apart: FAILS"), "{text}");
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())
    }

    /// One against twenty, which no player kind wins: every kind crosses a line,
    /// and only the reasons written for two of them are there.
    #[test]
    fn a_line_crossed_by_one_player_kind_alone_fails_the_run() -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("warband-kinds-{}", std::process::id()));
        let scenarios = folder.join("scenarios");
        std::fs::create_dir_all(&scenarios).map_err(|e| e.to_string())?;
        let write = |path: &Path, text: &str| std::fs::write(path, text).map_err(|e| e.to_string());
        write(
            &scenarios.join("crowded.ron"),
            "(version: 1, player: Some((group: \"a\", slot: 0)), groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-3.0, 0.0)),\
             (id: \"b\", side: Red, count: 20, at: (3.0, 0.0), shape: Column(files: 5, spacing: 1.2))])",
        )?;
        let path = folder.join("baselines.ron");
        let run = |excused: &str| {
            let known: String = [
                "DeadShare",
                "WinOverPassive",
                "UnseenDeathShare",
                "DrawShare",
                "TopActionShare",
            ]
            .map(|alarm| format!("(alarm: {alarm}, players: [{excused}], reason: \"planted\"),"))
            .concat();
            write(
                &path,
                &format!(
                    "(seed: 1, fights: 4, players: [\"ai:0.3\", \"ai:0.5\", \"ai:0.8\"], \
                     scenarios: [(name: \"crowded\", known: [{known}])])"
                ),
            )?;
            let line = [
                "batch",
                "--alarms",
                &path.display().to_string(),
                "--scenarios",
                &scenarios.display().to_string(),
                "--tuning",
                "../../content/tuning.ron",
            ];
            alarms(&Args::parse_from(line), &path)
        };
        let (text, passed) = run("\"ai:0.5\", \"ai:0.8\"")?;
        assert!(!passed, "{text}");
        let mut under = "";
        for line in text.lines() {
            if let Some(kind) = line.strip_prefix("crowded ") {
                under = kind;
            } else if line.contains("FAILS, over") {
                assert_eq!(under, "ai:0.3", "{text}");
            }
        }
        let (text, passed) = run("\"ai:0.3\", \"ai:0.5\", \"ai:0.8\"")?;
        assert!(passed, "{text}");
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())
    }

    #[test]
    fn the_battle_text_says_what_was_left_out() -> Result<(), String> {
        let file = ScenarioFile::from_ron(
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 2, at: (-3.0, 0.0)),\
             (id: \"b\", side: Red, count: 2, at: (3.0, 0.0))])",
        )?;
        let few = battle::run(&file, &Tuning::default(), 1, 4, &Control::default());
        let text = battle_text("pairs", "default", &few);
        for part in [
            "draws are left out",
            "if it took down every enemy",
            "needs 30 fights",
            "needs 100 fights",
            "odd: nothing in what was judged",
        ] {
            assert!(text.contains(part), "no {part:?} in {text}");
        }
        let none = battle::run(
            &file,
            &Tuning::default(),
            1,
            4,
            &Control {
                step_budget: Some(1),
                ..Control::default()
            },
        );
        let text = battle_text("pairs", "default", &none);
        assert!(!text.contains("-0.0"), "{text}");
        Ok(())
    }
}
