//! The text a person reads: battle reports, fun measures, and the summary
//! table. JSON lives in `format_json`.

use sim::battle::{Odd, Party, Report};
use sim::fight::{self, Draw};
use sim::fighter::FighterId;
use sim::fun::{Measure, Profile, Raw};
use sim::policy::Player;

use crate::Column;

/// A raw number to `places` decimals, or a dash for none.
fn number(value: Option<f64>, places: usize) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format!("{v:.places$}"))
}

fn rate(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format!("{:.0}%", 100.0 * v))
}

/// How a measure is written in text.
#[derive(Clone, Copy)]
pub(crate) enum Unit {
    Share,
    Number(usize),
}

/// Each ranged measure under the name it has in both formats.
pub(crate) fn measures(r: &Raw) -> [(&'static str, Unit, Option<Measure>); 24] {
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
        (
            "consequential_a_minute",
            Number(1),
            r.consequential_a_minute,
        ),
        ("turret_share", Share, r.turret_share),
        (
            "verb_switches_a_minute",
            Number(1),
            r.verb_switches_a_minute,
        ),
        ("ally_spread_metres", Number(1), r.ally_spread_metres),
        ("focus_share", Share, r.focus_share),
    ]
}

pub(crate) fn counts(r: &Raw) -> [(&'static str, u32); 7] {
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

pub(crate) fn measure_text(unit: Unit, measure: Option<Measure>) -> String {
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

pub(crate) fn fun_text(
    name: &str,
    tuning: &str,
    profiles: &[Profile],
    seed: u64,
    fights: u32,
) -> String {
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
pub(crate) fn name_of(report: &Report, fighter: FighterId) -> String {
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

pub(crate) fn what(odd: Odd, fights: u32) -> String {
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

pub(crate) fn battle_text(name: &str, tuning: &str, r: &Report) -> String {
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
        out += &format!(
            "  not judged: {}
",
            unjudged.said(|p| name_of(r, p))
        );
    }
    out
}

/// `n` of `of`, its share, and the 95% range of the true rate, in per cent.
pub(crate) fn share(n: u32, of: u32) -> String {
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
/// Said after a scenario's name, so that swapped results are not read as others.
pub(crate) fn swap_note(swapped: bool) -> &'static str {
    if swapped { " (sides swapped)" } else { "" }
}

/// One column of results for each tuning.
pub(crate) fn text(
    name: &str,
    columns: &[Column],
    seed: u64,
    fights: u32,
    swapped: bool,
) -> String {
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
