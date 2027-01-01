//! The readable account of a fight: every attack and click of the person's,
//! every blow to or from them, and how it ended.

use std::fmt::Write as _;

use sim::casualties::{Decision, GivenOrder};
use sim::combat::{Caught, Event};
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};

use super::replay::{
    Change, Step, counted, folded, held, held_steps, nothing_because, owner, replay, seconds,
    source,
};
use super::{Button, Device, Line, Why, muster};

/// The readable account: every attack and click of the person's, every blow to
/// or from them, and how it ended.
pub(super) fn account(lines: &[Line]) -> Result<String, String> {
    let replayed = replay(lines)?;
    let Some(Line::Start {
        scenario,
        seed,
        tuning,
        ..
    }) = lines.first()
    else {
        return Err("does not begin with a fight".to_owned());
    };
    let collected = collect(lines, &replayed, tuning);
    let (mut told, quicks, heavies, fell) = tell(&collected, &replayed);
    let (steps, changes, end) = (&collected.steps, &collected.changes, collected.end);
    told.extend(muster::orders(&collected.orders, &replayed.world));
    told.sort_by_key(|(step, _)| *step);

    let mut out = String::new();
    let replay_says = if replayed.same {
        "replays exactly"
    } else {
        "DOES NOT replay on this build (was it built from other code?)"
    };
    let last = steps.last().map_or(0, |s| s.step + 1);
    let quick = steps.first().map_or(tuning.quick.windup, |s| s.windup);
    // Writing into a `String` cannot fail.
    writeln!(
        out,
        "{scenario}, seed {seed}: {last} steps ({}), {replay_says}, state {:016x}\n\
         The secondary button (right click, right bumper) asks for a heavy: the input holds the \
         attack through the quick wind-up tell ({quick} steps) for it, and there must be \
         stamina for it. The primary button is always a quick, however long it is held.\n\
         Steps are the fight's own, 60 to a second at full speed. The ms are real time.\n\
         Attacks: {quicks} quick, {heavies} heavy.\n",
        seconds(last),
        replayed.world.state_hash(),
    )
    .map_err(|why| why.to_string())?;
    if changes.iter().any(|c| c.device == Device::Pad) {
        writeln!(
            out,
            "On the controller, the left bumper is the primary verb (quick, flat shot) and the right \
             bumper the secondary (heavy, arcing shot); the left trigger guards. A primary press \
             after the secondary does not take its heavy back.\n"
        )
        .map_err(|why| why.to_string())?;
    }
    for (step, said) in told {
        writeln!(out, "{:>8}  step {step:<6} {said}", seconds(step))
            .map_err(|why| why.to_string())?;
    }
    let world = &replayed.world;
    let yours = steps
        .last()
        .and_then(|s| s.possessed)
        .and_then(|you| world.fighters.iter().find(|f| f.id == you));
    let ended = ended(end, yours, world.winner(), world.decided_by(), fell);
    writeln!(out, "\nEnded: {ended}").map_err(|why| why.to_string())?;
    let written = lines.iter().rev().find_map(|line| match line {
        Line::End { soldiers, .. } if !soldiers.is_empty() => Some(soldiers.clone()),
        _ => None,
    });
    // As written at the time, whether or not this build still replays it.
    let soldiers = written.unwrap_or_else(|| world.soldier_records());
    let soldiers = muster::soldiers(&soldiers).map_err(|why| why.to_string())?;
    out.push_str(&soldiers);
    Ok(out)
}

/// What a log's lines come to, gathered for telling.
struct Collected<'a> {
    steps: Vec<Step<'a>>,
    changes: Vec<Change>,
    end: Option<Why>,
    tuned: Vec<(u32, u16)>,
    lost: Vec<u32>,
    orders: Vec<(u32, GivenOrder)>,
}

