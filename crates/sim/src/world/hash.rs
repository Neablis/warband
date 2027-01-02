//! State hashing, split from `world.rs` for the code-size cap.

use super::*;
use crate::attributes;
use crate::breath::VerbState;
use crate::library::LiveSheet;

pub(super) fn hash_fighter(fighter: &Fighter, hasher: &mut DefaultHasher) {
    // Naming every field means a new one does not compile until it is hashed.
    let Fighter {
        id,
        side,
        troop,
        home: _,
        arrows_left,
        arrows_replenished,
        shot_left,
        level,
        ai_skill,
        // Like the tuning, what a fighter is given, and nothing changes it.
        stands: _,
        pos,
        prev_pos,
        facing,
        health,
        guard,
        stamina,
        stance,
        since_guard_hit,
        since_stamina_use,
        guard_was_held,
        guard_age,
        guard_cooldown_left,
        remembered,
        struck,
        slipped,
        recoil,
        pinned_left,
        knock,
        knock_left,
        pin_immune_left,
        slowed_left,
        target,
        skills,
        abilities,
        modifiers,
        stats: _,
        swing_primary,
        nerve,
        routed,
        engaged,
        opportunity_left,
        // Follows from the last command and stance, as the commands
        // snapshot does; its effect (no recovery) is in the pools.
        move_speed: _,
        // Set and cleared within one step; always false between steps.
        breath_broke: _,
        order_compliance: _, // hashed in hash_orders_state
        order_anchor_score: _,
        order_role_score: _,
        order_order_score: _,
        order_buff: _,
        squad_coherence: _,
        shield_wall_locked: _,
        // Follows from the squads and where their shields stand.
        wall: _,
        lunge_swing: _,
        lunge_left: _,
        arc_left: _,
        routed_steps: _,
        escaped: _,
        // Who they are is given, like the tuning, and no rule reads it.
        identity: _,
        live,
        effects,
    } = fighter;
    // Only when there is one, so that a fight without stickiness hashes as it did.
    if let Some(target) = target {
        target.hash(hasher);
    }
    (id, side, level, remembered).hash(hasher);
    if *troop != TroopKind::Warrior || *arrows_left > 0 || *shot_left > 0 {
        (troop, arrows_left, shot_left, arrows_replenished).hash(hasher);
    }
    (struck, slipped, recoil).hash(hasher);
    (pinned_left, pin_immune_left, knock_left).hash(hasher);
    // Only while slowed, so fights without the arrow slow hash as they did.
    if *slowed_left > 0 {
        slowed_left.hash(hasher);
    }
    if !skills.is_empty() {
        skills.hash(hasher);
    }
    // Only off what the level places, so a fighter given no scores hashes as it
    // did before it had any. The derived sheet follows from these and the tuning.
    if *abilities != attributes::placed(*troop, *level) || !modifiers.is_empty() {
        abilities.hash(hasher);
        for m in modifiers {
            m.field.hash(hasher);
            m.add.to_bits().hash(hasher);
            m.mult.to_bits().hash(hasher);
        }
    }
    // Splash bookkeeping matters only where splash is not the old
    // full-damage-to-everyone-in-the-arc.
    if swing_primary.is_some()
        && (fighter.stats.heavy_splash_share < 1.0 || fighter.stats.quick_splash_share < 1.0)
    {
        swing_primary.hash(hasher);
    }
    if *routed || *engaged || *nerve < 99.9 {
        (nerve.to_bits(), routed, engaged, opportunity_left).hash(hasher);
    }
    hash_orders_state(fighter, hasher);
    // Only once a skill acts, so that a fight with none hashes as it did.
    if *live != LiveSheet::default() {
        hash_live(live, hasher);
    }
    if *effects != Default::default() {
        effects.hash(hasher);
    }
    hash_vector(*knock, hasher);
    (since_guard_hit, since_stamina_use, guard_was_held).hash(hasher);
    if *troop == TroopKind::Shield && (*guard_age > 0 || *guard_cooldown_left > 0) {
        (guard_age, guard_cooldown_left).hash(hasher);
    }
    for number in [ai_skill, health, guard, stamina] {
        number.to_bits().hash(hasher);
    }
    for vector in [pos, prev_pos, facing] {
        hash_vector(*vector, hasher);
    }
    hash_stance(stance, hasher);
}

fn hash_stance(stance: &Stance, hasher: &mut DefaultHasher) {
    std::mem::discriminant(stance).hash(hasher);
    match *stance {
        Stance::Ready | Stance::Guarding | Stance::Down => {}
        Stance::WindUp { kind, elapsed } => (kind, elapsed).hash(hasher),
        Stance::Active { kind, left } => (kind, left).hash(hasher),
        Stance::Recovery { left } | Stance::Staggered { left } | Stance::Broken { left } => {
            left.hash(hasher);
        }
        Stance::Dodging { dir, left } => {
            hash_vector(dir, hasher);
            left.hash(hasher);
        }
        Stance::Drawing {
            left,
            arcing,
            aim,
            drawn,
            held,
        } => {
            (left, arcing, drawn, held).hash(hasher);
            hash_vector(aim, hasher);
        }
    }
}

