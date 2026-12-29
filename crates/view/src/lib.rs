//! The shared Bevy layer: draws a fight and gathers a person's input. No combat rules.

use bevy::input::InputSystems;
use bevy::prelude::*;
use sim::combat::Event;
use sim::driver::Driver;
use sim::world::{STEPS_PER_SECOND, World as Fight};

pub mod bars;
pub mod draw;
pub mod feel;
pub mod figure;
pub mod input;
pub mod report;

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

/// Draws `SimState` and fills `input::InputLatch`.
pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(f64::from(STEPS_PER_SECOND)))
            .init_resource::<input::InputLatch>()
            .init_resource::<input::PointerOverPanel>()
            .init_resource::<feel::Flashes>()
            .init_resource::<draw::Art>()
            .add_systems(Startup, draw::setup)
            .add_systems(PreUpdate, input::gather.after(InputSystems))
            .add_systems(FixedUpdate, feel::react.after(Stepping))
            .add_systems(
                Update,
                (draw::spawn, draw::fighters, bars::draw, draw::camera).chain(),
            );
    }
}
