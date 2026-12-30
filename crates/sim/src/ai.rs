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
    /// Aim error for the shot being drawn, radians, rolled when it starts.
    aim_error: f32,
    /// Tick until which an archer keeps its chosen target without rescoring.
    archer_until: u32,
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
            aim_error: 0.0,
            archer_until: 0,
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

/// Per-side archer accounts for one step, worked out once by the driver:
/// allies committed to each enemy, and arrow damage already flying at
/// them. Recomputing these per archer is quadratic in a crowd.
#[derive(Default)]
pub struct Accounts {
    pub committed: [Vec<u16>; 2],
    pub incoming: [Vec<f32>; 2],
    /// Centre of each side's standing shields, if any.
    pub shield_line: [Option<Vec2>; 2],
}

impl Accounts {
    pub fn refresh(&mut self, world: &World) {
        for side in 0..2 {
            self.committed[side].clear();
            self.committed[side].resize(world.fighters.len(), 0);
            self.incoming[side].clear();
            self.incoming[side].resize(world.fighters.len(), 0.0);
        }
        self.shield_line = [None, None];
        let mut shield_sum = [Vec2::ZERO; 2];
        let mut shield_n = [0u32; 2];
        for a in world.fighters.iter().filter(|a| a.stance != Stance::Down) {
            let side = usize::from(a.side == crate::fighter::Side::Red);
            if a.troop == TroopKind::Shield {
                shield_sum[side] += a.pos;
                shield_n[side] += 1;
            }
            if let Some(at) = a.target.and_then(|id| usize::try_from(id.0).ok())
                && let Some(count) = self.committed[side].get_mut(at)
            {
                *count += 1;
            }
        }
        for side in 0..2 {
            if shield_n[side] > 0 {
                self.shield_line[side] = Some(shield_sum[side] / shield_n[side] as f32);
            }
        }
        for arrow in &world.projectiles {
            let side = usize::from(arrow.side == crate::fighter::Side::Red);
            for (at, f) in world.fighters.iter().enumerate() {
                if f.side == arrow.side || f.stance == Stance::Down {
                    continue;
                }
                let threatened = if arrow.arcing {
                    arrow.landing.distance(f.pos) <= 1.0
                } else {
                    let step = arrow.vel;
                    let t = ((f.pos - arrow.pos).dot(step) / step.length_squared().max(0.01))
                        .clamp(0.0, f32::from(arrow.left) / f32::from(STEPS_PER_SECOND));
                    (arrow.pos + step * t).distance(f.pos) <= 0.6
                };
                if threatened {
                    self.incoming[side][at] += world.tuning.quick.health_damage;
                }
            }
        }
    }
}

