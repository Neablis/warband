//! Reads the fight, and settles on what the music should say about it. Every
//! rule that stops the music flitting between tracks is here.

use bevy::prelude::*;
use serde::Deserialize;
use sim::combat::Event;
use sim::fighter::{FighterId, Side, Stance};
use sim::world::{STEPS_PER_SECOND, World as Fight};

use super::Setting;
use crate::SimState;

/// What is going on. `music.ron` says which of these each track suits.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Moment {
    /// The fight has not begun.
    Planning,
    /// It has, and no blow has met anyone yet.
    Approach,
    /// Blows are landing, and it is still anyone's.
    Battle,
    Winning,
    Losing,
    /// All but lost.
    LastStand,
    Victory,
    Defeat,
}

impl Moment {
    #[cfg(test)]
    pub(super) const ALL: [Moment; 8] = [
        Moment::Planning,
        Moment::Approach,
        Moment::Battle,
        Moment::Winning,
        Moment::Losing,
        Moment::LastStand,
        Moment::Victory,
        Moment::Defeat,
    ];

    /// What to look for a track under, best first. A track for `Battle` alone
    /// so covers the whole of a fight.
    pub(super) fn or_else(self) -> &'static [Moment] {
        match self {
            Moment::Planning => &[Moment::Planning],
            Moment::Approach => &[Moment::Approach, Moment::Battle],
            Moment::Battle => &[Moment::Battle],
            Moment::Winning => &[Moment::Winning, Moment::Battle],
            Moment::Losing => &[Moment::Losing, Moment::Battle],
            Moment::LastStand => &[Moment::LastStand, Moment::Losing, Moment::Battle],
            Moment::Victory => &[Moment::Victory],
            Moment::Defeat => &[Moment::Defeat],
        }
    }

    /// The fight is under way.
    pub(super) fn fighting(self) -> bool {
        match self {
            Moment::Approach
            | Moment::Battle
            | Moment::Winning
            | Moment::Losing
            | Moment::LastStand => true,
            Moment::Planning | Moment::Victory | Moment::Defeat => false,
        }
    }
}

/// The lead at which the music says so. A first guess, for a playtest to move.
pub(super) const TIPS_AT: f32 = 0.2;
/// The lead, the other way, at which all is but lost.
const LAST_STAND_AT: f32 = -0.6;
/// How far back over its line the lead must go before the music takes it back,
/// so that a lead sitting on the line does not flip the music to and fro.
const SLACK: f32 = 0.1;
/// Seconds a moment lasts before the run of the fight may change it. The end of
/// the fight does not wait.
pub(super) const HOLD: f32 = 8.0;
/// Seconds a new place must last before the music believes it, so that walking
/// along a border does not flip the music either.
pub(super) const SETTLES: f32 = 3.0;

/// The fight as the music sees it, from the person's side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Scene {
    Waiting,
    Closing,
    /// From -1, all but lost, to 1, all but won.
    Fighting {
        lead: f32,
    },
    Won,
    Lost,
    /// Over, with nobody the winner.
    Drawn,
}

impl Scene {
    pub(super) fn of(fight: &Fight, ours: Side, met: bool) -> Scene {
        match fight.winner() {
            _ if fight.tick == 0 => Scene::Waiting,
            Some(winner) if winner == ours => Scene::Won,
            Some(_) => Scene::Lost,
            None if fight.is_over() => Scene::Drawn,
            None if !met => Scene::Closing,
            None => Scene::Fighting {
                lead: lead(
                    strength_left(fight, ours),
                    strength_left(fight, other(ours)),
                ),
            },
        }
    }
}

fn other(side: Side) -> Side {
    match side {
        Side::Blue => Side::Red,
        Side::Red => Side::Blue,
    }
}

/// How far ahead `ours` is, -1 to 1, as a share of all that is left: late in a
/// long fight, when little is, a small difference decides it.
fn lead(ours: f32, theirs: f32) -> f32 {
    let left = ours + theirs;
    if left > 0.0 {
        (ours - theirs) / left
    } else {
        0.0
    }
}

/// How much of what `side` came with can still fight, 0 to 1. A share, so that
/// one champion against ten starts level.
fn strength_left(fight: &Fight, side: Side) -> f32 {
    let (mut left, mut whole) = (0.0, 0.0);
    for fighter in fight.fighters.iter().filter(|f| f.side == side) {
        let most = fighter.stats.max_health;
        whole += most;
        if fighter.stance != Stance::Down && !fighter.routed {
            left += fighter.health.clamp(0.0, most);
        }
    }
    if whole > 0.0 { left / whole } else { 0.0 }
}

/// How fast blows are landing.
#[derive(Resource, Default)]
pub(crate) struct Heat {
    /// Blows, each fading over a few seconds.
    blows: f32,
    /// Any have landed this fight.
    pub(super) met: bool,
}

/// The share of the heat that is left a second later.
const COOLS: f32 = 0.7;
/// The heat that is half of the fiercest: about two blows a second.
const HALF: f32 = 6.0;

impl Heat {
    pub(super) fn step(&mut self, blows: u16) {
        self.blows *= COOLS.powf(1.0 / f32::from(STEPS_PER_SECOND));
        self.blows += f32::from(blows);
        self.met |= blows > 0;
    }

