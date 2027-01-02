//! Orders-reward and archer shot-selection rows, split from
//! `mod.rs` for the code-size cap. Move-only.

use super::AimTuning;
use serde::{Deserialize, Serialize};

/// Orders-reward (M6 playtest fixes): following the current order,
/// read as anchor, role and order-behaviour compliance, buffs basic
/// actions and unlocks one named action per role. A squad following
/// coherent orders outperforms its sum through the synergy rows.
/// Disobeying is never punished beyond losing the buff.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrdersTuning {
    /// Unlock names, as data, for the personal indicator.
    pub shield_wall_name: String,
    pub archer_volley_name: String,
    pub warrior_lunge_name: String,
    /// Standing squad members needed before anyone buffs: duels and
    /// trios have no orders worth rewarding.
    pub min_squad_members: u16,
    /// Metres from the dressed slot at which the anchor score is
    /// full, and at which it is gone.
    pub anchor_full_metres: f32,
    pub anchor_zero_metres: f32,
    /// Metres from the role's offset at which the role score is
    /// full, and at which it is gone.
    pub role_full_metres: f32,
    pub role_zero_metres: f32,
    /// Where each role belongs along the side's axis toward the
    /// enemy, metres from the side centre: shields front, archers back.
    pub shield_role_offset: f32,
    pub warrior_role_offset: f32,
    pub archer_role_offset: f32,
    /// Compliance weights: anchor, role, order behaviour.
    pub anchor_weight: f32,
    pub role_weight: f32,
    pub order_weight: f32,
    /// Compliance at or above this buffs, provided the role score
    /// also clears the gate: a shield at the back following its
    /// anchor perfectly is still not where a shield belongs.
    pub compliance_threshold: f32,
    pub role_gate: f32,
    /// Basic-action buff: health and guard damage multipliers,
    /// stamina-cost share, pool-recovery multiplier.
    pub basic_damage_mult: f32,
    pub basic_guard_damage_mult: f32,
    pub basic_stamina_share: f32,
    pub basic_recovery_mult: f32,
    /// Commander synergy at full squad coherence: extra damage
    /// multiplier and stamina-share reduction, compliant members only.
    pub synergy_damage_bonus: f32,
    pub synergy_stamina_bonus: f32,
    /// The shares of guard damage and blocking breath that a shield in a
    /// planted wall pays.
    pub shield_wall_guard_share: f32,
    pub shield_wall_stamina_share: f32,
    /// Metres between shields side by side in a wall, and how far out in
    /// front of the line between two of them an enemy is stopped.
    #[serde(default = "default_wall_spacing")]
    pub shield_wall_spacing: f32,
    #[serde(default = "default_wall_standoff")]
    pub shield_wall_standoff: f32,
    /// Share of guard and breath recovery a shield in a planted wall keeps while his
    /// guard is up, where one on his own gets none.
    #[serde(default = "default_wall_recovery")]
    pub shield_wall_recovery_share: f32,
    /// How much more a quick thrust hurts from a planted wall, where the
    /// spear is braced. A shield on the move has only its class's own.
    #[serde(default = "default_wall_thrust")]
    pub shield_wall_thrust_mult: f32,
    /// Degrees a second a wall on the move wheels to face the enemy. Slow,
    /// so that whoever runs round its end gets behind it.
    #[serde(default = "default_wall_turn")]
    pub shield_wall_turn_rate: f32,
    /// Volley unlock: arrows in a compliant archer's arc, each at
    /// this damage share, scatter multiplier, arc-cooldown share.
    pub archer_volley_arrows: u16,
    pub archer_volley_damage_share: f32,
    pub archer_volley_scatter_mult: f32,
    pub archer_volley_cooldown_share: f32,
    /// Lunge unlock: extra closing metres, damage multiplier and
    /// stamina share for a compliant warrior; the squad coherence at
    /// which an advancing warrior lunges to close; steps before a
    /// warrior may lunge-step again.
    pub warrior_lunge_distance: f32,
    pub warrior_lunge_damage_mult: f32,
    pub warrior_lunge_stamina_share: f32,
    pub warrior_lunge_ai_coherence: f32,
    pub warrior_lunge_cooldown_steps: u16,
    /// Facing autonomy (M6 command UX): a squad dressed by a drawn
    /// line (MoveTo) rotates its anchor to face the weighted enemy
    /// threat, within this arc either side of the ordered facing, at
    /// this rate, when threat is within this range. HoldRank is the
    /// anchored order (a ford): place and facing stay as ordered.
    /// One policy, no per-squad settings; aura correction speeds it.
    pub auto_face_arc_deg: f32,
    pub auto_face_rate_deg_per_sec: f32,
    pub auto_face_range_metres: f32,
}

