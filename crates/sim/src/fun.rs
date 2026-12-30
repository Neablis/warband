//! Four scores for one player in one scenario: waiting, what the player's choices
//! change, openings and fairness. Each is evidence about the minute, from 0 to 100,
//! with a 95% range and the raw numbers it came from
//! (`docs/specs/2026-12-29-fun-score-and-scenarios-design.md`). They are no verdict:
//! scripted players have no hands and no attention to run out of.
//!
//! A score is the lowest of its bands, one for each number the design gives a red
//! line or a floor, so one good number cannot make up for a bad one. The lines are
//! first guesses, set before any anchor was measured.
//!
//! - **Waiting.** Time the player is up, with no enemy within reach, having done and
//!   suffered nothing for 2 seconds, and not closing (red at 40%). Actions started
//!   a minute while an enemy is within reach: attacks, shoves, guards raised and
//!   dodges (100 from 12 to 30, 0 at 6 and under, 0 at 60 and over).
//!   The share of the fight left after one side first fell under a fifth of what it
//!   brought (red at 25%).
//! - **What you do matters.** How much more the player's side wins than on the same
//!   seeds with a player who only guards (100 at 30 points more), and the moments
//!   the player caused itself in the median fight (100 at 3): an enemy felled, its
//!   guard broken or staggered, an ally striking what the player opened, a heavy
//!   blocked or dodged.
//! - **Openings.** Of the times an enemy within reach became unable to answer, the
//!   share the player struck in 3 seconds, or had opened for an ally who did. A
//!   blow uses one opening, the latest before it, and only while the enemy is
//!   still unable to answer or the opening was a pin. A stagger the player dealt
//!   that ends before it could strike again is not counted unless an ally used it.
//! - **Fairness.** A blow is seen when its wind-up began within heavy reach and
//!   inside the arc a guard covers. Unseen deaths and unseen damage, each red at
//!   half. Blows from the player's own side are not counted.

use crate::combat::{Caught, Event};
use crate::command::Command;
use crate::dice::Dice;
use crate::fight::{self, Control, FightResult, PerSeed, Stopped};
use crate::fighter::{AttackKind, FighterId, Side, Stance};
use crate::policy::{Played, Player};
use crate::trace::{Damage, SAMPLE_EVERY, Timed, Trace};
use crate::tuning::Tuning;
use crate::world::STEPS_PER_SECOND;

const SECOND: u32 = STEPS_PER_SECOND as u32;
/// An event this long ago still counts as something happening to the player.
const RECENT: u32 = 2 * SECOND;
/// Metres nearer than a sample ago that counts as closing.
const CLOSING: f32 = 0.05;
/// How long an opening, and what the player opened, may wait to be used.
const USED_WITHIN: u32 = 3 * SECOND;
/// The longest a wind-up can be before the blow it warns of.
const WARNED_WITHIN: u32 = 2 * SECOND;
/// A death this soon after the first blow taken is a burst.
const BURST: u32 = 2 * SECOND;
/// The share of its strength under which a side is being mopped up.
const MOPPED: f32 = 0.2;

const DEAD_RED: f64 = 0.4;
const MOP_UP_RED: f64 = 0.25;
const UNSEEN_RED: f64 = 0.5;
const DECISIONS_FLOOR: f64 = 6.0;
const DECISIONS_LOW: f64 = 12.0;
const DECISIONS_HIGH: f64 = 30.0;
const WIN_DELTA_FULL: f64 = 0.3;
const MOMENTS_FULL: f64 = 3.0;

/// Fights redrawn this many times give each score its range.
const RESAMPLES: usize = 1000;

/// The player kinds reported when none is named. Passive is also what the others are
/// measured against.
pub const PLAYERS: [Player; 7] = [
    Player::Passive,
    Player::Absent,
    Player::Reckless,
    Player::Cautious,
    Player::Ai(0.3),
    Player::Ai(0.5),
    Player::Ai(0.8),
];

