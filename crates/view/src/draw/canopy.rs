//! The forest canopy over the fighters, and what its fade costs.
//!
//! Troops in a wood are under its leaves; `fade_canopy` thins the
//! leaves where they stand so the fight stays readable. The worry
//! is a big battle: every canopy tile measuring its nearest of 500
//! fighters, every frame, is tiles × fighters work for a picture
//! effect. Two answers, both here:
//!
//! - The fade only reaches 11 m (`canopy_alpha` is solid past
//!   it), so standing fighters are bucketed into 11 m cells and a
//!   tile only measures the fighters in its own and neighbouring
//!   cells. Exact, not an approximation: nobody further away can
//!   change the alpha.
//! - `CanopyFade` is the quality knob. `Auto` (the default)
//!   updates the fade every frame while the work is small and
//!   degrades to every second, then every fourth frame as tiles ×
//!   standing grows — the clearing still opens, a frame or three
//!   later. `Full` never degrades. `Off` stops fading entirely:
//!   the whole canopy sits at the veil alpha, troops always
//!   readable, no per-frame measuring at all. That is the switch
//!   to throw if transparency ever does hurt in a big battle.
//!
//! Measured by `examples/canopy_bench.rs` at 500 standing.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::SimState;
use crate::terrain_art;

/// How the canopy fade is paid for. A picture setting only: it
/// changes no fight, so it lives in the view, not the sim.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CanopyFade {
    /// Every frame while the work is small; degrade the update
    /// rate, never the picture, as the battle grows.
    #[default]
    Auto,
    /// Fade every frame whatever the army size.
    Full,
    /// No fade: one veil alpha over the whole wood, no measuring.
    Off,
}

impl CanopyFade {
    /// The word the panel and `--canopy-fade` use for it.
    pub fn label(self) -> &'static str {
        match self {
            CanopyFade::Auto => "auto",
            CanopyFade::Full => "full",
            CanopyFade::Off => "off",
        }
    }

    /// The next setting round the toggle.
    pub fn next(self) -> CanopyFade {
        match self {
            CanopyFade::Auto => CanopyFade::Full,
            CanopyFade::Full => CanopyFade::Off,
            CanopyFade::Off => CanopyFade::Auto,
        }
    }

    /// Reads the `--canopy-fade` word back.
    pub fn from_label(word: &str) -> Option<CanopyFade> {
        [CanopyFade::Auto, CanopyFade::Full, CanopyFade::Off]
            .into_iter()
            .find(|quality| quality.label() == word)
    }
}

/// Frames between fade updates for `tiles` canopy sprites and
/// `standing` fighters. Zero means never: off. The auto steps are
/// set so a company in a wood (a few hundred tiles, tens standing)
/// fades every frame, 500 standing under a few hundred tiles every
/// second frame, and a dense wood at army scale every fourth —
/// at 60 frames a second the clearing lags by at most 50 ms,
/// under a marching squad's own step.
pub fn fade_stride(quality: CanopyFade, tiles: usize, standing: usize) -> u32 {
    match quality {
        CanopyFade::Full => 1,
        CanopyFade::Off => 0,
        CanopyFade::Auto => match tiles.saturating_mul(standing) {
            0..=60_000 => 1,
            60_001..=300_000 => 2,
            _ => 4,
        },
    }
}

/// How far the fade reaches: `canopy_alpha` is solid at and past
/// this, so it is also the bucket size — a fighter more than one
/// cell away cannot thin a tile.
const REACH: f32 = 11.0;

fn cell(at: Vec2) -> (i32, i32) {
    ((at.x / REACH).floor() as i32, (at.y / REACH).floor() as i32)
}

/// The alpha for each canopy tile centre, from the nearest
/// standing fighter. Bucketed, so the cost is tiles × fighters
/// within reach, not tiles × everyone; the answer is the same
/// nearest-fighter alpha the unbucketed scan gave.
pub fn canopy_alphas(tiles: &[Vec2], standing: &[Vec2]) -> Vec<f32> {
    // A hash map, not ordered: the answer is a minimum, so bucket
    // order cannot change it (invariant 4 is the sim's, and this
    // is a picture either way).
    let mut buckets: HashMap<(i32, i32), Vec<Vec2>> = HashMap::with_capacity(standing.len());
    for pos in standing {
        buckets.entry(cell(*pos)).or_default().push(*pos);
    }
    tiles
        .iter()
        .map(|tile| {
            let (cx, cy) = cell(*tile);
            let mut nearest_sq = f32::INFINITY;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if let Some(near) = buckets.get(&(cx + dx, cy + dy)) {
                        for pos in near {
                            nearest_sq = nearest_sq.min(pos.distance_squared(*tile));
                            if nearest_sq <= 4.0 {
                                // Inside the veil radius: it cannot
                                // thin further.
                                return terrain_art::canopy_alpha(nearest_sq.sqrt());
                            }
                        }
                    }
                }
            }
            terrain_art::canopy_alpha(nearest_sq.sqrt())
        })
        .collect()
}

