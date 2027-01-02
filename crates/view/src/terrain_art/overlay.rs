//! Dynamic overlay paint (M8 deforming ground): blood, churned
//! earth and a placed bridge deck, as transparent tile pictures
//! over the painted ground. The sim owns the state — which tile,
//! which kind, how strong — and this only decides what a strength
//! looks like: more blood is darker and wider, churned ground is
//! scuffed brown, a deck is the bridge tile itself. No rules
//! here; a bucket is a picture key, not a pace.
//!
//! Blood pools autotile by depth: a pool's joins carry each
//! neighbour pool's bucket, and the joined pools paint as one
//! pile — a single blob whose waist across the shared edge is as
//! wide as the blood at both ends, deepening toward the deeper
//! end. Not channels between splats: where many men died, the
//! ground is one big pool with deep and shallow places.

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

/// Bucket at which a blood pool is wide enough to merge with a
/// neighbouring pool into one pile. One death (bucket 2) already
/// reaches a neighbour; a scratch does not.
pub const POOL_JOIN_BUCKET: u8 = 2;

/// Join directions in order: north, east, south, west, then the
/// diagonals. A join value is the neighbour pool's bucket + 1,
/// or 0 for no flow that way.
pub const JOIN_DIRS: [(i32, i32); 8] = [
    (0, 1),
    (1, 0),
    (0, -1),
    (-1, 0),
    (1, 1),
    (1, -1),
    (-1, -1),
    (-1, 1),
];

/// How opaque and how wide a pool of this bucket paints.
fn depth(bucket: u8) -> (u8, f32) {
    let alpha = 36 + bucket * 28;
    let radius = 0.16 + 0.045 * f32::from(bucket);
    (alpha.min(232), radius)
}

