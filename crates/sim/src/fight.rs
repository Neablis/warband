//! Whole fights between AIs, with nothing drawn.

use std::borrow::Cow;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use crate::combat::Event;
use crate::command::Command;
use crate::driver::Driver;
use crate::fighter::{FighterId, Side, Stance};
use crate::policy::Player;
use crate::scenario::Scenario;
use crate::scenario_file::ScenarioFile;
use crate::trace::StepView;
use crate::tuning::Tuning;
use crate::world::{STEPS_PER_SECOND, World};

/// Steps without a blow landed after which a fight is a stalemate: 20 seconds.
const QUIET_STEPS: u32 = 20 * STEPS_PER_SECOND as u32;

/// `run_many` calls a fight still going after two minutes a draw.
pub const MAX_STEPS: u32 = 120 * STEPS_PER_SECOND as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FightResult {
    /// `None` for a draw.
    pub winner: Option<Side>,
    /// Why nobody won, `None` when somebody did.
    pub draw: Option<Draw>,
    pub steps: u32,
    /// Fighters still up: Blue's, then Red's.
    pub standing: [u32; 2],
    /// `World::state_hash` at the end.
    pub state_hash: u64,
}

/// Shown a fight's start and then every step of it. It can only read.
pub type Observer<'a> = &'a mut dyn FnMut(&StepView<'_>);

/// Why a fight ended with no winner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    BothFell,
    /// No blow landed for 20 seconds.
    NoBlows,
    /// The fight reached its last step.
    TimeUp,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// Blue's, then Red's.
    pub wins: [u32; 2],
    /// Every draw, whatever its reason.
    pub draws: u32,
    /// The draws that were `Draw::NoBlows`.
    pub no_blows: u32,
    /// The draws that were `Draw::TimeUp`.
    pub time_ups: u32,
    pub median_seconds: f32,
    /// Why fewer fights ran than were asked for, `None` when all did.
    pub stopped: Option<Stopped>,
}

impl Summary {
    /// Fights counted: those asked for, unless the run stopped early.
    pub fn fights(&self) -> u32 {
        let [blue, red] = self.wins;
        blue + red + self.draws
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    Cancelled,
    StepBudget,
}

/// How `run_many` goes about its fights. Another thread may hold it too, to
/// cancel the run and to watch how far it is.
#[derive(Debug)]
pub struct Control {
    /// Threads to fight on. The results are the same for any number.
    pub jobs: usize,
    /// Most steps all the fights together may take. The first fight in seed
    /// order to pass it is left out, and every one after it.
    pub step_budget: Option<u64>,
    /// Set it and no further fight is started. Those under way are finished.
    pub cancel: AtomicBool,
    /// Fights finished so far in this run.
    pub done: AtomicU32,
}

impl Default for Control {
    fn default() -> Self {
        Control {
            jobs: 1,
            step_budget: None,
            cancel: AtomicBool::new(false),
            done: AtomicU32::new(0),
        }
    }
}

/// One fight, a draw if no blow lands for 20 seconds unless `scenario` says not.
/// An observer changes nothing about the fight.
pub fn run(
    scenario: &impl PerSeed,
    tuning: &Tuning,
    seed: u64,
    max_steps: u32,
    observer: Option<Observer<'_>>,
) -> FightResult {
    fight(scenario, tuning, seed, max_steps, observer)
}

fn fight(
    source: &impl PerSeed,
    tuning: &Tuning,
    seed: u64,
    max_steps: u32,
    mut observer: Option<Observer<'_>>,
) -> FightResult {
    let scenario = &*source.per_seed(seed);
    let stalemate_draw = source.stalemate_draw();
    let stand_in = source.player();
    let mut world = World::new(scenario, tuning.clone(), seed);
    let mut driver = Driver::new(&world, seed);
    let mut events = Vec::new();
    // The slot is held when a stand-in fills it. Otherwise its AI fights it, and it is
    // only pointed out to the observer.
    let mut slot = scenario
        .player
        .and_then(|i| u32::try_from(i).ok())
        .map(FighterId);
    if stand_in == Some(Player::Absent)
        && let Some(gone) = slot.take()
    {
        world.withdraw(gone);
    }
    driver.possessed = slot.filter(|_| stand_in.is_some());
    let groups = source.groups();
    if let Some(observe) = observer.as_mut() {
        observe(&StepView {
            world: &world,
            events: &events,
            player: slot,
            command: Command::default(),
            groups: &groups,
        });
    }
    let mut last_blow = 0;
    let mut quiet = false;
    while !world.is_over() && world.tick < max_steps && !quiet {
        events.clear();
        let command = driver.step_stood_in(&mut world, stand_in, slot, &mut events);
        if let Some(observe) = observer.as_mut() {
            observe(&StepView {
                world: &world,
                events: &events,
                player: slot,
                command,
                groups: &groups,
            });
        }
        let landed = |e: &Event| matches!(e, Event::Hurt { .. } | Event::Fell { .. });
        if events.iter().any(landed) {
            last_blow = world.tick;
        }
        quiet = stalemate_draw && world.tick - last_blow >= QUIET_STEPS;
    }
    let standing = [Side::Blue, Side::Red].map(|side| {
        let up = world
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down);
        u32::try_from(up.count()).unwrap_or(u32::MAX)
    });
    let winner = world.winner();
    let draw = match winner {
        Some(_) => None,
        None if world.is_over() => Some(Draw::BothFell),
        None if quiet => Some(Draw::NoBlows),
        None => Some(Draw::TimeUp),
    };
    FightResult {
        winner,
        draw,
        steps: world.tick,
        standing,
        state_hash: world.state_hash(),
    }
}

