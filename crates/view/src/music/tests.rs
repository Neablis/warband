use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use bevy::audio::Decodable;
use sim::driver::Driver;
use sim::fighter::{Side, Stance};
use sim::scenario::by_name;
use sim::tuning::Tuning;
use sim::world::World as Fight;

use super::mixer::{Mixer, Voice, called_for, cue, mix};
use super::playlist::{Levels, Track, TrackEntry, decodes};
use super::scene::{Director, HOLD, Heat, SETTLES, Scene, TIPS_AT, direct};
use super::*;
use crate::SimState;
use crate::feel::FeelSettings;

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

fn named(places: &[&str]) -> Vec<String> {
    places.iter().map(|p| (*p).to_owned()).collect()
}

fn track(when: &[Moment], places: &[&str]) -> Track {
    Track {
        entry: TrackEntry {
            file: String::new(),
            when: when.to_vec(),
            places: named(places),
            volume: 1.0,
            fade_in: 1.0,
            loops: true,
            resumes: true,
        },
        source: AudioSource {
            bytes: Arc::from([]),
        },
    }
}

fn playlist(tracks: Vec<Track>) -> Playlist {
    Playlist {
        fade_out: 2.0,
        tracks,
        ..default()
    }
}

#[test]
fn a_fight_opens_then_follows_who_is_ahead() {
    let mut director = Director::default();
    assert_eq!(director.follow(Scene::Waiting, 1.0), Some(Moment::Planning));
    assert_eq!(director.follow(Scene::Closing, 1.0), Some(Moment::Approach));
    assert_eq!(settled(0.05).moment, Some(Moment::Battle));
    assert_eq!(settled(0.3).moment, Some(Moment::Winning));
    assert_eq!(settled(-0.3).moment, Some(Moment::Losing));
    assert_eq!(settled(-0.8).moment, Some(Moment::LastStand));
    let opened = Director::default().follow(fighting(0.9), 1.0);
    assert_eq!(opened, Some(Moment::Battle));
}

#[test]
fn a_moment_lasts_before_the_fight_may_change_it() {
    let mut director = settled(0.3);
    let soon = director.follow(fighting(-0.3), HOLD - 1.0);
    assert_eq!(soon, Some(Moment::Winning), "the music flipped at once");
    let later = director.follow(fighting(-0.3), 1.0);
    assert_eq!(later, Some(Moment::Losing), "the music never caught up");
}

#[test]
fn a_lead_on_the_line_does_not_flip_the_music() {
    let mut director = settled(TIPS_AT);
    let slipped = director.follow(fighting(TIPS_AT - 0.05), HOLD);
    assert_eq!(slipped, Some(Moment::Winning));
    let level = director.follow(fighting(0.0), HOLD);
    assert_eq!(level, Some(Moment::Battle));
    let mut director = settled(-0.65);
    let slipped = director.follow(fighting(-0.55), HOLD);
    assert_eq!(slipped, Some(Moment::LastStand));
    let eased = director.follow(fighting(-0.45), HOLD);
    assert_eq!(eased, Some(Moment::Losing));
}

#[test]
fn the_end_does_not_wait() {
    let mut director = settled(-0.5);
    assert_eq!(director.follow(Scene::Won, 0.0), Some(Moment::Victory));
    assert_eq!(director.follow(Scene::Waiting, 0.0), Some(Moment::Planning));
    let lost = settled(0.5).follow(Scene::Lost, 0.0);
    assert_eq!(lost, Some(Moment::Defeat));
    assert_eq!(settled(0.5).follow(Scene::Drawn, 0.0), None);
}

#[test]
fn a_new_place_is_believed_once_it_lasts() {
    let (forest, town) = (named(&["forest"]), named(&["town"]));
    let mut director = Director::default();
    director.arrive(&forest, 0.0);
    assert_eq!(director.places, forest, "a fight must start where it is");
    director.follow(fighting(0.0), 0.0);
    director.arrive(&town, SETTLES - 1.0);
    director.arrive(&forest, 1.0);
    director.arrive(&town, SETTLES - 1.0);
    assert_eq!(director.places, forest, "the music followed a border");
    // Somewhere else again has to last as long itself.
    let bridge = named(&["bridge"]);
    director.arrive(&bridge, 1.0);
    assert_eq!(
        director.places, forest,
        "the town's wait went to the bridge"
    );
    director.arrive(&bridge, SETTLES - 1.0);
    assert_eq!(director.places, bridge);
}

