//! The soundtrack: which music suits the fight as it stands, and fading from one
//! track to the next. What plays when is data, in `content/music/music.ron`.
//!
//! Three steps, each on its own: `Scene::of` reads the fight, `Director` turns
//! that into a `Mood`, and `cue` and `mix` play a track that suits it. Nothing here
//! changes the fight.

use std::path::Path;
use std::sync::Arc;

use bevy::audio::Volume;
use bevy::prelude::*;
use serde::Deserialize;
use sim::fighter::{Side, Stance};
use sim::world::World as Fight;

use crate::SimState;
use crate::feel::FeelSettings;

/// What the music can be asked to say. `music.ron` lists tracks for each.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Mood {
    /// The fight has begun, and it is still anyone's.
    Opening,
    Winning,
    Losing,
    Victory,
    Defeat,
}

impl Mood {
    pub const ALL: [Mood; 5] = [
        Mood::Opening,
        Mood::Winning,
        Mood::Losing,
        Mood::Victory,
        Mood::Defeat,
    ];
}

/// The lead at which the music says so. A first guess, for a playtest to move.
const TIPS_AT: f32 = 0.2;
/// It must fall back to this before the music stops saying so, so that a lead
/// sitting on the line does not flip the music to and fro.
const LEVELS_AT: f32 = 0.1;
/// Seconds a mood lasts before the run of the fight may change it. The end of
/// the fight does not wait.
const HOLD: f32 = 8.0;

/// The fight as the music sees it, from the person's side.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Scene {
    /// Not begun.
    Waiting,
    /// From -1, all but lost, to 1, all but won.
    Fighting {
        lead: f32,
    },
    Won,
    Lost,
    /// Over, with nobody the winner.
    Drawn,
}

impl Scene {
    fn of(fight: &Fight, ours: Side) -> Scene {
        match fight.winner() {
            _ if fight.tick == 0 => Scene::Waiting,
            Some(winner) if winner == ours => Scene::Won,
            Some(_) => Scene::Lost,
            None if fight.is_over() => Scene::Drawn,
            None => Scene::Fighting {
                lead: lead(
                    strength_left(fight, ours),
                    strength_left(fight, other(ours)),
                ),
            },
        }
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Blue => Side::Red,
        Side::Red => Side::Blue,
    }
}

/// How far ahead `ours` is, -1 to 1, as a share of all that is left: late in a
/// long fight, when little is, a small difference decides it.
fn lead(ours: f32, theirs: f32) -> f32 {
    let left = ours + theirs;
    if left > 0.0 {
        (ours - theirs) / left
    } else {
        0.0
    }
}

/// How much of what `side` came with can still fight, 0 to 1. A share, so that
/// one champion against ten starts level.
fn strength_left(fight: &Fight, side: Side) -> f32 {
    let (mut left, mut whole) = (0.0, 0.0);
    for fighter in fight.fighters.iter().filter(|f| f.side == side) {
        let most = fighter.stats.max_health;
        whole += most;
        if fighter.stance != Stance::Down && !fighter.routed {
            left += fighter.health.clamp(0.0, most);
        }
    }
    if whole > 0.0 { left / whole } else { 0.0 }
}

/// Keeps the mood, and decides when it has changed.
#[derive(Resource, Default)]
pub(crate) struct Director {
    mood: Option<Mood>,
    /// Seconds the mood has lasted.
    held: f32,
}

impl Director {
    /// The mood `seconds` on from the last look. `None` is silence.
    fn follow(&mut self, scene: Scene, seconds: f32) -> Option<Mood> {
        self.held += seconds;
        let wanted = match scene {
            Scene::Waiting | Scene::Drawn => None,
            Scene::Won => Some(Mood::Victory),
            Scene::Lost => Some(Mood::Defeat),
            Scene::Fighting { lead } => Some(self.in_battle(lead)),
        };
        if wanted != self.mood {
            self.mood = wanted;
            self.held = 0.0;
        }
        self.mood
    }

