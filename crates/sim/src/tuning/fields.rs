//! Every tuning number as a sweepable field: name, allowed range, and
//! how to read and write it. The sandbox sliders and the win-matrix
//! sweep both walk this list.

use super::Tuning;

/// One number in `Tuning`: its name, its allowed range, and how to read and write it.
#[derive(Clone, Copy)]
pub struct Field {
    /// As in the file, such as `quick.windup`.
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub get: fn(&Tuning) -> f32,
    /// Rounds to the nearest whole number where the value is a count.
    pub set: fn(&mut Tuning, f32),
}

/// A measure, stored as it is.
macro_rules! real {
    ($min:expr, $max:expr, $head:ident $(. $tail:ident)*) => {
        Field {
            name: concat!(stringify!($head) $(, ".", stringify!($tail))*),
            min: $min,
            max: $max,
            get: |t| t.$head $(.$tail)*,
            set: |t, v| t.$head $(.$tail)* = v,
        }
    };
}

/// A count of steps or targets.
macro_rules! whole {
    ($min:expr, $max:expr, $head:ident $(. $tail:ident)*) => {
        Field {
            name: concat!(stringify!($head) $(, ".", stringify!($tail))*),
            min: $min,
            max: $max,
            get: |t| f32::from(t.$head $(.$tail)*),
            set: |t, v| t.$head $(.$tail)* = to_count(v),
        }
    };
}

pub(super) use real;

pub(super) fn to_count(v: f32) -> u16 {
    // No `From` exists for this. A float-to-integer `as` stops at the ends of
    // the integer's range and turns NaN into 0, so nothing wraps.
    v.round() as u16
}

