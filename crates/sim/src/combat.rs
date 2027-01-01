//! Attacks, guard, dodge, stamina, and the verbs priced in `breath`.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::bodies::Grid;
pub use crate::bodies::advance_verbs;
pub use crate::breath::{VerbBook, VerbRefusal, VerbState, VerbTuning, apply_verb};
use crate::command::{self, Command};
use crate::fighter::{AttackKind, Fighter, FighterId, Press, Remembered, Stance};
use crate::maths;
use crate::troops::troop;
use crate::tuning::{AttackTuning, Tuning};

mod start;
pub(crate) use start::{lower_guard, timed_intercept};
use start::{lunge_step, pay, raise_guard, start_attack, start_dodge};

/// What a target was doing when a blow landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Caught {
    Open,
    FromBehind,
    WindingUp(AttackKind),
    Swinging,
    Recovering,
    Staggered,
    DodgingLate,
    GuardBroken,
}

/// Something that happened in a step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    WindUpStarted {
        who: FighterId,
        kind: AttackKind,
    },
    Swung {
        who: FighterId,
        kind: AttackKind,
    },
    Hurt {
        who: FighterId,
        by: FighterId,
        kind: AttackKind,
        amount: f32,
        caught: Caught,
    },
    Staggered {
        who: FighterId,
    },
    Fell {
        who: FighterId,
        by: FighterId,
        kind: AttackKind,
        caught: Caught,
    },
    TooTired {
        who: FighterId,
    },
    Blocked {
        who: FighterId,
        by: FighterId,
        kind: AttackKind,
        guard_lost: f32,
        stamina_lost: f32,
    },
    GuardBroke {
        who: FighterId,
        by: FighterId,
    },
    Dodged {
        who: FighterId,
        by: FighterId,
    },
    Feinted {
        who: FighterId,
    },
    Pinned {
        who: FighterId,
        by: FighterId,
    },
    ShoveResisted {
        who: FighterId,
        by: FighterId,
    },
    Shot {
        who: FighterId,
        arcing: bool,
    },
    Routed {
        who: FighterId,
    },
    Rallied {
        who: FighterId,
    },
}

/// A blow on its way, worked out before any blow of the step has had an effect.
struct Blow {
    by: usize,
    on: usize,
    kind: AttackKind,
    force: Force,
    share: f32,
}

#[derive(Clone, Copy)]
enum Force {
    Guard(f32),
    Health {
        amount: f32,
        caught: Caught,
    },
    /// Pins. Guard, level and the numbers for damage play no part.
    Shove,
}

/// Moves every timed stance on by a step.
pub(crate) fn advance_stances(
    fighters: &mut [Fighter],
    commands: &[Command],
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    for f in fighters {
        f.shot_left = f.shot_left.saturating_sub(1);
        f.arc_left = f.arc_left.saturating_sub(1);
        f.lunge_left = f.lunge_left.saturating_sub(1);
        match f.stance {
            Stance::Ready | Stance::Guarding | Stance::Down | Stance::Drawing { .. } => {}
            Stance::WindUp { kind, elapsed } => {
                let held = command::of(commands, f.id).attack_held;
                wind_up(f, kind, elapsed.saturating_add(1), held, tuning, events);
            }
            Stance::Active { kind, left } => {
                f.stance = match left.saturating_sub(1) {
                    0 => {
                        f.lunge_swing = false;
                        recovery(recovery_steps(f, tuning, kind).saturating_add(f.recoil))
                    }
                    left => Stance::Active { kind, left },
                };
            }
            Stance::Recovery { left } => f.stance = recovery(left.saturating_sub(1)),
            Stance::Staggered { left } => {
                f.stance = match left.saturating_sub(1) {
                    0 => Stance::Ready,
                    left => Stance::Staggered { left },
                };
            }
            Stance::Dodging { dir, left } => {
                f.stance = match left.saturating_sub(1) {
                    0 => Stance::Ready,
                    left => Stance::Dodging { dir, left },
                };
            }
            Stance::Broken { left } => match left.saturating_sub(1) {
                0 => {
                    f.stance = Stance::Ready;
                    f.guard = max_guard(f, tuning) * tuning.guard_after_break;
                }
                left => f.stance = Stance::Broken { left },
            },
        }
    }
}

