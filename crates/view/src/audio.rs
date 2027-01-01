//! What the music, the ambience and the blows share: where the person listens
//! from, and how loud each thing that is playing is.

use bevy::audio::Volume;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::draw::Zoom;
use crate::figure::PIXELS_PER_METRE;

/// Where the person listens from: the middle of the view.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Ears {
    /// In metres.
    pub at: Vec2,
    /// Metres at which a sound has faded to nothing. It grows as the view zooms out.
    pub reach: f32,
}

impl Default for Ears {
    fn default() -> Self {
        Ears {
            at: Vec2::ZERO,
            reach: LEAST_REACH,
        }
    }
}

/// How far past the corner of the view is still heard, as a share of the way there.
const PAST_THE_EDGE: f32 = 1.5;
/// Metres, however small or large the window is.
const LEAST_REACH: f32 = 12.0;
const MOST_REACH: f32 = 50.0;
/// The share of the reach within which a sound is at its full loudness.
const CLOSE: f32 = 0.25;

impl Ears {
    fn over(at: Vec2, window: Vec2, zoom: Zoom) -> Ears {
        let corner = window.length() / 2.0 / zoom.scale() / PIXELS_PER_METRE;
        Ears {
            at,
            reach: (corner * PAST_THE_EDGE).clamp(LEAST_REACH, MOST_REACH),
        }
    }

    /// How loud something at `place` is, from 0, out of earshot, to 1, close by.
    pub fn hear(&self, place: Vec2) -> f32 {
        fading(self.at.distance(place) / self.reach)
    }

    /// `hear`, for the roar of many, which carries three times as far.
    pub(crate) fn hear_far(&self, place: Vec2) -> f32 {
        fading(self.at.distance(place) / (self.reach * 3.0))
    }
}

/// 1 up to `CLOSE` of the way, then down to 0 at all of it, quickly at first.
fn fading(way: f32) -> f32 {
    let left = ((1.0 - way) / (1.0 - CLOSE)).clamp(0.0, 1.0);
    left * left
}

/// Moves the ears to where the camera looks.
pub(crate) fn listen_from(
    camera: Query<&Transform, With<Camera2d>>,
    window: Query<&Window, With<PrimaryWindow>>,
    zoom: Res<Zoom>,
    mut ears: ResMut<Ears>,
) {
    let (Ok(camera), Ok(window)) = (camera.single(), window.single()) else {
        return;
    };
    let at = camera.translation.truncate() / PIXELS_PER_METRE;
    ears.set_if_neq(Ears::over(at, window.size(), *zoom));
}

/// How loud something that goes on playing is meant to be, 1 being as recorded.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Loudness(pub f32);

/// Tells the speakers. There is no sink until a sound starts, nor ever with
/// nothing to play on.
pub(crate) fn turn_up(mut playing: Query<(&Loudness, &mut AudioSink)>) {
    for (loudness, mut sink) in &mut playing {
        sink.set_volume(Volume::Linear(loudness.0.clamp(0.0, 1.0)));
    }
}

/// `now`, moved towards `to` by no more than `most`.
pub(crate) fn towards(now: f32, to: f32, most: f32) -> f32 {
    now + (to - now).clamp(-most, most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_fades_with_distance_and_carries_further_zoomed_out() {
        let window = Vec2::new(1280.0, 720.0);
        let near = Ears::over(Vec2::new(5.0, 0.0), window, Zoom::default());
        assert_eq!(near.hear(Vec2::new(6.0, 0.0)), 1.0, "close by is not full");
        // The side of the view is 10 m from its middle.
        let edge = near.hear(Vec2::new(15.0, 0.0));
        assert!((0.1..0.6).contains(&edge), "{edge} at the side of the view");
        assert_eq!(near.hear(Vec2::new(60.0, 0.0)), 0.0, "heard from 55 m");
        let out = Ears::over(Vec2::new(5.0, 0.0), window, Zoom::default().stepped(-2));
        assert!(
            out.hear(Vec2::new(15.0, 0.0)) > edge,
            "zooming out brought nothing closer"
        );
    }
}
