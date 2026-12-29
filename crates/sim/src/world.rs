//! The whole fight, advanced one fixed step at a time.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::Vec2;

use crate::bodies;
use crate::combat::{self, Event};
use crate::command::Command;
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::power::stat_mult;
use crate::scenario::Scenario;
use crate::tuning::Tuning;

pub const STEPS_PER_SECOND: u16 = 60;

pub struct World {
    pub tuning: Tuning,
    pub fighters: Vec<Fighter>,
    /// Steps taken so far.
    pub tick: u32,
    pub seed: u64,
}

impl World {
    /// Blue starts facing +x and Red -x.
    pub fn new(scenario: &Scenario, tuning: Tuning, seed: u64) -> World {
        let fighters = (0u32..)
            .zip(&scenario.spawns)
            .map(|(id, spawn)| {
                let mult = stat_mult(spawn.level);
                Fighter {
                    id: FighterId(id),
                    side: spawn.side,
                    level: spawn.level,
                    ai_skill: spawn.ai_skill,
                    pos: spawn.pos,
                    prev_pos: spawn.pos,
                    facing: match spawn.side {
                        Side::Blue => Vec2::X,
                        Side::Red => Vec2::NEG_X,
                    },
                    health: tuning.max_health * mult,
                    guard: tuning.max_guard * mult,
                    stamina: tuning.max_stamina,
                    stance: Stance::Ready,
                    since_guard_hit: u16::MAX,
                    since_stamina_use: u16::MAX,
                    guard_was_held: false,
                    remembered: None,
                    struck: Vec::new(),
                    slipped: Vec::new(),
                    recoil: 0,
                }
            })
            .collect();
        World {
            tuning,
            fighters,
            tick: 0,
            seed,
        }
    }

    /// Advances one step. A fighter with no command does nothing.
    pub fn step(&mut self, commands: &BTreeMap<FighterId, Command>) -> Vec<Event> {
        for f in &mut self.fighters {
            f.prev_pos = f.pos;
        }
        let mut events = Vec::new();
        combat::advance_stances(&mut self.fighters, commands, &self.tuning, &mut events);
        combat::apply_commands(&mut self.fighters, commands, &self.tuning, &mut events);
        bodies::move_fighters(&mut self.fighters, commands, &self.tuning);
        bodies::separate(&mut self.fighters, self.tuning.body_radius);
        combat::resolve_hits(&mut self.fighters, &self.tuning, &mut events);
        combat::regenerate(&mut self.fighters, &self.tuning);
        self.tick = self.tick.saturating_add(1);
        events
    }

    /// The side still standing once the other has no one. `None` while both
    /// stand, and when neither does.
    pub fn winner(&self) -> Option<Side> {
        match (self.stands(Side::Blue), self.stands(Side::Red)) {
            (true, false) => Some(Side::Blue),
            (false, true) => Some(Side::Red),
            (true, true) | (false, false) => None,
        }
    }

    /// True once either side, or both, has no one standing.
    pub fn is_over(&self) -> bool {
        !(self.stands(Side::Blue) && self.stands(Side::Red))
    }

    fn stands(&self, side: Side) -> bool {
        self.fighters
            .iter()
            .any(|f| f.side == side && f.stance != Stance::Down)
    }

    /// Equal for two fights in the same state on the same build.
    pub fn state_hash(&self) -> u64 {
        // Naming every field means a new one does not compile until it is hashed or
        // left out on purpose. Tuning and seed are what a fight is given, not its state.
        let World {
            tuning: _,
            fighters,
            tick,
            seed: _,
        } = self;
        let mut hasher = DefaultHasher::new();
        tick.hash(&mut hasher);
        for f in fighters {
            hash_fighter(f, &mut hasher);
        }
        hasher.finish()
    }
}

fn hash_fighter(fighter: &Fighter, hasher: &mut DefaultHasher) {
    // Naming every field means a new one does not compile until it is hashed.
    let Fighter {
        id,
        side,
        level,
        ai_skill,
        pos,
        prev_pos,
        facing,
        health,
        guard,
        stamina,
        stance,
        since_guard_hit,
        since_stamina_use,
        guard_was_held,
        remembered,
        struck,
        slipped,
        recoil,
    } = fighter;
    (id, side, level, remembered).hash(hasher);
    (struck, slipped, recoil).hash(hasher);
    (since_guard_hit, since_stamina_use, guard_was_held).hash(hasher);
    for number in [ai_skill, health, guard, stamina] {
        number.to_bits().hash(hasher);
    }
    for vector in [pos, prev_pos, facing] {
        hash_vector(*vector, hasher);
    }
    std::mem::discriminant(stance).hash(hasher);
    match *stance {
        Stance::Ready | Stance::Guarding | Stance::Down => {}
        Stance::WindUp { kind, elapsed } => (kind, elapsed).hash(hasher),
        Stance::Active { kind, left } => (kind, left).hash(hasher),
        Stance::Recovery { left } | Stance::Staggered { left } | Stance::Broken { left } => {
            left.hash(hasher);
        }
        Stance::Dodging { dir, left } => {
            hash_vector(dir, hasher);
            left.hash(hasher);
        }
    }
}

fn hash_vector(vector: Vec2, hasher: &mut DefaultHasher) {
    (vector.x.to_bits(), vector.y.to_bits()).hash(hasher);
}
