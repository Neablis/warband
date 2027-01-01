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
    tuning: &Tuning,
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
        if let Some(v) = c.verb {
            match v {
                crate::company::Verb::DashStrike { .. } => 10,
                crate::company::Verb::BracePulse => 11,
                crate::company::Verb::LaneShove { .. } => 12,
                crate::company::Verb::PersonalShot { .. } => 13,
            }
        } else if c.shoot_pressed || c.shoot_held {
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
    // Phase windows: approach is before first contact, contact is the
    // gate tuning's contact minute from it, resolution is after.
    let contact = trace.first_contact(player).unwrap_or(trace.steps);
    let contact_end = contact.saturating_add(tuning.gate.contact_minute_ticks);
    facts.steps = trace.steps;
    facts.phase_ticks = [
        contact,
        contact_end.min(trace.steps).saturating_sub(contact),
        trace.steps.saturating_sub(contact_end),
    ];
    let phase = |tick: u32| {
        if tick < contact {
            0
        } else if tick < contact_end {
            1
        } else {
            2
        }
    };
    for sample in &trace.samples {
        if sample.tick > 0 && sample.stance != Stance::Down {
            facts.phase_live[phase(sample.tick)] += 1;
            facts.aura_latency_sum += sample.aura_latency;
            facts.aura_correction_sum += sample.aura_correction;
            facts.aura_samples += 1;
        }
    }
    let mut last = None;
    let mut last_counted: Option<u32> = None;
    for (index, command) in trace.commands.iter().enumerate() {
        let tick = u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1);
        let now = verb(command);
        if last.is_some_and(|was| was != now)
            && last_counted.is_none_or(|at| tick - at >= tuning.gate.decision_debounce_ticks)
        {
            facts.verb_switches += 1;
            facts.phase_agency[phase(tick)] += 1;
            last_counted = Some(tick);
        }
        last = Some(now);
        let command_actions = u32::from(command.squad_order.is_some())
            + u32::from(command.squad_policy.is_some())
            + u32::from(command.split_squad.is_some())
            + u32::from(command.merge_squads.is_some())
            + u32::from(command.order.is_some())
            + u32::from(command.fire_anyway.is_some());
        facts.command_actions += command_actions;
        facts.phase_agency[phase(tick)] += command_actions;
        let overrides =
            u32::from(command.adopt_target.is_some()) + u32::from(command.squad_order.is_some());
        facts.overrides += overrides;
        facts.phase_agency[phase(tick)] += u32::from(command.adopt_target.is_some());
    }
    overkill_and_bows(trace, player, side, damage, facts);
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

fn overkill_and_bows(
    trace: &Trace,
    player: FighterId,
    side: Side,
    damage: &[Damage],
    facts: &mut Facts,
) {
    facts.adoptions = u32::try_from(trace.adoptions.len()).unwrap_or(u32::MAX);
    // Overkill and bows on the player's adopted targets.
    let adopted: Vec<FighterId> = trace
        .adoptions
        .iter()
        .filter_map(|event| match event.kind {
            crate::company::AdoptionKind::FactAdopted { who, target } if who == player => {
                Some(target)
            }
            _ => None,
        })
        .collect();
    let capped: f32 = damage
        .iter()
        .filter(|blow| {
            side_of(trace, blow.by) == Some(side) && side_of(trace, blow.who) != Some(side)
        })
        .map(|blow| blow.amount)
        .sum();
    let mut raw = 0.0f32;
    for timed in &trace.events {
        if let Event::Hurt {
            who,
            by,
            amount,
            kind,
            ..
        } = timed.event
            && side_of(trace, by) == Some(side)
            && side_of(trace, who) != Some(side)
        {
            raw += amount;
            if by != player && kind == crate::fighter::AttackKind::Arrow {
                facts.ally_arrow_damage += amount;
                if adopted.contains(&who) {
                    facts.ally_arrow_on_adopted += amount;
                }
            }
        }
    }
    facts.raw_damage = raw;
    facts.capped_damage = capped;
    facts.has_adopted = !adopted.is_empty();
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
        Event::Routed { who: a, .. } | Event::Escaped { who: a } | Event::Rallied { who: a } => {
            a == who
        }
    }
}
