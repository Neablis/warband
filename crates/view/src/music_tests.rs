use std::time::Duration;

use bevy::audio::Decodable;
use sim::driver::Driver;
use sim::scenario::by_name;
use sim::tuning::Tuning;

use super::*;

const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/music");

fn fighting(lead: f32) -> Scene {
    Scene::Fighting { lead }
}

/// A director some way into a fight that stands at `lead`.
fn settled(lead: f32) -> Director {
    let mut director = Director::default();
    director.follow(fighting(0.0), 0.0);
    director.follow(fighting(lead), HOLD);
    director
}

fn duel() -> Result<Fight, &'static str> {
    let scenario = by_name("duel").ok_or("no duel")?;
    Ok(Fight::new(&scenario, Tuning::default(), 1))
}

fn track(moods: &[Mood], loops: bool) -> Track {
    Track {
        entry: TrackEntry {
            file: String::new(),
            moods: moods.to_vec(),
            volume: 1.0,
            fade_in: 1.0,
            loops,
        },
        source: AudioSource {
            bytes: Arc::from([]),
        },
    }
}

#[test]
fn a_fight_opens_then_follows_who_is_ahead() {
    let mut director = Director::default();
    assert_eq!(director.follow(Scene::Waiting, 1.0), None);
    assert_eq!(director.follow(fighting(0.9), 1.0), Some(Mood::Opening));
    assert_eq!(settled(0.3).mood, Some(Mood::Winning));
    assert_eq!(settled(-0.3).mood, Some(Mood::Losing));
    assert_eq!(settled(0.05).mood, Some(Mood::Opening));
}

#[test]
fn a_mood_lasts_before_the_fight_may_change_it() {
    let mut director = settled(0.3);
    let soon = director.follow(fighting(-0.9), HOLD - 1.0);
    assert_eq!(soon, Some(Mood::Winning), "the music flipped at once");
    let later = director.follow(fighting(-0.9), 1.0);
    assert_eq!(later, Some(Mood::Losing), "the music never caught up");
}

#[test]
fn a_lead_on_the_line_does_not_flip_the_music() {
    let mut director = settled(TIPS_AT);
    let slipped = director.follow(fighting(TIPS_AT - 0.05), HOLD);
    assert_eq!(slipped, Some(Mood::Winning));
    let level = director.follow(fighting(0.0), HOLD);
    assert_eq!(level, Some(Mood::Opening));
}

#[test]
fn the_end_does_not_wait() {
    let mut director = settled(-0.5);
    assert_eq!(director.follow(Scene::Won, 0.0), Some(Mood::Victory));
    assert_eq!(director.follow(Scene::Waiting, 0.0), None);
    assert_eq!(settled(0.5).follow(Scene::Lost, 0.0), Some(Mood::Defeat));
    assert_eq!(settled(0.5).follow(Scene::Drawn, 0.0), None);
}

#[test]
fn the_scene_is_read_from_the_persons_side() -> Result<(), &'static str> {
    let mut fight = duel()?;
    assert_eq!(Scene::of(&fight, Side::Blue), Scene::Waiting);
    fight.tick = 1;
    assert_eq!(Scene::of(&fight, Side::Blue), fighting(0.0));
    for red in fight.fighters.iter_mut().filter(|f| f.side == Side::Red) {
        red.health = red.stats.max_health / 2.0;
    }
    assert_eq!(Scene::of(&fight, Side::Blue), fighting(0.5 / 1.5));
    assert_eq!(Scene::of(&fight, Side::Red), fighting(-0.5 / 1.5));
    for red in fight.fighters.iter_mut().filter(|f| f.side == Side::Red) {
        red.stance = Stance::Down;
    }
    assert_eq!(Scene::of(&fight, Side::Blue), Scene::Won);
    assert_eq!(Scene::of(&fight, Side::Red), Scene::Lost);
    Ok(())
}

#[test]
fn another_fight_drops_the_last_ones_mood() -> Result<(), String> {
    let mut app = App::new();
    app.init_resource::<Time<Virtual>>()
        .insert_resource(settled(-0.5))
        .add_systems(Update, direct);
    let world = duel()?;
    let driver = Driver::new(&world, 1);
    app.insert_resource(SimState {
        world,
        driver,
        events: Vec::new(),
    });
    app.world_mut().resource_mut::<SimState>().world.tick = 500;
    app.update();
    let director = app.world().resource::<Director>();
    assert_eq!(director.mood, Some(Mood::Losing));
    // Restarted, and a step already taken, between two frames.
    app.world_mut().resource_mut::<SimState>().world.tick = 1;
    app.update();
    let director = app.world().resource::<Director>();
    assert_eq!(director.mood, Some(Mood::Opening));
    Ok(())
}

