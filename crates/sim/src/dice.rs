//! The only place randomness comes from, so that a seed fixes a whole fight.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

pub struct Dice(ChaCha8Rng);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(ChaCha8Rng::seed_from_u64(seed))
    }

    /// True with probability `p`, from 0 (never) to 1 (always).
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    /// From `lo` up to, but not including, `hi`.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// From 0 up to, but not including, 1.
    fn unit(&mut self) -> f32 {
        let [_, _, low, high] = self.0.next_u32().to_le_bytes();
        f32::from(u16::from_le_bytes([low, high])) / 65536.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rolls(seed: u64) -> Vec<f32> {
        let mut dice = Dice::new(seed);
        (0..100).map(|_| dice.range(2.0, 5.0)).collect()
    }

    #[test]
    fn the_seed_decides_the_rolls() {
        assert_eq!(rolls(3), rolls(3));
        assert_ne!(rolls(3), rolls(4));
    }

    #[test]
    fn rolls_stay_in_their_range() {
        assert!(rolls(3).iter().all(|r| (2.0..5.0).contains(r)));
    }

    #[test]
    fn chance_follows_the_probability() {
        let mut dice = Dice::new(1);
        let mut hits = |p| (0..1000).filter(|_| dice.chance(p)).count();
        assert_eq!(hits(0.0), 0);
        assert_eq!(hits(1.0), 1000);
        // Measured 0.25 over 1000 rolls; chance alone stays well inside this.
        assert!((200..300).contains(&hits(0.25)));
    }
}
