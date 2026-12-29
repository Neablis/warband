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
use sim::fighter::{AttackKind, FighterId};
use sim::scenario::by_name;
use sim::tuning::Tuning;
use sim::world::{STEPS_PER_SECOND, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    Attack,
    Guard,
    Dodge,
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
    },
    /// A button as the computer reported it, before the game made anything of it.
    Button {
        /// Since the program started.
        ms: u64,
        /// The next step the fight was to take.
        step: u32,
        button: Button,
        down: bool,
        over_panel: bool,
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
    scenario: String,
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
    pub fn begin(&mut self, scenario: &str, seed: u64, tuning: &Tuning) {
        self.fight = self.folder.is_some().then(|| Fight {
            scenario: scenario.to_owned(),
            seed,
            tuning: tuning.clone(),
            file: None,
            early: Vec::new(),
            ended: false,
        });
    }

    pub fn button(&mut self, ms: u64, step: u32, button: Button, down: bool, over_panel: bool) {
        let line = Line::Button {
            ms,
            step,
            button,
            down,
            over_panel,
        };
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
        match create(folder, &fight.scenario, fight.seed) {
            Ok(file) => {
                fight.file = Some(file);
                let start = Line::Start {
                    scenario: fight.scenario.clone(),
                    seed: fight.seed,
                    tuning: Box::new(fight.tuning.clone()),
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

/// A new file whose name sorts after those of earlier fights.
fn create(folder: &Path, scenario: &str, seed: u64) -> Result<File, String> {
    std::fs::create_dir_all(folder).map_err(|why| why.to_string())?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|why| why.to_string())?;
    // Two fights in one millisecond still get a file each.
    let mut at = now.as_millis();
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
    let entries = std::fs::read_dir(folder).map_err(|why| format!("{shown}: {why}"))?;
    entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "log"))
        .max()
        .ok_or_else(|| format!("{shown}: no fight logs yet"))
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
    hash: u64,
    /// Every step's events and the recorded end came out as written.
    same: bool,
}

fn replay(lines: &[Line]) -> Result<Replayed, String> {
    let Some(Line::Start {
        scenario,
        seed,
        tuning,
    }) = lines.first()
    else {
        return Err("does not begin with a fight".to_owned());
    };
    let scenario = by_name(scenario).ok_or_else(|| format!("no scenario `{scenario}`"))?;
    let mut world = World::new(&scenario, tuning.as_ref().clone(), *seed);
    let mut driver = Driver::new(&world, *seed);
    let mut same = true;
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
                same &= driver.step(&mut world, *command) == *events;
            }
            Line::End { hash, .. } => same &= *hash == world.state_hash(),
            Line::Start { .. } | Line::Button { .. } => {}
        }
    }
    Ok(Replayed {
        hash: world.state_hash(),
        same,
    })
}

struct Step<'a> {
    step: u32,
    possessed: Option<FighterId>,
    command: Command,
    events: &'a [Event],
    /// Steps of a quick's wind-up under the numbers in force.
    windup: u16,
}

