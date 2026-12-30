//! Sounds made from numbers, so there are no files to ship, and playing them.

use bevy::audio::Volume;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A heavy being drawn back.
    Creak,
    /// A blow landing.
    Thud,
    /// A blow stopped by a shield.
    Clang,
    /// A guard giving way.
    Crack,
    /// Somebody going down.
    Fall,
    /// A blow cutting air.
    Whoosh,
    /// A shove pinning its target.
    Thump,
}

impl Sound {
    pub const ALL: [Sound; 7] = [
        Sound::Creak,
        Sound::Thud,
        Sound::Clang,
        Sound::Crack,
        Sound::Fall,
        Sound::Whoosh,
        Sound::Thump,
    ];

    /// Seconds it lasts.
    fn length(self) -> f32 {
        match self {
            Sound::Creak => 0.45,
            Sound::Thud => 0.16,
            Sound::Clang => 0.4,
            Sound::Crack => 0.3,
            Sound::Fall => 0.4,
            Sound::Whoosh => 0.22,
            Sound::Thump => 0.14,
        }
    }
}

/// Samples a second.
const RATE: u16 = 22_050;
/// The most of one sound that plays at once.
const MOST: usize = 4;

/// The wave at `t` seconds, `along` of the way through, from -1 to 1. `noise`
/// is white, and `soft` the same with the hiss taken off.
fn sample(sound: Sound, t: f32, along: f32, noise: f32, soft: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    // A tone whose pitch slides from `from` to `to` over the whole sound.
    let slide = |from: f32, to: f32| TAU * t * (from + (to - from) * along / 2.0);
    let fade = 1.0 - along;
    match sound {
        Sound::Creak => {
            let saw = (slide(70.0, 260.0) / TAU).fract() * 2.0 - 1.0;
            // It catches as it goes, like wood under strain.
            let catches = 0.6 + 0.4 * (TAU * 27.0 * t).sin();
            saw * catches * 0.35 * (PI * along).sin()
        }
        Sound::Thud => (slide(160.0, 60.0).sin() * 0.8 + soft * 0.6) * fade * fade,
        Sound::Clang => {
            // Partials that are not whole multiples ring like metal.
            let ring = (TAU * 920.0 * t).sin() * 0.45
                + (TAU * 1_427.0 * t).sin() * 0.35
                + (TAU * 2_380.0 * t).sin() * 0.2;
            let strike = if t < 0.012 { noise * 0.6 } else { 0.0 };
            ring * fade.powi(3) + strike
        }
        Sound::Crack => {
            // Two snaps, and something heavy under them.
            let snap =
                |at: f32| (1.0 - (t - at) * 18.0).clamp(0.0, 1.0) * f32::from(u8::from(t >= at));
            noise * (snap(0.0) + snap(0.07)) * 0.6 + slide(220.0, 50.0).sin() * fade * 0.5
        }
        Sound::Fall => (slide(95.0, 35.0).sin() * 0.9 + soft * 0.4) * fade * fade,
        Sound::Whoosh => soft * (PI * along).sin().powi(2) * 0.9,
        // Low and short, with none of a blow's noise.
        Sound::Thump => slide(110.0, 70.0).sin() * fade,
    }
}

/// The sound as a WAV file: one channel of 16 bits.
pub fn synth(sound: Sound) -> Vec<u8> {
    // Short sounds, so the count is small and positive.
    let count = (sound.length() * f32::from(RATE)) as u16;
    let mut seed: u32 = 0x2545_f491;
    let mut soft = 0.0;
    let mut data = Vec::with_capacity(usize::from(count) * 2);
    for n in 0..count {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = f32::from((seed >> 16) as u16) / 32_768.0 - 1.0;
        soft += (noise - soft) * 0.15;
        let t = f32::from(n) / f32::from(RATE);
        let along = f32::from(n) / f32::from(count);
        let level = sample(sound, t, along, noise, soft).clamp(-1.0, 1.0);
        data.extend(((level * f32::from(i16::MAX)) as i16).to_le_bytes());
    }
    wav(&data)
}

