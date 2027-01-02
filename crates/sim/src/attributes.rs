//! What attributes are worth, and what a soldier with none of their own has.
//! A level is only attributes (ADR-005): no fight rule reads it.

use crate::stats::Abilities;
use crate::troops::TroopKind;

/// What a score multiplies by: `per_point` more for each point over 10, the
/// same less for each point under it.
pub fn straight(score: i16, per_point: f32) -> f32 {
    1.0 + per_point * (f32::from(score) - f32::from(Abilities::START.str_))
}

/// A point of STR, CON or a bow's DEX, and what a point past `STEEP_ABOVE` adds
/// to it. A level 20 reaches 43, so only a soldier raised past that is on the
/// steep part. At 0.022 a maxed quick (100.3) still fells a recruit (100).
const PER_POINT: f32 = 0.02;
const STEEP_EXTRA: f32 = 0.022;
const STEEP_ABOVE: i16 = 43;

/// What STR multiplies melee damage by, CON health and guard, and DEX arrow
/// damage: 2% a point, and 4.2% a point above 43.
pub fn might(score: i16) -> f32 {
    straight(score, PER_POINT) + STEEP_EXTRA * f32::from((score - STEEP_ABOVE).max(0))
}

/// The scores of a soldier whose file gives none: the start, and 4 points a
/// level. A veteran's Charisma comes first, out of those points. What is left
/// goes half to the weapon's attribute and half to CON, an odd one to the
/// weapon's.
pub fn placed(weapon: TroopKind, level: u8) -> Abilities {
    let start = Abilities::START;
    let points = 4 * (i16::from(level.max(1)) - 1);
    let cha = match level {
        0..=4 => start.cha,
        5 => 14,
        6 => 15,
        7 => 17,
        8 => 18,
        9.. => 20,
    };
    let rest = points - (cha - start.cha);
    let top = |score: i16| score.min(Abilities::TOP);
    let mut scores = Abilities { cha, ..start };
    let arm = match weapon {
        TroopKind::Shield | TroopKind::Warrior => &mut scores.str_,
        TroopKind::Archer => &mut scores.dex,
    };
    *arm = top(*arm + (rest + 1) / 2);
    scores.con = top(scores.con + rest / 2);
    scores
}
