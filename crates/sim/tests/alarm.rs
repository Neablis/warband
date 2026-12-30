//! The alarms on planted measures: each line, and the reason that excuses it.

use sim::alarm::{ALARMS, Alarm, Baseline, Verdict};
use sim::fun::{Measure, Raw};

fn measure(low: f64, high: f64) -> Option<Measure> {
    Some(Measure {
        value: f64::midpoint(low, high),
        low,
        high,
    })
}

/// Measures that cross no line, with `planted` in place of the one `alarm` reads.
fn raw(alarm: Alarm, planted: Option<Measure>) -> Raw {
    let mut raw = Raw {
        dead_share: measure(0.01, 0.02),
        win_over_passive: measure(0.2, 0.3),
        unseen_death_share: measure(0.0, 0.1),
        draw_share: measure(0.0, 0.01),
        top_action_share: measure(0.5, 0.6),
        ..Raw::default()
    };
    match alarm {
        Alarm::DeadShare => raw.dead_share = planted,
        Alarm::WinOverPassive => raw.win_over_passive = planted,
        Alarm::UnseenDeathShare => raw.unseen_death_share = planted,
        Alarm::DrawShare => raw.draw_share = planted,
        Alarm::TopActionShare => raw.top_action_share = planted,
    }
    raw
}

/// The verdicts of every alarm on `raw`, to show that only the planted one spoke.
fn verdicts(raw: &Raw) -> Vec<(Alarm, Verdict)> {
    ALARMS
        .into_iter()
        .map(|a| (a, a.judge(raw)))
        .filter(|&(_, v)| v != Verdict::Clear)
        .collect()
}

/// A line that fights must stay at or under: past it, astride it, and on it.
fn assert_line(alarm: Alarm, line: f64) {
    let crossed = raw(alarm, measure(line + 0.01, line + 0.02));
    assert_eq!(verdicts(&crossed), [(alarm, Verdict::Crossed)]);
    let astride = raw(alarm, measure(line - 0.01, line + 0.01));
    assert_eq!(verdicts(&astride), [(alarm, Verdict::CannotTell)]);
    let on = raw(alarm, measure(line, line));
    assert_eq!(verdicts(&on), []);
}

#[test]
fn waiting_over_40_percent_alarms() {
    assert_line(Alarm::DeadShare, 0.40);
}

#[test]
fn unseen_deaths_in_the_majority_alarm() {
    assert_line(Alarm::UnseenDeathShare, 0.50);
}

#[test]
fn draws_over_5_percent_alarm() {
    assert_line(Alarm::DrawShare, 0.05);
}

#[test]
fn one_action_over_70_percent_alarms() {
    assert_line(Alarm::TopActionShare, 0.70);
}

/// Standing still doing as well as acting, or better.
#[test]
fn acting_that_cannot_be_shown_to_beat_standing_still_alarms() {
    let alarm = Alarm::WinOverPassive;
    for planted in [
        measure(0.0, 0.0),
        measure(0.0, 0.01),
        measure(-0.1, 0.1),
        measure(-0.3, -0.2),
    ] {
        let found = verdicts(&raw(alarm, planted));
        assert_eq!(found, [(alarm, Verdict::Crossed)], "{planted:?}");
    }
    assert_eq!(verdicts(&raw(alarm, measure(0.01, 0.2))), []);
}

#[test]
fn nothing_to_measure_is_said_and_does_not_fail() {
    let raw = raw(Alarm::UnseenDeathShare, None);
    assert_eq!(
        verdicts(&raw),
        [(Alarm::UnseenDeathShare, Verdict::NoMeasure)]
    );
}

fn baseline(known: &str) -> Result<Baseline, String> {
    Baseline::from_ron(&format!(
        "(seed: 1, fights: 400, players: [\"ai:0.3\", \"ai:0.5\"], \
         scenarios: [(name: \"x\", known: [{known}])])"
    ))
}

#[test]
fn a_written_reason_excuses_its_own_line_and_player_kind_only() -> Result<(), String> {
    let baseline = baseline("(alarm: DrawShare, players: [\"ai:0.5\"], reason: \"why\")")?;
    let listed = baseline.scenarios.first().ok_or("none listed")?;
    let mut both = raw(Alarm::DrawShare, measure(0.2, 0.3));
    both.dead_share = measure(0.5, 0.6);
    let failing = |player| -> Vec<Alarm> {
        listed
            .findings(player, &both)
            .iter()
            .filter(|f| f.fails())
            .map(|f| f.alarm)
            .collect()
    };
    assert_eq!(failing("ai:0.5"), [Alarm::DeadShare]);
    assert_eq!(failing("ai:0.3"), [Alarm::DeadShare, Alarm::DrawShare]);
    Ok(())
}

#[test]
fn a_measure_astride_its_line_does_not_fail() -> Result<(), String> {
    let baseline = baseline("")?;
    let listed = baseline.scenarios.first().ok_or("none listed")?;
    let astride = raw(Alarm::DrawShare, measure(0.04, 0.06));
    let findings = listed.findings("ai:0.5", &astride);
    assert!(findings.iter().all(|f| !f.fails()), "{findings:?}");
    Ok(())
}

#[test]
fn a_baseline_with_an_empty_reason_or_a_bad_player_is_refused() {
    let refused = |known: &str| baseline(known).map(|_| ());
    let empty = refused("(alarm: DrawShare, players: [\"ai:0.5\"], reason: \" \")");
    assert_eq!(empty, Err("baselines: x has an empty reason".to_owned()));
    let unread = refused("(alarm: DrawShare, players: [\"ai:0.8\"], reason: \"why\")");
    assert_eq!(
        unread,
        Err("baselines: x has a reason for ai:0.8, which is not read".to_owned())
    );
    let nobody = refused("(alarm: DrawShare, players: [], reason: \"why\")");
    assert_eq!(
        nobody,
        Err("baselines: x has a reason for no player".to_owned())
    );
    let read = |players: &str, fights: u32| {
        Baseline::from_ron(&format!(
            "(seed: 1, fights: {fights}, players: [{players}], scenarios: [])"
        ))
    };
    assert!(read("\"me\"", 4).is_err_and(|e| e.contains("players")));
    assert!(read("", 4).is_err_and(|e| e.contains("players is empty")));
    assert!(read("\"ai:0.5\"", 0).is_err_and(|e| e.contains("fights is 0")));
}

/// A new scenario file is measured, or says why it is not.
#[test]
fn every_scenario_file_is_listed_or_left_out() -> Result<(), String> {
    let text = include_str!("../../../content/fun-baselines.ron");
    let baseline = Baseline::from_ron(text)?;
    assert_eq!((baseline.fights, baseline.seed), (400, 1));
    assert_eq!(baseline.players, ["ai:0.3", "ai:0.5", "ai:0.8"]);
    let folder = std::fs::read_dir("../../content/scenarios").map_err(|e| e.to_string())?;
    let mut names = Vec::new();
    for entry in folder {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_stem().and_then(|n| n.to_str());
        names.push(name.ok_or("a file with no name")?.to_owned());
    }
    assert_eq!(baseline.uncovered(&names), Vec::<&str>::new());
    Ok(())
}