/// Carries a wind-up to `elapsed` steps: on to a heavy, into the swing, or neither.
fn wind_up(
    f: &mut Fighter,
    mut kind: AttackKind,
    elapsed: u16,
    held: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    // Holding on at a quick's wind-up end makes it a heavy.
    if kind == AttackKind::Quick
        && elapsed == f.stats.quick_windup
        && held
        && troop(f.troop).has_heavy
    {
        let difference = (tuning.heavy.stamina - tuning.quick.stamina).max(0.0)
            * tuning.orders.stamina_share(f.order_buff, f.squad_coherence);
        if f.stamina >= difference {
            pay(f, difference);
            kind = AttackKind::Heavy;
            events.push(Event::WindUpStarted { who: f.id, kind });
        }
    }
    let numbers = attack(tuning, kind);
    if elapsed < windup_steps(f, tuning, kind) {
        f.stance = Stance::WindUp { kind, elapsed };
    } else {
        f.stance = Stance::Active {
            kind,
            left: numbers.active,
        };
        f.struck.clear();
        f.slipped.clear();
        f.swing_primary = None;
        f.recoil = 0;
        events.push(Event::Swung { who: f.id, kind });
    }
}

/// Starts what each fighter's command asks for, where they are free to.
pub(crate) fn apply_commands(
    fighters: &mut [Fighter],
    commands: &[Command],
    tuning: &Tuning,
    terrain: Option<&crate::terrain::Terrain>,
    events: &mut Vec<Event>,
) {
    for at in 0..fighters.len() {
        // A compliant warrior's quick steps in as a lunge when the
        // enemy is just past reach; worked out before the mutable
        // borrow, applied by `start_attack`.
        let lunge = lunge_step(fighters, at, tuning);
        let f = &mut fighters[at];
        let command = command::of(commands, f.id);
        let new_guard = command.guard && !f.guard_was_held;
        f.guard_was_held = command.guard;
        if f.stance == Stance::Down {
            f.remembered = None;
            continue;
        }
        // A draw is re-aimed while it lasts; its kind does not change.
        if let Stance::Drawing { aim, .. } = &mut f.stance
            && command.aim != Vec2::ZERO
        {
            *aim = command.aim;
        }
        if new_guard
            && matches!(f.stance, Stance::WindUp { .. } | Stance::Drawing { .. })
            && raise_guard(f, tuning, events)
        {
            f.stance = Stance::Guarding;
            // The guard is newer than anything pressed during the wind-up.
            f.remembered = None;
            events.push(Event::Feinted { who: f.id });
        }
        // Both on one step: the dodge. The pinned cannot dodge.
        let pressed = if command.dodge_pressed && f.pinned_left == 0 {
            Some(Press::Dodge)
        } else if command.attack_pressed {
            Some(Press::Attack)
        } else if command.shove_pressed {
            Some(Press::Shove)
        } else {
            None
        };
        if matches!(f.stance, Stance::Ready | Stance::Guarding) {
            let remembered = f.remembered.take().map(|r| r.press);
            match pressed.or(remembered) {
                _ if command.shoot_pressed && troop(f.troop).has_bow => start_draw(f, command),
                Some(Press::Attack) => {
                    start_attack(f, AttackKind::Quick, tuning, terrain, events, lunge)
                }
                Some(Press::Dodge) => start_dodge(f, command.mv, tuning, events),
                Some(Press::Shove) => {
                    start_attack(f, AttackKind::Shove, tuning, terrain, events, None)
                }
                None => {}
            }
            if matches!(f.stance, Stance::Ready | Stance::Guarding) {
                f.stance = if command.guard {
                    if f.stance == Stance::Guarding || raise_guard(f, tuning, events) {
                        Stance::Guarding
                    } else {
                        Stance::Ready
                    }
                } else {
                    if f.stance == Stance::Guarding {
                        lower_guard(f, tuning);
                    }
                    Stance::Ready
                };
            }
        } else if let Some(press) = pressed {
            let left = tuning.press_memory_steps;
            f.remembered = (left > 0).then_some(Remembered { press, left });
        } else {
            f.remembered = f.remembered.and_then(|r| {
                let left = r.left.saturating_sub(1);
                (left > 0).then_some(Remembered { left, ..r })
            });
        }
    }
}