impl Default for OrdersTuning {
    fn default() -> Self {
        Self {
            shield_wall_name: "Shield Wall".into(),
            archer_volley_name: "Volley".into(),
            warrior_lunge_name: "Lunge".into(),
            min_squad_members: 4,
            anchor_full_metres: 5.0,
            anchor_zero_metres: 14.0,
            role_full_metres: 1.5,
            role_zero_metres: 5.0,
            shield_role_offset: 2.0,
            warrior_role_offset: 0.5,
            archer_role_offset: -3.0,
            anchor_weight: 0.35,
            role_weight: 0.35,
            order_weight: 0.3,
            compliance_threshold: 0.62,
            role_gate: 0.4,
            basic_damage_mult: 1.06,
            basic_guard_damage_mult: 1.05,
            basic_stamina_share: 0.94,
            basic_recovery_mult: 1.08,
            synergy_damage_bonus: 0.06,
            synergy_stamina_bonus: 0.03,
            shield_wall_guard_share: 0.4,
            shield_wall_stamina_share: 0.4,
            shield_wall_spacing: default_wall_spacing(),
            shield_wall_standoff: default_wall_standoff(),
            shield_wall_recovery_share: default_wall_recovery(),
            shield_wall_thrust_mult: default_wall_thrust(),
            shield_wall_turn_rate: default_wall_turn(),
            archer_volley_arrows: 4,
            archer_volley_damage_share: 0.45,
            archer_volley_scatter_mult: 0.75,
            archer_volley_cooldown_share: 0.75,
            warrior_lunge_distance: 1.8,
            warrior_lunge_damage_mult: 1.15,
            warrior_lunge_stamina_share: 0.8,
            warrior_lunge_ai_coherence: 0.85,
            warrior_lunge_cooldown_steps: 180,
            auto_face_arc_deg: 75.0,
            auto_face_rate_deg_per_sec: 45.0,
            auto_face_range_metres: 45.0,
        }
    }
}

fn default_wall_spacing() -> f32 {
    0.9
}

fn default_wall_turn() -> f32 {
    20.0
}

fn default_wall_recovery() -> f32 {
    1.0
}

fn default_wall_thrust() -> f32 {
    1.73
}

fn default_wall_standoff() -> f32 {
    0.8
}

