//! The opponent. It sends the same `Command` a player does, and knows others only as
//! they were its reaction time ago.

use glam::Vec2;

use crate::command::Command;
use crate::dice::Dice;
use crate::fighter::{AttackKind, Fighter, FighterId, Stance};
use crate::world::{STEPS_PER_SECOND, World};

/// Steps between one choice of intent and the next.
const THINK_EVERY: u16 = 6;
/// Steps a blocked blow goes on looking like an opening, once it has been noticed.
const COUNTER_WINDOW: u16 = 12;
/// Steps of seeing a guard before it counts as one that will not drop.
const GUARD_IS_HABIT: u16 = 30;
/// Below this share of stamina it backs off, until it has recovered to `RESTED`.
const EXHAUSTED: f32 = 0.25;
const RESTED: f32 = 0.5;
/// The chance, each time it thinks, of attacking an enemy it has no opening on. So it
/// mostly waits behind its guard for one, and a poor fighter waits less.
const RASH_AT_NO_SKILL: f32 = 0.10;
const RASH_AT_FULL_SKILL: f32 = 0.01;
/// From this skill up a fighter always has a soldier's two habits: raising its guard
/// before a blow comes, and taking the opening a wind-up or recovery gives.
const TRAINED: f32 = 0.5;
/// The share of the time it has each habit, at no skill. Between this and `TRAINED`
/// the share rises evenly, and is a half at an ordinary soldier's 0.2.
const HABIT_AT_NO_SKILL: f32 = 1.0 / 6.0;

/// What the AI is trying to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Intent {
    Approach,
    Circle,
    BackOff,
    Block,
    Dodge,
    Strike,
    Punish,
    Feint,
    /// Stays just out of reach. Nothing chooses it yet: M2's recruits will, against
    /// a champion.
    HangBack,
}

/// The attack the AI is throwing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Swing {
    Quick,
    /// Held past the tell.
    Heavy,
    /// Held past the tell, then cancelled.
    Feint,
}

/// One fighter's AI: what it is doing and what it remembers.
pub struct Mind {
    pub intent: Intent,
    pub target: Option<FighterId>,
    dice: Dice,
    has_thought: bool,
    /// Rises while the target is seen guarding and falls while it is not.
    guard_seen: u16,
    swing: Swing,
    resting: bool,
    /// Whether the target was last seen winding up, swinging or recovering.
    saw_attack: bool,
    /// Whether it was last seen recovering, so that a wind-up next is a new attack.
    saw_recovery: bool,
    /// Whether it takes the opening of the attack it last saw.
    takes_opening: bool,
    /// Whether it guards just now. Rolled again as each attack ends, so it holds for the
    /// next one. `None` for a trained fighter, which always does.
    expects_blow: Option<bool>,
    /// 1 or -1: which way round it circles.
    turn: f32,
    /// Which of every `THINK_EVERY` steps it rethinks on.
    think_phase: u32,
}

impl Mind {
    pub fn new(seed: u64, who: FighterId) -> Mind {
        // Spread the ids far apart, so neighbouring seeds do not share dice.
        let own = seed ^ (u64::from(who.0) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut dice = Dice::new(own);
        let turn = if dice.chance(0.5) { 1.0 } else { -1.0 };
        // Rolled, not taken from the id: a fixed step per id would make one id wait
        // longer than the other between seeing a thing and thinking about it.
        let roll = dice.range(0.0, f32::from(THINK_EVERY));
        let think_phase = (0..THINK_EVERY - 1)
            .find(|&phase| roll < f32::from(phase + 1))
            .unwrap_or(THINK_EVERY - 1);
        Mind {
            intent: Intent::Approach,
            target: None,
            dice,
            has_thought: false,
            guard_seen: 0,
            swing: Swing::Quick,
            resting: false,
            saw_attack: false,
            saw_recovery: false,
            takes_opening: true,
            expects_blow: None,
            turn,
            think_phase: u32::from(think_phase),
        }
    }
}

/// An enemy as the AI believes them to be now.
struct Enemy {
    id: FighterId,
    /// The stance it saw, which is its reaction time old.
    stance: Stance,
    /// Where they were seen, carried forward at the speed they were seen moving.
    pos: Vec2,
    facing: Vec2,
    distance: f32,
    /// Steps it expects them to be unable to act.
    busy: u16,
    /// Steps until a heavy it saw coming lands.
    heavy_in: Option<u16>,
}

/// What `me` does this step.
pub fn decide(world: &World, me: FighterId, mind: &mut Mind) -> Command {
    let Some(own) = usize::try_from(me.0)
        .ok()
        .and_then(|i| world.fighters.get(i))
    else {
        return Command::default();
    };
    if own.stance == Stance::Down {
        return Command::default();
    }
    let skill = own.ai_skill.clamp(0.0, 1.0);
    let Some(enemy) = nearest_enemy(world, own, reaction_steps(skill)) else {
        mind.target = None;
        return Command::default();
    };
    mind.target = Some(enemy.id);
    mind.guard_seen = if enemy.stance == Stance::Guarding {
        mind.guard_seen.saturating_add(1).min(2 * GUARD_IS_HABIT)
    } else {
        mind.guard_seen.saturating_sub(1)
    };

    if skill < TRAINED {
        weigh_habits(skill, enemy.stance, mind);
    }

    let spread = world.tick.wrapping_add(mind.think_phase);
    if !mind.has_thought || spread.is_multiple_of(u32::from(THINK_EVERY)) {
        mind.has_thought = true;
        mind.intent = think(world, own, &enemy, skill, mind);
    }
    act(world, own, &enemy, mind)
}

/// Decides, once for each attack it sees, whether an untrained fighter has each habit
/// this time. Once for each, not each time it thinks, or thinking again soon would
/// undo it. A trained fighter rolls nothing, so its dice fall as they always did.
fn weigh_habits(skill: f32, seen: Stance, mind: &mut Mind) {
    let share = HABIT_AT_NO_SKILL + (1.0 - HABIT_AT_NO_SKILL) * (skill / TRAINED);
    let attacking = matches!(
        seen,
        Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. }
    );
    // A press remembered through a recovery starts the next wind-up on the step the
    // recovery ends, with nothing to see between them.
    let chained = mind.saw_recovery && matches!(seen, Stance::WindUp { .. });
    let began = attacking && (!mind.saw_attack || chained);
    let ended = mind.saw_attack && (!attacking || chained);
    if began {
        mind.takes_opening = mind.dice.chance(share);
    }
    if mind.expects_blow.is_none() || ended {
        mind.expects_blow = Some(mind.dice.chance(share));
    }
    mind.saw_attack = attacking;
    mind.saw_recovery = matches!(seen, Stance::Recovery { .. });
}

