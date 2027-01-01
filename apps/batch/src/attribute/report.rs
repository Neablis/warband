//! Judging and printing an attribution run. Same ownership as `attribute`.

use super::*;

pub(super) fn stat(stats: &[ArmStat], arm: Arm) -> Option<&ArmStat> {
    stats.iter().find(|s| s.arm == arm)
}

pub(super) fn pct(share: f64) -> String {
    format!("{:.1}%", share * 100.0)
}

pub(super) fn points(share: f64) -> String {
    format!("{:+.1}", share * 100.0)
}

pub(super) fn delta_text(stat: &ArmStat) -> String {
    format!(
        "{} pts (95% CI [{}, {}])",
        points(stat.delta),
        points(stat.ci_low),
        points(stat.ci_high)
    )
}

/// The verdict and the plain lines behind it. Precedence: an
/// in-band baseline is no signal; otherwise the largest qualifying
/// single-factor ablation names the factor, except that a matchup
/// verdict becomes tune-troop when the focus swap explains the
/// result or all-neutral stays off-band; with no qualifying factor,
/// a qualifying focus swap or an off-band all-neutral is
/// tune-troop, and anything else is inconclusive.
pub(super) fn judge(stats: &[ArmStat], focus: TroopKind) -> (Verdict, Vec<String>) {
    let Some(baseline) = stat(stats, Arm::Baseline) else {
        return (
            Verdict::Inconclusive,
            vec!["no baseline arm ran, so nothing can be attributed".to_owned()],
        );
    };
    let base = baseline.score;
    let in_band = (BAND.0..=BAND.1).contains(&base);
    let mut why = vec![format!(
        "baseline blue score is {} (win 1, draw 0.5), {} the 40-60% no-signal band",
        pct(base),
        if in_band { "inside" } else { "outside" }
    )];
    if (1..50).contains(&baseline.fights()) {
        why.push(format!(
            "only {} fights an arm: the intervals are wide, so treat the verdict as \
             provisional and rerun with more fights before tuning",
            baseline.fights()
        ));
    }
    if baseline.draws * 5 > baseline.fights() * 4 {
        why.push(format!(
            "{} of {} baseline fights drew: a score near 50% built from draws is              not balance, it is no result, so nothing can be attributed until              the scenario produces decisions",
            baseline.draws,
            baseline.fights()
        ));
        why.push(method_line());
        return (Verdict::Inconclusive, why);
    }
    if in_band {
        why.push(
            "no tuning signal: do not tune a troop or the scenario on this sample; \
             the ablations are shown for reference"
                .to_owned(),
        );
        why.push(sides_line(stats, base));
        why.push(method_line());
        return (Verdict::NoSignal, why);
    }

    let largest = Arm::FACTORS
        .iter()
        .filter_map(|&arm| stat(stats, arm))
        .filter(|s| s.qualifies(base))
        .fold(None::<&ArmStat>, |best, s| match best {
            Some(best) if best.delta.abs() >= s.delta.abs() => Some(best),
            _ => Some(s),
        });
    match largest {
        Some(s) => why.push(format!(
            "largest qualifying single-factor ablation: {} scores {} ({}), {:.1} pts of \
             paired movement toward 50%{}",
            s.arm.name(),
            pct(s.score),
            delta_text(s),
            s.delta.abs() * 100.0,
            if (base - 0.5) * (s.score - 0.5) < 0.0 {
                " (overshooting past 50%)"
            } else {
                ""
            }
        )),
        None => why.push(
            "no single-factor ablation moved the score at least 10 pts toward 50% \
             with a paired 95% CI excluding 0"
                .to_owned(),
        ),
    }

    let all_neutral = stat(stats, Arm::AllNeutral);
    let all_neutral_off = all_neutral.is_some_and(|s| !(BAND.0..=BAND.1).contains(&s.score));
    if let Some(s) = all_neutral {
        why.push(format!(
            "all-neutral (skill, terrain, setup and matchup all neutralized) scores {} ({}): {}",
            pct(s.score),
            delta_text(s),
            if all_neutral_off {
                "still off-band, so something in the remaining composition \
                 (class numbers, counts, levels, positions) carries the result"
            } else {
                "in band, so the four neutralized factors between them explain the result"
            }
        ));
    }

    let focus_stat = stat(stats, Arm::FocusTroopSwap);
    let focus_explains = focus_stat.is_some_and(|s| s.qualifies(base));
    if let Some(s) = focus_stat {
        why.push(format!(
            "focus-troop-swap (blue {} replaced by {}) scores {} ({}): it {} explain the result",
            focus.name(),
            replacement_for(focus).name(),
            pct(s.score),
            delta_text(s),
            if focus_explains { "does" } else { "does not" }
        ));
    }
    why.push(sides_line(stats, base));

    let (verdict, advice) = decide(largest, focus_explains, all_neutral_off, focus);
    why.push(advice);
    why.push(method_line());
    (verdict, why)
}

