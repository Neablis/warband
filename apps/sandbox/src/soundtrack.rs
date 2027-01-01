//! What the sandbox tells the music, and the controls for what is heard.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui;
use view::SimState;
use view::feel::FeelSettings;
use view::ground;
use view::music::{Playlist, Setting};

use crate::Game;
use crate::panel::PanelView;
use crate::stage::Action;

/// The place picked in the panel, over the one the ground gives.
#[derive(Resource, Default)]
pub(crate) struct Place(pub(crate) Option<String>);

/// What the panel calls leaving the music to the ground.
const HERE: &str = "this battlefield";

#[derive(SystemParam)]
pub(crate) struct Soundtrack<'w> {
    playlist: Res<'w, Playlist>,
    pub(crate) place: ResMut<'w, Place>,
}

/// Keeps the music told of what it cannot read from the fight.
pub(crate) fn set_the_scene(
    window: Single<&Window, With<PrimaryWindow>>,
    mut game: ResMut<Game>,
    sim: Res<SimState>,
    place: Res<Place>,
    mut setting: ResMut<Setting>,
) {
    game.0.settle_seat(&sim.driver);
    let told = Setting {
        places: place.0.as_ref().map_or_else(
            || ground::places(sim.world.terrain.as_ref()),
            |picked| vec![picked.clone()],
        ),
        side: Some(game.0.side(&sim.world, &sim.driver)),
        held: game.0.paused && sim.world.tick > 0,
        away: !window.focused,
    };
    setting.set_if_neq(told);
}

pub(crate) fn controls(
    ui: &mut egui::Ui,
    view: &PanelView<'_>,
    feel: &mut FeelSettings,
    actions: &mut Vec<Action>,
) {
    for (level, name) in [
        (&mut feel.music, "music"),
        (&mut feel.ambience, "surroundings"),
        (&mut feel.volume, "battle"),
    ] {
        ui.add(egui::Slider::new(level, 0.0..=1.0).text(name));
    }
    ui.horizontal(|ui| {
        ui.label("Music for");
        let mut picked = view.music.place.0.as_deref();
        let shown = picked.unwrap_or(HERE);
        egui::ComboBox::from_id_salt("music-place")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut picked, None, HERE);
                for place in view.music.playlist.places() {
                    ui.selectable_value(&mut picked, Some(place), place);
                }
            });
        if picked != view.music.place.0.as_deref() {
            actions.push(Action::Place(picked.map(str::to_owned)));
        }
    });
}
