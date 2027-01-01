//! What the battlefield sounds like before anyone draws a sword: a river, the
//! trees, the wind, a cave, and the roar of a battle too big to hear blow by blow.
//!
//! `content/ambience/ambience.ron` says which loop belongs to which ground. Each is
//! as loud as there is ground of its kind around the view, and they sink together
//! as blows land. Nothing here changes the fight.

use std::path::Path;

use bevy::audio::Volume;
use bevy::prelude::*;
use serde::Deserialize;
use sim::terrain::TerrainKind;

use crate::SimState;
use crate::audio::{Ears, Loudness, towards};
use crate::feel::FeelSettings;
use crate::ground::Around;
use crate::music::{Heat, Setting, at_least_nothing, read_ogg};
use crate::sound::Roar;

/// `ambience.ron`, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AmbienceFile {
    fade: f32,
    melee: f32,
    beds: Vec<BedEntry>,
}

/// What a loop is the sound of.
#[derive(Clone, Debug, Deserialize)]
enum Source {
    /// Ground of these kinds in earshot.
    Ground(Vec<TerrainKind>),
    /// Blows too many or too far to be heard by themselves.
    Battle,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BedEntry {
    /// An Ogg Vorbis file beside `ambience.ron`, that loops without a join.
    file: String,
    from: Source,
    /// How much of it is enough for full loudness: the share of the ground in
    /// earshot, or for a battle the blows in the last second or so.
    plenty: f32,
    /// 0 to 1.
    volume: f32,
}

struct Bed {
    entry: BedEntry,
    source: AudioSource,
}

/// Every loop there is. The default has none, and is silent.
#[derive(Resource, Default)]
pub struct Ambience {
    /// Seconds a loop takes to come or go.
    fade: f32,
    /// The share of their loudness the ground's loops keep in the fiercest melee.
    melee: f32,
    beds: Vec<Bed>,
}

impl Ambience {
    /// Reads `ambience.ron` in `folder`, and every file it names.
    pub fn load(folder: &Path) -> Result<Ambience, String> {
        let list = folder.join("ambience.ron");
        let shown = list.display();
        let text = std::fs::read_to_string(&list).map_err(|e| format!("{shown}: {e}"))?;
        let file: AmbienceFile = ron::from_str(&text).map_err(|e| format!("{shown}: {e}"))?;
        if !at_least_nothing(file.fade) {
            return Err(format!("{shown}: fade is not a number of seconds"));
        }
        if !(0.0..=1.0).contains(&file.melee) {
            return Err(format!("{shown}: melee is not from 0 to 1"));
        }
        let mut beds = Vec::with_capacity(file.beds.len());
        for entry in file.beds {
            let name = &entry.file;
            if !(0.0..=1.0).contains(&entry.volume) {
                return Err(format!("{shown}: {name}: volume is not from 0 to 1"));
            }
            if !at_least_nothing(entry.plenty) || entry.plenty <= 0.0 {
                return Err(format!("{shown}: {name}: plenty is not more than 0"));
            }
            let source = read_ogg(&folder.join(name))?;
            beds.push(Bed { entry, source });
        }
        Ok(Ambience {
            fade: file.fade,
            melee: file.melee,
            beds,
        })
    }

    /// How loud each loop should be, in their order, 1 being as recorded. `fierce`
    /// is how hard the fighting is, 0 to 1.
    fn levels(&self, around: &Around, roar: f32, fierce: f32, feel: &FeelSettings) -> Vec<f32> {
        let wanted = |bed: &Bed| match &bed.entry.from {
            Source::Ground(kinds) => (around.share(kinds) / bed.entry.plenty).min(1.0),
            Source::Battle => roar / (roar + bed.entry.plenty),
        };
        let ground = |bed: &Bed| matches!(bed.entry.from, Source::Ground(_));
        let shares: Vec<f32> = self.beds.iter().map(wanted).collect();
        // Where many kinds meet they share the loudness of one, not add to it.
        let together: f32 = (self.beds.iter().zip(&shares))
            .filter(|(bed, _)| ground(bed))
            .map(|(_, share)| share * share)
            .sum();
        let crowding = together.max(1.0).sqrt();
        let sunk = 1.0 + (self.melee - 1.0) * fierce;
        let each = self.beds.iter().zip(shares);
        each.map(|(bed, share)| {
            let over_all = if ground(bed) {
                sunk / crowding * feel.ambience
            } else {
                feel.volume
            };
            share * bed.entry.volume * over_all
        })
        .collect()
    }
}

/// A loop that has been started, by its place in the list.
#[derive(Component)]
struct Playing(usize);

/// Seconds between looks at the ground. The loudness slides in between.
const LOOK_EVERY: f32 = 0.2;

/// What was around at the last look.
#[derive(Default)]
struct Seen {
    around: Around,
    since: f32,
}

fn sound_out(
    mut commands: Commands,
    (ambience, feel): (Res<Ambience>, Res<FeelSettings>),
    (sim, setting, heat): (Option<Res<SimState>>, Res<Setting>, Res<Heat>),
    (ears, roar, time): (Res<Ears>, Res<Roar>, Res<Time<Real>>),
    mut seen: Local<Option<Seen>>,
    mut sources: ResMut<Assets<AudioSource>>,
    mut playing: Query<(&Playing, &mut Loudness, Option<&AudioSink>)>,
) {
    let Some(sim) = sim.filter(|_| !ambience.beds.is_empty()) else {
        return;
    };
    let passed = time.delta_secs();
    let look = || Seen {
        around: Around::of(sim.world.terrain.as_ref(), &ears),
        since: 0.0,
    };
    let now = seen.get_or_insert_with(look);
    now.since += passed;
    if now.since >= LOOK_EVERY {
        *now = look();
    }
    // A fight stopped while the person thinks goes quiet, and the river does not.
    let (roar, fierce) = if setting.held {
        (0.0, 0.0)
    } else {
        (roar.0, heat.fierceness())
    };
    let mut wanted = ambience.levels(&now.around, roar, fierce, &feel);
    if setting.away {
        wanted.fill(0.0);
    }
    let step = if ambience.fade > 0.0 {
        passed / ambience.fade
    } else {
        1.0
    };
    for (bed, mut loudness, sink) in &mut playing {
        let Some(to) = wanted.get_mut(bed.0).map(std::mem::take) else {
            continue;
        };
        loudness.0 = towards(loudness.0, to, step);
        if let Some(sink) = sink {
            // One nobody can hear costs nothing.
            if loudness.0 > 0.0 || to > 0.0 {
                sink.play();
            } else {
                sink.pause();
            }
        }
    }
    // What is still wanted has not been started.
    let started: Vec<usize> = playing.iter().map(|(bed, _, _)| bed.0).collect();
    for (at, (bed, to)) in (0..).zip(ambience.beds.iter().zip(wanted)) {
        if to > 0.0 && !started.contains(&at) {
            commands.spawn((
                Name::new("ambience"),
                Playing(at),
                Loudness(0.0),
                AudioPlayer(sources.add(bed.source.clone())),
                PlaybackSettings::LOOP.with_volume(Volume::SILENT),
            ));
        }
    }
}

pub(crate) struct AmbiencePlugin;

impl Plugin for AmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ambience>()
            .add_systems(Update, sound_out.after(crate::audio::listen_from));
    }
}

#[cfg(test)]
mod tests;