fn hash_live(live: &LiveSheet, hasher: &mut DefaultHasher) {
    let LiveSheet {
        arrow_taken,
        guard_regen,
        guard_walk,
        stamina_regen,
        no_heavy_stagger,
        no_shove,
        guard_to_stamina,
        next_blow,
    } = *live;
    for share in [arrow_taken, guard_regen, guard_walk, stamina_regen] {
        share.to_bits().hash(hasher);
    }
    let paid = guard_to_stamina.map(f32::to_bits);
    (no_heavy_stagger, no_shove, paid).hash(hasher);
    if let Some(blow) = next_blow {
        (
            blow.guard.to_bits(),
            blow.windup.to_bits(),
            blow.pin,
            blow.within,
        )
            .hash(hasher);
    }
}

/// Orders-reward and rout state, only when there is any, so a fight
/// with no buff and no rout hashes as it did.
fn hash_orders_state(f: &Fighter, hasher: &mut DefaultHasher) {
    if f.order_buff
        || f.shield_wall_locked
        || f.lunge_swing
        || f.lunge_left > 0
        || f.arc_left > 0
        || f.routed_steps > 0
        || f.escaped
    {
        (
            f.order_compliance.to_bits(),
            f.order_anchor_score.to_bits(),
            f.order_role_score.to_bits(),
            f.order_order_score.to_bits(),
            f.order_buff,
            f.squad_coherence.to_bits(),
            f.shield_wall_locked,
            f.lunge_swing,
            f.lunge_left,
            f.arc_left,
            f.routed_steps,
            f.escaped,
        )
            .hash(hasher);
    }
}

/// A legacy per-type order in the squad language. `Reserve` holds rank
/// until committed; its legacy reading is kept beside the squad.
pub(super) fn squad_order_of(order: Order) -> SquadOrder {
    match order {
        Order::Hold | Order::Reserve => SquadOrder::HoldRank,
        Order::Advance => SquadOrder::Advance,
        Order::FallBack => SquadOrder::FallBack,
        Order::Commit => SquadOrder::Charge,
    }
}

/// An executing squad order in the legacy per-type reading.
pub(super) fn legacy_order_of(order: SquadOrder) -> Order {
    match order {
        SquadOrder::MoveTo(_) | SquadOrder::HoldRank => Order::Hold,
        SquadOrder::Advance => Order::Advance,
        SquadOrder::FallBack => Order::FallBack,
        SquadOrder::Charge => Order::Commit,
        // Toggles ride beside the movement order and never replace it,
        // so they are never the executing order; hold is the safe read.
        SquadOrder::FireAtWill | SquadOrder::HoldFire | SquadOrder::ShieldWall(_) => Order::Hold,
    }
}

pub(super) fn hash_squad_order(order: SquadOrder, hasher: &mut DefaultHasher) {
    std::mem::discriminant(&order).hash(hasher);
    match order {
        SquadOrder::MoveTo(anchor) => {
            hash_vector(anchor.pos, hasher);
            hash_vector(anchor.facing, hasher);
            anchor.width.to_bits().hash(hasher);
            anchor.shape.hash(hasher);
        }
        SquadOrder::ShieldWall(locked) => locked.hash(hasher),
        SquadOrder::HoldRank
        | SquadOrder::Advance
        | SquadOrder::FallBack
        | SquadOrder::Charge
        | SquadOrder::FireAtWill
        | SquadOrder::HoldFire => {}
    }
}

pub(super) fn hash_vector(vector: Vec2, hasher: &mut DefaultHasher) {
    (vector.x.to_bits(), vector.y.to_bits()).hash(hasher);
}

/// Verb bookkeeping that changes what can happen next.
pub(super) fn hash_verb_state(state: &VerbState, hasher: &mut DefaultHasher) {
    (
        state.dash_cooldown_left,
        state.brace_cooldown_left,
        state.lane_cooldown_left,
        state.personal_cooldown_left,
        state.brace_left,
    )
        .hash(hasher);
    if let Some(dash) = state.dash {
        (dash.dir.x.to_bits(), dash.dir.y.to_bits()).hash(hasher);
        (dash.step_distance.to_bits(), dash.left).hash(hasher);
        if dash.damage_mult.to_bits() != 1.0_f32.to_bits() {
            dash.damage_mult.to_bits().hash(hasher);
        }
    }
    if let Some(personal) = state.personal {
        (personal.target, personal.arcing).hash(hasher);
    }
}

pub(super) fn hash_company(
    squads: &[Squad],
    squad_extra: &[SquadExtra],
    adoptions: &[AdoptionEvent],
    ablations: &Ablations,
    hasher: &mut DefaultHasher,
) {
    for (squad, extra) in squads.iter().zip(squad_extra) {
        squad.id.hash(hasher);
        squad.side.hash(hasher);
        squad.members.hash(hasher);
        hash_vector(squad.anchor.pos, hasher);
        hash_vector(squad.anchor.facing, hasher);
        squad.anchor.width.to_bits().hash(hasher);
        hash_squad_order(squad.order, hasher);
        squad.target_policy.hash(hasher);
        (squad.issued_tick, squad.commitment_until).hash(hasher);
        hash_squad_order(extra.executing, hasher);
        for (order, lands) in &extra.pending {
            hash_squad_order(*order, hasher);
            lands.hash(hasher);
        }
        (extra.hold_fire, extra.shield_wall, extra.executed_changes).hash(hasher);
        extra.claims.hash(hasher);
        if let Some(facing) = extra.wall_facing {
            hash_vector(facing, hasher);
        }
    }
    adoptions.hash(hasher);
    if *ablations != Ablations::default() {
        ablations.hash(hasher);
    }
}
