//! What the sandbox does with a fight besides stepping it. No Bevy types.

use sim::driver::Driver;
use sim::fighter::{FighterId, Stance};
use sim::scenario::Scenario;
use sim::tuning::Tuning;
use sim::world::World;

pub struct Session {
    pub scenario: Scenario,
    pub tuning: Tuning,
    pub seed: u64,
}

impl Session {
    /// The fight from its start, with the person in control of the scenario's player.
    pub fn restart(&self) -> (World, Driver) {
        let world = World::new(&self.scenario, self.tuning.clone(), self.seed);
        let mut driver = Driver::new(&world, self.seed);
        driver.possessed = self.player();
        (world, driver)
    }

    /// The fighter a person starts in control of.
    pub fn player(&self) -> Option<FighterId> {
        let index = self.scenario.player?;
        u32::try_from(index).ok().map(FighterId)
    }

    /// After a step: whoever has fallen is no longer anyone's to control.
    pub fn after_step(&self, world: &World, driver: &mut Driver) {
        let standing = |id: &FighterId| {
            world
                .fighters
                .iter()
                .any(|f| f.id == *id && f.stance != Stance::Down)
        };
        driver.possessed = driver.possessed.filter(standing);
    }
}

/// Whether the fight runs. It waits for the person's first press, and stops
/// while the window is not in front.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gate {
    started: bool,
    focused: bool,
}

impl Gate {
    /// Once per drawn frame. True when this frame's press has just started the fight.
    pub fn frame(&mut self, focused: bool, pressed: bool) -> bool {
        // The click that brings the window back only does that.
        let starts = !self.started && focused && self.focused && pressed;
        self.started |= starts;
        self.focused = focused;
        starts
    }

    pub fn waiting(self) -> bool {
        !self.started
    }

    pub fn paused(self) -> bool {
        self.started && !self.focused
    }

    pub fn runs(self) -> bool {
        self.started && self.focused
    }

    /// Back to waiting for a press.
    pub fn restart(&mut self) {
        self.started = false;
    }
}

#[cfg(test)]
mod tests {
    use sim::command::Command;
    use sim::scenario::by_name;

    use super::*;

    fn session() -> Result<Session, &'static str> {
        Ok(Session {
            scenario: by_name("duel").ok_or("no duel")?,
            tuning: Tuning::default(),
            seed: 7,
        })
    }

    /// Ten seconds with nothing pressed, so the opponent does as it likes.
    fn play(session: &Session) -> u64 {
        let (mut world, mut driver) = session.restart();
        for _ in 0..600 {
            driver.step(&mut world, Command::default());
            session.after_step(&world, &mut driver);
        }
        world.state_hash()
    }

    #[test]
    fn the_click_that_returns_does_not_start() {
        let mut gate = Gate::default();
        gate.frame(true, false);
        gate.frame(false, false);
        assert!(!gate.frame(true, true), "the returning click started it");
        assert!(gate.waiting());
        assert!(gate.frame(true, true), "the next press did not start it");
    }

    #[test]
    fn restart_repeats_exactly() -> Result<(), &'static str> {
        let session = session()?;
        assert_eq!(
            play(&session),
            play(&session),
            "a restart played differently"
        );
        Ok(())
    }

    #[test]
    fn fallen_player_becomes_a_watcher() -> Result<(), &'static str> {
        let session = session()?;
        let (mut world, mut driver) = session.restart();
        session.after_step(&world, &mut driver);
        assert_eq!(driver.possessed, Some(FighterId(0)));
        world.fighters.first_mut().ok_or("no fighters")?.stance = Stance::Down;
        session.after_step(&world, &mut driver);
        assert_eq!(driver.possessed, None, "the fallen are still controlled");
        Ok(())
    }

    #[test]
    fn restart_gives_control_back() -> Result<(), &'static str> {
        let session = session()?;
        let (mut world, mut driver) = session.restart();
        world.fighters.first_mut().ok_or("no fighters")?.stance = Stance::Down;
        session.after_step(&world, &mut driver);
        let (_, driver) = session.restart();
        assert_eq!(
            driver.possessed,
            Some(FighterId(0)),
            "restart left no control"
        );
        Ok(())
    }
}
