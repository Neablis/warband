//! The permanent testing program: `cargo run -p sandbox -- [scenario]`, where the
//! scenario is a name in `content/scenarios/` or a path to a `.ron` file.
//!
//! `--panel controls|editor|run-many` picks the left window's tab, and
//! `--shot <png> --at-step <n>` takes a picture of that step and leaves.
//!
//! Every fight is written to `fight-logs/`; `cargo run -p sandbox -- log [file]`
//! gives a readable account of one, by default the latest.

mod controls;
mod editor;
mod log;
mod many;
mod session;
mod shot;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::app::{RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{
    EguiContexts, EguiInput, EguiPlugin, EguiPreUpdateSet, EguiPrimaryContextPass, egui,
};
use sim::combat::Event;
use sim::command::Command;
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::tuning::{Field, Tuning};
use view::feel::{FeelSettings, Flashes, Impact};
use view::input::{InputLatch, PointerOverPanel};
use view::overlay::Overlays;
use view::report::fall_line;
use view::{Blend, Gathering, SimState, Stepping, ViewPlugin};

use editor::{Asked, Draft, Watch};
use log::{LogBook, Why};
use many::Many;
use session::{Gate, SPEEDS, Session};
use shot::Shot;

/// Where the numbers are, however the program is started.
const TUNING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/tuning.ron");
/// Where the scenario files are, however the program is started.
const SCENARIOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
/// Where the fight logs go, however the program is started.
const LOGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fight-logs");
const SEED: u64 = 1;
/// The seeds fought for a picture of the Run many tab.
const SHOT_RUN: u32 = 400;
/// Drawn frames the frame-time readout looks back over: two seconds at 60 a second.
const FRAMES_TOLD: usize = 120;
/// How wide the left window's tabs and their contents are.
const LEFT_WIDTH: f32 = 320.0;
/// How often the file in play is looked at for a change.
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// What is shown while the fight is held for a controller that dropped out.
const PAD_LOST: &str = "The controller disconnected. A button or key goes on with the fight.";

#[derive(Resource)]
struct Game(Session);

#[derive(Resource)]
struct Logs(LogBook);

/// Where scenarios are saved, and those the panel offers from there.
#[derive(Resource)]
struct Scenarios {
    folder: PathBuf,
    offered: Vec<ScenarioFile>,
}

impl Scenarios {
    fn of(folder: &Path) -> Scenarios {
        Scenarios {
            folder: folder.to_owned(),
            offered: offered(folder),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.ron"))
    }
}

/// The left window's tabs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
enum Tab {
    #[default]
    Controls,
    Editor,
    RunMany,
}

/// Each tab, as `--panel` names it and as it is labelled.
const TABS: [(Tab, &str, &str); 3] = [
    (Tab::Controls, "controls", "Controls"),
    (Tab::Editor, "editor", "Editor"),
    (Tab::RunMany, "run-many", "Run many"),
];

/// What the program was started with.
#[derive(Debug, Default, PartialEq)]
struct Args {
    scenario: Option<String>,
    shot: Option<Shot>,
    tab: Tab,
}

fn arguments(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut args = args.into_iter();
    let mut read = Args::default();
    let mut picture = None;
    let mut step = None;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--shot" => picture = Some(PathBuf::from(value()?)),
            "--at-step" => {
                let given = value()?;
                let number = given.parse();
                step = Some(number.map_err(|_| format!("--at-step {given}: not a step"))?);
            }
            "--panel" => {
                let given = value()?;
                let tab = TABS.iter().find(|(_, name, _)| *name == given);
                read.tab = tab
                    .ok_or_else(|| format!("--panel {given}: controls, editor or run-many"))?
                    .0;
            }
            _ if arg.starts_with('-') || read.scenario.is_some() => {
                return Err(format!("{arg}: not understood"));
            }
            _ => read.scenario = Some(arg),
        }
    }
    if picture.is_none() && step.is_some() {
        return Err("--at-step goes with --shot".to_owned());
    }
    read.shot = picture.map(|path| Shot {
        path,
        step: step.unwrap_or(0),
    });
    Ok(read)
}

/// How long the latest frames took.
#[derive(Default)]
struct FrameTimes(VecDeque<Duration>);

impl FrameTimes {
    fn add(&mut self, frame: Duration) {
        if self.0.len() >= FRAMES_TOLD {
            self.0.pop_front();
        }
        self.0.push_back(frame);
    }

    fn told(&self) -> String {
        let total: Duration = self.0.iter().sum();
        let worst = self.0.iter().max().copied().unwrap_or_default();
        let mean = total.as_secs_f64() / self.0.len().max(1) as f64;
        if mean <= 0.0 {
            return "Frame: -".to_owned();
        }
        format!(
            "Frame: {:.1} ms ({:.0} a second), worst {:.1} ms",
            mean * 1000.0,
            1.0 / mean,
            worst.as_secs_f64() * 1000.0
        )
    }
}

/// The line shown once the person's fighter has fallen.
#[derive(Resource, Default)]
struct FallLine(Option<String>);

#[derive(Resource, Default)]
struct Waiting(Gate);

/// A panel is being typed in, so the keys are its and not the fight's.
#[derive(Resource, Default)]
struct Typing(bool);

/// Whether the paused character examine panel shows. On by default:
/// pausing is how you look at who you are holding. C toggles it.
#[derive(Resource)]
struct ExamineShown(bool);

impl Default for ExamineShown {
    fn default() -> Self {
        ExamineShown(true)
    }
}

/// Keys that belong to the computer, such as those of Cmd-Tab, and the
/// sandbox's own, which do their one job and do not start the fight.
const NOT_A_START: [KeyCode; 18] = [
    KeyCode::KeyR,
    KeyCode::KeyT,
    KeyCode::KeyP,
    KeyCode::KeyN,
    KeyCode::KeyV,
    KeyCode::KeyO,
    KeyCode::KeyC,
    KeyCode::Minus,
    KeyCode::Equal,
    KeyCode::Tab,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

/// The controller's own buttons that do not start the fight: Menu, which fights
/// again, the Xbox button, which is the computer's, and the d-pad's zoom.
const PAD_NOT_A_START: [GamepadButton; 4] = [
    GamepadButton::Start,
    GamepadButton::Mode,
    GamepadButton::DPadUp,
    GamepadButton::DPadDown,
];

fn main() -> AppExit {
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
    let (world, driver) = session.restart();
    let mut many = Many::default();
    // A picture of the Run many tab is of a run: nobody is there to press it.
    if args.shot.is_some() && args.tab == Tab::RunMany {
        many.start(draft.pruned(), session.tuning.clone(), SHOT_RUN);
    }
    // A picture is not a fight anyone played.
    let folder = args.shot.is_none().then(|| PathBuf::from(LOGS));
    let mut logs = LogBook::new(folder);
    logs.begin(&session.scenario, session.seed, &world.tuning);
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
    .insert_resource(many)
    .init_resource::<FallLine>()
    .add_plugins(fight)
    .add_systems(
        PreUpdate,
        no_tab_focus
            .after(EguiPreUpdateSet::ProcessInput)
            .before(EguiPreUpdateSet::BeginPass),
    )
    .add_systems(EguiPrimaryContextPass, panel)
    .run()
}

/// The systems that run the fight.
fn fight(app: &mut App) {
    app.init_resource::<Waiting>()
        .init_resource::<Typing>()
        .init_resource::<ExamineShown>()
        .init_resource::<Many>()
        .add_systems(
            PreUpdate,
            (
                typing_is_not_play,
                log_buttons.run_if(not(resource_exists::<Shot>)),
                pad_lost.run_if(not(resource_exists::<Shot>)),
            )
                .chain()
                .after(InputSystems)
                .before(Gathering),
        )
        .add_systems(
            RunFixedMainLoop,
            hold.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
                .run_if(not(resource_exists::<Shot>)),
        )
        .add_systems(
            Update,
            (
                (hotkeys, watch_the_file).run_if(not(resource_exists::<Shot>)),
                take_up_a_run,
                shot::take.run_if(resource_exists::<Shot>),
            ),
        )
        .add_systems(FixedUpdate, step.in_set(Stepping))
        .add_systems(Last, log_the_quit);
}

fn load(scenario: Option<String>) -> Result<Session, String> {
    let name = scenario.unwrap_or_else(|| "duel".to_owned());
    let file = ScenarioFile::find(Path::new(SCENARIOS), &name)?;
    let text = std::fs::read_to_string(TUNING).map_err(|e| format!("{TUNING}: {e}"))?;
    let tuning = Tuning::from_ron(&text).map_err(|e| format!("{TUNING}: {e}"))?;
    Ok(Session::from_file(file, tuning, SEED))
}

/// The editor holding what `session` plays, and the watch on its file.
fn editing(session: &Session, scenarios: &Scenarios, wanted: Option<&str>) -> (Draft, Watch) {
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
        player_policy: Default::default(),
    });
    (Draft::of(file, path), watch)
}

/// The files of `folder` with someone to control: one with no one is for tests and
/// `batch`. A file that will not load is said in the terminal and left out.
fn offered(folder: &Path) -> Vec<ScenarioFile> {
    let files = ScenarioFile::load_folder(folder).unwrap_or_else(|why| vec![Err(why)]);
    files
        .into_iter()
        .filter_map(|file| file.inspect_err(|why| eprintln!("{why}")).ok())
        .filter(|file| file.player.is_some())
        .collect()
}

