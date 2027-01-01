//! Runs a world with an AI for every fighter, except the one a person or a stand-in
//! possesses.

use crate::ai::{self, Mind};
use crate::combat::Event;
use crate::command::{self, Command};
use crate::fighter::{FighterId, Stance};
use crate::policy::{self, Player};
use crate::world::World;

pub struct Driver {
    pub possessed: Option<FighterId>,
    /// One for each of `World::fighters`, in the same order.
    pub minds: Vec<Mind>,
    /// Filled afresh each step, and kept so that a step allocates neither.
    places: Vec<u8>,
    commands: Vec<Command>,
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
            places: Vec::new(),
            commands: Vec::new(),
        }
    }

    /// Advances one step. `player` is what the possessed fighter does. What happens
    /// is added to `events`, which is not emptied first.
    pub fn step(&mut self, world: &mut World, player: Command, events: &mut Vec<Event>) {
        self.advance(world, false, None, |_, _, _| player, events);
    }

    /// `step` with nobody possessed, returning what `watched`'s AI chose:
    /// the agency-proxy seat (M6 part 7). The fight is the AI fight.
    pub fn step_watched(
        &mut self,
        world: &mut World,
        watched: Option<FighterId>,
        events: &mut Vec<Event>,
    ) -> Command {
        self.advance(world, true, watched, |_, _, _| Command::default(), events)
    }

    /// `step` with a stand-in choosing the possessed fighter's command, which is
    /// returned. With no stand-in nobody is possessed, and what is returned is what
    /// the AI of `watched` chose.
    pub(crate) fn step_stood_in(
        &mut self,
        world: &mut World,
        stand_in: Option<Player>,
        watched: Option<FighterId>,
        events: &mut Vec<Event>,
    ) -> Command {
        // The AI stand-in keeps a place and a target as any AI does, so that at a
        // fighter's own skill it fights just as that fighter would have.
        let keeps = matches!(stand_in, Some(Player::Ai(_)));
        let possessed = self.possessed;
        let choose = |world: &World, mind: Option<&mut Mind>, places: &mut [u8]| match (
            stand_in, possessed, mind,
        ) {
            (Some(player), Some(me), Some(mind)) => {
                policy::command(player, world, me, mind, places)
            }
            _ => Command::default(),
        };
        self.advance(world, keeps, watched, choose, events)
    }

    fn advance(
        &mut self,
        world: &mut World,
        keeps_as_ai: bool,
        watched: Option<FighterId>,
        choose: impl FnOnce(&World, Option<&mut Mind>, &mut [u8]) -> Command,
        events: &mut Vec<Event>,
    ) -> Command {
        let held_by_hand = self.possessed.filter(|_| !keeps_as_ai);
        let mut choose = Some(choose);
        let mut chosen = Command::default();
        let places = &mut self.places;
        places.clear();
        places.resize(world.fighters.len(), 0);
        for (f, mind) in world.fighters.iter().zip(&mut self.minds) {
            // The fallen and the possessed give up their places.
            if f.stance == Stance::Down || held_by_hand == Some(f.id) {
                mind.engaging = None;
            }
            let taken = mind.engaging.and_then(|t| usize::try_from(t.0).ok());
            if let Some(n) = taken.and_then(|i| places.get_mut(i)) {
                *n = n.saturating_add(1);
            }
        }
        self.commands.clear();
        for (f, mind) in world.fighters.iter().zip(&mut self.minds) {
            let command = if self.possessed == Some(f.id) {
                if let Some(choose) = choose.take() {
                    chosen = choose(world, Some(mind), places);
                }
                chosen
            } else {
                let command = ai::decide(world, f.id, mind, places);
                if watched == Some(f.id) {
                    chosen = command;
                }
                command
            };
            command::put(&mut self.commands, f.id, command);
        }
        let sticky = world.tuning.target_stickiness > 0.0;
        for (f, mind) in world.fighters.iter_mut().zip(&self.minds) {
            let keeps = sticky && f.stance != Stance::Down && held_by_hand != Some(f.id);
            f.target = mind.target.filter(|_| keeps);
        }
        world.step(&self.commands, events);
        chosen
    }
}