    fn in_battle(&self, lead: f32) -> Mood {
        let fits = if lead >= TIPS_AT {
            Mood::Winning
        } else if lead <= -TIPS_AT {
            Mood::Losing
        } else {
            Mood::Opening
        };
        match self.mood {
            Some(now @ (Mood::Opening | Mood::Winning | Mood::Losing)) => {
                let lingers = match now {
                    Mood::Winning => lead > LEVELS_AT,
                    Mood::Losing => lead < -LEVELS_AT,
                    Mood::Opening | Mood::Victory | Mood::Defeat => false,
                };
                if self.held < HOLD || lingers {
                    now
                } else {
                    fits
                }
            }
            // A new fight opens, whatever the last one ended on.
            Some(Mood::Victory | Mood::Defeat) | None => Mood::Opening,
        }
    }
}

/// `music.ron`, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaylistFile {
    fade_out: f32,
    tracks: Vec<TrackEntry>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackEntry {
    /// An Ogg Vorbis file beside `music.ron`.
    file: String,
    moods: Vec<Mood>,
    /// 0 to 1, to bring a loud recording level with the rest.
    volume: f32,
    /// Seconds.
    fade_in: f32,
    /// Plays round and round, rather than once.
    loops: bool,
}

struct Track {
    entry: TrackEntry,
    source: AudioSource,
}

/// The music there is to choose from. The default has none, and is silent.
#[derive(Resource, Default)]
pub struct Playlist {
    /// Seconds.
    fade_out: f32,
    tracks: Vec<Track>,
}

impl Playlist {
    /// Reads `music.ron` in `folder`, and every track it names.
    pub fn load(folder: &Path) -> Result<Playlist, String> {
        let list = folder.join("music.ron");
        let shown = list.display();
        let text = std::fs::read_to_string(&list).map_err(|e| format!("{shown}: {e}"))?;
        let file: PlaylistFile = ron::from_str(&text).map_err(|e| format!("{shown}: {e}"))?;
        if !seconds(file.fade_out) {
            return Err(format!("{shown}: fade_out is not a number of seconds"));
        }
        let tracks = file
            .tracks
            .into_iter()
            .map(|entry| Track::load(folder, entry))
            .collect::<Result<_, _>>()?;
        Ok(Playlist {
            fade_out: file.fade_out,
            tracks,
        })
    }

    /// A track for `mood`, by its place in the list. `turn` goes up by one each
    /// time, so that the tracks for a mood take turns.
    fn choose(&self, mood: Mood, turn: usize) -> Option<usize> {
        let suits = |(_, track): &(usize, &Track)| track.entry.moods.contains(&mood);
        let suited = || self.tracks.iter().enumerate().filter(suits);
        let (at, _) = suited().nth(turn.checked_rem(suited().count())?)?;
        Some(at)
    }
}

fn seconds(given: f32) -> bool {
    given.is_finite() && given >= 0.0
}

impl Track {
    fn load(folder: &Path, entry: TrackEntry) -> Result<Track, String> {
        let path = folder.join(&entry.file);
        let shown = path.display();
        if !(0.0..=1.0).contains(&entry.volume) {
            return Err(format!("{shown}: volume is not from 0 to 1"));
        }
        if !seconds(entry.fade_in) {
            return Err(format!("{shown}: fade_in is not a number of seconds"));
        }
        let bytes: Arc<[u8]> = std::fs::read(&path)
            .map_err(|e| format!("{shown}: {e}"))?
            .into();
        // Bevy ends the program on a file it cannot decode.
        if !bytes.starts_with(b"OggS") {
            return Err(format!("{shown}: not an Ogg file"));
        }
        Ok(Track {
            entry,
            source: AudioSource { bytes },
        })
    }
}

