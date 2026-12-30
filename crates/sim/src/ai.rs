//! The opponent. It sends the same `Command` a player does, and knows others only as
//! they were its reaction time ago.

use std::f32::consts::PI;

use glam::Vec2;

use crate::combat;
use crate::command::Command;
use crate::dice::Dice;
use crate::fighter::{AttackKind, Fighter, FighterId, Stance};
use crate::maths;
use crate::power::points;
use crate::troops::{Order, TroopKind, troop};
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
/// A target worth this many times a fighter is feared: the fighter waits out of its
/// reach for an opening.
const FEARED: f32 = 4.0;
/// Allies this close to a feared target give a fighter the nerve to go in, once there
/// are `ENOUGH_ALLIES` of them.
const CROWD: f32 = 3.0;
const ENOUGH_ALLIES: u32 = 3;
/// At most this many go at a feared target at once, and the rest hang back. A stopgap
/// until a group-tactics design replaces it.
const PLACES: u8 = 2;
/// Fighters this close to the target are sharing it: allies are stepped round, and
/// other enemies are kept clear of.
const SHARED: f32 = 8.0;
/// How hard the wish for the target's back pulls, against an ally's push of up to 1.
const BEHIND: f32 = 0.5;
/// The most that keeping the other enemies on one side adds to a walk. Below the 1 of a
/// step toward or from the target, so that it bends such a step and never undoes it.
const CLEAR: f32 = 0.5;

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
    /// Stays just out of reach of a much stronger enemy, waiting for an opening.
    HangBack,
    /// Pins an enemy an ally can then strike from the side or back.
    Shove,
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
    /// The step of the blow on its guard that it means to answer. Later blows do not
    /// move it until its chance has passed, or a second attacker would forever
    /// restart the wait.
    blocked_at: Option<u32>,
    /// The feared target it holds one of the `PLACES` against.
    pub(crate) engaging: Option<FighterId>,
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
            blocked_at: None,
            engaging: None,
            turn,
            think_phase: u32::from(think_phase),
        }
    }
}

/// An enemy as the AI believes them to be now.
#[derive(Clone, Copy)]
struct Enemy {
    id: FighterId,
    /// The stance it saw, which is its reaction time old.
    stance: Stance,
    /// Where they were seen, carried forward at the speed they were seen moving.
    pos: Vec2,
    facing: Vec2,
    stamina: f32,
    pinned: bool,
    pinnable: bool,
    level: u8,
    distance: f32,
    /// Steps it expects them to be unable to act.
    busy: u16,
    /// Steps until a heavy it saw coming lands.
    heavy_in: Option<u16>,
}

/// Everyone else near a fighter and its target, as far as it knows.
struct Around {
    /// Those within `CROWD` of the enemy.
    allies: u32,
    /// Which way to step round the enemy, from -1 to 1, counter-clockwise being
    /// positive: away from the allies within `SHARED` of it and toward its back. 0
    /// with none.
    step: f32,
    /// What keeping the other enemies on one side asks of a walk, before `CLEAR` bounds
    /// it: round the target away from them, and apart from each. Zero with no other enemy near.
    clear: Vec2,
    /// Whether another enemy could hit it where a guard toward the target does not reach.
    flanked: bool,
    /// Whether an ally can reach the target's side or back, past what its guard covers.
    ally_flanks: bool,
}

/// What `me` does this step. `places` counts, for each fighter, those holding a place
/// against it, and is kept up to date.
pub fn decide(world: &World, me: FighterId, mind: &mut Mind, places: &mut [u8]) -> Command {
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
    let delay = reaction_steps(skill);
    let Some(enemy) = choose_target(world, own, delay, places, mind.engaging) else {
        mind.target = None;
        return Command::default();
    };
    mind.target = Some(enemy.id);
    if own.stands {
        mind.intent = Intent::Block;
        return Command {
            face: enemy.pos - own.pos,
            guard: true,
            ..Command::default()
        };
    }
    // Orders and type defaults come before the duel brain: an order changes
    // where they go, never what type they are. The circling step is worked
    // out first, so an advance arrives spread round its enemy like an
    // approach does, instead of in a straight radial line.
    let around = around(world, own, &enemy, reaction_steps(skill), mind.turn);
    if let Some(command) = ordered(world, own, &enemy, &around) {
        mind.intent = Intent::Approach;
        release_place(own, mind, places);
        return command;
    }
    if let Some(command) = archer_act(world, own, &enemy, mind) {
        mind.intent = Intent::Strike;
        release_place(own, mind, places);
        return command;
    }
    note_block(world.tick, own, reaction_steps(skill), mind);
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
        mind.intent = think(world, own, &enemy, &around, skill, mind);
    }
    take_place(own, &enemy, mind, places);
    act(world, own, &enemy, &around, mind)
}