/// Lands every swing's blows, worked out first and applied together, reading brace
/// windows from the verb book: inside one a guard takes the brace share, no breath spent.
pub(crate) fn resolve_verbs(
    fighters: &mut [Fighter],
    book: VerbBook<'_>,
    tuning: &Tuning,
    terrain: Option<&crate::terrain::Terrain>,
    events: &mut Vec<Event>,
    buffers: &mut Buffers,
) {
    collect_blows(fighters, tuning, terrain, events, buffers);
    let blows = &mut buffers.blows;
    blows.sort_by_key(|blow| blow.on);
    // Guard, then body, then pins last, so no one is pinned who the blows felled.
    for apply in [apply_to_guard, apply_to_body, apply_pins] {
        for on_one in blows.chunk_by(|a, b| a.on == b.on) {
            apply(fighters, book, on_one, tuning, events);
        }
    }
}

/// Pins and knocks back one target for the first shove to reach them.
fn apply_pins(
    fighters: &mut [Fighter],
    book: VerbBook<'_>,
    blows: &[Blow],
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    if tuning.pin_steps == 0 {
        return;
    }
    for blow in blows {
        if !matches!(blow.force, Force::Shove) {
            continue;
        }
        let Some((by, from, ahead)) = fighters.get(blow.by).map(|f| (f.id, f.pos, f.facing)) else {
            continue;
        };
        let braced = book.braced(fighters, blow.on);
        let Some(target) = fighters.get_mut(blow.on) else {
            continue;
        };
        let who = target.id;
        if target.stance == Stance::Down {
            continue;
        }
        if braced || target.pinned_left > 0 || target.pin_immune_left > 0 {
            events.push(Event::ShoveResisted { who, by });
            continue;
        }
        target.pinned_left = tuning.pin_steps;
        // Straight away from the shover.
        let away = (target.pos - from).try_normalize().unwrap_or(ahead);
        let steps = tuning.knock_steps();
        target.knock = away * (tuning.knockback_distance / f32::from(steps));
        target.knock_left = steps;
        // A dodge under way stops.
        if matches!(target.stance, Stance::Dodging { .. }) {
            target.stance = Stance::Ready;
        }
        target.remembered = target.remembered.filter(|r| r.press != Press::Dodge);
        events.push(Event::Pinned { who, by });
    }
}

/// Moves every pin, and the rest that follows it, on by a step.
pub(crate) fn advance_pins(fighters: &mut [Fighter], tuning: &Tuning) {
    for f in fighters {
        if f.pinned_left > 0 {
            f.pinned_left -= 1;
            if f.pinned_left == 0 {
                f.pin_immune_left = tuning.pin_immune_steps;
            }
        } else {
            f.pin_immune_left = f.pin_immune_left.saturating_sub(1);
        }
    }
}

/// Lists blows fill afresh each step, allocated once a fight.
#[derive(Default)]
pub(crate) struct Buffers {
    grid: Grid,
    near: Vec<(FighterId, Vec2)>,
    blows: Vec<Blow>,
    targets: Vec<(f32, usize)>,
    struck: Vec<FighterId>,
    slipped: Vec<FighterId>,
}

