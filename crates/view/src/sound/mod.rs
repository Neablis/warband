//! The fight's own sounds: which are heard, how loud, and playing them.
//!
//! - `synth` makes a sound from numbers, for any with no recording.
//! - `bank` is the data: the recordings of each sound. See `content/sounds/README.md`.
//!
//! A big fight asks for hundreds of sounds a second. The nearest few are played,
//! with room always left for the person's own, and the rest are only counted: they are the roar
//! of battle that the ambience plays underneath.

use std::num::NonZeroUsize;

use bevy::audio::Volume;
use bevy::prelude::*;
use serde::Deserialize;
use sim::world::STEPS_PER_SECOND;

use crate::SimState;
use crate::audio::Ears;

mod bank;
mod synth;

pub use bank::Bank;
use bank::Under;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Sound {
    /// A heavy being drawn back.
    Creak,
    /// A blow landing.
    Thud,
    /// A blow stopped by a shield.
    Clang,
    /// A blow stopped by a blade.
    Parry,
    /// A guard giving way.
    Crack,
    /// Somebody going down.
    Fall,
    /// A blow cutting air.
    Whoosh,
    /// A shove pinning its target.
    Thump,
    /// An arrow let go.
    Loose,
    /// An arrow landing in somebody.
    Pierce,
    /// An arrow stopped by a guard.
    Stick,
}

impl Sound {
    pub const ALL: [Sound; 11] = [
        Sound::Creak,
        Sound::Thud,
        Sound::Clang,
        Sound::Parry,
        Sound::Crack,
        Sound::Fall,
        Sound::Whoosh,
        Sound::Thump,
        Sound::Loose,
        Sound::Pierce,
        Sound::Stick,
    ];
}

/// The most of one sound, and of all of them, that play at once.
const MOST: usize = 4;
const MOST_IN_ALL: usize = 16;
/// How many of those are kept for the person's own blows, which are never lost in
/// a crowd's.
const KEPT: usize = 1;
const KEPT_IN_ALL: usize = 4;
/// Too quiet to be worth one of them.
const FAINT: f32 = 0.05;
/// How many others playing make one half as strong. Together they then grow
/// louder slowly, however many there are.
const CROWD: f32 = 2.5;

/// A sound asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Heard {
    pub(crate) sound: Sound,
    /// Where, in metres. Nowhere in particular is close by.
    pub(crate) at: Option<Vec2>,
    /// The person did it, or had it done to them.
    pub(crate) mine: bool,
}

/// The sounds asked for since they were last played.
#[derive(Resource, Default)]
pub(crate) struct Wanted(pub(crate) Vec<Heard>);

/// A sound ready to play, with the recordings that take turns.
struct Ready {
    sound: Sound,
    volume: f32,
    takes: Vec<Handle<AudioSource>>,
    under: Option<Under<Handle<AudioSource>>>,
    /// How many of it have played.
    turn: usize,
}

/// Every sound, ready to play.
#[derive(Resource)]
pub(crate) struct Sounds(Vec<Ready>);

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
        let silent = |sound| Ready {
            sound,
            volume: 1.0,
            takes: vec![Handle::default()],
            under: None,
            turn: 0,
        };
        Sounds(Sound::ALL.map(silent).into())
    }
}

/// The recordings where there are any, and the made sound where there are none.
pub(crate) fn setup(
    mut commands: Commands,
    bank: Option<Res<Bank>>,
    mut assets: ResMut<Assets<AudioSource>>,
) {
    let sounds = Sound::ALL.map(|sound| {
        let recorded = bank.as_ref().and_then(|bank| bank.of(sound));
        let volume = recorded.map_or(1.0, |r| r.volume);
        let mut sources = recorded.map_or_else(Vec::new, |r| r.takes.clone());
        if sources.is_empty() {
            let bytes = synth::synth(sound).into();
            sources.push(AudioSource { bytes });
        }
        let under = recorded.and_then(|r| r.under.as_ref()).map(|u| Under {
            volume: u.volume,
            one_in: u.one_in,
            takes: u.takes.iter().map(|s| assets.add(s.clone())).collect(),
        });
        Ready {
            sound,
            volume,
            takes: sources.into_iter().map(|s| assets.add(s)).collect(),
            under,
            turn: 0,
        }
    });
    commands.insert_resource(Sounds(sounds.into()));
}