/// Gives up a place against a feared enemy when an order or the bow takes
/// this soldier out of that fight, so the place is not blocked from afar.
/// A swing under way keeps it, as in `take_place`.
fn release_place(own: &Fighter, mind: &mut Mind, places: &mut [u8]) {
    let swinging = own.remembered.is_some()
        || matches!(
            own.stance,
            Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. }
        );
    if swinging {
        return;
    }
    if let Some(held) = mind.engaging.take()
        && let Some(n) = usize::try_from(held.0).ok().and_then(|i| places.get_mut(i))
    {
        *n = n.saturating_sub(1);
    }
}

/// Gives up a place no longer used, and takes one before going at a feared enemy.
/// First come, first served: whoever thinks first, then the order of the fighters.
/// With none free it hangs back.
fn take_place(own: &Fighter, enemy: &Enemy, mind: &mut Mind, places: &mut [u8]) {
    // A swing under way, or a press that will become one, keeps the place.
    let swinging = own.remembered.is_some()
        || matches!(
            own.stance,
            Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. }
        );
    let holds_off = matches!(
        mind.intent,
        Intent::HangBack | Intent::BackOff | Intent::Dodge
    );
    let wanted = (feared(own, enemy) && !holds_off).then_some(enemy.id);
    let count = |places: &mut [u8], who: FighterId, change: i8| {
        if let Some(n) = usize::try_from(who.0).ok().and_then(|i| places.get_mut(i)) {
            *n = n.saturating_add_signed(change);
        }
    };
    if let Some(held) = mind.engaging
        && wanted != Some(held)
        && !swinging
    {
        count(places, held, -1);
        mind.engaging = None;
    }
    let Some(target) = wanted else {
        return;
    };
    if mind.engaging == Some(target) {
        return;
    }
    let taken = usize::try_from(target.0)
        .ok()
        .and_then(|i| places.get(i))
        .copied()
        .unwrap_or(0);
    if mind.engaging.is_none() && taken < PLACES {
        count(places, target, 1);
        mind.engaging = Some(target);
    } else {
        mind.intent = Intent::HangBack;
    }
}

/// Takes up the latest blow on the guard, unless an earlier one is still to be answered.
fn note_block(tick: u32, own: &Fighter, reaction: u16, mind: &mut Mind) {
    if own.since_guard_hit == u16::MAX {
        return;
    }
    let chance = u32::from(reaction + COUNTER_WINDOW);
    if mind
        .blocked_at
        .is_none_or(|at| tick.saturating_sub(at) >= chance)
    {
        mind.blocked_at = Some(tick.saturating_sub(u32::from(own.since_guard_hit)));
    }
}