/// The blows of this step. Notes on each attacker who their swing has now reached.
fn collect_blows(
    fighters: &mut [Fighter],
    tuning: &Tuning,
    terrain: Option<&crate::terrain::Terrain>,
    events: &mut Vec<Event>,
    buffers: &mut Buffers,
) {
    let Buffers {
        grid,
        near,
        blows,
        targets,
        struck,
        slipped,
    } = buffers;
    blows.clear();
    if !fighters
        .iter()
        .any(|f| matches!(f.stance, Stance::Active { .. }))
    {
        return;
    }
    let reach = tuning.quick.reach.max(tuning.heavy.reach);
    let longest = reach.max(tuning.shove.reach) + tuning.body_radius;
    grid.rebuild(fighters, longest);
    for by in 0..fighters.len() {
        let Some(attacker) = fighters.get(by) else {
            continue;
        };
        let Stance::Active { kind, .. } = attacker.stance else {
            continue;
        };
        let numbers = attack(tuning, kind);
        let (splash_share, splash_radius, splash_max) = splash(attacker, tuning, kind);
        let mut room = usize::from(splash_max).saturating_sub(attacker.struck.len());
        // Splash is measured from the primary already struck.
        let mut primary_at = attacker
            .swing_primary
            .and_then(|id| fighters.get(usize::try_from(id.0).ok()?))
            .map(|f| f.pos);
        grid.within(attacker.pos, numbers.reach + tuning.body_radius, near);
        targets.clear();
        targets.extend(near.iter().filter_map(|&(id, _)| {
            let on = usize::try_from(id.0).ok()?;
            let target = fighters.get(on)?;
            let fresh = !attacker.struck.contains(&id) && !attacker.slipped.contains(&id);
            // No blow crosses a high wall or building; a low wall is fought over.
            let reached = target.side != attacker.side
                && within_arc(attacker.pos, attacker.facing, target.pos, numbers.arc_deg)
                && terrain
                    .is_none_or(|t| !t.melee_blocked(attacker.pos, target.pos, &tuning.terrain));
            (fresh && reached).then(|| (attacker.pos.distance(target.pos), on))
        }));
        // Nearest first. The sort is stable and ids arrive ascending, which breaks ties.
        targets.sort_by(|a, b| a.0.total_cmp(&b.0));
        struck.clear();
        slipped.clear();
        let mut new_primary = None;
        for &(_, on) in targets.iter() {
            if room == 0 {
                break;
            }
            let Some(target) = fighters.get(on) else {
                continue;
            };
            if dodged(target, tuning) {
                slipped.push(target.id);
                events.push(Event::Dodged {
                    who: target.id,
                    by: attacker.id,
                });
                continue;
            }
            // Beyond the primary, only those near it splash.
            let share = match primary_at {
                None => 1.0,
                Some(at) if target.pos.distance(at) <= splash_radius => splash_share,
                Some(_) => continue,
            };
            room -= 1;
            if primary_at.is_none() {
                primary_at = Some(target.pos);
                new_primary = Some(target.id);
            }
            struck.push(target.id);
            blows.push(Blow {
                by,
                on,
                kind,
                share,
                force: match kind {
                    AttackKind::Quick | AttackKind::Heavy => {
                        force(attacker, target, kind, share, tuning)
                    }
                    AttackKind::Shove | AttackKind::Arrow => Force::Shove,
                },
            });
        }
        if let Some(attacker) = fighters.get_mut(by) {
            if new_primary.is_some() {
                attacker.swing_primary = new_primary;
            }
            attacker.struck.append(struck);
            attacker.slipped.append(slipped);
        }
    }
}