/// One forest tile's canopy sprite, carrying its tile centre in
/// world metres so the fade can measure the nearest fighter.
#[derive(Component)]
pub(crate) struct CanopyPiece {
    pub(crate) at: Vec2,
}

/// Thins the canopy where fighters stand: a squad passing
/// through a wood opens a soft clearing in the leaves that
/// closes behind it, and an empty wood stays nearly solid.
/// Only standing fighters count — the fallen are under the
/// leaves for good, and their blood is on the floor below.
/// `quality` decides how often that measuring happens at all.
pub(crate) fn fade_canopy(
    sim: Res<SimState>,
    quality: Res<CanopyFade>,
    mut frame: Local<u32>,
    mut last: Local<Option<CanopyFade>>,
    mut canopy: Query<(&CanopyPiece, &mut Sprite)>,
) {
    if canopy.is_empty() {
        return;
    }
    *frame = frame.wrapping_add(1);
    let changed = *last != Some(*quality);
    *last = Some(*quality);
    if *quality == CanopyFade::Off {
        // The veil everywhere: readable under any wood, and the
        // only per-frame work is writing an alpha that is
        // already there, which `set_if_neq` makes a no-op.
        let veil = Color::WHITE.with_alpha(terrain_art::canopy_alpha(0.0));
        for (_, mut sprite) in &mut canopy {
            sprite
                .reborrow()
                .map_unchanged(|s| &mut s.color)
                .set_if_neq(veil);
        }
        return;
    }
    let standing: Vec<Vec2> = sim
        .world
        .fighters
        .iter()
        .filter(|f| f.stance != sim::fighter::Stance::Down && !f.escaped)
        .map(|f| f.pos)
        .collect();
    let stride = fade_stride(*quality, canopy.iter().len(), standing.len());
    if !changed && stride > 1 && !frame.is_multiple_of(stride) {
        return;
    }
    let tiles: Vec<Vec2> = canopy.iter().map(|(piece, _)| piece.at).collect();
    let alphas = canopy_alphas(&tiles, &standing);
    for ((_, mut sprite), alpha) in canopy.iter_mut().zip(alphas) {
        sprite
            .reborrow()
            .map_unchanged(|s| &mut s.color)
            .set_if_neq(Color::WHITE.with_alpha(alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphas_match_the_nearest_fighter_exactly() {
        let tiles = [Vec2::ZERO, Vec2::new(30.0, 0.0), Vec2::new(-8.0, 6.0)];
        let standing = [Vec2::new(3.0, 4.0), Vec2::new(60.0, 60.0)];
        let alphas = canopy_alphas(&tiles, &standing);
        for (tile, alpha) in tiles.iter().zip(&alphas) {
            let nearest = standing
                .iter()
                .map(|pos| pos.distance(*tile))
                .fold(f32::INFINITY, f32::min);
            assert_eq!(*alpha, terrain_art::canopy_alpha(nearest), "tile {tile}");
        }
        // Nobody standing: solid woods.
        assert_eq!(
            canopy_alphas(&tiles, &[]),
            vec![terrain_art::canopy_alpha(f32::INFINITY); 3]
        );
    }

    #[test]
    fn auto_degrades_only_when_the_work_is_big() {
        // A company in a wood: every frame.
        assert_eq!(fade_stride(CanopyFade::Auto, 200, 40), 1);
        // 500 standing under a few hundred canopy tiles: every
        // second frame, then every fourth as the wood grows.
        assert_eq!(fade_stride(CanopyFade::Auto, 300, 500), 2);
        assert_eq!(fade_stride(CanopyFade::Auto, 1200, 500), 4);
        // Full never degrades; off never updates.
        assert_eq!(fade_stride(CanopyFade::Full, 1200, 500), 1);
        assert_eq!(fade_stride(CanopyFade::Off, 1200, 500), 0);
    }

    #[test]
    fn the_toggle_cycles_auto_full_off() {
        assert_eq!(CanopyFade::default(), CanopyFade::Auto);
        assert_eq!(CanopyFade::Auto.next(), CanopyFade::Full);
        assert_eq!(CanopyFade::Full.next(), CanopyFade::Off);
        assert_eq!(CanopyFade::Off.next(), CanopyFade::Auto);
        for quality in [CanopyFade::Auto, CanopyFade::Full, CanopyFade::Off] {
            assert_eq!(CanopyFade::from_label(quality.label()), Some(quality));
        }
        assert_eq!(CanopyFade::from_label("sometimes"), None);
    }
}
