//! What happened in one fight, kept for measuring it. It only reads the world, so a
//! fight is the same watched or not.

use glam::Vec2;

use crate::combat::{Event, weapon};
use crate::command::Command;
use crate::company::AdoptionEvent;
use crate::fight::{self, FightResult, PerSeed};
use crate::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use crate::maths;
use crate::policy::unable_to_answer;
use crate::tuning::Tuning;
use crate::world::World;

/// Steps between one sample of the player and the next.
pub const SAMPLE_EVERY: u32 = 6;

/// What an observer is shown: the start of a fight, then every step of it.
pub struct StepView<'a> {
    pub world: &'a World,
    /// This step's, none at the start.
    pub events: &'a [Event],
    /// The slot a person or a stand-in holds.
    pub player: Option<FighterId>,
    /// What the player did this step.
    pub command: Command,
    /// Each fighter's scenario group, at its id. Empty for a fight from no file.
    pub groups: &'a [&'a str],
}

/// One fighter as it came to the fight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entrant {
    pub id: FighterId,
    pub side: Side,
    pub level: u8,
    /// What it was worth (`power::worth`).
    pub worth: f32,
    pub ai_skill: f32,
    pub start: Vec2,
    pub max_health: f32,
    /// Taken out before the first step: it keeps its place in the list, and no more.
    pub absent: bool,
    /// Its place in `Trace::groups`, `None` for a fight from no file.
    pub group: Option<u16>,
}

impl Entrant {
    /// What it brought: nothing if it was not there.
    pub fn points(&self) -> f32 {
        if self.absent { 0.0 } else { self.worth }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed {
    pub tick: u32,
    pub event: Event,
}

/// The player, every `SAMPLE_EVERY` steps from the start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub tick: u32,
    pub pos: Vec2,
    pub facing: Vec2,
    pub stance: Stance,
    /// Centre to centre, infinite with no enemy up.
    pub nearest_enemy: f32,
    /// Mean distance of living allies (player included) from their centroid, metres.
    /// NaN with no ally up. Squad-coherence proxy before squads exist (M6).
    pub ally_spread: f32,
    /// Player's distance from the living allies' centroid, metres. NaN as above.
    pub to_ally_centroid: f32,
    /// Aura channels on the player at this sample (M6 part 7): latency
    /// and correction multipliers, 1.0 unaided, and how many sources
    /// reach them. Split by exposure, these are the aura gate's numbers.
    pub aura_latency: f32,
    pub aura_correction: f32,
    pub aura_sources: u32,
}

/// An enemy within the player's reach became unable to answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    pub tick: u32,
    pub who: FighterId,
    pub stance: Stance,
}

/// An enemy began a wind-up: where it was to the player, who was up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warning {
    pub tick: u32,
    pub by: FighterId,
    pub kind: AttackKind,
    pub distance: f32,
    /// Radians off the way the player faced, 0 to pi.
    pub off_facing: f32,
}

/// Health one fighter took from another, never more than was left to take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Damage {
    pub tick: u32,
    pub by: FighterId,
    pub who: FighterId,
    pub amount: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    /// Every fighter, each at its id.
    pub fighters: Vec<Entrant>,
    /// The ids of the scenario's groups that have a fighter here.
    pub groups: Vec<String>,
    pub player: Option<FighterId>,
    pub steps: u32,
    /// Everything that happened, in order. Deaths are its `Fell`s.
    pub events: Vec<Timed>,
    /// The player's, one for each step: with no stand-in, what its own AI chose. Empty
    /// with no player.
    pub commands: Vec<Command>,
    /// The player's after each step, one for each command.
    pub stances: Vec<Stance>,
    pub samples: Vec<Sample>,
    pub openings: Vec<Opening>,
    pub warnings: Vec<Warning>,
    /// Adoption events as the world recorded them (M6 part 7): orders
    /// adopted wholesale and soldier targets adopted as fact.
    pub adoptions: Vec<AdoptionEvent>,
    /// Which fighters were an opening a step ago.
    open: Vec<bool>,
}

impl Trace {
    /// Fights one fight and keeps what happened.
    pub fn of(
        scenario: &impl PerSeed,
        tuning: &Tuning,
        seed: u64,
        max_steps: u32,
    ) -> (FightResult, Trace) {
        let mut trace = Trace::default();
        let result = fight::run(
            scenario,
            tuning,
            seed,
            max_steps,
            Some(&mut |view| trace.observe(view)),
        );
        (result, trace)
    }

    pub fn observe(&mut self, view: &StepView<'_>) {
        let world = view.world;
        if self.fighters.is_empty() {
            self.fighters = world
                .fighters
                .iter()
                .map(|f| Entrant {
                    id: f.id,
                    side: f.side,
                    level: f.level,
                    worth: f.stats.worth,
                    ai_skill: f.ai_skill,
                    start: f.pos,
                    max_health: f.health,
                    absent: f.stance == Stance::Down,
                    group: self.group_index(view.groups, f.id),
                })
                .collect();
            self.player = view.player;
            self.open = vec![false; world.fighters.len()];
        }
        let tick = world.tick;
        self.steps = tick;
        if world.adoption_events().len() > self.adoptions.len() {
            self.adoptions = world.adoption_events().to_vec();
        }
        self.events
            .extend(view.events.iter().map(|&event| Timed { tick, event }));
        let Some(own) = view.player.and_then(|id| fighter(world, id)) else {
            return;
        };
        if tick > 0 {
            self.commands.push(view.command);
            self.stances.push(own.stance);
        }
        if tick.is_multiple_of(SAMPLE_EVERY) {
            self.sample(world, own);
        }
        if own.stance != Stance::Down {
            self.look(view, own);
        }
    }