/// What a blow does to this target: drains the guard, or hurts.
fn force(
    attacker: &Fighter,
    target: &Fighter,
    kind: AttackKind,
    share: f32,
    tuning: &Tuning,
) -> Force {
    let in_front = within_arc(
        target.pos,
        target.facing,
        attacker.pos,
        guard_arc(target, tuning),
    );
    // The derived sheet carries class, level, tuning, abilities, gear.
    let (health, guard) = match kind {
        AttackKind::Quick => (
            attacker.stats.quick_health_damage,
            attacker.stats.quick_guard_damage,
        ),
        AttackKind::Heavy => (
            attacker.stats.heavy_health_damage,
            attacker.stats.heavy_guard_damage,
        ),
        AttackKind::Shove | AttackKind::Arrow => (0.0, 0.0),
    };
    // Orders-reward: a compliant attacker's basic actions hit
    // harder, more so at full squad coherence; a lunge swing
    // harder still.
    let lunge = if attacker.lunge_swing {
        tuning.orders.warrior_lunge_damage_mult
    } else {
        1.0
    };
    let health = health
        * tuning
            .orders
            .damage_mult(attacker.order_buff, attacker.squad_coherence)
        * lunge;
    let guard = guard
        * tuning
            .orders
            .guard_damage_mult(attacker.order_buff, attacker.squad_coherence)
        * lunge;
    if target.stance == Stance::Guarding && in_front {
        return Force::Guard(guard * share);
    }
    let caught = match target.stance {
        Stance::WindUp { kind, .. } => Caught::WindingUp(kind),
        Stance::Active { .. } => Caught::Swinging,
        Stance::Recovery { .. } => Caught::Recovering,
        Stance::Staggered { .. } => Caught::Staggered,
        Stance::Dodging { .. } => Caught::DodgingLate,
        Stance::Drawing { .. } => Caught::WindingUp(AttackKind::Arrow),
        Stance::Broken { .. } => Caught::GuardBroken,
        Stance::Ready | Stance::Guarding | Stance::Down if in_front => Caught::Open,
        Stance::Ready | Stance::Guarding | Stance::Down => Caught::FromBehind,
    };
    let broken = match target.stance {
        Stance::Broken { .. } => tuning.broken_damage_mult,
        Stance::Ready
        | Stance::Guarding
        | Stance::WindUp { .. }
        | Stance::Active { .. }
        | Stance::Recovery { .. }
        | Stance::Staggered { .. }
        | Stance::Dodging { .. }
        | Stance::Drawing { .. }
        | Stance::Down => 1.0,
    };
    Force::Health {
        amount: health * share * broken,
        caught,
    }
}

/// Drains one target's guard, and gives recoil to those whose blows it held.
fn apply_to_guard(
    fighters: &mut [Fighter],
    book: VerbBook<'_>,
    blows: &[Blow],
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let guarded = || {
        blows.iter().filter_map(|b| match b.force {
            Force::Guard(lost) => Some((b, lost)),
            Force::Health { .. } | Force::Shove => None,
        })
    };
    let braced = blows.first().is_some_and(|b| book.braced(fighters, b.on));
    // Shield-wall unlock: a compliant shield in a locked wall takes
    // the wall share instead of the whole blow. A brace inside its
    // window is still the better share; they do not multiply.
    let wall = blows.first().is_some_and(|b| {
        fighters.get(b.on).is_some_and(|t| {
            t.order_buff
                && t.shield_wall_locked
                && troop(t.troop).guard_stops_arrows
                && t.stance == Stance::Guarding
        })
    });
    let guard_share = if braced {
        book.rows.brace_guard_share
    } else if wall {
        tuning.orders.shield_wall_guard_share
    } else {
        1.0
    };
    let total: f32 = guarded().map(|(_, lost)| lost).sum::<f32>() * guard_share;
    let Some(breaker) = largest(guarded()) else {
        return;
    };
    let Some(target) = fighters.get_mut(breaker.on) else {
        return;
    };
    let who = target.id;
    // Stopping a blow costs breath by kind, one charge per blow; a
    // shield's timed intercept pays half, M4's cost stands if off.
    let timed = troop(target.troop).guard_stops_arrows && timed_intercept(target, tuning);
    let universal = tuning.blocked_quick_stamina > 0.0 || tuning.blocked_heavy_stamina > 0.0;
    let shield = troop(target.troop).guard_stops_arrows;
    let cost_of = |blow: &Blow| {
        if universal {
            let base = match blow.kind {
                AttackKind::Quick => tuning.blocked_quick_stamina,
                AttackKind::Heavy => tuning.blocked_heavy_stamina,
                AttackKind::Shove | AttackKind::Arrow => 0.0,
            };
            base * blow.share * if timed { 0.5 } else { 1.0 }
        } else if shield && !timed {
            tuning.guard_block_stamina
                * match blow.kind {
                    AttackKind::Heavy => 1.0,
                    AttackKind::Quick => 0.5,
                    AttackKind::Shove | AttackKind::Arrow => 0.0,
                }
        } else {
            0.0
        }
    };
    let cost: f32 = guarded().map(|(blow, _)| cost_of(blow)).sum::<f32>()
        * if braced {
            0.0
        } else if wall {
            tuning.orders.shield_wall_stamina_share
        } else {
            1.0
        };
    // Too little breath left breaks the guard, points or no points.
    let paid = cost.min(target.stamina);
    let breath_broke = universal && cost > target.stamina;
    if cost > 0.0 {
        target.stamina -= paid;
        target.since_stamina_use = 0;
        target.breath_broke = breath_broke;
    }
    let broke = total >= target.guard || breath_broke;
    target.guard = (target.guard - total).max(0.0);
    target.since_guard_hit = 0;
    for (blow, guard_lost) in guarded() {
        let Some(attacker) = fighters.get_mut(blow.by) else {
            continue;
        };
        let by = attacker.id;
        if broke && blow.by == breaker.by {
            events.push(Event::GuardBroke { who, by });
        } else {
            events.push(Event::Blocked {
                who,
                by,
                kind: blow.kind,
                guard_lost: guard_lost * guard_share,
                // This blow's share of what was actually paid.
                stamina_lost: if cost > 0.0 {
                    cost_of(blow) * paid / cost
                } else {
                    0.0
                },
            });
        }
        // A guard that gives way holds no one's weapon.
        if !broke {
            attacker.recoil = attacker.recoil.max(attack(tuning, blow.kind).block_recoil);
        }
    }
}

