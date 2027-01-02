//! Starting actions: lunge step-in, wind-ups, attacks, draws, dodge and guard,
//! split from `combat.rs` for the code-size cap. Move-only.

use super::*;
use crate::effects;

/// The step-in a compliant warrior's quick makes as a lunge: toward
/// the nearest enemy in the facing arc who is just past quick reach,
/// by up to the tuning's lunge distance. `None` in reach already,
/// out of lunge range, on cooldown, or without the buff: the unlock
/// is closing, and disobeying only loses it. `None` too for one who
/// cannot start a quick this step, before everyone is asked about.
pub(super) fn lunge_step(
    fighters: &[Fighter],
    at: usize,
    command: &Command,
    tuning: &Tuning,
) -> Option<Vec2> {
    let f = fighters.get(at)?;
    if !command.attack_pressed && f.remembered.is_none_or(|r| r.press != Press::Attack) {
        return None;
    }
    let kit = troop(f.troop);
    if !f.order_buff || f.lunge_left > 0 || !kit.has_heavy || kit.guard_stops_arrows || kit.has_bow
    {
        return None;
    }
    if !matches!(f.stance, Stance::Ready | Stance::Guarding) || f.pinned_left > 0 {
        return None;
    }
    let (reach, arc_deg) = weapon::shape(tuning, f.troop, AttackKind::Quick);
    let reach = reach + tuning.body_radius;
    let target = fighters
        .iter()
        .filter(|t| t.side != f.side && t.stance != Stance::Down && !t.routed)
        .filter(|t| within_arc(f.pos, f.facing, t.pos, arc_deg))
        .min_by(|a, b| f.pos.distance(a.pos).total_cmp(&f.pos.distance(b.pos)))?;
    let distance = f.pos.distance(target.pos);
    if distance <= reach - 0.1 || distance > reach + tuning.orders.warrior_lunge_distance {
        return None;
    }
    let step = (distance - (reach - 0.2)).min(tuning.orders.warrior_lunge_distance);
    Some((target.pos - f.pos).normalize_or_zero() * step)
}

/// Starts a quick or a shove. A heavy is only ever a quick held on.
/// A compliant fighter's basic actions cost the orders stamina
/// share; a lunge step-in rides the quick that asked for it.
pub(super) fn start_attack(
    f: &mut Fighter,
    kind: AttackKind,
    tuning: &Tuning,
    terrain: Option<&crate::terrain::Terrain>,
    events: &mut Vec<Event>,
    lunge: Option<Vec2>,
) {
    let cost =
        attack(tuning, kind).stamina * tuning.orders.stamina_share(f.order_buff, f.squad_coherence);
    if f.stamina < cost {
        events.push(Event::TooTired { who: f.id });
        return;
    }
    pay(f, cost);
    f.lunge_swing = false;
    if let Some(step) = lunge.filter(|_| kind == AttackKind::Quick) {
        // Refused by blocking ground before it is applied, like
        // every other displacement: sliding only the landing, or
        // moving `prev_pos` with the lunge and letting separation's
        // backstop read a soldier who started the step in deep
        // water, both let a lunge finish in the river. `prev_pos`
        // moves by the step actually taken, so the recorded
        // velocity stays the walk's, not the lunge's.
        let step = match terrain {
            Some(terrain) => crate::pathing::slide(terrain, &tuning.terrain, f.pos, step),
            None => step,
        };
        if step != Vec2::ZERO {
            f.lunge_swing = true;
            f.lunge_left = tuning.orders.warrior_lunge_cooldown_steps;
            f.pos += step;
            f.prev_pos += step;
        }
    }
    f.stance = Stance::WindUp { kind, elapsed: 0 };
    events.push(Event::WindUpStarted { who: f.id, kind });
}

pub(super) fn start_dodge(f: &mut Fighter, mv: Vec2, tuning: &Tuning, events: &mut Vec<Event>) {
    let cost = tuning.dodge_stamina * tuning.orders.stamina_share(f.order_buff, f.squad_coherence);
    if f.stamina < cost {
        events.push(Event::TooTired { who: f.id });
        return;
    }
    pay(f, cost);
    f.stance = Stance::Dodging {
        dir: mv.try_normalize().unwrap_or(-f.facing),
        left: tuning.dodge_steps,
    };
}

pub(super) fn pay(f: &mut Fighter, stamina: f32) {
    f.stamina -= stamina;
    f.since_stamina_use = 0;
}

/// Raising the guard costs stamina, double after a recent lowering.
pub(super) fn raise_guard(f: &mut Fighter, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    // The heavy shield is the commitment; a warrior's guard is lighter.
    let weight = if troop(f.troop).guard_stops_arrows {
        1.0
    } else {
        0.0
    };
    let cost = tuning.guard_raise_stamina
        * weight
        * if f.guard_cooldown_left > 0 { 2.0 } else { 1.0 }
        * tuning.orders.stamina_share(f.order_buff, f.squad_coherence);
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

pub(crate) fn lower_guard(f: &mut Fighter, tuning: &Tuning) {
    f.guard_age = 0;
    f.guard_cooldown_left = tuning.guard_recovery_steps;
}

/// A block inside the perfect window is a timed intercept.
pub(crate) fn timed_intercept(f: &Fighter, tuning: &Tuning) -> bool {
    f.stance == Stance::Guarding && f.guard_age <= tuning.guard_perfect_steps
}

/// Carries a wind-up to `elapsed` steps: on to a heavy, into the swing, or neither.
pub(super) fn wind_up(
    f: &mut Fighter,
    mut kind: AttackKind,
    elapsed: u16,
    held: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    // Holding on at a quick's wind-up end makes it a heavy.
    if kind == AttackKind::Quick
        && elapsed == windup_steps(f, tuning, kind)
        && held
        && troop(f.troop).has_heavy
    {
        let heavy = tuning.heavy.stamina * f.stats.heavy_stamina_mult;
        let difference = (heavy - tuning.quick.stamina).max(0.0)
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
        effects::begin_swing(f, kind);
        events.push(Event::Swung { who: f.id, kind });
    }
}

/// Windup steps of one attack: derived, or the tuning's for a shove, and
/// what waits on the next blow.
fn windup_steps(f: &Fighter, tuning: &Tuning, kind: AttackKind) -> u16 {
    let steps = match kind {
        AttackKind::Quick => f.stats.quick_windup,
        AttackKind::Heavy => f.stats.heavy_windup,
        AttackKind::Shove | AttackKind::Arrow => tuning.shove.windup,
    };
    effects::windup(f, kind, steps)
}

pub(super) fn start_draw(f: &mut Fighter, command: Command) {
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
