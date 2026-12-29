//! The permanent testing program: `cargo run -p sandbox -- [scenario]`.

mod session;

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use sim::combat::Event;
use sim::scenario::{builtin, by_name};
use sim::tuning::Tuning;
use view::feel::Flashes;
use view::input::{InputLatch, PointerOverPanel};
use view::report::fall_line;
use view::{SimState, Stepping, ViewPlugin};

use session::Session;

/// Where the numbers are, however the program is started.
const TUNING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/tuning.ron");
const SEED: u64 = 1;

#[derive(Resource)]
struct Game(Session);

/// The line shown once the person's fighter has fallen.
#[derive(Resource, Default)]
struct FallLine(Option<String>);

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
        .add_systems(Update, restart)
        .add_systems(FixedUpdate, step.in_set(Stepping))
        .add_systems(EguiPrimaryContextPass, panel)
        .run()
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

fn step(
    game: Res<Game>,
    mut sim: ResMut<SimState>,
    mut latch: ResMut<InputLatch>,
    mut fallen: ResMut<FallLine>,
) {
    let command = latch.take();
    let SimState {
        world,
        driver,
        events,
    } = &mut *sim;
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
    over_panel.0 = context.egui_wants_pointer_input();
    Ok(())
}