/// Takes one target's health, and decides what stance the step's blows leave them in.
fn apply_to_body(
    fighters: &mut [Fighter],
    book: VerbBook<'_>,
    blows: &[Blow],
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let Some(on) = blows.first().map(|b| b.on) else {
        return;
    };
    let Some(target) = fighters.get(on) else {
        return;
    };
    let who = target.id;
    let committed = committed_steps(target, tuning);
    let heavy_hit = max_health(target, tuning) * tuning.stagger_threshold;
    let heavy_block = max_guard(target, tuning) * tuning.stagger_threshold;
    // Pass one has already drained the guard, so an empty one here broke this step.
    let mut broke = false;
    let mut knocked = 0;
    let mut damage = 0.0;
    let mut hurts = Vec::new();
    for blow in blows {
        match blow.force {
            Force::Shove => {}
            Force::Guard(lost) => {
                broke |= target.guard <= 0.0 || target.breath_broke;
                let stagger = attack(tuning, blow.kind).block_stagger;
                let braced = book.braced(fighters, on);
                if !braced && stagger > 0 && lost >= heavy_block {
                    knocked = knocked.max(stagger.max(committed));
                }
            }
            Force::Health { amount, caught } => {
                damage += amount;
                if amount >= heavy_hit {
                    knocked = knocked.max(tuning.stagger_steps.max(committed));
                }
                let Some(by) = fighters.get(blow.by).map(|f| f.id) else {
                    continue;
                };
                events.push(Event::Hurt {
                    who,
                    by,
                    kind: blow.kind,
                    amount,
                    caught,
                });
                hurts.push(((blow, by, caught), amount));
            }
        }
    }
    let felled_by = largest(hurts.into_iter());
    let Some(target) = fighters.get_mut(on) else {
        return;
    };
    target.breath_broke = false;
    target.health = (target.health - damage).max(0.0);
    if let Some(&(blow, by, caught)) = felled_by.as_ref()
        && target.health <= 0.0
    {
        target.stance = Stance::Down;
        target.remembered = None;
        target.pinned_left = 0;
        events.push(Event::Fell {
            who,
            by,
            kind: blow.kind,
            caught,
        });
    } else if broke {
        target.stance = Stance::Broken {
            left: tuning.broken_steps,
        };
    } else if knocked > 0 && !matches!(target.stance, Stance::Broken { .. }) {
        target.stance = Stance::Staggered { left: knocked };
        events.push(Event::Staggered { who });
    }
}

/// The one with the most damage. Of equals the first, which has the lowest id.
fn largest<T>(blows: impl Iterator<Item = (T, f32)>) -> Option<T> {
    blows
        .reduce(|best, next| {
            if next.1.total_cmp(&best.1).is_gt() {
                next
            } else {
                best
            }
        })
        .map(|(blow, _)| blow)
}

