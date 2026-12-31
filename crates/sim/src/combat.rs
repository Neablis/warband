//! Attacks, guard, dodge and stamina.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::bodies::Grid;
use crate::command::{self, Command};
use crate::fighter::{AttackKind, Fighter, FighterId, Press, Remembered, Stance};
use crate::maths;
use crate::troops::troop;
use crate::tuning::{AttackTuning, Tuning};
use crate::world::STEPS_PER_SECOND;

/// What a target was doing when a blow landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Caught {
    /// Free to act, and hit from the front.
    Open,
    /// Free to act, and hit from outside the arc a guard covers.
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
    /// A shove connected with one who cannot be pinned again yet.
    ShoveResisted {
        who: FighterId,
        by: FighterId,
    },
    /// An arrow left the bow.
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
    /// Indices into the fighters.
    by: usize,
    on: usize,
    kind: AttackKind,
    force: Force,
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
        match f.stance {
            Stance::Ready | Stance::Guarding | Stance::Down | Stance::Drawing { .. } => {}
            Stance::WindUp { kind, elapsed } => {
                let held = command::of(commands, f.id).attack_held;
                wind_up(f, kind, elapsed.saturating_add(1), held, tuning, events);
            }
            Stance::Active { kind, left } => {
                f.stance = match left.saturating_sub(1) {
                    0 => recovery(recovery_steps(f, tuning, kind).saturating_add(f.recoil)),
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
    // Holding on at the end of a quick's wind-up makes it a heavy, so a quick is never delayed.
    if kind == AttackKind::Quick
        && elapsed == f.stats.quick_windup
        && held
        && troop(f.troop).heavy.is_some()
    {
        let difference = (tuning.heavy.stamina - tuning.quick.stamina).max(0.0);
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
    events: &mut Vec<Event>,
) {
    for f in fighters {
        let command = command::of(commands, f.id);
        let new_guard = command.guard && !f.guard_was_held;
        f.guard_was_held = command.guard;
        if f.stance == Stance::Down {
            f.remembered = None;
            continue;
        }
        // A draw is re-aimed while it lasts: tracking a moving target is
        // the archer's job, player and AI alike. The shot kind is chosen
        // when the draw starts and does not change under it.
        if let Stance::Drawing {
            left,
            arcing,
            drawn,
            held,
            ..
        } = f.stance
            && command.aim != Vec2::ZERO
        {
            f.stance = Stance::Drawing {
                left,
                arcing,
                aim: command.aim,
                drawn,
                held,
            };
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
        // Both on one step: the dodge, which is the safer mistake. The pinned cannot
        // dodge, and a press for one is lost.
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
                _ if command.shoot_pressed && troop(f.troop).bow.is_some() => {
                    start_draw(f, command)
                }
                Some(Press::Attack) => start_attack(f, AttackKind::Quick, tuning, events),
                Some(Press::Dodge) => start_dodge(f, command.mv, tuning, events),
                Some(Press::Shove) => start_attack(f, AttackKind::Shove, tuning, events),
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

/// Starts a quick or a shove. A heavy is only ever a quick held on.
fn start_attack(f: &mut Fighter, kind: AttackKind, tuning: &Tuning, events: &mut Vec<Event>) {
    let cost = attack(tuning, kind).stamina;
    if f.stamina < cost {
        events.push(Event::TooTired { who: f.id });
        return;
    }
    pay(f, cost);
    f.stance = Stance::WindUp { kind, elapsed: 0 };
    events.push(Event::WindUpStarted { who: f.id, kind });
}

fn start_dodge(f: &mut Fighter, mv: Vec2, tuning: &Tuning, events: &mut Vec<Event>) {
    if f.stamina < tuning.dodge_stamina {
        events.push(Event::TooTired { who: f.id });
        return;
    }
    pay(f, tuning.dodge_stamina);
    f.stance = Stance::Dodging {
        dir: mv.try_normalize().unwrap_or(-f.facing),
        left: tuning.dodge_steps,
    };
}

fn pay(f: &mut Fighter, stamina: f32) {
    f.stamina -= stamina;
    f.since_stamina_use = 0;
}

/// Raising the guard is a commitment: it costs stamina, double inside the
/// recovery window after lowering, so spam is dearer than timing. False
/// when too tired to raise at all.
fn raise_guard(f: &mut Fighter, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    // The heavy shield is the commitment; a warrior's guard is lighter.
    let weight = if troop(f.troop).guard_stops_arrows {
        1.0
    } else {
        0.0
    };
    let cost =
        tuning.guard_raise_stamina * weight * if f.guard_cooldown_left > 0 { 2.0 } else { 1.0 };
    if f.stamina < cost {
        events.push(Event::TooTired { who: f.id });
        return false;
    }
    if cost > 0.0 {
        pay(f, cost);
    }
    f.guard_age = 0;
    true
}

fn lower_guard(f: &mut Fighter, tuning: &Tuning) {
    f.guard_age = 0;
    f.guard_cooldown_left = tuning.guard_recovery_steps;
}

/// A block inside the perfect window is a timed intercept.
pub(crate) fn timed_intercept(f: &Fighter, tuning: &Tuning) -> bool {
    f.stance == Stance::Guarding && f.guard_age <= tuning.guard_perfect_steps
}

/// Lands every swing's blows. All are worked out first and applied together, so
/// that the order of the list favours no one.
pub(crate) fn resolve_hits(
    fighters: &mut [Fighter],
    tuning: &Tuning,
    events: &mut Vec<Event>,
    buffers: &mut Buffers,
) {
    collect_blows(fighters, tuning, events, buffers);
    let blows = &mut buffers.blows;
    // Stable, so each target's blows stay in the order of their attackers' ids.
    blows.sort_by_key(|blow| blow.on);
    // Every recoil is in before anyone is staggered, since a stagger counts it.
    for on_one in blows.chunk_by(|a, b| a.on == b.on) {
        apply_to_guard(fighters, on_one, tuning, events);
    }
    for on_one in blows.chunk_by(|a, b| a.on == b.on) {
        apply_to_body(fighters, on_one, tuning, events);
    }
    // Last, so that no one is pinned who the step's blows have felled.
    for on_one in blows.chunk_by(|a, b| a.on == b.on) {
        apply_pins(fighters, on_one, tuning, events);
    }
}

/// Pins and knocks back one target for the first shove to reach them, and reports the
/// rest as resisted.
fn apply_pins(fighters: &mut [Fighter], blows: &[Blow], tuning: &Tuning, events: &mut Vec<Event>) {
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
        let Some(target) = fighters.get_mut(blow.on) else {
            continue;
        };
        let who = target.id;
        if target.stance == Stance::Down {
            continue;
        }
        if target.pinned_left > 0 || target.pin_immune_left > 0 {
            events.push(Event::ShoveResisted { who, by });
            continue;
        }
        target.pinned_left = tuning.pin_steps;
        // Straight away from the shover. From the very same spot, the way it faces.
        let away = (target.pos - from).try_normalize().unwrap_or(ahead);
        let steps = tuning.knock_steps();
        target.knock = away * (tuning.knockback_distance / f32::from(steps));
        target.knock_left = steps;
        // A dodge under way stops, and one waiting its turn is forgotten.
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

/// Lists that finding and landing blows fill afresh each step, kept so that they
/// are allocated once a fight rather than once a step.
#[derive(Default)]
pub(crate) struct Buffers {
    grid: Grid,
    near: Vec<(FighterId, Vec2)>,
    blows: Vec<Blow>,
    /// Those one swing may reach: how far off, and their index.
    targets: Vec<(f32, usize)>,
    struck: Vec<FighterId>,
    slipped: Vec<FighterId>,
}

/// The blows of this step. Notes on each attacker who their swing has now reached.
fn collect_blows(
    fighters: &mut [Fighter],
    tuning: &Tuning,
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
        // Where splash is measured from: the primary already struck, if
        // the swing connected on an earlier step.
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
            let reached = target.side != attacker.side
                && within_arc(attacker.pos, attacker.facing, target.pos, numbers.arc_deg);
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
            // Beyond the primary, only those near the primary splash.
            // One too far is passed over, not spent: a later step of the
            // swing may still reach them as the primary's neighbour.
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
    // The derived sheet already carries class, level, tuning, abilities
    // and gear; `share` is 1 for the primary and the splash share beyond.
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
    let total: f32 = guarded().map(|(_, lost)| lost).sum();
    let Some(breaker) = largest(guarded()) else {
        return;
    };
    let Some(target) = fighters.get_mut(breaker.on) else {
        return;
    };
    let who = target.id;
    let broke = total >= target.guard;
    target.guard = (target.guard - total).max(0.0);
    target.since_guard_hit = 0;
    if !timed_intercept(target, tuning) && troop(target.troop).guard_stops_arrows {
        let cost = tuning.guard_block_stamina
            * guarded()
                .filter(|(b, _)| b.kind == AttackKind::Heavy)
                .count() as f32
            + tuning.guard_block_stamina
                * 0.5
                * guarded()
                    .filter(|(b, _)| b.kind == AttackKind::Quick)
                    .count() as f32;
        target.stamina = (target.stamina - cost).max(0.0);
        if cost > 0.0 {
            target.since_stamina_use = 0;
        }
    }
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
                guard_lost,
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
                broke |= target.guard <= 0.0;
                let stagger = attack(tuning, blow.kind).block_stagger;
                if stagger > 0 && lost >= heavy_block {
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

/// Returns guard and stamina to those who have gone long enough without using them.
pub(crate) fn regenerate(fighters: &mut [Fighter], tuning: &Tuning, events: &mut Vec<Event>) {
    let seconds = 1.0 / f32::from(STEPS_PER_SECOND);
    for f in fighters {
        if f.stance == Stance::Guarding {
            f.guard_age = f.guard_age.saturating_add(1);
            let drain = tuning.guard_hold_drain
                * seconds
                * if troop(f.troop).guard_stops_arrows {
                    1.0
                } else {
                    0.0
                };
            if drain > 0.0 {
                f.stamina -= drain;
                f.since_stamina_use = 0;
                if f.stamina <= 0.0 {
                    f.stamina = 0.0;
                    f.stance = Stance::Staggered {
                        left: tuning.guard_exhausted_steps,
                    };
                    lower_guard(f, tuning);
                    events.push(Event::TooTired { who: f.id });
                    events.push(Event::Staggered { who: f.id });
                }
            }
        } else {
            f.guard_age = 0;
            f.guard_cooldown_left = f.guard_cooldown_left.saturating_sub(1);
        }
        let (guard_rate, stamina_rate) = match f.stance {
            Stance::Guarding => (
                0.0,
                if troop(f.troop).guard_stops_arrows {
                    0.0
                } else {
                    0.5
                },
            ),
            Stance::Broken { .. } => (0.0, 1.0),
            Stance::Down => (0.0, 0.0),
            Stance::Ready
            | Stance::WindUp { .. }
            | Stance::Active { .. }
            | Stance::Recovery { .. }
            | Stance::Staggered { .. }
            | Stance::Drawing { .. }
            | Stance::Dodging { .. } => (1.0, 1.0),
        };
        if guard_rate > 0.0 && f.since_guard_hit >= tuning.guard_regen_delay {
            let gain = tuning.guard_regen * guard_rate * seconds;
            f.guard = (f.guard + gain).min(max_guard(f, tuning));
        }
        if stamina_rate > 0.0 && f.since_stamina_use >= tuning.stamina_regen_delay {
            let gain = tuning.stamina_regen * stamina_rate * seconds;
            f.stamina = (f.stamina + gain).min(f.stats.max_stamina);
        }
        f.since_guard_hit = f.since_guard_hit.saturating_add(1);
        f.since_stamina_use = f.since_stamina_use.saturating_add(1);
    }
}

fn attack(tuning: &Tuning, kind: AttackKind) -> &AttackTuning {
    match kind {
        AttackKind::Quick => &tuning.quick,
        AttackKind::Heavy => &tuning.heavy,
        AttackKind::Shove | AttackKind::Arrow => &tuning.shove,
    }
}

/// The arc this fighter's guard covers: their type's, scaled with the tuning's.
pub(crate) fn guard_arc(f: &Fighter, _tuning: &Tuning) -> f32 {
    f.stats.guard_arc_deg
}

/// Windup and recovery steps of one attack for this fighter: derived for
/// quick and heavy, the tuning's for a shove.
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

/// Splash share, radius and target cap of one attack for this fighter.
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
    let Some(_bow) = troop(f.troop).bow else {
        return;
    };
    if f.arrows_left == 0 || f.shot_left > 0 {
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

fn max_guard(f: &Fighter, _tuning: &Tuning) -> f32 {
    f.stats.max_guard
}

/// Steps of what `f` cannot take back. A stagger never ends before these would have.
fn committed_steps(f: &Fighter, tuning: &Tuning) -> u16 {
    match f.stance {
        // A wind-up is not committed, since guard can cancel it: a hit loses the attack.
        // A broken fighter stays broken whatever hits them.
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

/// Whether `point` lies within the arc of `arc_deg` degrees centred on `f`'s facing.
pub(crate) fn within_arc(pos: Vec2, facing: Vec2, point: Vec2, arc_deg: f32) -> bool {
    // Someone on the very same spot is in front.
    let Some(toward) = (point - pos).try_normalize() else {
        return true;
    };
    let angle = maths::atan2(facing.perp_dot(toward), facing.dot(toward)).abs();
    angle <= arc_deg.to_radians() * 0.5 + 1e-4
}

/// Whether `f` is in the part of a dodge that avoids blows.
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