/// The blows nobody heard by themselves, each fading over a few seconds.
#[derive(Resource, Default)]
pub(crate) struct Roar(pub(crate) f32);

/// The share of the roar that is left a second later.
const DIES_DOWN: f32 = 0.5;

/// One that may start: its place in what was asked for, and how loud it is.
type Started = (usize, f32);

/// Which of `wanted`, each with how near it is, may start with `playing` already
/// going: the loudest first, with room always left for the person's own.
fn allowed(wanted: &[(Heard, f32)], playing: &[Sound]) -> Vec<Started> {
    let mut going = playing.to_vec();
    let mut order: Vec<Started> = (0..).zip(wanted).map(|(n, (_, near))| (n, *near)).collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    order.retain_mut(|(n, near)| {
        let Some((heard, _)) = wanted.get(*n) else {
            return false;
        };
        let (kept, kept_in_all) = if heard.mine {
            (0, 0)
        } else {
            (KEPT, KEPT_IN_ALL)
        };
        let alike = going.iter().filter(|s| **s == heard.sound).count();
        let room = alike + kept < MOST && going.len() + kept_in_all < MOST_IN_ALL;
        if !room || *near < FAINT {
            return false;
        }
        if !heard.mine {
            *near /= 1.0 + going.len() as f32 / CROWD;
        }
        going.push(heard.sound);
        true
    });
    order
}

/// A take, and how fast to play it, for the `turn`th sound: the same blow twice
/// running never sounds the same.
fn varied(turn: usize, takes: usize) -> (usize, f32) {
    const SPEEDS: [f32; 7] = [1.0, 0.95, 1.06, 0.98, 1.03, 0.93, 1.05];
    let speed = SPEEDS.get(turn % SPEEDS.len()).copied().unwrap_or(1.0);
    (turn % takes.max(1), speed)
}

/// Which of `takes` recordings is laid under the `turn`th sound: none, but for the
/// last of every `one_in`.
fn laid_under(turn: usize, one_in: NonZeroUsize, takes: usize) -> Option<usize> {
    let due = turn % one_in == one_in.get() - 1;
    (turn / one_in).checked_rem(takes).filter(|_| due)
}

pub(crate) fn play(
    mut commands: Commands,
    (mut wanted, mut roar): (ResMut<Wanted>, ResMut<Roar>),
    (feel, ears): (Res<crate::feel::FeelSettings>, Res<Ears>),
    sounds: Option<ResMut<Sounds>>,
    playing: Query<&Playing>,
) {
    roar.0 *= DIES_DOWN.powf(1.0 / f32::from(STEPS_PER_SECOND));
    let asked: Vec<(Heard, f32)> = std::mem::take(&mut wanted.0)
        .into_iter()
        .map(|heard| {
            let near = heard
                .at
                .filter(|_| !heard.mine)
                .map_or(1.0, |at| ears.hear(at));
            (heard, near)
        })
        .collect();
    let going: Vec<Sound> = playing.iter().map(|p| p.0).collect();
    let started = allowed(&asked, &going);
    for (n, (heard, _)) in (0..).zip(&asked) {
        if !started.iter().any(|(at, _)| *at == n) {
            roar.0 += heard.at.map_or(1.0, |at| ears.hear_far(at));
        }
    }
    let Some(mut sounds) = sounds.filter(|_| feel.volume > 0.0) else {
        return;
    };
    for (n, near) in started {
        let Some((heard, _)) = asked.get(n) else {
            continue;
        };
        let Some(ready) = sounds.0.iter_mut().find(|r| r.sound == heard.sound) else {
            continue;
        };
        let turn = ready.turn;
        ready.turn = turn.wrapping_add(1);
        let (take, speed) = varied(turn, ready.takes.len());
        let Some(source) = ready.takes.get(take) else {
            continue;
        };
        let at = |volume: f32| {
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(feel.volume * volume * near))
                .with_speed(speed)
        };
        commands.spawn((
            Playing(heard.sound),
            AudioPlayer(source.clone()),
            at(ready.volume),
        ));
        let Some(under) = &ready.under else {
            continue;
        };
        // Part of the same blow, so not one more of those that may play at once.
        if let Some(source) =
            laid_under(turn, under.one_in, under.takes.len()).and_then(|take| under.takes.get(take))
        {
            commands.spawn((AudioPlayer(source.clone()), at(under.volume)));
        }
    }
}

