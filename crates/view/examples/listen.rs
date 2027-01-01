//! What a fight sounds like, as a file: the program's own music, ambience and
//! blows, mixed as the speakers would, for a machine with no sound.
//!
//! `cargo run --release -p view --example listen -- terrain-river-bridge 60 out.wav`
//!
//! Each layer is written beside it too, as `out.music.wav` and so on, so that how
//! loud one is against the next can be measured. Nobody is at the controls. The
//! view follows a soldier, or stays over `x,y` metres if that is given last.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::asset::AssetId;
use bevy::audio::{Decodable, PlaybackMode, Source, Volume};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::command::Command;
use sim::commander::AiCommander;
use sim::driver::Driver;
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;
use sim::world::World as Fight;
use view::ambience::Ambience;
use view::audio::{Ears, Loudness};
use view::music::{Playlist, Setting};
use view::sound::Bank;
use view::{SimState, Stepping, ViewPlugin, ground};

const CONTENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
const RATE: u32 = 44_100;
/// Samples of each ear in a sixtieth of a second.
const FRAME: usize = 735;
const LAYERS: [&str; 3] = ["music", "ambience", "blows"];

/// A file's sound, at `RATE` and in two ears.
type Wave = Vec<[f32; 2]>;

/// Something playing, as far as it has got.
struct Going {
    wave: AssetId<AudioSource>,
    at: f64,
    speed: f64,
    loops: bool,
    /// How loud it was at the end of the last frame.
    was: f32,
    ended: bool,
}

/// The commander of each side, for the scenarios the sandbox gives them to.
#[derive(Resource)]
struct Commanders(Vec<AiCommander>);

fn step(mut sim: ResMut<SimState>, mut commanders: ResMut<Commanders>) {
    let SimState {
        world,
        driver,
        events,
    } = &mut *sim;
    events.clear();
    if world.tick > 0 {
        for commander in &mut commanders.0 {
            let decided = commander.decide(world);
            commander.apply(world, &decided);
        }
    }
    driver.step(world, Command::default(), events);
}

fn decoded(source: &AudioSource) -> Wave {
    let decoder = source.decoder();
    let channels = usize::from(decoder.channels().get());
    let from = decoder.sample_rate().get();
    let samples: Vec<f32> = decoder.collect();
    let heard: Wave = samples
        .chunks_exact(channels)
        .map(|c| [c[0], c[channels - 1]])
        .collect();
    let ratio = f64::from(from) / f64::from(RATE);
    let length = (heard.len() as f64 / ratio) as usize;
    (0..length)
        .map(|n| heard[((n as f64 * ratio) as usize).min(heard.len() - 1)])
        .collect()
}

/// Adds a frame of `going` to `out`, sliding to `to` loud so that nothing clicks.
fn add(out: &mut [[f32; 2]], going: &mut Going, wave: &Wave, to: f32) {
    for (n, sample) in out.iter_mut().enumerate() {
        let mut at = going.at as usize;
        if at >= wave.len() {
            if !going.loops || wave.is_empty() {
                going.ended = true;
                return;
            }
            at %= wave.len();
            going.at = at as f64;
        }
        let loud = going.was + (to - going.was) * n as f32 / FRAME as f32;
        sample[0] += wave[at][0] * loud;
        sample[1] += wave[at][1] * loud;
        going.at += going.speed;
    }
    going.was = to;
}

fn write(path: &Path, sound: &[[f32; 2]]) -> Result<(), String> {
    let length = u32::try_from(sound.len() * 4).map_err(|e| e.to_string())?;
    let mut file = Vec::with_capacity(sound.len() * 4 + 44);
    file.extend(b"RIFF");
    file.extend((length + 36).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1, 0, 2, 0]);
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 4).to_le_bytes());
    file.extend([4, 0, 16, 0]);
    file.extend(b"data");
    file.extend(length.to_le_bytes());
    for sample in sound.iter().flatten() {
        // The speakers cut off what is too loud, and so does this.
        let level = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        file.extend(level.to_le_bytes());
    }
    std::fs::write(path, file).map_err(|e| format!("{}: {e}", path.display()))
}

