//! Running a recorded fight again, and accounting for its steps and the
//! button changes between them.

use sim::casualties::GivenOrder;
use sim::combat::Event;
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{AttackKind, FighterId};
use sim::old_lineups;
use sim::world::{STEPS_PER_SECOND, World};

use super::{Button, Device, Line, SLACK_MS};

pub(super) struct Replayed {
    /// The fight as the last logged step left it.
    pub(super) world: World,
    /// Every step's events and the recorded end came out as written.
    pub(super) same: bool,
    /// For each logged step, whether the person's fighter was pinned as its
    /// command was read.
    pub(super) pinned: Vec<bool>,
}

pub(super) fn replay(lines: &[Line]) -> Result<Replayed, String> {
    let Some(Line::Start {
        scenario,
        seed,
        tuning,
        setup,
    }) = lines.first()
    else {
        return Err("does not begin with a fight".to_owned());
    };
    let scenario = match setup {
        Some(setup) => setup.as_ref().clone(),
        None => {
            old_lineups::by_name(scenario).ok_or_else(|| format!("no scenario `{scenario}`"))?
        }
    };
    let mut world = World::new(&scenario, tuning.as_ref().clone(), *seed);
    let mut driver = Driver::new(&world, *seed);
    let mut same = true;
    let mut pinned = Vec::new();
    let mut stepped = Vec::new();
    for line in lines {
        match line {
            Line::Tune { tuning, .. } => world.tuning = tuning.as_ref().clone(),
            // One the recorded fight took and this one does not shows in the events.
            Line::Order { given, .. } => match *given {
                GivenOrder::Ordered { squad, order } => {
                    world.issue_squad_order(squad, order);
                }
                GivenOrder::Placed { squad, anchor } => {
                    world.place_squad_before_battle(squad, anchor);
                }
            },
            Line::Step {
                possessed,
                command,
                events,
                ..
            } => {
                driver.possessed = *possessed;
                pinned.push(
                    world
                        .fighters
                        .iter()
                        .any(|f| Some(f.id) == *possessed && f.pinned_left > 0),
                );
                stepped.clear();
                driver.step(&mut world, *command, &mut stepped);
                same &= stepped == *events;
            }
            Line::End { hash, .. } => same &= *hash == world.state_hash(),
            Line::Start { .. } | Line::Button { .. } | Line::PadLost { .. } => {}
        }
    }
    Ok(Replayed {
        world,
        same,
        pinned,
    })
}

pub(super) struct Step<'a> {
    pub(super) step: u32,
    pub(super) possessed: Option<FighterId>,
    pub(super) command: Command,
    pub(super) events: &'a [Event],
    /// Steps of a quick's wind-up under the numbers in force.
    pub(super) windup: u16,
    /// Steps a press made while busy is kept, under the same numbers.
    pub(super) memory: u16,
    /// The fight ignores a dodge press from a pinned fighter.
    pub(super) pinned: bool,
}

pub(super) struct Change {
    pub(super) ms: u64,
    pub(super) step: u32,
    pub(super) button: Button,
    pub(super) device: Device,
    pub(super) down: bool,
    pub(super) over_panel: bool,
}

pub(super) fn seconds(step: u32) -> String {
    format!("{:.2} s", f64::from(step) / f64::from(STEPS_PER_SECOND))
}

pub(super) fn millis(steps: u16) -> u32 {
    u32::from(steps) * 1000 / u32::from(STEPS_PER_SECOND)
}

/// Why the click taken at step `at` began no attack.
pub(super) fn nothing_because(steps: &[Step], at: usize) -> &'static str {
    let Some(click) = steps.get(at) else {
        return "you were busy";
    };
    if click.command.dodge_pressed && !click.pinned {
        return "the dodge pressed on the same step was taken instead";
    }
    // A click made while busy is kept, and can fail for stamina steps later.
    // Another press takes its place, and what comes of that one is not this one's.
    let tired = steps
        .iter()
        .skip(at)
        .take(usize::from(click.memory) + 1)
        .enumerate()
        .take_while(|&(i, s)| i == 0 || !(s.command.attack_pressed || replaces(s)))
        .flat_map(|(_, s)| s.events)
        .any(|e| matches!(*e, Event::TooTired { who } if Some(who) == click.possessed));
    if tired {
        "you were too tired"
    } else {
        "you were busy"
    }
}

/// Whether a press on `step` takes the place of a kept attack. On one step with
/// an attack, the attack is taken before a shove.
fn replaces(step: &Step) -> bool {
    let command = step.command;
    (command.dodge_pressed && !step.pinned) || (command.shove_pressed && !command.attack_pressed)
}

/// The steps from `from` that the button stayed down, up to the next click.
pub(super) fn held_steps(steps: &[Step], from: usize) -> usize {
    steps
        .iter()
        .skip(from)
        .enumerate()
        // A release and a press between two steps leave no step with it up.
        .take_while(|&(i, s)| s.command.attack_held && (i == 0 || !s.command.attack_pressed))
        .count()
}

pub(super) fn counted(steps: usize) -> String {
    if steps == 1 {
        "1 step".to_owned()
    } else {
        format!("{steps} steps")
    }
}

/// A press that asks the fight for an attack.
fn asks(change: &Change) -> bool {
    matches!(change.button, Button::Attack | Button::Heavy) && !change.over_panel && change.down
}