/// Prints the account of one fight's log.
fn tell(path: Option<PathBuf>) -> AppExit {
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

/// Writes down each press and release as the computer reports it, with its time.
fn log_buttons(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    time: Res<Time<Real>>,
    sim: Res<SimState>,
    over_panel: Res<PointerOverPanel>,
    mut logs: ResMut<Logs>,
) {
    let desk = |button, pressed, released, over_panel| {
        (button, log::Device::Desk, pressed, released, over_panel)
    };
    let pad = |button, on: GamepadButton| {
        let pressed = pads.iter().any(|p| p.just_pressed(on));
        let released = pads.iter().any(|p| p.just_released(on));
        (button, log::Device::Pad, pressed, released, false)
    };
    let changes = [
        desk(
            log::Button::Attack,
            mouse.just_pressed(MouseButton::Left),
            mouse.just_released(MouseButton::Left),
            over_panel.0,
        ),
        desk(
            log::Button::Guard,
            mouse.just_pressed(MouseButton::Right),
            mouse.just_released(MouseButton::Right),
            over_panel.0,
        ),
        desk(
            log::Button::Dodge,
            keys.just_pressed(KeyCode::Space),
            keys.just_released(KeyCode::Space),
            false,
        ),
        desk(
            log::Button::Shove,
            keys.just_pressed(KeyCode::KeyF),
            keys.just_released(KeyCode::KeyF),
            false,
        ),
        pad(log::Button::Attack, GamepadButton::RightTrigger),
        pad(log::Button::Heavy, GamepadButton::RightTrigger2),
        pad(log::Button::Guard, GamepadButton::LeftTrigger),
        pad(log::Button::Dodge, GamepadButton::South),
        pad(log::Button::Shove, GamepadButton::West),
    ];
    let ms = since_start(&time);
    for (button, device, pressed, released, over_panel) in changes {
        // A tap within one frame is both, the press first.
        for (happened, down) in [(pressed, true), (released, false)] {
            if happened {
                let step = sim.world.tick;
                logs.0.button(ms, step, button, device, down, over_panel);
            }
        }
    }
}

/// Since the program started.
fn since_start(time: &Time<Real>) -> u64 {
    u64::try_from(time.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Holds the fight when the controller in use drops out, and writes that down:
/// its buttons read as let go, so the fighter would stand there unguarded.
fn pad_lost(
    mut removed: RemovedComponents<Gamepad>,
    time: Res<Time<Real>>,
    sim: Res<SimState>,
    mut game: ResMut<Game>,
    mut waiting: ResMut<Waiting>,
    mut latch: ResMut<InputLatch>,
    mut logs: ResMut<Logs>,
) {
    // Read them all even when nothing is done, so none is found again later.
    if removed.read().count() == 0 || !latch.on_pad() {
        return;
    }
    latch.swallow();
    waiting.0.restart();
    game.0.message = Some(PAD_LOST.to_owned());
    logs.0.pad_lost(since_start(&time), sim.world.tick);
}

fn log_the_quit(mut exits: MessageReader<AppExit>, sim: Res<SimState>, mut logs: ResMut<Logs>) {
    if exits.read().next().is_some() {
        logs.0.end(&sim.world, Why::Quit);
    }
}

fn typing_is_not_play(typing: Res<Typing>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    if typing.0 {
        keys.reset_all();
    }
}

/// Tab changes fighter. Left to egui it would also walk the focus through the
/// panel, where Space presses whatever has it.
fn no_tab_focus(mut inputs: Query<&mut EguiInput>) {
    for mut input in &mut inputs {
        input.events.retain(|event| {
            !matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Tab,
                    ..
                }
            )
        });
    }
}

/// Starts the fight on the first press and stops it while the window is away.
fn hold(
    (keys, mouse, pads): (
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Query<&Gamepad>,
    ),
    window: Single<&Window, With<PrimaryWindow>>,
    over_panel: Res<PointerOverPanel>,
    mut waiting: ResMut<Waiting>,
    mut latch: ResMut<InputLatch>,
    mut time: ResMut<Time<Virtual>>,
    mut game: ResMut<Game>,
) {
    let key = keys.get_just_pressed().any(|k| !NOT_A_START.contains(k));
    let click = !over_panel.0 && mouse.get_just_pressed().next().is_some();
    let button = pads
        .iter()
        .any(|p| p.get_just_pressed().any(|b| !PAD_NOT_A_START.contains(b)));
    if waiting.0.frame(window.focused, key || click || button) {
        // Starting is all that the first press does.
        latch.swallow();
        game.0.message.take_if(|said| said == PAD_LOST);
    }
    // Stopping the clock also stops flashes, and the blend between steps.
    if waiting.0.runs() {
        time.unpause();
    } else {
        time.pause();
    }
}

/// What a step leaves to be read afterwards.
#[derive(SystemParam)]
struct Records<'w> {
    fallen: ResMut<'w, FallLine>,
    logs: ResMut<'w, Logs>,
    /// Set when the fight is only being played up to a picture.
    shot: Option<Res<'w, Shot>>,
}

fn step(
    waiting: Res<Waiting>,
    mut game: ResMut<Game>,
    mut sim: ResMut<SimState>,
    mut latch: ResMut<InputLatch>,
    mut records: Records,
    mut blend: ResMut<Blend>,
    mut impact: ResMut<Impact>,
) {
    let SimState {
        world,
        driver,
        events,
    } = &mut *sim;
    events.clear();
    // The clock stops a frame late, so a step can still come due.
    if !waiting.0.runs() {
        return;
    }
    game.0.hold_still(std::mem::take(&mut impact.pause_frames));
    for _ in 0..game.0.steps_this_tick() {
        if records.shot.as_ref().is_some_and(|s| world.tick >= s.step) {
            break;
        }
        // A held fight takes no command, so a press waits for the next step.
        let mut command = latch.take();
        // In a picture's fight nobody is at the controls, whatever is touched.
        if records.shot.is_some() {
            command = Command::default();
        }
        let playing = driver.possessed;
        impact.player = playing;
        events.clear();
        driver.step(world, command, events);
        latch.settle(playing.and_then(|you| world.fighters.iter().find(|f| f.id == you)));
        records.logs.0.step(world, playing, command, events);
        if let Some(complaint) = records.logs.0.take_complaint() {
            game.0.message = Some(complaint);
        }
        if game.0.after_step(world, driver) {
            // Nothing said about the old body is about the new one.
            records.fallen.0 = None;
        }
        if playing.is_some() && driver.possessed.is_none() {
            // What is held as a body falls is not the next one's. What is pressed
            // while waiting to wake is.
            latch.let_go();
        }
        for event in events.iter() {
            if let Event::Fell {
                who, kind, caught, ..
            } = *event
                && Some(who) == playing
            {
                records.fallen.0 = Some(fall_line(kind, caught));
            }
        }
    }
    let (since, per_tick) = match records.shot {
        // Drawn exactly as the step left it.
        Some(_) => (1.0, 0.0),
        None => game.0.blend(),
    };
    *blend = Blend { since, per_tick };
}

/// Everything the keys and the panel can ask for.
enum Action {
    Restart,
    NewSeed,
    Seed(u64),
    Scenario(ScenarioFile),
    Pause,
    Step,
    Slower,
    Faster,
    Speed(f32),
    NextFighter,
    Watch,
    WakeAsAlly(bool),
    Overlays,
    Examine,
    Tune(Tuning),
    Save,
    Reload,
    Reset,
    Feel(FeelSettings),
    /// Fight what is in the editor, saved or not.
    PlayDraft,
    SaveDraft(String),
    DiscardDraft,
    /// Fight this many seeds of the editor's draft, with the sliders.
    Run(u32),
    CancelRun,
    /// Start the last run's fight of `seed`, playing in it or only watching.
    Load {
        seed: u64,
        watch: bool,
    },
}

/// What an `Action` can change.
#[derive(SystemParam)]
struct Stage<'w> {
    game: ResMut<'w, Game>,
    sim: ResMut<'w, SimState>,
    fallen: ResMut<'w, FallLine>,
    flashes: ResMut<'w, Flashes>,
    impact: ResMut<'w, Impact>,
    feel: ResMut<'w, FeelSettings>,
    waiting: ResMut<'w, Waiting>,
    latch: ResMut<'w, InputLatch>,
    overlays: ResMut<'w, Overlays>,
    examine: ResMut<'w, ExamineShown>,
    blend: ResMut<'w, Blend>,
    logs: ResMut<'w, Logs>,
    scenarios: ResMut<'w, Scenarios>,
    draft: ResMut<'w, Draft>,
    watch: ResMut<'w, Watch>,
    many: ResMut<'w, Many>,
}

impl Stage<'_> {
    fn act(&mut self, action: Action) {
        let session = &mut self.game.0;
        match action {
            Action::Restart => self.start_again(),
            Action::NewSeed => {
                session.seed = session.seed.wrapping_add(1);
                self.start_again();
            }
            Action::Seed(seed) => {
                session.seed = seed;
                self.start_again();
            }
            Action::Scenario(file) => {
                if self.draft.dirty() {
                    self.draft.error = Some(self.unsaved());
                    return;
                }
                // The offered copy is as old as the list: the file is looked at
                // now, and that copy is played only if it will not load.
                let path = self.scenarios.path(&file.name);
                self.watch.take_up(path.clone());
                let file = self.watch.poll().and_then(Result::ok).unwrap_or(file);
                *self.draft = Draft::of(file.clone(), path);
                self.game.0.choose(file);
                self.start_again();
            }
            Action::PlayDraft => {
                let file = self.draft.pruned();
                match file.validate() {
                    Ok(()) => {
                        self.draft.error = None;
                        session.choose(file);
                        self.start_again();
                    }
                    Err(why) => self.draft.error = Some(why),
                }
            }
            Action::SaveDraft(name) => match self.draft.save(&self.scenarios.folder, &name) {
                Ok(path) => self.saved(path),
                Err(why) => self.draft.error = Some(why),
            },
            Action::DiscardDraft => {
                self.draft.discard();
                session.choose(self.draft.file.clone());
                self.start_again();
            }
            Action::Pause => {
                session.toggle_pause();
                // A click made while paused was not a blow for later.
                if !session.paused {
                    self.latch.swallow();
                }
                self.reblend();
            }
            Action::Step => session.step_once(),
            Action::Slower => session.slower(),
            Action::Faster => session.faster(),
            Action::Speed(speed) => session.speed = speed,
            Action::NextFighter => {
                let sim = &mut *self.sim;
                session.possess_next(&sim.world, &mut sim.driver);
                self.changed_hands();
            }
            Action::Watch => {
                session.watch(&mut self.sim.driver);
                self.changed_hands();
            }
            Action::WakeAsAlly(on) => session.wake_as_ally = on,
            Action::Overlays => self.overlays.0 = !self.overlays.0,
            Action::Examine => self.examine.0 = !self.examine.0,
            Action::Tune(tuning) => {
                session.set_tuning(tuning);
                self.retune();
            }
            Action::Save => session.save_tuning(Path::new(TUNING)),
            Action::Reload => {
                session.reload_file(Path::new(TUNING));
                self.retune();
            }
            Action::Reset => {
                session.set_tuning(Tuning::default());
                self.retune();
            }
            Action::Feel(feel) => *self.feel = feel,
            Action::Run(count) => {
                let file = self.draft.pruned();
                self.many.start(file, session.tuning.clone(), count);
            }
            Action::CancelRun => self.many.cancel(),
            Action::Load { seed, watch } => self.load(seed, watch),
        }
    }

    /// The seeds of a run give its fights only with what it was run of, so a
    /// changed draft or slider refuses.
    fn load(&mut self, seed: u64, watch: bool) {
        if !self.many.is_of(&self.draft.pruned(), &self.game.0.tuning) {
            return;
        }
        self.game.0.choose(self.draft.pruned());
        self.game.0.seed = seed;
        self.start_again();
        if watch {
            self.game.0.watch(&mut self.sim.driver);
        }
    }

    /// Why no other scenario can be picked just now.
    fn unsaved(&self) -> String {
        let mut why = format!(
            "`{}` has unsaved edits: Save them or Discard changes to pick another.",
            self.draft.file.name
        );
        if self.draft.replaces_a_change() {
            why = format!("{why} {}", editor::CHANGED_UNDER);
        }
        why
    }

    /// The draft has been written to `path`: what was saved is what is played.
    fn saved(&mut self, path: PathBuf) {
        self.draft.error = None;
        self.scenarios.offered = offered(&self.scenarios.folder);
        self.watch.follow(path);
        let file = self.draft.file.clone();
        if file.player.is_none() {
            self.draft.error = Some(format!(
                "Saved. With nobody to control, `{0}` is not in the Scenario list: \
                 \"be here\" on a group lists it.",
                file.name
            ));
        }
        if !self.game.0.plays(&file) {
            self.game.0.choose(file);
            self.start_again();
        }
    }

    /// The file in play has changed on disk. The fight starts again from it,
    /// unless it says the same as what is being played or was last read.
    fn take_in(&mut self, file: ScenarioFile) {
        if self.draft.is_on_disk(&file) {
            return;
        }
        self.scenarios.offered = offered(&self.scenarios.folder);
        if self.draft.dirty() {
            self.draft.disk_changed(file.clone());
        } else {
            self.draft.reload(file.clone());
        }
        if self.game.0.plays(&file) {
            return;
        }
        self.game.0.choose(file);
        self.start_again();
    }

    fn start_again(&mut self) {
        self.logs.0.end(&self.sim.world, Why::Restarted);
        self.game.0.rewind();
        let (world, driver) = self.game.0.restart();
        let session = &self.game.0;
        self.logs
            .0
            .begin(&session.scenario, session.seed, &world.tuning);
        *self.sim = SimState {
            world,
            driver,
            events: Vec::new(),
        };
        *self.flashes = Flashes::default();
        *self.impact = Impact::default();
        self.waiting.0.restart();
        self.changed_hands();
        self.reblend();
    }

    /// What was held, or said about the last fighter, is not the next one's.
    fn changed_hands(&mut self) {
        self.fallen.0 = None;
        self.latch.swallow();
    }

    /// The fight under way takes the numbers at once, all but maximum health:
    /// health is given at the start, so a new maximum would only redraw every
    /// bar as if its owner had been hurt or healed.
    fn retune(&mut self) {
        let tuning = &mut self.sim.world.tuning;
        let max_health = tuning.max_health;
        *tuning = Tuning {
            max_health,
            ..self.game.0.tuning.clone()
        };
    }

    fn reblend(&mut self) {
        let (since, per_tick) = self.game.0.blend();
        *self.blend = Blend { since, per_tick };
    }
}

