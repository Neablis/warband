//! The permanent testing program: `cargo run -p sandbox -- [scenario]`.

mod session;

use bevy::app::{RunFixedMainLoop, RunFixedMainLoopSystems};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use sim::combat::Event;
use sim::scenario::{builtin, by_name};
use sim::tuning::Tuning;
use view::feel::Flashes;
use view::input::{InputLatch, PointerOverPanel};
use view::report::fall_line;
use view::{SimState, Stepping, ViewPlugin};

use session::{Gate, Session};

/// Where the numbers are, however the program is started.
const TUNING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/tuning.ron");
const SEED: u64 = 1;

#[derive(Resource)]
struct Game(Session);

/// The line shown once the person's fighter has fallen.
#[derive(Resource, Default)]
struct FallLine(Option<String>);

#[derive(Resource, Default)]
struct Waiting(Gate);

/// Keys that belong to the computer, such as those of Cmd-Tab, and R, which
/// only ever restarts.
const NOT_A_START: [KeyCode; 9] = [
    KeyCode::KeyR,
    KeyCode::SuperLeft,
    KeyCode::SuperRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
];

fn main() -> AppExit {
    let session = match load(std::env::args().nth(1)) {
        Ok(session) => session,
        Err(message) => {
            eprintln!("{message}");
            return AppExit::error();
        }
    };
    let (world, driver) = session.restart();
    App::new()
        .add_plugins(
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
        .init_resource::<FallLine>()
        .add_plugins(fight)
        .add_systems(EguiPrimaryContextPass, panel)
        .run()
}

/// The systems that run the fight.
fn fight(app: &mut App) {
    app.init_resource::<Waiting>()
        .add_systems(
            RunFixedMainLoop,
            hold.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        )
        .add_systems(Update, restart)
        .add_systems(FixedUpdate, step.in_set(Stepping));
}

fn load(scenario: Option<String>) -> Result<Session, String> {
    let name = scenario.unwrap_or_else(|| "duel".to_owned());
    let scenario = by_name(&name).ok_or_else(|| {
        let names: Vec<String> = builtin().into_iter().map(|s| s.name).collect();
        format!("no scenario `{name}`; there are: {}", names.join(", "))
    })?;
    let text = std::fs::read_to_string(TUNING).map_err(|e| format!("{TUNING}: {e}"))?;
    let tuning = Tuning::from_ron(&text).map_err(|e| format!("{TUNING}: {e}"))?;
    Ok(Session {
        scenario,
        tuning,
        seed: SEED,
    })
}

/// Starts the fight on the first press and stops it while the window is away.
fn hold(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    over_panel: Res<PointerOverPanel>,
    mut waiting: ResMut<Waiting>,
    mut latch: ResMut<InputLatch>,
    mut time: ResMut<Time<Virtual>>,
) {
    let key = keys.get_just_pressed().any(|k| !NOT_A_START.contains(k));
    let click = !over_panel.0 && mouse.get_just_pressed().next().is_some();
    if waiting.0.frame(window.focused, key || click) {
        // Starting is all that the first press does.
        latch.swallow();
    }
    // Stopping the clock also stops flashes, and the blend between steps.
    if waiting.0.runs() {
        time.unpause();
    } else {
        time.pause();
    }
}

fn step(
    waiting: Res<Waiting>,
    game: Res<Game>,
    mut sim: ResMut<SimState>,
    mut latch: ResMut<InputLatch>,
    mut fallen: ResMut<FallLine>,
) {
    let SimState {
        world,
        driver,
        events,
    } = &mut *sim;
    // The clock stops a frame late, so a step can still come due.
    if !waiting.0.runs() {
        events.clear();
        return;
    }
    let command = latch.take();
    *events = driver.step(world, command);
    game.0.after_step(world, driver);
    for event in events.iter() {
        if let Event::Fell {
            who, kind, caught, ..
        } = *event
            && Some(who) == game.0.player()
        {
            fallen.0 = Some(fall_line(kind, caught));
        }
    }
}

fn restart(
    keys: Res<ButtonInput<KeyCode>>,
    game: Res<Game>,
    mut sim: ResMut<SimState>,
    mut fallen: ResMut<FallLine>,
    mut flashes: ResMut<Flashes>,
    mut waiting: ResMut<Waiting>,
    mut latch: ResMut<InputLatch>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        let (world, driver) = game.0.restart();
        *sim = SimState {
            world,
            driver,
            events: Vec::new(),
        };
        fallen.0 = None;
        *flashes = Flashes::default();
        waiting.0.restart();
        latch.swallow();
    }
}

const CONTROLS: [(&str, &str); 6] = [
    ("W A S D", "move"),
    ("Mouse", "aim"),
    ("Left click", "quick attack; hold for a heavy"),
    ("Right click", "guard; during your wind-up, feint"),
    ("Space", "dodge"),
    ("R", "fight again"),
];

fn panel(
    mut contexts: EguiContexts,
    game: Res<Game>,
    sim: Res<SimState>,
    fallen: Res<FallLine>,
    waiting: Res<Waiting>,
    mut over_panel: ResMut<PointerOverPanel>,
) -> Result {
    let context = contexts.ctx_mut()?;
    egui::Window::new("Controls")
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .resizable(false)
        .show(context, |ui| {
            ui.label(format!("Scenario: {}", game.0.scenario.name));
            egui::Grid::new("controls").show(ui, |ui| {
                for (input, does) in CONTROLS {
                    ui.strong(input);
                    ui.label(does);
                    ui.end_row();
                }
            });
        });
    let won = sim.world.winner().is_some() && fallen.0.is_none();
    let headline = fallen.0.as_deref().or(won.then_some("You won"));
    if let Some(headline) = headline {
        egui::Area::new(egui::Id::new("outcome"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 60.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        let white = egui::Color32::WHITE;
                        ui.label(egui::RichText::new(headline).size(24.0).color(white));
                        ui.label(egui::RichText::new("R: fight again").color(white));
                    });
                });
            });
    }
    let notice = if waiting.0.waiting() {
        Some("Press a key or click to start. That press only starts the fight.")
    } else if waiting.0.paused() {
        Some("Paused while the window is not in front")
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
    over_panel.0 = context.egui_wants_pointer_input();
    Ok(())
}

#[cfg(test)]
mod tests {
    use bevy::ecs::schedule::ScheduleLabel;
    use view::input::RawInput;

    use super::*;

    /// The sandbox's fight systems, with no window on screen.
    fn sandbox() -> Result<App, String> {
        let session = load(None)?;
        let (world, driver) = session.restart();
        let mut app = App::new();
        app.insert_resource(SimState {
            world,
            driver,
            events: Vec::new(),
        })
        .insert_resource(Game(session))
        .init_resource::<FallLine>()
        .init_resource::<InputLatch>()
        .init_resource::<PointerOverPanel>()
        .init_resource::<Flashes>()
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
            RunFixedMainLoop.intern(),
            FixedUpdate.intern(),
            Update.intern(),
        ] {
            world.run_schedule(schedule);
        }
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        world.resource_mut::<ButtonInput<MouseButton>>().clear();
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
                attack_down: true,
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
}