#[test]
fn the_scene_is_read_from_the_persons_side() -> Result<(), &'static str> {
    let mut fight = duel()?;
    assert_eq!(Scene::of(&fight, Side::Blue, false), Scene::Waiting);
    fight.tick = 1;
    assert_eq!(Scene::of(&fight, Side::Blue, false), Scene::Closing);
    assert_eq!(Scene::of(&fight, Side::Blue, true), fighting(0.0));
    for red in fight.fighters.iter_mut().filter(|f| f.side == Side::Red) {
        red.health = red.stats.max_health / 2.0;
    }
    assert_eq!(Scene::of(&fight, Side::Blue, true), fighting(0.5 / 1.5));
    assert_eq!(Scene::of(&fight, Side::Red, true), fighting(-0.5 / 1.5));
    for red in fight.fighters.iter_mut().filter(|f| f.side == Side::Red) {
        red.stance = Stance::Down;
    }
    assert_eq!(Scene::of(&fight, Side::Blue, true), Scene::Won);
    assert_eq!(Scene::of(&fight, Side::Red, true), Scene::Lost);
    Ok(())
}

/// A duel, with the director following it.
fn watched_duel() -> Result<App, &'static str> {
    let mut app = App::new();
    let world = duel()?;
    let driver = Driver::new(&world, 1);
    app.init_resource::<Time<Virtual>>()
        .init_resource::<Setting>()
        .init_resource::<Heat>()
        .init_resource::<Director>()
        .insert_resource(SimState {
            world,
            driver,
            events: Vec::new(),
        })
        .add_systems(Update, direct);
    Ok(app)
}

#[test]
fn the_end_is_good_or_bad_news_by_the_side_told() -> Result<(), &'static str> {
    for (side, news) in [
        (None, Moment::Victory),
        (Some(Side::Blue), Moment::Victory),
        (Some(Side::Red), Moment::Defeat),
    ] {
        let mut app = watched_duel()?;
        app.world_mut().resource_mut::<Setting>().side = side;
        let mut sim = app.world_mut().resource_mut::<SimState>();
        sim.world.tick = 1;
        for red in sim.world.fighters.iter_mut() {
            if red.side == Side::Red {
                red.stance = Stance::Down;
            }
        }
        app.update();
        let moment = app.world().resource::<Director>().moment;
        assert_eq!(moment, Some(news), "{side:?}");
    }
    Ok(())
}

#[test]
fn another_fight_drops_the_last_ones_moment() -> Result<(), String> {
    let mut app = watched_duel()?;
    let mut heat = Heat::default();
    heat.step(5);
    app.insert_resource(heat).insert_resource(settled(-0.5));
    app.world_mut().resource_mut::<SimState>().world.tick = 500;
    app.update();
    let director = app.world().resource::<Director>();
    assert_eq!(director.moment, Some(Moment::Losing));
    // Restarted, and a step already taken, between two frames.
    app.world_mut().resource_mut::<SimState>().world.tick = 1;
    app.update();
    let director = app.world().resource::<Director>();
    assert_eq!(director.moment, Some(Moment::Approach));
    assert_eq!(director.fight, 1, "the mixer is not told of a new fight");
    // Back to planning, and then another picked before it begins.
    for _ in 0..2 {
        app.world_mut().resource_mut::<SimState>().world.tick = 0;
        app.update();
    }
    let director = app.world().resource::<Director>();
    assert_eq!(director.moment, Some(Moment::Planning));
    assert_eq!(director.fight, 2, "planning started its music again");
    Ok(())
}

#[test]
fn the_best_track_is_the_one_described_most_closely() {
    let list = playlist(vec![
        track(&[Moment::Battle], &[]),
        track(&[Moment::Winning], &[]),
        track(&[Moment::Battle], &["forest"]),
        track(&[Moment::Battle], &["town", "bridge"]),
        track(&[Moment::Losing], &["town"]),
        track(&[Moment::Victory], &[]),
        track(&[Moment::Battle], &["forest"]),
    ]);
    let best = |moment, places: &[&str]| list.best(moment, &named(places));
    // Anywhere, and somewhere with no music of its own.
    assert_eq!(best(Moment::Winning, &[]), [1]);
    assert_eq!(best(Moment::Winning, &["ocean"]), [1]);
    assert_eq!(best(Moment::LastStand, &[]), [0]);
    // A place's only track covers the fight there, but not its end.
    assert_eq!(best(Moment::Winning, &["forest"]), [2, 6]);
    assert_eq!(best(Moment::Victory, &["forest"]), [5]);
    // The moment's own track, once the place has one.
    assert_eq!(best(Moment::LastStand, &["town"]), [4]);
    assert_eq!(best(Moment::Winning, &["town"]), [3]);
    // The more telling place.
    assert_eq!(best(Moment::Battle, &["bridge", "forest"]), [3]);
    assert!(best(Moment::Planning, &["forest"]).is_empty());
}

