use std::time::Duration;

use bevy::audio::Decodable;
use sim::driver::Driver;
use sim::scenario::by_name;
use sim::terrain::Terrain;
use sim::tuning::Tuning;
use sim::world::World as Fight;

use super::*;

const SHIPPED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/ambience");

fn bed(from: Source, plenty: f32) -> Bed {
    Bed {
        entry: BedEntry {
            file: String::new(),
            from,
            plenty,
            volume: 1.0,
        },
        source: AudioSource {
            bytes: std::sync::Arc::from([]),
        },
    }
}

fn river_and_trees() -> Ambience {
    Ambience {
        fade: 1.0,
        melee: 0.25,
        beds: vec![
            bed(Source::Ground(vec![TerrainKind::Deep]), 0.1),
            bed(Source::Ground(vec![TerrainKind::Forest]), 0.5),
            bed(Source::Battle, 5.0),
        ],
    }
}

fn loud() -> FeelSettings {
    FeelSettings {
        volume: 1.0,
        ambience: 1.0,
        ..default()
    }
}

/// What is heard in the middle of ground that is water to the west of `to` metres
/// and trees to the east.
fn between(to: f32) -> Around {
    let mut terrain = Terrain::new(2.0, 40, 40, TerrainKind::Forest);
    for x in 0..40 {
        for y in 0..40 {
            if terrain.tile_center(x, y).x < to {
                terrain.set_tile(x, y, TerrainKind::Deep);
            }
        }
    }
    Around::of(Some(&terrain), &Ears::default())
}

#[test]
fn a_river_and_a_forest_are_heard_together_but_no_louder_than_one() {
    let ambience = river_and_trees();
    let levels = ambience.levels(&between(0.0), 0.0, 0.0, &loud());
    let (river, trees) = (levels[0], levels[1]);
    assert!(
        river > 0.4 && trees > 0.4,
        "one drowned the other: {levels:?}"
    );
    let power = river * river + trees * trees;
    assert!(power <= 1.001, "together they shout: {levels:?}");
    let alone = ambience.levels(&between(-40.0), 0.0, 0.0, &loud());
    assert!(alone[1] > trees, "the river did not share: {alone:?}");
}

#[test]
fn the_ground_sinks_under_the_fighting_and_the_roar_rises() {
    let ambience = river_and_trees();
    let calm = ambience.levels(&between(-40.0), 0.0, 0.0, &loud());
    let fierce = ambience.levels(&between(-40.0), 20.0, 1.0, &loud());
    assert_eq!(calm[2], 0.0, "a battle roars with nobody fighting");
    assert!((fierce[1] - calm[1] * 0.25).abs() < 1e-3, "{fierce:?}");
    assert!((fierce[2] - 0.8).abs() < 1e-3, "{fierce:?}");
    assert!(ambience.levels(&between(-40.0), 1e6, 1.0, &loud())[2] <= 1.0);
}

/// The plugin over a duel on trees alone.
fn in_the_woods() -> Result<App, &'static str> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let mut fight = Fight::new(&scenario, Tuning::default(), 1);
    fight.terrain = Some(Terrain::new(2.0, 40, 40, TerrainKind::Forest));
    let driver = Driver::new(&fight, 1);
    let mut app = App::new();
    app.add_plugins(AmbiencePlugin)
        .insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        })
        .insert_resource(river_and_trees())
        .insert_resource(loud())
        .init_resource::<Setting>()
        .init_resource::<Heat>()
        .init_resource::<Ears>()
        .init_resource::<Roar>()
        .init_resource::<Time<Real>>()
        .init_resource::<Assets<AudioSource>>();
    Ok(app)
}

/// A frame `seconds` long, and then the loops that are going and how loud.
fn frame(app: &mut App, seconds: f32) -> Vec<(usize, f32)> {
    let mut time = app.world_mut().resource_mut::<Time<Real>>();
    time.advance_by(Duration::from_secs_f32(seconds));
    app.world_mut().run_schedule(Update);
    let mut going = app.world_mut().query::<(&Playing, &Loudness)>();
    let mut heard: Vec<_> = going.iter(app.world()).map(|(b, l)| (b.0, l.0)).collect();
    heard.sort_by_key(|(at, _)| *at);
    heard
}

#[test]
fn only_what_is_there_is_started_and_it_comes_in_gently() -> Result<(), &'static str> {
    let mut app = in_the_woods()?;
    assert_eq!(frame(&mut app, 0.1), [(1, 0.0)], "not the trees alone");
    assert_eq!(frame(&mut app, 0.5), [(1, 0.5)]);
    assert_eq!(
        frame(&mut app, 1.0),
        [(1, 1.0)],
        "started again, or too loud"
    );
    app.world_mut().resource_mut::<Setting>().away = true;
    assert_eq!(
        frame(&mut app, 1.0),
        [(1, 0.0)],
        "heard with the window away"
    );
    Ok(())
}

#[test]
fn a_held_fight_falls_quiet_and_the_trees_come_back() -> Result<(), &'static str> {
    let mut app = in_the_woods()?;
    app.world_mut().resource_mut::<Roar>().0 = 100.0;
    for _ in 0..50 {
        app.world_mut().resource_mut::<Heat>().step(5);
    }
    frame(&mut app, 0.1);
    let fighting = frame(&mut app, 1.0);
    app.world_mut().resource_mut::<Setting>().held = true;
    let held = frame(&mut app, 1.0);
    assert!(
        fighting[1].1 > 0.9 && held[1] == (2, 0.0),
        "{fighting:?} {held:?}"
    );
    assert!(
        fighting[0].1 < 0.4 && held[0] == (1, 1.0),
        "{fighting:?} {held:?}"
    );
    Ok(())
}

#[test]
fn every_kind_of_ground_has_a_sound_that_decodes() -> Result<(), String> {
    let ambience = Ambience::load(Path::new(SHIPPED))?;
    for kind in TerrainKind::ALL {
        let heard = ambience.beds.iter().any(|bed| match &bed.entry.from {
            Source::Ground(kinds) => kinds.contains(&kind),
            Source::Battle => false,
        });
        assert!(heard, "{kind:?} is silent");
    }
    for bed in &ambience.beds {
        // Two seconds of stereo at 44,100 a second.
        let loud = bed.source.decoder().take(176_400).any(|s| s.abs() > 0.005);
        assert!(loud, "{} starts with silence", bed.entry.file);
    }
    Ok(())
}
