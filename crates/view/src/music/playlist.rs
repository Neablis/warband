//! The music there is, what each track suits, and which suits best.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use bevy::prelude::*;
use lewton::inside_ogg::OggStreamReader;
use serde::Deserialize;

use super::scene::Moment;

/// `music.ron`, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaylistFile {
    fade_out: f32,
    levels: Levels,
    tracks: Vec<TrackEntry>,
}

/// How loud the music is as the fight goes, each a multiple of the track's own
/// volume.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Levels {
    /// Before the fight, and after it.
    pub(super) calm: f32,
    /// The fight is stopped while the person thinks.
    pub(super) held: f32,
    /// Fighting, with nothing landing.
    pub(super) lull: f32,
    /// Blows raining down, which the music must be heard over.
    pub(super) melee: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Levels {
            calm: 1.0,
            held: 1.0,
            lull: 1.0,
            melee: 1.0,
        }
    }
}

impl Levels {
    fn all(self) -> [f32; 4] {
        [self.calm, self.held, self.lull, self.melee]
    }
}

/// A track, and when it is best used.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TrackEntry {
    /// An Ogg Vorbis file beside `music.ron`.
    pub(super) file: String,
    /// The moments it suits.
    pub(super) when: Vec<Moment>,
    /// The places it is for. None means anywhere without music of its own.
    #[serde(default)]
    pub(super) places: Vec<String>,
    /// 0 to 1, to bring a loud recording level with the rest.
    #[serde(default = "full")]
    pub(super) volume: f32,
    /// Seconds.
    #[serde(default = "gently")]
    pub(super) fade_in: f32,
    /// Plays round and round, rather than once.
    #[serde(default = "yes")]
    pub(super) loops: bool,
    /// Called back in the same fight, it goes on from where it left off.
    #[serde(default = "yes")]
    pub(super) resumes: bool,
}

impl TrackEntry {
    /// It can go on from where it left off. One that plays once may have run out.
    pub(super) fn returns(&self) -> bool {
        self.loops && self.resumes
    }
}

fn full() -> f32 {
    1.0
}

fn gently() -> f32 {
    2.5
}

fn yes() -> bool {
    true
}

pub(super) struct Track {
    pub(super) entry: TrackEntry,
    pub(super) source: AudioSource,
}

/// The music there is to choose from. The default has none, and is silent.
#[derive(Resource, Default)]
pub struct Playlist {
    /// Seconds.
    pub(super) fade_out: f32,
    pub(super) levels: Levels,
    pub(super) tracks: Vec<Track>,
}

impl Playlist {
    /// Reads `music.ron` in `folder`, and every track it names.
    pub fn load(folder: &Path) -> Result<Playlist, String> {
        let list = folder.join("music.ron");
        let shown = list.display();
        let text = std::fs::read_to_string(&list).map_err(|e| format!("{shown}: {e}"))?;
        let file: PlaylistFile = ron::from_str(&text).map_err(|e| format!("{shown}: {e}"))?;
        if !at_least_nothing(file.fade_out) {
            return Err(format!("{shown}: fade_out is not a number of seconds"));
        }
        if !file.levels.all().into_iter().all(at_least_nothing) {
            return Err(format!("{shown}: a level is not 0 or more"));
        }
        let tracks = file
            .tracks
            .into_iter()
            .map(|entry| Track::load(folder, entry))
            .collect::<Result<_, _>>()?;
        Ok(Playlist {
            fade_out: file.fade_out,
            levels: file.levels,
            tracks,
        })
    }

    /// Every place that has music of its own, in order.
    pub fn places(&self) -> BTreeSet<&str> {
        let named = self.tracks.iter().flat_map(|t| &t.entry.places);
        named.map(String::as_str).collect()
    }

    /// The tracks that suit best, by their places in the list. Where comes before
    /// when: a forest's only track plays all through a fight there, until it has
    /// one for the moment itself. Then come the tracks for anywhere.
    pub(super) fn best(&self, moment: Moment, places: &[String]) -> Vec<usize> {
        let wheres = places.iter().map(Some).chain([None]);
        for place in wheres {
            for when in moment.or_else() {
                let suits = |entry: &TrackEntry| {
                    entry.when.contains(when)
                        && match place {
                            Some(place) => entry.places.contains(place),
                            None => entry.places.is_empty(),
                        }
                };
                let found: Vec<usize> = (0..)
                    .zip(&self.tracks)
                    .filter(|(_, track)| suits(&track.entry))
                    .map(|(at, _)| at)
                    .collect();
                if !found.is_empty() {
                    return found;
                }
            }
        }
        Vec::new()
    }
}

pub(crate) fn at_least_nothing(given: f32) -> bool {
    given.is_finite() && given >= 0.0
}

/// Whether Bevy can play this, asked of the decoder it uses: it ends the program
/// on a file without Vorbis headers. The first sound is looked for too, but not
/// the rest, which would hold up every start.
pub(super) fn decodes(bytes: &[u8]) -> Result<(), String> {
    let not_vorbis = |e| format!("not an Ogg Vorbis file: {e}");
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).map_err(not_vorbis)?;
    while let Some(samples) = reader.read_dec_packet_itl().map_err(not_vorbis)? {
        if !samples.is_empty() {
            return Ok(());
        }
    }
    Err("there is no sound in it".to_owned())
}

/// The Ogg Vorbis file at `path`, once it is known that Bevy can play it.
pub(crate) fn read_ogg(path: &Path) -> Result<AudioSource, String> {
    let shown = path.display();
    let read = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
    let bytes: Arc<[u8]> = read.into();
    decodes(&bytes).map_err(|e| format!("{shown}: {e}"))?;
    Ok(AudioSource { bytes })
}

impl Track {
    pub(super) fn load(folder: &Path, entry: TrackEntry) -> Result<Track, String> {
        let path = folder.join(&entry.file);
        let shown = path.display();
        if !(0.0..=1.0).contains(&entry.volume) {
            return Err(format!("{shown}: volume is not from 0 to 1"));
        }
        if !at_least_nothing(entry.fade_in) {
            return Err(format!("{shown}: fade_in is not a number of seconds"));
        }
        let source = read_ogg(&path)?;
        Ok(Track { entry, source })
    }
}