/// What one fight gives the scores. Counts, so that many fights pool.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// There was somebody in the player's slot.
    pub present: bool,
    /// Samples with the player up, and those of them spent waiting.
    pub live: u32,
    pub dead: u32,
    /// Steps with an enemy within reach, and actions started in them.
    pub contact_steps: u32,
    pub decisions: u32,
    pub mop_up: f32,
    /// Steps to the first sample with an enemy within reach.
    pub to_contact: Option<u32>,
    /// Steps of the longest run of waiting.
    pub longest_lull: u32,
    /// 1 for the player's side winning, half for a draw.
    pub outcome: f32,
    /// The share of its strength the player's side had left, less the enemy's.
    pub margin: f32,
    pub moments: u32,
    pub openings: u32,
    pub used: u32,
    /// Openings the player made, and those of them an ally used.
    pub created: u32,
    pub caddied: u32,
    /// Enemies felled by anyone, and those of them caught unable to answer.
    pub kills: u32,
    pub kills_on_openings: u32,
    pub deaths: u32,
    pub unseen_deaths: u32,
    pub burst_deaths: u32,
    pub damage: f32,
    pub unseen_damage: f32,
    pub own_damage: f32,
    /// Blows taken after a wind-up, and the steps of warning they gave in all.
    pub warned: u32,
    pub warned_steps: u32,
    pub too_tired: u32,
}

fn reeling(caught: Caught) -> bool {
    matches!(
        caught,
        Caught::Recovering | Caught::Staggered | Caught::GuardBroken
    )
}

fn involves(event: Event, who: FighterId) -> bool {
    match event {
        Event::Hurt { who: a, by: b, .. }
        | Event::Fell { who: a, by: b, .. }
        | Event::Blocked { who: a, by: b, .. }
        | Event::GuardBroke { who: a, by: b }
        | Event::Dodged { who: a, by: b }
        | Event::Pinned { who: a, by: b }
        | Event::ShoveResisted { who: a, by: b } => a == who || b == who,
        Event::WindUpStarted { who: a, .. }
        | Event::Swung { who: a, .. }
        | Event::Staggered { who: a }
        | Event::TooTired { who: a }
        | Event::Feinted { who: a }
        | Event::Shot { who: a, .. } => a == who,
    }
}

/// What one traced fight gives the scores, for a player on `side`.
pub fn facts(trace: &Trace, result: &FightResult, side: Side, tuning: &Tuning) -> Facts {
    let mut facts = Facts {
        outcome: match result.winner {
            Some(winner) if winner == side => 1.0,
            Some(_) => 0.0,
            None => 0.5,
        },
        ..Facts::default()
    };
    let damage = trace.damage();
    strength(trace, &damage, side, &mut facts);
    let Some(player) = trace.player else {
        return facts;
    };
    facts.present = true;
    waiting(trace, player, tuning, &mut facts);
    openings(trace, player, side, tuning, &mut facts);
    fairness(trace, &damage, player, side, tuning, &mut facts);
    facts
}

fn side_of(trace: &Trace, who: FighterId) -> Option<Side> {
    let at = usize::try_from(who.0).ok()?;
    trace.fighters.get(at).map(|f| f.side)
}

/// Mop-up, and the margin at the end.
fn strength(trace: &Trace, damage: &[Damage], side: Side, facts: &mut Facts) {
    let index = |s: Side| usize::from(s != side);
    let mut brought = [0.0_f32; 2];
    for f in &trace.fighters {
        brought[index(f.side)] += f.points();
    }
    let mut left = brought;
    let mut mopped = None;
    for blow in damage {
        let Some(who) = usize::try_from(blow.who.0)
            .ok()
            .and_then(|i| trace.fighters.get(i))
        else {
            continue;
        };
        let s = index(who.side);
        left[s] -= who.points() * blow.amount / who.max_health;
        if mopped.is_none() && left[s] < MOPPED * brought[s] {
            mopped = Some(blow.tick);
        }
    }
    if let Some(tick) = mopped {
        facts.mop_up = trace.steps.saturating_sub(tick) as f32 / trace.steps.max(1) as f32;
    }
    let share = |s: usize| {
        if brought[s] > 0.0 {
            left[s].max(0.0) / brought[s]
        } else {
            0.0
        }
    };
    facts.margin = share(0) - share(1);
}