fn attack(tuning: &Tuning, kind: AttackKind) -> &AttackTuning {
    match kind {
        AttackKind::Quick => &tuning.quick,
        AttackKind::Heavy => &tuning.heavy,
        AttackKind::Shove | AttackKind::Arrow => &tuning.shove,
    }
}

pub(crate) fn guard_arc(f: &Fighter, _tuning: &Tuning) -> f32 {
    f.stats.guard_arc_deg
}

/// Windup steps of one attack: derived, or the tuning's for a shove.
fn windup_steps(f: &Fighter, tuning: &Tuning, kind: AttackKind) -> u16 {
    match kind {
        AttackKind::Quick => f.stats.quick_windup,
        AttackKind::Heavy => f.stats.heavy_windup,
        AttackKind::Shove | AttackKind::Arrow => tuning.shove.windup,
    }
}

fn recovery_steps(f: &Fighter, tuning: &Tuning, kind: AttackKind) -> u16 {
    match kind {
        AttackKind::Quick => f.stats.quick_recovery,
        AttackKind::Heavy => f.stats.heavy_recovery,
        AttackKind::Shove | AttackKind::Arrow => tuning.shove.recovery,
    }
}

/// Splash share, radius and cap of one attack.
fn splash(f: &Fighter, tuning: &Tuning, kind: AttackKind) -> (f32, f32, u16) {
    match kind {
        AttackKind::Quick => (
            f.stats.quick_splash_share,
            f.stats.quick_splash_radius,
            f.stats.quick_splash_max_targets,
        ),
        AttackKind::Heavy => (
            f.stats.heavy_splash_share,
            f.stats.heavy_splash_radius,
            f.stats.heavy_splash_max_targets,
        ),
        // A shove pins one, as it always has.
        AttackKind::Shove | AttackKind::Arrow => (1.0, 99.0, tuning.shove.max_targets),
    }
}

fn start_draw(f: &mut Fighter, command: Command) {
    if !troop(f.troop).has_bow {
        return;
    }
    if f.arrows_left == 0 || f.shot_left > 0 {
        return;
    }
    // The arc cooldown holds arcing draws only; a direct shot is
    // always available, which is the choice the price is steering.
    if command.arcing && f.arc_left > 0 {
        return;
    }
    f.stance = Stance::Drawing {
        left: f.stats.draw_steps,
        arcing: command.arcing,
        aim: command.aim,
        drawn: 0,
        held: 0,
    };
}

fn recovery(left: u16) -> Stance {
    if left == 0 {
        Stance::Ready
    } else {
        Stance::Recovery { left }
    }
}

pub(crate) fn max_health(f: &Fighter, _tuning: &Tuning) -> f32 {
    f.stats.max_health
}

pub(crate) fn max_guard(f: &Fighter, _tuning: &Tuning) -> f32 {
    f.stats.max_guard
}

/// Steps of what `f` cannot take back.
fn committed_steps(f: &Fighter, tuning: &Tuning) -> u16 {
    match f.stance {
        // A wind-up is not committed: guard can cancel it.
        Stance::Ready
        | Stance::Guarding
        | Stance::WindUp { .. }
        | Stance::Dodging { .. }
        | Stance::Drawing { .. }
        | Stance::Broken { .. }
        | Stance::Down => 0,
        Stance::Active { kind, left } => left
            .saturating_add(recovery_steps(f, tuning, kind))
            .saturating_add(f.recoil),
        Stance::Recovery { left } | Stance::Staggered { left } => left,
    }
}

/// Whether `point` lies within the arc centred on `f`'s facing.
pub(crate) fn within_arc(pos: Vec2, facing: Vec2, point: Vec2, arc_deg: f32) -> bool {
    // Someone on the very same spot is in front.
    let Some(toward) = (point - pos).try_normalize() else {
        return true;
    };
    let angle = maths::atan2(facing.perp_dot(toward), facing.dot(toward)).abs();
    angle <= arc_deg.to_radians() * 0.5 + 1e-4
}

