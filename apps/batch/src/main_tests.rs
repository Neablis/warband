use clap::Parser;
use sim::battle;
use sim::fight::Control;
use sim::fun;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;

use super::format_json::profile_json;
use super::format_text::{battle_text, fun_text, share};
use super::runner::Spread;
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