fn take_up_a_run(mut many: ResMut<Many>) {
    many.poll();
}

/// A bad file is only said to be: the fight under way goes on.
fn watch_the_file(time: Res<Time<Real>>, mut next: Local<Duration>, mut stage: Stage) {
    if time.elapsed() < *next {
        return;
    }
    *next = time.elapsed() + LOOK_EVERY;
    if let Some(Ok(file)) = stage.watch.poll() {
        stage.take_in(file);
    }
}

fn hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut stage: Stage,
) {
    // Unlike the keys, a controller is heard with the window away.
    if window.focused && pads.iter().any(|p| p.just_pressed(GamepadButton::Start)) {
        stage.act(Action::Restart);
    }
    for &key in keys.get_just_pressed() {
        let action = match key {
            KeyCode::KeyR => Action::Restart,
            KeyCode::KeyT => Action::NewSeed,
            KeyCode::KeyP => Action::Pause,
            KeyCode::KeyN => Action::Step,
            KeyCode::Minus => Action::Slower,
            KeyCode::Equal => Action::Faster,
            KeyCode::Tab => Action::NextFighter,
            KeyCode::KeyV => Action::Watch,
            KeyCode::KeyO => Action::Overlays,
            KeyCode::KeyC => Action::Examine,
            _ => continue,
        };
        stage.act(action);
    }
}

fn panel(
    mut contexts: EguiContexts,
    mut stage: Stage,
    mut over_panel: ResMut<PointerOverPanel>,
    mut typing: ResMut<Typing>,
    mut tab: ResMut<Tab>,
    time: Res<Time<Real>>,
    mut frames: Local<FrameTimes>,
) -> Result {
    frames.add(time.delta());
    let context = contexts.ctx_mut()?;
    let mut actions = Vec::new();
    egui::Window::new("left")
        .title_bar(false)
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        // Without this a window stops at egui's default height, and scrolls.
        .default_height(context.content_rect().height())
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(LEFT_WIDTH);
            tabs(ui, &mut tab);
            ui.separator();
            match *tab {
                Tab::Controls => controls(ui, &stage),
                Tab::Editor => {
                    let most = ui.ctx().content_rect().height() - 70.0;
                    let area = egui::ScrollArea::vertical().max_height(most.max(100.0));
                    area.show(ui, |ui| {
                        let why = stage.watch.error.as_deref();
                        match editor::show(ui, &mut stage.draft, why) {
                            Some(Asked::Play) => actions.push(Action::PlayDraft),
                            Some(Asked::Save(name)) => actions.push(Action::SaveDraft(name)),
                            Some(Asked::Discard) => actions.push(Action::DiscardDraft),
                            None => {}
                        }
                    });
                }
                Tab::RunMany => {
                    let most = ui.ctx().content_rect().height() - 70.0;
                    let area = egui::ScrollArea::vertical().max_height(most.max(100.0));
                    area.show(ui, |ui| {
                        let file = stage.draft.pruned();
                        match many::show(ui, &stage.many, &file, &stage.game.0.tuning) {
                            Some(many::Asked::Run(count)) => actions.push(Action::Run(count)),
                            Some(many::Asked::Cancel) => actions.push(Action::CancelRun),
                            Some(many::Asked::Load { seed, watch }) => {
                                actions.push(Action::Load { seed, watch });
                            }
                            None => {}
                        }
                    });
                }
            }
        });
    egui::Window::new("Sandbox")
        .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
        .resizable(false)
        .show(context, |ui| {
            ui.label(frames.told());
            if let Some(message) = &stage.game.0.message {
                ui.colored_label(egui::Color32::RED, message);
            }
            if let Some(why) = &stage.watch.error {
                ui.colored_label(egui::Color32::RED, why);
            }
            let most = ui.ctx().content_rect().height() - 60.0 - ui.min_rect().height();
            egui::ScrollArea::vertical()
                .max_height(most.max(100.0))
                .show(ui, |ui| tools(ui, &stage, &mut actions));
        });
    let sim = &stage.sim;
    let winner = sim.world.winner().filter(|_| stage.fallen.0.is_none());
    let won = winner.map(|side| {
        let ours = sim
            .world
            .fighters
            .iter()
            .any(|f| Some(f.id) == sim.driver.possessed && f.side == side);
        match side {
            _ if ours => "You won",
            Side::Blue => "Blue won",
            Side::Red => "Red won",
        }
    });
    let headline = stage.fallen.0.as_deref().or(won);
    if let Some(headline) = headline {
        egui::Area::new(egui::Id::new("outcome"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 60.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let white = egui::Color32::WHITE;
                        ui.label(egui::RichText::new(headline).size(24.0).color(white));
                        if !sim.world.friendly_hits.is_empty() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Friendly hits: {}",
                                    sim.world.friendly_hits.len()
                                ))
                                .color(white),
                            );
                        }
                        let again = if stage.latch.on_pad() {
                            "Menu: fight again"
                        } else {
                            "R: fight again"
                        };
                        ui.label(egui::RichText::new(again).color(white));
                    });
                });
            });
    }
    let waiting = &stage.waiting;
    let notice = if waiting.0.waiting() && stage.game.0.message.as_deref() == Some(PAD_LOST) {
        Some(PAD_LOST)
    } else if waiting.0.waiting() {
        Some(
            "Press a key, a click or a controller button to start. That press only starts the fight.",
        )
    } else if waiting.0.paused() {
        Some("Paused while the window is not in front")
    } else if stage.game.0.paused && stage.latch.on_pad() {
        Some("Paused")
    } else if stage.game.0.paused {
        Some("Paused. N: one step. P: go on. C: character")
    } else {
        None
    };
    if let Some(notice) = notice {
        egui::Area::new(egui::Id::new("notice"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -60.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let white = egui::Color32::WHITE;
                    ui.label(egui::RichText::new(notice).size(20.0).color(white));
                });
            });
    }
    // The picked type for orders, always on screen. Shot kind is chosen
    // per shot by the bumper or click, so there is no mode to show.
    {
        let latch = &stage.latch;
        let picked = match latch.picked() {
            sim::troops::TroopKind::Shield => "shield",
            sim::troops::TroopKind::Warrior => "warrior",
            sim::troops::TroopKind::Archer => "archer",
        };
        egui::Area::new(egui::Id::new("orders-picked"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("Orders: {picked}"))
                            .color(egui::Color32::WHITE),
                    );
                    // Quiver count for the archer in hand: a number, not
                    // just a bar, with low and empty called out in colour.
                    if let Some(me) = sim
                        .driver
                        .possessed
                        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
                        .filter(|f| sim::troops::troop(f.troop).bow.is_some())
                    {
                        let max = sim::skills::profile(&me.skills, me.level).arrows;
                        let colour = if me.arrows_left == 0 {
                            egui::Color32::from_rgb(255, 80, 64)
                        } else if me.arrows_left <= 4 {
                            egui::Color32::from_rgb(255, 176, 64)
                        } else {
                            egui::Color32::from_rgb(255, 224, 150)
                        };
                        let note = if me.arrows_left == 0 {
                            "  EMPTY: scavenge or fall back"
                        } else if me.arrows_left <= 4 {
                            "  low"
                        } else {
                            ""
                        };
                        ui.label(
                            egui::RichText::new(format!(
                                "Arrows: {} / {max}{note}",
                                me.arrows_left
                            ))
                            .size(18.0)
                            .strong()
                            .color(colour),
                        );
                    }
                });
            });
    }
    examine_window(context, &stage);
    over_panel.0 = pointer_is_the_panels(context);
    typing.0 = is_typing(context);
    for action in actions {
        stage.act(action);
    }
    Ok(())
}

/// The paused character examine panel: who you are holding, proxies with
/// bars, and the derived numbers grouped with what they mean in play.
/// Shown only while paused and toggled on; the words come from
/// `sim::stats::examine`, this only draws them.
fn examine_window(context: &egui::Context, stage: &Stage) {
    if !stage.game.0.paused || !stage.examine.0 {
        return;
    }
    let sim = &stage.sim;
    let Some(me) = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
    else {
        return;
    };
    let panel = sim::stats::examine(me, &sim.world.tuning);
    egui::Window::new("Character")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(440.0);
            ui.strong(&panel.title);
            ui.label(format!("Skills: {}", panel.skills));
            ui.label(&panel.current);
            ui.separator();
            for proxy in &panel.proxies {
                ui.horizontal(|ui| {
                    ui.label(format!("{} {:>2}", proxy.name, proxy.score));
                    ui.add(
                        egui::ProgressBar::new(proxy.fill)
                            .desired_width(120.0)
                            .show_percentage(),
                    );
                    ui.weak(proxy.moves);
                });
            }
            let most = ui.ctx().content_rect().height() - 320.0;
            egui::ScrollArea::vertical()
                .max_height(most.max(140.0))
                .show(ui, |ui| {
                    for (group, lines) in &panel.groups {
                        ui.separator();
                        ui.strong(*group);
                        for line in lines {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}: {}", line.label, line.value));
                            });
                            ui.weak(format!("    {}", line.plain));
                        }
                    }
                    ui.separator();
                    ui.strong("Gear");
                    if panel.modifiers.is_empty() {
                        ui.weak("no modifiers: the class sheet as written");
                    }
                    for modifier in &panel.modifiers {
                        ui.label(modifier);
                    }
                });
            ui.separator();
            // Hints for the device in hand.
            if stage.latch.on_pad() {
                ui.weak("Paused. Keyboard: P go on · N one step · Tab next fighter · C hide");
            } else {
                ui.weak("P go on · N one step · Tab next fighter · C hide");
            }
        });
}

