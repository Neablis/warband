//! M6 agency proxies, split from `fun` for the code-size ratchet.

use super::*;

/// Agency proxies for M6: turret time, verb switches, ally coherence, focus.
/// Waiting-for-orders is `dead_share`; consequential decisions are moments a
/// minute. Override frequency proper needs orders to override (M6 prototype).
pub(super) fn agency(
    trace: &Trace,
    player: FighterId,
    side: Side,
    damage: &[Damage],
    facts: &mut Facts,
) {
    let mut before: Option<crate::trace::Sample> = None;
    for sample in &trace.samples {
        if sample.tick == 0 || sample.stance == Stance::Down {
            before = Some(*sample);
            continue;
        }
        if let Some(last) = before
            && sample.pos.distance(last.pos) < 0.05
        {
            facts.still += 1;
        }
        if sample.ally_spread.is_finite() {
            facts.spread_sum += sample.ally_spread;
            facts.spread_samples += 1;
        }
        before = Some(*sample);
    }
    let verb = |c: &crate::command::Command| {
        if c.shoot_pressed || c.shoot_held {
            5
        } else if c.attack_pressed || c.attack_held {
            4
        } else if c.shove_pressed {
            3
        } else if c.dodge_pressed {
            2
        } else if c.guard {
            1
        } else if c.mv.length_squared() > 0.01 {
            0
        } else {
            6
        }
    };
    let mut last = None;
    for command in &trace.commands {
        let now = verb(command);
        if last.is_some_and(|was| was != now) {
            facts.verb_switches += 1;
        }
        last = Some(now);
    }
    let mut per_enemy: Vec<(FighterId, f32)> = Vec::new();
    for blow in damage {
        if blow.by == player || side_of(trace, blow.by) != Some(side) {
            continue;
        }
        if side_of(trace, blow.who) == Some(side) {
            continue;
        }
        facts.ally_damage += blow.amount;
        match per_enemy.iter_mut().find(|(who, _)| *who == blow.who) {
            Some((_, total)) => *total += blow.amount,
            None => per_enemy.push((blow.who, blow.amount)),
        }
    }
    facts.ally_damage_top = per_enemy.iter().map(|(_, t)| *t).fold(0.0, f32::max);
}

pub(super) fn reeling(caught: Caught) -> bool {
    matches!(
        caught,
        Caught::Recovering | Caught::Staggered | Caught::GuardBroken
    )
}

pub(super) fn involves(event: Event, who: FighterId) -> bool {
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
        Event::Routed { who: a } | Event::Rallied { who: a } => a == who,
    }
}
