//! Class, nerve and engagement numbers: the part of the tuning that used
//! to be rows and literals in `troops.rs` and `line.rs` (M5 part 1).
//! Defaults are those rows exactly, so moving them changed no fight.

use serde::{Deserialize, Serialize};

/// A bow, as data. Any type carrying one shoots the same way; whether a
/// type carries one is identity (`troops`), the numbers are here.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BowTuning {
    /// Steps drawing before the arrow leaves: half the time per shot.
    pub draw_steps: u16,
    /// Steps after loosing before the next draw may start.
    pub recover_steps: u16,
    pub damage: f32,
    /// Taken from a guard that stops arrows.
    pub guard_damage: f32,
    pub flat_range: f32,
    pub flat_speed: f32,
    pub arc_min_range: f32,
    pub arc_max_range: f32,
    pub arc_flight_steps: u16,
    /// Steps of holding an arcing draw for its ring to sweep from minimum
    /// range to maximum. The aim caps where the sweep stops.
    pub arc_sweep_steps: u16,
    /// Scatter radius at 30 m; the circle grows faster than range.
    pub scatter_at_30: f32,
    pub arrows: u16,
}

/// One class's numbers, at level 1 against the shipped tuning; combat
/// scales them by the tuning in force and by level, as it always has.
/// The bow block is present for every class so the shape is one shape;
/// only a type that carries a bow (`troops`) reads it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassTuning {
    pub health: f32,
    pub guard: f32,
    pub guard_arc_deg: f32,
    pub walk_speed: f32,
    /// Health, then guard, damage of a quick attack.
    pub quick_health: f32,
    pub quick_guard: f32,
    /// Health, then guard, damage of a heavy attack. A type with no heavy
    /// (`troops`) never throws one; its row repeats its quick.
    pub heavy_health: f32,
    pub heavy_guard: f32,
    pub bow: BowTuning,
}

/// The three basic types' numbers. Identity (name, guard stops arrows,
/// has a heavy or a bow) stays in `troops`; every number is here, so a
/// matchup can be swept from data (M5 part 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassesTuning {
    pub shield: ClassTuning,
    pub warrior: ClassTuning,
    pub archer: ClassTuning,
}

/// Nerve in a line fight: shocks, odds, recovery, rout and rally. The
/// numbers `line.rs` used to carry as literals, at the same values.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NerveTuning {
    /// The pool a fighter starts from and recovers toward, before abilities.
    pub pool: f32,
    /// Steps between odds samples; nerve is slow, the crowd budget is not.
    pub sample_every: u16,
    /// Shock when a friend falls nearby, plus this per level of the fallen.
    pub shock_base: f32,
    pub shock_per_level: f32,
    /// Metres a fall's shock reaches, fading to nothing at the falloff.
    pub shock_radius: f32,
    pub shock_falloff: f32,
    /// Metres within which friends and enemies are counted for odds.
    pub odds_radius: f32,
    /// What a level adds to a fighter's weight in the odds count.
    pub level_weight: f32,
    /// Enemies beyond friends by more than this drain nerve, at this rate
    /// per excess enemy per sample.
    pub outnumbered_by: f32,
    pub outnumbered_rate: f32,
    /// An enemy behind (facing dot below this) while engaged drains nerve.
    pub behind_dot: f32,
    pub behind_rate: f32,
    /// Below this health, nerve drains at this rate per sample.
    pub low_health: f32,
    pub low_health_rate: f32,
    /// Recovery per sample out of contact, and faster once routed.
    pub recovery_rate: f32,
    pub routed_recovery_rate: f32,
    /// This many friends near steady a fighter by this much per sample.
    pub friends_steady: f32,
    pub friends_rate: f32,
    /// Nerve at or below this routs; at or above this, unengaged, rallies.
    /// Read against the pool: a bigger pool scales both.
    pub rout_at: f32,
    pub rally_at: f32,
    /// A side with at least this many standing, this percent of them
    /// routed, has lost by rout.
    pub rout_min_standing: u16,
    pub rout_share_percent: u16,
}

/// Engagement: an enemy this close pins you to the fight, and giving
/// ground in contact is slow and invites an opportunity hit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngagementTuning {
    /// Metres to an enemy at which a fighter is engaged.
    pub radius: f32,
    /// Walking with a facing dot below this is giving ground.
    pub give_ground_dot: f32,
    /// Share of speed kept while giving ground engaged.
    pub give_ground_speed: f32,
    /// Health an opportunity hit takes, and steps before another can.
    pub opportunity_damage: f32,
    pub opportunity_cooldown: u16,
    /// A walk shorter than this invites no opportunity hit.
    pub opportunity_min_move: f32,
}

pub(super) fn default_bow() -> BowTuning {
    BowTuning {
        draw_steps: 75,
        recover_steps: 75,
        damage: 25.0,
        guard_damage: 5.0,
        flat_range: 20.0,
        flat_speed: 30.0,
        arc_min_range: 12.0,
        arc_max_range: 40.0,
        arc_flight_steps: 72,
        arc_sweep_steps: 150,
        scatter_at_30: 1.6,
        arrows: 20,
    }
}

pub(super) fn default_classes() -> ClassesTuning {
    // The basic-troops design's starting values, with M3's tuning as the
    // baseline they scale from (Mitchell, 2026-12-30). The warrior is the
    // M1/M3 fighter, so its row is the tuning itself.
    ClassesTuning {
        shield: ClassTuning {
            health: 100.0,
            guard: 150.0,
            guard_arc_deg: 160.0,
            walk_speed: 2.4,
            quick_health: 15.0,
            quick_guard: 20.0,
            heavy_health: 25.0,
            heavy_guard: 35.0,
            bow: default_bow(),
        },
        warrior: ClassTuning {
            health: 100.0,
            guard: 100.0,
            guard_arc_deg: 120.0,
            walk_speed: 3.0,
            quick_health: 25.0,
            quick_guard: 25.0,
            heavy_health: 50.0,
            heavy_guard: 60.0,
            bow: default_bow(),
        },
        archer: ClassTuning {
            health: 80.0,
            guard: 60.0,
            guard_arc_deg: 120.0,
            walk_speed: 3.0,
            quick_health: 15.0,
            quick_guard: 15.0,
            heavy_health: 15.0,
            heavy_guard: 15.0,
            bow: default_bow(),
        },
    }
}

pub(super) fn default_nerve() -> NerveTuning {
    NerveTuning {
        pool: 100.0,
        sample_every: 6,
        shock_base: 7.0,
        shock_per_level: 1.0,
        shock_radius: 10.0,
        shock_falloff: 14.0,
        odds_radius: 9.0,
        level_weight: 0.15,
        outnumbered_by: 3.0,
        outnumbered_rate: 0.33,
        behind_dot: -0.35,
        behind_rate: 0.54,
        low_health: 30.0,
        low_health_rate: 0.18,
        recovery_rate: 0.27,
        routed_recovery_rate: 0.60,
        friends_steady: 6.0,
        friends_rate: 0.12,
        rout_at: 18.0,
        rally_at: 55.0,
        rout_min_standing: 8,
        rout_share_percent: 60,
    }
}

pub(super) fn default_engagement() -> EngagementTuning {
    EngagementTuning {
        radius: 2.3,
        give_ground_dot: -0.25,
        give_ground_speed: 0.42,
        opportunity_damage: 4.0,
        opportunity_cooldown: 45,
        opportunity_min_move: 0.4,
    }
}