/// Whether the keys pressed now are being typed into a panel.
fn is_typing(context: &egui::Context) -> bool {
    context.text_edit_focused()
}

/// The row of tabs at the head of the left window.
fn tabs(ui: &mut egui::Ui, tab: &mut Tab) {
    ui.columns(TABS.len(), |columns| {
        for (column, (this, _, label)) in columns.iter_mut().zip(TABS) {
            let button = egui::Button::selectable(*tab == this, label);
            let size = egui::vec2(column.available_width(), 24.0);
            if column.add_sized(size, button).clicked() {
                *tab = this;
            }
        }
    });
}

/// The Controls tab: only the device last used, only the fighter in hand.
fn controls(ui: &mut egui::Ui, stage: &Stage) {
    let sim = &stage.sim;
    let me = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id));
    let picked = stage.latch.picked();
    let shown = controls::Shown {
        device: stage.latch.device(),
        fighter: me.map(|f| f.troop),
        picked,
        // Orders are read for the side in hand; watching, the blue side's.
        order: sim.world.order(me.map_or(Side::Blue, |f| f.side), picked),
        fire_anyway: sim
            .world
            .fire_anyway(me.map_or(Side::Blue, |f| f.side), picked),
    };
    ui.strong(controls::heading(&shown));
    ui.label("Touch the other device and this page follows it.");
    for group in controls::groups(&shown) {
        ui.separator();
        ui.strong(&group.title);
        egui::Grid::new(&group.title)
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (input, does) in &group.rows {
                    ui.strong(input);
                    ui.label(does);
                    ui.end_row();
                }
            });
    }
}

/// Whether a click made now belongs to a panel. `egui_wants_pointer_input` will
/// not do: it is false over a panel while the fight holds another button.
fn pointer_is_the_panels(context: &egui::Context) -> bool {
    context.is_pointer_over_egui() || context.egui_is_using_pointer()
}

/// The tools panel. It only says what was asked for; `Stage::act` does it.
fn tools(ui: &mut egui::Ui, stage: &Stage, actions: &mut Vec<Action>) {
    let session = &stage.game.0;
    ui.strong("Scenario");
    if stage.draft.dirty() {
        ui.colored_label(egui::Color32::from_rgb(0xff, 0xc8, 0x5a), stage.unsaved());
    }
    for file in &stage.scenarios.offered {
        let chosen = file.name == session.scenario.name;
        if ui.selectable_label(chosen, &file.name).clicked() {
            actions.push(Action::Scenario(file.clone()));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Seed");
        let mut seed = session.seed;
        if ui.add(egui::DragValue::new(&mut seed)).changed() {
            actions.push(Action::Seed(seed));
        }
        if ui.button("Restart").clicked() {
            actions.push(Action::Restart);
        }
        if ui.button("New seed").clicked() {
            actions.push(Action::NewSeed);
        }
    });
    ui.horizontal(|ui| {
        let pause = if session.paused { "Go on" } else { "Pause" };
        if ui.button(pause).clicked() {
            actions.push(Action::Pause);
        }
        if ui.button("Step").clicked() {
            actions.push(Action::Step);
        }
        for speed in SPEEDS {
            let chosen = (speed - session.speed).abs() < f32::EPSILON;
            if ui.selectable_label(chosen, format!("{speed}x")).clicked() {
                actions.push(Action::Speed(speed));
            }
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Next fighter").clicked() {
            actions.push(Action::NextFighter);
        }
        if ui.button("Watch").clicked() {
            actions.push(Action::Watch);
        }
        let mut shown = stage.overlays.0;
        if ui.checkbox(&mut shown, "Overlays").changed() {
            actions.push(Action::Overlays);
        }
        let mut examine = stage.examine.0;
        if ui
            .checkbox(&mut examine, "Character when paused (C)")
            .changed()
        {
            actions.push(Action::Examine);
        }
    });
    let mut wake = session.wake_as_ally;
    if ui
        .checkbox(&mut wake, "Wake as an ally when you fall")
        .changed()
    {
        actions.push(Action::WakeAsAlly(wake));
    }
    let mut feel = *stage.feel;
    ui.horizontal(|ui| {
        ui.checkbox(&mut feel.shake, "Shake");
        ui.checkbox(&mut feel.pause, "Hit pause");
        ui.add(egui::Slider::new(&mut feel.volume, 0.0..=1.0).text("volume"));
    });
    if feel != *stage.feel {
        actions.push(Action::Feel(feel));
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Tuning");
        if ui.button("Save").clicked() {
            actions.push(Action::Save);
        }
        if ui.button("Reload").clicked() {
            actions.push(Action::Reload);
        }
        if ui.button("Reset").clicked() {
            actions.push(Action::Reset);
        }
    });
    let mut tuning = session.tuning.clone();
    let mut changed = false;
    for (prefix, fields) in groups() {
        egui::CollapsingHeader::new(prefix)
            .default_open(prefix == "quick")
            .show(ui, |ui| {
                for field in fields {
                    let mut value = (field.get)(&tuning);
                    let slider = egui::Slider::new(&mut value, field.min..=field.max);
                    let name = field.name.rsplit('.').next().unwrap_or(field.name);
                    if ui.add(slider.text(name)).changed() {
                        (field.set)(&mut tuning, value);
                        changed = true;
                    }
                }
                if prefix == "general" {
                    ui.label("max_health applies on restart");
                }
            });
    }
    if changed {
        actions.push(Action::Tune(tuning));
    }
}

