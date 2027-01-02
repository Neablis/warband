//! The shared Bevy layer: draws a fight and gathers a person's input. No combat rules.

use std::time::Duration;

use bevy::input::InputSystems;
use bevy::prelude::*;
use sim::combat::Event;
use sim::driver::Driver;
use sim::world::{STEPS_PER_SECOND, World as Fight};

pub mod ambience;
pub mod audio;
pub mod bars;
pub mod draw;
pub mod feel;
pub mod figure;
pub mod ground;
pub mod input;
pub mod music;
pub mod overlay;
pub mod report;
pub mod sound;
pub mod terrain_art;

/// The fight being shown. The program over this crate inserts and steps it.
#[derive(Resource)]
pub struct SimState {
    pub world: Fight,
    pub driver: Driver,
    /// What happened in the latest step.
    pub events: Vec<Event>,
}

/// The `FixedUpdate` set the program steps the fight in; the view reacts after it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stepping;

/// The `PreUpdate` set that reads the controls. Whatever a panel is typing is
/// taken away before it.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Gathering;

/// Where the picture is between the last two steps, for a program that does not
/// step the fight on every fixed tick.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Blend {
    /// The part of a step that had built up at the last fixed tick.
    pub since: f32,
    /// The part of a step that each fixed tick adds.
    pub per_tick: f32,
}

impl Default for Blend {
    fn default() -> Self {
        Blend {
            since: 0.0,
            per_tick: 1.0,
        }
    }
}

impl Blend {
    /// How far from the step before to the latest, `overstep` of a tick on.
    fn alpha(self, overstep: f32) -> f32 {
        (self.since + self.per_tick * overstep).clamp(0.0, 1.0)
    }
}

/// The fixed clock's own overstep, while the drawing has the blend in its place.
#[derive(Resource, Default)]
struct Kept(Duration);

/// The drawing reads how far to blend from the fixed clock, so it is lent the answer.
fn lend(blend: Res<Blend>, mut fixed: ResMut<Time<Fixed>>, mut kept: ResMut<Kept>) {
    kept.0 = fixed.overstep();
    let alpha = blend.alpha(fixed.overstep_fraction());
    let lent = fixed.timestep().mul_f32(alpha);
    fixed.discard_overstep(kept.0);
    fixed.accumulate_overstep(lent);
}

fn give_back(mut fixed: ResMut<Time<Fixed>>, kept: Res<Kept>) {
    let lent = fixed.overstep();
    fixed.discard_overstep(lent);
    fixed.accumulate_overstep(kept.0);
}

/// Whether the fight has moved on since this was last asked, so that a flash
/// holds while the fight does.
fn stepped(sim: Res<SimState>, mut last: Local<u32>) -> bool {
    std::mem::replace(&mut *last, sim.world.tick) != sim.world.tick
}

/// The most fight time one drawn frame may make up, a little over two steps. A
/// fight the computer cannot keep up with then runs slow. Left to catch up in full,
/// each slow frame would ask more steps of the next, until the picture froze.
const MOST_A_FRAME: Duration = Duration::from_millis(35);

