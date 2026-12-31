//! The whole fight, advanced one fixed step at a time.

use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};

use glam::Vec2;

use crate::bodies;
use crate::combat::{self, Event};
use crate::command::Command;
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::scenario::{Objective, Scenario};
use crate::skills;
use crate::stats::{self, class_base};
use crate::troops::{Order, TroopKind};
use crate::tuning::Tuning;

pub const STEPS_PER_SECOND: u16 = 60;

/// Steps of each fighter's past that are kept: enough for the slowest reaction.
const HISTORY: usize = 25;

/// What can be seen of a fighter from outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub pos: Vec2,
    /// Metres per second over the step that ended here.
    pub vel: Vec2,
    pub facing: Vec2,
    pub stance: Stance,
    pub stamina: f32,
    pub health: f32,
    pub pinned: bool,
    /// Neither pinned nor resting from a pin.
    pub pinnable: bool,
}

pub struct World {
    /// Newest first: each entry is every fighter, in order, after one step.
    history: VecDeque<Vec<Seen>>,
    pub tuning: Tuning,
    /// The tuning the fighters' derived sheets were computed under. A
    /// slider moved mid-fight recomputes them, as live tuning always did.
    stats_tuning: Tuning,
    pub fighters: Vec<Fighter>,
    /// Arrows in the air, in the order they were loosed.
    pub projectiles: Vec<crate::arrows::Projectile>,
    /// Spent arrows on the ground, walk-over pickups for bow fighters.
    pub field_arrows: Vec<Vec2>,
    /// Every friendly projectile hit, shooter then victim, for the report.
    pub friendly_hits: Vec<(FighterId, FighterId)>,
    /// Orders by side, then troop type. `None` is the type's default behavior.
    orders: [[Option<Order>; 3]; 2],
    /// Whether each side's type may fire with a friend at risk. Default: hold fire.
    fire_anyway: [[bool; 3]; 2],
    /// Arrows loosed so far; part of each arrow's dice seed.
    pub(crate) shots: u64,
    pub line_fight: bool,
    pub objective: Objective,
    pub hold_ticks: [u32; 2],
    pub objective_winner: Option<Side>,
    pub rout_winner: Option<Side>,
    pub(crate) commands_snapshot: Vec<Command>,
    /// Steps taken so far.
    pub tick: u32,
    pub seed: u64,
    /// Room for what a step works out on the way. Nothing in them outlives it.
    moving: bodies::Buffers,
    striking: combat::Buffers,
}

impl World {
    /// Blue starts facing +x and Red -x.
    pub fn new(scenario: &Scenario, tuning: Tuning, seed: u64) -> World {
        let fighters = (0u32..)
            .zip(&scenario.spawns)
            .map(|(id, spawn)| {
                let abilities = spawn.abilities.unwrap_or_else(|| class_base(spawn.troop));
                let stats = stats::derive(
                    spawn.troop,
                    spawn.level,
                    spawn.ai_skill,
                    &spawn.skills,
                    abilities,
                    &spawn.modifiers,
                    &tuning,
                );
                Fighter {
                    id: FighterId(id),
                    side: spawn.side,
                    level: spawn.level,
                    ai_skill: spawn.ai_skill,
                    stands: spawn.stands,
                    pos: spawn.pos,
                    prev_pos: spawn.pos,
                    facing: match spawn.side {
                        Side::Blue => Vec2::X,
                        Side::Red => Vec2::NEG_X,
                    },
                    troop: spawn.troop,
                    home: spawn.pos,
                    arrows_left: spawn.arrows.unwrap_or_else(|| {
                        if spawn.skills.is_empty() {
                            tuning.bow(spawn.troop).map_or(0, |b| b.arrows)
                        } else {
                            skills::profile(&spawn.skills, spawn.level).arrows
                        }
                    }),
                    shot_left: 0,
                    arrows_replenished: 0,
                    health: stats.max_health,
                    guard: stats.max_guard,
                    stamina: stats.max_stamina,
                    stance: Stance::Ready,
                    since_guard_hit: u16::MAX,
                    since_stamina_use: u16::MAX,
                    guard_was_held: false,
                    guard_age: 0,
                    guard_cooldown_left: 0,
                    remembered: None,
                    struck: Vec::new(),
                    slipped: Vec::new(),
                    recoil: 0,
                    pinned_left: 0,
                    knock: Vec2::ZERO,
                    knock_left: 0,
                    pin_immune_left: 0,
                    slowed_left: 0,
                    target: None,
                    skills: spawn.skills.clone(),
                    abilities,
                    modifiers: spawn.modifiers.clone(),
                    stats,
                    swing_primary: None,
                    nerve: stats.nerve,
                    routed: false,
                    engaged: false,
                    opportunity_left: 0,
                    move_speed: 0.0,
                    breath_broke: false,
                }
            })
            .collect();
        let mut orders = [[None; 3]; 2];
        let mut fire_anyway = [[false; 3]; 2];
        for spawn in &scenario.spawns {
            if spawn.order.is_some() {
                orders[side_index(spawn.side)][spawn.troop.index()] = spawn.order;
            }
            if spawn.fire_anyway {
                fire_anyway[side_index(spawn.side)][spawn.troop.index()] = true;
            }
        }
        let mut world = World {
            history: VecDeque::with_capacity(HISTORY),
            stats_tuning: tuning.clone(),
            tuning,
            fighters,
            projectiles: Vec::new(),
            field_arrows: Vec::new(),
            friendly_hits: Vec::new(),
            orders,
            fire_anyway,
            shots: 0,
            line_fight: scenario.line_fight,
            objective: scenario.objective,
            hold_ticks: [0; 2],
            objective_winner: None,
            rout_winner: None,
            commands_snapshot: Vec::new(),
            tick: 0,
            seed,
            moving: bodies::Buffers::default(),
            striking: combat::Buffers::default(),
        };
        world.remember(&[]);
        world
    }