/// Every tuning number, under the part of its name before the dot.
fn groups() -> Vec<(&'static str, Vec<&'static Field>)> {
    let mut groups: Vec<(&str, Vec<&Field>)> = Vec::new();
    for field in Tuning::fields() {
        let prefix = field
            .name
            .split_once('.')
            .map_or("general", |(head, _)| head);
        match groups.iter_mut().find(|(name, _)| *name == prefix) {
            Some((_, fields)) => fields.push(field),
            None => groups.push((prefix, vec![field])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use bevy::ecs::schedule::ScheduleLabel;
    use view::input::{RawInput, RawPad};

    use super::*;

    /// The sandbox's fight systems, with no window on screen.
    fn sandbox() -> Result<App, String> {
        let mut session = load(None)?;
        let scenarios = Scenarios::of(Path::new(SCENARIOS));
        let (draft, watch) = editing(&session, &scenarios, None);
        let (world, driver) = session.restart();
        let mut app = App::new();
        app.insert_resource(SimState {
            world,
            driver,
            events: Vec::new(),
        })
        .insert_resource(Game(session))
        .insert_resource(Logs(LogBook::new(None)))
        .insert_resource(scenarios)
        .insert_resource(draft)
        .insert_resource(watch)
        .add_message::<AppExit>()
        .init_resource::<Time<Real>>()
        .init_resource::<FallLine>()
        .init_resource::<InputLatch>()
        .init_resource::<PointerOverPanel>()
        .init_resource::<Flashes>()
        .init_resource::<Impact>()
        .init_resource::<FeelSettings>()
        .init_resource::<Overlays>()
        .init_resource::<Blend>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<Time<Virtual>>()
        .add_plugins(fight);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        Ok(app)
    }

    /// One drawn frame, in the order Bevy runs its parts, with one step due.
    fn frame(app: &mut App) -> u32 {
        let world = app.world_mut();
        for schedule in [
            PreUpdate.intern(),
            RunFixedMainLoop.intern(),
            FixedUpdate.intern(),
            Update.intern(),
        ] {
            world.run_schedule(schedule);
        }
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world.resource_mut::<ButtonInput<MouseButton>>().clear();
        let mut pads = world.query::<&mut Gamepad>();
        for mut pad in pads.iter_mut(world) {
            pad.digital_mut().clear();
        }
        world.resource::<SimState>().world.tick
    }

    fn press(app: &mut App, key: KeyCode) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.release(key);
        keys.press(key);
    }

    fn focus(app: &mut App, focused: bool) -> Result<(), String> {
        let world = app.world_mut();
        let mut window = world.query::<&mut Window>();
        window.single_mut(world).map_err(|e| e.to_string())?.focused = focused;
        Ok(())
    }

    #[test]
    fn the_readout_tells_the_mean_and_the_worst_of_late() {
        let mut frames = FrameTimes::default();
        // One long ago, which is forgotten.
        frames.add(Duration::from_millis(500));
        for _ in 1..FRAMES_TOLD {
            frames.add(Duration::from_millis(10));
        }
        frames.add(Duration::from_millis(130));
        assert_eq!(
            frames.told(),
            "Frame: 11.0 ms (91 a second), worst 130.0 ms"
        );
    }

    #[test]
    fn the_fight_waits_for_a_press() -> Result<(), String> {
        let mut app = sandbox()?;
        for _ in 0..5 {
            assert_eq!(frame(&mut app), 0, "the fight stepped before any press");
        }
        press(&mut app, KeyCode::KeyW);
        frame(&mut app);
        assert!(frame(&mut app) > 0, "a press did not start the fight");
        Ok(())
    }

    fn pad_press(app: &mut App, button: GamepadButton) {
        let world = app.world_mut();
        let mut pads = world.query::<&mut Gamepad>();
        for mut pad in pads.iter_mut(world) {
            pad.digital_mut().release(button);
            pad.digital_mut().press(button);
        }
    }

    #[test]
    fn a_controller_button_starts_the_fight_and_menu_restarts_it() -> Result<(), String> {
        let mut app = sandbox()?;
        app.world_mut().spawn(Gamepad::default());
        frame(&mut app);
        pad_press(&mut app, GamepadButton::Mode);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "the Xbox button started the fight");
        pad_press(&mut app, GamepadButton::DPadUp);
        frame(&mut app);
        pad_press(&mut app, GamepadButton::DPadDown);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "zooming started the fight");
        pad_press(&mut app, GamepadButton::RightTrigger2);
        frame(&mut app);
        assert!(frame(&mut app) > 0, "the trigger did not start the fight");
        let world = &app.world().resource::<SimState>().world;
        assert!(
            world
                .fighters
                .first()
                .is_some_and(|f| f.stance == sim::fighter::Stance::Ready),
            "the starting pull attacked"
        );
        focus(&mut app, false)?;
        frame(&mut app);
        let before = frame(&mut app);
        pad_press(&mut app, GamepadButton::Start);
        assert_eq!(
            frame(&mut app),
            before,
            "Menu was heard with the window away"
        );
        focus(&mut app, true)?;
        frame(&mut app);
        pad_press(&mut app, GamepadButton::Start);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "Menu did not fight again");
        Ok(())
    }

    #[test]
    fn a_pulled_trigger_becomes_a_heavy_in_the_running_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        let mut latch = app.world_mut().resource_mut::<InputLatch>();
        for secondary_down in [true, false] {
            latch.frame(RawInput {
                focused: true,
                pad: RawPad {
                    secondary_down,
                    ..RawPad::default()
                },
                ..RawInput::default()
            });
        }
        for _ in 0..20 {
            frame(&mut app);
        }
        let world = &app.world().resource::<SimState>().world;
        let stance = world.fighters.first().map(|f| f.stance);
        assert!(
            matches!(
                stance,
                Some(sim::fighter::Stance::WindUp {
                    kind: sim::fighter::AttackKind::Heavy,
                    ..
                })
            ),
            "{stance:?}"
        );
        assert!(
            !app.world_mut()
                .resource_mut::<InputLatch>()
                .take()
                .attack_held,
            "the step did not let the trigger go"
        );
        Ok(())
    }

    #[test]
    fn held_buttons_do_not_carry_to_the_new_body() -> Result<(), String> {
        let mut app = sandbox()?;
        let recruits = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-twenty")?;
        act(&mut app, Action::Scenario(recruits))?;
        start(&mut app);
        act(&mut app, Action::NextFighter)?;
        let held = RawInput {
            focused: true,
            mv: Vec2::X,
            primary_down: true,
            guard_down: true,
            ..RawInput::default()
        };
        let hold = |app: &mut App, raw| app.world_mut().resource_mut::<InputLatch>().frame(raw);
        hold(&mut app, held);
        frame(&mut app);
        let mut sim = app.world_mut().resource_mut::<SimState>();
        let body = sim.driver.possessed.ok_or("nobody to fall")?;
        let at = usize::try_from(body.0).map_err(|e| e.to_string())?;
        sim.world.fighters.get_mut(at).ok_or("no body")?.stance = sim::fighter::Stance::Down;
        // No blow felled it, so the line a blow would have left is put there.
        app.world_mut().resource_mut::<FallLine>().0 = Some("Felled".to_owned());
        for _ in 0..61 {
            hold(&mut app, held);
            frame(&mut app);
        }
        let woke = app.world().resource::<SimState>().driver.possessed;
        assert!(
            woke.is_some_and(|who| who != body),
            "did not wake: {woke:?}"
        );
        assert_eq!(app.world().resource::<FallLine>().0, None, "still fallen");
        hold(&mut app, held);
        let command = app.world_mut().resource_mut::<InputLatch>().take();
        assert_eq!(command.mv, Vec2::ZERO, "the walk carried over");
        assert!(!command.guard && !command.attack_held && !command.attack_pressed);
        // Let go and pressed again, they count.
        hold(
            &mut app,
            RawInput {
                focused: true,
                ..RawInput::default()
            },
        );
        hold(&mut app, held);
        let command = app.world_mut().resource_mut::<InputLatch>().take();
        assert_eq!(command.mv, Vec2::X, "the walk never came back");
        assert!(command.guard && command.attack_pressed);
        Ok(())
    }

    #[test]
    fn what_is_pressed_while_waiting_to_wake_counts() -> Result<(), String> {
        let mut app = sandbox()?;
        let recruits = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-twenty")?;
        act(&mut app, Action::Scenario(recruits))?;
        start(&mut app);
        act(&mut app, Action::NextFighter)?;
        let hold = |app: &mut App, mv| {
            app.world_mut()
                .resource_mut::<InputLatch>()
                .frame(RawInput {
                    focused: true,
                    mv,
                    ..RawInput::default()
                });
        };
        frame(&mut app);
        let mut sim = app.world_mut().resource_mut::<SimState>();
        let body = sim.driver.possessed.ok_or("nobody to fall")?;
        let at = usize::try_from(body.0).map_err(|e| e.to_string())?;
        sim.world.fighters.get_mut(at).ok_or("no body")?.stance = sim::fighter::Stance::Down;
        // Nothing held as the body falls; the walk is pressed half a second on.
        for step in 0..61 {
            hold(&mut app, if step < 30 { Vec2::ZERO } else { Vec2::Y });
            frame(&mut app);
        }
        let woke = app.world().resource::<SimState>().driver.possessed;
        assert!(woke.is_some(), "did not wake");
        hold(&mut app, Vec2::Y);
        let command = app.world_mut().resource_mut::<InputLatch>().take();
        assert_eq!(command.mv, Vec2::Y, "the walk was ignored");
        Ok(())
    }

    #[test]
    fn a_new_file_is_played_by_name_and_offered() -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("warband-offer-{}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let group = |id: &str, side: &str, x: f32| {
            format!("(id: \"{id}\", side: {side}, count: 10, at: ({x}, 0.0))")
        };
        let groups = [group("a", "Blue", -4.0), group("b", "Red", 4.0)].join(", ");
        let write = |name: &str, player: &str| {
            let text = format!("(version: 1, groups: [{groups}], player: {player})");
            std::fs::write(folder.join(name), text).map_err(|e| e.to_string())
        };
        write("ten-v-ten.ron", "Some((group: \"a\", slot: 4))")?;
        write("watched.ron", "None")?;
        let names: Vec<String> = offered(&folder).into_iter().map(|f| f.name).collect();
        let found = load(Some(folder.join("ten-v-ten.ron").display().to_string()));
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        assert_eq!(names, ["ten-v-ten"]);
        let mut session = found?;
        let (world, driver) = session.restart();
        assert_eq!(world.fighters.len(), 20);
        assert_eq!(driver.possessed.map(|id| id.0), Some(4));
        Ok(())
    }

    #[test]
    fn restart_waits_for_a_press_again() -> Result<(), String> {
        let mut app = sandbox()?;
        frame(&mut app);
        press(&mut app, KeyCode::KeyW);
        frame(&mut app);
        press(&mut app, KeyCode::KeyR);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "R did not leave the fight waiting");
        Ok(())
    }

    #[test]
    fn the_starting_press_does_not_attack() -> Result<(), String> {
        let mut app = sandbox()?;
        frame(&mut app);
        app.world_mut()
            .resource_mut::<InputLatch>()
            .frame(RawInput {
                primary_down: true,
                focused: true,
                ..RawInput::default()
            });
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.world_mut().run_schedule(RunFixedMainLoop);
        let command = app.world_mut().resource_mut::<InputLatch>().take();
        assert!(
            !command.attack_held,
            "the starting click is still an attack"
        );
        assert!(!command.attack_pressed);
        Ok(())
    }

    #[test]
    fn the_fight_pauses_without_focus() -> Result<(), String> {
        let mut app = sandbox()?;
        frame(&mut app);
        press(&mut app, KeyCode::KeyW);
        frame(&mut app);
        let before = frame(&mut app);
        focus(&mut app, false)?;
        assert_eq!(frame(&mut app), before, "the fight stepped unfocused");
        focus(&mut app, true)?;
        assert!(frame(&mut app) > before, "the fight stayed paused");
        Ok(())
    }

    fn start(app: &mut App) {
        frame(app);
        press(app, KeyCode::KeyW);
        frame(app);
    }

    #[test]
    fn pause_holds_the_fight_and_step_moves_it_once() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        press(&mut app, KeyCode::KeyP);
        let held = frame(&mut app);
        assert_eq!(frame(&mut app), held, "P did not stop the fight");
        press(&mut app, KeyCode::KeyN);
        // The key is read after this frame's step, and the step comes in the next.
        frame(&mut app);
        assert_eq!(frame(&mut app), held + 1, "N did not step once");
        assert_eq!(frame(&mut app), held + 1, "N stepped again");
        Ok(())
    }

    #[test]
    fn c_toggles_the_character_panel_without_starting_the_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        frame(&mut app);
        assert!(app.world().resource::<ExamineShown>().0, "shown by default");
        press(&mut app, KeyCode::KeyC);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "C started the fight");
        assert!(
            !app.world().resource::<ExamineShown>().0,
            "C did not hide it"
        );
        press(&mut app, KeyCode::KeyC);
        frame(&mut app);
        assert!(
            app.world().resource::<ExamineShown>().0,
            "C did not show it"
        );
        // Paused with the panel on, the panels draw without complaint.
        start(&mut app);
        press(&mut app, KeyCode::KeyP);
        frame(&mut app);
        app.insert_resource(Tab::Controls)
            .init_resource::<bevy_egui::EguiUserTextures>();
        let entity = app.world_mut().spawn(bevy_egui::PrimaryEguiContext).id();
        let mut context = app
            .world_mut()
            .get_mut::<bevy_egui::EguiContext>(entity)
            .ok_or("no context")?
            .get_mut()
            .clone();
        draw_panel(&mut app, &mut context)?;
        Ok(())
    }

    #[test]
    fn a_tool_key_does_not_start_the_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        frame(&mut app);
        for key in [KeyCode::KeyP, KeyCode::KeyO, KeyCode::Tab, KeyCode::KeyP] {
            press(&mut app, key);
            frame(&mut app);
            assert_eq!(frame(&mut app), 0, "{key:?} started the fight");
        }
        Ok(())
    }

    #[test]
    fn typing_in_a_panel_does_not_reach_the_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        app.world_mut().resource_mut::<Typing>().0 = true;
        frame(&mut app);
        press(&mut app, KeyCode::KeyW);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "a typed key started the fight");
        press(&mut app, KeyCode::KeyP);
        frame(&mut app);
        assert!(
            !app.world().resource::<Game>().0.paused,
            "a typed P paused the fight"
        );
        Ok(())
    }

    #[test]
    fn tab_never_reaches_the_panel() -> Result<(), String> {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let input = EguiInput(egui::RawInput {
            events: vec![key(egui::Key::Tab), key(egui::Key::Enter)],
            ..egui::RawInput::default()
        });
        let panel = world.spawn(input).id();
        world
            .run_system_once(no_tab_focus)
            .map_err(|e| e.to_string())?;
        let left = world.get::<EguiInput>(panel).ok_or("no input")?;
        assert_eq!(left.events, [key(egui::Key::Enter)], "Tab got through");
        Ok(())
    }

    /// One pass of the panels, run as bevy_egui runs `panel`: a window, and a
    /// notice that passes clicks through. Says whose a click would be.
    fn pass(context: &egui::Context, events: Vec<egui::Event>) -> bool {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        let mut panels = false;
        let mut output = context.run_ui(input, |ui| {
            egui::Window::new("panel")
                .fixed_pos([900.0, 100.0])
                .show(ui.ctx(), |ui| {
                    ui.label("Restart");
                });
            egui::Area::new(egui::Id::new("notice"))
                .fixed_pos([100.0, 600.0])
                .interactable(false)
                .show(ui.ctx(), |ui| {
                    ui.label("Paused");
                });
            panels = pointer_is_the_panels(ui.ctx());
        });
        // There is no renderer here to take the textures.
        output.textures_delta.clear();
        panels
    }

    fn right_button(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn a_panel_click_with_a_button_held_does_not_reach_the_fight() {
        let context = egui::Context::default();
        let field = egui::pos2(400.0, 300.0);
        let panel = egui::pos2(915.0, 115.0);
        let notice = egui::pos2(105.0, 605.0);
        pass(&context, vec![]);
        // Guard held from the fight, then the cursor, which aims, goes to the panel.
        let held = vec![egui::Event::PointerMoved(field), right_button(field)];
        assert!(!pass(&context, held), "the field is a panel");
        let over_notice = pass(&context, vec![egui::Event::PointerMoved(notice)]);
        assert!(!over_notice, "a notice took the click");
        let over_panel = pass(&context, vec![egui::Event::PointerMoved(panel)]);
        let mut latch = InputLatch::default();
        let guarding = RawInput {
            guard_down: true,
            focused: true,
            ..RawInput::default()
        };
        latch.frame(guarding);
        latch.frame(RawInput {
            primary_down: true,
            over_panel,
            ..guarding
        });
        let command = latch.take();
        assert!(!command.attack_pressed, "a panel click attacked");
        assert!(command.guard, "the guard from the fight was dropped");
    }

    fn act(app: &mut App, action: Action) -> Result<(), String> {
        use bevy::ecs::system::RunSystemOnce;
        app.world_mut()
            .run_system_once_with(
                |In(action): In<Action>, mut stage: Stage| stage.act(action),
                action,
            )
            .map_err(|e| e.to_string())
    }

    /// Frames until the run has been taken up.
    fn finish_the_run(app: &mut App) -> Result<(), String> {
        for _ in 0..60_000 {
            frame(app);
            if !app.world().resource::<Many>().running() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Err("the run never ended".to_owned())
    }

    #[test]
    fn the_fight_goes_on_during_a_run_and_cancel_ends_it() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        act(&mut app, Action::Run(20_000))?;
        let before = frame(&mut app);
        for _ in 0..30 {
            frame(&mut app);
        }
        assert!(
            app.world().resource::<Many>().running(),
            "the run was over before the frames had passed"
        );
        assert!(frame(&mut app) > before + 20, "the fight stood still");
        act(&mut app, Action::CancelRun)?;
        finish_the_run(&mut app)?;
        let many = app.world().resource::<Many>();
        let (_, report) = many.result().ok_or("no report")?;
        assert_eq!(report.stopped, Some(sim::fight::Stopped::Cancelled));
        Ok(())
    }

    #[test]
    fn a_run_is_of_the_draft_and_the_sliders_as_they_are() -> Result<(), String> {
        let mut app = sandbox()?;
        let tuning = Tuning {
            walk_speed: 2.0,
            ..app.world().resource::<Game>().0.tuning.clone()
        };
        act(&mut app, Action::Tune(tuning.clone()))?;
        let mut draft = app.world_mut().resource_mut::<Draft>();
        let group = draft.file.groups.get_mut(1).ok_or("no second group")?;
        group.count = 2;
        let file = draft.pruned();
        act(&mut app, Action::Run(30))?;
        finish_the_run(&mut app)?;
        let many = app.world().resource::<Many>();
        let (_, report) = many.result().ok_or("no report")?;
        let same = sim::battle::run(&file, &tuning, 1, 30, &sim::fight::Control::default());
        assert_eq!(report, &same, "not a run of what is on screen");
        Ok(())
    }

    #[test]
    fn a_seed_of_the_run_plays_the_runs_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        act(&mut app, Action::Run(40))?;
        finish_the_run(&mut app)?;
        let many = app.world().resource::<Many>();
        let (run, report) = many.result().ok_or("no report")?;
        let (file, tuning) = (run.file.clone(), run.tuning.clone());
        let pick = report.picks.longest.ok_or("nothing to play")?;
        assert_ne!(pick.seed, SEED, "the seed already in play proves nothing");
        let same = sim::fight::run(&file, &tuning, pick.seed, sim::fight::MAX_STEPS, None);

        // Playing it, the slot is the person's.
        let (seed, watch) = (pick.seed, false);
        act(&mut app, Action::Load { seed, watch })?;
        assert_eq!(app.world().resource::<Game>().0.seed, pick.seed);
        let possessed = app.world().resource::<SimState>().driver.possessed;
        assert_eq!(possessed, app.world().resource::<Game>().0.player());
        assert!(possessed.is_some(), "nobody is in control");

        // Watched, its own AI has the slot, as in the run.
        act(&mut app, Action::Load { seed, watch: true })?;
        start(&mut app);
        for _ in 0..2 * same.steps {
            if app.world().resource::<SimState>().world.tick >= same.steps {
                break;
            }
            frame(&mut app);
        }
        let world = &app.world().resource::<SimState>().world;
        assert_eq!(world.tick, same.steps);
        assert_eq!(world.state_hash(), same.state_hash, "not the run's fight");

        // A changed slider means the seed no longer gives that fight.
        let changed = Tuning {
            walk_speed: 2.0,
            ..tuning.clone()
        };
        act(&mut app, Action::Tune(changed))?;
        let seed = pick.seed.wrapping_add(1);
        act(&mut app, Action::Load { seed, watch: false })?;
        assert_eq!(app.world().resource::<Game>().0.seed, pick.seed, "loaded");

        // Nor does an edited draft, with the run's own numbers back.
        act(&mut app, Action::Tune(tuning))?;
        set_level(&mut app, 5)?;
        act(&mut app, Action::Load { seed, watch: false })?;
        let now = app.world().resource::<Game>().0.seed;
        assert_eq!(now, pick.seed, "loaded over an edited draft");
        Ok(())
    }

    fn walk_speed(app: &App) -> f32 {
        app.world().resource::<SimState>().world.tuning.walk_speed
    }

    #[test]
    fn panel_tuning_reaches_the_running_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        let shipped = app.world().resource::<Game>().0.tuning.clone();
        let tuned = Tuning {
            walk_speed: 5.5,
            ..shipped.clone()
        };
        act(&mut app, Action::Tune(tuned.clone()))?;
        assert_eq!(walk_speed(&app), 5.5, "a slider did not reach the fight");
        act(&mut app, Action::Reload)?;
        assert_eq!(
            walk_speed(&app),
            shipped.walk_speed,
            "Reload did not reach the fight"
        );
        act(&mut app, Action::Tune(tuned))?;
        act(&mut app, Action::Reset)?;
        assert_eq!(
            walk_speed(&app),
            Tuning::default().walk_speed,
            "Reset did not reach the fight"
        );
        Ok(())
    }

    #[test]
    fn maximum_health_waits_for_a_restart() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        let shipped = app.world().resource::<Game>().0.tuning.clone();
        let tuned = Tuning {
            max_health: shipped.max_health + 200.0,
            ..shipped.clone()
        };
        let health = |app: &App| app.world().resource::<SimState>().world.tuning.max_health;
        act(&mut app, Action::Tune(tuned.clone()))?;
        assert_eq!(
            health(&app),
            shipped.max_health,
            "the fight under way lost part of its health bars"
        );
        act(&mut app, Action::Restart)?;
        assert_eq!(health(&app), tuned.max_health, "the new fight ignored it");
        Ok(())
    }

    /// As a hard blow in the last step would.
    fn blow_lands(app: &mut App, frames: u8) {
        app.world_mut().resource_mut::<Impact>().pause_frames = frames;
    }

    #[test]
    fn a_hard_blow_holds_the_fight_and_keeps_the_press() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        let before = frame(&mut app);
        blow_lands(&mut app, 3);
        let mut latch = app.world_mut().resource_mut::<InputLatch>();
        latch.frame(RawInput {
            focused: true,
            ..RawInput::default()
        });
        for down in [true, false] {
            latch.frame(RawInput {
                dodge_down: down,
                focused: true,
                ..RawInput::default()
            });
        }
        for held in 0..3 {
            assert_eq!(frame(&mut app), before, "stepped on held frame {held}");
        }
        assert_eq!(frame(&mut app), before + 1, "the fight did not go on");
        let world = &app.world().resource::<SimState>().world;
        let dodged = world
            .fighters
            .first()
            .is_some_and(|f| matches!(f.stance, sim::fighter::Stance::Dodging { .. }));
        assert!(dodged, "a press made during the hold was lost");
        Ok(())
    }

    #[test]
    fn a_held_picture_stays_on_the_blow() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        act(&mut app, Action::Speed(0.25))?;
        for _ in 0..4 {
            frame(&mut app);
        }
        blow_lands(&mut app, 2);
        let on_the_blow = Blend {
            since: 1.0,
            per_tick: 0.0,
        };
        let held = frame(&mut app);
        // Held, and then slow motion has no step yet: neither goes back.
        for tick in 0..3 {
            assert_eq!(*app.world().resource::<Blend>(), on_the_blow, "tick {tick}");
            frame(&mut app);
        }
        for _ in 0..4 {
            frame(&mut app);
        }
        assert!(frame(&mut app) > held, "slow motion never went on");
        assert_ne!(*app.world().resource::<Blend>(), on_the_blow);
        Ok(())
    }

    #[test]
    fn a_hold_does_not_stop_a_step_asked_for() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        blow_lands(&mut app, 5);
        frame(&mut app);
        press(&mut app, KeyCode::KeyP);
        let held = frame(&mut app);
        press(&mut app, KeyCode::KeyN);
        frame(&mut app);
        assert_eq!(frame(&mut app), held + 1, "the hold ate the step");
        // A step by hand can land a blow, and the next N must not wait for it.
        blow_lands(&mut app, 5);
        press(&mut app, KeyCode::KeyN);
        frame(&mut app);
        assert_eq!(frame(&mut app), held + 2, "a paused fight was held");
        press(&mut app, KeyCode::KeyP);
        frame(&mut app);
        assert_eq!(frame(&mut app), held + 3, "the old hold came back");
        Ok(())
    }

    #[test]
    fn the_fall_that_takes_control_is_still_the_players() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        let mut sim = app.world_mut().resource_mut::<SimState>();
        let me = sim.world.fighters.first_mut().ok_or("no fighters")?;
        me.stance = sim::fighter::Stance::Down;
        let id = me.id;
        frame(&mut app);
        assert_eq!(app.world().resource::<SimState>().driver.possessed, None);
        assert_eq!(
            app.world().resource::<Impact>().player,
            Some(id),
            "the player's own fall would not be felt"
        );
        Ok(())
    }

    #[test]
    fn a_press_made_while_paused_or_as_another_is_not_a_blow() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        let click = |app: &mut App| {
            let mut latch = app.world_mut().resource_mut::<InputLatch>();
            latch.frame(RawInput {
                focused: true,
                ..RawInput::default()
            });
            latch.frame(RawInput {
                primary_down: true,
                focused: true,
                ..RawInput::default()
            });
        };
        let blow = |app: &mut App| app.world_mut().resource_mut::<InputLatch>().take();
        act(&mut app, Action::Pause)?;
        click(&mut app);
        act(&mut app, Action::Pause)?;
        assert!(!blow(&mut app).attack_pressed, "a paused click attacked");
        click(&mut app);
        act(&mut app, Action::NextFighter)?;
        assert!(
            !blow(&mut app).attack_pressed,
            "the last fighter's click attacked"
        );
        Ok(())
    }

    /// A sandbox that writes its fights into an empty folder of the test's own.
    fn logged(test: &str) -> Result<(App, PathBuf), String> {
        let folder =
            std::env::temp_dir().join(format!("warband-log-{test}-{}", std::process::id()));
        if folder.exists() {
            std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        }
        let mut app = sandbox()?;
        let mut logs = LogBook::new(Some(folder.clone()));
        let session = &app.world().resource::<Game>().0;
        logs.begin(&session.scenario, session.seed, &session.tuning);
        app.insert_resource(Logs(logs));
        Ok((app, folder))
    }

    fn account_in(folder: &Path) -> Result<String, String> {
        let account = log::read(&log::latest(folder)?)?;
        std::fs::remove_dir_all(folder).map_err(|e| e.to_string())?;
        Ok(account)
    }

    /// Lets the watch come due, and runs the frame it is looked at in.
    fn look_again(app: &mut App) -> u32 {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(LOOK_EVERY);
        frame(app)
    }

    #[test]
    fn a_changed_file_reloads_and_a_bad_one_keeps_the_fight_going() -> Result<(), String> {
        let folder = std::env::temp_dir().join(format!("warband-watch-{}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let path = folder.join("mine.ron");
        let shipped = std::fs::read_to_string(Path::new(SCENARIOS).join("duel.ron"))
            .map_err(|e| e.to_string())?;
        let write = |text: &str| std::fs::write(&path, text).map_err(|e| e.to_string());
        write(&shipped)?;
        let mut app = sandbox()?;
        app.insert_resource(Scenarios::of(&folder));
        let mine = ScenarioFile::load(&path)?;
        act(&mut app, Action::Scenario(mine))?;
        start(&mut app);
        let level = |app: &App| {
            let world = &app.world().resource::<SimState>().world;
            world.fighters.first().map(|f| f.level)
        };

        let before = look_again(&mut app);
        assert!(before > 0, "an unchanged file started the fight again");
        write(&shipped.replace("levels: [1]", "levels: [4]"))?;
        look_again(&mut app);
        assert_eq!(level(&app), Some(4), "the change was not taken up");
        assert_eq!(app.world().resource::<Draft>().file.groups[0].levels, [4]);

        start(&mut app);
        write("(version: 1, groups: [")?;
        let held = look_again(&mut app);
        assert!(frame(&mut app) > held, "a bad file stopped the fight");
        assert_eq!(level(&app), Some(4));
        let why = app.world().resource::<Watch>().error.clone();
        assert!(why.is_some_and(|why| why.contains("mine.ron")), "no error");

        write(&shipped.replace("levels: [1]", "levels: [6]"))?;
        look_again(&mut app);
        assert_eq!(level(&app), Some(6), "a mended file was not taken up");
        assert_eq!(app.world().resource::<Watch>().error, None);
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())
    }

    /// The panels drawn once, as bevy_egui would run them.
    fn draw_panel(app: &mut App, context: &mut egui::Context) -> Result<(), String> {
        use bevy::ecs::system::RunSystemOnce;
        context.begin_pass(egui::RawInput::default());
        let drawn: Result = app
            .world_mut()
            .run_system_once(panel)
            .map_err(|e| e.to_string())?;
        drawn.map_err(|e| e.to_string())?;
        // Nothing draws them here, and egui panics if they are just dropped.
        context.end_pass().textures_delta.clear();
        Ok(())
    }

    #[test]
    fn keys_typed_in_the_name_field_do_not_move_the_fighter() -> Result<(), String> {
        let mut app = sandbox()?;
        start(&mut app);
        app.insert_resource(Tab::Editor)
            .init_resource::<bevy_egui::EguiUserTextures>();
        let entity = app.world_mut().spawn(bevy_egui::PrimaryEguiContext).id();
        let mut context = app
            .world_mut()
            .get_mut::<bevy_egui::EguiContext>(entity)
            .ok_or("no context")?
            .get_mut()
            .clone();
        draw_panel(&mut app, &mut context)?;
        context.memory_mut(|m| m.request_focus(egui::Id::new(editor::NAME_FIELD)));
        draw_panel(&mut app, &mut context)?;
        press(&mut app, KeyCode::KeyW);
        frame(&mut app);
        let keys = app.world().resource::<ButtonInput<KeyCode>>();
        assert!(!keys.pressed(KeyCode::KeyW), "a typed W walks");
        Ok(())
    }

    /// The sandbox playing its own copy of the duel, kept in a folder of the test's.
    fn in_a_folder(test: &str) -> Result<(App, PathBuf), String> {
        let folder = std::env::temp_dir().join(format!("warband-{test}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let duel = ScenarioFile::find(Path::new(SCENARIOS), "duel")?;
        duel.save(&folder)?;
        let mut app = sandbox()?;
        app.insert_resource(Scenarios::of(&folder));
        act(&mut app, Action::Scenario(duel))?;
        Ok((app, folder))
    }

    fn set_level(app: &mut App, level: u8) -> Result<(), String> {
        let mut draft = app.world_mut().resource_mut::<Draft>();
        draft.file.groups.first_mut().ok_or("no group")?.levels = vec![level];
        Ok(())
    }

    /// The level of the first fighter of the fight in play.
    fn level(app: &App) -> Option<u8> {
        let fighters = &app.world().resource::<SimState>().world.fighters;
        fighters.first().map(|f| f.level)
    }

    /// The watch looks, and what it finds is taken in.
    fn look(app: &mut App) -> Result<(), String> {
        use bevy::ecs::system::RunSystemOnce;
        app.world_mut()
            .run_system_once(|mut stage: Stage| {
                if let Some(Ok(file)) = stage.watch.poll() {
                    stage.take_in(file);
                }
            })
            .map_err(|e| e.to_string())
    }

    #[test]
    fn play_it_fights_the_draft_unsaved() -> Result<(), String> {
        let mut app = sandbox()?;
        set_level(&mut app, 5)?;
        act(&mut app, Action::PlayDraft)?;
        assert_eq!(level(&app), Some(5), "the edit is not in the fight");
        assert!(app.world().resource::<Draft>().dirty());
        Ok(())
    }

    #[test]
    fn what_is_saved_is_played_and_listed() -> Result<(), String> {
        let (mut app, folder) = in_a_folder("saved")?;
        set_level(&mut app, 5)?;
        act(&mut app, Action::SaveDraft("mine".to_owned()))?;
        let played = level(&app);
        let listed = app.world().resource::<Scenarios>().offered.len();
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        assert_eq!(played, Some(5), "the saved file is not played");
        assert_eq!(listed, 2, "the saved file is not listed");
        Ok(())
    }

    #[test]
    fn a_save_that_will_not_be_listed_says_so() -> Result<(), String> {
        let (mut app, folder) = in_a_folder("unlisted")?;
        app.world_mut().resource_mut::<Draft>().file.player = None;
        act(&mut app, Action::SaveDraft("x".to_owned()))?;
        let said = app.world().resource::<Draft>().error.clone();
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        let said = said.unwrap_or_default();
        assert!(said.contains("not in the Scenario list"), "`{said}`");
        Ok(())
    }

    #[test]
    fn picking_a_scenario_does_not_drop_unsaved_edits() -> Result<(), String> {
        let mut app = sandbox()?;
        set_level(&mut app, 5)?;
        let other = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-twenty")?;
        act(&mut app, Action::Scenario(other.clone()))?;
        let draft = app.world().resource::<Draft>();
        assert_eq!(draft.file.name, "duel", "the edits were thrown away");
        assert!(draft.dirty() && draft.error.is_some());
        act(&mut app, Action::PlayDraft)?;
        assert_eq!(level(&app), Some(5));
        act(&mut app, Action::DiscardDraft)?;
        assert!(!app.world().resource::<Draft>().dirty(), "not discarded");
        assert_eq!(level(&app), Some(1), "the discarded fight runs on");
        act(&mut app, Action::Scenario(other))?;
        assert_eq!(
            app.world().resource::<Draft>().file.name,
            "champion-v-twenty"
        );
        Ok(())
    }

    #[test]
    fn a_change_on_disk_keeps_the_edits_and_says_save_replaces_it() -> Result<(), String> {
        let (mut app, folder) = in_a_folder("under")?;
        set_level(&mut app, 5)?;
        let path = folder.join("duel.ron");
        let mut theirs = ScenarioFile::load(&path)?;
        theirs.groups.first_mut().ok_or("no group")?.levels = vec![4];
        theirs.save(&folder)?;
        look(&mut app)?;
        let draft = app.world().resource::<Draft>();
        let kept = draft.file.groups.first().map(|g| g.levels.clone());
        assert_eq!(kept, Some(vec![5]), "the edits were thrown away");
        assert!(draft.replaces_a_change(), "nothing says Save replaces it");
        // Neither Play it nor another click on a scenario drops the warning.
        act(&mut app, Action::PlayDraft)?;
        let other = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-twenty")?;
        act(&mut app, Action::Scenario(other))?;
        let draft = app.world().resource::<Draft>();
        assert!(draft.replaces_a_change(), "the warning is gone");
        assert!(
            draft
                .error
                .as_deref()
                .is_some_and(|e| e.contains("Save replaces"))
        );
        act(&mut app, Action::DiscardDraft)?;
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        assert!(!app.world().resource::<Draft>().replaces_a_change());
        assert_eq!(level(&app), Some(4), "Discard did not take the file");
        Ok(())
    }

    #[test]
    fn play_it_leaves_out_those_past_the_end_of_a_group() -> Result<(), String> {
        let mut app = sandbox()?;
        let crowd = ScenarioFile::find(Path::new(SCENARIOS), "crowd-500")?;
        act(&mut app, Action::Scenario(crowd))?;
        {
            let mut draft = app.world_mut().resource_mut::<Draft>();
            draft.file.player = None;
            draft.file.groups.first_mut().ok_or("no group")?.count = 10;
        }
        act(&mut app, Action::PlayDraft)?;
        let error = app.world().resource::<Draft>().error.clone();
        assert_eq!(error, None, "Play it refused");
        let fighters = app.world().resource::<SimState>().world.fighters.len();
        assert_eq!(fighters, 260);
        Ok(())
    }

    #[test]
    fn a_comment_saved_to_the_file_leaves_the_drafts_fight() -> Result<(), String> {
        let (mut app, folder) = in_a_folder("comment")?;
        set_level(&mut app, 5)?;
        act(&mut app, Action::PlayDraft)?;
        let path = folder.join("duel.ron");
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        std::fs::write(&path, format!("// a note\n{text}")).map_err(|e| e.to_string())?;
        look(&mut app)?;
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        assert_eq!(level(&app), Some(5), "the fight went back to the file's");
        Ok(())
    }

    #[test]
    fn a_shot_stops_at_its_step_and_writes_the_picture() -> Result<(), String> {
        use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
        let path = std::env::temp_dir().join(format!("warband-shot-{}.png", std::process::id()));
        let shot = Shot {
            path: path.clone(),
            step: 5,
        };
        shot::clear(&shot)?;
        let mut app = sandbox()?;
        let mut gate = Gate::default();
        gate.frame(true, false);
        gate.frame(true, true);
        app.insert_resource(shot).insert_resource(Waiting(gate));
        let you = |app: &App| {
            let sim = app.world().resource::<SimState>();
            sim.world.fighters.first().map(|f| f.pos)
        };
        let stood = you(&app);
        for _ in 0..60 {
            // Somebody leans on W while the picture is being made.
            app.world_mut()
                .resource_mut::<InputLatch>()
                .frame(RawInput {
                    focused: true,
                    mv: Vec2::Y,
                    ..RawInput::default()
                });
            frame(&mut app);
        }
        assert_eq!(you(&app), stood, "the held key moved the fighter");
        assert_eq!(frame(&mut app), 5, "not held at the asked step");
        let world = app.world_mut();
        let mut asked = world.query_filtered::<Entity, With<Screenshot>>();
        let asked: Vec<Entity> = asked.iter(world).collect();
        let [entity] = asked[..] else {
            return Err(format!("{} pictures asked for", asked.len()));
        };
        world.trigger(ScreenshotCaptured {
            entity,
            image: Image::default(),
        });
        let written = path.is_file();
        std::fs::remove_file(&path).map_err(|e| format!("no picture: {e}"))?;
        assert!(written);
        let exits = world.resource::<Messages<AppExit>>();
        let mut left = exits.iter_current_update_messages();
        assert_eq!(left.next(), Some(&AppExit::Success));
        Ok(())
    }

    #[test]
    fn the_arguments_say_what_to_play_and_what_to_picture() {
        let read = |args: &str| arguments(args.split_whitespace().map(str::to_owned));
        assert_eq!(read(""), Ok(Args::default()));
        assert_eq!(
            read("--shot out.png --at-step 90 --panel run-many duel"),
            Ok(Args {
                scenario: Some("duel".to_owned()),
                shot: Some(Shot {
                    path: "out.png".into(),
                    step: 90
                }),
                tab: Tab::RunMany,
            })
        );
        for wrong in [
            "--shot",
            "--at-step 3",
            "--shot a.png --at-step soon",
            "--panel tools",
            "duel crowd-500",
            "--sho a.png",
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    /// A frame, a sixtieth of a second after the last.
    fn timed_frame(app: &mut App) {
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(16));
        frame(app);
    }

    /// The left button, as the computer reports it and as the fight gathers it.
    fn left_button(app: &mut App, down: bool) {
        let world = app.world_mut();
        let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
        if down {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
        world.resource_mut::<InputLatch>().frame(RawInput {
            primary_down: down,
            focused: true,
            ..RawInput::default()
        });
    }

    #[test]
    fn a_click_is_logged_with_its_time_and_steps() -> Result<(), String> {
        let (mut app, folder) = logged("click")?;
        start(&mut app);
        timed_frame(&mut app);
        left_button(&mut app, true);
        for _ in 0..8 {
            timed_frame(&mut app);
        }
        left_button(&mut app, false);
        for _ in 0..30 {
            timed_frame(&mut app);
        }
        let account = account_in(&folder)?;
        assert!(
            account.contains("attack: button held 128 ms (0 steps"),
            "{account}"
        );
        Ok(())
    }

    #[test]
    fn closing_the_sandbox_ends_the_log() -> Result<(), String> {
        let (mut app, folder) = logged("quit")?;
        start(&mut app);
        frame(&mut app);
        app.world_mut().write_message(AppExit::Success);
        app.world_mut().run_schedule(Last);
        let account = account_in(&folder)?;
        assert!(
            account.contains("Ended: the sandbox was closed"),
            "{account}"
        );
        Ok(())
    }

    #[test]
    fn a_played_fight_leaves_a_log_that_replays() -> Result<(), String> {
        let (mut app, folder) = logged("played")?;
        frame(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        for i in 0..120 {
            frame(&mut app);
            if i == 40 {
                let tuned = Tuning {
                    walk_speed: 5.5,
                    ..app.world().resource::<Game>().0.tuning.clone()
                };
                act(&mut app, Action::Tune(tuned))?;
                app.world_mut()
                    .resource_mut::<ButtonInput<MouseButton>>()
                    .release(MouseButton::Left);
            }
        }
        act(&mut app, Action::Restart)?;
        let account = account_in(&folder)?;
        for said in [
            "replays exactly",
            "the tuning was changed",
            "Ended: restarted",
        ] {
            assert!(account.contains(said), "no `{said}` in:\n{account}");
        }
        Ok(())
    }

    /// The controller's fighting buttons as the computer reports them and as the
    /// fight gathers them.
    fn pad_holds(app: &mut App, pad: RawPad) {
        let world = app.world_mut();
        let mut pads = world.query::<&mut Gamepad>();
        for mut on in pads.iter_mut(world) {
            for (button, down) in [
                (GamepadButton::RightTrigger, pad.primary_down),
                (GamepadButton::RightTrigger2, pad.secondary_down),
                (GamepadButton::LeftTrigger, pad.guard_down),
                (GamepadButton::South, pad.dodge_down),
                (GamepadButton::West, pad.shove_down),
            ] {
                if down {
                    on.digital_mut().press(button);
                } else {
                    on.digital_mut().release(button);
                }
            }
        }
        world.resource_mut::<InputLatch>().frame(RawInput {
            focused: true,
            pad,
            ..RawInput::default()
        });
    }

    const RB: RawPad = RawPad {
        primary_down: true,
        secondary_down: false,
        guard_down: false,
        dodge_down: false,
        shove_down: false,
        pick_prev_down: false,
        pick_next_down: false,
        order_down: false,
        fire_down: false,
    };
    const RT: RawPad = RawPad {
        primary_down: false,
        secondary_down: true,
        ..RB
    };

    /// One frame with `pad` down, and then `after` frames with nothing.
    fn pad_taps(app: &mut App, pad: RawPad, after: u32) {
        pad_holds(app, pad);
        timed_frame(app);
        pad_holds(app, RawPad::default());
        for _ in 0..after {
            timed_frame(app);
        }
    }

    fn with_a_pad(test: &str) -> Result<(App, PathBuf, Entity), String> {
        let (mut app, folder) = logged(test)?;
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        start(&mut app);
        Ok((app, folder, pad))
    }

    fn assert_says(account: &str, lines: &[&str]) {
        for line in lines {
            assert!(account.contains(line), "no `{line}` in:\n{account}");
        }
    }

    #[test]
    fn the_controller_is_logged_as_it_was_pressed() -> Result<(), String> {
        let (mut app, folder, _) = with_a_pad("pad")?;
        pad_taps(&mut app, RT, 5);
        pad_taps(&mut app, RB, 100);
        let guard_and_dodge = RawPad {
            guard_down: true,
            dodge_down: true,
            ..RawPad::default()
        };
        pad_taps(&mut app, guard_and_dodge, 5);
        let path = log::latest(&folder)?;
        let written = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        for button in ["Heavy", "Attack", "Guard", "Dodge"] {
            let line = format!("button:{button},device:Pad,down:true");
            assert!(written.contains(&line), "no `{line}` in:\n{written}");
        }
        assert_says(
            &account_in(&folder)?,
            &[
                "attack: heavy button (right trigger) held 16 ms -> HEAVY, swung\n",
                "press: quick button (right bumper) held 16 ms -> started nothing, you were busy",
            ],
        );
        Ok(())
    }

    #[test]
    fn the_shove_buttons_are_logged() -> Result<(), String> {
        let (mut app, folder, _) = with_a_pad("shove")?;
        let x = RawPad {
            shove_down: true,
            ..RawPad::default()
        };
        pad_taps(&mut app, x, 5);
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyF);
        timed_frame(&mut app);
        let path = log::latest(&folder)?;
        let written = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        for device in ["Pad", "Desk"] {
            let line = format!("button:Shove,device:{device},down:true");
            assert!(written.contains(&line), "no `{line}` in:\n{written}");
        }
        Ok(())
    }

    #[test]
    fn a_trigger_and_bumper_on_one_step_are_told_as_one_heavy() -> Result<(), String> {
        let (mut app, folder, _) = with_a_pad("together")?;
        pad_holds(&mut app, RT);
        // A drawn frame with no step in it, so the bumper is logged after.
        app.world_mut().run_schedule(PreUpdate);
        let world = app.world_mut();
        for mut pad in world.query::<&mut Gamepad>().iter_mut(world) {
            pad.digital_mut().clear();
        }
        let both = RawPad {
            primary_down: true,
            ..RT
        };
        pad_taps(&mut app, both, 100);
        assert_says(
            &account_in(&folder)?,
            &[
                "attack: heavy button (right trigger) held 32 ms -> HEAVY, swung\n",
                "press: quick button (right bumper) -> no attack of its own",
            ],
        );
        Ok(())
    }

    #[test]
    fn a_bumper_after_a_waiting_trigger_is_told_as_folded_into_it() -> Result<(), String> {
        let (mut app, folder, _) = with_a_pad("waiting")?;
        // A quick, then both asked for late in its 33 steps.
        pad_taps(&mut app, RB, 26);
        pad_taps(&mut app, RT, 2);
        pad_taps(&mut app, RB, 100);
        assert_says(
            &account_in(&folder)?,
            &[
                "attack: heavy button (right trigger) held 16 ms, pressed",
                "-> HEAVY, swung\n",
                "press: quick button (right bumper) held 16 ms -> no attack of its own: the \
                 heavy button's attack was already waiting",
            ],
        );
        Ok(())
    }

    #[test]
    fn losing_the_controller_in_use_holds_the_fight_and_is_logged() -> Result<(), String> {
        let (mut app, folder, pad) = with_a_pad("lost")?;
        pad_taps(&mut app, RB, 3);
        app.world_mut().entity_mut(pad).remove::<Gamepad>();
        let held = frame(&mut app);
        assert_eq!(frame(&mut app), held, "the fight went on without the pad");
        let said = app.world().resource::<Game>().0.message.clone();
        assert_eq!(said.as_deref(), Some(PAD_LOST));
        press(&mut app, KeyCode::KeyW);
        frame(&mut app);
        assert!(frame(&mut app) > held, "a press did not go on");
        assert_eq!(app.world().resource::<Game>().0.message, None);
        assert_says(&account_in(&folder)?, &["the controller disconnected"]);
        Ok(())
    }

    #[test]
    fn a_spare_controller_dropping_out_does_not_stop_a_mouse_fight() -> Result<(), String> {
        let mut app = sandbox()?;
        let pad = app.world_mut().spawn(Gamepad::default()).id();
        start(&mut app);
        let before = frame(&mut app);
        app.world_mut().entity_mut(pad).remove::<Gamepad>();
        frame(&mut app);
        assert!(frame(&mut app) > before, "the fight was held");
        Ok(())
    }
}
