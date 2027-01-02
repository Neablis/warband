//! What the forest canopy fade costs in a big battle: 500
//! standing fighters under generated woods, the old unbucketed
//! tiles × fighters scan against the bucketed `canopy_alphas`
//! the game now runs, and what `CanopyFade::Auto`'s stride makes
//! of it per frame. The GPU half — transparent canopy sprites
//! over the bodies — is not measured here; `Off` is the switch
//! for that, and it also removes this CPU work entirely.
//!
//! `cargo run --release -p view --example canopy_bench`
//! Timing is worthless while something else compiles; run alone.

use std::hint::black_box;
use std::time::Instant;

use bevy::prelude::Vec2;
use sim::battlefield::{BattlefieldSpec, RiverCourse, RiverSpec, generate};
use sim::terrain::TerrainKind;
use sim::tuning::TerrainTuning;
use view::draw::canopy::{CanopyFade, canopy_alphas, fade_stride};
use view::terrain_art;

/// The fade as it first shipped: every tile measures everyone.
fn unbucketed(tiles: &[Vec2], standing: &[Vec2]) -> Vec<f32> {
    tiles
        .iter()
        .map(|tile| {
            let nearest_sq = standing
                .iter()
                .map(|pos| pos.distance_squared(*tile))
                .fold(f32::INFINITY, f32::min);
            terrain_art::canopy_alpha(nearest_sq.sqrt())
        })
        .collect()
}

/// Deterministic scatter, so a run measures the same crowd.
fn scatter(count: usize, across: f32, deep: f32) -> Vec<Vec2> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 40) as f32 / (1_u64 << 24) as f32
    };
    (0..count)
        .map(|_| Vec2::new((next() - 0.5) * across, (next() - 0.5) * deep))
        .collect()
}

fn time(label: &str, mut run: impl FnMut() -> Vec<f32>) -> f64 {
    // Warm, then the best of five batches of 200 frames: the
    // question is the steady cost, not the machine's mood.
    black_box(run());
    let mut best = f64::INFINITY;
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..200 {
            black_box(run());
        }
        best = best.min(start.elapsed().as_secs_f64() / 200.0);
    }
    println!("  {label:<28} {:8.1} us/frame", best * 1e6);
    best
}

fn case(name: &str, spec: &BattlefieldSpec) -> Result<(), String> {
    let field = generate(spec, &TerrainTuning::default())?;
    let terrain = &field.terrain;
    let (w, h) = terrain.dims();
    let tiles: Vec<Vec2> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            terrain.at_tile(x, y) == Some(TerrainKind::Forest)
                && terrain_art::prop_present(TerrainKind::Forest, x, y)
        })
        .map(|(x, y)| terrain.tile_center(x, y))
        .collect();
    let (across, deep) = spec.size;
    let standing = scatter(500, across, deep);
    let stride = fade_stride(CanopyFade::Auto, tiles.len(), standing.len());
    println!(
        "{name}: {} canopy tiles, 500 standing, auto stride {stride}",
        tiles.len()
    );
    assert_eq!(
        unbucketed(&tiles, &standing),
        canopy_alphas(&tiles, &standing),
        "bucketed alphas differ from the scan"
    );
    time("unbucketed (as shipped)", || unbucketed(&tiles, &standing));
    let bucketed = time("bucketed (now)", || canopy_alphas(&tiles, &standing));
    println!(
        "  {:<28} {:8.1} us/frame amortised",
        "bucketed under auto",
        bucketed * 1e6 / f64::from(stride.max(1))
    );
    Ok(())
}

fn main() -> Result<(), String> {
    // The shipped 500 field: river, bridge, light woods.
    case(
        "terrain-mixed-500 field",
        &BattlefieldSpec {
            seed: 7,
            size: (120.0, 80.0),
            river: Some(RiverSpec {
                bridge: true,
                ford: false,
                width_metres: 6.0,
                bridges: 0,
                course: RiverCourse::Seed,
            }),
            forest_density: 0.12,
            road: true,
            ..Default::default()
        },
    )?;
    // The same army fighting in a real forest.
    case(
        "dense forest, 500 field",
        &BattlefieldSpec {
            seed: 7,
            size: (120.0, 80.0),
            forest_density: 0.45,
            road: true,
            ..Default::default()
        },
    )?;
    // The largest dynamic field, half wood: the ceiling.
    case(
        "176 m field, half forest",
        &BattlefieldSpec {
            seed: 7,
            size: (176.0, 176.0),
            forest_density: 0.45,
            road: true,
            ..Default::default()
        },
    )?;
    Ok(())
}