/// One overlay tile's picture, `px` square RGBA, transparent
/// where nothing has happened to the ground. `variant` is the
/// tile's own variant, so neighbouring splats differ and a
/// reloaded battle looks the same. `joins` carries each
/// neighbouring blood pool's bucket + 1 by direction (see
/// `JOIN_DIRS`), so joined pools paint as one pile.
pub fn overlay(kind: OverlayKind, bucket: u8, variant: u8, joins: [u8; 8], px: u32) -> Vec<u8> {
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
    let (alpha, _) = depth(bucket);
    match kind {
        OverlayKind::Blood => blood(&mut canvas, &mut rng, bucket, variant, joins),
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

/// One blood pool, painted as a field rather than a shape: this
/// pool and every joined neighbour pool are centres with a reach
/// set by their bucket, and a pixel is blood where the centres'
/// combined pull passes a threshold. Two pools side by side
/// therefore merge into one pile with a wide waist across the
/// seam — no channel, no neck — and the depth at a pixel is the
/// pull-weighted bucket of the centres that reach it, so the
/// pile deepens toward where the dying was heaviest. A lone pool
/// is a lobed splat; a killing ground is one big pool.
fn blood(canvas: &mut Canvas, rng: &mut Rng, bucket: u8, variant: u8, joins: [u8; 8]) {
    let side = canvas.width;
    let reach = |b: u8| side as f32 * (0.16 + 0.042 * f32::from(b));
    // Centres wander a little by variant; a neighbour's centre is
    // taken at its tile's middle, which is where its own picture
    // puts the pile's weight, near enough for the waist to meet.
    let cx = side / 2 + (i32::from(variant % 5) - 2);
    let cy = side / 2 + (i32::from(variant / 5 % 5) - 2);
    let mut centres: Vec<(f32, f32, f32, u8)> = vec![(cx as f32, cy as f32, reach(bucket), bucket)];
    for ((dx, dy), &join) in JOIN_DIRS.iter().zip(&joins) {
        if join == 0 {
            continue;
        }
        let neighbour = (join - 1).min(BUCKETS - 1);
        // Picture rows run north to south, so +y in the world is
        // up the picture.
        // A diagonal neighbour's weight sits toward the shared
        // corner, so the two piles meet there instead of leaving
        // a dry notch between four pools.
        let step = if *dx != 0 && *dy != 0 { 0.8 } else { 1.0 };
        centres.push((
            cx as f32 + *dx as f32 * side as f32 * step,
            cy as f32 - *dy as f32 * side as f32 * step,
            reach(neighbour),
            neighbour,
        ));
    }
    for y in 0..side {
        for x in 0..side {
            // Combined pull, and the depth it implies. The 1.3
            // power is what makes the waist wide: two equal
            // pools meet across most of their shared edge, the
            // way one pile would, instead of touching at a neck.
            let (mut pull, mut depth_sum) = (0.0f32, 0.0f32);
            for &(px, py, r, b) in &centres {
                let d = ((x as f32 - px).powi(2) + (y as f32 - py).powi(2))
                    .sqrt()
                    .max(1.0);
                let p = (r / d).powf(1.3);
                pull += p;
                depth_sum += p * f32::from(b);
            }
            // A lobed edge: the threshold breathes with angle, so
            // the pile's rim is organic, never a ruled circle.
            let angle = (y - cy) as f32;
            let angle = angle.atan2((x - cx) as f32);
            let threshold = 1.0
                + 0.08 * (angle * 5.0 + f32::from(variant) * 0.7).sin()
                + 0.05 * (angle * 9.0 - f32::from(variant)).sin();
            if pull <= threshold {
                continue;
            }
            let depth_bucket = (depth_sum / pull).clamp(0.0, 7.0);
            let base_alpha = 36.0 + 28.0 * depth_bucket;
            // Rim paler, body full, core darkest where the pull
            // is strongest — shaded smoothly by pull and depth,
            // so the pile is a gradient, never a target of rings.
            let deep = ((pull - threshold) / 6.0).clamp(0.0, 1.0);
            let colour = [
                (118.0 - 30.0 * deep) as u8,
                (27.0 - 11.0 * deep) as u8,
                (29.0 - 10.0 * deep) as u8,
            ];
            let alpha = (base_alpha * (0.78 + 0.28 * deep)).min(244.0) as u8;
            canvas.put_alpha(x, y, colour, alpha);
        }
    }
    // Spatter round the pile, denser where the fighting was
    // heaviest.
    let (alpha, _) = depth(bucket);
    for _ in 0..4 + i32::from(bucket) * 3 {
        let x = rng.below(side);
        let y = rng.below(side);
        if canvas.get(x, y).is_none() {
            canvas.put_alpha(x, y, [110, 20, 24], alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_sum(data: &[u8]) -> u64 {
        data.chunks(4).map(|p| u64::from(p[3])).sum()
    }

    #[test]
    fn blood_darkens_with_strength_and_a_deck_is_opaque() {
        let faint = overlay(OverlayKind::Blood, 0, 1, [0; 8], 32);
        let soaked = overlay(OverlayKind::Blood, 7, 1, [0; 8], 32);
        assert!(alpha_sum(&soaked) > alpha_sum(&faint) * 2);
        // Transparent where nothing happened: corners stay clear
        // at low strength, so blood reads as a splat, not a tile.
        assert_eq!(faint[3], 0);
        let churned = overlay(OverlayKind::Churned, 4, 2, [0; 8], 32);
        assert!(alpha_sum(&churned) > 0);
        let deck = overlay(OverlayKind::Bridge, 0, 1, [0; 8], 32);
        assert!(
            deck.chunks(4).all(|p| p[3] == 255),
            "a placed deck covers the water"
        );
        // Same key, same picture.
        assert_eq!(soaked, overlay(OverlayKind::Blood, 7, 1, [0; 8], 32));
        assert_eq!(bucket(0), 0);
        assert_eq!(bucket(255), 7);
        // Gradual levels: a scratch, a wound, one death, soaked.
        assert!(bucket(4) < bucket(14));
        assert!(bucket(14) < bucket(24));
        assert!(bucket(24) < bucket(120));
        // A joined pool paints more than the same pool alone, and
        // the pile reaches the joined edge across a wide waist —
        // one big pool, not a channel between splats. Joins carry
        // the neighbour's bucket + 1 in N, E, S, W, NE, SE, SW, NW
        // order, so depth deepens toward the heavier end.
        let joined = overlay(OverlayKind::Blood, 5, 1, [6, 6, 6, 6, 0, 0, 0, 0], 32);
        let alone = overlay(OverlayKind::Blood, 5, 1, [0; 8], 32);
        assert!(alpha_sum(&joined) > alpha_sum(&alone));
        let east_edge = joined.chunks(4).nth(16 * 32 + 31).unwrap()[3];
        assert!(east_edge > 0, "blood pile stops short of the edge");
        // The waist is wide: most of the shared edge is blood,
        // where a channel would touch at a neck a few pixels wide.
        let waist = (0..32)
            .filter(|&y| joined.chunks(4).nth(y * 32 + 31).unwrap()[3] > 40)
            .count();
        assert!(waist >= 16, "joined pools meet at a neck: {waist}/32 rows");
        // A deeper neighbour makes a heavier pile than a shallow
        // one, and a diagonal join reaches the corner.
        let shallow = overlay(OverlayKind::Blood, 5, 1, [0, 2, 0, 0, 0, 0, 0, 0], 32);
        let deep = overlay(OverlayKind::Blood, 5, 1, [0, 8, 0, 0, 0, 0, 0, 0], 32);
        assert!(
            alpha_sum(&deep) > alpha_sum(&shallow),
            "depth does not flow"
        );
        let diagonal = overlay(OverlayKind::Blood, 5, 1, [0, 0, 0, 0, 6, 0, 0, 0], 32);
        let corner = diagonal.chunks(4).nth(31).unwrap()[3];
        assert!(corner > 0, "diagonal pool does not reach the corner");
    }
}