/// A track that is playing, or fading away.
#[derive(Component)]
pub(crate) struct Voice {
    /// Its place in the playlist.
    track: usize,
    /// How far it has faded in, 0 to 1.
    level: f32,
}

/// What is meant to be heard.
#[derive(Resource, Default)]
pub(crate) struct Podium {
    mood: Option<Mood>,
    /// The track meant to be heard. The rest are fading away.
    track: Option<usize>,
    /// Tracks chosen so far.
    turn: usize,
}

/// `level` after `passed` seconds of a fade that takes `whole`.
fn faded(level: f32, up: bool, passed: f32, whole: f32) -> f32 {
    let step = if whole > 0.0 { passed / whole } else { 1.0 };
    (if up { level + step } else { level - step }).clamp(0.0, 1.0)
}

/// Keeps the mood in step with the fight.
pub(crate) fn direct(
    sim: Option<Res<SimState>>,
    time: Res<Time<Virtual>>,
    mut director: ResMut<Director>,
    mut last: Local<u32>,
) {
    if let Some(sim) = sim {
        // The steps went back, so this is another fight, perhaps already going.
        if sim.world.tick < std::mem::replace(&mut *last, sim.world.tick) {
            *director = Director::default();
        }
        let scene = Scene::of(&sim.world, sim.our_side());
        director.follow(scene, time.delta_secs());
    }
}

/// Starts a track that suits the mood when the mood changes.
pub(crate) fn cue(
    mut commands: Commands,
    director: Res<Director>,
    playlist: Res<Playlist>,
    mut podium: ResMut<Podium>,
    mut sources: ResMut<Assets<AudioSource>>,
    voices: Query<&Voice>,
) {
    if director.mood == podium.mood {
        return;
    }
    podium.mood = director.mood;
    podium.track = director
        .mood
        .and_then(|mood| playlist.choose(mood, podium.turn));
    podium.turn = podium.turn.wrapping_add(1);
    // A track that is still going is brought back up, not begun again.
    let going = voices.iter().any(|v| Some(v.track) == podium.track);
    if let Some(at) = podium.track.filter(|_| !going)
        && let Some(track) = playlist.tracks.get(at)
    {
        let settings = if track.entry.loops {
            PlaybackSettings::LOOP
        } else {
            PlaybackSettings::ONCE
        };
        commands.spawn((
            Voice {
                track: at,
                level: 0.0,
            },
            AudioPlayer(sources.add(track.source.clone())),
            settings.with_volume(Volume::SILENT),
        ));
    }
}

/// Fades in the track meant to be heard, and the rest out.
pub(crate) fn mix(
    mut commands: Commands,
    podium: Res<Podium>,
    playlist: Res<Playlist>,
    feel: Res<FeelSettings>,
    real: Res<Time<Real>>,
    game: Res<Time<Virtual>>,
    mut voices: Query<(Entity, &mut Voice, Option<&mut AudioSink>)>,
) {
    // The game's clock stops while the window is away, and the music with it.
    let away = game.is_paused();
    for (entity, mut voice, sink) in &mut voices {
        let Some(track) = playlist.tracks.get(voice.track) else {
            continue;
        };
        let wanted = podium.track == Some(voice.track);
        let up = wanted && !away;
        let whole = if up {
            track.entry.fade_in
        } else {
            playlist.fade_out
        };
        voice.level = faded(voice.level, up, real.delta_secs(), whole);
        let silent = voice.level <= 0.0;
        if silent && !wanted {
            commands.entity(entity).despawn();
            continue;
        }
        // There is none until the track starts, nor ever with nothing to play on.
        let Some(mut sink) = sink else {
            continue;
        };
        sink.set_volume(Volume::Linear(
            voice.level * track.entry.volume * feel.music,
        ));
        if silent && away {
            sink.pause();
        } else {
            sink.play();
        }
    }
}

#[cfg(test)]
#[path = "music_tests.rs"]
mod tests;
