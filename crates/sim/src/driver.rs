//! Runs a world with an AI for every fighter, except the one a person possesses.

use std::collections::BTreeMap;

use crate::ai::{self, Mind};
use crate::combat::Event;
use crate::command::Command;
use crate::fighter::{FighterId, Stance};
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
        let mut places = vec![0u8; world.fighters.len()];
        for (f, mind) in world.fighters.iter().zip(&mut self.minds) {
            // The fallen and the possessed give up their places.
            if f.stance == Stance::Down || self.possessed == Some(f.id) {
                mind.engaging = None;
            }
            let taken = mind.engaging.and_then(|t| usize::try_from(t.0).ok());
            if let Some(n) = taken.and_then(|i| places.get_mut(i)) {
                *n = n.saturating_add(1);
            }
        }
        let commands: BTreeMap<FighterId, Command> = world
            .fighters
            .iter()
            .zip(&mut self.minds)
            .map(|(f, mind)| {
                let command = if self.possessed == Some(f.id) {
                    player
                } else {
                    ai::decide(world, f.id, mind, &mut places)
                };
                (f.id, command)
            })
            .collect();
        let sticky = world.tuning.target_stickiness > 0.0;
        for (f, mind) in world.fighters.iter_mut().zip(&self.minds) {
            let keeps = sticky && f.stance != Stance::Down && self.possessed != Some(f.id);
            f.target = mind.target.filter(|_| keeps);
        }
        world.step(&commands)
    }
}