// The ranges are what the sliders offer and what a file may hold.
static BASE_FIELDS: [Field; 329] = [
    real!(1.0, 1000.0, max_health),
    real!(1.0, 1000.0, max_guard),
    real!(1.0, 1000.0, max_stamina),
    real!(0.1, 10.0, walk_speed),
    real!(0.0, 10.0, guard_speed),
    real!(0.1, 1.0, body_radius),
    real!(0.0, 20.0, dodge_speed),
    whole!(1.0, 60.0, dodge_steps),
    whole!(0.0, 60.0, dodge_safe_steps),
    real!(0.0, 100.0, dodge_stamina),
    whole!(0.0, 120.0, stagger_steps),
    real!(90.0, 3600.0, turn_rate),
    real!(0.0, 10.0, target_stickiness),
    real!(0.0, 360.0, guard_arc_deg),
    real!(0.0, 200.0, guard_regen),
    whole!(0.0, 600.0, guard_regen_delay),
    real!(0.0, 200.0, stamina_regen),
    whole!(0.0, 600.0, stamina_regen_delay),
    whole!(0.0, 300.0, broken_steps),
    real!(1.0, 5.0, broken_damage_mult),
    real!(0.0, 1.0, guard_after_break),
    real!(0.0, 1.0, stagger_threshold),
    whole!(0.0, 60.0, press_memory_steps),
    whole!(0.0, 120.0, pin_steps),
    real!(0.0, 5.0, knockback_distance),
    whole!(1.0, 60.0, knockback_steps),
    whole!(0.0, 600.0, pin_immune_steps),
    whole!(1.0, 120.0, quick.windup),
    whole!(1.0, 60.0, quick.active),
    whole!(0.0, 120.0, quick.recovery),
    real!(0.1, 5.0, quick.reach),
    real!(1.0, 360.0, quick.arc_deg),
    real!(0.0, 500.0, quick.guard_damage),
    real!(0.0, 500.0, quick.health_damage),
    real!(0.0, 100.0, quick.stamina),
    whole!(1.0, 20.0, quick.max_targets),
    real!(0.0, 1.0, quick.splash_share),
    real!(0.0, 99.0, quick.splash_radius),
    whole!(0.0, 120.0, quick.block_recoil),
    whole!(0.0, 120.0, quick.block_stagger),
    whole!(1.0, 120.0, heavy.windup),
    whole!(1.0, 60.0, heavy.active),
    whole!(0.0, 120.0, heavy.recovery),
    real!(0.1, 5.0, heavy.reach),
    real!(1.0, 360.0, heavy.arc_deg),
    real!(0.0, 500.0, heavy.guard_damage),
    real!(0.0, 500.0, heavy.health_damage),
    real!(0.0, 100.0, heavy.stamina),
    whole!(1.0, 20.0, heavy.max_targets),
    real!(0.0, 1.0, heavy.splash_share),
    real!(0.0, 99.0, heavy.splash_radius),
    whole!(0.0, 120.0, heavy.block_recoil),
    whole!(0.0, 120.0, heavy.block_stagger),
    whole!(1.0, 120.0, shove.windup),
    whole!(1.0, 60.0, shove.active),
    whole!(0.0, 120.0, shove.recovery),
    real!(0.1, 5.0, shove.reach),
    real!(1.0, 360.0, shove.arc_deg),
    real!(0.0, 500.0, shove.guard_damage),
    real!(0.0, 500.0, shove.health_damage),
    real!(0.0, 100.0, shove.stamina),
    whole!(1.0, 20.0, shove.max_targets),
    real!(0.0, 1.0, shove.splash_share),
    real!(0.0, 99.0, shove.splash_radius),
    whole!(0.0, 120.0, shove.block_recoil),
    whole!(0.0, 120.0, shove.block_stagger),
    real!(0.0, 1.0, friendly_damage),
    real!(0.0, 2.0, arrow_knockback),
    real!(0.1, 1.0, arrow_slow_speed),
    whole!(0.0, 300.0, arrow_slow_steps),
    real!(0.5, 3.0, arrow_vs_guard_mult),
    real!(0.0, 100.0, guard_raise_stamina),
    real!(0.0, 100.0, guard_hold_drain),
    real!(0.0, 100.0, guard_block_stamina),
    whole!(0.0, 120.0, guard_perfect_steps),
    whole!(0.0, 300.0, guard_recovery_steps),
    whole!(0.0, 300.0, guard_exhausted_steps),
    real!(0.1, 1.0, guard_arrow_arc_share),
    whole!(0.0, 60.0, arrow_replenish_floor),
    whole!(0.0, 3600.0, arrow_replenish_steps),
    whole!(0.0, 120.0, arrow_replenish_total),
    whole!(1.0, 5.0, multishot_count),
    real!(0.0, 1.0, multishot_spread),
    real!(1.0, 1000.0, classes.shield.health),
    real!(0.0, 1000.0, classes.shield.guard),
    real!(0.0, 360.0, classes.shield.guard_arc_deg),
    real!(0.1, 10.0, classes.shield.walk_speed),
    real!(0.0, 500.0, classes.shield.quick_health),
    real!(0.0, 500.0, classes.shield.quick_guard),
    real!(0.0, 500.0, classes.shield.heavy_health),
    real!(0.0, 500.0, classes.shield.heavy_guard),
    real!(0.0, 5.0, classes.shield.arrow_mult_front),
    real!(0.0, 5.0, classes.shield.arrow_mult_flank),
    whole!(1.0, 600.0, classes.shield.bow.draw_steps),
    whole!(0.0, 600.0, classes.shield.bow.recover_steps),
    real!(0.0, 500.0, classes.shield.bow.damage),
    real!(0.0, 500.0, classes.shield.bow.guard_damage),
    real!(0.1, 100.0, classes.shield.bow.flat_range),
    real!(0.1, 200.0, classes.shield.bow.flat_speed),
    real!(0.0, 100.0, classes.shield.bow.arc_min_range),
    real!(0.1, 200.0, classes.shield.bow.arc_max_range),
    whole!(1.0, 600.0, classes.shield.bow.arc_flight_steps),
    whole!(1.0, 1200.0, classes.shield.bow.arc_sweep_steps),
    real!(0.0, 20.0, classes.shield.bow.scatter_at_30),
    whole!(0.0, 200.0, classes.shield.bow.arrows),
    real!(1.0, 1000.0, classes.warrior.health),
    real!(0.0, 1000.0, classes.warrior.guard),
    real!(0.0, 360.0, classes.warrior.guard_arc_deg),
    real!(0.1, 10.0, classes.warrior.walk_speed),
    real!(0.0, 500.0, classes.warrior.quick_health),
    real!(0.0, 500.0, classes.warrior.quick_guard),
    real!(0.0, 500.0, classes.warrior.heavy_health),
    real!(0.0, 500.0, classes.warrior.heavy_guard),
    real!(0.0, 5.0, classes.warrior.arrow_mult_front),
    real!(0.0, 5.0, classes.warrior.arrow_mult_flank),
    whole!(1.0, 600.0, classes.warrior.bow.draw_steps),
    whole!(0.0, 600.0, classes.warrior.bow.recover_steps),
    real!(0.0, 500.0, classes.warrior.bow.damage),
    real!(0.0, 500.0, classes.warrior.bow.guard_damage),
    real!(0.1, 100.0, classes.warrior.bow.flat_range),
    real!(0.1, 200.0, classes.warrior.bow.flat_speed),
    real!(0.0, 100.0, classes.warrior.bow.arc_min_range),
    real!(0.1, 200.0, classes.warrior.bow.arc_max_range),
    whole!(1.0, 600.0, classes.warrior.bow.arc_flight_steps),
    whole!(1.0, 1200.0, classes.warrior.bow.arc_sweep_steps),
    real!(0.0, 20.0, classes.warrior.bow.scatter_at_30),
    whole!(0.0, 200.0, classes.warrior.bow.arrows),
    real!(1.0, 1000.0, classes.archer.health),
    real!(0.0, 1000.0, classes.archer.guard),
    real!(0.0, 360.0, classes.archer.guard_arc_deg),
    real!(0.1, 10.0, classes.archer.walk_speed),
    real!(0.0, 500.0, classes.archer.quick_health),
    real!(0.0, 500.0, classes.archer.quick_guard),
    real!(0.0, 500.0, classes.archer.heavy_health),
    real!(0.0, 500.0, classes.archer.heavy_guard),
    real!(0.0, 5.0, classes.archer.arrow_mult_front),
    real!(0.0, 5.0, classes.archer.arrow_mult_flank),
    whole!(1.0, 600.0, classes.archer.bow.draw_steps),
    whole!(0.0, 600.0, classes.archer.bow.recover_steps),
    real!(0.0, 500.0, classes.archer.bow.damage),
    real!(0.0, 500.0, classes.archer.bow.guard_damage),
    real!(0.1, 100.0, classes.archer.bow.flat_range),
    real!(0.1, 200.0, classes.archer.bow.flat_speed),
    real!(0.0, 100.0, classes.archer.bow.arc_min_range),
    real!(0.1, 200.0, classes.archer.bow.arc_max_range),
    whole!(1.0, 600.0, classes.archer.bow.arc_flight_steps),
    whole!(1.0, 1200.0, classes.archer.bow.arc_sweep_steps),
    real!(0.0, 20.0, classes.archer.bow.scatter_at_30),
    whole!(0.0, 200.0, classes.archer.bow.arrows),
    real!(1.0, 1000.0, nerve.pool),
    whole!(1.0, 600.0, nerve.sample_every),
    real!(0.0, 200.0, nerve.shock_base),
    real!(0.0, 50.0, nerve.shock_per_level),
    real!(0.0, 100.0, nerve.shock_radius),
    real!(0.1, 200.0, nerve.shock_falloff),
    real!(0.0, 100.0, nerve.odds_radius),
    real!(0.0, 2.0, nerve.level_weight),
    real!(0.0, 50.0, nerve.outnumbered_by),
    real!(0.0, 10.0, nerve.outnumbered_rate),
    real!(-1.0, 1.0, nerve.behind_dot),
    real!(0.0, 10.0, nerve.behind_rate),
    real!(0.0, 1000.0, nerve.low_health),
    real!(0.0, 10.0, nerve.low_health_rate),
    real!(0.0, 10.0, nerve.recovery_rate),
    real!(0.0, 10.0, nerve.routed_recovery_rate),
    real!(0.0, 100.0, nerve.friends_steady),
    real!(0.0, 10.0, nerve.friends_rate),
    real!(0.0, 1000.0, nerve.rout_at),
    real!(0.0, 1000.0, nerve.rally_at),
    whole!(1.0, 500.0, nerve.rout_min_standing),
    whole!(1.0, 100.0, nerve.rout_share_percent),
    whole!(0.0, 500.0, nerve.company_min_fighters),
    real!(0.0, 50.0, nerve.cohesion_radius),
    real!(0.0, 100.0, nerve.cohesion_full_friends),
    real!(0.0, 2.0, nerve.shock_cohesion_share),
    real!(0.0, 5.0, nerve.shock_isolation_mult),
    real!(0.0, 10.0, nerve.cohesion_steady_rate),
    real!(0.0, 10.0, nerve.cohesion_steady_cap),
    real!(0.0, 10.0, nerve.routed_contagion_rate),
    real!(0.0, 10.0, nerve.routed_contagion_cap),
    real!(0.0, 10.0, nerve.compliance_steady_rate),
    real!(0.0, 10.0, nerve.local_superiority_rate),
    real!(0.0, 2.0, nerve.local_hold_rout_share),
    real!(0.0, 5.0, nerve.local_outnumbered_rout_mult),
    real!(0.0, 10.0, nerve.rally_cohesion_rate),
    real!(0.0, 100.0, nerve.rout_escape_metres),
    Field {
        name: "nerve.rout_escape_steps",
        min: 0.0,
        max: 36000.0,
        get: |t| t.nerve.rout_escape_steps as f32,
        set: |t, v| t.nerve.rout_escape_steps = v.round() as u32,
    },
    real!(0.0, 50.0, nerve.rout_home_metres),
    whole!(0.0, 100.0, nerve.rout_victory_margin_percent),
    Field {
        name: "nerve.rally_min_routed_steps",
        min: 0.0,
        max: 36000.0,
        get: |t| t.nerve.rally_min_routed_steps as f32,
        set: |t, v| t.nerve.rally_min_routed_steps = v.round() as u32,
    },
    real!(0.0, 100.0, nerve.rally_enemy_clear_metres),
    real!(0.0, 1.0, nerve.rally_aura_clear_share),
    real!(0.0, 20.0, engagement.radius),
    real!(-1.0, 1.0, engagement.give_ground_dot),
    real!(0.0, 1.0, engagement.give_ground_speed),
    real!(0.0, 200.0, engagement.opportunity_damage),
    whole!(0.0, 600.0, engagement.opportunity_cooldown),
    real!(0.0, 2.0, engagement.opportunity_min_move),
    real!(0.0, 100.0, blocked_quick_stamina),
    real!(0.0, 100.0, blocked_heavy_stamina),
    real!(0.0, 1.0, backward_speed_share),
    real!(0.0, 10.0, recovery_max_speed_share),
    // M6 part 5: verb, aura and execution rows. Aura recipes also carry
    // end conditions and a banner flag, which are not numbers and have
    // no slider; every number below does.
    real!(0.0, 100.0, verbs.dash_stamina),
    real!(0.0, 20.0, verbs.dash_distance),
    real!(0.0, 5.0, verbs.dash_damage_share),
    real!(0.0, 100.0, verbs.brace_stamina),
    real!(0.0, 1.0, verbs.brace_guard_share),
    real!(0.0, 100.0, verbs.lane_stamina),
    real!(0.0, 20.0, verbs.lane_distance),
    real!(0.0, 10.0, verbs.lane_reach),
    real!(0.0, 360.0, verbs.lane_arc_deg),
    real!(0.0, 100.0, verbs.personal_stamina),
    whole!(0.0, 1200.0, verbs.dash_cooldown_steps),
    whole!(0.0, 120.0, verbs.dash_steps),
    whole!(0.0, 120.0, verbs.dash_recovery_steps),
    whole!(0.0, 1200.0, verbs.brace_cooldown_steps),
    whole!(0.0, 120.0, verbs.brace_window_steps),
    whole!(0.0, 1200.0, verbs.lane_cooldown_steps),
    whole!(0.0, 20.0, verbs.lane_max_targets),
    whole!(0.0, 120.0, verbs.lane_recovery_steps),
    whole!(0.0, 1200.0, verbs.personal_cooldown_steps),
    Field {
        name: "aura.rookie_latency_ticks",
        min: 1.0,
        max: 3600.0,
        get: |t| t.aura.rookie_latency_ticks as f32,
        set: |t, v| t.aura.rookie_latency_ticks = v.round() as u32,
    },
    real!(0.0, 200.0, aura.charisma.radius),
    real!(0.0, 200.0, aura.charisma.falloff),
    real!(0.0, 10.0, aura.charisma.channels.latency),
    real!(0.0, 10.0, aura.charisma.channels.correction),
    real!(0.0, 10.0, aura.charisma.channels.discipline),
    real!(0.0, 10.0, aura.charisma.channels.nerve),
    real!(0.0, 10.0, aura.charisma.channels.recovery),
    whole!(0.0, 20.0, aura.charisma.stacking_group),
    real!(0.0, 200.0, aura.level.radius),
    real!(0.0, 200.0, aura.level.falloff),
    real!(0.0, 10.0, aura.level.channels.latency),
    real!(0.0, 10.0, aura.level.channels.correction),
    real!(0.0, 10.0, aura.level.channels.discipline),
    real!(0.0, 10.0, aura.level.channels.nerve),
    real!(0.0, 10.0, aura.level.channels.recovery),
    whole!(0.0, 20.0, aura.level.stacking_group),
    real!(0.0, 200.0, aura.item.radius),
    real!(0.0, 200.0, aura.item.falloff),
    real!(0.0, 10.0, aura.item.channels.latency),
    real!(0.0, 10.0, aura.item.channels.correction),
    real!(0.0, 10.0, aura.item.channels.discipline),
    real!(0.0, 10.0, aura.item.channels.nerve),
    real!(0.0, 10.0, aura.item.channels.recovery),
    whole!(0.0, 20.0, aura.item.stacking_group),
    Field {
        name: "aura.skills.radius",
        min: 0.0,
        max: 200.0,
        get: |t| t.aura.skills.first().map_or(0.0, |(_, r)| r.radius),
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.radius = v
            }
        },
    },
    Field {
        name: "aura.skills.falloff",
        min: 0.0,
        max: 200.0,
        get: |t| t.aura.skills.first().map_or(0.0, |(_, r)| r.falloff),
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.falloff = v
            }
        },
    },
    Field {
        name: "aura.skills.channels.latency",
        min: 0.0,
        max: 10.0,
        get: |t| {
            t.aura
                .skills
                .first()
                .map_or(0.0, |(_, r)| r.channels.latency)
        },
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.channels.latency = v
            }
        },
    },
    Field {
        name: "aura.skills.channels.correction",
        min: 0.0,
        max: 10.0,
        get: |t| {
            t.aura
                .skills
                .first()
                .map_or(0.0, |(_, r)| r.channels.correction)
        },
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.channels.correction = v
            }
        },
    },
    Field {
        name: "aura.skills.channels.discipline",
        min: 0.0,
        max: 10.0,
        get: |t| {
            t.aura
                .skills
                .first()
                .map_or(0.0, |(_, r)| r.channels.discipline)
        },
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.channels.discipline = v
            }
        },
    },
    Field {
        name: "aura.skills.channels.nerve",
        min: 0.0,
        max: 10.0,
        get: |t| t.aura.skills.first().map_or(0.0, |(_, r)| r.channels.nerve),
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.channels.nerve = v
            }
        },
    },
    Field {
        name: "aura.skills.channels.recovery",
        min: 0.0,
        max: 10.0,
        get: |t| {
            t.aura
                .skills
                .first()
                .map_or(0.0, |(_, r)| r.channels.recovery)
        },
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.channels.recovery = v
            }
        },
    },
    Field {
        name: "aura.skills.stacking_group",
        min: 0.0,
        max: 20.0,
        get: |t| {
            t.aura
                .skills
                .first()
                .map_or(0.0, |(_, r)| f32::from(r.stacking_group))
        },
        set: |t, v| {
            if let Some((_, r)) = t.aura.skills.first_mut() {
                r.stacking_group = to_count(v)
            }
        },
    },
    Field {
        name: "aura.cha_threshold",
        min: 1.0,
        max: 30.0,
        get: |t| f32::from(t.aura.cha_threshold),
        set: |t, v| t.aura.cha_threshold = v.round() as i16,
    },
    Field {
        name: "aura.cha_full",
        min: 1.0,
        max: 30.0,
        get: |t| f32::from(t.aura.cha_full),
        set: |t, v| t.aura.cha_full = v.round() as i16,
    },
    real!(0.0, 1.0, aura.cha_level_floor),
    Field {
        name: "aura.cha_level_full",
        min: 1.0,
        max: 20.0,
        get: |t| f32::from(t.aura.cha_level_full),
        set: |t, v| t.aura.cha_level_full = v.round() as u8,
    },
    Field {
        name: "aura.level_threshold",
        min: 1.0,
        max: 20.0,
        get: |t| f32::from(t.aura.level_threshold),
        set: |t, v| t.aura.level_threshold = v.round() as u8,
    },
    Field {
        name: "aura.level_full",
        min: 1.0,
        max: 20.0,
        get: |t| f32::from(t.aura.level_full),
        set: |t, v| t.aura.level_full = v.round() as u8,
    },
    real!(0.0, 1.0, aura.second_share),
    real!(1.0, 4.0, aura.stacking_cap),
    real!(0.0, 1000.0, aura.shock_nerve_dip),
    real!(0.0, 1000.0, aura.shock_dip_cap),
    Field {
        name: "aura.shock_latency_ticks",
        min: 0.0,
        max: 3600.0,
        get: |t| t.aura.shock_latency_ticks as f32,
        set: |t, v| t.aura.shock_latency_ticks = v.round() as u32,
    },
    Field {
        name: "aura.shock_latency_add_ticks",
        min: 0.0,
        max: 3600.0,
        get: |t| t.aura.shock_latency_add_ticks as f32,
        set: |t, v| t.aura.shock_latency_add_ticks = v.round() as u32,
    },
    real!(0.0, 1.0, execution.off_policy_share),
    real!(0.0, 1.0, execution.correction_rate),
    real!(0.0, 50.0, execution.leash_metres),
    whole!(0.0, 100.0, orders.min_squad_members),
    real!(0.0, 50.0, orders.anchor_full_metres),
    real!(0.0, 100.0, orders.anchor_zero_metres),
    real!(0.0, 50.0, orders.role_full_metres),
    real!(0.0, 100.0, orders.role_zero_metres),
    real!(-50.0, 50.0, orders.shield_role_offset),
    real!(-50.0, 50.0, orders.warrior_role_offset),
    real!(-50.0, 50.0, orders.archer_role_offset),
    real!(0.0, 10.0, orders.anchor_weight),
    real!(0.0, 10.0, orders.role_weight),
    real!(0.0, 10.0, orders.order_weight),
    real!(0.0, 1.0, orders.compliance_threshold),
    real!(0.0, 1.0, orders.role_gate),
    real!(0.0, 5.0, orders.basic_damage_mult),
    real!(0.0, 5.0, orders.basic_guard_damage_mult),
    real!(0.0, 2.0, orders.basic_stamina_share),
    real!(0.0, 5.0, orders.basic_recovery_mult),
    real!(0.0, 2.0, orders.synergy_damage_bonus),
    real!(0.0, 1.0, orders.synergy_stamina_bonus),
    real!(0.0, 1.0, orders.shield_wall_guard_share),
    real!(0.0, 1.0, orders.shield_wall_stamina_share),
    whole!(0.0, 20.0, orders.archer_volley_arrows),
    real!(0.0, 2.0, orders.archer_volley_damage_share),
    real!(0.0, 5.0, orders.archer_volley_scatter_mult),
    real!(0.0, 2.0, orders.archer_volley_cooldown_share),
    real!(0.0, 20.0, orders.warrior_lunge_distance),
    real!(0.0, 5.0, orders.warrior_lunge_damage_mult),
    real!(0.0, 2.0, orders.warrior_lunge_stamina_share),
    real!(0.0, 1.0, orders.warrior_lunge_ai_coherence),
    whole!(0.0, 3600.0, orders.warrior_lunge_cooldown_steps),
    real!(0.0, 180.0, orders.auto_face_arc_deg),
    real!(0.0, 360.0, orders.auto_face_rate_deg_per_sec),
    real!(0.0, 200.0, orders.auto_face_range_metres),
    real!(0.0, 10.0, archery.lane_width_metres),
    real!(0.0, 50.0, archery.arc_cluster_radius),
    real!(0.0, 2.0, archery.direct_expected_share),
    real!(0.0, 2.0, archery.arc_hit_share),
    real!(0.0, 200.0, archery.arc_stamina),
    whole!(0.0, 3600.0, archery.arc_cooldown_steps),
    whole!(0.0, 20.0, archery.arc_multishot_count),
    real!(0.0, 2.0, archery.arc_arrow_damage_share),
    real!(0.0, 5.0, archery.arc_scatter_mult),
    real!(0.0, 5.0, archery.arc_exhausted_cooldown_mult),
    real!(0.0, 10.0, archery.friend_risk_scatter_share),
    whole!(0.0, 40.0, archery.scavenge_below_arrows),
    real!(0.0, 100.0, archery.scavenge_max_distance_metres),
    real!(0.0, 100.0, archery.scavenge_safe_enemy_metres),
    real!(0.0, 100.0, archery.scavenge_source_safe_enemy_metres),
    whole!(0.0, 40.0, archery.max_shooters_per_target),
    real!(0.0, 600.0, gate.agency_bar_per_minute),
    real!(0.0, 600.0, gate.command_cap_per_minute),
    real!(0.0, 1.0, gate.preset_win_tolerance),
    Field {
        name: "gate.contact_minute_ticks",
        min: 1.0,
        max: 36000.0,
        get: |t| t.gate.contact_minute_ticks as f32,
        set: |t, v| t.gate.contact_minute_ticks = v.round() as u32,
    },
    Field {
        name: "gate.spam_cadence_ticks",
        min: 1.0,
        max: 36000.0,
        get: |t| t.gate.spam_cadence_ticks as f32,
        set: |t, v| t.gate.spam_cadence_ticks = v.round() as u32,
    },
    Field {
        name: "gate.committed_cadence_ticks",
        min: 1.0,
        max: 36000.0,
        get: |t| t.gate.committed_cadence_ticks as f32,
        set: |t, v| t.gate.committed_cadence_ticks = v.round() as u32,
    },
    Field {
        name: "gate.script_cadence_ticks",
        min: 1.0,
        max: 36000.0,
        get: |t| t.gate.script_cadence_ticks as f32,
        set: |t, v| t.gate.script_cadence_ticks = v.round() as u32,
    },
    real!(-20.0, 20.0, gate.hand_shield_forward_metres),
    real!(-20.0, 20.0, gate.hand_archer_back_metres),
    real!(-20.0, 20.0, gate.hand_warrior_out_metres),
    Field {
        name: "gate.decision_debounce_ticks",
        min: 1.0,
        max: 36000.0,
        get: |t| t.gate.decision_debounce_ticks as f32,
        set: |t, v| t.gate.decision_debounce_ticks = v.round() as u32,
    },
];

/// Base and terrain rows as one table; counts are the arrays' own.
const fn joined(a: [Field; 329], b: [Field; 43]) -> [Field; 372] {
    let mut out = [a[0]; 372];
    let mut i = 0;
    while i < 329 {
        out[i] = a[i];
        i += 1;
    }
    while i < 372 {
        out[i] = b[i - 329];
        i += 1;
    }
    out
}

pub(super) static FIELDS: [Field; 372] = joined(BASE_FIELDS, super::terrain::TERRAIN_FIELDS);
