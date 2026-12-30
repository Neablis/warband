//! Whole fights between AIs, with nothing drawn.

use std::borrow::Cow;

use crate::command::Command;
use crate::driver::Driver;
use crate::fighter::{Side, Stance};
use crate::scenario::Scenario;
use crate::scenario_file::ScenarioFile;
use crate::tuning::Tuning;
use crate::world::{STEPS_PER_SECOND, World};

/// `run_many` calls a fight still going after two minutes a draw.
pub const MAX_STEPS: u32 = 120 * STEPS_PER_SECOND as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightResult {
    /// `None` when both sides fell, or time ran out.
    pub winner: Option<Side>,
    pub steps: u32,
    /// Fighters still up: Blue's, then Red's.
    pub standing: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// Blue's, then Red's.
    pub wins: [u32; 2],
    pub draws: u32,
    pub median_seconds: f32,
}

pub fn run(scenario: &Scenario, tuning: &Tuning, seed: u64, max_steps: u32) -> FightResult {
    let mut world = World::new(scenario, tuning.clone(), seed);
    let mut driver = Driver::new(&world, seed);
    let mut events = Vec::new();
    while !world.is_over() && world.tick < max_steps {
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
    }
    let standing = [Side::Blue, Side::Red].map(|side| {
        let up = world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down);
        u32::try_from(up.count()).unwrap_or(u32::MAX)
    });
    FightResult {
        winner: world.winner(),
        steps: world.tick,
        standing,
    }
}

/// What `run_many` can fight: it asks for each fight's start by its seed.
pub trait PerSeed {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario>;
}

impl PerSeed for Scenario {
    fn per_seed(&self, _: u64) -> Cow<'_, Scenario> {
        Cow::Borrowed(self)
    }
}

impl PerSeed for ScenarioFile {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        Cow::Owned(self.expand(seed))
    }
}

/// `count` fights on the seeds from `first_seed` up.
pub fn run_many(scenario: &impl PerSeed, tuning: &Tuning, first_seed: u64, count: u32) -> Summary {
    let mut wins = [0, 0];
    let mut draws = 0;
    let mut lengths = Vec::new();
    for i in 0..count {
        let seed = first_seed.wrapping_add(u64::from(i));
        let result = run(&scenario.per_seed(seed), tuning, seed, MAX_STEPS);
        let [blue, red] = &mut wins;
        match result.winner {
            Some(Side::Blue) => *blue += 1,
            Some(Side::Red) => *red += 1,
            None => draws += 1,
        }
        // No fight here is longer than `MAX_STEPS`, which fits.
        lengths.push(u16::try_from(result.steps).unwrap_or(u16::MAX));
    }
    Summary {
        wins,
        draws,
        median_seconds: median(&mut lengths) / f32::from(STEPS_PER_SECOND),
    }
}

/// The middle one, or the mean of the middle two. 0 for none.
fn median(values: &mut [u16]) -> f32 {
    values.sort_unstable();
    let middle = values.len() / 2;
    let upper = values.get(middle).copied().unwrap_or(0);
    let lower = if values.len().is_multiple_of(2) {
        middle
            .checked_sub(1)
            .and_then(|i| values.get(i))
            .copied()
            .unwrap_or(0)
    } else {
        upper
    };
    (f32::from(lower) + f32::from(upper)) / 2.0
}