/// One pass over everyone, with no search of its own for each ally.
fn around(world: &World, own: &Fighter, enemy: &Enemy, delay: u16, turn: f32) -> Around {
    let mine = own.pos - enemy.pos;
    // How far round from `from` it stands, pushing on that way: hardest when level
    // with it, and not at all from the far side.
    let away_from = |from: Vec2| {
        // On the very spot there is no side to step to.
        if from == Vec2::ZERO || mine == Vec2::ZERO {
            return 0.0;
        }
        let angle = from.angle_to(mine);
        let way = if angle.abs() > 1e-3 {
            angle.signum()
        } else {
            turn
        };
        way * (1.0 - angle.abs() / PI)
    };
    let mut allies = 0;
    let mut step = 0.0;
    let mut shared = false;
    let toward = (enemy.pos - own.pos).normalize_or_zero();
    let guarded = maths::cos(world.tuning.guard_arc_deg.to_radians() / 2.0);
    let mut round_foes = 0.0;
    let mut apart_from_foes = Vec2::ZERO;
    let mut flanked = false;
    let mut ally_flanks = false;
    let strike = quick_range(world);
    for f in &world.fighters {
        if f.id == own.id || f.id == enemy.id {
            continue;
        }
        let Some(seen) = world.seen(f.id, delay) else {
            continue;
        };
        if seen.stance == Stance::Down {
            continue;
        }
        if f.side != own.side {
            let distance = seen.pos.distance(own.pos);
            if distance <= SHARED {
                round_foes += away_from(seen.pos - enemy.pos);
                let away = (own.pos - seen.pos).normalize_or_zero();
                apart_from_foes += away * (1.0 - distance / SHARED);
                flanked |= distance <= danger_range(world) && toward.dot(-away) < guarded;
            }
            continue;
        }
        let apart = seen.pos.distance_squared(enemy.pos);
        if apart > SHARED * SHARED {
            continue;
        }
        shared = true;
        allies += u32::from(apart <= CROWD * CROWD);
        ally_flanks |= apart <= strike * strike && !guards(world, enemy, seen.pos);
        step += away_from(seen.pos - enemy.pos);
    }
    if shared {
        step += BEHIND * away_from(enemy.facing);
    }
    Around {
        allies,
        step: step.clamp(-1.0, 1.0),
        clear: -toward.perp() * round_foes.clamp(-1.0, 1.0) + apart_from_foes,
        flanked,
        ally_flanks,
    }
}

/// Whether the enemy's guard would cover a blow from `from`.
fn guards(world: &World, enemy: &Enemy, from: Vec2) -> bool {
    combat::within_arc(enemy.pos, enemy.facing, from, world.tuning.guard_arc_deg)
}

/// Whether to pin the enemy for an ally. Only the one its guard is toward does, since
/// the others have a clean blow already.
fn shove_is_worth_it(world: &World, own: &Fighter, enemy: &Enemy, around: &Around) -> bool {
    world.tuning.pin_steps > 0
        && enemy.pinnable
        && around.ally_flanks
        && guards(world, enemy, own.pos)
        && enemy.distance <= danger_range(world)
        && own.stamina >= world.tuning.shove.stamina
}

/// Whether the enemy is so much stronger that `own` keeps clear of it.
fn feared(own: &Fighter, enemy: &Enemy) -> bool {
    points(enemy.level) >= FEARED * points(own.level)
}

/// Whether even a feared enemy can be gone at.
fn opening(world: &World, own: &Fighter, enemy: &Enemy, around: &Around, mind: &Mind) -> bool {
    matches!(enemy.stance, Stance::Broken { .. })
        // One who is letting this attack's opening go by stays back.
        || (matches!(enemy.stance, Stance::Recovery { .. }) && mind.takes_opening)
        || enemy.stamina < EXHAUSTED * world.tuning.max_stamina
        || enemy.facing.dot(own.pos - enemy.pos) < 0.0
        || around.allies >= ENOUGH_ALLIES
        || enemy.pinned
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
pub(crate) fn reaction_steps(skill: f32) -> u16 {
    let wanted = 24.0 - 9.0 * skill;
    (15..24)
        .find(|&steps| f32::from(steps) + 0.5 > wanted)
        .unwrap_or(24)
}

/// The enemy `own` goes for: every choice of one goes through here. With no
/// `target_stickiness` it is the nearest. Otherwise it keeps the one it has until
/// another is nearer by more than that, and passes over a feared one whose places are
/// all taken while there is another.
fn choose_target(
    world: &World,
    own: &Fighter,
    delay: u16,
    places: &[u8],
    engaging: Option<FighterId>,
) -> Option<Enemy> {
    let margin = world.tuning.target_stickiness;
    let taken = |who: FighterId| {
        let at = usize::try_from(who.0).ok();
        at.and_then(|i| places.get(i)).copied().unwrap_or(0)
    };
    // Each with whether it is full: a feared one with no place left for `own`.
    let mut nearest: Option<(bool, Enemy)> = None;
    let mut kept: Option<(bool, Enemy)> = None;
    for f in world.fighters.iter().filter(|f| f.side != own.side) {
        let Some(enemy) = seen_enemy(world, own, f, delay) else {
            continue;
        };
        // The cheap tests first: almost no one is taken, and `feared` is not free.
        let full = margin > 0.0
            && taken(enemy.id) >= PLACES
            && engaging != Some(enemy.id)
            && feared(own, &enemy);
        if own.target == Some(enemy.id) {
            kept = Some((full, enemy));
        }
        // The first of equals, so the lowest id.
        if nearest.is_none_or(|(was_full, was)| {
            full.cmp(&was_full)
                .then(enemy.distance.total_cmp(&was.distance))
                .is_lt()
        }) {
            nearest = Some((full, enemy));
        }
    }
    let (full, nearest) = nearest?;
    match kept {
        Some((kept_full, kept))
            if margin > 0.0 && kept_full == full && kept.distance <= nearest.distance + margin =>
        {
            Some(kept)
        }
        _ => Some(nearest),
    }
}

/// `f` as `own` believes it to be now, unless it was seen down.
fn seen_enemy(world: &World, own: &Fighter, f: &Fighter, delay: u16) -> Option<Enemy> {
    let seconds = f32::from(delay) / f32::from(STEPS_PER_SECOND);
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
        stamina: seen.stamina,
        pinned: seen.pinned,
        pinnable: seen.pinnable,
        level: f.level,
        distance: own.pos.distance(pos),
        busy: busy_for(world, seen.stance).saturating_sub(delay),
        heavy_in: heavy_lands_in(world, seen.stance, delay),
    })
}