fn waiting(trace: &Trace, player: FighterId, tuning: &Tuning, facts: &mut Facts) {
    let near = tuning.heavy.reach + tuning.body_radius;
    let events: Vec<u32> = trace
        .events
        .iter()
        .filter(|t| involves(t.event, player))
        .map(|t| t.tick)
        .collect();
    let mut before = None;
    let mut lull = 0;
    for sample in &trace.samples {
        let closing = before.is_some_and(|d: f32| sample.nearest_enemy < d - CLOSING);
        before = Some(sample.nearest_enemy);
        // The start is no time spent.
        if sample.tick == 0 || sample.stance == Stance::Down {
            lull = 0;
            continue;
        }
        facts.live += 1;
        let close = sample.nearest_enemy <= near;
        if close && facts.to_contact.is_none() {
            facts.to_contact = Some(sample.tick);
        }
        let at = events.partition_point(|&t| t + RECENT < sample.tick);
        let lately = events.get(at).is_some_and(|&t| t <= sample.tick);
        if !close && !closing && !lately {
            facts.dead += 1;
            lull += SAMPLE_EVERY;
            facts.longest_lull = facts.longest_lull.max(lull);
        } else {
            lull = 0;
        }
    }
    // What the player started, and when. A press alone is not counted, since one
    // made early is pressed again until it takes. A quick held into a heavy is one.
    let mut actions: Vec<u32> = trace
        .events
        .iter()
        .filter(|t| {
            matches!(t.event, Event::WindUpStarted { who, kind }
                if who == player && kind != AttackKind::Heavy)
        })
        .map(|t| t.tick)
        .collect();
    let mut before = Command::default();
    for (step, command) in (1..).zip(&trace.commands) {
        if command.guard && !before.guard {
            actions.push(step);
        }
        if command.dodge_pressed && !before.dodge_pressed {
            actions.push(step);
        }
        before = *command;
    }
    actions.sort_unstable();
    let mut samples = trace.samples.iter().peekable();
    let mut close = false;
    let mut next = 0;
    for step in 1..=trace.steps {
        while let Some(sample) = samples.next_if(|s| s.tick < step) {
            close = sample.stance != Stance::Down && sample.nearest_enemy <= near;
        }
        let mut started = 0;
        while actions.get(next).is_some_and(|&t| t <= step) {
            next += 1;
            started += 1;
        }
        if close {
            facts.contact_steps += 1;
            facts.decisions += started;
        }
    }
}

/// Which of `marks`, each a step and an enemy, in order of steps, a blow of `by`
/// made use of. A blow uses at most one: the latest of that enemy no more than 3
/// seconds before it, and that one only if `wanted` says so of how it caught it.
fn used_by(
    events: &[Timed],
    marks: &[(u32, FighterId)],
    by: impl Fn(FighterId) -> bool,
    wanted: impl Fn(usize, Caught) -> bool,
) -> Vec<bool> {
    let mut used = vec![false; marks.len()];
    for &Timed { tick, event } in events {
        let (Event::Hurt {
            who,
            by: from,
            caught,
            ..
        }
        | Event::Fell {
            who,
            by: from,
            caught,
            ..
        }) = event
        else {
            continue;
        };
        if !by(from) {
            continue;
        }
        let end = marks.partition_point(|m| m.0 <= tick);
        let latest = marks
            .iter()
            .enumerate()
            .take(end)
            .rev()
            .take_while(|(_, m)| m.0 + USED_WITHIN >= tick)
            .find(|(_, m)| m.1 == who);
        if let Some((at, _)) = latest
            && wanted(at, caught)
            && let Some(slot) = used.get_mut(at)
        {
            *slot = true;
        }
    }
    used
}

/// The blow `by` landed on `who` among these events: its kind, and whether it was
/// held on the guard.
fn blow_on(events: &[Timed], who: FighterId, by: FighterId) -> Option<(AttackKind, bool)> {
    events.iter().find_map(|t| match t.event {
        Event::Hurt {
            who: on,
            by: from,
            kind,
            ..
        } => (on == who && from == by).then_some((kind, false)),
        Event::Blocked {
            who: on,
            by: from,
            kind,
            ..
        } => (on == who && from == by).then_some((kind, true)),
        _ => None,
    })
}

/// Whether a stagger of `left` steps ends before whoever dealt it with a `kind`
/// can land a quick. The blow lands on the first step of its swing, so the whole
/// swing, the recovery (longer by the recoil if blocked) and a new wind-up come first.
fn over_too_soon(left: u16, kind: AttackKind, blocked: bool, tuning: &Tuning) -> bool {
    let attack = match kind {
        AttackKind::Quick => &tuning.quick,
        AttackKind::Heavy => &tuning.heavy,
        AttackKind::Shove | AttackKind::Arrow => &tuning.shove,
    };
    let recoil = if blocked { attack.block_recoil } else { 0 };
    let busy = attack
        .active
        .saturating_add(attack.recovery)
        .saturating_add(recoil);
    left <= busy.saturating_add(tuning.quick.windup)
}