    /// Takes `who` out before the first step, as though never there, but keeps its
    /// place in the list, so that everyone else keeps their id and so their dice.
    pub(crate) fn withdraw(&mut self, who: FighterId) {
        let at = usize::try_from(who.0).ok();
        if let Some(f) = at.and_then(|i| self.fighters.get_mut(i)) {
            f.stance = Stance::Down;
            f.health = 0.0;
            // No one may see it as it was before.
            self.history.clear();
            self.remember(&[]);
        }
    }

    /// `who` as they were `steps_ago` steps ago, 0 being now. The oldest kept if
    /// that is further back than the fight or the memory goes.
    pub fn seen(&self, who: FighterId, steps_ago: u16) -> Option<&Seen> {
        let back = usize::from(steps_ago).min(self.history.len().saturating_sub(1));
        let index = usize::try_from(who.0).ok()?;
        self.history.get(back)?.get(index)
    }

    /// `knocked` are those a knock carried on this step, in list order.
    fn remember(&mut self, knocked: &[FighterId]) {
        // The oldest list is filled again, so a long fight allocates nothing.
        let mut now = if self.history.len() >= HISTORY {
            self.history.pop_back().unwrap_or_default()
        } else {
            Vec::new()
        };
        now.clear();
        now.extend(self.fighters.iter().map(|f| Seen {
            pos: f.pos,
            // The pinned go nowhere of their own, and a knock soon stops: leading
            // either would put them metres from where they will be.
            // A knock can outlast its pin, and its last part leaves none still to come.
            vel: if f.pinned_left > 0 || knocked.binary_search(&f.id).is_ok() {
                Vec2::ZERO
            } else {
                (f.pos - f.prev_pos) * f32::from(STEPS_PER_SECOND)
            },
            facing: f.facing,
            stance: f.stance,
            stamina: f.stamina,
            health: f.health,
            pinned: f.pinned_left > 0,
            pinnable: f.pinned_left == 0 && f.pin_immune_left == 0,
        }));
        self.history.push_front(now);
    }

    /// Advances one step. `commands` holds each fighter's at its id (see
    /// `command::orders`); a fighter past its end does nothing. What happens is
    /// added to `events`, which is not emptied first.
    /// The order in force for one side's type, if any.
    pub fn order(&self, side: Side, kind: TroopKind) -> Option<Order> {
        self.orders[side_index(side)][kind.index()]
    }

    pub fn set_order(&mut self, side: Side, kind: TroopKind, order: Order) {
        self.orders[side_index(side)][kind.index()] = Some(order);
    }

    pub fn fire_anyway(&self, side: Side, kind: TroopKind) -> bool {
        self.fire_anyway[side_index(side)][kind.index()]
    }

    pub fn set_fire_anyway(&mut self, side: Side, kind: TroopKind, anyway: bool) {
        self.fire_anyway[side_index(side)][kind.index()] = anyway;
    }