/// Where in `changes` the press is that the attack asked for at step `at` came
/// from. Of those that reached one step together, the trigger is what counts.
pub(super) fn pressed_at(steps: &[Step], changes: &[Change], at: usize) -> Option<usize> {
    let step = steps.get(at)?.step;
    let latest = changes.iter().rposition(|c| asks(c) && c.step <= step)?;
    let together = changes.get(latest)?.step;
    changes
        .iter()
        .rposition(|c| asks(c) && c.step == together && c.button == Button::Heavy)
        .or(Some(latest))
}

/// The presses that reached a step along with the one that counted.
pub(super) fn folded(steps: &[Step], changes: &[Change]) -> Vec<(u32, String)> {
    let mut told = Vec::new();
    for (i, change) in changes.iter().enumerate().filter(|(_, c)| asks(c)) {
        let taken = steps.iter().position(|s| {
            s.step == change.step && s.possessed.is_some() && s.command.attack_pressed
        });
        let Some(counted) = taken.and_then(|at| pressed_at(steps, changes, at)) else {
            continue;
        };
        if counted == i {
            continue;
        }
        let name = |c: &Change| pad_name(c.button, c.device).unwrap_or("left click");
        let with = changes.get(counted).map_or("another press", name);
        let said = format!(
            "press: {} -> no attack of its own: it reached the same step as the {with}, and \
             the two made one press",
            name(change)
        );
        told.push((change.step, said));
    }
    told
}

/// The trigger's press, if one was still kept when the press at step `press` was
/// made, and `press` itself otherwise.
pub(super) fn owner(steps: &[Step], changes: &[Change], press: usize) -> usize {
    let (mut owner, mut from) = (press, press);
    while let Some(earlier) =
        (0..from).rfind(|&i| steps.get(i).is_some_and(|s| s.command.attack_pressed))
    {
        let Some(between) = steps.get(earlier..from) else {
            break;
        };
        // Nothing since has used up or thrown away the press kept from `earlier`.
        let kept = steps
            .get(from)
            .is_some_and(|s| between.len() <= usize::from(s.memory))
            && between
                .iter()
                .all(|s| !replaces(s) && !s.events.iter().any(|e| drops(e, s.possessed)));
        if !kept {
            break;
        }
        if matches!(source(steps, changes, earlier), Some((Button::Heavy, _))) {
            owner = earlier;
        }
        from = earlier;
    }
    owner
}

/// Whether `event` means that no earlier press of `you` is still kept.
pub(super) fn drops(event: &Event, you: Option<FighterId>) -> bool {
    let whose = match *event {
        Event::WindUpStarted {
            who,
            kind: AttackKind::Quick | AttackKind::Shove,
        }
        | Event::TooTired { who }
        | Event::Feinted { who }
        | Event::Staggered { who } => Some(who),
        Event::WindUpStarted { .. }
        | Event::Swung { .. }
        | Event::Hurt { .. }
        | Event::Fell { .. }
        | Event::Blocked { .. }
        | Event::GuardBroke { .. }
        | Event::Dodged { .. }
        | Event::Pinned { .. }
        | Event::ShoveResisted { .. }
        | Event::Shot { .. }
        | Event::Routed { .. }
        | Event::Escaped { .. }
        | Event::Rallied { .. } => None,
    };
    whose.is_some() && whose == you
}

/// Which button, on what, asked for the attack at step `at`.
pub(super) fn source(steps: &[Step], changes: &[Change], at: usize) -> Option<(Button, Device)> {
    let change = changes.get(pressed_at(steps, changes, at)?)?;
    Some((change.button, change.device))
}

/// What a controller's attack button is called. None for the mouse.
fn pad_name(button: Button, device: Device) -> Option<&'static str> {
    match (button, device) {
        (Button::Heavy, _) => Some("heavy button (right trigger)"),
        (_, Device::Pad) => Some("quick button (right bumper)"),
        (_, Device::Desk) => None,
    }
}

/// How long the button that asked for the attack at step `at` was held.
pub(super) fn held(steps: &[Step], changes: &[Change], at: usize) -> String {
    let down = pressed_at(steps, changes, at);
    let time = down.and_then(|d| {
        let from = changes.get(d)?;
        let up = changes
            .iter()
            .skip(d + 1)
            .filter(|c| c.button == from.button && c.device == from.device)
            // A release that was never reported must not borrow a later one.
            .take_while(|c| !c.down)
            .next()?;
        Some(up.ms.saturating_sub(from.ms))
    });
    // A controller's buttons are told in real time alone: for the trigger the
    // steps held are the input's, and the bumper is never held in them.
    let pad = source(steps, changes, at).and_then(|(button, device)| pad_name(button, device));
    if let Some(name) = pad {
        return match time {
            Some(ms) => format!("{name} held {ms} ms"),
            None => format!("{name} (no release recorded)"),
        };
    }
    let count = held_steps(steps, at);
    let span = counted(count);
    let covered = u64::from(millis(u16::try_from(count).unwrap_or(u16::MAX)));
    match time {
        Some(ms) if ms > covered + SLACK_MS => format!(
            "button held {ms} ms ({span}; more ms than the steps cover: the fight was held, \
             slowed, paused or lagging)"
        ),
        Some(ms) => format!("button held {ms} ms ({span})"),
        None => format!("button held {span} (no release recorded)"),
    }
}