/// Openings, kills and the moments the player caused.
fn openings(trace: &Trace, player: FighterId, side: Side, tuning: &Tuning, facts: &mut Facts) {
    let enemy = |who| side_of(trace, who).is_some_and(|s| s != side);
    let ally = |who| who != player && side_of(trace, who) == Some(side);
    // What the player made of an enemy, and when.
    let mut made: Vec<(u32, FighterId)> = Vec::new();
    let mut heavy = vec![false; trace.fighters.len()];
    // The player's staggers, and the blow that dealt each.
    let mut staggers: Vec<(u32, FighterId, AttackKind, bool)> = Vec::new();
    // Which of `made` are pins.
    let mut pins: Vec<bool> = Vec::new();
    for step in trace.events.chunk_by(|a, b| a.tick == b.tick) {
        for &Timed { tick, event } in step {
            match event {
                Event::WindUpStarted { who, kind } => {
                    let at = usize::try_from(who.0).ok();
                    if let Some(slot) = at.and_then(|i| heavy.get_mut(i)) {
                        *slot = kind == AttackKind::Heavy;
                    }
                }
                Event::Fell {
                    who, by, caught, ..
                } if enemy(who) => {
                    facts.kills += 1;
                    facts.kills_on_openings += u32::from(reeling(caught));
                    facts.moments += u32::from(by == player);
                }
                Event::GuardBroke { who, by } | Event::Pinned { who, by }
                    if by == player && enemy(who) =>
                {
                    made.push((tick, who));
                    pins.push(matches!(event, Event::Pinned { .. }));
                    facts.moments += u32::from(matches!(event, Event::GuardBroke { .. }));
                }
                Event::Staggered { who } if enemy(who) => {
                    if let Some((kind, blocked)) = blow_on(step, who, player) {
                        made.push((tick, who));
                        pins.push(false);
                        staggers.push((tick, who, kind, blocked));
                        facts.moments += 1;
                    }
                }
                Event::Blocked {
                    who,
                    kind: AttackKind::Heavy,
                    ..
                } if who == player => facts.moments += 1,
                Event::Dodged { who, by } if who == player => {
                    let at = usize::try_from(by.0).ok();
                    facts.moments += u32::from(at.and_then(|i| heavy.get(i)) == Some(&true));
                }
                Event::TooTired { who } if who == player => facts.too_tired += 1,
                _ => {}
            }
        }
    }
    let caddied = used_by(&trace.events, &made, ally, |at, caught| {
        pins.get(at) == Some(&true) || reeling(caught)
    });
    facts.created = u32::try_from(made.len()).unwrap_or(u32::MAX);
    facts.caddied = u32::try_from(caddied.iter().filter(|&&c| c).count()).unwrap_or(u32::MAX);
    facts.moments += facts.caddied;
    let marks: Vec<(u32, FighterId)> = trace.openings.iter().map(|o| (o.tick, o.who)).collect();
    let own = used_by(
        &trace.events,
        &marks,
        |by| by == player,
        |at, caught| {
            // A pinned enemy is open in whatever stance it is in.
            let pinned = trace.openings.get(at).is_some_and(|o| {
                !matches!(
                    o.stance,
                    Stance::Recovery { .. } | Stance::Staggered { .. } | Stance::Broken { .. }
                )
            });
            pinned || reeling(caught)
        },
    );
    for (opening, own) in trace.openings.iter().zip(own) {
        let mark = (opening.tick, opening.who);
        let for_an_ally = made.iter().zip(&caddied).any(|(&m, &c)| c && m == mark);
        let used = own || for_an_ally;
        let out_of_reach = match opening.stance {
            Stance::Staggered { left } => staggers.iter().any(|&(tick, who, kind, blocked)| {
                (tick, who) == mark && over_too_soon(left, kind, blocked, tuning)
            }),
            _ => false,
        };
        if out_of_reach && !used {
            continue;
        }
        facts.openings += 1;
        facts.used += u32::from(used);
    }
}