struct Change {
    ms: u64,
    step: u32,
    button: Button,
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
    }) = lines.first()
    else {
        return Err("does not begin with a fight".to_owned());
    };
    let mut windup = tuning.quick.windup;
    let (mut steps, mut changes, mut end) = (Vec::new(), Vec::new(), None);
    let mut tuned = Vec::new();
    for line in lines {
        match line {
            Line::Start { .. } => {}
            Line::Tune { step, tuning } => {
                windup = tuning.quick.windup;
                tuned.push(*step);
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
            }),
            Line::Button {
                ms,
                step,
                button,
                down,
                over_panel,
            } => changes.push(Change {
                ms: *ms,
                step: *step,
                button: *button,
                down: *down,
                over_panel: *over_panel,
            }),
            Line::End { why, .. } => end = Some(*why),
        }
    }

    // Each entry is a step and what to say about it, sorted into order at the end.
    let mut told: Vec<(u32, String)> = tuned
        .into_iter()
        .map(|step| (step, "the tuning was changed".to_owned()))
        .collect();
    let mut answered = vec![false; steps.len()];
    let (mut quicks, mut heavies) = (0, 0);
    let mut fell = false;
    let mut played = false;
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
        played = true;
        for event in step.events {
            if let Event::WindUpStarted {
                who,
                kind: AttackKind::Quick,
            } = *event
                && who == you
            {
                let press = (0..=at)
                    .rev()
                    .find(|&i| steps.get(i).is_some_and(|s| s.command.attack_pressed));
                if let Some(seen) = press.and_then(|p| answered.get_mut(p)) {
                    *seen = true;
                }
                let (kind, said) = attack(&steps, &changes, you, at, press);
                match kind {
                    AttackKind::Quick => quicks += 1,
                    AttackKind::Heavy => heavies += 1,
                }
                told.push((step.step, said));
            }
            if let Some(said) = blow(event, you) {
                told.push((step.step, said));
            }
            fell |= matches!(*event, Event::Fell { who, .. } if who == you);
        }
    }
    for (at, step) in steps.iter().enumerate() {
        if step.possessed.is_none()
            || !step.command.attack_pressed
            || answered.get(at) != Some(&false)
        {
            continue;
        }
        let tired = step
            .events
            .iter()
            .any(|e| matches!(*e, Event::TooTired { who } if Some(who) == step.possessed));
        let why = if tired {
            "you were too tired"
        } else {
            "you were busy"
        };
        let held = held(&steps, &changes, at);
        told.push((
            step.step,
            format!("click: {held} -> started nothing, {why}"),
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
    let quick = tuning.quick.windup;
    // Writing into a `String` cannot fail.
    writeln!(
        out,
        "{scenario}, seed {seed}: {last} steps ({}), {replay_says}, state {:016x}\n\
         A click still down when the quick wind-up ends ({quick} steps, {} ms) is a heavy.\n\
         Attacks: {quicks} quick, {heavies} heavy.\n",
        seconds(last),
        replayed.hash,
        millis(quick),
    )
    .map_err(|why| why.to_string())?;
    for (step, said) in told {
        writeln!(out, "{:>8}  step {step:<6} {said}", seconds(step))
            .map_err(|why| why.to_string())?;
    }
    let ended = match end {
        Some(Why::Over) if fell => "you fell",
        Some(Why::Over) if played => "you won",
        Some(Why::Over) => "one side had no one left",
        Some(Why::Restarted) => "restarted before it was over",
        Some(Why::Quit) => "the sandbox was closed before it was over",
        None => "the log stops here: the sandbox was closed, or is still running",
    };
    writeln!(out, "\nEnded: {ended}").map_err(|why| why.to_string())?;
    Ok(out)
}

fn seconds(step: u32) -> String {
    format!("{:.2} s", f64::from(step) / f64::from(STEPS_PER_SECOND))
}

fn millis(steps: u16) -> u32 {
    u32::from(steps) * 1000 / u32::from(STEPS_PER_SECOND)
}

/// How long the click taken at step `at` was held.
fn held(steps: &[Step], changes: &[Change], at: usize) -> String {
    let count = steps
        .iter()
        .skip(at)
        .take_while(|s| s.command.attack_held)
        .count();
    let Some(step) = steps.get(at).map(|s| s.step) else {
        return "held for an unknown time".to_owned();
    };
    let ours = |c: &Change| c.button == Button::Attack && !c.over_panel;
    let down = changes
        .iter()
        .rposition(|c| ours(c) && c.down && c.step <= step);
    let time = down.and_then(|d| {
        let from = changes.get(d)?.ms;
        let up = changes
            .iter()
            .skip(d + 1)
            .find(|c| c.button == Button::Attack && !c.down)?;
        Some(up.ms.saturating_sub(from))
    });
    match time {
        Some(ms) => format!("button held {ms} ms ({count} steps)"),
        None => format!("button held {count} steps (no release recorded)"),
    }
}

/// What became of the attack begun at step `at`, and the click that asked for it.
fn attack(
    steps: &[Step],
    changes: &[Change],
    you: FighterId,
    at: usize,
    press: Option<usize>,
) -> (AttackKind, String) {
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
                _ => {}
            }
        }
    }
    let name = match kind {
        AttackKind::Quick => "quick",
        AttackKind::Heavy => "HEAVY",
    };
    let Some(press) = press else {
        return (kind, format!("attack: no click recorded -> {name}, {fate}"));
    };
    let why = match turned {
        Some(turned) => {
            let let_go = steps
                .iter()
                .take(turned + 1)
                .skip(press)
                .any(|s| !s.command.attack_held);
            if let_go {
                ": let go, but a later click was down when the quick wind-up ended"
            } else {
                ": still down when the quick wind-up ended"
            }
        }
        // Held to the end of the wind-up and still a quick: it could not pay.
        None if steps
            .get(at + usize::from(steps.get(at).map_or(0, |s| s.windup)))
            .is_some_and(|s| s.command.attack_held && fate == "swung") =>
        {
            ": held, but too little stamina for a heavy"
        }
        None => "",
    };
    let held = held(steps, changes, press);
    (kind, format!("attack: {held} -> {name}, {fate}{why}"))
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
        Event::WindUpStarted { .. }
        | Event::Swung { .. }
        | Event::Hurt { .. }
        | Event::Staggered { .. }
        | Event::Fell { .. }
        | Event::TooTired { .. }
        | Event::Blocked { .. }
        | Event::GuardBroke { .. }
        | Event::Dodged { .. }
        | Event::Feinted { .. } => None,
    }
}

