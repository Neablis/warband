//! The opponent as an executor (M6 part 5): the same `Command` a player sends, others
//! known only as they were its reaction time ago, its squad's order carried out at
//! its execution quality. Commands choose purpose, target policy and claimed targets
//! divide the work; the local brain spaces, faces, times verbs and fights who is in
//! reach. Macro purpose-choosing for individuals is stripped: no shield protect
//! assignments, archer target scoring, behind-the-line posts or objective-seeking.
//! A low archer scavenging safe arrows is execution, not purpose; her order resumes
//! her after. With no order a squad holds its anchor.

use std::f32::consts::PI;

use glam::Vec2;

use crate::combat;
use crate::command::Command;
use crate::company::Verb;
use crate::dice::Dice;
use crate::execution::{self, Purpose};
use crate::fighter::{AttackKind, Fighter, FighterId, Stance};
use crate::maths;
use crate::power::points;
use crate::troops::{TroopKind, troop};
use crate::world::{STEPS_PER_SECOND, World};

mod archer;
mod broken;
use archer::{archer_act, scavenge_command};
use broken::{decided_command, nearest_enemy, routed_command, validity_pick};

const THINK_EVERY: u16 = 6; // steps between choices of intent
/// Steps a blocked blow goes on looking like an opening, once it has been noticed.
const COUNTER_WINDOW: u16 = 12;
const GUARD_IS_HABIT: u16 = 30; // steps of seeing a guard before it is a habit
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
    /// Target choices that broke squad policy for the nearest enemy:
    /// the discipline measure. The aura discipline channel cuts it.
    pub off_policy_swaps: u32,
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
            off_policy_swaps: 0,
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

