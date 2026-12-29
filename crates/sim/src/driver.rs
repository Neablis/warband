//! Runs a world with an AI for every fighter, except the one a person possesses.

use std::collections::BTreeMap;

use crate::ai::{self, Mind};
use crate::combat::Event;
use crate::command::Command;
use crate::fighter::FighterId;
use crate::world::World;

pub struct Driver {
    pub possessed: Option<FighterId>,
    /// One for each of `World::fighters`, in the same order.
    pub minds: Vec<Mind>,
}

impl Driver {
    pub fn new(world: &World, seed: u64) -> Driver {
        Driver {
            possessed: None,
            minds: world
                .fighters
                .iter()
                .map(|f| Mind::new(seed, f.id))
                .collect(),
        }
    }

    /// Advances one step. `player` is what the possessed fighter does.
    pub fn step(&mut self, world: &mut World, player: Command) -> Vec<Event> {
        let commands: BTreeMap<FighterId, Command> = world
            .fighters
            .iter()
            .zip(&mut self.minds)
            .map(|(f, mind)| {
                let command = if self.possessed == Some(f.id) {
                    player
                } else {
                    ai::decide(world, f.id, mind)
                };
                (f.id, command)
            })
            .collect();
        world.step(&commands)
    }
}
