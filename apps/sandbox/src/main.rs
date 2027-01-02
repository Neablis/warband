//! The permanent testing program: `cargo run -p sandbox -- [scenario]`, where the
//! scenario is a name in `content/scenarios/` or a path to a `.ron` file.
//!
//! `--debug` adds the fine-tuned controls: the tuning sliders, the
//! scenario editor and Run many on the left window's tabs, and the
//! declutter toggles and frame times on the battle selector.
//! Without it the panels are the game-facing ones: controls, and
//! picking a scenario or generating a battle. `--panel
//! controls|editor|run-many|tuning` picks the left window's tab
//! (a fine-tuned tab implies `--debug`), and `--shot <png>
//! --at-step <n>` takes a picture of that step and leaves;
//! `--shot-count` with `--shot-every` takes a numbered sequence.
//!
//! Every fight is written to `fight-logs/`; `cargo run -p sandbox -- log [file]`
//! gives a readable account of one, by default the latest.

mod cli;
mod controls;
mod editor;
mod log;
mod many;
mod panel;
mod session;
mod shot;
mod soundtrack;
mod stage;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::app::{RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy::ecs::system::SystemParam;
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, EguiInput, egui};
use sim::combat::Event;
use sim::policy::Player;
use sim::scenario_file::ScenarioFile;
use view::draw::canopy::CanopyFade;
use view::feel::Impact;
use view::input::{InputLatch, PointerOverPanel};
use view::report::fall_line;
use view::{Blend, Gathering, SimState, Stepping};

use cli::offered;
use log::{LogBook, Why};
use many::Many;
use panel::PanelView;
use session::{Gate, Session};
use shot::Shot;
use stage::{Action, Stage};

fn main() -> AppExit {
    cli::run()
}

pub(crate) const TUNING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/tuning.ron");
/// Where the scenario files are, however the program is started.
pub(crate) const SCENARIOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
/// Where the soundtrack is, however the program is started.
pub(crate) const MUSIC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/music");
/// Where the sounds of the ground are, however the program is started.
pub(crate) const AMBIENCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/ambience");
/// Where the sounds of the blows are, however the program is started.
pub(crate) const SOUNDS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/sounds");
/// Where the fight logs go, however the program is started.
pub(crate) const LOGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fight-logs");
pub(crate) const SEED: u64 = 1;
/// The seeds fought for a picture of the Run many tab.
pub(crate) const SHOT_RUN: u32 = 400;
/// Drawn frames the frame-time readout looks back over: two seconds at 60 a second.
pub(crate) const FRAMES_TOLD: usize = 120;
/// How wide the left window's tabs and their contents are.
pub(crate) const LEFT_WIDTH: f32 = 248.0;
/// How often the file in play is looked at for a change.
pub(crate) const LOOK_EVERY: Duration = Duration::from_millis(500);
/// What is shown while the fight is held for a controller that dropped out.
pub(crate) const PAD_LOST: &str =
    "The controller disconnected. A button or key goes on with the fight.";

#[derive(Resource)]
pub(crate) struct Game(pub(crate) Session);

#[derive(Resource)]
pub(crate) struct Logs(pub(crate) LogBook);

/// Where scenarios are saved, and those the panel offers from there.
#[derive(Resource)]
pub(crate) struct Scenarios {
    pub(crate) folder: PathBuf,
    pub(crate) offered: Vec<ScenarioFile>,
}

impl Scenarios {
    pub(crate) fn of(folder: &Path) -> Scenarios {
        Scenarios {
            folder: folder.to_owned(),
            offered: offered(folder),
        }
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.folder.join(format!("{name}.ron"))
    }
}

/// The left window's tabs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Tab {
    #[default]
    Controls,
    Editor,
    RunMany,
    Tuning,
}

/// Each tab, as `--panel` names it and as it is labelled.
pub(crate) const TABS: [(Tab, &str, &str); 4] = [
    (Tab::Controls, "controls", "Controls"),
    (Tab::Editor, "editor", "Editor"),
    (Tab::RunMany, "run-many", "Run many"),
    (Tab::Tuning, "tuning", "Tuning"),
];

/// How long the latest frames took.
#[derive(Default)]
pub(crate) struct FrameTimes(VecDeque<Duration>);

impl FrameTimes {
    pub(crate) fn add(&mut self, frame: Duration) {
        if self.0.len() >= FRAMES_TOLD {
            self.0.pop_front();
        }
        self.0.push_back(frame);
    }

