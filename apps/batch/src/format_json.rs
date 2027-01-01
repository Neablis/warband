//! The JSON a script reads: the same reports as `format_text`, as data.

use sim::battle::{Anomaly, Odd, Party, Report, Unjudged, Why};
use sim::fight::{self, Stopped};
use sim::fun::Profile;

use crate::format_text::{counts, measures};
use crate::{Args, Column};

pub(crate) fn profile_json(p: &Profile) -> String {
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
    let like = unjudged
        .like
        .map_or_else(String::new, |place| format!(r#","like":{}"#, place.0));
    format!(
        r#"{{"check":{},{why}{like}}}"#,
        quoted(&format!("{:?}", unjudged.check))
    )
}

pub(crate) fn battle_json(tuning: &str, r: &Report) -> String {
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

/// `text` as a JSON string, quotes and all.
pub(crate) fn quoted(text: &str) -> String {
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

pub(crate) fn json(name: &str, columns: &[Column], seed: u64, fights: u32, args: &Args) -> String {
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

/// The M6 gate table as data: same rows as `gate_text`.
pub(crate) fn gate_json(
    name: &str,
    rows: &[(
        sim::fun::gate::Arm,
        sim::fun::gate::Seat,
        sim::fun::gate::ArmResult,
    )],
    seed: u64,
    fights: u32,
) -> String {
    use sim::fun::gate::{per_minute, phase_agency};
    let num = |v: Option<f64>| v.map_or_else(|| "null".to_owned(), |v| format!("{v:.6}"));
    let rows: Vec<String> = rows
        .iter()
        .map(|(arm, seat, r)| {
            let f = &r.facts;
            format!(
                r#"{{"arm":{},"seat":{},"win_rate":{:.6},"win_low":{:.6},"win_high":{:.6},"blue_dead_share":{:.6},"exchange":{:.6},"median_seconds":{:.3},"contact_agency_a_minute":{},"approach_agency_a_minute":{},"command_actions_a_minute":{},"overrides_a_minute":{},"adoptions_a_minute":{},"executed_order_changes":{:.6},"order_latency_ticks":{:.3}}}"#,
                quoted(arm.name()),
                quoted(seat.name()),
                r.win_rate,
                r.win_low,
                r.win_high,
                r.blue_dead_share,
                r.exchange,
                r.median_seconds,
                num(phase_agency(f, 1)),
                num(phase_agency(f, 0)),
                num(per_minute(f.command_actions, f)),
                num(per_minute(f.overrides, f)),
                num(per_minute(f.adoptions, f)),
                r.executed_order_changes,
                r.order_latency_ticks,
            )
        })
        .collect();
    format!(
        r#"{{"scenario":{},"first_seed":{seed},"fights":{fights},"gate":[{}]}}"#,
        quoted(name),
        rows.join(",")
    )
}
