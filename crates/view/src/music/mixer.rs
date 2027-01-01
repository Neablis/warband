//! Plays what the playlist names: one track up, the rest fading away, and all
//! of it louder or softer as the fight goes.

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use bevy::audio::Volume;
use bevy::prelude::*;

use super::Setting;
use super::playlist::{Levels, Playlist};
use super::scene::{Director, Heat, Moment};
use crate::feel::FeelSettings;

/// A track that is playing, fading away, or paused until it is called back.
#[derive(Component)]
pub(super) struct Voice {
    /// Its place in the playlist.
    pub(super) track: usize,
    /// How far it has faded in, 0 to 1.
    pub(super) level: f32,
    /// The fight it was started in, by the director's count.
    fight: u32,
}

#[derive(Resource, Default)]
pub(crate) struct Mixer {
    /// What the track was last chosen for.
    moment: Option<Moment>,
    places: Vec<String>,
    fight: u32,
    /// The voice meant to be heard.
    pub(super) lead: Option<Entity>,
    /// How often each track has been started, by its place in the playlist, so
    /// that those that suit equally take turns.
    started: BTreeMap<usize, u32>,
    /// How loud the fight calls for. It slides, so nothing jumps.
    pub(super) loudness: f32,
}

/// Seconds the loudness takes to go from nothing to a track's own volume.
const SLIDE: f32 = 2.0;

/// How loud the fight calls for.
pub(super) fn called_for(levels: Levels, moment: Option<Moment>, held: bool, heat: &Heat) -> f32 {
    if !moment.is_some_and(Moment::fighting) {
        levels.calm
    } else if held {
        levels.held
    } else {
        levels.lull + (levels.melee - levels.lull) * heat.fierceness()
    }
}

/// `now`, moved towards `to` by no more than `most`.
fn towards(now: f32, to: f32, most: f32) -> f32 {
    now + (to - now).clamp(-most, most)
}

/// `level` after `passed` seconds of a fade that takes `whole`. One turned round
/// half way goes back from where it is.
fn faded(level: f32, up: bool, passed: f32, whole: f32) -> f32 {
    let step = if whole > 0.0 { passed / whole } else { 1.0 };
    towards(level, if up { 1.0 } else { 0.0 }, step)
}

/// Brings up the best track when the moment, the place or the fight changes.
pub(super) fn cue(
    mut commands: Commands,
    director: Res<Director>,
    playlist: Res<Playlist>,
    mut mixer: ResMut<Mixer>,
    mut sources: ResMut<Assets<AudioSource>>,
    voices: Query<(Entity, &Voice)>,
) {
    let same_fight = director.fight == mixer.fight;
    if same_fight && director.moment == mixer.moment && director.places == mixer.places {
        return;
    }
    mixer.fight = director.fight;
    mixer.moment = director.moment;
    mixer.places.clone_from(&director.places);
    let best = director
        .moment
        .map_or_else(Vec::new, |m| playlist.best(m, &director.places));
    let playing = mixer.lead.and_then(|lead| voices.get(lead).ok());
    let suits = |voice: &Voice| voice.fight == director.fight && best.contains(&voice.track);
    if playing.is_some_and(|(_, voice)| suits(voice)) {
        // What is playing suits as well as anything.
        return;
    }
    // One that is paused, or still fading away, is called back.
    let returns = |voice: &Voice| {
        let track = playlist.tracks.get(voice.track);
        track.is_some_and(|t| t.entry.returns())
    };
    let waiting = voices
        .iter()
        .find(|(_, voice)| suits(voice) && returns(voice));
    if let Some((entity, _)) = waiting {
        mixer.lead = Some(entity);
        return;
    }
    let started = |at: &usize| mixer.started.get(at).copied().unwrap_or(0);
    let chosen = best.into_iter().min_by_key(started);
    let found = chosen.and_then(|at| Some((at, playlist.tracks.get(at)?)));
    let Some((at, track)) = found else {
        mixer.lead = None;
        return;
    };
    *mixer.started.entry(at).or_default() += 1;
    let settings = if track.entry.loops {
        PlaybackSettings::LOOP
    } else {
        PlaybackSettings::ONCE
    };
    let voice = Voice {
        track: at,
        level: 0.0,
        fight: director.fight,
    };
    let source = AudioPlayer(sources.add(track.source.clone()));
    let settings = settings.with_volume(Volume::SILENT);
    mixer.lead = Some(commands.spawn((voice, source, settings)).id());
}

/// Fades the track meant to be heard in and the rest out, and pauses or ends
/// those that have gone.
pub(super) fn mix(
    mut commands: Commands,
    (playlist, setting, feel): (Res<Playlist>, Res<Setting>, Res<FeelSettings>),
    (director, heat): (Res<Director>, Res<Heat>),
    time: Res<Time<Real>>,
    mut mixer: ResMut<Mixer>,
    mut voices: Query<(Entity, &mut Voice, Option<&mut AudioSink>)>,
) {
    let passed = time.delta_secs();
    let wanted = called_for(playlist.levels, director.moment, setting.held, &heat);
    mixer.loudness = towards(mixer.loudness, wanted, passed / SLIDE);
    let fighting = director.moment.is_some_and(Moment::fighting);
    for (entity, mut voice, sink) in &mut voices {
        let Some(track) = playlist.tracks.get(voice.track) else {
            continue;
        };
        let leads = mixer.lead == Some(entity);
        let up = leads && !setting.away;
        let whole = if up {
            track.entry.fade_in
        } else {
            playlist.fade_out
        };
        voice.level = faded(voice.level, up, passed, whole);
        let silent = voice.level <= 0.0;
        // The next fight starts its music from the top.
        let may_return = fighting && voice.fight == director.fight && track.entry.returns();
        if silent && !leads && !may_return {
            commands.entity(entity).despawn();
            continue;
        }
        // There is none until the track starts, nor ever with nothing to play on.
        let Some(mut sink) = sink else {
            continue;
        };
        // Two tracks crossing so add up to an even loudness, with no dip between.
        let share = (voice.level * FRAC_PI_2).sin();
        let volume = share * track.entry.volume * mixer.loudness * feel.music;
        sink.set_volume(Volume::Linear(volume.min(1.0)));
        if silent && !up {
            sink.pause();
        } else {
            sink.play();
        }
    }
}
