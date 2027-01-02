//! What attributes are worth, and what a soldier with none of their own has.
//! A level is only attributes (ADR-005): no fight rule reads it.

use crate::maths;
use crate::stats::{Abilities, class_base};
use crate::troops::TroopKind;

/// What `points` above the class base multiply by: 8 of them double it, and
/// below the base it divides the same way. Held where the result stays finite.
pub fn doubling(points: i16) -> f32 {
    // 508 is 2 a level up to level 255, and 2 to the 127th still fits.
    maths::powf(2.0, f32::from(points.clamp(-508, 508)) / 4.0).sqrt()
}

/// The scores of a soldier whose file gives none: the weapon's base, 2 a level
/// in the weapon's own attribute and in CON, and for a veteran the Charisma
/// their aura needs.
pub fn placed(weapon: TroopKind, level: u8) -> Abilities {
    let grown = 2 * (i16::from(level.max(1)) - 1);
    let mut scores = class_base(weapon);
    match weapon {
        TroopKind::Shield | TroopKind::Warrior => scores.str_ += grown,
        TroopKind::Archer => scores.dex += grown,
    }
    scores.con += grown;
    let veteran = match level {
        0..=4 => scores.cha,
        5 => 14,
        6 => 15,
        7 => 17,
        8 => 18,
        9.. => 20,
    };
    scores.cha = scores.cha.max(veteran);
    scores
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::power::points;

    #[test]
    fn two_points_a_level_is_the_square_root_of_that_levels_points_to_the_bit() {
        for level in 1..=u8::MAX {
            let placed = 2 * (i16::from(level) - 1);
            assert_eq!(
                doubling(placed).to_bits(),
                points(level).sqrt().to_bits(),
                "level {level}"
            );
        }
    }

    #[test]
    fn any_number_of_points_stays_finite_and_above_nothing() {
        for points in [i16::MIN, -998, 998, i16::MAX] {
            let value = doubling(points);
            assert!(value.is_finite() && value > 0.0, "{points}: {value}");
        }
    }
}