fn collect<'a>(
    lines: &'a [Line],
    replayed: &super::replay::Replayed,
    tuning: &sim::tuning::Tuning,
) -> Collected<'a> {
    let mut windup = tuning.quick.windup;
    let mut memory = tuning.press_memory_steps;
    let (mut steps, mut changes, mut end) = (Vec::new(), Vec::new(), None);
    let (mut tuned, mut lost, mut orders) = (Vec::new(), Vec::new(), Vec::new());
    for line in lines {
        match line {
            Line::Start { .. } => {}
            Line::Order { step, given } => orders.push((*step, *given)),
            Line::PadLost { step, .. } => lost.push(*step),
            Line::Tune { step, tuning } => {
                windup = tuning.quick.windup;
                memory = tuning.press_memory_steps;
                tuned.push((*step, windup));
            }
            Line::Step {
                step,
                possessed,
                command,
                events,
            } => steps.push(Step {
                step: *step,
                possessed: *possessed,
                command: *command,
                events,
                windup,
                memory,
                pinned: replayed.pinned.get(steps.len()) == Some(&true),
            }),
            Line::Button {
                ms,
                step,
                button,
                device,
                down,
                over_panel,
            } => changes.push(Change {
                ms: *ms,
                step: *step,
                button: *button,
                device: *device,
                down: *down,
                over_panel: *over_panel,
            }),
            Line::End { why, .. } => end = Some(*why),
        }
    }

    Collected {
        steps,
        changes,
        end,
        tuned,
        lost,
        orders,
    }
}

/// Every entry the account tells, with the attack counts and the side of
/// the latest body of yours that fell.
fn tell(
    collected: &Collected<'_>,
    replayed: &super::replay::Replayed,
) -> (Vec<(u32, String)>, u32, u32, Option<Side>) {
    let (steps, changes, tuned, lost) = (
        &collected.steps,
        &collected.changes,
        &collected.tuned,
        &collected.lost,
    );
    // Each entry is a step and what to say about it, sorted into order at the end.
    let mut told: Vec<(u32, String)> = tuned
        .iter()
        .copied()
        .map(|(step, windup)| {
            let said = format!("the tuning was changed (quick wind-up: {windup} steps)");
            (step, said)
        })
        .collect();
    for step in lost.iter().copied() {
        let said = "the controller disconnected: the fight was held until the next press";
        told.push((step, said.to_owned()));
    }
    told.extend(folded(steps, changes));
    let mut answered = vec![false; steps.len()];
    let (mut quicks, mut heavies) = (0, 0);
    // The side of the latest body of yours that fell.
    let mut fell = None;
    let mut controlled = None;
    for (at, step) in steps.iter().enumerate() {
        if step.possessed != controlled {
            controlled = step.possessed;
            let whose = controlled.map_or("no one: watching".to_owned(), |id| format!("#{}", id.0));
            told.push((step.step, format!("you control {whose}")));
        }
        let Some(you) = step.possessed else {
            continue;
        };
        for event in step.events {
            if let Event::WindUpStarted {
                who,
                kind: AttackKind::Quick,
            } = *event
                && who == you
            {
                let press = (0..=at).rev().find(|&i| {
                    steps
                        .get(i)
                        .is_some_and(|s| s.possessed == Some(you) && s.command.attack_pressed)
                });
                // A trigger's pull kept alongside a later press is the one
                // the attack is for.
                let latest = press;
                let press = press.map(|p| owner(steps, changes, p));
                if let (Some(owner), Some(latest)) = (press, latest) {
                    for i in owner + 1..=latest {
                        let merged = steps.get(i).filter(|s| s.command.attack_pressed);
                        if let (Some(merged), Some(seen)) = (merged, answered.get_mut(i)) {
                            *seen = true;
                            let held = held(steps, changes, i);
                            let said = format!(
                                "press: {held} -> no attack of its own: the heavy button's \
                                 attack was already waiting to start"
                            );
                            told.push((merged.step, said));
                        }
                    }
                }
                let (kind, said, later) = attack(steps, changes, you, at, press);
                for used in [press, later].into_iter().flatten() {
                    if let Some(seen) = answered.get_mut(used) {
                        *seen = true;
                    }
                }
                match kind {
                    AttackKind::Quick => quicks += 1,
                    AttackKind::Heavy => heavies += 1,
                    // Told by `blow`; no attack press begins one.
                    AttackKind::Shove | AttackKind::Arrow => {}
                }
                told.push((step.step, said));
            }
            if let Some(said) = blow(event, you) {
                told.push((step.step, said));
            }
            if matches!(*event, Event::Fell { who, .. } if who == you) {
                let body = replayed.world.fighters.iter().find(|f| f.id == you);
                fell = body.map(|f| f.side);
            }
        }
    }
    for (at, step) in steps.iter().enumerate() {
        if step.possessed.is_none()
            || !step.command.attack_pressed
            || answered.get(at) != Some(&false)
        {
            continue;
        }
        let why = nothing_because(steps, at);
        let asked = match source(steps, changes, at) {
            Some((_, Device::Pad)) => "press",
            Some((_, Device::Desk)) | None => "click",
        };
        let held = held(steps, changes, at);
        told.push((
            step.step,
            format!("{asked}: {held} -> started nothing, {why}"),
        ));
    }
    (told, quicks, heavies, fell)
}

