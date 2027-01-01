//! Dynamic overlay paint (M8 deforming ground): blood, churned
//! earth and a placed bridge deck, as transparent tile pictures
//! over the painted ground. The sim owns the state — which tile,
//! which kind, how strong — and this only decides what a strength
//! looks like: more blood is darker and wider, churned ground is
//! scuffed brown, a deck is the bridge tile itself. No rules
//! here; a bucket is a picture key, not a pace.

use sim::terrain::{OverlayKind, TerrainKind};

use super::{Canvas, Rng, TileLook, tile};

/// Strength buckets a picture is painted for, so the art cache
/// holds eight pictures a kind, not 256. Thresholds are uneven
/// on purpose: blood accumulates a few points a hurt and a
/// small pool a death, so the low buckets must separate a
/// scratch, a wound and one death, while the top buckets are
/// ground many men died on.
pub const BUCKETS: u8 = 8;

/// The bucket one strength paints as.
pub fn bucket(strength: u8) -> u8 {
    match strength {
        0..=7 => 0,
        8..=23 => 1,
        24..=47 => 2,
        48..=79 => 3,
        80..=119 => 4,
        120..=169 => 5,
        170..=219 => 6,
        _ => 7,
    }
}

/// Bucket at which a blood pool is wide enough to join a
/// neighbour pool of the same weight.
pub const POOL_JOIN_BUCKET: u8 = 3;

/// One overlay tile's picture, `px` square RGBA, transparent
/// where nothing has happened to the ground. `variant` is the
/// tile's own variant, so neighbouring splats differ and a
/// reloaded battle looks the same.
/// `joins` is a neighbour mask (north, east, south, west bits)
/// for blood pools heavy enough to connect across the tile edge.
pub fn overlay(kind: OverlayKind, bucket: u8, variant: u8, joins: u8, px: u32) -> Vec<u8> {
    let bucket = bucket.min(BUCKETS - 1);
    if kind == OverlayKind::Bridge {
        // A placed deck is the bridge tile, rails and all, laid
        // over whatever it crosses.
        return tile(
            TileLook {
                kind: TerrainKind::Bridge,
                edges: [Some(TerrainKind::Bridge); 4],
                variant,
                level: 0,
                south_drop: 0,
            },
            px,
        );
    }
    let side = i32::try_from(px.max(4)).unwrap_or(32);
    let mut canvas = Canvas::new(side, side);
    let mut rng = Rng(0x0b10_0d00 ^ (u32::from(variant) * 7919) ^ (u32::from(bucket) * 104_729));
    // Faint at a scratch, near-opaque where men fell in a heap.
    let alpha = 30 + bucket * 30;
    match kind {
        OverlayKind::Blood => {
            // Blotches, wider and more of them as strength grows.
            for _ in 0..3 + i32::from(bucket) {
                let cx = side / 4 + rng.below(side / 2);
                let cy = side / 4 + rng.below(side / 2);
                let rx = (side / 8 + rng.below(side / 6) + i32::from(bucket)).max(1);
                let ry = (rx * 2 / 3).max(1);
                canvas.ellipse_alpha(cx, cy, rx, ry, [92, 16, 20], alpha);
                canvas.ellipse_alpha(
                    cx,
                    cy,
                    (rx / 2).max(1),
                    (ry / 2).max(1),
                    [138, 26, 28],
                    alpha,
                );
            }
            // Heavy pools reach the tile edge toward equally
            // heavy neighbours, so a killing ground reads as one
            // connected pool, not a grid of separate splats.
            if bucket >= POOL_JOIN_BUCKET {
                let reach = side / 2;
                let width = (side / 6 + i32::from(bucket)).max(2);
                for (bit, dx, dy) in [(1u8, 0, -1), (2, 1, 0), (4, 0, 1), (8, -1, 0)] {
                    if joins & bit != 0 {
                        canvas.ellipse_alpha(
                            side / 2 + dx * reach / 2,
                            side / 2 + dy * reach / 2,
                            if dx == 0 { width } else { reach / 2 },
                            if dy == 0 { width } else { reach / 2 },
                            [92, 16, 20],
                            alpha,
                        );
                    }
                }
            }
            // Spatter round the pool.
            for _ in 0..4 + i32::from(bucket) * 2 {
                let x = rng.below(side);
                let y = rng.below(side);
                canvas.put_alpha(x, y, [110, 20, 24], alpha);
            }
        }
        OverlayKind::Churned => {
            // Scuffed, torn earth: brown streaks and clods.
            for _ in 0..4 + i32::from(bucket) {
                let cx = side / 5 + rng.below(side * 3 / 5);
                let cy = side / 5 + rng.below(side * 3 / 5);
                let rx = (side / 6 + rng.below(side / 5)).max(1);
                canvas.ellipse_alpha(cx, cy, rx, (rx / 2).max(1), [90, 64, 38], alpha);
            }
            for _ in 0..3 + i32::from(bucket) {
                let x = rng.below(side * 3 / 4);
                let y = rng.below(side);
                for step in 0..side / 4 {
                    canvas.put_alpha(x + step, y, [70, 48, 28], alpha);
                }
            }
        }
        OverlayKind::Bridge => unreachable!("the deck returned above"),
    }
    canvas.bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_sum(data: &[u8]) -> u64 {
        data.chunks(4).map(|p| u64::from(p[3])).sum()
    }

    #[test]
    fn blood_darkens_with_strength_and_a_deck_is_opaque() {
        let faint = overlay(OverlayKind::Blood, 0, 1, 0, 32);
        let soaked = overlay(OverlayKind::Blood, 7, 1, 0, 32);
        assert!(alpha_sum(&soaked) > alpha_sum(&faint) * 2);
        // Transparent where nothing happened: corners stay clear
        // at low strength, so blood reads as a splat, not a tile.
        assert_eq!(faint[3], 0);
        let churned = overlay(OverlayKind::Churned, 4, 2, 0, 32);
        assert!(alpha_sum(&churned) > 0);
        let deck = overlay(OverlayKind::Bridge, 0, 1, 0, 32);
        assert!(
            deck.chunks(4).all(|p| p[3] == 255),
            "a placed deck covers the water"
        );
        // Same key, same picture.
        assert_eq!(soaked, overlay(OverlayKind::Blood, 7, 1, 0, 32));
        assert_eq!(bucket(0), 0);
        assert_eq!(bucket(255), 7);
        // Gradual levels: a scratch, a wound, one death, soaked.
        assert!(bucket(4) < bucket(14));
        assert!(bucket(14) < bucket(24));
        assert!(bucket(24) < bucket(120));
        // A joined pool paints more than the same pool alone.
        let joined = overlay(OverlayKind::Blood, 5, 1, 0b1111, 32);
        let alone = overlay(OverlayKind::Blood, 5, 1, 0, 32);
        assert!(alpha_sum(&joined) > alpha_sum(&alone));
    }
}
