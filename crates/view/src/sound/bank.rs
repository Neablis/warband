//! The recordings of the fight's sounds, and how loud each is.

use std::path::Path;

use bevy::prelude::*;
use serde::Deserialize;

use super::Sound;
use crate::music::read_ogg;

/// `sounds.ron`, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BankFile {
    sounds: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    sound: Sound,
    /// Ogg Vorbis files beside `sounds.ron`, which take turns. None leaves it made
    /// from numbers.
    #[serde(default)]
    files: Vec<String>,
    /// 0 to 1.
    volume: f32,
}

pub(super) struct Recorded {
    sound: Sound,
    pub(super) volume: f32,
    pub(super) takes: Vec<AudioSource>,
}

/// The recordings there are. A sound with none is made from numbers instead, and
/// one the file leaves out is so at its full volume.
#[derive(Resource, Default)]
pub struct Bank(Vec<Recorded>);

impl Bank {
    /// Reads `sounds.ron` in `folder`, and every file it names.
    pub fn load(folder: &Path) -> Result<Bank, String> {
        let list = folder.join("sounds.ron");
        let shown = list.display();
        let text = std::fs::read_to_string(&list).map_err(|e| format!("{shown}: {e}"))?;
        let file: BankFile = ron::from_str(&text).map_err(|e| format!("{shown}: {e}"))?;
        let mut sounds: Vec<Recorded> = Vec::new();
        for entry in file.sounds {
            let Entry {
                sound,
                files,
                volume,
            } = entry;
            if sounds.iter().any(|known| known.sound == sound) {
                return Err(format!("{shown}: {sound:?} is given twice"));
            }
            if !(0.0..=1.0).contains(&volume) {
                return Err(format!("{shown}: {sound:?}: volume is not from 0 to 1"));
            }
            let takes = files.iter().map(|name| read_ogg(&folder.join(name)));
            sounds.push(Recorded {
                sound,
                volume,
                takes: takes.collect::<Result<_, _>>()?,
            });
        }
        Ok(Bank(sounds))
    }

    pub(super) fn of(&self, sound: Sound) -> Option<&Recorded> {
        self.0.iter().find(|recorded| recorded.sound == sound)
    }
}

#[cfg(test)]
mod tests {
    use bevy::audio::{Decodable, Source};

    use super::*;

    const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/sounds");

    #[test]
    fn every_shipped_recording_is_short_and_starts_at_once() -> Result<(), String> {
        let bank = Bank::load(Path::new(SHIPPED))?;
        for recorded in &bank.0 {
            for take in &recorded.takes {
                let source = take.decoder();
                // Samples of every channel in a second.
                let second = usize::from(source.channels().get())
                    * usize::try_from(source.sample_rate().get()).map_err(|e| e.to_string())?;
                let samples: Vec<f32> = source.collect();
                let sound = recorded.sound;
                assert!(samples.len() < second * 2, "{sound:?} is too long");
                // A blow heard late is heard as somebody else's.
                let mut start = samples.iter().take(second / 20);
                assert!(start.any(|s| s.abs() > 0.05), "{sound:?} starts late");
            }
        }
        Ok(())
    }
}