pub(crate) fn dodged(f: &Fighter, tuning: &Tuning) -> bool {
    match f.stance {
        Stance::Dodging { left, .. } => {
            tuning.dodge_steps.saturating_sub(left) < tuning.dodge_safe_steps
        }
        Stance::Ready
        | Stance::Guarding
        | Stance::WindUp { .. }
        | Stance::Active { .. }
        | Stance::Recovery { .. }
        | Stance::Staggered { .. }
        | Stance::Drawing { .. }
        | Stance::Broken { .. }
        | Stance::Down => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::by_name;
    use crate::troops::TroopKind;
    use crate::world::World;

    /// A warrior's quick swing lands on a guarding shield, braced or not.
    fn swing_at_shield(braced: bool) -> (f32, f32) {
        let scenario = by_name("duel").expect("scenario");
        let mut world = World::new(&scenario, Tuning::default(), 7);
        world.fighters[0].pos = Vec2::ZERO;
        world.fighters[0].facing = Vec2::X;
        world.fighters[0].stance = Stance::Active {
            kind: AttackKind::Quick,
            left: 3,
        };
        world.fighters[1].troop = TroopKind::Shield;
        world.fighters[1].pos = Vec2::new(1.2, 0.0);
        world.fighters[1].facing = Vec2::NEG_X;
        world.fighters[1].stance = Stance::Guarding;
        world.fighters[1].guard = 150.0;
        world.fighters[1].guard_age = 100;
        let mut states = vec![VerbState::default(); 2];
        if braced {
            states[1].brace_left = 5;
        }
        let tuning = Tuning::default();
        let mut events = Vec::new();
        let mut buffers = Buffers::default();
        let rows = VerbTuning::default();
        let book = VerbBook {
            states: &states,
            rows: &rows,
        };
        resolve_verbs(
            &mut world.fighters,
            book,
            &tuning,
            None,
            &mut events,
            &mut buffers,
        );
        (world.fighters[1].guard, world.fighters[1].stamina)
    }

    #[test]
    fn a_swing_does_not_cross_a_high_wall_or_building() {
        // Attacker and target two metres apart with one 1 m tile
        // between them: inside heavy reach, so only the tile can
        // save the target. A low wall is fought over; a high wall
        // or building stops the blow outright.
        for (kind, lands) in [
            (None, true),
            (Some(crate::terrain::TerrainKind::LowWall), true),
            (Some(crate::terrain::TerrainKind::HighWall), false),
            (Some(crate::terrain::TerrainKind::Building), false),
            (Some(crate::terrain::TerrainKind::CavernWall), false),
        ] {
            let scenario = by_name("duel").expect("scenario");
            let mut world = World::new(&scenario, Tuning::default(), 7);
            let mut terrain =
                crate::terrain::Terrain::new(1.0, 20, 20, crate::terrain::TerrainKind::Grass);
            if let Some(kind) = kind {
                assert!(terrain.set_tile(10, 10, kind));
            }
            world.terrain = Some(terrain);
            world.fighters[0].pos = Vec2::new(-0.5, 0.5);
            world.fighters[0].facing = Vec2::X;
            world.fighters[0].stance = Stance::Active {
                kind: AttackKind::Heavy,
                left: 3,
            };
            world.fighters[1].pos = Vec2::new(1.5, 0.5);
            world.fighters[1].facing = Vec2::NEG_X;
            world.fighters[1].stance = Stance::Ready;
            let health = world.fighters[1].health;
            let mut events = Vec::new();
            world.step(&[Command::default(), Command::default()], &mut events);
            assert_eq!(
                world.fighters[1].health < health,
                lands,
                "{kind:?}: health {} -> {}",
                health,
                world.fighters[1].health
            );
        }
    }

    #[test]
    fn a_brace_inside_its_window_halves_a_swing_and_costs_no_breath() {
        assert_eq!(swing_at_shield(true), (150.0 - 12.5, 100.0));
        // Outside the window the same swing is the swing it always was:
        // full guard damage, and stopping it costs breath.
        assert_eq!(swing_at_shield(false), (150.0 - 25.0, 95.0));
    }
}