/// Steps from the moment a stance was seen until its owner could act.
fn busy_for(world: &World, stance: Stance) -> u16 {
    let of = |kind| match kind {
        AttackKind::Quick => &world.tuning.quick,
        AttackKind::Heavy => &world.tuning.heavy,
        AttackKind::Shove | AttackKind::Arrow => &world.tuning.shove,
    };
    match stance {
        Stance::Ready | Stance::Guarding | Stance::Down | Stance::Drawing { .. } => 0,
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

fn shove_range(world: &World) -> f32 {
    world.tuning.shove.reach + world.tuning.body_radius - 0.1
}

/// Inside this an enemy could hit.
fn danger_range(world: &World) -> f32 {
    world.tuning.heavy.reach + world.tuning.body_radius + 0.2
}

fn think(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    around: &Around,
    skill: f32,
    mind: &mut Mind,
) -> Intent {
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
    } else if feared(own, enemy) && !opening(world, own, enemy, around, mind) {
        // Fear is not a choice to get wrong.
        return Intent::HangBack;
    } else if enemy.busy > world.tuning.quick.windup {
        Intent::Punish
    } else if shove_is_worth_it(world, own, enemy, around) {
        Intent::Shove
    } else if feared(own, enemy) {
        Intent::Strike
    } else if mind.blocked_at.is_some_and(|at| {
        let reaction = u32::from(reaction_steps(skill));
        (reaction..reaction + u32::from(COUNTER_WINDOW)).contains(&world.tick.saturating_sub(at))
    }) && !matches!(own.stance, Stance::Staggered { .. })
    {
        // A blow stopped on its guard. That is the enemy's doing, so it is answered
        // no sooner than anything else the enemy does.
        Intent::Strike
    } else if mind.guard_seen >= GUARD_IS_HABIT {
        Intent::Strike
    } else if enemy.distance > danger_range(world) + 1.0 {
        Intent::Approach
    } else if around.flanked && enemy.distance <= danger_range(world) {
        // Waiting behind a guard is for a duel: here it is struck from the side or back.
        Intent::Strike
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
fn act(world: &World, own: &Fighter, enemy: &Enemy, around: &Around, mind: &mut Mind) -> Command {
    let face = enemy.pos - own.pos;
    let toward = face.normalize_or_zero();
    let mut command = Command {
        face,
        ..Command::default()
    };
    // Counter-clockwise round the enemy, toward the open side.
    let round = -toward.perp() * around.step;
    let close_in = if enemy.distance > quick_range(world) {
        toward + round
    } else {
        round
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
        Intent::Approach => command.mv = toward + round,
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
            command.mv = round;
            if enemy.distance < danger_range(world) + 0.2 {
                command.mv -= toward;
            } else if enemy.distance > danger_range(world) + 0.8 {
                command.mv += toward;
            }
            // If it is come at, it guards as it goes.
            command.guard = enemy.distance <= danger_range(world)
                && enemy.busy == 0
                && mind.expects_blow != Some(false);
        }
        Intent::Shove => {
            if enemy.distance > shove_range(world) {
                command.mv = toward + round;
            } else if free && enemy.pinnable && own.stamina >= world.tuning.shove.stamina {
                mind.swing = Swing::Quick;
                command.shove_pressed = true;
                command.guard = own.guard_was_held;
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
                command.mv = toward + round;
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
    // Its own wind-up returns above, and is not walked away with.
    if around.clear != Vec2::ZERO {
        let mut clear = around.clear.clamp_length_max(CLEAR);
        // Meaning to attack, it does not give ground to keep them on one side.
        if matches!(
            mind.intent,
            Intent::Approach
                | Intent::Strike
                | Intent::Punish
                | Intent::Feint
                | Intent::Block
                | Intent::Shove
        ) {
            clear -= toward * clear.dot(toward).min(0.0);
        }
        command.mv += clear;
    }
    command
}

/// What an order, or a type's default, makes `own` do while the enemy is not yet
/// in reach. `None` hands them back to the ordinary brain.
fn ordered(world: &World, own: &Fighter, enemy: &Enemy, around: &Around) -> Option<Command> {
    let face = enemy.pos - own.pos;
    let toward = face.normalize_or_zero();
    let far = enemy.distance > danger_range(world) + 0.5;
    match world.order(own.side, own.troop) {
        // Hold is hold ground, not hold fire: an archer with a target in
        // bow range falls through to the archer brain, which stands and
        // shoots (and still falls back if someone gets on top of them).
        Some(Order::Hold)
            if far
                && troop(own.troop)
                    .bow
                    .is_none_or(|bow| enemy.distance > bow.arc_max_range) =>
        {
            Some(Command {
                face,
                mv: if own.pos.distance(own.home) > 1.0 {
                    (own.home - own.pos).normalize_or_zero()
                } else {
                    Vec2::ZERO
                },
                guard: enemy.distance <= 20.0,
                ..Command::default()
            })
        }
        // An advance does not repeal fear: against a feared enemy the
        // ordinary brain decides, so the ring and the two-attacker cap
        // hold until an opening, exactly as without the order.
        Some(Order::Advance)
            if far
                && !feared(own, enemy)
                && troop(own.troop)
                    .bow
                    .is_none_or(|bow| enemy.distance > bow.flat_range) =>
        {
            Some(Command {
                face,
                // Spread round the enemy on the way in, as an approach does.
                mv: toward - toward.perp() * around.step,
                // A shield advances behind its guard while arrows are coming,
                // and at full pace between volleys, or it never arrives.
                guard: troop(own.troop).guard_stops_arrows
                    && enemy.distance <= 20.0
                    && (world.projectiles.iter().any(|a| a.side != own.side)
                        || matches!(enemy.stance, Stance::Drawing { .. })),
                ..Command::default()
            })
        }
        Some(Order::FallBack) => Some(Command {
            face,
            mv: -toward,
            guard: enemy.distance <= danger_range(world) + 1.0,
            ..Command::default()
        }),
        _ => {
            // Default: a shield does not chase. A warrior's short chase is not
            // built: it changed M3 fights, and the Hold order covers the need.
            let strayed = own.pos.distance(own.home);
            let limit = match own.troop {
                TroopKind::Shield => 4.0,
                TroopKind::Warrior | TroopKind::Archer => return None,
            };
            (far && strayed > limit && enemy.distance > limit && !feared(own, enemy)).then(|| {
                Command {
                    face,
                    mv: (own.home - own.pos).normalize_or_zero(),
                    guard: own.troop == TroopKind::Shield,
                    ..Command::default()
                }
            })
        }
    }
}

/// An archer with arrows and no enemy on top of them: shoot the most exposed
/// enemy in range, flat with a clear lane, arcing over friends, holding fire
/// when a friend is at risk unless ordered to fire anyway. `None` once the
/// arrows are gone or someone is close enough to fight hand to hand.
fn archer_act(world: &World, own: &Fighter, enemy: &Enemy, mind: &mut Mind) -> Option<Command> {
    let bow = troop(own.troop).bow?;
    if own.arrows_left == 0 || enemy.distance <= 3.5 {
        return None;
    }
    let face = enemy.pos - own.pos;
    let toward = face.normalize_or_zero();
    if enemy.distance < 5.0 {
        // Fall back behind friends: away from the enemy, toward the nearest friend.
        let friend = world
            .fighters
            .iter()
            .filter(|f| f.side == own.side && f.id != own.id && f.stance != Stance::Down)
            .min_by(|a, b| a.pos.distance(own.pos).total_cmp(&b.pos.distance(own.pos)));
        let mv = match friend {
            Some(f) => (f.pos - own.pos).normalize_or_zero() - toward,
            None => -toward,
        };
        return Some(Command {
            face,
            mv,
            ..Command::default()
        });
    }
    // The most exposed enemy in range: not guarding first, then the one most
    // friends are already shooting at (spread arrows kill nobody), then nearest.
    // Counted in one pass: asking per candidate is quadratic in a crowd.
    let mut focused = vec![0u16; world.fighters.len()];
    for a in world
        .fighters
        .iter()
        .filter(|a| a.side == own.side && a.id != own.id)
    {
        if let Some(at) = a.target.and_then(|id| usize::try_from(id.0).ok())
            && let Some(count) = focused.get_mut(at)
        {
            *count += 1;
        }
    }
    let focused = |f: &Fighter| {
        usize::try_from(f.id.0)
            .ok()
            .and_then(|at| focused.get(at).copied())
            .unwrap_or(0)
    };
    let target = world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && f.stance != Stance::Down)
        .filter(|f| f.pos.distance(own.pos) <= bow.arc_max_range)
        .min_by(|a, b| {
            let exposed = |f: &Fighter| u8::from(f.stance == Stance::Guarding);
            exposed(a)
                .cmp(&exposed(b))
                .then(focused(b).cmp(&focused(a)))
                .then(a.pos.distance(own.pos).total_cmp(&b.pos.distance(own.pos)))
        })?;
    mind.target = Some(target.id);
    let distance = target.pos.distance(own.pos);
    let anyway = world.fire_anyway(own.side, own.troop);
    let free = matches!(own.stance, Stance::Ready | Stance::Guarding);
    let ready = free && own.shot_left == 0;
    let lane_blocked = world.fighters.iter().any(|f| {
        f.side == own.side
            && f.id != own.id
            && f.stance != Stance::Down
            && in_lane(own.pos, target.pos, f.pos)
    });
    if distance <= bow.flat_range && (!lane_blocked || anyway) {
        return Some(Command {
            face: target.pos - own.pos,
            shoot_pressed: ready,
            ..Command::default()
        });
    }
    let scatter = bow.scatter_at_30 * distance / 30.0;
    let friend_at_risk = world.fighters.iter().any(|f| {
        f.side == own.side
            && f.id != own.id
            && f.stance != Stance::Down
            && f.pos.distance(target.pos) <= 2.0 * scatter
    });
    if distance >= bow.arc_min_range && (!friend_at_risk || anyway) {
        return Some(Command {
            face: target.pos - own.pos,
            shoot_pressed: ready,
            arcing: true,
            aim: target.pos - own.pos,
            ..Command::default()
        });
    }
    // Holding fire: step sideways to find a clear lane rather than stand idle.
    Some(Command {
        face,
        mv: toward.perp(),
        ..Command::default()
    })
}

/// Whether `at` stands in the lane from `from` to `to`, close enough to be hit.
fn in_lane(from: Vec2, to: Vec2, at: Vec2) -> bool {
    let step = to - from;
    let length2 = step.length_squared();
    if length2 == 0.0 {
        return false;
    }
    let t = (at - from).dot(step) / length2;
    (0.05..0.95).contains(&t) && (from + step * t).distance(at) <= 0.7
}
