//! What a level is worth to others: its price, and how the AI judges a threat
//! (`feared`). It is not a soldier's strength, which is their attributes
//! (`attributes`). Nerve's `shock_per_level` and `level_weight` also read the
//! level, because they are about what others make of a reputation.

use crate::maths;

/// What a fighter of this level is predicted to be worth. Level 0 counts as level 1.
pub fn points(level: u8) -> f32 {
    maths::powf(2.0, (f32::from(level.max(1)) - 1.0) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_double_every_two_levels() {
        assert_eq!(points(1), 1.0);
        assert!((points(5) - 4.0).abs() < 1e-4);
        assert!((points(9) - 16.0).abs() < 1e-3);
        assert!((points(20) - 724.0).abs() < 1.0);
    }

    #[test]
    fn level_zero_counts_as_level_one() {
        assert_eq!(points(0), points(1));
    }
}
