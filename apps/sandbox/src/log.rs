//! One file for each fight, and the readable account of one. No Bevy types.
//!
//! A file is one RON record to a line, each written as it happens, so a fight
//! that is closed or crashes halfway keeps everything up to that moment.

use std::fmt::Write as _;
use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sim::combat::{Caught, Event};
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use sim::old_lineups;
use sim::scenario::Scenario;
use sim::tuning::Tuning;
use sim::world::{STEPS_PER_SECOND, World};

/// Real time past a click's steps that is more than frames alone account for.
const SLACK_MS: u64 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    /// The quick button: the left mouse button, which held makes a heavy, or a
    /// controller's right bumper, which does not.
    Attack,
    /// A controller's right trigger.
    Heavy,
    Guard,
    Dodge,
    /// F, or a controller's X.
    Shove,
}

/// What a button is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Device {
    /// Mouse and keyboard, which logs from before controllers leave unsaid.
    #[default]
    Desk,
    Pad,
}

/// Why the steps of a log stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// A side had no one left.
    Over,
    Restarted,
    Quit,
}

#[derive(Debug, Serialize, Deserialize)]
enum Line {
    Start {
        scenario: String,
        seed: u64,
        tuning: Box<Tuning>,
        /// The fight as it started, so that editing its file changes no replay.
        /// Logs from before scenarios were files leave it out: `old_lineups` has theirs.
        #[serde(default)]
        setup: Option<Box<Scenario>>,
    },
    /// A button as the computer reported it, before the game made anything of it.
    Button {
        /// Since the program started.
        ms: u64,
        /// The next step the fight was to take.
        step: u32,
        button: Button,
        #[serde(default)]
        device: Device,
        down: bool,
        over_panel: bool,
    },
    /// The controller in use disconnected, and the fight was held.
    PadLost {
        /// Since the program started.
        ms: u64,
        step: u32,
    },
    Tune {
        step: u32,
        tuning: Box<Tuning>,
    },
    Step {
        step: u32,
        possessed: Option<FighterId>,
        command: Command,
        events: Vec<Event>,
    },
    End {
        why: Why,
        hash: u64,
    },
}

/// The file of the fight under way.
struct Fight {
    scenario: Scenario,
    seed: u64,
    /// The numbers as last written down.
    tuning: Tuning,
    /// Opened at the first step, so a fight that never starts leaves no file.
    file: Option<File>,
    /// Button changes from before the first step.
    early: Vec<Line>,
    ended: bool,
}

/// Writes each fight's file into one folder.
pub struct LogBook {
    /// `None` writes nothing.
    folder: Option<PathBuf>,
    fight: Option<Fight>,
    /// A failure has been reported, and is not reported again.
    complained: bool,
    /// The failure waiting to be shown.
    complaint: Option<String>,
}

impl LogBook {
    pub fn new(folder: Option<PathBuf>) -> LogBook {
        LogBook {
            folder,
            fight: None,
            complained: false,
            complaint: None,
        }
    }

    /// A new fight, with the numbers its world was made with.
    pub fn begin(&mut self, scenario: &Scenario, seed: u64, tuning: &Tuning) {
        self.fight = self.folder.is_some().then(|| Fight {
            scenario: scenario.clone(),
            seed,
            tuning: tuning.clone(),
            file: None,
            early: Vec::new(),
            ended: false,
        });
    }

    pub fn button(
        &mut self,
        ms: u64,
        step: u32,
        button: Button,
        device: Device,
        down: bool,
        over_panel: bool,
    ) {
        let line = Line::Button {
            ms,
            step,
            button,
            device,
            down,
            over_panel,
        };
        self.keep(line);
    }

    pub fn pad_lost(&mut self, ms: u64, step: u32) {
        self.keep(Line::PadLost { ms, step });
    }

    /// Writes a line that is not a step's, or holds it for the first step.
    fn keep(&mut self, line: Line) {
        let Some(fight) = &mut self.fight else {
            return;
        };
        if fight.file.is_none() {
            fight.early.push(line);
        } else {
            self.write(&line);
        }
    }

    /// One step: who was in control, what they were told to do, and what came of
    /// it. `world` is as the step left it.
    pub fn step(
        &mut self,
        world: &World,
        possessed: Option<FighterId>,
        command: Command,
        events: &[Event],
    ) {
        if self.fight.as_ref().is_none_or(|f| f.ended) {
            return;
        }
        self.open();
        let step = world.tick.saturating_sub(1);
        let tune = self.fight.as_mut().and_then(|fight| {
            (fight.tuning != world.tuning).then(|| {
                fight.tuning = world.tuning.clone();
                Line::Tune {
                    step,
                    tuning: Box::new(world.tuning.clone()),
                }
            })
        });
        if let Some(tune) = tune {
            self.write(&tune);
        }
        self.write(&Line::Step {
            step,
            possessed,
            command,
            events: events.to_vec(),
        });
        if world.is_over() {
            self.end(world, Why::Over);
        }
    }

    /// Closes the steps of a fight that has any. Button changes may still follow.
    pub fn end(&mut self, world: &World, why: Why) {
        let Some(fight) = &mut self.fight else {
            return;
        };
        if fight.ended || fight.file.is_none() {
            return;
        }
        fight.ended = true;
        self.write(&Line::End {
            why,
            hash: world.state_hash(),
        });
    }