/// A new fight opens quiet.
pub(crate) fn hush(sim: Option<Res<SimState>>, mut roar: ResMut<Roar>) {
    if sim.is_none_or(|sim| sim.world.tick == 0) {
        roar.0 = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(sound: Sound, near: f32, mine: bool) -> (Heard, f32) {
        let at = None;
        (Heard { sound, at, mine }, near)
    }

    /// The places in `wanted` of those that start, in order.
    fn starts(wanted: &[(Heard, f32)], playing: &[Sound]) -> Vec<usize> {
        allowed(wanted, playing).iter().map(|(n, _)| *n).collect()
    }

    #[test]
    fn the_nearest_are_heard_and_no_more_than_a_few_of_each() {
        let crowd = [0.3, 0.9, 0.5, 0.7, 0.01].map(|near| asked(Sound::Clang, near, false));
        assert_eq!(starts(&crowd, &[]), [1, 3, 2]);
        assert_eq!(
            starts(&crowd, &[Sound::Thud; 12]),
            [],
            "a full field got fuller"
        );
        assert_eq!(
            starts(&crowd[4..], &[]),
            [],
            "one too faint to hear took a place"
        );
    }

    #[test]
    fn the_persons_own_blow_is_heard_through_a_crowd() {
        let mine = [asked(Sound::Clang, 1.0, true)];
        let clangs = vec![asked(Sound::Clang, 1.0, false); 9];
        let all = Sound::ALL.map(|sound| asked(sound, 1.0, false)).repeat(4);
        for crowd in [clangs, all] {
            let going: Vec<Sound> = starts(&crowd, &[])
                .into_iter()
                .filter_map(|n| crowd.get(n).map(|(heard, _)| heard.sound))
                .collect();
            let heard = allowed(&mine, &going);
            assert_eq!(heard, [(0, 1.0)], "drowned or turned down by {going:?}");
        }
    }

    #[test]
    fn what_is_laid_under_a_sound_is_rare_and_takes_turns() {
        let laid = |one_in, takes| {
            let under = move |turn| laid_under(turn, one_in, takes).map(|take| (turn, take));
            (0..12).filter_map(under).collect::<Vec<_>>()
        };
        let four = NonZeroUsize::MIN.saturating_add(3);
        assert_eq!(laid(four, 2), [(3, 0), (7, 1), (11, 0)]);
        assert_eq!(laid(four, 0), []);
    }

    #[test]
    fn each_sound_in_a_crowd_is_quieter() {
        let alone = allowed(&[asked(Sound::Thud, 1.0, false)], &[]);
        let crowded = allowed(&[asked(Sound::Thud, 1.0, false)], &[Sound::Clang; 10]);
        assert_eq!(alone, [(0, 1.0)]);
        assert!(crowded.iter().all(|(_, near)| *near < 0.5), "{crowded:?}");
        assert_eq!(crowded.len(), 1);
    }
}