/// How the fight ended for the person. `yours` is the body they ended in, and
/// `fell` the side of the last of theirs that fell.
pub(super) fn ended(
    end: Option<Why>,
    yours: Option<&Fighter>,
    winner: Option<Side>,
    decided_by: Option<Decision>,
    fell: Option<Side>,
) -> &'static str {
    match end {
        // Having fallen is not the end of it for one who woke as an ally. It is
        // for one who has since taken a body on the other side.
        Some(Why::Over)
            if yours.is_some_and(|f| {
                f.stance != Stance::Down
                    && winner == Some(f.side)
                    && fell.is_none_or(|side| side == f.side)
            }) =>
        {
            "you won"
        }
        Some(Why::Over) if fell.is_some() => "you fell",
        Some(Why::Over) => match decided_by {
            Some(Decision::HeldGround) => "one side held the ground for long enough",
            Some(Decision::Broke) => "one side broke and ran",
            Some(Decision::LastStanding) | None => "one side had no one left",
        },
        Some(Why::Restarted) => "restarted before it was over",
        Some(Why::Quit) => "the sandbox was closed before it was over",
        None => "the log stops here: the sandbox was closed, or is still running",
    }
}

/// What became of the attack begun at step `at`, the click that asked for it,
/// and a later click that made it a heavy.
fn attack(
    steps: &[Step],
    changes: &[Change],
    you: FighterId,
    at: usize,
    press: Option<usize>,
) -> (AttackKind, String, Option<usize>) {
    let mut kind = AttackKind::Quick;
    let mut turned = None;
    let mut fate = "the log ends before the swing";
    'after: for (i, step) in steps.iter().enumerate().skip(at) {
        for event in step.events {
            match *event {
                Event::WindUpStarted {
                    who,
                    kind: AttackKind::Heavy,
                } if who == you => {
                    kind = AttackKind::Heavy;
                    turned = Some(i);
                }
                Event::Swung { who, .. } if who == you => {
                    fate = "swung";
                    break 'after;
                }
                Event::Feinted { who } if who == you => {
                    fate = "feinted";
                    break 'after;
                }
                Event::Staggered { who } | Event::Fell { who, .. } if who == you => {
                    fate = "interrupted before the swing";
                    break 'after;
                }
                Event::WindUpStarted { .. }
                | Event::Swung { .. }
                | Event::Feinted { .. }
                | Event::Staggered { .. }
                | Event::Fell { .. }
                | Event::Hurt { .. }
                | Event::TooTired { .. }
                | Event::Blocked { .. }
                | Event::GuardBroke { .. }
                | Event::Dodged { .. }
                | Event::Pinned { .. }
                | Event::ShoveResisted { .. }
                | Event::Shot { .. }
                | Event::Routed { .. }
                | Event::Escaped { .. }
                | Event::Rallied { .. } => {}
            }
        }
    }
    let name = match kind {
        AttackKind::Quick => "quick",
        AttackKind::Heavy => "HEAVY",
        AttackKind::Shove => "shove",
        AttackKind::Arrow => "arrow",
    };
    let Some(press) = press else {
        let said = format!("attack: no click recorded -> {name}, {fate}");
        return (kind, said, None);
    };
    let mut later = None;
    let asked = source(steps, changes, press);
    let trigger = matches!(asked, Some((Button::Heavy, _)));
    let why = match turned {
        Some(turned) => {
            // A trigger's heavy owes nothing to a later press, and the bumper
            // is never held, so it makes no heavy of anyone's.
            later = (at + 1..=turned).rev().find(|&i| {
                !trigger
                    && steps.get(i).is_some_and(|s| s.command.attack_pressed)
                    && source(steps, changes, i) != Some((Button::Attack, Device::Pad))
            });
            match later.map(|i| source(steps, changes, i)) {
                Some(Some((Button::Heavy, _))) => {
                    ": the heavy button was pulled during its wind-up"
                }
                Some(_) => ": let go, but a later click was down when the quick wind-up ended",
                // The heavy button's heavy needs no explaining.
                None if trigger => "",
                None => ": still down when the quick wind-up ended",
            }
        }
        // Down at the end of the wind-up and still a quick: it could not pay.
        None if fate == "swung"
            && steps
                .iter()
                .skip(at + 1)
                .enumerate()
                .any(|(i, s)| usize::from(s.windup) == i + 1 && s.command.attack_held) =>
        {
            if trigger {
                ": too little stamina for a heavy"
            } else {
                ": down when the quick wind-up ended, but too little stamina for a heavy"
            }
        }
        None => "",
    };
    let mut held = held(steps, changes, press);
    if at > press {
        let wait = counted(at - press);
        held = format!("{held}, pressed {wait} before the wind-up could start");
        if !matches!(asked, Some((_, Device::Pad))) {
            let seen = match held_steps(steps, at) {
                0 => "let go before its wind-up began".to_owned(),
                n => format!("down for {} from its start", counted(n)),
            };
            held = format!("{held} and {seen}");
        }
    }
    let said = format!("attack: {held} -> {name}, {fate}{why}");
    (kind, said, later)
}