fn fairness(
    trace: &Trace,
    damage: &[Damage],
    player: FighterId,
    side: Side,
    tuning: &Tuning,
    facts: &mut Facts,
) {
    let near = tuning.heavy.reach + tuning.body_radius;
    let cone = tuning.guard_arc_deg.to_radians() / 2.0 + 1e-4;
    // The last wind-up of `by` that could be this blow's.
    let warning = |by: FighterId, tick: u32| {
        trace
            .warnings
            .iter()
            .rev()
            .find(|w| w.by == by && w.tick <= tick && w.tick + WARNED_WITHIN >= tick)
    };
    let seen =
        |by, tick| warning(by, tick).is_some_and(|w| w.distance <= near && w.off_facing <= cone);
    let mut first = None;
    for blow in damage.iter().filter(|d| d.who == player) {
        if side_of(trace, blow.by) == Some(side) {
            facts.own_damage += blow.amount;
            continue;
        }
        first.get_or_insert(blow.tick);
        facts.damage += blow.amount;
        if !seen(blow.by, blow.tick) {
            facts.unseen_damage += blow.amount;
        }
        if let Some(w) = warning(blow.by, blow.tick) {
            facts.warned += 1;
            facts.warned_steps += blow.tick - w.tick;
        }
    }
    for &Timed { tick, event } in &trace.events {
        if let Event::Fell { who, by, .. } = event
            && who == player
            && side_of(trace, by) != Some(side)
        {
            facts.deaths += 1;
            facts.unseen_deaths += u32::from(!seen(by, tick));
            facts.burst_deaths += u32::from(first.is_some_and(|f| tick - f < BURST));
        }
    }
}

/// A score, and the 95% range of it over fights like these.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Score {
    pub value: f32,
    pub low: f32,
    pub high: f32,
}

/// The numbers behind the scores, over all the fights. A share or rate of nothing
/// is `None`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Raw {
    pub dead_share: Option<f64>,
    pub decisions_a_minute: Option<f64>,
    pub mop_up_share: Option<f64>,
    pub seconds_to_contact: Option<f64>,
    pub longest_lull_seconds: f64,
    pub win_rate: Option<f64>,
    pub passive_win_rate: Option<f64>,
    pub margin_over_passive: Option<f64>,
    pub median_moments: Option<f64>,
    pub openings_a_minute: Option<f64>,
    pub openings: u32,
    pub openings_used: u32,
    pub openings_created: u32,
    pub caddied: u32,
    pub opening_kill_share: Option<f64>,
    pub deaths: u32,
    pub unseen_deaths: u32,
    pub burst_deaths: u32,
    pub unseen_damage_share: Option<f64>,
    pub warning_steps: Option<f64>,
    pub too_tired_a_fight: Option<f64>,
    pub own_damage_a_fight: Option<f64>,
}

/// One player kind in one scenario.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Profile {
    pub player: Player,
    /// Fights scored, fewer than asked for when a budget or a cancel stopped them.
    pub fights: u32,
    /// `None` where there is nothing to judge: no body in the slot, or no blow taken.
    pub waiting: Option<Score>,
    pub matters: Option<Score>,
    pub openings: Option<Score>,
    pub fairness: Option<Score>,
    pub raw: Raw,
}

impl Profile {
    /// The design's one number for putting profiles in order: half the lowest of
    /// the scores and half their mean. `None` unless all four have something.
    pub fn composite(&self) -> Option<f32> {
        let scores = [self.waiting, self.matters, self.openings, self.fairness];
        let mut lowest = f32::INFINITY;
        let mut sum = 0.0;
        for score in scores {
            let value = score?.value;
            lowest = lowest.min(value);
            sum += value;
        }
        Some(0.5 * lowest + 0.5 * sum / 4.0)
    }
}

/// 100 at none of a bad thing, 0 from its red line on.
fn under(value: f64, red: f64) -> f64 {
    100.0 * (1.0 - value / red).clamp(0.0, 1.0)
}

/// 100 from `full` on.
fn up_to(value: f64, full: f64) -> f64 {
    100.0 * (value / full).clamp(0.0, 1.0)
}

/// The design's melee band, 12 to 30. Too few is nothing at the floor of 6, half
/// the band's lower edge, so too many is nothing at twice its upper one.
fn decisions_band(a_minute: f64) -> f64 {
    up_to(a_minute - DECISIONS_FLOOR, DECISIONS_LOW - DECISIONS_FLOOR)
        .min(under(a_minute - DECISIONS_HIGH, DECISIONS_HIGH))
}