impl OrdersTuning {
    /// Health-damage multiplier for a basic action. 1 unaided.
    pub fn damage_mult(&self, buff: bool, coherence: f32) -> f32 {
        if buff {
            self.basic_damage_mult + self.synergy_damage_bonus * coherence.clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Guard-damage multiplier for a basic action. 1 unaided.
    pub fn guard_damage_mult(&self, buff: bool, coherence: f32) -> f32 {
        if buff {
            self.basic_guard_damage_mult + self.synergy_damage_bonus * coherence.clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// Stamina-cost share for a basic action. 1 unaided.
    pub fn stamina_share(&self, buff: bool, coherence: f32) -> f32 {
        if buff {
            (self.basic_stamina_share - self.synergy_stamina_bonus * coherence.clamp(0.0, 1.0))
                .clamp(0.1, 1.0)
        } else {
            1.0
        }
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        self.validate_ranges()?;
        self.validate_unlock_ranges()?;
        if self.anchor_zero_metres <= self.anchor_full_metres {
            return Err("tuning: orders.anchor_zero_metres must exceed anchor_full_metres".into());
        }
        if self.role_zero_metres <= self.role_full_metres {
            return Err("tuning: orders.role_zero_metres must exceed role_full_metres".into());
        }
        if self.anchor_weight + self.role_weight + self.order_weight <= 0.0 {
            return Err("tuning: orders weights must sum above zero".into());
        }
        Ok(())
    }

    fn validate_ranges(&self) -> Result<(), String> {
        for (name, value, min, max) in [
            (
                "orders.anchor_full_metres",
                self.anchor_full_metres,
                0.0,
                50.0,
            ),
            (
                "orders.anchor_zero_metres",
                self.anchor_zero_metres,
                0.0,
                100.0,
            ),
            ("orders.role_full_metres", self.role_full_metres, 0.0, 50.0),
            ("orders.role_zero_metres", self.role_zero_metres, 0.0, 100.0),
            (
                "orders.shield_role_offset",
                self.shield_role_offset,
                -50.0,
                50.0,
            ),
            (
                "orders.warrior_role_offset",
                self.warrior_role_offset,
                -50.0,
                50.0,
            ),
            (
                "orders.archer_role_offset",
                self.archer_role_offset,
                -50.0,
                50.0,
            ),
            ("orders.anchor_weight", self.anchor_weight, 0.0, 10.0),
            ("orders.role_weight", self.role_weight, 0.0, 10.0),
            ("orders.order_weight", self.order_weight, 0.0, 10.0),
            (
                "orders.compliance_threshold",
                self.compliance_threshold,
                0.0,
                1.0,
            ),
            ("orders.role_gate", self.role_gate, 0.0, 1.0),
            ("orders.basic_damage_mult", self.basic_damage_mult, 0.0, 5.0),
            (
                "orders.basic_guard_damage_mult",
                self.basic_guard_damage_mult,
                0.0,
                5.0,
            ),
            (
                "orders.basic_stamina_share",
                self.basic_stamina_share,
                0.0,
                2.0,
            ),
            (
                "orders.basic_recovery_mult",
                self.basic_recovery_mult,
                0.0,
                5.0,
            ),
        ] {
            check_range(name, value, min, max)?;
        }
        Ok(())
    }

    fn validate_unlock_ranges(&self) -> Result<(), String> {
        for (name, value, min, max) in [
            (
                "orders.synergy_damage_bonus",
                self.synergy_damage_bonus,
                0.0,
                2.0,
            ),
            (
                "orders.synergy_stamina_bonus",
                self.synergy_stamina_bonus,
                0.0,
                1.0,
            ),
            (
                "orders.shield_wall_guard_share",
                self.shield_wall_guard_share,
                0.0,
                1.0,
            ),
            (
                "orders.shield_wall_stamina_share",
                self.shield_wall_stamina_share,
                0.0,
                1.0,
            ),
            (
                "orders.archer_volley_damage_share",
                self.archer_volley_damage_share,
                0.0,
                2.0,
            ),
            (
                "orders.archer_volley_scatter_mult",
                self.archer_volley_scatter_mult,
                0.0,
                5.0,
            ),
            (
                "orders.archer_volley_cooldown_share",
                self.archer_volley_cooldown_share,
                0.0,
                2.0,
            ),
            (
                "orders.warrior_lunge_distance",
                self.warrior_lunge_distance,
                0.0,
                20.0,
            ),
            (
                "orders.warrior_lunge_damage_mult",
                self.warrior_lunge_damage_mult,
                0.0,
                5.0,
            ),
            (
                "orders.warrior_lunge_stamina_share",
                self.warrior_lunge_stamina_share,
                0.0,
                2.0,
            ),
            (
                "orders.warrior_lunge_ai_coherence",
                self.warrior_lunge_ai_coherence,
                0.0,
                1.0,
            ),
            (
                "orders.auto_face_arc_deg",
                self.auto_face_arc_deg,
                0.0,
                180.0,
            ),
            (
                "orders.auto_face_rate_deg_per_sec",
                self.auto_face_rate_deg_per_sec,
                0.0,
                360.0,
            ),
            (
                "orders.auto_face_range_metres",
                self.auto_face_range_metres,
                0.0,
                200.0,
            ),
        ] {
            check_range(name, value, min, max)?;
        }
        Ok(())
    }
}

/// One tuning range check, shared by the orders/archery validators.
fn check_range(name: &str, value: f32, min: f32, max: f32) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "tuning: {name} is {value}, but must be from {min} to {max}"
        ))
    }
}

