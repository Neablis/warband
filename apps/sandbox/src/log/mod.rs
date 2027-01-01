//! One file for each fight, and the readable account of one. No Bevy types.
//!
//! A file is one RON record to a line, each written as it happens, so a fight
//! that is closed or crashes halfway keeps everything up to that moment.

use std::fs::{File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sim::casualties::{GivenOrder, SoldierRecord};
use sim::combat::Event;
use sim::command::Command;
use sim::fighter::FighterId;
use sim::scenario::Scenario;
use sim::tuning::Tuning;
use sim::world::World;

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
pub(super) enum Line {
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
    /// An order to a squad that came with no command: from the command seat, a
    /// placement before the battle, or an AI commander.
    Order {
        /// The step it was given before.
        step: u32,
        given: GivenOrder,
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
        /// What had become of every soldier. Older logs leave it out.
        #[serde(default)]
        soldiers: Vec<SoldierRecord>,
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
    /// How many of the world's given orders are written down.
    orders: usize,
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
            orders: 0,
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
        // Given before the step was taken, so written before it.
        let given = self.fight.as_mut().map_or(&[][..], |fight| {
            let all = world.given_orders();
            let new = all.get(fight.orders..).unwrap_or_default();
            fight.orders = all.len();
            new
        });
        for &given in given {
            self.write(&Line::Order { step, given });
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
            soldiers: world.soldier_records(),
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
mod muster;
mod narrate;
mod replay;

use narrate::account;

#[cfg(test)]
mod tests;