    /// The first failure to write, once.
    pub fn take_complaint(&mut self) -> Option<String> {
        self.complaint.take()
    }

    fn open(&mut self) {
        let (Some(folder), Some(fight)) = (&self.folder, &mut self.fight) else {
            return;
        };
        if fight.file.is_some() {
            return;
        }
        match create(folder, &fight.scenario.name, fight.seed) {
            Ok(file) => {
                fight.file = Some(file);
                let start = Line::Start {
                    scenario: fight.scenario.name.clone(),
                    seed: fight.seed,
                    tuning: Box::new(fight.tuning.clone()),
                    setup: Some(Box::new(fight.scenario.clone())),
                };
                let early = std::mem::take(&mut fight.early);
                self.write(&start);
                for line in early {
                    self.write(&line);
                }
            }
            Err(why) => self.fail(&why),
        }
    }

    fn write(&mut self, line: &Line) {
        let Some(file) = self.fight.as_mut().and_then(|f| f.file.as_mut()) else {
            return;
        };
        let written = ron::to_string(line)
            .map_err(|why| why.to_string())
            // One write of the whole line, with nothing held back in this program.
            .and_then(|text| {
                file.write_all((text + "\n").as_bytes())
                    .map_err(|why| why.to_string())
            });
        if let Err(why) = written {
            self.fail(&why);
        }
    }

    /// Gives up on this fight's file. The fight goes on.
    fn fail(&mut self, why: &str) {
        self.fight = None;
        if !self.complained {
            self.complained = true;
            let folder = self.folder.as_deref().unwrap_or(Path::new("?"));
            let complaint = format!("fight log: {}: {why}", folder.display());
            eprintln!("{complaint}");
            self.complaint = Some(complaint);
        }
    }
}

/// The most of a scenario's name that goes into its log's.
const NAME_IN_FILE: usize = 60;

/// A new file whose name sorts after those of earlier fights.
fn create(folder: &Path, scenario: &str, seed: u64) -> Result<File, String> {
    std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|why| why.to_string())?;
    // Two fights in one millisecond still get a file each.
    let mut at = now.as_millis();
    // A scenario can be played under any name typed for it, a file's cannot be.
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let scenario: String = scenario
        .chars()
        .take(NAME_IN_FILE)
        .map(|c| if plain(c) { c } else { '_' })
        .collect();
    loop {
        let path = folder.join(format!("fight-{at}-{scenario}-seed{seed}.log"));
        match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(file) => return Ok(file),
            Err(why) if why.kind() == std::io::ErrorKind::AlreadyExists => at += 1,
            Err(why) => return Err(why.to_string()),
        }
    }
}

/// The most recent fight's file in `folder`.
pub fn latest(folder: &Path) -> Result<PathBuf, String> {
    let shown = folder.display();
    let none = || format!("{shown}: no fight logs yet");
    let entries = std::fs::read_dir(folder).map_err(|why| match why.kind() {
        // Before the first fight there is no folder either.
        std::io::ErrorKind::NotFound => none(),
        _ => format!("{shown}: {why}"),
    })?;
    entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "log"))
        .max()
        .ok_or_else(none)
}

fn parse(text: &str) -> Result<Vec<Line>, String> {
    let mut lines = Vec::new();
    for (number, line) in text.split_inclusive('\n').enumerate() {
        // A line the program was stopped in the middle of has no end.
        if !line.ends_with('\n') {
            break;
        }
        lines.push(ron::from_str(line).map_err(|why| format!("line {}: {why}", number + 1))?);
    }
    Ok(lines)
}

/// The account of the file at `path`.
pub fn read(path: &Path) -> Result<String, String> {
    // The folder is named from the program's own, which reads badly unresolved.
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let shown = path.display();
    let text = std::fs::read_to_string(&path).map_err(|why| format!("{shown}: {why}"))?;
    let lines = parse(&text).map_err(|why| format!("{shown}: {why}"))?;
    let account = account(&lines).map_err(|why| format!("{shown}: {why}"))?;
    Ok(format!("{shown}\n{account}"))
}

/// What running the recorded commands again came to.
struct Replayed {
    /// The fight as the last logged step left it.
    world: World,
    /// Every step's events and the recorded end came out as written.
    same: bool,
    /// For each logged step, whether the person's fighter was pinned as its
    /// command was read.
    pinned: Vec<bool>,
}

fn replay(lines: &[Line]) -> Result<Replayed, String> {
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

struct Step<'a> {
    step: u32,
    possessed: Option<FighterId>,
    command: Command,
    events: &'a [Event],
    /// Steps of a quick's wind-up under the numbers in force.
    windup: u16,
    /// Steps a press made while busy is kept, under the same numbers.
    memory: u16,
    /// The fight ignores a dodge press from a pinned fighter.
    pinned: bool,
}

struct Change {
    ms: u64,
    step: u32,
    button: Button,
    device: Device,
    down: bool,
    over_panel: bool,
}