fn kind_name(kind: AttackKind) -> &'static str {
    match kind {
        AttackKind::Quick => "quick",
        AttackKind::Heavy => "heavy",
    }
}

/// What the target was doing.
fn doing(caught: Caught) -> &'static str {
    match caught {
        Caught::Open => "open and facing it",
        Caught::FromBehind => "from behind",
        Caught::WindingUp(AttackKind::Quick) => "while winding up a quick",
        Caught::WindingUp(AttackKind::Heavy) => "while winding up a heavy",
        Caught::Swinging => "while swinging",
        Caught::Recovering => "while recovering",
        Caught::Staggered => "while staggered",
        Caught::DodgingLate => "late in a dodge",
        Caught::GuardBroken => "with the guard broken",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of this test's own.
    fn folder(test: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("warband-log-{test}-{}", std::process::id()));
        if path.exists() {
            std::fs::remove_dir_all(&path).unwrap();
        }
        path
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
        book.begin("duel", 7, &world.tuning);
        for step in 0..steps {
            change(step, &mut world.tuning);
            let command = play(step);
            let possessed = driver.possessed;
            let events = driver.step(&mut world, command);
            book.step(&world, possessed, command, &events);
        }
        world
    }

    /// A click down at step `from` and let go at step `to`.
    fn click(step: u32, from: u32, to: u32) -> Command {
        Command {
            attack_pressed: step == from,
            attack_held: step >= from && step < to,
            ..Command::default()
        }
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
            replayed.hash,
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
        book.begin("duel", 7, &scenario_tuning);
        book.button(1000, 0, Button::Attack, true, false);
        let held = |step| click(step, 0, 20);
        // `record` begins afresh, so the button lines go in around it.
        let world = {
            let scenario = by_name("duel").unwrap();
            let mut world = World::new(&scenario, scenario_tuning, 7);
            let mut driver = Driver::new(&world, 7);
            driver.possessed = Some(FighterId(0));
            for step in 0..90 {
                if step == 20 {
                    book.button(1333, 20, Button::Attack, false, false);
                }
                let events = driver.step(&mut world, held(step));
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
}
