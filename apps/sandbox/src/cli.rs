//! Starting the program: what it was asked for on the command line, loading
//! the fight, and the `log` subcommand.

use std::path::{Path, PathBuf};

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{EguiPlugin, EguiPreUpdateSet, EguiPrimaryContextPass};
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use view::ambience::Ambience;
use view::draw::canopy::CanopyFade;
use view::music::Playlist;
use view::sound::Bank;
use view::{SimState, ViewPlugin};

use crate::editor::{Draft, Watch};
use crate::log::LogBook;
use crate::many::Many;
use crate::session::{Gate, Session};
use crate::shot::{self, Shot};
use crate::{
    AMBIENCE, DebugMode, FallLine, Game, LOGS, Logs, MUSIC, SCENARIOS, SEED, SHOT_RUN, SOUNDS,
    Scenarios, TABS, TUNING, Tab, Waiting, log, no_tab_focus, panel_system,
};

/// What the program was started with.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Args {
    pub(crate) scenario: Option<String>,
    pub(crate) shot: Option<Shot>,
    pub(crate) tab: Tab,
    /// `--debug`: the fine-tuned controls. Asking for a fine-tuned
    /// tab with `--panel` implies it, so a picture of one needs no
    /// second flag.
    pub(crate) debug: bool,
    /// `--canopy-fade auto|full|off`: how the forest canopy over
    /// the fighters is paid for in a big battle.
    pub(crate) canopy: CanopyFade,
}

pub(crate) fn arguments(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = args.into_iter();
    let mut read = Args::default();
    let mut picture = None;
    let mut step = None;
    let mut every = None;
    let mut count = None;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--debug" => read.debug = true,
            "--canopy-fade" => {
                let given = value()?;
                read.canopy = CanopyFade::from_label(&given)
                    .ok_or_else(|| format!("--canopy-fade {given}: auto, full or off"))?;
            }
            "--shot" => picture = Some(PathBuf::from(value()?)),
            "--at-step" => {
                let given = value()?;
                let number = given.parse();
                step = Some(number.map_err(|_| format!("--at-step {given}: not a step"))?);
            }
            "--shot-every" | "--shot-count" => {
                let given = value()?;
                let number: u32 = given
                    .parse()
                    .map_err(|_| format!("{arg} {given}: not a number"))?;
                if number == 0 {
                    return Err(format!("{arg} {given}: at least one"));
                }
                if arg == "--shot-every" {
                    every = Some(number);
                } else {
                    count = Some(number);
                }
            }
            "--panel" => {
                let given = value()?;
                let tab = TABS.iter().find(|(_, name, _)| *name == given);
                read.tab = tab
                    .ok_or_else(|| {
                        format!("--panel {given}: controls, editor, run-many or tuning")
                    })?
                    .0;
                if read.tab != Tab::Controls {
                    read.debug = true;
                }
            }
            _ if arg.starts_with('-') || read.scenario.is_some() => {
                return Err(format!("{arg}: not understood"));
            }
            _ => read.scenario = Some(arg),
        }
    }
    if picture.is_none() && (step.is_some() || every.is_some() || count.is_some()) {
        return Err("--at-step, --shot-every and --shot-count go with --shot".to_owned());
    }
    read.shot = picture.map(|path| Shot {
        path,
        step: step.unwrap_or(0),
        every: every.unwrap_or(12),
        count: count.unwrap_or(1),
        taken: 0,
        waiting: false,
    });
    Ok(read)
}