fn ratio(part: f64, whole: f64) -> Option<f64> {
    (whole > 0.0).then_some(part / whole)
}

/// The fights and the same seeds with the passive player, added up.
#[derive(Default)]
struct Pool {
    fights: f64,
    present: f64,
    live: f64,
    dead: f64,
    contact_steps: f64,
    decisions: f64,
    mop_up: f64,
    to_contact: f64,
    contacts: f64,
    lull: f64,
    outcome: f64,
    passive: f64,
    margin: f64,
    moments: Vec<u32>,
    openings: f64,
    used: f64,
    created: f64,
    caddied: f64,
    kills: f64,
    kills_on_openings: f64,
    deaths: f64,
    unseen_deaths: f64,
    burst_deaths: f64,
    damage: f64,
    unseen_damage: f64,
    own_damage: f64,
    warned: f64,
    warned_steps: f64,
    too_tired: f64,
}

impl Pool {
    fn add(&mut self, f: &Facts, passive: &Facts) {
        let n = f64::from;
        self.fights += 1.0;
        self.present += f64::from(u8::from(f.present));
        self.live += n(f.live);
        self.dead += n(f.dead);
        self.contact_steps += n(f.contact_steps);
        self.decisions += n(f.decisions);
        self.mop_up += f64::from(f.mop_up);
        if let Some(steps) = f.to_contact {
            self.contacts += 1.0;
            self.to_contact += n(steps);
        }
        self.lull = self.lull.max(n(f.longest_lull));
        self.outcome += f64::from(f.outcome);
        self.passive += f64::from(passive.outcome);
        self.margin += f64::from(f.margin) - f64::from(passive.margin);
        self.moments.push(f.moments);
        self.openings += n(f.openings);
        self.used += n(f.used);
        self.created += n(f.created);
        self.caddied += n(f.caddied);
        self.kills += n(f.kills);
        self.kills_on_openings += n(f.kills_on_openings);
        self.deaths += n(f.deaths);
        self.unseen_deaths += n(f.unseen_deaths);
        self.burst_deaths += n(f.burst_deaths);
        self.damage += f64::from(f.damage);
        self.unseen_damage += f64::from(f.unseen_damage);
        self.own_damage += f64::from(f.own_damage);
        self.warned += n(f.warned);
        self.warned_steps += n(f.warned_steps);
        self.too_tired += n(f.too_tired);
    }

    fn median_moments(&mut self) -> Option<f64> {
        self.moments.sort_unstable();
        let middle = self.moments.len() / 2;
        let upper = f64::from(*self.moments.get(middle)?);
        if !self.moments.len().is_multiple_of(2) {
            return Some(upper);
        }
        let lower = f64::from(*self.moments.get(middle.checked_sub(1)?)?);
        Some((lower + upper) / 2.0)
    }

    fn decisions_a_minute(&self) -> Option<f64> {
        ratio(self.decisions * f64::from(60 * SECOND), self.contact_steps)
    }

    /// Waiting, what you do matters, openings, fairness.
    fn scores(&mut self) -> [Option<f64>; 4] {
        let body = self.present > 0.0;
        let waiting = ratio(self.dead, self.live).map(|dead| {
            // Never within reach of an enemy is nothing to decide.
            under(dead, DEAD_RED)
                .min(decisions_band(self.decisions_a_minute().unwrap_or(0.0)))
                .min(under(self.mop_up / self.fights, MOP_UP_RED))
        });
        let moments = self.median_moments().unwrap_or(0.0);
        let matters = ratio(self.outcome - self.passive, self.fights)
            .map(|delta| up_to(delta, WIN_DELTA_FULL).min(up_to(moments, MOMENTS_FULL)));
        let openings = body.then(|| ratio(self.used, self.openings).map_or(0.0, |s| 100.0 * s));
        let deaths = ratio(self.unseen_deaths, self.deaths);
        let fairness = ratio(self.unseen_damage, self.damage).map(|damage| {
            under(damage, UNSEEN_RED).min(deaths.map_or(100.0, |share| under(share, UNSEEN_RED)))
        });
        [waiting, matters, openings, fairness]
    }
}

