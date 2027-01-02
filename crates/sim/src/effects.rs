//! The skill engine: what skills do in the middle of a fight, out of the
//! triggers, conditions and changes the book is written in. [`refresh`] runs at
//! the start of a step and [`react`] on what happened in it. Combat, pins and
//! breath read the [`LiveSheet`] and the derived sheet, never a skill.
//! Each fighter's effects touch only that fighter, and no skill is named here.

use std::hash::{Hash, Hasher};

use crate::combat::Event;
use crate::fighter::{AttackKind, Fighter, FighterId, Stance};
use crate::library::{
    Against, Change, Condition, Effect, Limit, LiveShare, LiveSheet, NextBlow, Pool, SkillBook,
    SkillId, To, Trigger,
};
use crate::skills::usable;
use crate::stats::StatModifier;
use crate::troops::TroopKind;

/// What one fighter's effects remember from one step to the next. Empty until
/// a skill first acts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    tallies: Vec<Tally>,
    /// What the swing under way took from the next blow it was given.
    swing_guard: Option<f32>,
    swing_pin: Option<u16>,
}

/// One limited trigger that has fired.
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
struct Tally {
    skill: SkillId,
    /// The effect's place in the skill's list.
    effect: usize,
    /// Times it has acted in the row under way.
    count: u16,
    /// Steps until the row is over, or until what it did lapses.
    left: u16,
}

impl Memory {
    /// What the swing under way multiplies its guard damage by.
    pub(crate) fn swing_guard(&self) -> f32 {
        self.swing_guard.unwrap_or(1.0)
    }

    /// Steps the shove under way pins for, where it is not the usual.
    pub(crate) fn swing_pin(&self) -> Option<u16> {
        self.swing_pin
    }
}

impl Hash for Memory {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let Memory {
            tallies,
            swing_guard,
            swing_pin,
        } = self;
        (tallies, swing_guard.map(f32::to_bits), swing_pin).hash(state);
    }
}

/// The sheet modifiers of the skills that work with this weapon: their
/// `Always(Stat)` effects.
pub(crate) fn always<'a>(
    book: &'a SkillBook,
    skills: &'a [SkillId],
    gear: TroopKind,
) -> impl Iterator<Item = StatModifier> + 'a {
    effects_of(book, skills, gear).filter_map(|(_, _, effect)| match effect {
        Effect::Always(Change::Stat(modifier)) => Some(*modifier),
        _ => None,
    })
}

/// Every effect of every skill that works with this weapon, in the order the
/// skills are listed.
fn effects_of<'a>(
    book: &'a SkillBook,
    skills: &'a [SkillId],
    gear: TroopKind,
) -> impl Iterator<Item = (SkillId, usize, &'a Effect)> {
    skills
        .iter()
        .filter(move |&&id| usable(book, id, gear))
        .filter_map(|&id| book.get(id).map(|row| (id, row)))
        .flat_map(|(id, row)| {
            row.effects
                .iter()
                .enumerate()
                .map(move |(at, effect)| (id, at, effect))
        })
}

/// Moves what is remembered on by a step, and makes each live sheet again from
/// what still acts.
pub(crate) fn refresh(fighters: &mut [Fighter], book: &SkillBook) {
    for f in fighters {
        count_down_next_blow(f);
        if f.skills.is_empty() {
            continue;
        }
        for tally in &mut f.effects.tallies {
            if tally.left > 0 {
                tally.left -= 1;
                if tally.left == 0 {
                    tally.count = 0;
                }
            }
        }
        let mut live = LiveSheet {
            next_blow: f.live.next_blow,
            ..LiveSheet::default()
        };
        for (id, at, effect) in effects_of(book, &f.skills, f.troop) {
            match effect {
                Effect::While(condition, To::Me, change) if holds(*condition, f) => {
                    apply(&mut live, change);
                }
                Effect::When(_, To::Me, change, Limit::Once { .. })
                    if f.effects
                        .tallies
                        .iter()
                        .any(|t| t.skill == id && t.effect == at && t.left > 0) =>
                {
                    apply(&mut live, change);
                }
                _ => {}
            }
        }
        f.live = live;
    }
}

/// A blow under way was started in time, so its wait does not run on.
fn count_down_next_blow(f: &mut Fighter) {
    let Some(blow) = &mut f.live.next_blow else {
        return;
    };
    if matches!(f.stance, Stance::WindUp { kind, .. } if takes(kind, blow)) {
        return;
    }
    match blow.within.checked_sub(1) {
        Some(within) => blow.within = within,
        None => f.live.next_blow = None,
    }
}

/// Whether an attack of this kind is the blow that was waited for: a shove for
/// one that pins, a blade's for any other.
fn takes(kind: AttackKind, blow: &NextBlow) -> bool {
    match kind {
        AttackKind::Quick | AttackKind::Heavy => blow.pin.is_none(),
        AttackKind::Shove => blow.pin.is_some(),
        AttackKind::Arrow => false,
    }
}

/// Wind-up steps of an attack of this kind, with what waits on the next blow.
pub(crate) fn windup(f: &Fighter, kind: AttackKind, steps: u16) -> u16 {
    match f.live.next_blow {
        Some(blow) if takes(kind, &blow) => {
            // `as` saturates.
            (f32::from(steps) * blow.windup).round().max(1.0) as u16
        }
        _ => steps,
    }
}