/// What `run_many` can fight: it asks for each fight's start by its seed.
pub trait PerSeed {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario>;

    /// Whether a fight with no blow landed for 20 seconds ends as a draw.
    fn stalemate_draw(&self) -> bool {
        true
    }

    /// Who stands in for the player. `None` leaves the slot to its own AI.
    fn player(&self) -> Option<Player> {
        None
    }

    /// Each fighter's scenario group, in the order of the spawns. Empty when the
    /// fight comes from no file.
    fn groups(&self) -> Vec<&str> {
        Vec::new()
    }
}

impl PerSeed for Scenario {
    fn per_seed(&self, _: u64) -> Cow<'_, Scenario> {
        Cow::Borrowed(self)
    }

    fn stalemate_draw(&self) -> bool {
        self.stalemate_draw
    }
}

impl PerSeed for ScenarioFile {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        Cow::Owned(self.expand(seed))
    }

    fn stalemate_draw(&self) -> bool {
        self.stalemate_draw
    }

    fn groups(&self) -> Vec<&str> {
        self.group_of_each()
    }
}

/// The same fight with the sides exchanged: each fighter takes the other colour,
/// and the field is mirrored so that each still starts facing the enemy.
pub struct Swapped<'a, S>(pub &'a S);

impl<S: PerSeed> PerSeed for Swapped<'_, S> {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        let mut scenario = self.0.per_seed(seed).into_owned();
        for spawn in &mut scenario.spawns {
            spawn.side = match spawn.side {
                Side::Blue => Side::Red,
                Side::Red => Side::Blue,
            };
            spawn.pos.x = -spawn.pos.x;
        }
        Cow::Owned(scenario)
    }

    fn stalemate_draw(&self) -> bool {
        self.0.stalemate_draw()
    }

    fn player(&self) -> Option<Player> {
        self.0.player()
    }

    fn groups(&self) -> Vec<&str> {
        self.0.groups()
    }
}

/// Up to `count` fights on the seeds from `first_seed` up, in seed order, and
/// why any are missing. Those returned are always the first ones.
pub fn run_each(
    scenario: &(impl PerSeed + Sync),
    tuning: &Tuning,
    first_seed: u64,
    count: u32,
    control: &Control,
) -> (Vec<FightResult>, Option<Stopped>) {
    in_order(count, control, |i| {
        let seed = first_seed.wrapping_add(u64::from(i));
        let result = fight(scenario, tuning, seed, MAX_STEPS, None);
        (result, result.steps)
    })
}

