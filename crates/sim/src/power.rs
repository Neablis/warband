//! What a soldier is worth: as a price, as experience and as a threat the AI
//! judges (`feared`). It comes from scores and gear, never from the level
//! (ADR-005). All gear is worth 1.00 today, so it is not here yet, and Charisma,
//! INT, WIS and skills add nothing.
//!
//! The level is still read for two things: what the next level costs, through
//! `points`, and nerve's `shock_per_level` and `level_weight`, which are about
//! what others make of a reputation.

use crate::attributes::straight;
use crate::stats::Abilities;
use crate::troops::TroopKind;

/// Offence times durability.
pub fn worth(weapon: TroopKind, scores: Abilities) -> f32 {
    let offence = match weapon {
        TroopKind::Shield | TroopKind::Warrior => straight(scores.str_, 0.02),
        TroopKind::Archer => straight(scores.dex, 0.02),
    };
    let hit = offence * straight(scores.dex, 0.01);
    let stand = straight(scores.con, 0.02);
    hit * stand
}

/// What an ordinary soldier of this level is worth: a sword with 2 STR and
/// 2 CON a level. Only the cost of a level reads it. Level 0 counts as level 1.
pub fn points(level: u8) -> f32 {
    let grown = 1.0 + 0.04 * (f32::from(level.max(1)) - 1.0);
    grown * grown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_zero_counts_as_level_one() {
        assert_eq!(points(0), points(1));
    }
}