/// An attack has started its swing: it takes what was waiting for it.
pub(crate) fn begin_swing(f: &mut Fighter, kind: AttackKind) {
    let taken = f.live.next_blow.filter(|blow| takes(kind, blow));
    if taken.is_some() {
        f.live.next_blow = None;
    }
    f.effects.swing_guard = taken.map(|blow| blow.guard);
    f.effects.swing_pin = taken.and_then(|blow| blow.pin);
}

/// A dash-strike lands as the next blow for what it does to a guard, and takes
/// that; it has no wind-up, so a blow waiting to wind up faster goes on waiting.
/// Returns what its guard damage is multiplied by.
pub(crate) fn dash_blow(f: &mut Fighter) -> f32 {
    let waiting = f.live.next_blow;
    match waiting.filter(|blow| blow.pin.is_none() && (blow.guard - 1.0).abs() > f32::EPSILON) {
        Some(blow) => {
            f.live.next_blow = None;
            blow.guard
        }
        None => 1.0,
    }
}

fn holds(condition: Condition, f: &Fighter) -> bool {
    match condition {
        Condition::StillBehindGuard(steps) => f.stance == Stance::Guarding && f.guard_age >= steps,
        // Who stands beside whom is not asked yet.
        Condition::FriendEachSide | Condition::FriendBehind => false,
    }
}

/// Sets off the triggers that this step's `events`, and each fighter's health,
/// have earned.
pub(crate) fn react(fighters: &mut [Fighter], book: &SkillBook, events: &[Event]) {
    for event in events {
        match *event {
            Event::Fell { by, .. } => fire(fighters, by, book, |t, _| t == Trigger::Felled),
            Event::Blocked { who, by, kind, .. } => {
                fire(fighters, by, book, |t, _| t == Trigger::MyBlowBlocked(kind));
                fire(fighters, who, book, |t, _| t == Trigger::IBlocked(kind));
            }
            Event::GuardBroke { by, .. } => {
                fire(fighters, by, book, |t, _| t == Trigger::BrokeGuard);
            }
            _ => {}
        }
    }
    for at in 0..fighters.len() {
        let Some(id) = fighters.get(at).map(|f| f.id) else {
            continue;
        };
        fire(fighters, id, book, |trigger, f| {
            matches!(trigger, Trigger::HealthBelow(share)
                if f.health < share * f.stats.max_health)
        });
    }
}

/// Lets `who`'s effects whose trigger `matches` act, as far as their limits
/// allow.
fn fire(
    fighters: &mut [Fighter],
    who: FighterId,
    book: &SkillBook,
    matches: impl Fn(Trigger, &Fighter) -> bool,
) {
    let Some(f) = usize::try_from(who.0)
        .ok()
        .and_then(|at| fighters.get_mut(at))
    else {
        return;
    };
    if f.skills.is_empty() || f.is_down() {
        return;
    }
    // The list is borrowed while `f` is changed.
    let skills = std::mem::take(&mut f.skills);
    for (skill, effect, row) in effects_of(book, &skills, f.troop) {
        let Effect::When(trigger, To::Me, change, limit) = row else {
            continue;
        };
        if matches(*trigger, f) && allowed(&mut f.effects, skill, effect, *limit) {
            act(f, change);
        }
    }
    f.skills = skills;
}

/// Notes that a trigger fired, and says whether it may act.
fn allowed(memory: &mut Memory, skill: SkillId, effect: usize, limit: Limit) -> bool {
    let (times, lasts) = match limit {
        Limit::Every => return true,
        Limit::InARow { times, quiet } => (Some(times), quiet),
        Limit::Once { lasts } => (None, lasts),
    };
    let found = memory
        .tallies
        .iter_mut()
        .find(|t| t.skill == skill && t.effect == effect);
    let Some(tally) = found else {
        memory.tallies.push(Tally {
            skill,
            effect,
            count: 1,
            left: lasts,
        });
        return times.is_none_or(|times| times > 0);
    };
    let Some(times) = times else {
        return false;
    };
    // Every trigger puts the quiet off, whether or not it still pays.
    tally.left = lasts;
    let may = tally.count < times;
    tally.count = tally.count.saturating_add(1);
    may
}

fn act(f: &mut Fighter, change: &Change) {
    match *change {
        Change::Gain(Pool::Stamina, amount) => {
            f.stamina = (f.stamina + amount).min(f.stats.max_stamina);
        }
        _ => apply(&mut f.live, change),
    }
}

/// What a change makes of a live sheet.
fn apply(live: &mut LiveSheet, change: &Change) {
    match *change {
        Change::Live(share, by) => match share {
            LiveShare::ArrowTaken => live.arrow_taken *= by,
            LiveShare::GuardRegen => live.guard_regen *= by,
            LiveShare::GuardWalk => live.guard_walk *= by,
            LiveShare::StaminaRegen => live.stamina_regen *= by,
        },
        Change::Immune(Against::HeavyStagger) => live.no_heavy_stagger = true,
        Change::Immune(Against::Shove) => live.no_shove = true,
        Change::GuardCannotBreak { stamina_per_guard } => {
            live.guard_to_stamina = Some(stamina_per_guard);
        }
        // Two at once, as from one swing's splash, give the best of each.
        Change::NextBlow(new) => {
            live.next_blow = Some(live.next_blow.map_or(new, |old| NextBlow {
                guard: old.guard.max(new.guard),
                windup: old.windup.min(new.windup),
                pin: old.pin.max(new.pin),
                within: old.within.max(new.within),
            }));
        }
        // The sheet's and the bow's are read at spawn; a gain is not a share.
        Change::Stat(_) | Change::Bow(..) | Change::Gain(..) => {}
    }
}