/// A frame of `seconds`, then each voice's track and level.
fn frame(app: &mut App, moment: Option<Moment>, seconds: f32) -> Vec<(usize, f32)> {
    app.world_mut().resource_mut::<Director>().moment = moment;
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

/// The voice meant to be heard.
fn lead(app: &App) -> Option<Entity> {
    app.world().resource::<Mixer>().lead
}

fn orchestra(tracks: Vec<Track>) -> App {
    let mut app = App::new();
    app.init_resource::<Time<Real>>()
        .init_resource::<Setting>()
        .init_resource::<Heat>()
        .init_resource::<Director>()
        .init_resource::<Mixer>()
        .init_resource::<FeelSettings>()
        .init_resource::<Assets<AudioSource>>()
        .insert_resource(playlist(tracks))
        .add_systems(Update, (cue, mix).chain());
    app
}

#[test]
fn one_track_fades_out_as_the_next_fades_in() {
    let mut app = orchestra(vec![
        track(&[Moment::Battle, Moment::Winning], &[]),
        track(&[Moment::Losing], &[]),
    ]);
    assert_eq!(frame(&mut app, Some(Moment::Battle), 0.0), [(0, 0.0)]);
    assert_eq!(frame(&mut app, Some(Moment::Battle), 1.0), [(0, 1.0)]);
    // The same track suits, so it plays on.
    assert_eq!(frame(&mut app, Some(Moment::Winning), 0.0), [(0, 1.0)]);
    let crossing = frame(&mut app, Some(Moment::Losing), 0.0);
    assert_eq!(crossing, [(0, 1.0), (1, 0.0)]);
    let crossing = frame(&mut app, Some(Moment::Losing), 0.5);
    assert_eq!(crossing, [(0, 0.75), (1, 0.5)]);
    // Turned round half way, each goes back from where it is.
    let back = frame(&mut app, Some(Moment::Battle), 0.25);
    assert_eq!(back, [(0, 1.0), (1, 0.375)]);
}

#[test]
fn a_track_called_back_goes_on_and_a_new_fight_starts_afresh() {
    let mut once_more = track(&[Moment::Losing], &[]);
    once_more.entry.resumes = false;
    let mut app = orchestra(vec![
        track(&[Moment::Battle], &[]),
        track(&[Moment::Battle], &[]),
        once_more,
    ]);
    frame(&mut app, Some(Moment::Battle), 1.0);
    let first = lead(&app);
    // Kept, silent, while another plays.
    let heard = frame(&mut app, Some(Moment::Losing), 9.0);
    assert_eq!(heard, [(0, 0.0), (2, 1.0)]);
    let heard = frame(&mut app, Some(Moment::Battle), 9.0);
    assert_eq!(lead(&app), first, "it started again");
    assert_eq!(heard, [(0, 1.0)], "one that does not resume was kept");
    // Between fights nothing is kept, and the next track has its turn.
    assert_eq!(frame(&mut app, Some(Moment::Planning), 9.0), []);
    assert_eq!(frame(&mut app, Some(Moment::Battle), 1.0), [(1, 1.0)]);
}

#[test]
fn a_restart_between_two_frames_starts_the_music_afresh() {
    let mut app = orchestra(vec![track(&[Moment::Battle], &[])]);
    frame(&mut app, Some(Moment::Battle), 1.0);
    let first = lead(&app);
    app.world_mut().resource_mut::<Director>().fight += 1;
    let heard = frame(&mut app, Some(Moment::Battle), 0.5);
    assert_ne!(lead(&app), first, "the last fight's music plays on");
    assert_eq!(heard.len(), 2, "the last fight's music was cut off");
    // It fades away for good, though its track could be called back.
    assert_eq!(frame(&mut app, Some(Moment::Battle), 2.0), [(0, 1.0)]);
}

#[test]
fn one_still_fading_goes_on_only_if_it_resumes() {
    for resumes in [true, false] {
        let mut losing = track(&[Moment::Losing], &[]);
        losing.entry.resumes = resumes;
        let mut app = orchestra(vec![track(&[Moment::Battle], &[]), losing]);
        frame(&mut app, Some(Moment::Losing), 1.0);
        let first = lead(&app);
        frame(&mut app, Some(Moment::Battle), 0.5);
        frame(&mut app, Some(Moment::Losing), 0.5);
        assert_eq!(lead(&app) == first, resumes);
    }
}

#[test]
fn the_music_goes_to_a_new_place() {
    let mut app = orchestra(vec![
        track(&[Moment::Battle], &[]),
        track(&[Moment::Battle], &["forest"]),
    ]);
    frame(&mut app, Some(Moment::Battle), 1.0);
    app.world_mut().resource_mut::<Director>().places = named(&["forest"]);
    let crossing = frame(&mut app, Some(Moment::Battle), 1.0);
    assert_eq!(crossing, [(0, 0.5), (1, 1.0)]);
}

#[test]
fn the_music_goes_with_the_window_and_comes_back() {
    let mut app = orchestra(vec![track(&[Moment::Battle], &[])]);
    frame(&mut app, Some(Moment::Battle), 1.0);
    app.world_mut().resource_mut::<Setting>().away = true;
    assert_eq!(frame(&mut app, Some(Moment::Battle), 2.0), [(0, 0.0)]);
    app.world_mut().resource_mut::<Setting>().away = false;
    assert_eq!(frame(&mut app, Some(Moment::Battle), 1.0), [(0, 1.0)]);
}

#[test]
fn the_music_rises_with_the_melee_and_sinks_when_held() {
    let levels = Levels {
        calm: 1.0,
        held: 0.25,
        lull: 0.5,
        melee: 2.0,
    };
    let battle = Some(Moment::Battle);
    let mut heat = Heat::default();
    let quiet = called_for(levels, battle, false, &heat);
    assert!((quiet - 0.5).abs() < 1e-3, "{quiet}");
    // Ten blows a second for ten seconds.
    for step in 0..600 {
        heat.step(u16::from(step % 6 == 0));
    }
    let loud = called_for(levels, battle, false, &heat);
    assert!((1.5..2.0).contains(&loud), "{loud}");
    for _ in 0..1200 {
        heat.step(0);
    }
    let after = called_for(levels, battle, false, &heat);
    assert!(
        (after - 0.5).abs() < 0.05,
        "{after} long after the last blow"
    );
    let held = called_for(levels, battle, true, &heat);
    assert!((held - 0.25).abs() < 1e-3, "{held}");
    let over = called_for(levels, Some(Moment::Victory), true, &heat);
    assert!((over - 1.0).abs() < 1e-3, "{over}");
}

#[test]
fn the_loudness_slides() {
    let mut app = orchestra(vec![track(&[Moment::Battle], &[])]);
    frame(&mut app, Some(Moment::Battle), 1.0);
    let half_way = app.world().resource::<Mixer>().loudness;
    assert!((half_way - 0.5).abs() < 1e-3, "{half_way}");
}

#[test]
fn every_moment_of_a_fight_has_music_that_decodes() -> Result<(), String> {
    let playlist = Playlist::load(Path::new(SHIPPED))?;
    // It is quiet until the fight begins.
    for moment in Moment::ALL.into_iter().filter(|m| *m != Moment::Planning) {
        assert!(!playlist.best(moment, &[]).is_empty(), "{moment:?}");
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
    // An Ogg file by its first bytes, with no Vorbis in it.
    for bytes in [b"(tracks: [])".as_slice(), b"OggS"] {
        let why = decodes(bytes).err();
        assert!(why.is_some_and(|w| w.starts_with("not an Ogg Vorbis file")));
    }
    // All of its headers, and none of its sound: the third page is the first with any.
    let whole = std::fs::read(Path::new(SHIPPED).join("battle.ogg")).unwrap_or_default();
    let pages = whole.windows(4).enumerate().filter(|(_, w)| *w == b"OggS");
    let sound = pages.map(|(at, _)| at).nth(2).unwrap_or_default();
    let why = decodes(whole.get(..sound).unwrap_or_default()).err();
    assert_eq!(why.as_deref(), Some("there is no sound in it"));
    let entry = TrackEntry {
        file: "music.ron".to_owned(),
        ..track(&[Moment::Battle], &[]).entry
    };
    let why = Track::load(Path::new(SHIPPED), entry).err();
    assert!(why.is_some_and(|w| w.contains("music.ron: not an Ogg Vorbis file")));
}
