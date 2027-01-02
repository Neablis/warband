//! How a held draw steadies an arrow, and what disturbs it. The sums are in
//! `arrows/aim.rs`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AimTuning {
    /// Whole cone of a shot not yet aimed, in degrees.
    pub wide_cone: f32,
    /// Whole cone of a full aim, before skills, in degrees.
    pub full_cone: f32,
    /// Radius of an unaimed arc's circle at 30 m. The full aim is the bow's
    /// `scatter_at_30`.
    pub wide_circle: f32,
    /// A full aim takes this many times the skills' draw, at 10 DEX.
    pub draws_to_aim: f32,
    /// Share faster a point of DEX over 10 makes the aim.
    pub per_dex: f32,
    /// An enemy this close shakes the aim.
    pub pressure_metres: f32,
    /// Degrees the cone widens under pressure, and what the circle is multiplied by.
    pub pressure_cone: f32,
    pub pressure_circle: f32,
    /// The same at 1 stamina or less.
    pub tired_cone: f32,
    pub tired_circle: f32,
    /// No cone is wider than this, in degrees.
    pub max_cone: f32,
    /// A computer archer past full draw looses at this much stamina rather
    /// than run dry.
    pub tired_loose_stamina: f32,
    /// Extra metres an archer the computer shoots for leaves round a friend
    /// before it will shoot: beside a flat shot's lane, and round an arc's
    /// target. The possessed soldier is not held back.
    pub friend_gap: f32,
}

impl Default for AimTuning {
    fn default() -> Self {
        Self {
            wide_cone: 30.0,
            full_cone: 5.0,
            wide_circle: 1.92,
            draws_to_aim: 2.4,
            per_dex: 0.09,
            pressure_metres: 7.0,
            pressure_cone: 10.0,
            pressure_circle: 1.5,
            tired_cone: 15.0,
            tired_circle: 2.0,
            max_cone: 45.0,
            tired_loose_stamina: 10.0,
            friend_gap: 0.35,
        }
    }
}

impl AimTuning {
    pub(super) fn validate(&self) -> Result<(), String> {
        for (name, value, max) in [
            ("wide_cone", self.wide_cone, 90.0),
            ("full_cone", self.full_cone, 90.0),
            ("wide_circle", self.wide_circle, 20.0),
            ("draws_to_aim", self.draws_to_aim, 10.0),
            ("per_dex", self.per_dex, 0.11),
            ("pressure_metres", self.pressure_metres, 100.0),
            ("pressure_cone", self.pressure_cone, 90.0),
            ("pressure_circle", self.pressure_circle, 5.0),
            ("tired_cone", self.tired_cone, 90.0),
            ("tired_circle", self.tired_circle, 5.0),
            ("max_cone", self.max_cone, 90.0),
            ("tired_loose_stamina", self.tired_loose_stamina, 200.0),
            ("friend_gap", self.friend_gap, 5.0),
        ] {
            if !(0.0..=max).contains(&value) {
                return Err(format!(
                    "tuning: archery.aim.{name} is {value}, but must be from 0 to {max}"
                ));
            }
        }
        Ok(())
    }
}
