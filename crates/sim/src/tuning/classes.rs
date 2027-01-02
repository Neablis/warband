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
    /// Radius of a fully aimed arc's circle at 30 m; it grows with the range.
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
    /// Armor against arrows, as a share of bow damage: from the front
    /// (the shot's source in the facing hemisphere), and from the flank
    /// or rear. Light classes are exposed everywhere; a shield's heavy
    /// front plinks and its flank is real. Absent in old files: neutral.
    #[serde(default = "default_arrow_mult")]
    pub arrow_mult_front: f32,
    #[serde(default = "default_arrow_mult")]
    pub arrow_mult_flank: f32,
    /// How the class's melee weapon differs from the shared attack rows.
    /// Absent in old files: a sword, which is those rows as they stand.
    #[serde(default)]
    pub weapon: WeaponTuning,
    pub bow: BowTuning,
}

/// A melee weapon's shape against the shared quick and heavy rows. A spear
/// is long, narrow, and drives back whoever its heavy lands on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponTuning {
    /// Times the attack's reach, and times its arc.
    pub reach_mult: f32,
    pub arc_mult: f32,
    /// Metres a landed heavy drives its target back, guard or no guard.
    pub heavy_push: f32,
}

impl WeaponTuning {
    /// The shared attack rows, unchanged.
    pub(super) const SWORD: WeaponTuning = WeaponTuning {
        reach_mult: 1.0,
        arc_mult: 1.0,
        heavy_push: 0.0,
    };
}

impl Default for WeaponTuning {
    fn default() -> Self {
        WeaponTuning::SWORD
    }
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

impl super::Tuning {
    /// One class's numbers.
    pub fn class(&self, kind: crate::troops::TroopKind) -> &ClassTuning {
        match kind {
            crate::troops::TroopKind::Shield => &self.classes.shield,
            crate::troops::TroopKind::Warrior => &self.classes.warrior,
            crate::troops::TroopKind::Archer => &self.classes.archer,
        }
    }

    /// The bow a type carries, if it carries one.
    pub fn bow(&self, kind: crate::troops::TroopKind) -> Option<BowTuning> {
        crate::troops::troop(kind)
            .has_bow
            .then(|| self.class(kind).bow)
    }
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
    /// Fighters at or above which nerve runs whether or not the
    /// scenario calls itself a line fight, provided both sides field
    /// at least half of it: company and mixed battles rout and
    /// rally, a lone champion does not. 0 is always.
    #[serde(default = "default_company_min_fighters")]
    pub company_min_fighters: u16,
    /// Metres within which squadmates steady or unsettle each other,
    /// and friends needed for a fall's shock to be fully cushioned.
    #[serde(default = "default_cohesion_radius")]
    pub cohesion_radius: f32,
    #[serde(default = "default_cohesion_full_friends")]
    pub cohesion_full_friends: f32,
    /// Shock scale with friends near, and isolated.
    #[serde(default = "default_shock_cohesion_share")]
    pub shock_cohesion_share: f32,
    #[serde(default = "default_shock_isolation_mult")]
    pub shock_isolation_mult: f32,
    /// Steadying per compliant squadmate near per sample, capped;
    /// unsettling per routed squadmate near per sample, capped.
    #[serde(default = "default_cohesion_steady_rate")]
    pub cohesion_steady_rate: f32,
    #[serde(default = "default_cohesion_steady_cap")]
    pub cohesion_steady_cap: f32,
    #[serde(default = "default_routed_contagion_rate")]
    pub routed_contagion_rate: f32,
    #[serde(default = "default_routed_contagion_cap")]
    pub routed_contagion_cap: f32,
    /// Steadying per sample for following orders, and for holding a
    /// locally superior pocket.
    #[serde(default = "default_compliance_steady_rate")]
    pub compliance_steady_rate: f32,
    #[serde(default = "default_local_superiority_rate")]
    pub local_superiority_rate: f32,
    /// Rout-threshold scale in a pocket holding its corner, and in
    /// one locally outnumbered.
    #[serde(default = "default_local_hold_rout_share")]
    pub local_hold_rout_share: f32,
    #[serde(default = "default_local_outnumbered_rout_mult")]
    pub local_outnumbered_rout_mult: f32,
    /// Extra routed recovery near squadmates or home, per sample.
    #[serde(default = "default_rally_cohesion_rate")]
    pub rally_cohesion_rate: f32,
    /// A rout this far from the nearest enemy, routed this many
    /// steps, or within this of home with the enemy well away, has fled.
    #[serde(default = "default_rout_escape_metres")]
    pub rout_escape_metres: f32,
    #[serde(default = "default_rout_escape_steps")]
    pub rout_escape_steps: u32,
    #[serde(default = "default_rout_home_metres")]
    pub rout_home_metres: f32,
    /// Rout-victory margin: routed share must beat the other side's
    /// by this many percent, so both-broken is a pocket fight.
    #[serde(default = "default_rout_victory_margin_percent")]
    pub rout_victory_margin_percent: u16,
    /// Rally conditions, all of them, beside nerve at `rally_at` and
    /// out of contact: routed at least this many steps, and no
    /// standing enemy closer than this many metres. Orders cannot
    /// waive either: a broken troop ignores the squad until he has
    /// had time and clear ground to come back to himself.
    #[serde(default = "default_rally_min_routed_steps")]
    pub rally_min_routed_steps: u32,
    #[serde(default = "default_rally_enemy_clear_metres")]
    pub rally_enemy_clear_metres: f32,
    /// Share of the clear distance forgiven per +1.0 of aura nerve
    /// channel above unaided: a veteran or banner nearby lets a rout
    /// rally closer to the enemy, never on top of him.
    #[serde(default = "default_rally_aura_clear_share")]
    pub rally_aura_clear_share: f32,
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

fn default_arrow_mult() -> f32 {
    1.0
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
        scatter_at_30: 0.42,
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
            walk_speed: 2.8,
            // Soft on the move, so that a mixed band can beat shields; the
            // braced thrust of a planted wall is `shield_wall_thrust_mult`.
            // Even that stays under a fifth of an equal's health, which
            // would knock him out of step (`stagger_threshold`).
            quick_health: 11.0,
            quick_guard: 20.0,
            heavy_health: 25.0,
            heavy_guard: 35.0,
            // Heavy front: 25-damage arrows plink for 8.75 when they
            // are not guard-stopped; flank and rear take a real 30.
            arrow_mult_front: 0.35,
            arrow_mult_flank: 1.2,
            weapon: WeaponTuning {
                reach_mult: 1.5,
                arc_mult: 0.5,
                heavy_push: 1.5,
            },
            bow: default_bow(),
        },
        warrior: ClassTuning {
            health: 100.0,
            guard: 100.0,
            guard_arc_deg: 120.0,
            // Cavalry-like pace (Mitchell, 2026-12-31): warriors flank
            // and arrive instead of trailing shields at archer speed.
            walk_speed: 4.0,
            quick_health: 25.0,
            quick_guard: 25.0,
            heavy_health: 50.0,
            heavy_guard: 60.0,
            // Light armor: one close arrow kills: 100 of 100 health (matrix sweep 2026-12-31: 3.0 left archer v warrior 10v10 at 8%, 4.0 puts the counter at 64%).
            arrow_mult_front: 4.0,
            arrow_mult_flank: 4.0,
            weapon: WeaponTuning::SWORD,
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
            // Light armor: one close arrow takes 60 of 80 health.
            arrow_mult_front: 2.4,
            arrow_mult_flank: 2.4,
            weapon: WeaponTuning::SWORD,
            bow: default_bow(),
        },
    }
}

