//! Printing a long-perf run. Same ownership as `long_perf`.

use super::*;
use crate::format_json::quoted;

pub(super) fn trend_text(label: &str, trend: Option<Trend>, unit: &str) -> String {
    match trend {
        Some(t) => {
            let (low, high) = t.regression.slope_ci95();
            format!(
                "{label}: slope {:+.4} {unit}/min (95% CI {:+.4} to {:+.4}, \
                 R2 {:.2}, {} buckets), first third {:.3}, last third {:.3}, \
                 ratio {:.2}x, monotonic share {:.2}\n",
                t.regression.slope,
                low,
                high,
                t.regression.r2,
                t.regression.points,
                t.first_third,
                t.last_third,
                t.ratio,
                t.monotonic_share
            )
        }
        None => format!("{label}: not enough buckets\n"),
    }
}

pub(super) fn text(
    file: &ScenarioFile,
    seed: u64,
    minutes: u32,
    run: &Run,
    verdict: Verdict,
    reasons: &[String],
    analysis: &Analysis,
) -> String {
    let mut out = format!(
        "long-perf: {} seed {seed}, {minutes} min asked, {} fighters, \
         stalemate draw off\n",
        file.name, run.fighters
    );
    out += &format!(
        "primary battle (wave 0, scenario as-is): {:.0}s{}\n",
        run.primary_seconds,
        if run.waves > 1 {
            format!(
                ", ended early; {} waves ran to fill the clock \
                 (buildup resets each wave; verdict reads wave 0 only)",
                run.waves
            )
        } else {
            ", ran the full time".to_owned()
        }
    );
    out += "wave start_s wave_s steps mean_ms p99_ms worst_ms ms/100stand \
            standing down proj field_arrows overlay events_cum\n";
    for b in &run.buckets {
        out += &format!(
            "{:>4} {:>7.0} {:>6.0} {:>5} {:>7.3} {:>6.3} {:>8.3} {:>11} \
             {:>8} {:>4} {:>4} {:>12} {:>7} {:>10}\n",
            b.wave,
            b.start_s,
            b.wave_start_s,
            b.steps,
            b.mean_ms,
            b.p99_ms,
            b.worst_ms,
            b.ms_per_100_standing()
                .map_or_else(|| "-".to_owned(), |v| format!("{v:.3}")),
            b.standing_end,
            b.down_end,
            b.projectiles_end,
            b.field_arrows_end,
            b.overlay_end
                .map_or_else(|| "-".to_owned(), |v| v.to_string()),
            b.events_cumulative
        );
    }
    out += &format!(
        "trend over {} wave-0 buckets{}:\n",
        analysis.buckets_used,
        if analysis.warmup_dropped {
            " (first bucket dropped as warmup)"
        } else {
            ""
        }
    );
    out += &trend_text("  raw step cost", analysis.raw, "ms");
    out += &trend_text("  per 100 standing", analysis.per_100_standing, "ms/100");
    let shown = |v: Option<f64>| v.map_or_else(|| "n/a".to_owned(), |v| format!("{v:.3}"));
    out += &format!(
        "short vs long: first 60s {} ms ({} per 100 standing), minute 5+ {} ms \
         ({} per 100), ratio {} raw, {} per 100\n",
        shown(analysis.short_ms),
        shown(analysis.short_per_100),
        shown(analysis.long_ms),
        shown(analysis.long_per_100),
        shown(ratio(analysis.long_ms, analysis.short_ms)),
        shown(ratio(analysis.long_per_100, analysis.short_per_100)),
    );
    out += &format!("{}\n", verdict.spellings().0);
    for reason in reasons {
        out += &format!("reason: {reason}\n");
    }
    out += "note: wall-clock timing on this machine; run alone, in --release, \
            before believing small slopes.\n";
    out
}

pub(super) fn num(value: f64) -> String {
    if value.is_finite() {
        format!("{value:.6}")
    } else {
        "null".to_owned()
    }
}

pub(super) fn opt_num(value: Option<f64>) -> String {
    value.map_or_else(|| "null".to_owned(), num)
}

pub(super) fn trend_json(trend: Option<Trend>) -> String {
    match trend {
        Some(t) => {
            let (low, high) = t.regression.slope_ci95();
            format!(
                r#"{{"slope_per_minute":{},"slope_ci95_low":{},"slope_ci95_high":{},"r2":{},"buckets":{},"first_third":{},"last_third":{},"ratio":{},"monotonic_share":{}}}"#,
                num(t.regression.slope),
                num(low),
                num(high),
                num(t.regression.r2),
                t.regression.points,
                num(t.first_third),
                num(t.last_third),
                num(t.ratio),
                num(t.monotonic_share)
            )
        }
        None => "null".to_owned(),
    }
}

pub(super) fn bucket_json(b: &Bucket) -> String {
    format!(
        r#"{{"wave":{},"start_s":{},"wave_start_s":{},"steps":{},"mean_ms":{},"p99_ms":{},"worst_ms":{},"ms_per_100_standing":{},"mean_standing":{},"standing":{},"down":{},"projectiles":{},"field_arrows":{},"overlay_tiles":{},"events_cumulative":{}}}"#,
        b.wave,
        num(b.start_s),
        num(b.wave_start_s),
        b.steps,
        num(b.mean_ms),
        num(b.p99_ms),
        num(b.worst_ms),
        opt_num(b.ms_per_100_standing()),
        num(b.mean_standing),
        b.standing_end,
        b.down_end,
        b.projectiles_end,
        b.field_arrows_end,
        b.overlay_end
            .map_or_else(|| "null".to_owned(), |v| v.to_string()),
        b.events_cumulative
    )
}

pub(super) fn json(
    file: &ScenarioFile,
    seed: u64,
    minutes: u32,
    run: &Run,
    verdict: Verdict,
    reasons: &[String],
    analysis: &Analysis,
) -> String {
    let buckets: Vec<String> = run.buckets.iter().map(bucket_json).collect();
    let reasons: Vec<String> = reasons.iter().map(|r| quoted(r)).collect();
    format!(
        r#"{{"scenario":{},"seed":{seed},"minutes_asked":{minutes},"fighters":{},"primary_seconds":{},"ended_early":{},"waves":{},"buckets":[{}],"trend":{{"buckets_used":{},"warmup_dropped":{},"raw":{},"per_100_standing":{}}},"short_vs_long":{{"first_60s_ms":{},"minute_5_plus_ms":{},"ratio":{},"first_60s_per_100":{},"minute_5_plus_per_100":{},"ratio_per_100":{}}},"verdict":"{}","reasons":[{}]}}"#,
        quoted(&file.name),
        run.fighters,
        num(run.primary_seconds),
        run.waves > 1,
        run.waves,
        buckets.join(","),
        analysis.buckets_used,
        analysis.warmup_dropped,
        trend_json(analysis.raw),
        trend_json(analysis.per_100_standing),
        opt_num(analysis.short_ms),
        opt_num(analysis.long_ms),
        opt_num(ratio(analysis.long_ms, analysis.short_ms)),
        opt_num(analysis.short_per_100),
        opt_num(analysis.long_per_100),
        opt_num(ratio(analysis.long_per_100, analysis.short_per_100)),
        verdict.spellings().1,
        reasons.join(",")
    )
}
