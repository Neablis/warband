//! What a step's events look like: who flashes, and for how long.

use bevy::prelude::*;
use sim::combat::Event;
use sim::fighter::FighterId;

use crate::SimState;

/// Something that lights up for a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flash {
    /// The one hurt, white.
    Hurt(FighterId),
    /// The one whose guard broke, red.
    Broke(FighterId),
    /// The shield that blocked, yellow.
    Shield(FighterId),
    /// The stamina bar of one too tired to act.
    Stamina(FighterId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reaction {
    pub flash: Option<Flash>,
}

/// How an event is shown. `player` is who the person controls.
pub fn reaction(event: &Event, player: Option<FighterId>) -> Reaction {
    let flash = match *event {
        Event::Hurt { who, .. } => Some(Flash::Hurt(who)),
        Event::GuardBroke { who, .. } => Some(Flash::Broke(who)),
        Event::Blocked { who, .. } => Some(Flash::Shield(who)),
        Event::TooTired { who } => (player == Some(who)).then_some(Flash::Stamina(who)),
        Event::WindUpStarted { .. }
        | Event::Swung { .. }
        | Event::Staggered { .. }
        | Event::Fell { .. }
        | Event::Dodged { .. }
        | Event::Feinted { .. } => None,
    };
    Reaction { flash }
}

/// Steps each flash lasts.
fn length(flash: Flash) -> u8 {
    match flash {
        Flash::Hurt(_) | Flash::Shield(_) => 7,
        Flash::Broke(_) => 12,
        Flash::Stamina(_) => 20,
    }
}

/// The flashes still showing, with the steps each has left.
#[derive(Resource, Default)]
pub struct Flashes(Vec<(Flash, u8)>);

impl Flashes {
    pub fn shows(&self, flash: Flash) -> bool {
        self.0.iter().any(|(f, _)| *f == flash)
    }
}

/// Ages the flashes by a step and starts this step's.
pub(crate) fn react(sim: Res<SimState>, mut flashes: ResMut<Flashes>) {
    flashes.0.retain_mut(|(_, left)| {
        *left = left.saturating_sub(1);
        *left > 0
    });
    for event in &sim.events {
        if let Some(flash) = reaction(event, sim.driver.possessed).flash {
            flashes.0.retain(|(f, _)| *f != flash);
            flashes.0.push((flash, length(flash)));
        }
    }
}