    fn group_index(&mut self, groups: &[&str], who: FighterId) -> Option<u16> {
        let name = *groups.get(usize::try_from(who.0).ok()?)?;
        let at = match self.groups.iter().position(|g| g == name) {
            Some(at) => at,
            None => {
                self.groups.push(name.to_owned());
                self.groups.len() - 1
            }
        };
        u16::try_from(at).ok()
    }

    fn sample(&mut self, world: &World, own: &Fighter) {
        let nearest_enemy = world
            .fighters
            .iter()
            .filter(|f| f.side != own.side && f.stance != Stance::Down)
            .map(|f| f.pos.distance(own.pos))
            .fold(f32::INFINITY, f32::min);
        let allies: Vec<Vec2> = world
            .fighters
            .iter()
            .filter(|f| f.side == own.side && f.stance != Stance::Down)
            .map(|f| f.pos)
            .collect();
        let (ally_spread, to_ally_centroid) = if allies.is_empty() {
            (f32::NAN, f32::NAN)
        } else {
            let centroid = allies.iter().copied().sum::<Vec2>() / allies.len() as f32;
            let spread =
                allies.iter().map(|p| p.distance(centroid)).sum::<f32>() / allies.len() as f32;
            (spread, own.pos.distance(centroid))
        };
        let field = world.aura_field(own.id);
        self.samples.push(Sample {
            tick: world.tick,
            pos: own.pos,
            facing: own.facing,
            stance: own.stance,
            nearest_enemy,
            ally_spread,
            to_ally_centroid,
            aura_latency: field.channels.latency,
            aura_correction: field.channels.correction,
            aura_sources: u32::try_from(field.sources.len()).unwrap_or(u32::MAX),
        });
    }

    /// Openings and wind-ups, as they begin.
    fn look(&mut self, view: &StepView<'_>, own: &Fighter) {
        let world = view.world;
        let reach =
            weapon::reach(&world.tuning, own.troop, AttackKind::Heavy) + world.tuning.body_radius;
        for (f, was_open) in world.fighters.iter().zip(&mut self.open) {
            if f.side == own.side {
                continue;
            }
            let open =
                unable_to_answer(f.stance, f.pinned_left > 0) && f.pos.distance(own.pos) <= reach;
            if open && !*was_open {
                self.openings.push(Opening {
                    tick: world.tick,
                    who: f.id,
                    stance: f.stance,
                });
            }
            *was_open = open;
        }
        for event in view.events {
            let Event::WindUpStarted { who, kind } = *event else {
                continue;
            };
            let Some(by) = fighter(world, who).filter(|f| f.side != own.side) else {
                continue;
            };
            let toward = by.pos - own.pos;
            let angle = maths::atan2(own.facing.perp_dot(toward), own.facing.dot(toward));
            self.warnings.push(Warning {
                tick: world.tick,
                by: who,
                kind,
                distance: toward.length(),
                off_facing: angle.abs(),
            });
        }
    }

    /// The scenario group `who` came in.
    pub fn group(&self, who: FighterId) -> Option<&str> {
        let at = usize::try_from(who.0).ok()?;
        let group = self.fighters.get(at)?.group?;
        self.groups.get(usize::from(group)).map(String::as_str)
    }

    /// Every blow that took health, with what overshot a fighter's last health left
    /// out. Blows on one fighter in one step that overshoot it together each lose the
    /// same share, so who is listed first makes no difference.
    pub fn damage(&self) -> Vec<Damage> {
        let mut left: Vec<f32> = self.fighters.iter().map(|f| f.max_health).collect();
        let mut taken: Vec<Damage> = Vec::new();
        for step in self.events.chunk_by(|a, b| a.tick == b.tick) {
            let blows: Vec<Damage> = step
                .iter()
                .filter_map(|&Timed { tick, event }| match event {
                    Event::Hurt {
                        who, by, amount, ..
                    } => Some(Damage {
                        tick,
                        by,
                        who,
                        amount,
                    }),
                    _ => None,
                })
                .collect();
            // One fighter's blows of a step come together.
            for on_one in blows.chunk_by(|a, b| a.who == b.who) {
                let at = on_one.first().and_then(|d| usize::try_from(d.who.0).ok());
                let Some(left) = at.and_then(|i| left.get_mut(i)) else {
                    continue;
                };
                let total: f32 = on_one.iter().map(|d| d.amount).sum();
                let share = if total > *left { *left / total } else { 1.0 };
                *left = (*left - total).max(0.0);
                taken.extend(on_one.iter().map(|&d| Damage {
                    amount: d.amount * share,
                    ..d
                }));
            }
        }
        taken
    }

    /// The first step a blow passed between `who` and an enemy, landed or not.
    /// `None` for one never in contact.
    pub fn first_contact(&self, who: FighterId) -> Option<u32> {
        self.events
            .iter()
            .find(|timed| match timed.event {
                Event::Hurt { who: a, by: b, .. }
                | Event::Fell { who: a, by: b, .. }
                | Event::Blocked { who: a, by: b, .. }
                | Event::GuardBroke { who: a, by: b }
                | Event::Dodged { who: a, by: b }
                | Event::Pinned { who: a, by: b }
                | Event::ShoveResisted { who: a, by: b } => a == who || b == who,
                Event::WindUpStarted { .. }
                | Event::Swung { .. }
                | Event::Staggered { .. }
                | Event::TooTired { .. }
                | Event::Feinted { .. }
                | Event::Shot { .. }
                | Event::Routed { .. }
                | Event::Escaped { .. }
                | Event::Rallied { .. } => false,
            })
            .map(|timed| timed.tick)
    }
}

fn fighter(world: &World, id: FighterId) -> Option<&Fighter> {
    usize::try_from(id.0)
        .ok()
        .and_then(|i| world.fighters.get(i))
}