fn wav(data: &[u8]) -> Vec<u8> {
    let length = u32::try_from(data.len()).unwrap_or(u32::MAX);
    let rate = u32::from(RATE);
    let mut file = Vec::with_capacity(data.len() + 44);
    file.extend(b"RIFF");
    file.extend(length.saturating_add(36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    // Plain samples, one channel.
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    // Two bytes to a sample, sixteen bits.
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(length.to_le_bytes());
    file.extend(data);
    file
}

/// Every sound, ready to play.
#[derive(Resource)]
pub(crate) struct Sounds(Vec<(Sound, Handle<AudioSource>)>);

/// A sound that is still playing.
#[derive(Component)]
pub(crate) struct Playing(Sound);

#[cfg(test)]
impl Playing {
    pub(crate) fn sound(&self) -> Sound {
        self.0
    }
}

#[cfg(test)]
impl Sounds {
    /// Every sound with nothing behind it, so a test needs no assets.
    pub(crate) fn silent() -> Self {
        Sounds(Sound::ALL.map(|s| (s, Handle::default())).to_vec())
    }
}

pub(crate) fn setup(mut commands: Commands, mut assets: ResMut<Assets<AudioSource>>) {
    let sounds = Sound::ALL.map(|sound| {
        let bytes = synth(sound).into();
        (sound, assets.add(AudioSource { bytes }))
    });
    commands.insert_resource(Sounds(sounds.to_vec()));
}

/// Which of `wanted` may start, with `playing` already going.
fn allowed(wanted: &[Sound], playing: &[Sound]) -> Vec<Sound> {
    let mut going = playing.to_vec();
    wanted
        .iter()
        .copied()
        .filter(|sound| {
            let room = going.iter().filter(|s| *s == sound).count() < MOST;
            if room {
                going.push(*sound);
            }
            room
        })
        .collect()
}

/// The sounds asked for since they were last played.
#[derive(Resource, Default)]
pub(crate) struct Wanted(pub(crate) Vec<Sound>);

pub(crate) fn play(
    mut commands: Commands,
    mut wanted: ResMut<Wanted>,
    feel: Res<crate::feel::FeelSettings>,
    sounds: Option<Res<Sounds>>,
    playing: Query<&Playing>,
) {
    let asked = std::mem::take(&mut wanted.0);
    let Some(sounds) = sounds else {
        return;
    };
    if feel.volume <= 0.0 {
        return;
    }
    let going: Vec<Sound> = playing.iter().map(|p| p.0).collect();
    for sound in allowed(&asked, &going) {
        let Some((_, source)) = sounds.0.iter().find(|(s, _)| *s == sound) else {
            continue;
        };
        commands.spawn((
            Playing(sound),
            AudioPlayer(source.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(feel.volume)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The four bytes at `at`, as a number.
    fn number(file: &[u8], at: usize) -> Option<u32> {
        let bytes = file.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_le_bytes(bytes))
    }

    #[test]
    fn sounds_are_valid_wav_and_under_one_second() -> Result<(), &'static str> {
        for sound in Sound::ALL {
            let file = synth(sound);
            assert!(file.starts_with(b"RIFF"), "{sound:?} is not RIFF");
            assert_eq!(file.get(8..12), Some(&b"WAVE"[..]), "{sound:?} is not WAVE");
            let held = number(&file, 40).ok_or("no data length")?;
            assert_eq!(
                usize::try_from(held).ok(),
                Some(file.len() - 44),
                "{sound:?} says the wrong length"
            );
            assert!(
                held < u32::from(RATE) * 2,
                "{sound:?} lasts a second or more"
            );
            let loud = file
                .get(44..)
                .ok_or("no data")?
                .as_chunks::<2>()
                .0
                .iter()
                .any(|s| i16::from_le_bytes(*s).unsigned_abs() > 3_000);
            assert!(loud, "{sound:?} is all but silent");
        }
        Ok(())
    }

    #[test]
    fn no_more_than_four_of_a_sound_play_at_once() {
        let asked = [Sound::Clang, Sound::Clang, Sound::Thud];
        let going = [Sound::Clang; 3];
        assert_eq!(allowed(&asked, &going), [Sound::Clang, Sound::Thud]);
    }
}