pub(crate) fn run() -> AppExit {
    let mut args = std::env::args().skip(1).peekable();
    if args.next_if(|first| first == "log").is_some() {
        return tell(args.next().map(PathBuf::from));
    }
    let ready = arguments(args).and_then(|args| {
        if let Some(shot) = &args.shot {
            shot::clear(shot)?;
        }
        let session = load(args.scenario.clone())?;
        Ok((args, session))
    });
    let (args, mut session) = match ready {
        Ok(ready) => ready,
        Err(message) => {
            eprintln!("{message}");
            return AppExit::error();
        }
    };
    let scenarios = Scenarios::of(Path::new(SCENARIOS));
    let (draft, watch) = editing(&session, &scenarios, args.scenario.as_deref());
    let (world, mut driver) = session.restart();
    // A command battle named on the command line opens for
    // planning exactly as one picked in the panel does. A picture
    // is not planned: its fight runs to the asked-for step.
    if args.shot.is_none() {
        session.begin_planning(&mut driver);
    }
    let mut many = Many::default();
    // A picture of the Run many tab is of a run: nobody is there to press it.
    if args.shot.is_some() && args.tab == Tab::RunMany {
        many.start(draft.pruned(), session.tuning.clone(), SHOT_RUN);
    }
    // A picture is not a fight anyone played.
    let folder = args.shot.is_none().then(|| PathBuf::from(LOGS));
    let mut logs = LogBook::new(folder);
    logs.begin(&session.scenario, session.seed, &world.tuning);
    // Nobody hears a picture.
    let heard = args.shot.is_none();
    let playlist = heard.then(|| or_silence("music", Playlist::load(Path::new(MUSIC))));
    let ambience = heard.then(|| or_silence("ambience", Ambience::load(Path::new(AMBIENCE))));
    let bank = heard.then(|| or_silence("recorded blows", Bank::load(Path::new(SOUNDS))));
    let mut app = App::new();
    if let Some(shot) = args.shot {
        // As though a window in front had been pressed.
        let mut gate = Gate::default();
        gate.frame(true, false);
        gate.frame(true, true);
        app.insert_resource(shot).insert_resource(Waiting(gate));
    }
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Warband Sandbox".into(),
                    resolution: (1280, 720).into(),
                    ..default()
                }),
                ..default()
            })
            .set(ImagePlugin::default_nearest()),
    )
    .add_plugins((EguiPlugin::default(), ViewPlugin))
    .insert_resource(SimState {
        world,
        driver,
        events: Vec::new(),
    })
    .insert_resource(Game(session))
    .insert_resource(Logs(logs))
    .insert_resource(scenarios)
    .insert_resource(draft)
    .insert_resource(watch)
    .insert_resource(args.tab)
    .insert_resource(DebugMode(args.debug))
    .insert_resource(args.canopy)
    .insert_resource(many)
    .insert_resource(playlist.unwrap_or_default())
    .insert_resource(ambience.unwrap_or_default())
    .insert_resource(bank.unwrap_or_default())
    .init_resource::<FallLine>()
    .add_plugins(crate::fight)
    .add_systems(
        PreUpdate,
        no_tab_focus
            .after(EguiPreUpdateSet::ProcessInput)
            .before(EguiPreUpdateSet::BeginPass),
    )
    .add_systems(EguiPrimaryContextPass, panel_system)
    .run()
}

/// A fight goes on without sounds that will not load.
fn or_silence<T: Default>(what: &str, loaded: Result<T, String>) -> T {
    loaded.unwrap_or_else(|why| {
        eprintln!("no {what}: {why}");
        T::default()
    })
}

pub(crate) fn load(scenario: Option<String>) -> Result<Session, String> {
    let name = scenario.unwrap_or_else(|| "duel".to_owned());
    let file = ScenarioFile::find(Path::new(SCENARIOS), &name)?;
    let text = std::fs::read_to_string(TUNING).map_err(|e| format!("{TUNING}: {e}"))?;
    let tuning = Tuning::from_ron(&text).map_err(|e| format!("{TUNING}: {e}"))?;
    Ok(Session::from_file(file, tuning, SEED))
}

/// The editor holding what `session` plays, and the watch on its file.
pub(crate) fn editing(
    session: &Session,
    scenarios: &Scenarios,
    wanted: Option<&str>,
) -> (Draft, Watch) {
    let name = session.scenario.name.clone();
    let path = match wanted {
        Some(path) if path.ends_with(".ron") => PathBuf::from(path),
        _ => scenarios.path(&name),
    };
    let file = ScenarioFile::load(&path)
        .ok()
        .or_else(|| scenarios.offered.iter().find(|f| f.name == name).cloned());
    let mut watch = Watch::default();
    watch.follow(path.clone());
    // `load` read this file a moment ago, so only a change since then loses it.
    let file = file.unwrap_or_else(|| ScenarioFile {
        name,
        version: 1,
        terrain: Default::default(),
        groups: Vec::new(),
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
        player_policy: Default::default(),
    });
    (Draft::of(file, path), watch)
}

/// The files of `folder` with someone to control: one with no one is for tests and
/// `batch`. A file that will not load is said in the terminal and left out.
pub(crate) fn offered(folder: &Path) -> Vec<ScenarioFile> {
    let files = ScenarioFile::load_folder(folder).unwrap_or_else(|why| vec![Err(why)]);
    files
        .into_iter()
        .filter_map(|file| file.inspect_err(|why| eprintln!("{why}")).ok())
        .filter(|file| file.player.is_some())
        .collect()
}

/// Prints the account of one fight's log.
pub(crate) fn tell(path: Option<PathBuf>) -> AppExit {
    let account = match path {
        Some(path) => log::read(&path),
        None => log::latest(Path::new(LOGS)).and_then(|path| log::read(&path)),
    };
    match account {
        Ok(account) => {
            println!("{account}");
            AppExit::Success
        }
        Err(message) => {
            eprintln!("{message}");
            AppExit::error()
        }
    }
}