    pub fn step(&mut self, commands: &[Command], events: &mut Vec<Event>) {
        self.refresh_stats();
        self.commands_snapshot.clear();
        self.commands_snapshot.extend_from_slice(commands);
        // Orders ride on commands, so a player and the AI give them the same way.
        for f in &self.fighters {
            let command = crate::command::of(commands, f.id);
            if let Some((kind, order)) = command.order {
                self.orders[side_index(f.side)][kind.index()] = Some(order);
            }
            if let Some((kind, anyway)) = command.fire_anyway {
                self.fire_anyway[side_index(f.side)][kind.index()] = anyway;
            }
        }
        for f in &mut self.fighters {
            f.prev_pos = f.pos;
        }
        combat::advance_stances(&mut self.fighters, commands, &self.tuning, events);
        combat::apply_commands(&mut self.fighters, commands, &self.tuning, events);
        let knocked = &mut self.moving.knocked;
        bodies::move_fighters(&mut self.fighters, commands, &self.tuning, knocked);
        bodies::separate(
            &mut self.fighters,
            self.tuning.body_radius,
            &mut self.moving,
        );
        // Before the blows, so that a new pin holds for its full count of steps.
        combat::advance_pins(&mut self.fighters, &self.tuning);
        combat::resolve_hits(&mut self.fighters, &self.tuning, events, &mut self.striking);
        crate::arrows::loose_and_fly(self, events);
        crate::line::update(self, events);
        combat::regenerate(&mut self.fighters, &self.tuning, events);
        self.tick = self.tick.saturating_add(1);
        // Lent out, as `remember` needs the whole world, and put back.
        let knocked = std::mem::take(&mut self.moving.knocked);
        self.remember(&knocked);
        self.moving.knocked = knocked;
    }

    /// Recomputes every derived sheet if the tuning in force has moved
    /// since they were derived. Current health, guard and stamina are
    /// kept, capped at the new maxima: a slider neither heals nor wounds.
    pub fn refresh_stats(&mut self) {
        if self.tuning == self.stats_tuning {
            return;
        }
        self.stats_tuning = self.tuning.clone();
        for f in &mut self.fighters {
            f.stats = stats::derive(
                f.troop,
                f.level,
                f.ai_skill,
                &f.skills,
                f.abilities,
                &f.modifiers,
                &self.tuning,
            );
            f.health = f.health.min(f.stats.max_health);
            f.guard = f.guard.min(f.stats.max_guard);
            f.stamina = f.stamina.min(f.stats.max_stamina);
        }
    }

    /// The side still standing once the other has no one. `None` while both
    /// stand, and when neither does.
    pub fn winner(&self) -> Option<Side> {
        if let Some(w) = self.objective_winner.or(self.rout_winner) {
            return Some(w);
        }
        match (self.stands(Side::Blue), self.stands(Side::Red)) {
            (true, false) => Some(Side::Blue),
            (false, true) => Some(Side::Red),
            (true, true) | (false, false) => None,
        }
    }

    /// True once either side, or both, has no one standing.
    pub fn is_over(&self) -> bool {
        self.winner().is_some() || !(self.stands(Side::Blue) && self.stands(Side::Red))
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
            // What the past looked like follows from the states hashed before.
            history: _,
            tuning: _,
            stats_tuning: _,
            fighters,
            projectiles,
            field_arrows,
            friendly_hits,
            orders,
            fire_anyway,
            shots,
            tick,
            seed: _,
            moving: _,
            striking: _,
            line_fight,
            objective: _,
            hold_ticks,
            objective_winner,
            rout_winner,
            commands_snapshot: _,
        } = self;
        let mut hasher = DefaultHasher::new();
        tick.hash(&mut hasher);
        for f in fighters {
            hash_fighter(f, &mut hasher);
        }
        // Only when there is something to hash, so a fight with no arrows, orders
        // or friendly hits hashes as it did before M4.
        if !field_arrows.is_empty() {
            for at in field_arrows {
                hash_vector(*at, &mut hasher);
            }
        }
        if !projectiles.is_empty() || !friendly_hits.is_empty() || *shots > 0 {
            shots.hash(&mut hasher);
            friendly_hits.hash(&mut hasher);
            for p in projectiles {
                (p.by, p.side, p.arcing, p.left).hash(&mut hasher);
                hash_vector(p.pos, &mut hasher);
                hash_vector(p.vel, &mut hasher);
                hash_vector(p.landing, &mut hasher);
                p.height.to_bits().hash(&mut hasher);
            }
        }
        if orders.iter().flatten().any(Option::is_some)
            || fire_anyway.iter().flatten().any(|&anyway| anyway)
        {
            orders.hash(&mut hasher);
            fire_anyway.hash(&mut hasher);
        }
        if *line_fight {
            (hold_ticks, objective_winner, rout_winner).hash(&mut hasher);
        }
        hasher.finish()
    }
}