pub(super) fn default_nerve() -> NerveTuning {
    NerveTuning {
        pool: 100.0,
        sample_every: 6,
        shock_base: 6.5,
        shock_per_level: 1.0,
        shock_radius: 10.0,
        shock_falloff: 14.0,
        odds_radius: 9.0,
        level_weight: 0.15,
        outnumbered_by: 2.5,
        outnumbered_rate: 0.18,
        behind_dot: -0.35,
        behind_rate: 0.35,
        low_health: 30.0,
        low_health_rate: 0.15,
        recovery_rate: 0.18,
        routed_recovery_rate: 0.6,
        friends_steady: 6.0,
        friends_rate: 0.08,
        rout_at: 24.0,
        rally_at: 50.0,
        rout_min_standing: 8,
        rout_share_percent: 60,
        company_min_fighters: default_company_min_fighters(),
        cohesion_radius: default_cohesion_radius(),
        cohesion_full_friends: default_cohesion_full_friends(),
        shock_cohesion_share: default_shock_cohesion_share(),
        shock_isolation_mult: default_shock_isolation_mult(),
        cohesion_steady_rate: default_cohesion_steady_rate(),
        cohesion_steady_cap: default_cohesion_steady_cap(),
        routed_contagion_rate: default_routed_contagion_rate(),
        routed_contagion_cap: default_routed_contagion_cap(),
        compliance_steady_rate: default_compliance_steady_rate(),
        local_superiority_rate: default_local_superiority_rate(),
        local_hold_rout_share: default_local_hold_rout_share(),
        local_outnumbered_rout_mult: default_local_outnumbered_rout_mult(),
        rally_cohesion_rate: default_rally_cohesion_rate(),
        rout_escape_metres: default_rout_escape_metres(),
        rout_escape_steps: default_rout_escape_steps(),
        rout_home_metres: default_rout_home_metres(),
        rout_victory_margin_percent: default_rout_victory_margin_percent(),
        rally_min_routed_steps: default_rally_min_routed_steps(),
        rally_enemy_clear_metres: default_rally_enemy_clear_metres(),
        rally_aura_clear_share: default_rally_aura_clear_share(),
    }
}

fn default_company_min_fighters() -> u16 {
    16
}
fn default_cohesion_radius() -> f32 {
    6.0
}
fn default_cohesion_full_friends() -> f32 {
    6.0
}
fn default_shock_cohesion_share() -> f32 {
    0.5
}
fn default_shock_isolation_mult() -> f32 {
    1.5
}
fn default_cohesion_steady_rate() -> f32 {
    0.09
}
fn default_cohesion_steady_cap() -> f32 {
    0.45
}
fn default_routed_contagion_rate() -> f32 {
    0.08
}
fn default_routed_contagion_cap() -> f32 {
    0.45
}
fn default_compliance_steady_rate() -> f32 {
    0.08
}
fn default_local_superiority_rate() -> f32 {
    0.12
}
fn default_local_hold_rout_share() -> f32 {
    0.7
}
fn default_local_outnumbered_rout_mult() -> f32 {
    1.3
}
fn default_rally_cohesion_rate() -> f32 {
    0.22
}
fn default_rout_escape_metres() -> f32 {
    18.0
}
fn default_rout_escape_steps() -> u32 {
    900
}
fn default_rout_home_metres() -> f32 {
    3.0
}
fn default_rout_victory_margin_percent() -> u16 {
    20
}
fn default_rally_min_routed_steps() -> u32 {
    180
}
fn default_rally_enemy_clear_metres() -> f32 {
    12.0
}
fn default_rally_aura_clear_share() -> f32 {
    0.5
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