/// Archer shot selection (M6 playtest fixes): direct flat when the
/// lane is clear and the cluster is not worth an arc; arcing when the
/// lane is blocked, the target is past flat range, or the cluster
/// value beats the direct shot. The arc is priced in stamina,
/// cooldown and arrows so one bow cannot kite twenty by arcing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArcheryTuning {
    /// Metres from the shot lane a body still blocks a direct shot.
    pub lane_width_metres: f32,
    /// Metres around the target whose enemies count as the cluster.
    pub arc_cluster_radius: f32,
    /// Expected share of a direct shot's damage that lands.
    pub direct_expected_share: f32,
    /// Expected share of one arcing arrow that lands in the cluster.
    pub arc_hit_share: f32,
    /// Stamina an arcing shot costs at the loose.
    pub arc_stamina: f32,
    /// Steps after an arcing shot before another arc may start.
    pub arc_cooldown_steps: u16,
    /// Arrows in an ordinary arcing multishot, each paid from the
    /// quiver, each at this damage share.
    pub arc_multishot_count: u16,
    pub arc_arrow_damage_share: f32,
    /// Scatter multiplier on an ordinary arc. 1 is the bow's circle.
    pub arc_scatter_mult: f32,
    /// Arc-cooldown multiplier when the shooter could not pay.
    pub arc_exhausted_cooldown_mult: f32,
    /// Friends within this many scatter radii make an arc unsafe.
    pub friend_risk_scatter_share: f32,
    /// At or below this many arrows an archer is low: she seeks the
    /// nearest ground arrow or fallen quiver when it is safe, and
    /// walk-over pickup tops her up to here. 0 scavenges only empty.
    #[serde(default = "scavenge_below_arrows")]
    pub scavenge_below_arrows: u16,
    /// Metres an archer will detour for arrows. Past this the source
    /// is not hers to chase; her order keeps her.
    #[serde(default = "scavenge_max_distance_metres")]
    pub scavenge_max_distance_metres: f32,
    /// No standing enemy this close to the archer while she
    /// scavenges: under threat she fights or kites instead.
    #[serde(default = "scavenge_safe_enemy_metres")]
    pub scavenge_safe_enemy_metres: f32,
    /// No standing enemy this close to the arrows themselves: a
    /// source under the enemy line is not safe however far she is.
    #[serde(default = "scavenge_source_safe_enemy_metres")]
    pub scavenge_source_safe_enemy_metres: f32,
    /// Bows of one squad that may claim the same target before the
    /// rest spread to the next shootable enemy. An explicit Focus
    /// order and a lone remaining enemy are not capped. 0 is no cap:
    /// every bow on one man, the old pile-on.
    #[serde(default = "max_shooters_per_target")]
    pub max_shooters_per_target: u16,
    /// How a held draw steadies, and what disturbs it.
    #[serde(default)]
    pub aim: AimTuning,
}

/// Serde defaults for the scavenge rows, so a tuning file written
/// before they existed still loads at the shipped values.
fn scavenge_below_arrows() -> u16 {
    4
}
fn scavenge_max_distance_metres() -> f32 {
    16.0
}
fn scavenge_safe_enemy_metres() -> f32 {
    12.0
}
fn scavenge_source_safe_enemy_metres() -> f32 {
    8.0
}
fn max_shooters_per_target() -> u16 {
    2
}

impl Default for ArcheryTuning {
    fn default() -> Self {
        Self {
            lane_width_metres: 0.7,
            arc_cluster_radius: 3.0,
            direct_expected_share: 0.9,
            arc_hit_share: 0.55,
            arc_stamina: 18.0,
            arc_cooldown_steps: 300,
            arc_multishot_count: 3,
            arc_arrow_damage_share: 0.6,
            arc_scatter_mult: 1.0,
            arc_exhausted_cooldown_mult: 1.5,
            friend_risk_scatter_share: 2.0,
            scavenge_below_arrows: scavenge_below_arrows(),
            scavenge_max_distance_metres: scavenge_max_distance_metres(),
            scavenge_safe_enemy_metres: scavenge_safe_enemy_metres(),
            scavenge_source_safe_enemy_metres: scavenge_source_safe_enemy_metres(),
            max_shooters_per_target: max_shooters_per_target(),
            aim: AimTuning::default(),
        }
    }
}

impl ArcheryTuning {
    pub(super) fn validate(&self) -> Result<(), String> {
        self.aim.validate()?;
        for (name, value, min, max) in [
            (
                "archery.lane_width_metres",
                self.lane_width_metres,
                0.0,
                10.0,
            ),
            (
                "archery.arc_cluster_radius",
                self.arc_cluster_radius,
                0.0,
                50.0,
            ),
            (
                "archery.direct_expected_share",
                self.direct_expected_share,
                0.0,
                2.0,
            ),
            ("archery.arc_hit_share", self.arc_hit_share, 0.0, 2.0),
            ("archery.arc_stamina", self.arc_stamina, 0.0, 200.0),
            (
                "archery.arc_arrow_damage_share",
                self.arc_arrow_damage_share,
                0.0,
                2.0,
            ),
            ("archery.arc_scatter_mult", self.arc_scatter_mult, 0.0, 5.0),
            (
                "archery.arc_exhausted_cooldown_mult",
                self.arc_exhausted_cooldown_mult,
                0.0,
                5.0,
            ),
            (
                "archery.friend_risk_scatter_share",
                self.friend_risk_scatter_share,
                0.0,
                10.0,
            ),
            (
                "archery.scavenge_max_distance_metres",
                self.scavenge_max_distance_metres,
                0.0,
                100.0,
            ),
            (
                "archery.scavenge_safe_enemy_metres",
                self.scavenge_safe_enemy_metres,
                0.0,
                100.0,
            ),
            (
                "archery.scavenge_source_safe_enemy_metres",
                self.scavenge_source_safe_enemy_metres,
                0.0,
                100.0,
            ),
        ] {
            check_range(name, value, min, max)?;
        }
        Ok(())
    }
}