/// What `me` does this step: execute its squad's order. `places`
/// counts, for each fighter, those holding a place against it, and is
/// kept up to date.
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
    if let Some(command) = routed_command(world, own, mind, places) {
        return command;
    }
    if let Some(command) = decided_command(world, own, mind, places) {
        return command;
    }
    let skill = own.ai_skill.clamp(0.0, 1.0);
    let delay = own.stats.reaction_steps;
    let order = world
        .squad_of(me)
        .and_then(|squad| world.executed_order(squad))
        .unwrap_or_default();
    let purpose = execution::purpose(order);
    let slot = execution::dressed_slot(world, own);

    // Local target choice within policy on the think cadence;
    // stale targets break it. Routed enemies chased only on charge.
    let nearest = nearest_enemy(
        world,
        own,
        delay,
        places,
        mind.engaging,
        purpose == Purpose::Charge,
    );
    let validity_pick = validity_pick(world, own, mind, purpose, nearest.as_ref());
    let spread = world.tick.wrapping_add(mind.think_phase);
    let rethink =
        validity_pick || !mind.has_thought || spread.is_multiple_of(u32::from(THINK_EVERY));
    if rethink || mind.target.is_none() {
        mind.has_thought = true;
        let policy = if world.ablations.policy {
            world.squad_of(me).and_then(|squad| {
                if validity_pick {
                    return world.policy_target(squad, me);
                }
                match world.squad(squad).map(|s| s.target_policy) {
                    // Nearest keeps stickiness unless claimed targets
                    // must be accounted for (part 7).
                    Some(crate::company::TargetPolicy::Nearest) | None
                        if world.ablations.adoption && !world.claimed_targets(squad).is_empty() =>
                    {
                        world.policy_target(squad, me)
                    }
                    Some(crate::company::TargetPolicy::Nearest) | None => nearest.map(|e| e.id),
                    Some(_) => world.policy_target(squad, me),
                }
            })
        } else {
            None
        };
        // The temptation roll is still rolled on a validity
        // re-evaluation, so the dice stream does not shift under
        // every later choice; it just cannot win against validity.
        let off_policy = policy.is_some_and(|p| Some(p) != nearest.map(|e| e.id))
            && mind.dice.chance(execution::off_policy_share(world, own))
            && !validity_pick;
        let (chosen, broke) = execution::choose_target(policy, nearest.map(|e| e.id), off_policy);
        if broke {
            mind.off_policy_swaps = mind.off_policy_swaps.saturating_add(1);
        }
        mind.target = chosen;
    }
    let enemy = mind
        .target
        .and_then(|id| {
            world
                .fighters
                .iter()
                .find(|f| f.id == id)
                .and_then(|f| seen_enemy(world, own, f, delay))
        })
        .or(nearest);
    let Some(enemy) = enemy else {
        mind.target = None;
        // No living, unrouted enemy to fight: a low archer refills
        // first, else dress at the anchor. A draw whose target is
        // gone is let down, not loosed at the ground he stood on.
        if let Some(command) = scavenge_command(world, own, purpose, None) {
            return command;
        }
        return Command {
            face: slot - own.pos,
            mv: execution::correction_mv(world, own, slot),
            guard: matches!(own.stance, Stance::Drawing { .. }),
            ..Command::default()
        };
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
    // Archer mirror: a drawing enemy archer is a tell. Skilled archers
    // step off the line instead of trading mutual death. Local
    // execution, whatever the order.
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
    let around = around(world, own, &enemy, delay, mind.turn);
    // Purpose gates: the order decides where execution happens. The
    // duel brain below only fights who the order brings into reach.
    match purpose {
        Purpose::Hold => {
            if let Some(command) = archer_act(world, own, &enemy, mind, skill, purpose) {
                release_place(world, own, mind, places);
                return command;
            }
            if !execution::within_leash(world, own, slot, enemy.pos)
                && enemy.distance > execution::danger_range(world)
            {
                // Hold the anchor: dress, face the threat, guard
                // against arrows. No advance, no chase.
                release_place(world, own, mind, places);
                let mut command = Command {
                    face: enemy.pos - own.pos,
                    // The slot already spaces the line; a spacing push
                    // here would dress wider than ordered.
                    mv: execution::correction_mv(world, own, slot),
                    guard: troop(own.troop).guard_stops_arrows
                        && (enemy.distance <= 20.0
                            || world.projectiles.iter().any(|a| a.side != own.side)),
                    ..Command::default()
                };
                command.verb = execution::verb_for(
                    world,
                    own,
                    enemy.pos,
                    enemy.distance,
                    enemy.stance,
                    purpose,
                    false,
                );
                return command;
            }
        }
        Purpose::FallBack => {
            if enemy.distance > execution::quick_range(world) {
                release_place(world, own, mind, places);
                let toward = (enemy.pos - own.pos).normalize_or_zero();
                let mut command = Command {
                    face: enemy.pos - own.pos,
                    mv: -toward + execution::spacing(world, own) * 0.5,
                    // Falling back lets a draw down; it does not
                    // loose it over a shoulder at stale ground.
                    guard: enemy.distance <= execution::danger_range(world) + 1.0
                        || matches!(own.stance, Stance::Drawing { .. }),
                    ..Command::default()
                };
                command.verb = execution::verb_for(
                    world,
                    own,
                    enemy.pos,
                    enemy.distance,
                    enemy.stance,
                    purpose,
                    false,
                );
                return command;
            }
        }
        Purpose::Advance | Purpose::Charge => {
            if let Some(command) = archer_act(world, own, &enemy, mind, skill, purpose) {
                release_place(world, own, mind, places);
                return command;
            }
            if enemy.distance > execution::danger_range(world) + 0.5
                && !feared(own, &enemy)
                && own.stamina >= EXHAUSTED * own.stats.max_stamina
            {
                // Advance keeping the line: toward the policy enemy,
                // spread round them, spacing kept, shields guarded
                // against arrows on the way in.
                release_place(world, own, mind, places);
                let toward = (enemy.pos - own.pos).normalize_or_zero();
                let mut command = Command {
                    face: enemy.pos - own.pos,
                    mv: toward - toward.perp() * around.step + execution::spacing(world, own) * 0.5,
                    guard: troop(own.troop).guard_stops_arrows
                        && enemy.distance <= 20.0
                        && (world.projectiles.iter().any(|a| a.side != own.side)
                            || matches!(enemy.stance, Stance::Drawing { .. })),
                    ..Command::default()
                };
                command.verb = execution::verb_for(
                    world,
                    own,
                    enemy.pos,
                    enemy.distance,
                    enemy.stance,
                    purpose,
                    true,
                );
                return command;
            }
        }
    }
    if let Some(command) = shield_act(world, own, &enemy, purpose, slot) {
        release_place(world, own, mind, places);
        return command;
    }
    note_block(world.tick, own, delay, mind);
    mind.guard_seen = if enemy.stance == Stance::Guarding {
        mind.guard_seen.saturating_add(1).min(2 * GUARD_IS_HABIT)
    } else {
        mind.guard_seen.saturating_sub(1)
    };
    if skill < TRAINED {
        weigh_habits(skill, enemy.stance, mind);
    }
    if rethink {
        mind.intent = think(world, own, &enemy, &around, skill, mind);
    }
    take_place(world, own, &enemy, mind, places);
    let mut command = act(world, own, &enemy, &around, mind);
    // Verb timing in contact: dash at a punish, brace or lane-shove
    // for a shield. The verb rides the same command a player sends.
    if command.verb.is_none() {
        // No dash at a feared enemy (collapsed champion worth).
        let closing = matches!(
            mind.intent,
            Intent::Strike | Intent::Punish | Intent::Approach
        ) && purpose != Purpose::Hold
            && !feared(own, &enemy);
        command.verb = execution::verb_for(
            world,
            own,
            enemy.pos,
            enemy.distance,
            enemy.stance,
            purpose,
            closing,
        );
        if command.verb.is_some() {
            command.attack_pressed = false;
            command.shove_pressed = false;
        }
    }
    command
}