/// The readable account: every attack and click of the person's, every blow to
/// or from them, and how it ended.
fn account(lines: &[Line]) -> Result<String, String> {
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
    let mut windup = tuning.quick.windup;
    let mut memory = tuning.press_memory_steps;
    let (mut steps, mut changes, mut end) = (Vec::new(), Vec::new(), None);
    let (mut tuned, mut lost) = (Vec::new(), Vec::new());
    for line in lines {
        match line {
            Line::Start { .. } => {}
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

    // Each entry is a step and what to say about it, sorted into order at the end.
    let mut told: Vec<(u32, String)> = tuned
        .into_iter()
        .map(|(step, windup)| {
            let said = format!("the tuning was changed (quick wind-up: {windup} steps)");
            (step, said)
        })
        .collect();
    for step in lost {
        let said = "the controller disconnected: the fight was held until the next press";
        told.push((step, said.to_owned()));
    }
    told.extend(folded(&steps, &changes));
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
                let press = press.map(|p| owner(&steps, &changes, p));
                if let (Some(owner), Some(latest)) = (press, latest) {
                    for i in owner + 1..=latest {
                        let merged = steps.get(i).filter(|s| s.command.attack_pressed);
                        if let (Some(merged), Some(seen)) = (merged, answered.get_mut(i)) {
                            *seen = true;
                            let held = held(&steps, &changes, i);
                            let said = format!(
                                "press: {held} -> no attack of its own: the heavy button's \
                                 attack was already waiting to start"
                            );
                            told.push((merged.step, said));
                        }
                    }
                }
                let (kind, said, later) = attack(&steps, &changes, you, at, press);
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
        let why = nothing_because(&steps, at);
        let asked = match source(&steps, &changes, at) {
            Some((_, Device::Pad)) => "press",
            Some((_, Device::Desk)) | None => "click",
        };
        let held = held(&steps, &changes, at);
        told.push((
            step.step,
            format!("{asked}: {held} -> started nothing, {why}"),
        ));
    }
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
    let ended = ended(end, yours, world.winner(), fell);
    writeln!(out, "\nEnded: {ended}").map_err(|why| why.to_string())?;
    Ok(out)
}

/// How the fight ended for the person. `yours` is the body they ended in, and
/// `fell` the side of the last of theirs that fell.
fn ended(
    end: Option<Why>,
    yours: Option<&Fighter>,
    winner: Option<Side>,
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
        Some(Why::Over) => "one side had no one left",
        Some(Why::Restarted) => "restarted before it was over",
        Some(Why::Quit) => "the sandbox was closed before it was over",
        None => "the log stops here: the sandbox was closed, or is still running",
    }
}

fn seconds(step: u32) -> String {
    format!("{:.2} s", f64::from(step) / f64::from(STEPS_PER_SECOND))
}

fn millis(steps: u16) -> u32 {
    u32::from(steps) * 1000 / u32::from(STEPS_PER_SECOND)
}

/// Why the click taken at step `at` began no attack.
fn nothing_because(steps: &[Step], at: usize) -> &'static str {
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
fn held_steps(steps: &[Step], from: usize) -> usize {
    steps
        .iter()
        .skip(from)
        .enumerate()
        // A release and a press between two steps leave no step with it up.
        .take_while(|&(i, s)| s.command.attack_held && (i == 0 || !s.command.attack_pressed))
        .count()
}

