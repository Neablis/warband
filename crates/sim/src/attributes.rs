//! What attributes are worth, and what a soldier with none of their own has.
//! A level is only attributes (ADR-005): no fight rule reads it.

use crate::stats::Abilities;
use crate::troops::TroopKind;

/// What a score multiplies by: `per_point` more for each point over 10, the
/// same less for each point under it.
pub fn straight(score: i16, per_point: f32) -> f32 {
    1.0 + per_point * (f32::from(score) - f32::from(Abilities::START.str_))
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