    /// 0, nothing landing, towards 1, a melee. It has no steps in it.
    pub(super) fn fierceness(&self) -> f32 {
        self.blows / (self.blows + HALF)
    }
}

/// Counts the blows of the latest step.
pub(super) fn listen(sim: Res<SimState>, mut heat: ResMut<Heat>) {
    let landed = |e: &&Event| {
        matches!(
            e,
            Event::Hurt { .. } | Event::Blocked { .. } | Event::GuardBroke { .. }
        )
    };
    let blows = sim.events.iter().filter(landed).count();
    heat.step(u16::try_from(blows).unwrap_or(u16::MAX));
}

/// Keeps the moment and the place, and decides when each has changed.
#[derive(Resource, Default)]
pub(crate) struct Director {
    /// `None` is silence.
    pub(super) moment: Option<Moment>,
    pub(super) places: Vec<String>,
    /// Goes up with every new fight, whose music starts from the top.
    pub(super) fight: u32,
    /// Seconds the moment has lasted.
    held: f32,
    /// Where else the program has said the fight is, and for how many seconds.
    heading: Vec<String>,
    elsewhere: f32,
    /// The fighter the person plays, or played until it fell.
    body: Option<FighterId>,
}

impl Director {
    /// The side the person is on. A fall takes their fighter from them but not
    /// their side; leaving one that still stands puts them in Blue's command seat.
    fn side(&mut self, sim: &SimState) -> Side {
        let find = |id| sim.world.fighters.iter().find(|f| Some(f.id) == id);
        if sim.driver.possessed.is_some() {
            self.body = sim.driver.possessed;
        } else if find(self.body).is_some_and(|f| f.stance != Stance::Down) {
            self.body = None;
        }
        find(self.body).map_or(Side::Blue, |f| f.side)
    }

    /// Takes in the fight, `seconds` on from the last look.
    pub(super) fn follow(&mut self, scene: Scene, seconds: f32) -> Option<Moment> {
        self.held += seconds;
        let wanted = match scene {
            Scene::Waiting => Some(Moment::Planning),
            Scene::Drawn => None,
            Scene::Won => Some(Moment::Victory),
            Scene::Lost => Some(Moment::Defeat),
            Scene::Closing => Some(self.under_way(Moment::Approach, false)),
            Scene::Fighting { lead } => Some(self.under_way(Self::fits(lead), self.lingers(lead))),
        };
        if wanted != self.moment {
            self.moment = wanted;
            self.held = 0.0;
        }
        self.moment
    }

    fn fits(lead: f32) -> Moment {
        if lead <= LAST_STAND_AT {
            Moment::LastStand
        } else if lead <= -TIPS_AT {
            Moment::Losing
        } else if lead >= TIPS_AT {
            Moment::Winning
        } else {
            Moment::Battle
        }
    }

    /// The lead has not gone back far enough to take back what was said.
    fn lingers(&self, lead: f32) -> bool {
        match self.moment {
            Some(Moment::Winning) => lead > TIPS_AT - SLACK,
            Some(Moment::Losing) => lead < SLACK - TIPS_AT && lead > LAST_STAND_AT,
            Some(Moment::LastStand) => lead < LAST_STAND_AT + SLACK,
            Some(
                Moment::Planning
                | Moment::Approach
                | Moment::Battle
                | Moment::Victory
                | Moment::Defeat,
            )
            | None => false,
        }
    }

    fn under_way(&self, fits: Moment, lingers: bool) -> Moment {
        match self.moment.filter(|m| m.fighting()) {
            Some(now) if self.held < HOLD || lingers => now,
            // A new fight opens level, whatever the last one ended on.
            None if fits != Moment::Approach => Moment::Battle,
            Some(_) | None => fits,
        }
    }

    /// Takes in where the program says the fight is.
    pub(super) fn arrive(&mut self, places: &[String], seconds: f32) {
        if self.places == places {
            self.elsewhere = 0.0;
            return;
        }
        if self.heading != places {
            self.heading = places.to_vec();
            self.elsewhere = 0.0;
        }
        self.elsewhere += seconds;
        let fighting = self.moment.is_some_and(Moment::fighting);
        if !fighting || self.elsewhere >= SETTLES {
            self.places = places.to_vec();
            self.elsewhere = 0.0;
        }
    }
}

/// Keeps the director in step with the fight.
pub(super) fn direct(
    sim: Option<Res<SimState>>,
    setting: Res<Setting>,
    time: Res<Time<Virtual>>,
    mut heat: ResMut<Heat>,
    mut director: ResMut<Director>,
    mut last: Local<u32>,
) {
    let Some(sim) = sim else {
        return;
    };
    let tick = sim.world.tick;
    // The steps went back, so this is another fight, perhaps already going.
    if tick < std::mem::replace(&mut *last, tick) {
        *heat = Heat::default();
        director.moment = None;
        director.body = None;
        director.fight = director.fight.wrapping_add(1);
    }
    // Before the moment, so that a fight starts where it is.
    director.arrive(&setting.places, time.delta_secs());
    let scene = Scene::of(&sim.world, director.side(&sim), heat.met);
    director.follow(scene, time.delta_secs());
}