/// A swing under way: a press remembered, a stance mid-blow, or a
/// dash travelling to its strike (the stance reads Ready through
/// the dash, so without this the place frees mid-dash and a third
/// attacker joins a pinned champion).
fn swinging(world: &World, own: &Fighter) -> bool {
    own.remembered.is_some()
        || world.dashing(own.id)
        || matches!(
            own.stance,
            Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. }
        )
}

/// Gives up a place against a feared enemy when an order or the bow takes
/// this soldier out of that fight, so the place is not blocked from afar.
/// A swing under way keeps it, as in `take_place`.
fn release_place(world: &World, own: &Fighter, mind: &mut Mind, places: &mut [u8]) {
    let swinging = broken::swinging(world, own);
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
fn take_place(world: &World, own: &Fighter, enemy: &Enemy, mind: &mut Mind, places: &mut [u8]) {
    // A swing under way, or a press that will become one, keeps the place.
    let swinging = broken::swinging(world, own);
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
    let strike = execution::quick_range(world);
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
                flanked |=
                    distance <= execution::danger_range(world) && toward.dot(-away) < guarded;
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
    // The AI's estimate of a guard arc, as it has always approximated it;
    // the blow itself resolves against the derived arc in combat.
    combat::within_arc(enemy.pos, enemy.facing, from, world.tuning.guard_arc_deg)
}

/// Whether to pin the enemy for an ally. Only the one its guard is toward does, since
/// the others have a clean blow already.
fn shove_is_worth_it(world: &World, own: &Fighter, enemy: &Enemy, around: &Around) -> bool {
    world.tuning.pin_steps > 0
        && enemy.pinnable
        && around.ally_flanks
        && guards(world, enemy, own.pos)
        && enemy.distance <= execution::danger_range(world)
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

/// The nearest enemy as `own` sees them, kept by stickiness: with no
/// `target_stickiness` it is the nearest, otherwise the one it has
/// until another is nearer by more than that, passing over a feared
/// one whose places are all taken while there is another. This is the
/// off-policy temptation and the fallback; policy choice is
/// `execution::choose_target`.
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
fn think(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    around: &Around,
    skill: f32,
    mind: &mut Mind,
) -> Intent {
    let stamina = own.stamina / own.stats.max_stamina;
    if stamina < EXHAUSTED {
        mind.resting = true;
    } else if stamina >= RESTED {
        mind.resting = false;
    }

    let choice = if mind.resting {
        Intent::BackOff
    } else if enemy.heavy_in.is_some()
        && enemy.distance <= execution::danger_range(world) + 0.3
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
        let reaction = u32::from(own.stats.reaction_steps);
        (reaction..reaction + u32::from(COUNTER_WINDOW)).contains(&world.tick.saturating_sub(at))
    }) && !matches!(own.stance, Stance::Staggered { .. })
    {
        // A blow stopped on its guard. That is the enemy's doing, so it is answered
        // no sooner than anything else the enemy does.
        Intent::Strike
    } else if mind.guard_seen >= GUARD_IS_HABIT {
        Intent::Strike
    } else if enemy.distance > execution::danger_range(world) + 1.0 {
        Intent::Approach
    } else if around.flanked && enemy.distance <= execution::danger_range(world) {
        // Waiting behind a guard is for a duel: here it is struck from the side or back.
        Intent::Strike
    } else if mind
        .dice
        .chance(RASH_AT_NO_SKILL + (RASH_AT_FULL_SKILL - RASH_AT_NO_SKILL) * skill)
    {
        Intent::Strike
    } else if enemy.distance <= execution::danger_range(world) {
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
    let close_in = if enemy.distance > execution::quick_range(world) {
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
    let breath = crate::breath::needs(&world.tuning, own);
    match mind.intent {
        Intent::Approach => command.mv = toward + round,
        Intent::Circle => {
            let drift = (enemy.distance - execution::danger_range(world)).clamp(-1.0, 1.0);
            command.mv = crate::breath::circle(toward.perp() * mind.turn + toward * drift, breath);
        }
        Intent::BackOff => crate::breath::back_off(
            &mut command,
            breath,
            enemy.distance,
            enemy.busy,
            enemy.stance,
            execution::danger_range(world),
            toward,
            face,
        ),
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
        Intent::HangBack => crate::breath::hang_back(
            &mut command,
            breath,
            enemy.distance,
            execution::danger_range(world) + if feared(own, enemy) { 0.5 } else { 0.0 }, // feared ring wider
            enemy.busy,
            mind.expects_blow,
            toward,
            round,
        ),
        Intent::Shove => {
            if enemy.distance > execution::shove_range(world) {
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
                (execution::heavy_range(world), world.tuning.heavy.stamina)
            } else {
                (execution::quick_range(world), world.tuning.quick.stamina)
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

/// A shield executing its order outside hand-to-hand range: dress at
/// its slot or advance with the line, face the threat, spend the
/// guard only when it stops something, brace or lane-shove on time.
/// It does not leave the line to protect anyone: where the shield
/// stands is the commander's placement, and composition emerges from
/// that or not at all. `None` hand to hand, where the duel brain and
/// its shove take over.
fn shield_act(
    world: &World,
    own: &Fighter,
    enemy: &Enemy,
    purpose: Purpose,
    slot: Vec2,
) -> Option<Command> {
    if own.troop != TroopKind::Shield || feared(own, enemy) {
        return None;
    }
    if enemy.distance <= execution::danger_range(world) + 0.3 {
        return None;
    }
    // Threat facing: enemy archers drawing and melee closing, weighted
    // by nearness; arrows already flying pull the face to their source.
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
        if a.arcing {
            if a.left <= 24 && a.landing.distance(own.pos) <= 4.0 {
                arrows_near = true;
            }
            if a.left <= 14 && a.landing.distance(own.pos) <= 3.0 {
                arrow_imminent = true;
            }
        } else {
            let speed = a.vel.length().max(1.0);
            let eta = (own.pos - a.pos).dot(a.vel.normalize_or_zero()) / speed;
            let miss = (own.pos - a.pos).perp_dot(a.vel.normalize_or_zero()).abs();
            if eta > 0.0 && eta <= 0.45 && miss <= 2.5 {
                arrows_near = true;
            }
            if eta > 0.0 && eta <= 0.25 && miss <= 1.5 {
                arrow_imminent = true;
            }
        }
    }
    let face = if threat == Vec2::ZERO {
        enemy_centroid - own.pos
    } else {
        threat
    };
    let front = (enemy_centroid - own.pos).normalize_or_zero();
    // Guard discipline: up against arrows in flight or a drawing bow;
    // down between volleys. A worn guard rests unless an arrow lands.
    let guard_frac = own.guard / own.stats.max_guard.max(1.0);
    let bows_drawing = world.fighters.iter().any(|f| {
        f.side != own.side
            && matches!(f.stance, Stance::Drawing { left, .. } if left <= 12)
            && own.pos.distance(f.pos) <= 25.0
    });
    let guard = if guard_frac < 0.3 {
        arrow_imminent
    } else {
        arrows_near || bows_drawing
    };
    let mv = match purpose {
        // Inside the leash the shield closes and fights; outside it
        // holds the slot it was placed on. No rescue beyond the leash.
        Purpose::Hold if execution::within_leash(world, own, slot, enemy.pos) => {
            (enemy.pos - own.pos).normalize_or_zero() + execution::spacing(world, own) * 0.5
        }
        Purpose::Hold => execution::correction_mv(world, own, slot),
        Purpose::Advance | Purpose::Charge => front + execution::spacing(world, own) * 0.5,
        Purpose::FallBack => -front + execution::spacing(world, own) * 0.5,
    };
    let mut command = Command {
        face,
        mv,
        guard,
        ..Command::default()
    };
    command.verb = execution::verb_for(
        world,
        own,
        enemy.pos,
        enemy.distance,
        enemy.stance,
        purpose,
        matches!(purpose, Purpose::Advance | Purpose::Charge),
    );
    Some(command)
}