    pub(crate) fn told(&self) -> String {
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
pub(crate) struct FallLine(pub(crate) Option<String>);

#[derive(Resource, Default)]
pub(crate) struct Waiting(pub(crate) Gate);

/// `--debug` was given: show the fine-tuned controls. Off, the
/// panels are only what a player needs.
#[derive(Resource, Default)]
pub(crate) struct DebugMode(pub(crate) bool);

/// A panel is being typed in, so the keys are its and not the fight's.
#[derive(Resource, Default)]
pub(crate) struct Typing(pub(crate) bool);

/// Whether the paused character examine panel shows. Off by default, explicit C only:
/// pausing is how you look at who you are holding. C toggles it.
#[derive(Resource, Default)]
pub(crate) struct ExamineShown(pub(crate) bool);

/// Keys that belong to the computer, such as those of Cmd-Tab, and the
/// sandbox's own, which do their one job and do not start the fight.
const NOT_A_START: [KeyCode; 20] = [
    KeyCode::KeyR,
    KeyCode::KeyT,
    KeyCode::KeyP,
    KeyCode::KeyN,
    KeyCode::KeyV,
    KeyCode::KeyO,
    KeyCode::KeyC,
    // Q and E pick a seat and a squad; neither should also start the
    // fight, or the first Q both starts it and leaves the soldier.
    KeyCode::KeyQ,
    KeyCode::KeyE,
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

/// The systems that run the fight.
pub(crate) fn fight(app: &mut App) {
    app.init_resource::<Waiting>()
        .init_resource::<DebugMode>()
        .init_resource::<Typing>()
        .init_resource::<ExamineShown>()
        .init_resource::<Many>()
        .init_resource::<CanopyFade>()
        .init_resource::<soundtrack::Place>()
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
                soundtrack::set_the_scene,
                shot::take.run_if(resource_exists::<Shot>),
            ),
        )
        .add_systems(FixedUpdate, step.in_set(Stepping))
        .add_systems(Last, log_the_quit);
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
pub(crate) fn no_tab_focus(mut inputs: Query<&mut EguiInput>) {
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
    (window, over_panel): (Single<&Window, With<PrimaryWindow>>, Res<PointerOverPanel>),
    (mut waiting, mut latch): (ResMut<Waiting>, ResMut<InputLatch>),
    (mut time, mut game, sim): (ResMut<Time<Virtual>>, ResMut<Game>, Res<SimState>),
) {
    // Command-seat planning before tick 0 is not the starting press.
    let planning = waiting.0.waiting()
        && sim.world.tick == 0
        && sim.driver.possessed.is_none()
        && (game.0.paused || sim.world.line_fight);
    let pressed = !planning
        && (keys.get_just_pressed().any(|k| !NOT_A_START.contains(k))
            || (!over_panel.0 && mouse.get_just_pressed().next().is_some())
            || pads
                .iter()
                .any(|p| p.get_just_pressed().any(|b| !PAD_NOT_A_START.contains(b))));
    if waiting.0.frame(window.focused, pressed) {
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
        if records
            .shot
            .as_ref()
            .is_some_and(|s| s.due().is_some_and(|due| world.tick >= due))
        {
            break;
        }
        // A held fight takes no command, so a press waits for the next step.
        let mut command = latch.take();
        let playing = driver.possessed;
        impact.player = playing;
        events.clear();
        game.0
            .commanders_decide(world, playing, records.shot.is_some());
        if records.shot.is_some() {
            // In a picture's fight nobody is at the controls, whatever is
            // touched — so the AI stands in for the possessed fighter at
            // their own skill, and the camera follows someone fighting,
            // not someone standing still in the middle of the frame.
            let skill = playing
                .and_then(|you| world.fighters.iter().find(|f| f.id == you))
                .map_or(0.5, |you| you.ai_skill);
            command = driver.step_stood_in(world, Some(Player::Ai(skill)), playing, events);
        } else {
            driver.step(world, command, events);
        }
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
            // While waiting, P is the banner's Start battle.
            KeyCode::KeyP if stage.waiting.0.waiting() => Action::Start,
            KeyCode::KeyP => Action::Pause,
            KeyCode::KeyN => Action::Step,
            KeyCode::Minus => Action::Slower,
            KeyCode::Equal => Action::Faster,
            KeyCode::Tab => Action::NextFighter,
            KeyCode::KeyV => Action::Watch,
            KeyCode::KeyO => Action::Overlays,
            // C is fall back while fighting; it only toggles the
            // character panel before the start or while paused,
            // where that panel shows.
            KeyCode::KeyC if stage.game.0.paused || stage.waiting.0.waiting() => Action::Examine,
            _ => continue,
        };
        stage.act(action);
    }
}

/// The panel system: draws through a read-only view, then does what was
/// asked. The mutation lives here and in `Stage::act`, never in `panel`.
fn panel_system(
    mut contexts: EguiContexts,
    mut stage: Stage,
    mut over_panel: ResMut<PointerOverPanel>,
    mut typing: ResMut<Typing>,
    mut tab: ResMut<Tab>,
    time: Res<Time<Real>>,
    mut frames: Local<FrameTimes>,
) -> Result {
    frames.add(time.delta());
    // Before the battle (waiting or paused at tick 0) a placement
    // order puts the troops there instantly; once it runs, orders
    // are ghost plans the troops walk to.
    if let Some(ui) = &mut stage.command {
        ui.pre_battle =
            stage.sim.world.tick == 0 && (stage.waiting.0.waiting() || stage.game.0.paused);
    }
    let context = contexts.ctx_mut()?;
    let view = PanelView {
        session: &stage.game.0,
        sim: &stage.sim,
        fallen: stage.fallen.0.as_deref(),
        latch: &stage.latch,
        waiting: &stage.waiting.0,
        examine: stage.examine.0,
        overlays: *stage.overlays,
        canopy: *stage.canopy,
        selected: stage.command.as_ref().and_then(|ui| ui.selected),
        feel: *stage.feel,
        draft_dirty: stage.draft.dirty(),
        unsaved: stage.unsaved(),
        offered: &stage.scenarios.offered,
        watch_error: stage.watch.error.as_deref(),
        many: &stage.many,
        debug: stage.debug.0,
        music: &stage.music,
    };
    let told = frames.told();
    let actions = panel::draw(context, &view, &mut stage.draft, &mut tab, &told);
    if let Some(id) = stage.game.0.take_select_squad_request() {
        let standing = stage.sim.world.squads().iter().any(|s| {
            s.id == id
                && s.members.iter().any(|m| {
                    stage
                        .sim
                        .world
                        .fighters
                        .iter()
                        .any(|f| f.id == *m && f.health > 0.0)
                })
        });
        if standing && let Some(ui) = &mut stage.command {
            ui.selected = Some(id);
        }
    }
    over_panel.0 = panel::pointer_is_the_panels(context);
    typing.0 = panel::is_typing(context);
    for action in actions {
        stage.act(action);
    }
    Ok(())
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