/// What `me` does this step. `places` counts, for each fighter, those holding a place
/// against it, and is kept up to date.
pub fn decide(
    world: &World,
    me: FighterId,
    mind: &mut Mind,
    places: &mut [u8],
    accounts: &Accounts,
) -> Command {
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
    if own.routed {
        // Rout: run for home ground, rally there; no fighting on the way.
        let home = own.home - own.pos;
        return Command {
            face: enemy.pos - own.pos,
            mv: if home.length() > 1.0 {
                home.normalize_or_zero()
            } else {
                -(enemy.pos - own.pos).normalize_or_zero()
            },
            ..Command::default()
        };
    }
    // Reserve: hold behind the line until committed by order, contact, or
    // the line in front breaking (friends routing nearby).
    if world.order(own.side, own.troop) == Some(Order::Reserve) && !own.engaged {
        let line_broken = world
            .fighters
            .iter()
            .any(|f| f.side == own.side && f.routed && f.pos.distance(own.pos) < 14.0);
        if !line_broken && enemy.distance > 7.0 {
            let home = own.home - own.pos;
            return Command {
                face: enemy.pos - own.pos,
                mv: if home.length() > 1.2 {
                    home.normalize_or_zero()
                } else {
                    Vec2::ZERO
                },
                guard: enemy.distance < 18.0,
                ..Command::default()
            };
        }
    }
    // Objective: in a hold-ground fight, ground is a destination.
    if let crate::scenario::Objective::HoldGround { center, radius, .. } = world.objective {
        let dist = own.pos.distance(center);
        let contested = world.fighters.iter().any(|f| {
            f.side != own.side && f.stance != Stance::Down && f.pos.distance(center) <= radius
        });
        if dist > radius * 0.75 && !own.engaged && enemy.distance > 4.0 {
            return Command {
                face: enemy.pos - own.pos,
                mv: (center - own.pos).normalize_or_zero(),
                ..Command::default()
            };
        }
        if dist <= radius && contested && own.troop == TroopKind::Shield {
            // Shields plant on the ground; others fight as usual.
            return Command {
                face: enemy.pos - own.pos,
                mv: (center - own.pos).normalize_or_zero() * 0.3,
                guard: true,
                ..Command::default()
            };
        }
    }
    // Archer mirror: a drawing enemy archer is a tell. Skilled archers
    // step/dodge off the line instead of trading mutual death.
    if own.troop == TroopKind::Archer
        && !matches!(own.stance, Stance::Drawing { .. })
        && world.fighters.iter().any(|f| {
            f.side != own.side
                && f.troop == TroopKind::Archer
                && matches!(f.stance, Stance::Drawing { drawn, .. } if drawn > 30)
                && f.pos.distance(own.pos) < 24.0
        })
        && own.stamina >= world.tuning.dodge_stamina
        && mind.dice.chance(0.08 + skill * 0.32)
    {
        return Command {
            face: enemy.pos - own.pos,
            mv: (enemy.pos - own.pos).normalize_or_zero().perp() * mind.turn,
            dodge_pressed: true,
            ..Command::default()
        };
    }
    let around = around(world, own, &enemy, reaction_steps(skill), mind.turn);
    if let Some(command) = shield_act(world, own, &enemy) {
        mind.intent = Intent::Block;
        release_place(own, mind, places);
        return command;
    }
    if let Some(command) = ordered(world, own, &enemy, &around) {
        mind.intent = Intent::Approach;
        release_place(own, mind, places);
        return command;
    }
    if let Some(command) = archer_act(world, own, &enemy, mind, skill, accounts) {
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

/// A shield in a battle: hold the line, face the threat, spend the guard
/// only when it stops something. The duel brain treats a shield as a slow
/// warrior; in a line its job is to arrive together, guard up against
/// arrows and heavy tells, guard down between volleys so pace and guard
/// both recover, plug gaps, and stand between danger and the archers.
/// Melee contact hands back to the duel brain (shove included). `None`
/// for other types, feared enemies, and hand-to-hand range.
fn shield_act(world: &World, own: &Fighter, enemy: &Enemy) -> Option<Command> {
    if own.troop != TroopKind::Shield || feared(own, enemy) {
        return None;
    }
    if enemy.distance <= danger_range(world) + 0.3 {
        return None; // hand to hand: the duel brain, shove and all
    }
    let order = world.order(own.side, own.troop);
    // Threat: enemy archers drawing and melee closing, weighted by nearness;
    // arrows already flying at this side pull the face toward their source.
    let mut threat = Vec2::ZERO;
    let mut enemy_centroid = Vec2::ZERO;
    let mut enemies = 0u32;
    for f in world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && f.stance != Stance::Down)
    {
        enemies += 1;
        enemy_centroid += f.pos;
        let d = own.pos.distance(f.pos).max(1.0);
        let weight = match (f.troop, f.stance) {
            (TroopKind::Archer, Stance::Drawing { .. }) => 30.0 / d,
            (TroopKind::Archer, _) if d <= 25.0 => 10.0 / d,
            (_, Stance::WindUp { .. }) if d <= 6.0 => 20.0 / d,
            _ if d <= 8.0 => 8.0 / d,
            _ => 0.0,
        };
        threat += (f.pos - own.pos).normalize_or_zero() * weight;
    }
    if enemies == 0 {
        return None;
    }
    enemy_centroid /= enemies as f32;
    let mut arrows_near = false;
    let mut arrow_imminent = false;
    for a in world.projectiles.iter().filter(|a| a.side != own.side) {
        threat += (a.start - own.pos).normalize_or_zero() * 2.0;
        let landing = if a.arcing { a.landing } else { a.pos };
        if landing.distance(own.pos) <= 12.0 {
            arrows_near = true;
        }
        if landing.distance(own.pos) <= 7.0 {
            arrow_imminent = true;
        }
    }
    let face = if threat == Vec2::ZERO {
        enemy_centroid - own.pos
    } else {
        threat
    };
    let front = (enemy_centroid - own.pos).normalize_or_zero();
    // The shield line: centroid and nearest shield ally, for cohesion.
    let mut line = Vec2::ZERO;
    let mut shields = 0u32;
    let mut nearest_shield = f32::MAX;
    for f in world
        .fighters
        .iter()
        .filter(|f| f.side == own.side && f.troop == TroopKind::Shield && f.stance != Stance::Down)
    {
        line += f.pos;
        shields += 1;
        if f.id != own.id {
            nearest_shield = nearest_shield.min(own.pos.distance(f.pos));
        }
    }
    let line = if shields > 0 {
        line / shields as f32
    } else {
        own.pos
    };
    // Guard discipline: up against arrows in flight, a drawing bow in
    // range, or a heavy tell; down between volleys so pace is full and
    // the guard mends. A worn guard is rested unless an arrow is about
    // to land on it.
    let guard_frac =
        own.guard / (troop(own.troop).guard * (world.tuning.max_guard / 100.0)).max(1.0);
    let bows_drawing = world.fighters.iter().any(|f| {
        f.side != own.side
            && matches!(f.stance, Stance::Drawing { .. })
            && own.pos.distance(f.pos) <= 25.0
    });
    let guard = if guard_frac < 0.3 {
        arrow_imminent
    } else {
        arrows_near || (bows_drawing && enemy.distance <= 12.0)
    };
    // Alignment: stay abreast of the line along the front axis, keep
    // spacing, and shift toward a gap beside the nearest shield.
    let ahead = (own.pos - line).dot(front);
    let mut mv = spacing(world, own) * 0.7;
    if ahead > 1.0 {
        mv -= front * (ahead - 1.0).min(1.0);
    } else if ahead < -1.5 {
        mv += front * (-ahead - 1.5).min(1.0);
    }
    if nearest_shield > 2.6 && shields > 1 {
        mv += (line - own.pos).normalize_or_zero() * 0.5; // plug toward the line
    }
    // Protect the archers: if one is close behind and an enemy is closing
    // on them, interpose.
    let mut interpose = Vec2::ZERO;
    for a in world
        .fighters
        .iter()
        .filter(|f| f.side == own.side && f.troop == TroopKind::Archer && f.stance != Stance::Down)
    {
        if own.pos.distance(a.pos) > 7.0 {
            continue;
        }
        let danger = world
            .fighters
            .iter()
            .filter(|f| {
                f.side != own.side && f.stance != Stance::Down && f.troop != TroopKind::Archer
            })
            .min_by(|x, y| x.pos.distance(a.pos).total_cmp(&y.pos.distance(a.pos)));
        if let Some(d) = danger
            && d.pos.distance(a.pos) < 8.0
        {
            let post = a.pos + (d.pos - a.pos).normalize_or_zero() * 1.6;
            interpose = (post - own.pos).normalize_or_zero();
        }
        // Against bows too: stand in the lane and under the landing ring
        // of the archers drawing on her.
        let bows = world
            .fighters
            .iter()
            .any(|f| f.side != own.side && matches!(f.stance, Stance::Drawing { .. }));
        if bows && own.pos.distance(a.pos) <= 7.0 {
            let post = a.pos + (enemy_centroid - a.pos).normalize_or_zero() * 1.4;
            if own.pos.distance(post) > 0.8 {
                interpose = (post - own.pos).normalize_or_zero();
            }
        }
    }
    match order {
        Some(Order::Advance) | Some(Order::Commit) => {
            // Advance together: the front rank waits guarded for the line,
            // the rear catches up at full pace with guard down.
            let mut step = front + mv + interpose;
            if ahead > 1.5 {
                step = mv + interpose;
            }
            // Do not outrun the archer being defended.
            let archer_far = world.fighters.iter().any(|f| {
                f.side == own.side
                    && f.troop == TroopKind::Archer
                    && f.stance != Stance::Down
                    && own.pos.distance(f.pos) > 8.0
                    && (f.pos - own.pos).dot(front) < 0.0
            });
            if archer_far && interpose == Vec2::ZERO {
                step = mv;
            }
            Some(Command {
                face,
                mv: step,
                guard: guard || ahead > 1.5,
                ..Command::default()
            })
        }
        Some(Order::FallBack) => Some(Command {
            face,
            mv: -front + mv,
            guard: true,
            ..Command::default()
        }),
        Some(Order::Hold) | Some(Order::Reserve) | None => {
            // Hold ground (the default too: a shield does not chase), plug
            // gaps along the line, step out only to interpose.
            let home = own.home - own.pos;
            let mut step = mv + interpose;
            if home.length() > 1.0 {
                step += home.normalize_or_zero();
            }
            Some(Command {
                face,
                mv: step,
                guard,
                ..Command::default()
            })
        }
    }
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
        Some(Order::Advance) | Some(Order::Commit)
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

/// One chosen target: shot kind by lane and range, aim led by draw plus
/// flight, kite while recovering. `None` when no safe shot exists.
#[allow(clippy::too_many_arguments)]
fn archer_shoot(
    world: &World,
    own: &Fighter,
    mind: &mut Mind,
    skill: f32,
    accounts: &Accounts,
    id: FighterId,
    pos: Vec2,
    vel: Vec2,
    distance: f32,
) -> Option<Command> {
    let bow = troop(own.troop).bow?;
    let anyway = world.fire_anyway(own.side, own.troop);
    let free = matches!(own.stance, Stance::Ready | Stance::Guarding);
    let ready = free && own.shot_left == 0;
    let drawing = matches!(own.stance, Stance::Drawing { .. });
    let lane_blocked = world.fighters.iter().any(|f| {
        f.side == own.side
            && f.id != own.id
            && f.stance != Stance::Down
            && in_lane(own.pos, pos, f.pos)
    });
    let scatter = bow.scatter_at_30 * distance / 30.0;
    let friend_at_risk = world.fighters.iter().any(|f| {
        f.side == own.side
            && f.id != own.id
            && f.stance != Stance::Down
            && f.pos.distance(pos) <= 2.0 * scatter
    });
    let flat_ok = distance <= bow.flat_range && (!lane_blocked || anyway);
    let arc_ok = distance >= bow.arc_min_range && (!friend_at_risk || anyway);
    // Flat when the lane is clear (faster, surer); arcing over friends
    // or past flat range. A blocked flat lane with a safe arc arcs.
    let arcing = if flat_ok && distance <= 16.0 {
        false
    } else if arc_ok {
        true
    } else if flat_ok {
        false
    } else {
        return None;
    };
    mind.target = Some(id);
    if ready {
        // Rolled once per shot: worse at range, against movement, and
        // without skill. Held through the draw, so re-aiming tracks
        // the target, not the error.
        let spread = (0.004 + 0.02 * (1.0 - skill) + vel.length() * 0.002)
            * crate::skills::profile(&own.skills, own.level).spread_mult;
        mind.aim_error = mind.dice.range(-spread, spread);
    }
    let draw_left = match own.stance {
        Stance::Drawing { left, .. } => f32::from(left),
        _ => f32::from(bow.draw_steps),
    };
    let flight = if arcing {
        f32::from(bow.arc_flight_steps)
    } else {
        distance / bow.flat_speed * f32::from(STEPS_PER_SECOND)
    };
    let lead = (draw_left + flight) / f32::from(STEPS_PER_SECOND);
    let predicted = pos + vel * lead;
    let aim_at =
        predicted + (predicted - own.pos).normalize_or_zero().perp() * distance * mind.aim_error;
    // Shoot and scoot: a bow is planted while drawing, so the gap is
    // bought back while recovering. Drawing with a warrior inside
    // 5.5 m is how archers die mid-draw; keep giving ground instead.
    let nearest_enemy = world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && f.stance != Stance::Down)
        .map(|f| own.pos.distance(f.pos))
        .fold(f32::MAX, f32::min);
    let scoot = ready && nearest_enemy < 5.5 && vel.length() > 0.5;
    let mv = if drawing {
        Vec2::ZERO
    } else if scoot || (!ready && nearest_enemy < 16.0) {
        // Kite: straight back from the nearest threat, spacing kept.
        let threat = world
            .fighters
            .iter()
            .filter(|f| f.side != own.side && f.stance != Stance::Down)
            .min_by(|a, b| own.pos.distance(a.pos).total_cmp(&own.pos.distance(b.pos)));
        match threat {
            Some(th) => -(th.pos - own.pos).normalize_or_zero(),
            None => Vec2::ZERO,
        }
    } else if distance > 18.0 {
        (pos - own.pos).normalize_or_zero()
    } else {
        Vec2::ZERO
    } + spacing(world, own)
        + behind_shields(accounts, own, pos);
    let profile = crate::skills::profile(&own.skills, own.level);
    let drawn = match own.stance {
        Stance::Drawing { drawn, .. } => drawn,
        _ => 0,
    };
    // Deadeye waits for full draw and a held beat; Skirmisher looses
    // partials on the move; plain archers loose at full draw.
    let want = match profile.path {
        crate::skills::ArcherPath::Deadeye => profile.draw_steps + 4,
        crate::skills::ArcherPath::Skirmisher => profile.draw_steps * 3 / 5,
        _ => profile.draw_steps,
    };
    Some(Command {
        face: aim_at - own.pos,
        mv: if drawing && profile.move_draw_share < 0.3 {
            Vec2::ZERO
        } else {
            mv
        },
        shoot_pressed: ready && !scoot,
        shoot_held: drawing && drawn < want,
        arcing,
        aim: aim_at - own.pos,
        ..Command::default()
    })
}

/// An archer with arrows and no enemy on top of them. In bulk the old
/// brain massed every bow on the closest exposed enemy (concentration
/// 0.72-0.90 measured) and aimed where the target was, so most arrows
/// missed a moving line. Now: targets are scored by exposure, threat and
/// value, penalised for every ally already on them past the few arrows a
/// kill needs (arrows in flight counted), and aimed where the target will
/// be when the arrow arrives, with skill-scaled error rolled per shot.
/// `None` once the arrows are gone or someone is close enough to fight
/// hand to hand.
fn archer_act(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    mind: &mut Mind,
    skill: f32,
    accounts: &Accounts,
) -> Option<Command> {
    let bow = troop(own.troop).bow?;
    if own.arrows_left == 0 || enemy.distance <= 3.5 {
        return None;
    }
    let delay = reaction_steps(skill);
    let face = enemy.pos - own.pos;
    let toward = face.normalize_or_zero();
    if enemy.distance < 5.0 {
        // Fall back behind friends: away from the enemy, toward the nearest
        // friend who can stand between, keeping spacing from other archers.
        let friend = world
            .fighters
            .iter()
            .filter(|f| f.side == own.side && f.id != own.id && f.stance != Stance::Down)
            .min_by(|a, b| a.pos.distance(own.pos).total_cmp(&b.pos.distance(own.pos)));
        let mv = match friend {
            Some(f) => (f.pos - own.pos).normalize_or_zero() - toward,
            None => -toward,
        } + spacing(world, own);
        return Some(Command {
            face,
            mv,
            ..Command::default()
        });
    }
    let side = usize::from(own.side == crate::fighter::Side::Red);
    let committed = &accounts.committed[side];
    let incoming = &accounts.incoming[side];
    // Keep the chosen target for a few steps: rescoring every enemy every
    // step is the crowd cost, and a target does not change that fast.
    // Ready to loose, or target gone, rescores.
    let ready_now = matches!(own.stance, Stance::Ready | Stance::Guarding) && own.shot_left == 0;
    if !ready_now
        && world.tick < mind.archer_until
        && let Some(id) = mind.target
        && let Some(f) = world.fighters.iter().find(|f| f.id == id)
        && f.stance != Stance::Down
        && let Some(seen) = world.seen(id, delay)
    {
        let pos = seen.pos + seen.vel * (f32::from(delay) / f32::from(STEPS_PER_SECOND));
        let distance = own.pos.distance(pos);
        if distance <= bow.arc_max_range {
            return archer_shoot(
                world, own, mind, skill, accounts, id, pos, seen.vel, distance,
            );
        }
    }
    mind.archer_until = world.tick + 6;
    // Score every enemy in range; keep the best few to check lanes for.
    struct Cand {
        id: FighterId,
        score: f32,
        pos: Vec2,
        vel: Vec2,
        distance: f32,
    }
    let mut best: Vec<Cand> = Vec::with_capacity(5);
    for f in world
        .fighters
        .iter()
        .filter(|f| f.side != own.side && f.stance != Stance::Down)
    {
        let Some(seen) = world.seen(f.id, delay) else {
            continue;
        };
        if seen.stance == Stance::Down {
            continue;
        }
        let pos = seen.pos + seen.vel * (f32::from(delay) / f32::from(STEPS_PER_SECOND));
        let distance = own.pos.distance(pos);
        if distance > bow.arc_max_range {
            continue;
        }
        let at = usize::try_from(f.id.0).unwrap_or(usize::MAX);
        let allies = committed
            .get(at)
            .copied()
            .unwrap_or(0)
            .saturating_sub(u16::from(own.target == Some(f.id)));
        let flying = incoming.get(at).copied().unwrap_or(0.0);
        let damage = world.tuning.quick.health_damage.max(1.0);
        let needed = ((seen.health - flying).max(0.0) / damage).ceil();
        // Enough bows to kill, not the whole company: two at once on an
        // ordinary soldier, one more on a champion or a broken guard.
        let mut cap = needed.clamp(1.0, 2.0);
        // A closing warrior is stopped by stagger, not by one arrow:
        // three bows may work the same charger.
        if f.troop == TroopKind::Warrior && distance < 14.0 {
            cap = needed.clamp(1.0, 3.0);
        }
        if f.level >= 5 || matches!(seen.stance, Stance::Broken { .. }) {
            cap += 1.0;
        }
        let mut score = distance * 0.35 + f32::from(allies) * 7.0;
        if f32::from(allies) >= cap {
            score += 60.0;
        }
        if flying >= seen.health {
            score += 80.0; // already dead, the arrows just have not landed
        }
        match seen.stance {
            Stance::Guarding if troop(f.troop).guard_stops_arrows => score += 18.0,
            Stance::Guarding => score += 6.0,
            Stance::Broken { .. } | Stance::Staggered { .. } => score -= 9.0,
            Stance::Drawing { .. } | Stance::WindUp { .. } => score -= 7.0,
            _ => {}
        }
        // Counter-archers and breakers first; a champion is worth arrows.
        score -= match f.troop {
            TroopKind::Archer => 5.0,
            TroopKind::Warrior => 2.0,
            TroopKind::Shield => 0.0,
        };
        score -= f32::from(f.level) * 1.5;
        // A warrior closing is the clock: shoot the one about to arrive.
        if f.troop != TroopKind::Archer && distance < 14.0 {
            score -= (14.0 - distance) * 1.2;
        }
        if mind.target == Some(f.id) {
            score -= 3.0; // stickiness, unless the account above says move on
        }
        // A small per-archer preference, so equals spread instead of
        // collapsing onto the lowest id.
        let jitter = ((u64::from(own.id.0 + 1).wrapping_mul(0x9E37_79B9)
            ^ u64::from(f.id.0 + 1).wrapping_mul(0x85EB_CA6B))
            % 1000) as f32
            / 1000.0;
        score += jitter * 4.0;
        let cand = Cand {
            id: f.id,
            score,
            pos,
            vel: seen.vel,
            distance,
        };
        let at = best.partition_point(|c| c.score <= cand.score);
        if at < 4 {
            best.insert(at, cand);
            best.truncate(4);
        }
    }
    for cand in &best {
        if let Some(command) = archer_shoot(
            world,
            own,
            mind,
            skill,
            accounts,
            cand.id,
            cand.pos,
            cand.vel,
            cand.distance,
        ) {
            return Some(command);
        }
    }
    // Every good target is covered or unsafe: step sideways for a lane,
    // keeping spacing, rather than loose into friends or stand idle.
    if let Some(cand) = best.first() {
        mind.target = Some(cand.id);
    }
    Some(Command {
        face,
        mv: toward.perp() * mind.turn + spacing(world, own),
        ..Command::default()
    })
}

/// Stay behind the shield line when there is one: an archer ahead of her
/// shields is the target every enemy bow wants. Returns a walk toward a
/// post behind the line, or zero when already covered or no line exists.
fn behind_shields(accounts: &Accounts, own: &Fighter, enemy_pos: Vec2) -> Vec2 {
    let side = usize::from(own.side == crate::fighter::Side::Red);
    let Some(line) = accounts.shield_line[side] else {
        return Vec2::ZERO;
    };
    let front = (enemy_pos - line).normalize_or_zero();
    let post = line - front * 2.5;
    if (own.pos - line).dot(front) > -1.0 {
        (post - own.pos).normalize_or_zero()
    } else {
        Vec2::ZERO
    }
}

/// A push away from allies crowding within arm's reach and a bit: archers
/// who clump share one lane and one landing ring.
fn spacing(world: &World, own: &Fighter) -> Vec2 {
    let mut push = Vec2::ZERO;
    for f in world
        .fighters
        .iter()
        .filter(|f| f.side == own.side && f.id != own.id && f.stance != Stance::Down)
    {
        let apart = own.pos.distance(f.pos);
        if apart < 1.8 && apart > 0.01 {
            push += (own.pos - f.pos).normalize_or_zero() * (1.8 - apart);
        }
    }
    push.clamp_length_max(1.0)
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