/// 24 steps at no skill down to 15, a quarter of a second, at full skill.
fn reaction_steps(skill: f32) -> u16 {
    let wanted = 24.0 - 9.0 * skill;
    (15..24)
        .find(|&steps| f32::from(steps) + 0.5 > wanted)
        .unwrap_or(24)
}

fn nearest_enemy(world: &World, own: &Fighter, delay: u16) -> Option<Enemy> {
    let seconds = f32::from(delay) / f32::from(STEPS_PER_SECOND);
    world
        .fighters
        .iter()
        .filter(|f| f.side != own.side)
        .filter_map(|f| {
            let seen = world.seen(f.id, delay)?;
            if seen.stance == Stance::Down {
                return None;
            }
            let pos = seen.pos + seen.vel * seconds;
            Some(Enemy {
                id: f.id,
                stance: seen.stance,
                pos,
                facing: seen.facing,
                distance: own.pos.distance(pos),
                busy: busy_for(world, seen.stance).saturating_sub(delay),
                heavy_in: heavy_lands_in(world, seen.stance, delay),
            })
        })
        // The first of equals, so the lowest id.
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// Steps from the moment a stance was seen until its owner could act.
fn busy_for(world: &World, stance: Stance) -> u16 {
    let of = |kind| match kind {
        AttackKind::Quick => &world.tuning.quick,
        AttackKind::Heavy => &world.tuning.heavy,
    };
    match stance {
        Stance::Ready | Stance::Guarding | Stance::Down => 0,
        Stance::WindUp { kind, elapsed } => of(kind)
            .windup
            .saturating_sub(elapsed)
            .saturating_add(of(kind).active)
            .saturating_add(of(kind).recovery),
        Stance::Active { kind, left } => left.saturating_add(of(kind).recovery),
        Stance::Recovery { left }
        | Stance::Staggered { left }
        | Stance::Dodging { left, .. }
        | Stance::Broken { left } => left,
    }
}

fn heavy_lands_in(world: &World, stance: Stance, delay: u16) -> Option<u16> {
    let Stance::WindUp {
        kind: AttackKind::Heavy,
        elapsed,
    } = stance
    else {
        return None;
    };
    let heavy = &world.tuning.heavy;
    let now = elapsed.saturating_add(delay);
    (now < heavy.windup.saturating_add(heavy.active)).then(|| heavy.windup.saturating_sub(now))
}

/// Centre to centre distance from which each attack reaches, with a little to spare.
fn quick_range(world: &World) -> f32 {
    world.tuning.quick.reach + world.tuning.body_radius - 0.1
}

fn heavy_range(world: &World) -> f32 {
    world.tuning.heavy.reach + world.tuning.body_radius - 0.1
}

/// Inside this an enemy could hit.
fn danger_range(world: &World) -> f32 {
    world.tuning.heavy.reach + world.tuning.body_radius + 0.2
}

fn think(world: &World, own: &Fighter, enemy: &Enemy, skill: f32, mind: &mut Mind) -> Intent {
    let stamina = own.stamina / world.tuning.max_stamina;
    if stamina < EXHAUSTED {
        mind.resting = true;
    } else if stamina >= RESTED {
        mind.resting = false;
    }

    let choice = if mind.resting {
        Intent::BackOff
    } else if enemy.heavy_in.is_some()
        && enemy.distance <= danger_range(world) + 0.3
        && enemy.facing.dot(own.pos - enemy.pos) > 0.0
    {
        Intent::Dodge
    } else if enemy.busy > world.tuning.quick.windup {
        Intent::Punish
    } else if (reaction_steps(skill)..reaction_steps(skill) + COUNTER_WINDOW)
        .contains(&own.since_guard_hit)
        && !matches!(own.stance, Stance::Staggered { .. })
    {
        // A blow stopped on its guard. That is the enemy's doing, so it is answered
        // no sooner than anything else the enemy does.
        Intent::Strike
    } else if mind.guard_seen >= GUARD_IS_HABIT {
        Intent::Strike
    } else if enemy.distance > danger_range(world) + 1.0 {
        Intent::Approach
    } else if mind
        .dice
        .chance(RASH_AT_NO_SKILL + (RASH_AT_FULL_SKILL - RASH_AT_NO_SKILL) * skill)
    {
        Intent::Strike
    } else if enemy.distance <= danger_range(world) {
        Intent::Block
    } else {
        Intent::Approach
    };

    // A wrong choice: any of the ordinary ones.
    let choice = if mind.dice.chance(0.40 - 0.35 * skill) {
        let other = mind.dice.range(0.0, 5.0);
        if other < 1.0 {
            Intent::Approach
        } else if other < 2.0 {
            Intent::Circle
        } else if other < 3.0 {
            Intent::BackOff
        } else if other < 4.0 {
            Intent::Block
        } else {
            Intent::Strike
        }
    } else if choice == Intent::Strike && skill >= TRAINED && mind.dice.chance(0.08) {
        Intent::Feint
    } else {
        choice
    };
    // Lets the opening of an attack it fails to take go by.
    if mind.saw_attack && !mind.takes_opening && matches!(choice, Intent::Strike | Intent::Punish) {
        return Intent::Block;
    }
    choice
}

/// The command that carries out the intent.
fn act(world: &World, own: &Fighter, enemy: &Enemy, mind: &mut Mind) -> Command {
    let face = enemy.pos - own.pos;
    let toward = face.normalize_or_zero();
    let mut command = Command {
        face,
        ..Command::default()
    };
    let close_in = if enemy.distance > quick_range(world) {
        toward
    } else {
        Vec2::ZERO
    };
    // Its own attack is under way. Guard stays as it was, since a new press would cancel it.
    if let Stance::WindUp { kind, elapsed } = own.stance {
        command.mv = close_in;
        command.attack_held = match mind.swing {
            Swing::Quick => false,
            Swing::Heavy | Swing::Feint => true,
        };
        command.guard = own.guard_was_held;
        if mind.swing == Swing::Feint
            && kind == AttackKind::Heavy
            && elapsed > world.tuning.quick.windup
        {
            command.guard = !own.guard_was_held;
        }
        return command;
    }
    let free = matches!(own.stance, Stance::Ready | Stance::Guarding);
    match mind.intent {
        Intent::Approach => command.mv = toward,
        Intent::Circle => {
            let drift = (enemy.distance - danger_range(world)).clamp(-1.0, 1.0);
            command.mv = toward.perp() * mind.turn + toward * drift;
        }
        Intent::BackOff => {
            if enemy.distance < danger_range(world) + 1.5 {
                command.mv = -toward;
            }
            command.guard = enemy.distance <= danger_range(world) && enemy.busy == 0;
        }
        Intent::Block => {
            // Without the habit it closes in and waits there with its guard down.
            command.guard = mind.expects_blow != Some(false);
            command.mv = close_in;
        }
        Intent::Dodge => {
            command.mv = -toward;
            let in_time = enemy
                .heavy_in
                .is_some_and(|steps| steps < world.tuning.dodge_safe_steps);
            command.dodge_pressed = free && in_time;
        }
        Intent::HangBack => {
            if enemy.distance < danger_range(world) + 1.5 {
                command.mv = -toward;
            }
        }
        Intent::Strike | Intent::Punish | Intent::Feint => {
            let feint = mind.intent == Intent::Feint;
            let heavy =
                feint || (mind.intent == Intent::Strike && mind.guard_seen >= GUARD_IS_HABIT);
            let (range, cost) = if heavy {
                (heavy_range(world), world.tuning.heavy.stamina)
            } else {
                (quick_range(world), world.tuning.quick.stamina)
            };
            if enemy.distance > range {
                command.mv = toward;
            } else if free && own.stamina >= cost {
                mind.swing = match (feint, heavy) {
                    (true, _) => Swing::Feint,
                    (false, true) => Swing::Heavy,
                    (false, false) => Swing::Quick,
                };
                command.attack_pressed = true;
                command.attack_held = heavy;
                command.guard = own.guard_was_held;
            }
        }
    }
    command
}