/// The line for a blow, dodge or shortage that involves `you`.
pub(super) fn blow(event: &Event, you: FighterId) -> Option<String> {
    let name = |id: FighterId| {
        if id == you {
            "you".to_owned()
        } else {
            format!("#{}", id.0)
        }
    };
    let involved = |a: FighterId, b: FighterId| a == you || b == you;
    match *event {
        Event::Hurt {
            who,
            by,
            kind,
            amount,
            caught,
        } if involved(who, by) => Some(format!(
            "{} hit {} with a {} for {amount:.0}, {}",
            name(by),
            name(who),
            kind_name(kind),
            doing(caught)
        )),
        Event::Blocked {
            who,
            by,
            kind,
            guard_lost,
            stamina_lost,
        } if involved(who, by) => Some(format!(
            "{} blocked a {} from {}, losing {guard_lost:.0} guard{}",
            name(who),
            kind_name(kind),
            name(by),
            if stamina_lost > 0.0 {
                format!(" and {stamina_lost:.0} stamina")
            } else {
                String::new()
            }
        )),
        Event::GuardBroke { who, by } if involved(who, by) => {
            Some(format!("{} broke the guard of {}", name(by), name(who)))
        }
        Event::Dodged { who, by } if involved(who, by) => {
            Some(format!("{} dodged a blow from {}", name(who), name(by)))
        }
        Event::Fell {
            who,
            by,
            kind,
            caught,
        } if involved(who, by) => Some(format!(
            "{} felled {} with a {}, {}",
            name(by),
            name(who),
            kind_name(kind),
            doing(caught)
        )),
        Event::TooTired { who } if who == you => Some("you were too tired".to_owned()),
        Event::WindUpStarted {
            who,
            kind: AttackKind::Shove,
        } if who == you => Some("you began a shove".to_owned()),
        Event::Pinned { who, by } if involved(who, by) => {
            Some(format!("{} pinned {} with a shove", name(by), name(who)))
        }
        Event::ShoveResisted { who, by } if involved(who, by) => Some(format!(
            "{} could not be pinned again yet by a shove from {}",
            name(who),
            name(by)
        )),
        Event::WindUpStarted { .. }
        | Event::Swung { .. }
        | Event::Hurt { .. }
        | Event::Staggered { .. }
        | Event::Fell { .. }
        | Event::TooTired { .. }
        | Event::Blocked { .. }
        | Event::GuardBroke { .. }
        | Event::Dodged { .. }
        | Event::Feinted { .. }
        | Event::Pinned { .. }
        | Event::ShoveResisted { .. }
        | Event::Shot { .. }
        | Event::Routed { .. }
        | Event::Escaped { .. }
        | Event::Rallied { .. } => None,
    }
}

fn kind_name(kind: AttackKind) -> &'static str {
    match kind {
        AttackKind::Quick => "quick",
        AttackKind::Heavy => "heavy",
        AttackKind::Shove => "shove",
        AttackKind::Arrow => "arrow",
    }
}

/// What the target was doing.
fn doing(caught: Caught) -> &'static str {
    match caught {
        Caught::Open => "open and facing it",
        Caught::FromBehind => "from behind",
        Caught::WindingUp(AttackKind::Quick) => "while winding up a quick",
        Caught::WindingUp(AttackKind::Heavy) => "while winding up a heavy",
        Caught::WindingUp(AttackKind::Shove) => "while winding up a shove",
        Caught::WindingUp(AttackKind::Arrow) => "while drawing a bow",
        Caught::Swinging => "while swinging",
        Caught::Recovering => "while recovering",
        Caught::Staggered => "while staggered",
        Caught::DodgingLate => "late in a dodge",
        Caught::GuardBroken => "with the guard broken",
    }
}