fn counted(steps: usize) -> String {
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
fn pressed_at(steps: &[Step], changes: &[Change], at: usize) -> Option<usize> {
    let step = steps.get(at)?.step;
    let latest = changes.iter().rposition(|c| asks(c) && c.step <= step)?;
    let together = changes.get(latest)?.step;
    changes
        .iter()
        .rposition(|c| asks(c) && c.step == together && c.button == Button::Heavy)
        .or(Some(latest))
}

/// The presses that reached a step along with the one that counted.
fn folded(steps: &[Step], changes: &[Change]) -> Vec<(u32, String)> {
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
fn owner(steps: &[Step], changes: &[Change], press: usize) -> usize {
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
fn drops(event: &Event, you: Option<FighterId>) -> bool {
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
        | Event::Rallied { .. } => None,
    };
    whose.is_some() && whose == you
}

/// Which button, on what, asked for the attack at step `at`.
fn source(steps: &[Step], changes: &[Change], at: usize) -> Option<(Button, Device)> {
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
fn held(steps: &[Step], changes: &[Change], at: usize) -> String {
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
fn blow(event: &Event, you: FighterId) -> Option<String> {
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
        } if involved(who, by) => Some(format!(
            "{} blocked a {} from {}, losing {guard_lost:.0} guard",
            name(who),
            kind_name(kind),
            name(by)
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

#[cfg(test)]
mod tests {
    use sim::scenario::by_name;
    use sim::scenario_file::ScenarioFile;

    use super::*;
    use crate::session::Session;

    /// An empty folder of this test's own.
    fn folder(test: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("warband-log-{test}-{}", std::process::id()));
        if path.exists() {
            std::fs::remove_dir_all(&path).unwrap();
        }
        path
    }

    #[test]
    fn a_name_no_file_can_bear_still_gets_a_log() {
        let folder = folder("odd-name");
        let long = "x".repeat(300);
        for name in ["a/b", long.as_str()] {
            let made = create(&folder, name, 1);
            assert!(made.is_ok(), "{made:?}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Records `steps` steps of a duel against its opponent. `change` may alter
    /// the numbers before a step, and `play` says what the person does in it.
    fn record(
        book: &mut LogBook,
        steps: u32,
        change: impl Fn(u32, &mut Tuning),
        play: impl Fn(u32) -> Command,
    ) -> World {
        let scenario = by_name("duel").unwrap();
        let mut world = World::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&world, 7);
        driver.possessed = Some(FighterId(0));
        book.begin(&scenario, 7, &world.tuning);
        for step in 0..steps {
            change(step, &mut world.tuning);
            let command = play(step);
            let possessed = driver.possessed;
            let mut events = Vec::new();
            driver.step(&mut world, command, &mut events);
            book.step(&world, possessed, command, &events);
        }
        world
    }

    /// A recruit of `champion-v-twenty` who walks at the champion until they
    /// fall, and then stands. Returns the world, and who woke.
    fn fall_and_wake(book: &mut LogBook, seed: u64) -> (World, Option<FighterId>) {
        let scenario = by_name("champion-v-twenty").unwrap();
        let mut session = Session::new(scenario, Tuning::default(), seed);
        let (mut world, mut driver) = session.restart();
        session.possess_next(&world, &mut driver);
        book.begin(&session.scenario, seed, &world.tuning);
        let mut woke = None;
        while !world.is_over() && world.tick < 20_000 {
            let possessed = driver.possessed;
            let mut command = Command::default();
            if let (None, Some(FighterId(1))) = (woke, possessed) {
                let to = world.fighters[0].pos - world.fighters[1].pos;
                (command.mv, command.face) = (to.normalize_or_zero(), to);
            }
            let mut events = Vec::new();
            driver.step(&mut world, command, &mut events);
            book.step(&world, possessed, command, &events);
            if session.after_step(&world, &mut driver) {
                woke = driver.possessed;
            }
        }
        (world, woke)
    }

    #[test]
    fn a_fight_with_a_wake_replays_to_the_same_state() {
        let folder = folder("wake");
        let mut book = LogBook::new(Some(folder.clone()));
        let (world, woke) = fall_and_wake(&mut book, 2);
        let woke = woke.expect("nobody woke");
        let text = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
        let replayed = replay(&parse(&text).unwrap()).unwrap();
        assert_eq!(replayed.world.state_hash(), world.state_hash());
        assert!(replayed.same, "an event or the end came out differently");
        let account = read(&latest(&folder).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        let said = format!("you control #{}", woke.0);
        assert!(account.contains(&said), "no `{said}` in {account}");
        assert!(account.contains("Ended: you won"), "{account}");
    }

    #[test]
    fn falling_and_then_tabbing_to_the_enemy_is_not_winning() {
        let world = World::new(&by_name("duel").unwrap(), Tuning::default(), 7);
        let red = world.fighters.get(1);
        for (fell, told) in [
            (None, "you won"),
            // Woke as an ally, or never changed sides.
            (Some(Side::Red), "you won"),
            (Some(Side::Blue), "you fell"),
        ] {
            let said = ended(Some(Why::Over), red, Some(Side::Red), fell);
            assert_eq!(said, told, "fell: {fell:?}");
        }
    }

    /// A click down at step `from` and let go at step `to`.
    fn click(step: u32, from: u32, to: u32) -> Command {
        Command {
            attack_pressed: step == from,
            attack_held: step >= from && step < to,
            ..Command::default()
        }
    }

    /// As `record`, with the attack button reported as the computer would, at
    /// each `(step, ms, down)`. Returns the account.
    fn account_of(
        test: &str,
        buttons: &[(u32, u64, bool)],
        change: impl Fn(u32, &mut Tuning),
        play: impl Fn(u32) -> Command,
    ) -> String {
        let folder = folder(test);
        let mut book = LogBook::new(Some(folder.clone()));
        let scenario = by_name("duel").unwrap();
        let mut world = World::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&world, 7);
        driver.possessed = Some(FighterId(0));
        book.begin(&scenario, 7, &world.tuning);
        for step in 0..90 {
            for &(_, ms, down) in buttons.iter().filter(|b| b.0 == step) {
                book.button(ms, step, Button::Attack, Device::Desk, down, false);
            }
            change(step, &mut world.tuning);
            let command = play(step);
            let mut events = Vec::new();
            driver.step(&mut world, command, &mut events);
            book.step(&world, Some(FighterId(0)), command, &events);
        }
        let account = read(&latest(&folder).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        account
    }

    /// A quick at step 0, and a second click at step 25 that has to wait until
    /// step 33, let go at step `to`.
    fn click_while_busy(step: u32, to: u32) -> Command {
        Command {
            attack_pressed: step == 0 || step == 25,
            attack_held: step < 2 || (25..to).contains(&step),
            ..Command::default()
        }
    }

    #[test]
    fn a_remembered_press_says_how_long_the_wind_up_saw_it() {
        let account = account_of(
            "remembered",
            &[(25, 1000, true), (40, 1250, false)],
            |_, _| {},
            |step| click_while_busy(step, 40),
        );
        assert!(
            account.contains(
                "button held 250 ms (15 steps), pressed 8 steps before the wind-up could start \
                 and down for 7 steps from its start -> quick, swung"
            ),
            "{account}"
        );
    }

    #[test]
    fn real_time_beyond_the_steps_is_pointed_out() {
        let account = account_of(
            "slowed",
            &[(0, 1000, true), (12, 1400, false)],
            |_, _| {},
            |step| click(step, 0, 12),
        );
        assert!(
            account.contains("400 ms (12 steps; more ms than the steps cover"),
            "{account}"
        );
        assert!(account.contains("The ms are real time"), "{account}");
        assert!(
            account.contains("quick wind-up tell (14 steps)"),
            "{account}"
        );
    }

    #[test]
    fn a_remembered_press_that_could_not_pay_is_told_as_tiredness() {
        let account = account_of(
            "tired",
            &[],
            |_, tuning| tuning.quick.stamina = 60.0,
            |step| click_while_busy(step, 27),
        );
        assert!(
            account.contains("started nothing, you were too tired"),
            "{account}"
        );
    }

    #[test]
    fn a_wind_up_changed_before_the_first_step_is_the_one_told() {
        let account = account_of(
            "retuned",
            &[],
            |_, tuning| tuning.quick.windup = 20,
            |_| Command::default(),
        );
        assert!(
            account.contains("quick wind-up tell (20 steps)"),
            "{account}"
        );
        assert!(account.contains("quick wind-up: 20 steps"), "{account}");
    }

    #[test]
    fn a_fight_that_ends_while_you_watch_is_not_one_you_won() {
        let folder = folder("watched");
        let mut book = LogBook::new(Some(folder.clone()));
        let scenario = by_name("duel").unwrap();
        let mut world = World::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&world, 7);
        driver.possessed = Some(FighterId(0));
        book.begin(&scenario, 7, &world.tuning);
        world.tuning.quick.health_damage = 1000.0;
        world.tuning.heavy.health_damage = 1000.0;
        for _ in 0..6000 {
            let possessed = driver.possessed;
            let mut events = Vec::new();
            driver.step(&mut world, Command::default(), &mut events);
            book.step(&world, possessed, Command::default(), &events);
            driver.possessed = None;
            if world.is_over() {
                break;
            }
        }
        assert!(world.is_over(), "no one fell");
        let account = read(&latest(&folder).unwrap()).unwrap();
        assert!(account.contains("replays exactly"), "{account}");
        assert!(
            account.contains("Ended: one side had no one left"),
            "{account}"
        );
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// The number the header gives is the one the fight goes by.
    #[test]
    fn a_click_down_more_than_the_wind_ups_steps_is_the_first_heavy() {
        for (to, told) in [
            (14, "held 14 steps (no release recorded) -> quick"),
            (15, "held 15 steps (no release recorded) -> HEAVY"),
        ] {
            let account = account_of("edge", &[], |_, _| {}, |step| click(step, 0, to));
            assert!(
                account.contains("quick wind-up tell (14 steps)"),
                "{account}"
            );
            assert!(account.contains(told), "{account}");
        }
    }

    #[test]
    fn a_click_on_the_same_step_as_a_dodge_is_not_told_as_busy() {
        let account = account_of(
            "dodged",
            &[],
            |_, _| {},
            |step| Command {
                dodge_pressed: step == 0,
                ..click(step, 0, 2)
            },
        );
        assert!(
            account.contains("started nothing, the dodge pressed on the same step"),
            "{account}"
        );
    }

    #[test]
    fn a_recorded_fight_replays_to_the_same_state() {
        let folder = folder("replay");
        let mut book = LogBook::new(Some(folder.clone()));
        let world = record(
            &mut book,
            600,
            |step, tuning| {
                if step == 200 {
                    tuning.walk_speed = 4.5;
                    tuning.quick.windup = 20;
                }
            },
            |step| Command {
                mv: [0.3, if step % 100 < 50 { 1.0 } else { -1.0 }].into(),
                face: [1.0, 0.1].into(),
                ..click(step % 90, 5, 9)
            },
        );
        book.end(&world, Why::Quit);
        let text = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
        let lines = parse(&text).unwrap();
        let replayed = replay(&lines).unwrap();
        assert_eq!(
            replayed.world.state_hash(),
            world.state_hash(),
            "the log does not replay to the recorded fight"
        );
        assert!(replayed.same, "an event came out differently");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_click_held_too_long_is_told_as_a_heavy_with_its_time() {
        let folder = folder("heavy");
        let mut book = LogBook::new(Some(folder.clone()));
        let scenario_tuning = Tuning::default();
        let scenario = by_name("duel").unwrap();
        book.begin(&scenario, 7, &scenario_tuning);
        book.button(1000, 0, Button::Attack, Device::Desk, true, false);
        let held = |step| click(step, 0, 20);
        // `record` begins afresh, so the button lines go in around it.
        let world = {
            let mut world = World::new(&scenario, scenario_tuning, 7);
            let mut driver = Driver::new(&world, 7);
            driver.possessed = Some(FighterId(0));
            for step in 0..90 {
                if step == 20 {
                    book.button(1333, 20, Button::Attack, Device::Desk, false, false);
                }
                let mut events = Vec::new();
                driver.step(&mut world, held(step), &mut events);
                book.step(&world, Some(FighterId(0)), held(step), &events);
            }
            world
        };
        book.end(&world, Why::Restarted);
        let account = read(&latest(&folder).unwrap()).unwrap();
        let line = "attack: button held 333 ms (20 steps) -> HEAVY, swung: \
                    still down when the quick wind-up ended";
        assert!(account.contains(line), "{account}");
        assert!(account.contains("0 quick, 1 heavy"), "{account}");
        assert!(account.contains("replays exactly"), "{account}");
        assert!(account.contains("Ended: restarted"), "{account}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_second_click_that_makes_a_heavy_is_named() {
        let folder = folder("double");
        let mut book = LogBook::new(Some(folder.clone()));
        record(
            &mut book,
            90,
            |_, _| {},
            |step| Command {
                attack_pressed: step == 0 || step == 10,
                attack_held: step < 3 || (10..20).contains(&step),
                ..Command::default()
            },
        );
        let account = read(&latest(&folder).unwrap()).unwrap();
        assert!(account.contains("a later click was down"), "{account}");
        assert!(!account.contains("started nothing"), "{account}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_quick_click_is_told_as_a_quick_and_a_cut_off_log_still_reads() {
        let folder = folder("quick");
        let mut book = LogBook::new(Some(folder.clone()));
        record(&mut book, 90, |_, _| {}, |step| click(step, 0, 4));
        let path = latest(&folder).unwrap();
        // The program stopped in the middle of writing a line.
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"Step(step:90,poss").unwrap();
        let account = read(&path).unwrap();
        assert!(
            account.contains("attack: button held 4 steps (no release recorded) -> quick, swung\n"),
            "{account}"
        );
        assert!(account.contains("the log stops here"), "{account}");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_log_that_cannot_be_written_says_so_once() {
        // A file where the folder should be.
        let folder = folder("blocked");
        std::fs::write(&folder, "").unwrap();
        let mut book = LogBook::new(Some(folder.clone()));
        record(&mut book, 3, |_, _| {}, |_| Command::default());
        let first = book.take_complaint();
        assert!(first.is_some_and(|c| c.contains("fight log")));
        record(&mut book, 3, |_, _| {}, |_| Command::default());
        assert_eq!(book.take_complaint(), None, "it complained twice");
        std::fs::remove_file(folder).unwrap();
    }

    /// A duel with the right trigger or bumper pulled at step 0 and let go 40 ms on.
    fn pad_account(test: &str, button: Button, stamina: f32) -> String {
        let folder = folder(test);
        let mut book = LogBook::new(Some(folder.clone()));
        let scenario = by_name("duel").unwrap();
        let tuning = Tuning {
            max_stamina: stamina,
            ..Tuning::default()
        };
        let mut world = World::new(&scenario, tuning, 7);
        let mut driver = Driver::new(&world, 7);
        driver.possessed = Some(FighterId(0));
        book.begin(&scenario, 7, &world.tuning);
        book.button(1000, 0, button, Device::Pad, true, false);
        book.button(1040, 2, button, Device::Pad, false, false);
        for step in 0..60 {
            // The input holds the attack for the trigger, and never for the bumper.
            let command = Command {
                attack_pressed: step == 0,
                attack_held: button == Button::Heavy && step <= 14,
                ..Command::default()
            };
            let mut events = Vec::new();
            driver.step(&mut world, command, &mut events);
            book.step(&world, Some(FighterId(0)), command, &events);
        }
        let account = read(&latest(&folder).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        account
    }

    #[test]
    fn pins_and_resisted_shoves_are_told() {
        let (you, them) = (FighterId(0), FighterId(1));
        let said = |event| blow(&event, you);
        for (who, by, pinned, resisted) in [
            (
                them,
                you,
                "you pinned #1 with a shove",
                "#1 could not be pinned again yet by a shove from you",
            ),
            (
                you,
                them,
                "#1 pinned you with a shove",
                "you could not be pinned again yet by a shove from #1",
            ),
        ] {
            assert_eq!(said(Event::Pinned { who, by }).as_deref(), Some(pinned));
            assert_eq!(
                said(Event::ShoveResisted { who, by }).as_deref(),
                Some(resisted)
            );
        }
        let began = Event::WindUpStarted {
            who: you,
            kind: AttackKind::Shove,
        };
        assert_eq!(said(began).as_deref(), Some("you began a shove"));
    }

    #[test]
    fn a_shove_uses_up_a_remembered_press() {
        let you = FighterId(0);
        let began = Event::WindUpStarted {
            who: you,
            kind: AttackKind::Shove,
        };
        assert!(drops(&began, Some(you)), "the press was still kept");
    }

    #[test]
    fn a_shortage_after_a_shove_press_is_not_the_clicks() {
        let you = Some(FighterId(0));
        let tired = [Event::TooTired { who: FighterId(0) }];
        let step = |step, command, events| Step {
            step,
            possessed: you,
            command,
            events,
            windup: 14,
            memory: 10,
            pinned: false,
        };
        let click = Command {
            attack_pressed: true,
            ..Command::default()
        };
        let shove = Command {
            shove_pressed: true,
            ..Command::default()
        };
        let steps = [
            step(0, click, &[]),
            step(1, shove, &[]),
            step(2, Command::default(), &tired),
        ];
        assert_eq!(nothing_because(&steps, 0), "you were busy");
    }

    /// Steps as `nothing_because` and `owner` read them, with no events.
    fn pressed(commands: &[(Command, bool)]) -> Vec<Step<'static>> {
        (0..)
            .zip(commands)
            .map(|(step, &(command, pinned))| Step {
                step,
                possessed: Some(FighterId(0)),
                command,
                events: &[],
                windup: 14,
                memory: 10,
                pinned,
            })
            .collect()
    }

    /// One press each.
    fn attacking() -> Command {
        Command {
            attack_pressed: true,
            ..Command::default()
        }
    }

    fn shoving() -> Command {
        Command {
            shove_pressed: true,
            ..Command::default()
        }
    }

    fn dodging() -> Command {
        Command {
            dodge_pressed: true,
            ..Command::default()
        }
    }

    /// The trigger on step 0, and the bumper on every later attack.
    fn trigger_then_bumper(steps: &[Step]) -> Vec<Change> {
        steps
            .iter()
            .filter(|s| s.command.attack_pressed)
            .map(|s| Change {
                ms: 0,
                step: s.step,
                button: if s.step == 0 {
                    Button::Heavy
                } else {
                    Button::Attack
                },
                device: Device::Pad,
                down: true,
                over_panel: false,
            })
            .collect()
    }

    #[test]
    fn only_a_press_the_fight_takes_replaces_a_kept_trigger() {
        let both = Command {
            shove_pressed: true,
            ..attacking()
        };
        let cases = [
            ("a shove", (shoving(), false), 2),
            ("a shove with an attack", (both, false), 0),
            ("a dodge", (dodging(), false), 2),
            ("a dodge while pinned", (dodging(), true), 0),
        ];
        for (what, between, owned_by) in cases {
            let steps = pressed(&[(attacking(), false), between, (attacking(), false)]);
            let changes = trigger_then_bumper(&steps);
            assert_eq!(owner(&steps, &changes, 2), owned_by, "{what}");
        }
    }

    #[test]
    fn a_dodge_pressed_while_pinned_does_not_end_a_kept_click() {
        let tired = [Event::TooTired { who: FighterId(0) }];
        for (pinned, why) in [(true, "you were too tired"), (false, "you were busy")] {
            let mut steps = pressed(&[
                (attacking(), false),
                (dodging(), pinned),
                (Command::default(), false),
            ]);
            steps[2].events = &tired;
            assert_eq!(nothing_because(&steps, 0), why, "pinned: {pinned}");
        }
    }

    /// Records `steps` steps of one against three, the person doing what `play`
    /// says. From step `dear` an attack costs more than anyone has.
    fn outnumbered(
        folder: &Path,
        seed: u64,
        steps: u32,
        dear: u32,
        play: impl Fn(u32) -> Command,
    ) -> Vec<(u32, Event)> {
        let mut book = LogBook::new(Some(folder.to_path_buf()));
        let scenario = by_name("one-v-three").unwrap();
        let mut world = World::new(&scenario, Tuning::default(), seed);
        let mut driver = Driver::new(&world, seed);
        driver.possessed = Some(FighterId(0));
        book.begin(&scenario, seed, &world.tuning);
        let mut seen = Vec::new();
        for step in 0..steps {
            if step == dear {
                world.tuning.quick.stamina = 2.0 * world.tuning.max_stamina;
            }
            let command = play(step);
            let mut events = Vec::new();
            driver.step(&mut world, command, &mut events);
            book.step(&world, Some(FighterId(0)), command, &events);
            seen.extend(events.into_iter().map(|e| (step, e)));
        }
        seen
    }

    #[test]
    fn space_pressed_while_pinned_is_not_told_as_the_dodge_taking_the_click() {
        let guarding = || Command {
            guard: true,
            ..Command::default()
        };
        // The first fight in which someone shoves a person who only guards.
        let (seed, pinned, scouted) = (1..50)
            .find_map(|seed| {
                let scouted = folder("pin-scout");
                let events = outnumbered(&scouted, seed, 900, u32::MAX, |_| guarding());
                let pinned = events.iter().find_map(|&(step, e)| {
                    matches!(e, Event::Pinned { who, .. } if who == FighterId(0)).then_some(step)
                });
                pinned.map(|step| (seed, step, scouted))
            })
            .unwrap();
        let told = folder("pin-space");
        outnumbered(&told, seed, pinned + 30, pinned + 1, |step| Command {
            attack_pressed: step == pinned + 1,
            dodge_pressed: step == pinned + 1,
            ..guarding()
        });
        let account = read(&latest(&told).unwrap()).unwrap();
        std::fs::remove_dir_all(scouted).unwrap();
        std::fs::remove_dir_all(told).unwrap();
        assert!(!account.contains("the dodge pressed"), "{account}");
        assert!(account.contains("you were too tired"), "{account}");
    }

    #[test]
    fn a_trigger_heavy_is_told_as_the_heavy_button() {
        let account = pad_account("trigger", Button::Heavy, 100.0);
        assert!(
            account.contains("attack: heavy button (right trigger) held 40 ms -> HEAVY, swung\n"),
            "{account}"
        );
        assert!(account.contains("On the controller"), "{account}");
    }

    #[test]
    fn a_trigger_with_no_stamina_for_a_heavy_says_so() {
        let account = pad_account("weak-trigger", Button::Heavy, 20.0);
        assert!(
            account.contains(
                "attack: heavy button (right trigger) held 40 ms -> quick, swung: too little \
                 stamina for a heavy"
            ),
            "{account}"
        );
    }

    #[test]
    fn a_bumper_attack_is_told_as_the_quick_button() {
        let account = pad_account("bumper", Button::Attack, 100.0);
        assert!(
            account.contains("attack: quick button (right bumper) held 40 ms -> quick, swung\n"),
            "{account}"
        );
    }

    #[test]
    fn a_bumper_is_not_told_as_making_a_held_click_heavy() {
        let folder = folder("held-and-bumped");
        let mut book = LogBook::new(Some(folder.clone()));
        let scenario = by_name("duel").unwrap();
        let mut world = World::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&world, 7);
        driver.possessed = Some(FighterId(0));
        book.begin(&scenario, 7, &world.tuning);
        book.button(1000, 0, Button::Attack, Device::Desk, true, false);
        for step in 0..90 {
            if step == 5 {
                book.button(1083, 5, Button::Attack, Device::Pad, true, false);
            }
            let command = Command {
                attack_pressed: step == 0 || step == 5,
                attack_held: step < 20,
                ..Command::default()
            };
            let mut events = Vec::new();
            driver.step(&mut world, command, &mut events);
            book.step(&world, Some(FighterId(0)), command, &events);
        }
        let account = read(&latest(&folder).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        assert!(
            account.contains("HEAVY, swung: still down when the quick wind-up ended"),
            "{account}"
        );
        assert!(
            account.contains("press: quick button (right bumper)"),
            "{account}"
        );
    }

    #[test]
    fn a_line_from_before_controllers_still_reads() {
        let old = "Button(ms:5,step:0,button:Attack,down:true,over_panel:false)\n";
        let lines = parse(old).unwrap();
        assert!(matches!(
            lines.first(),
            Some(Line::Button {
                device: Device::Desk,
                ..
            })
        ));
    }
    /// A file of one's own called `duel`, fought and logged, then edited.
    #[test]
    fn an_edited_file_does_not_change_an_old_logs_replay() {
        let folder = folder("edited");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("duel.ron");
        let text = |x: &str| {
            format!(
                "(version: 1, groups: [\
                 (id: \"a\", side: Blue, count: 1, at: (-{x}, 0.0)),\
                 (id: \"b\", side: Red, count: 1, at: ({x}, 0.0))])"
            )
        };
        std::fs::write(&path, text("1.0")).unwrap();
        let file = ScenarioFile::load(&path).unwrap();
        let mut session = Session::from_file(file, Tuning::default(), 7);
        let (mut world, mut driver) = session.restart();
        let mut book = LogBook::new(Some(folder.clone()));
        book.begin(&session.scenario, 7, &world.tuning);
        for _ in 0..120 {
            let mut events = Vec::new();
            driver.step(&mut world, Command::default(), &mut events);
            book.step(&world, None, Command::default(), &events);
        }
        book.end(&world, Why::Quit);
        std::fs::write(&path, text("5.0")).unwrap();
        let logged = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        let replayed = replay(&parse(&logged).unwrap()).unwrap();
        assert!(replayed.same, "the log replayed another fight");
        assert_eq!(replayed.world.state_hash(), world.state_hash());
    }

    /// Editing `content/scenarios/duel.ron` changes nothing here: the expected fight
    /// is written out, not read from the file.
    #[test]
    fn a_log_with_no_saved_lineup_replays_the_one_it_was_fought_with() {
        let then: Scenario = ron::from_str(
            "(name: \"duel\", spawns: [\
             (side: Blue, level: 1, ai_skill: 0.5, pos: (-3.0, 0.0), stands: false),\
             (side: Red, level: 1, ai_skill: 0.2, pos: (3.0, 0.0), stands: false)],\
             player: Some(0))",
        )
        .unwrap();
        let folder = folder("frozen");
        let mut book = LogBook::new(Some(folder.clone()));
        let mut world = World::new(&then, Tuning::default(), 7);
        let mut driver = Driver::new(&world, 7);
        book.begin(&then, 7, &world.tuning);
        for _ in 0..240 {
            let mut events = Vec::new();
            driver.step(&mut world, Command::default(), &mut events);
            book.step(&world, None, Command::default(), &events);
        }
        book.end(&world, Why::Quit);
        let logged = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
        let (_, rest) = logged.split_once('\n').unwrap();
        let tuning = ron::to_string(&Tuning::default()).unwrap();
        let old = format!("Start(scenario:\"duel\",seed:7,tuning:{tuning})\n{rest}");
        let replayed = replay(&parse(&old).unwrap()).unwrap();
        assert!(replayed.same, "the old log replayed another fight");
        assert_eq!(replayed.world.state_hash(), world.state_hash());
    }

    #[test]
    fn a_checkout_with_no_fights_says_so() {
        let why = latest(&folder("never-made")).unwrap_err();
        assert!(why.ends_with("no fight logs yet"), "{why}");
    }
}