/// Fights numbered from 0 to `count`, shared among the threads `control` asks for
/// and returned in order, under its budget and its cancel flag. `one` gives what
/// to keep of a fight and the steps it took.
pub(crate) fn in_order<T: Send>(
    count: u32,
    control: &Control,
    one: impl Fn(u32) -> (T, u32) + Sync,
) -> (Vec<T>, Option<Stopped>) {
    control.done.store(0, Ordering::Relaxed);
    let next = AtomicU32::new(0);
    let spent = AtomicU64::new(0);
    let budget = control.step_budget.unwrap_or(u64::MAX);
    // Numbers are claimed in order and every claimed fight is finished, so what
    // has run is always the first so many.
    let work = || {
        let mut ran = Vec::new();
        while !control.cancel.load(Ordering::Relaxed) && spent.load(Ordering::Relaxed) <= budget {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= count {
                break;
            }
            let (kept, steps) = one(i);
            spent.fetch_add(u64::from(steps), Ordering::Relaxed);
            control.done.fetch_add(1, Ordering::Relaxed);
            ran.push((i, steps, kept));
        }
        ran
    };
    let jobs = control.jobs.min(count as usize).max(1);
    let mut ran: Vec<(u32, u32, T)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..jobs).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    ran.sort_unstable_by_key(|&(i, _, _)| i);
    let claimed = ran.len();
    let mut spent = 0;
    let results: Vec<T> = ran
        .into_iter()
        .take_while(|&(_, steps, _)| {
            spent += u64::from(steps);
            spent <= budget
        })
        .map(|(_, _, kept)| kept)
        .collect();
    let stopped = if results.len() < claimed {
        Some(Stopped::StepBudget)
    } else if results.len() < count as usize {
        Some(Stopped::Cancelled)
    } else {
        None
    };
    (results, stopped)
}

/// `run_each`, added up.
pub fn run_many(
    scenario: &(impl PerSeed + Sync),
    tuning: &Tuning,
    first_seed: u64,
    count: u32,
    control: &Control,
) -> Summary {
    let (results, stopped) = run_each(scenario, tuning, first_seed, count, control);
    let mut summary = Summary {
        wins: [0, 0],
        draws: 0,
        no_blows: 0,
        time_ups: 0,
        median_seconds: 0.0,
        stopped,
    };
    let mut lengths = Vec::new();
    for result in results {
        let [blue, red] = &mut summary.wins;
        match result.winner {
            Some(Side::Blue) => *blue += 1,
            Some(Side::Red) => *red += 1,
            None => summary.draws += 1,
        }
        match result.draw {
            Some(Draw::NoBlows) => summary.no_blows += 1,
            Some(Draw::TimeUp) => summary.time_ups += 1,
            Some(Draw::BothFell) | None => {}
        }
        // No fight here is longer than `MAX_STEPS`, which fits.
        lengths.push(u16::try_from(result.steps).unwrap_or(u16::MAX));
    }
    summary.median_seconds = median(&mut lengths) / f32::from(STEPS_PER_SECOND);
    summary
}

/// The 95% range of the true rate behind `hits` in `trials`, each end from 0 to 1
/// (Wilson's score interval). `None` for no trials.
pub fn wilson(hits: u32, trials: u32) -> Option<(f64, f64)> {
    // The normal distribution's two-sided 95% point.
    const Z: f64 = 1.959_964;
    if trials == 0 {
        return None;
    }
    let n = f64::from(trials);
    let p = f64::from(hits) / n;
    let shrink = 1.0 + Z * Z / n;
    let middle = (p + Z * Z / (2.0 * n)) / shrink;
    let half = Z * (p * (1.0 - p) / n + Z * Z / (4.0 * n * n)).sqrt() / shrink;
    Some(((middle - half).max(0.0), (middle + half).min(1.0)))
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
