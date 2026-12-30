//! How strong a level is.

use crate::maths;

/// What a fighter of this level is predicted to be worth. Level 0 counts as level 1.
pub fn points(level: u8) -> f32 {
    maths::powf(2.0, (f32::from(level.max(1)) - 1.0) / 2.0)
}

/// What offense and durability are multiplied by: the square root of the points.
/// Stamina is left out on purpose, since it is what eventually stops a hero.
pub fn stat_mult(level: u8) -> f32 {
    points(level).sqrt()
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

    #[test]
    fn stats_grow_by_square_root_of_points() {
        assert!((stat_mult(9) - 4.0).abs() < 1e-3);
    }
}
