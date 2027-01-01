//! Which bodies still lie on the field. A long battle leaves a thousand, so only
//! the latest are kept, and the oldest fade away. It is only for the eye: in the
//! fight they are all still there, with the arrows they carried.

use std::collections::VecDeque;

use bevy::prelude::*;
use sim::fighter::{Fighter, FighterId};
use sim::world::{STEPS_PER_SECOND, World};

use crate::SimState;

/// Bodies kept on the field.
const KEPT: usize = 300;
/// Steps that one takes to fade.
const FADES_OVER: u32 = 2 * STEPS_PER_SECOND as u32;

#[derive(Clone, Copy)]
enum Body {
    /// Not one yet.
    None,
    Lying,
    /// Since this step.
    Fading(u32),
}

/// The bodies, in the order they fell.
#[derive(Resource, Default)]
pub(crate) struct Fallen {
    tick: u32,
    /// For each fighter, by place in the list.
    bodies: Vec<Body>,
    /// The places of those lying, oldest first.
    lying: VecDeque<usize>,
}

/// Has died here, and did not get away.
fn fell(f: &Fighter) -> bool {
    f.is_down() && !f.escaped
}

impl Fallen {
    /// Takes in who has fallen since this was last asked, from how they stand and
    /// not from what was told of it, so that none can be missed.
    pub(super) fn note(&mut self, world: &World) {
        if world.tick < self.tick || self.bodies.len() != world.fighters.len() {
            // Another fight.
            self.bodies = vec![Body::None; world.fighters.len()];
            self.lying.clear();
        }
        self.tick = world.tick;
        for (place, (body, f)) in self.bodies.iter_mut().zip(&world.fighters).enumerate() {
            if matches!(body, Body::None) && fell(f) {
                *body = Body::Lying;
                self.lying.push_back(place);
            }
        }
        let over = self.lying.len().saturating_sub(KEPT);
        for place in self.lying.drain(..over) {
            if let Some(body) = self.bodies.get_mut(place) {
                *body = Body::Fading(world.tick);
            }
        }
    }

    /// How much of their body is left to see, from 1 down to 0.
    pub(super) fn left(&self, who: FighterId) -> f32 {
        let place = usize::try_from(who.0).ok();
        match place.and_then(|place| self.bodies.get(place)) {
            Some(Body::Fading(since)) => {
                let faded = self.tick.saturating_sub(*since).min(FADES_OVER);
                1.0 - faded as f32 / FADES_OVER as f32
            }
            _ => 1.0,
        }
    }

    /// Where a body is going or gone and its arrows are still there to be picked
    /// up, in metres, and how many.
    pub(super) fn quivers(&self, world: &World) -> impl Iterator<Item = (Vec2, u16)> {
        let bodies = self.bodies.iter().zip(&world.fighters);
        bodies
            .filter(|(body, f)| matches!(body, Body::Fading(_)) && f.arrows_left > 0)
            .map(|(_, f)| (f.pos, f.arrows_left))
    }
}

/// Keeps `Fallen` up with the fight.
pub(crate) fn note_fallen(sim: Res<SimState>, mut fallen: ResMut<Fallen>) {
    fallen.note(&sim.world);
}

#[cfg(test)]
pub(super) mod tests {
    use sim::fighter::Stance;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;

    use super::*;

    /// A fight of `KEPT` and `more`, all standing.
    pub(crate) fn crowd(more: usize) -> Result<World, String> {
        let mut duel = by_name("duel").ok_or("no duel")?;
        let one = duel.spawns.first().ok_or("nobody")?.clone();
        duel.spawns = vec![one; KEPT + more];
        Ok(World::new(&duel, Tuning::default(), 7))
    }

    #[test]
    fn the_oldest_bodies_fade_and_the_latest_stay() -> Result<(), String> {
        let mut world = crowd(2)?;
        let mut fallen = Fallen::default();
        // The last in the list falls first.
        for place in (0..world.fighters.len()).rev() {
            world.fighters[place].stance = Stance::Down;
            world.tick += 1;
            fallen.note(&world);
        }
        let last = world.fighters.len() - 1;
        let ids: Vec<FighterId> = world.fighters.iter().map(|f| f.id).collect();
        let left = |fallen: &Fallen, place: usize| fallen.left(ids[place]);
        assert!(left(&fallen, last) < 1.0, "the first to fall is not fading");
        assert!(left(&fallen, last) > 0.9, "it went at once");
        assert!(left(&fallen, last - 2) >= 1.0, "one too many is fading");
        assert!(left(&fallen, 0) >= 1.0, "the last to fall is fading");
        world.tick += FADES_OVER;
        fallen.note(&world);
        assert!(left(&fallen, last) <= 0.0, "it never went");
        // Started again, nobody has fallen.
        let mut again = crowd(2)?;
        fallen.note(&again);
        again.tick = 10 * world.tick;
        fallen.note(&again);
        assert!(left(&fallen, last) >= 1.0, "gone from the next fight");
        Ok(())
    }
}