fn program(name: &str) -> Result<App, String> {
    let content = Path::new(CONTENT);
    let file = ScenarioFile::find(&content.join("scenarios"), name)?;
    let text = std::fs::read_to_string(content.join("tuning.ron")).map_err(|e| e.to_string())?;
    let fight = Fight::new(&file.expand(1), Tuning::from_ron(&text)?, 1);
    let driver = Driver::new(&fight, 1);
    let places = ground::places(fight.terrain.as_ref());
    println!("{name}: {places:?}");
    let sides: &[Side] = if name.starts_with("terrain-") {
        &[Side::Red, Side::Blue]
    } else {
        &[]
    };
    let mut app = App::new();
    // What draws panels and arcs has no screen here, and is passed over.
    app.set_error_handler(bevy::ecs::error::ignore);
    app.add_plugins(ViewPlugin)
        .insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        })
        .insert_resource(Commanders(
            sides.iter().map(|s| AiCommander::new(*s)).collect(),
        ))
        .insert_resource(Setting {
            places,
            ..default()
        })
        .insert_resource(Playlist::load(&content.join("music"))?)
        .insert_resource(Ambience::load(&content.join("ambience"))?)
        .insert_resource(Bank::load(&content.join("sounds"))?)
        .init_resource::<Assets<AudioSource>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Time<Real>>()
        .init_resource::<Time<Virtual>>()
        .add_systems(FixedUpdate, step.in_set(Stepping));
    let window = Window {
        resolution: (1280, 720).into(),
        ..default()
    };
    app.world_mut().spawn((window, PrimaryWindow));
    Ok(app)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [name, seconds, out, over @ ..] = args.as_slice() else {
        return Err("listen <scenario> <seconds> <out.wav> [x,y]".to_owned());
    };
    let seconds: u32 = seconds.parse().map_err(|_| "seconds is not a number")?;
    let over = match over.first().and_then(|o| o.split_once(',')) {
        Some((x, y)) => {
            let read = |v: &str| v.parse::<f32>().map_err(|e| format!("{v}: {e}"));
            Some(Vec2::new(read(x)?, read(y)?))
        }
        None => None,
    };
    let mut app = program(name)?;
    app.world_mut().run_schedule(Startup);
    if let Some(at) = over {
        // With no camera to follow, the ears stay where they are put.
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<Entity, With<Camera2d>>();
        for camera in cameras.iter(world).collect::<Vec<_>>() {
            world.despawn(camera);
        }
        world.resource_mut::<Ears>().at = at;
    }
    let mut waves: HashMap<AssetId<AudioSource>, Wave> = HashMap::new();
    let mut going: HashMap<Entity, Going> = HashMap::new();
    let mut layers: [Wave; 3] = default();
    let tick = Duration::from_secs(1) / 60;
    for frame in 0..seconds * 60 {
        let world = app.world_mut();
        world.resource_mut::<Time<Real>>().advance_by(tick);
        world.resource_mut::<Time<Virtual>>().advance_by(tick);
        // What the systems read, outside the fixed steps.
        let now = world.resource::<Time<Virtual>>().as_generic();
        world.insert_resource(now);
        // Two seconds of the ground alone, before anyone moves.
        if frame >= 120 {
            world.run_schedule(FixedUpdate);
        }
        world.run_schedule(Update);
        let start = layers[0].len();
        for layer in &mut layers {
            layer.resize(start + FRAME, [0.0; 2]);
        }
        let mut playing = world.query::<(
            Entity,
            &AudioPlayer,
            &PlaybackSettings,
            Option<&Loudness>,
            Option<&Name>,
        )>();
        let heard: Vec<_> = playing
            .iter(world)
            .map(|(e, player, settings, loudness, name)| {
                // The blows are many and short, and have no name.
                let layer = LAYERS
                    .iter()
                    .position(|l| name.is_some_and(|n| n.as_str() == *l))
                    .unwrap_or(2);
                let fixed = match settings.volume {
                    Volume::Linear(v) => v,
                    Volume::Decibels(_) => settings.volume.to_linear(),
                };
                (
                    e,
                    player.0.id(),
                    *settings,
                    loudness.map_or(fixed, |l| l.0.min(1.0)),
                    layer,
                )
            })
            .collect();
        going.retain(|e, _| heard.iter().any(|(h, ..)| h == e));
        for (entity, id, settings, to, layer) in heard {
            if let Entry::Vacant(unheard) = waves.entry(id) {
                let sources = world.resource::<Assets<AudioSource>>();
                let source = sources.get(id).ok_or("a sound with nothing in it")?;
                unheard.insert(decoded(source));
            }
            let voice = going.entry(entity).or_insert_with(|| Going {
                wave: id,
                at: 0.0,
                speed: f64::from(settings.speed),
                loops: matches!(settings.mode, PlaybackMode::Loop),
                was: to,
                ended: false,
            });
            if let Some(wave) = waves.get(&voice.wave) {
                add(&mut layers[layer][start..], voice, wave, to);
            }
            if voice.ended {
                world.despawn(entity);
            }
        }
    }
    let whole: Wave = (0..layers[0].len())
        .map(|n| [0, 1].map(|ear| layers.iter().map(|l| l[n][ear]).sum()))
        .collect();
    let over = whole.iter().flatten().filter(|s| s.abs() > 1.0).count();
    println!(
        "{over} samples of {} too loud for the speakers",
        whole.len() * 2
    );
    let out = PathBuf::from(out);
    write(&out, &whole)?;
    for (layer, name) in layers.iter().zip(LAYERS) {
        write(&out.with_extension(format!("{name}.wav")), layer)?;
    }
    Ok(())
}