pub(super) fn decide(
    largest: Option<&ArmStat>,
    focus_explains: bool,
    all_neutral_off: bool,
    focus: TroopKind,
) -> (Verdict, String) {
    match largest.map(|s| s.arm) {
        Some(Arm::SkillEqualized) => (
            Verdict::Skill,
            "tune skill/AI assignment, not the troop: equalizing ai_skill is what \
             moves the score"
                .to_owned(),
        ),
        Some(Arm::TerrainFlat) => (
            Verdict::TuneScenario,
            "tune the scenario's terrain, not the troop: flattening the battlefield \
             is what moves the score"
                .to_owned(),
        ),
        Some(Arm::SetupNeutral) => (
            Verdict::TuneScenario,
            "tune the scenario setup (objective and starting orders), not the troop: \
             neutralizing them is what moves the score"
                .to_owned(),
        ),
        Some(Arm::MatchupMirror) if focus_explains => (
            Verdict::TuneTroop,
            format!(
                "tune the {} troop (or its counters): the matchup carries the result \
                 and swapping blue's {} alone moves it",
                focus.name(),
                focus.name()
            ),
        ),
        Some(Arm::MatchupMirror) if all_neutral_off => (
            Verdict::TuneTroop,
            "tune troop/composition: mirroring the matchup moves the score, but even \
             all-neutral stays off-band, so the composition itself is intrinsic"
                .to_owned(),
        ),
        Some(Arm::MatchupMirror) => (
            Verdict::TuneMatchup,
            "this is a matchup/counter effect: mirroring red's classes to blue's fixes \
             it, so change the composition or counter availability before troop numbers"
                .to_owned(),
        ),
        _ if focus_explains => (
            Verdict::TuneTroop,
            format!(
                "tune the {} troop (or its counters): swapping blue's {} alone moves \
                 the score toward 50%",
                focus.name(),
                focus.name()
            ),
        ),
        _ if all_neutral_off => (
            Verdict::TuneTroop,
            "tune troop/composition: with skill, terrain, setup and matchup all \
             neutralized the score stays off-band, so class numbers, counts, levels \
             or positions carry it"
                .to_owned(),
        ),
        _ => (
            Verdict::Inconclusive,
            "inconclusive: all-neutral reaches the band but no single factor qualifies \
             on its own, so the effect is combined or under the 10-pt threshold; run \
             more fights before tuning anything"
                .to_owned(),
        ),
    }
}

/// Sides swapped reads colour/end advantage: if the result travels
/// with the army, blue's swapped score lands near the complement of
/// the baseline; if it stays with the colour or the end, it lands
/// near the baseline itself.
pub(super) fn sides_line(stats: &[ArmStat], base: f64) -> String {
    let Some(swapped) = stat(stats, Arm::SidesSwapped) else {
        return "sides-swapped did not run".to_owned();
    };
    let complement = 1.0 - base;
    let reading = if (swapped.score - complement).abs() <= (swapped.score - base).abs() {
        "the result travels with the army, not the colour or the end"
    } else {
        "the result stays with the colour or the end, not the army: suspect \
         spawn order, facing or end advantage before any tuning"
    };
    format!(
        "sides-swapped scores {} ({}); an army-carried result would score near {}, \
         a colour/end-carried one near {}: {reading}",
        pct(swapped.score),
        delta_text(swapped),
        pct(complement),
        pct(base)
    )
}

pub(super) fn method_line() -> String {
    "paired seeds: every arm expands the same seed, then changes only its named \
     factor; counts, levels, positions and skills stay unless that factor changes \
     them. Mirror and focus change troop kind only (arrows, skills, abilities and \
     modifiers retained); a player slot, if any, is AI-driven in every arm"
        .to_owned()
}

pub(super) fn text(
    file: &ScenarioFile,
    seed: u64,
    fights: u32,
    focus: TroopKind,
    stats: &[ArmStat],
    verdict: Verdict,
    why: &[String],
) -> String {
    let mut out = format!(
        "attribution: {} — {} arms x {fights} fights from seed {seed}, paired seeds, \
         blue score win=1 draw=0.5\nfocus troop: {} (blue's most common class), \
         swapped for {} in focus-troop-swap\n\n",
        file.name,
        Arm::ALL.len(),
        focus.name(),
        replacement_for(focus).name()
    );
    out += "arm                 blue win%  score%  delta pts [95% CI]        draws  median\n";
    for s in stats {
        out += &format!(
            "{:<18} {:>8.1}% {:>7.1}% {:>7} [{:>6}, {:>6}] {:>6} {:>6.1}s\n",
            s.arm.name(),
            s.blue_win_rate() * 100.0,
            s.score * 100.0,
            points(s.delta),
            points(s.ci_low),
            points(s.ci_high),
            s.draws,
            s.median_seconds
        );
    }
    out += &format!("\nVERDICT: {}\nwhy:\n", verdict.token());
    for line in why {
        out += &format!("- {line}\n");
    }
    out
}

pub(super) fn json(
    file: &ScenarioFile,
    seed: u64,
    fights: u32,
    focus: TroopKind,
    stats: &[ArmStat],
    verdict: Verdict,
    why: &[String],
) -> String {
    let arms: Vec<String> = stats
        .iter()
        .map(|s| {
            format!(
                "{{\"arm\":{},\"blue_wins\":{},\"red_wins\":{},\"draws\":{},\
                 \"blue_win_rate\":{:.4},\"score\":{:.4},\"delta_points\":{:.2},\
                 \"delta_ci95_points\":[{:.2},{:.2}],\"median_seconds\":{:.2}}}",
                quoted(s.arm.name()),
                s.blue_wins,
                s.red_wins,
                s.draws,
                s.blue_win_rate(),
                s.score,
                s.delta * 100.0,
                s.ci_low * 100.0,
                s.ci_high * 100.0,
                s.median_seconds
            )
        })
        .collect();
    let why: Vec<String> = why.iter().map(|line| quoted(line)).collect();
    format!(
        "{{\"scenario\":{},\"first_seed\":{seed},\"fights_per_arm\":{fights},\
         \"focus_troop\":{},\"focus_replacement\":{},\"band\":[{},{}],\
         \"threshold_points\":{},\"arms\":[{}],\"verdict\":{},\"why\":[{}]}}\n",
        quoted(&file.name),
        quoted(focus.name()),
        quoted(replacement_for(focus).name()),
        BAND.0,
        BAND.1,
        THRESHOLD * 100.0,
        arms.join(","),
        quoted(verdict.token()),
        why.join(",")
    )
}