/// The scores of one player kind from its fights, each beside the passive player's
/// fight on the same seed.
pub fn profile(player: Player, fights: &[Facts], passive: &[Facts]) -> Profile {
    let pairs: Vec<(&Facts, &Facts)> = fights.iter().zip(passive).collect();
    let mut all = Pool::default();
    for (f, p) in &pairs {
        all.add(f, p);
    }
    let values = all.scores();
    // The same draws every time, so the same fights give the same ranges.
    let mut dice = Dice::new(1);
    let mut drawn: [Vec<f64>; 4] = Default::default();
    let n = pairs.len();
    for _ in 0..RESAMPLES {
        let mut pool = Pool::default();
        for _ in 0..n {
            let at = dice.range(0.0, n as f32) as usize;
            if let Some((f, p)) = pairs.get(at.min(n - 1)) {
                pool.add(f, p);
            }
        }
        for (list, value) in drawn.iter_mut().zip(pool.scores()) {
            list.extend(value);
        }
    }
    let [waiting, matters, openings, fairness] = std::array::from_fn(|i| {
        let value = (*values.get(i)?)?;
        let list = drawn.get_mut(i)?;
        list.sort_unstable_by(f64::total_cmp);
        let at = |per_mille: usize| {
            let rank = list.len().saturating_sub(1) * per_mille / 1000;
            list.get(rank).copied().unwrap_or(value)
        };
        Some(Score {
            value: value as f32,
            low: at(25) as f32,
            high: at(975) as f32,
        })
    });
    let seconds = f64::from(SECOND);
    let median_moments = all.median_moments();
    let fights = all.fights;
    let per_fight = |total: f64| ratio(total, fights);
    // Counts of at most a few million, which fit.
    let count = |total: f64| total as u32;
    let raw = Raw {
        dead_share: ratio(all.dead, all.live),
        decisions_a_minute: all.decisions_a_minute(),
        mop_up_share: per_fight(all.mop_up),
        seconds_to_contact: ratio(all.to_contact / seconds, all.contacts),
        longest_lull_seconds: all.lull / seconds,
        win_rate: per_fight(all.outcome),
        passive_win_rate: per_fight(all.passive),
        margin_over_passive: per_fight(all.margin),
        median_moments,
        openings_a_minute: ratio(
            all.openings * 60.0 * seconds / f64::from(SAMPLE_EVERY),
            all.live,
        ),
        openings: count(all.openings),
        openings_used: count(all.used),
        openings_created: count(all.created),
        caddied: count(all.caddied),
        opening_kill_share: ratio(all.kills_on_openings, all.kills),
        deaths: count(all.deaths),
        unseen_deaths: count(all.unseen_deaths),
        burst_deaths: count(all.burst_deaths),
        unseen_damage_share: ratio(all.unseen_damage, all.damage),
        warning_steps: ratio(all.warned_steps, all.warned),
        too_tired_a_fight: per_fight(all.too_tired),
        own_damage_a_fight: per_fight(all.own_damage),
    };
    Profile {
        player,
        fights: u32::try_from(n).unwrap_or(u32::MAX),
        waiting,
        matters,
        openings,
        fairness,
        raw,
    }
}

/// The profile of each of `players` in `scenario` over the seeds from `first_seed`,
/// and why any fights are missing. Refused when the scenario has no player.
pub fn run(
    scenario: &(impl PerSeed + Sync),
    players: &[Player],
    tuning: &Tuning,
    first_seed: u64,
    count: u32,
    control: &Control,
) -> Result<(Vec<Profile>, Option<Stopped>), String> {
    let start = scenario.per_seed(first_seed);
    let side = start
        .player
        .and_then(|at| start.spawns.get(at))
        .map(|spawn| spawn.side)
        .ok_or("it has no player to score")?;
    let fought = |player: Player| {
        let played = Played(scenario, player);
        fight::in_order(count, control, |i| {
            let seed = first_seed.wrapping_add(u64::from(i));
            let (result, trace) = Trace::of(&played, tuning, seed, fight::MAX_STEPS);
            (facts(&trace, &result, side, tuning), result.steps)
        })
    };
    let (passive, mut stopped) = fought(Player::Passive);
    let profiles = players
        .iter()
        .map(|&player| {
            if player == Player::Passive {
                return profile(player, &passive, &passive);
            }
            let (fights, why) = fought(player);
            stopped = stopped.or(why);
            profile(player, &fights, &passive)
        })
        .collect();
    Ok((profiles, stopped))
}