/// Draws `SimState` and fills `input::InputLatch`.
pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(STEPS_PER_SECOND)))
            .insert_resource(Time::<Virtual>::from_max_delta(MOST_A_FRAME))
            .init_resource::<input::InputLatch>()
            .init_resource::<input::PointerOverPanel>()
            .init_resource::<feel::Flashes>()
            .init_resource::<feel::FeelSettings>()
            .init_resource::<feel::Impact>()
            .init_resource::<feel::Shake>()
            .init_resource::<sound::Wanted>()
            .init_resource::<sound::Roar>()
            .init_resource::<audio::Ears>()
            .init_resource::<bars::Hits>()
            .init_resource::<draw::Art>()
            .init_resource::<draw::Zoom>()
            .init_resource::<draw::Pan>()
            .init_resource::<draw::Seen>()
            .init_resource::<draw::Marks>()
            .init_resource::<draw::Layers>()
            .init_resource::<draw::Fallen>()
            .init_resource::<draw::terrain::ShownTerrain>()
            .init_resource::<draw::canopy::CanopyFade>()
            .init_resource::<overlay::Overlays>()
            .init_resource::<Blend>()
            .init_resource::<Kept>()
            .add_systems(Startup, (draw::setup, sound::setup))
            .add_systems(
                PreUpdate,
                (
                    input::gather.in_set(Gathering),
                    input::zoom,
                    input::pan,
                    input::light_trigger,
                )
                    .after(InputSystems),
            )
            .add_systems(
                FixedUpdate,
                (
                    feel::settle.before(feel::react),
                    (feel::react, bars::mark, sound::play)
                        .chain()
                        .after(Stepping)
                        .run_if(stepped),
                ),
            )
            .add_plugins((music::MusicPlugin, ambience::AmbiencePlugin))
            .add_systems(
                Update,
                (audio::listen_from, sound::hush)
                    .chain()
                    .after(draw::camera),
            )
            .add_systems(PostUpdate, audio::turn_up)
            .add_systems(
                Update,
                (
                    lend,
                    draw::terrain::sync,
                    draw::canopy::fade_canopy,
                    // First, since only what the camera sees is drawn.
                    draw::lens,
                    draw::camera,
                    draw::spawn,
                    draw::note_fallen,
                    draw::fighters,
                    draw::arrow_marks,
                    bars::draw,
                    draw::lend_sprites,
                    draw::flying,
                    overlay::arcs,
                    overlay::aim_indicator,
                    overlay::intents,
                    overlay::squad_labels,
                    give_back,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    #[test]
    fn the_zoom_and_the_fallen_are_kept_up_with_in_the_program() -> Result<(), String> {
        let mut app = App::new();
        app.add_plugins(ViewPlugin);
        let lens = IntoSystem::into_system(draw::lens).system_type();
        let fallen = IntoSystem::into_system(draw::note_fallen).system_type();
        let frame = app.get_schedule(Update).ok_or("no frame")?;
        let runs = |kind| {
            let mut systems = frame.graph().systems.iter();
            systems.any(|(_, system, _)| system.system_type() == kind)
        };
        assert!(runs(lens), "nothing brings the camera to the zoom");
        assert!(runs(fallen), "no body would ever fade");
        Ok(())
    }

    #[test]
    fn blows_are_marked_as_the_fight_steps() -> Result<(), String> {
        let mut app = App::new();
        app.add_plugins(ViewPlugin);
        let mark = IntoSystem::into_system(bars::mark).system_type();
        let step = app.get_schedule(FixedUpdate).ok_or("no step")?;
        assert!(
            step.graph()
                .systems
                .iter()
                .any(|(_, system, _)| system.system_type() == mark),
            "a blocked blow's breath tell would never show"
        );
        Ok(())
    }

    /// Bevy's own limit is a quarter of a second, 15 steps: on a fight whose steps
    /// are slower than real time, that is a frame of half a second or more.
    #[test]
    fn a_slow_frame_makes_up_two_steps_and_no_more() {
        let mut app = App::new();
        app.add_plugins((bevy::time::TimePlugin, ViewPlugin));
        let step = app.world().resource::<Time<Fixed>>().timestep();
        let most = app.world().resource::<Time<Virtual>>().max_delta();
        assert!(most >= step * 2, "a 30 a second screen runs slow: {most:?}");
        assert!(most < step * 3, "up to {most:?} made up in one frame");
    }

    #[test]
    fn the_blend_is_lent_and_given_back() -> Result<(), String> {
        let mut world = World::new();
        let mut fixed = Time::<Fixed>::from_hz(60.0);
        fixed.accumulate_overstep(fixed.timestep().mul_f32(0.5));
        world.insert_resource(fixed);
        world.init_resource::<Kept>();
        // A quarter speed, two quarters built up, half a tick further on.
        world.insert_resource(Blend {
            since: 0.5,
            per_tick: 0.25,
        });
        world.run_system_once(lend).map_err(|e| e.to_string())?;
        let lent = world.resource::<Time<Fixed>>().overstep_fraction();
        assert!((lent - 0.625).abs() < 1e-3, "drawn {lent} of the way");
        world
            .run_system_once(give_back)
            .map_err(|e| e.to_string())?;
        let after = world.resource::<Time<Fixed>>().overstep_fraction();
        assert!((after - 0.5).abs() < 1e-3, "the clock was left at {after}");
        Ok(())
    }
}
