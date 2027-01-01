//! The soundtrack. Each part does one job and knows nothing of the next:
//!
//! - `scene` reads the fight and settles on a `Moment`, and how fierce it is.
//! - `playlist` is the data: every track, with when and where it suits. Given a
//!   moment and a place it names the best track.
//! - `mixer` plays that track: fading, pausing, resuming and how loud.
//!
//! The program says what the fight cannot, such as where it is, in `Setting`.
//! Adding music is data alone: see `content/music/README.md`. Nothing here
//! changes the fight.

use bevy::prelude::*;
use sim::fighter::Side;

use crate::{Stepping, stepped};

mod mixer;
mod playlist;
mod scene;

pub use playlist::Playlist;
pub(crate) use playlist::{at_least_nothing, read_ogg};
pub(crate) use scene::Heat;
pub use scene::Moment;

/// What the program tells the music about the fight.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Setting {
    /// Where the fight is, most telling first, as in `["bridge", "forest"]`.
    /// They are the names tracks give in `music.ron`; one no track gives is
    /// passed over.
    pub places: Vec<String>,
    /// The side whose winning is good news. Blue, unless told.
    pub side: Option<Side>,
    /// The fight is stopped while the person thinks.
    pub held: bool,
    /// The window is not in front.
    pub away: bool,
}

pub(crate) struct MusicPlugin;

impl Plugin for MusicPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Setting>()
            .init_resource::<Playlist>()
            .init_resource::<scene::Heat>()
            .init_resource::<scene::Director>()
            .init_resource::<mixer::Mixer>()
            .add_systems(FixedUpdate, scene::listen.after(Stepping).run_if(stepped))
            .add_systems(Update, (scene::direct, mixer::cue, mixer::mix).chain());
    }
}

#[cfg(test)]
mod tests;