#[test]
fn the_tracks_for_a_mood_take_turns() {
    let playlist = Playlist {
        fade_out: 1.0,
        tracks: vec![
            track(&[Mood::Opening], true),
            track(&[Mood::Victory], false),
            track(&[Mood::Opening, Mood::Losing], true),
        ],
    };
    let chosen = [0, 1, 2].map(|turn| playlist.choose(Mood::Opening, turn));
    assert_eq!(chosen, [Some(0), Some(2), Some(0)]);
    assert_eq!(playlist.choose(Mood::Winning, 0), None);
}

/// A frame of `seconds` with `mood` wanted, then each voice's track and level.
fn frame(app: &mut App, mood: Option<Mood>, seconds: f32) -> Vec<(usize, f32)> {
    app.world_mut().resource_mut::<Director>().mood = mood;
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(Duration::from_secs_f32(seconds));
    app.update();
    let mut voices = app.world_mut().query::<&Voice>();
    let mut heard: Vec<_> = voices
        .iter(app.world())
        .map(|v| (v.track, v.level))
        .collect();
    heard.sort_by_key(|(track, _)| *track);
    heard
}

fn orchestra() -> App {
    let mut app = App::new();
    app.init_resource::<Time<Real>>()
        .init_resource::<Time<Virtual>>()
        .init_resource::<Director>()
        .init_resource::<FeelSettings>()
        .init_resource::<Assets<AudioSource>>()
        .insert_resource(Playlist {
            fade_out: 2.0,
            tracks: vec![
                track(&[Mood::Opening, Mood::Winning], true),
                track(&[Mood::Losing], true),
            ],
        })
        .init_resource::<Podium>()
        .add_systems(Update, (cue, mix).chain());
    app
}

#[test]
fn one_track_fades_out_as_the_next_fades_in() {
    let mut app = orchestra();
    // Spawned at the end of the frame the mood changed in.
    assert_eq!(frame(&mut app, Some(Mood::Opening), 0.0), [(0, 0.0)]);
    assert_eq!(frame(&mut app, Some(Mood::Opening), 1.0), [(0, 1.0)]);
    // The same track suits, so it plays on.
    assert_eq!(frame(&mut app, Some(Mood::Winning), 0.0), [(0, 1.0)]);
    let crossing = frame(&mut app, Some(Mood::Losing), 0.0);
    assert_eq!(crossing, [(0, 1.0), (1, 0.0)]);
    let crossing = frame(&mut app, Some(Mood::Losing), 0.5);
    assert_eq!(crossing, [(0, 0.75), (1, 0.5)]);
    // Gone once silent.
    assert_eq!(frame(&mut app, Some(Mood::Losing), 2.0), [(1, 1.0)]);
    assert_eq!(frame(&mut app, None, 2.0), []);
}

#[test]
fn the_music_goes_with_the_window_and_comes_back() {
    let mut app = orchestra();
    frame(&mut app, Some(Mood::Opening), 0.0);
    frame(&mut app, Some(Mood::Opening), 1.0);
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    assert_eq!(frame(&mut app, Some(Mood::Opening), 2.0), [(0, 0.0)]);
    app.world_mut().resource_mut::<Time<Virtual>>().unpause();
    assert_eq!(frame(&mut app, Some(Mood::Opening), 1.0), [(0, 1.0)]);
}

#[test]
fn every_mood_has_music_that_decodes() -> Result<(), String> {
    let playlist = Playlist::load(Path::new(SHIPPED))?;
    for mood in Mood::ALL {
        assert!(playlist.choose(mood, 0).is_some(), "{mood:?} is silent");
    }
    for track in &playlist.tracks {
        // Two seconds of stereo at 44,100 a second.
        let loud = track.source.decoder().take(176_400).any(|s| s.abs() > 0.02);
        assert!(loud, "{} starts with silence", track.entry.file);
    }
    Ok(())
}

#[test]
fn a_file_bevy_cannot_play_is_refused() {
    let entry = TrackEntry {
        file: "music.ron".to_owned(),
        ..track(&[Mood::Opening], true).entry
    };
    let why = Track::load(Path::new(SHIPPED), entry).err();
    assert!(why.is_some_and(|w| w.ends_with("not an Ogg file")));
}