fn hash_fighter(fighter: &Fighter, hasher: &mut DefaultHasher) {
    // Naming every field means a new one does not compile until it is hashed.
    let Fighter {
        id,
        side,
        troop,
        home: _,
        arrows_left,
        arrows_replenished,
        shot_left,
        level,
        ai_skill,
        // Like the tuning, what a fighter is given, and nothing changes it.
        stands: _,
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
        guard_age,
        guard_cooldown_left,
        remembered,
        struck,
        slipped,
        recoil,
        pinned_left,
        knock,
        knock_left,
        pin_immune_left,
        slowed_left,
        target,
        skills,
        abilities,
        modifiers,
        stats: _,
        swing_primary,
        nerve,
        routed,
        engaged,
        opportunity_left,
        // Follows from the last command and stance, as the commands
        // snapshot does; its effect (no recovery) is in the pools.
        move_speed: _,
        // Set and cleared within one step; always false between steps.
        breath_broke: _,
    } = fighter;
    // Only when there is one, so that a fight without stickiness hashes as it did.
    if let Some(target) = target {
        target.hash(hasher);
    }
    (id, side, level, remembered).hash(hasher);
    if *troop != TroopKind::Warrior || *arrows_left > 0 || *shot_left > 0 {
        (troop, arrows_left, shot_left, arrows_replenished).hash(hasher);
    }
    (struck, slipped, recoil).hash(hasher);
    (pinned_left, pin_immune_left, knock_left).hash(hasher);
    // Only while slowed, so fights without the arrow slow hash as they did.
    if *slowed_left > 0 {
        slowed_left.hash(hasher);
    }
    if !skills.is_empty() {
        skills.hash(hasher);
    }
    // Only off the class base, so a default fight hashes as it did before
    // stats existed. The derived sheet follows from these and the tuning.
    if *abilities != class_base(*troop) || !modifiers.is_empty() {
        abilities.hash(hasher);
        for m in modifiers {
            m.field.hash(hasher);
            m.add.to_bits().hash(hasher);
            m.mult.to_bits().hash(hasher);
        }
    }
    // Splash bookkeeping matters only where splash is not the old
    // full-damage-to-everyone-in-the-arc.
    if swing_primary.is_some()
        && (fighter.stats.heavy_splash_share < 1.0 || fighter.stats.quick_splash_share < 1.0)
    {
        swing_primary.hash(hasher);
    }
    if *routed || *engaged || *nerve < 99.9 {
        (nerve.to_bits(), routed, engaged, opportunity_left).hash(hasher);
    }
    hash_vector(*knock, hasher);
    (since_guard_hit, since_stamina_use, guard_was_held).hash(hasher);
    if *troop == TroopKind::Shield && (*guard_age > 0 || *guard_cooldown_left > 0) {
        (guard_age, guard_cooldown_left).hash(hasher);
    }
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
        Stance::Drawing {
            left,
            arcing,
            aim,
            drawn,
            held,
        } => {
            (left, arcing, drawn, held).hash(hasher);
            hash_vector(aim, hasher);
        }
    }
}

fn side_index(side: Side) -> usize {
    match side {
        Side::Blue => 0,
        Side::Red => 1,
    }
}

fn hash_vector(vector: Vec2, hasher: &mut DefaultHasher) {
    (vector.x.to_bits(), vector.y.to_bits()).hash(hasher);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An enemy knows others only as remembered, so the memory must lose the
    /// withdrawn fighter as well.
    #[test]
    fn the_withdrawn_are_never_seen_standing() {
        let duel = crate::scenario::by_name("duel").expect("built in");
        let mut world = World::new(&duel, Tuning::default(), 1);
        world.withdraw(FighterId(0));
        for ago in [0, 1, 24] {
            let seen = world.seen(FighterId(0), ago).map(|s| s.stance);
            assert_eq!(seen, Some(Stance::Down), "{ago} steps ago");
        }
    }
}
