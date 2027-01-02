//! Asymmetric generation: the seed decides where features sit, so
//! a river can hold the west or the east, bridges can stand at the
//! top and the bottom (or both), deployments need not mirror, and
//! one biome can give way to another across the field. Measured
//! from outside the generator, over seed samples, so a habit of
//! symmetry cannot hide behind one lucky roll.

use sim::battlefield::{
    BattlefieldSpec, Biome, GeneratedBattlefield, RiverCourse, RiverSpec, archetype, generate,
};
use sim::terrain::TerrainKind;
use sim::tuning::TerrainTuning;

fn mean_x_share(field: &GeneratedBattlefield, kind: TerrainKind) -> Option<f32> {
    let (width, height) = field.terrain.dims();
    let (mut sum, mut count) = (0usize, 0usize);
    for y in 0..height {
        for x in 0..width {
            if field.terrain.at_tile(x, y) == Some(kind) {
                sum += x;
                count += 1;
            }
        }
    }
    (count > 0).then_some(sum as f32 / count as f32 / width as f32)
}

/// Contiguous row bands holding `kind`: one band is one crossing.
fn row_bands(field: &GeneratedBattlefield, kind: TerrainKind) -> Vec<(usize, usize)> {
    let (width, height) = field.terrain.dims();
    let mut bands = Vec::new();
    let mut start: Option<usize> = None;
    for y in 0..=height {
        let holds = y < height && (0..width).any(|x| field.terrain.at_tile(x, y) == Some(kind));
        match (holds, start) {
            (true, None) => start = Some(y),
            (false, Some(first)) => {
                bands.push((first, y - 1));
                start = None;
            }
            _ => {}
        }
    }
    bands
}

fn north_south() -> RiverSpec {
    RiverSpec {
        course: RiverCourse::NorthSouth,
        ..RiverSpec::default()
    }
}

#[expect(clippy::expect_used, reason = "a test helper")]
fn river_field(seed: u64, river: RiverSpec) -> GeneratedBattlefield {
    let spec = BattlefieldSpec {
        seed,
        river: Some(river),
        road: true,
        ..BattlefieldSpec::default()
    };
    generate(&spec, &TerrainTuning::default()).expect("river field generates")
}

#[test]
fn the_river_holds_the_west_or_the_east_by_seed() {
    let shares: Vec<f32> = (0..40u64)
        .map(|seed| {
            mean_x_share(
                &river_field(seed * 7919 + 1, north_south()),
                TerrainKind::Deep,
            )
            .expect("deep water")
        })
        .collect();
    let west = shares.iter().filter(|s| **s < 0.44).count();
    let east = shares.iter().filter(|s| **s > 0.56).count();
    assert!(
        west >= 5 && east >= 5,
        "river centre shares {shares:?}: {west} west, {east} east"
    );
}

#[test]
fn bridges_stand_at_the_top_the_bottom_or_both() {
    let (mut top, mut bottom, mut two) = (0, 0, 0);
    for seed in 0..60u64 {
        let field = river_field(seed * 104729 + 3, north_south());
        let (_, height) = field.terrain.dims();
        let bands = row_bands(&field, TerrainKind::Bridge);
        // The road may add bridge tiles where it crosses; bands
        // beyond the asked crossings still prove position variety,
        // but two asked bridges must not need the road's help, so
        // count bands on a roadless roll for that.
        if bands.iter().any(|(first, _)| *first < height / 3) {
            top += 1;
        }
        if bands.iter().any(|(_, last)| *last >= height * 2 / 3) {
            bottom += 1;
        }
        let spec = BattlefieldSpec {
            seed: seed * 104729 + 3,
            river: Some(north_south()),
            ..BattlefieldSpec::default()
        };
        let plain = generate(&spec, &TerrainTuning::default()).expect("generates");
        if row_bands(&plain, TerrainKind::Bridge).len() >= 2 {
            two += 1;
        }
    }
    assert!(top >= 5, "bridges in the top third on {top}/60 seeds");
    assert!(bottom >= 5, "bridges in the bottom third on {bottom}/60");
    assert!(two >= 5, "two bridges on {two}/60 seeds");
}

#[test]
fn the_spec_can_pin_the_bridge_count() {
    for (bridges, want) in [(1u8, 1usize), (2, 2)] {
        for seed in 0..10u64 {
            let spec = BattlefieldSpec {
                seed: seed * 31 + 7,
                river: Some(RiverSpec {
                    bridges,
                    ..north_south()
                }),
                ..BattlefieldSpec::default()
            };
            let field = generate(&spec, &TerrainTuning::default()).expect("generates");
            assert_eq!(
                row_bands(&field, TerrainKind::Bridge).len(),
                want,
                "bridges {bridges} seed {seed}"
            );
        }
    }
}

#[test]
fn deployments_do_not_mirror_each_other() {
    let rows = TerrainTuning::default();
    let (mut off_centre, mut apart) = (0, 0);
    for seed in 0..40u64 {
        let spec = archetype("river_bridge")
            .expect("archetype")
            .spec(seed * 613 + 5);
        let field = generate(&spec, &rows).expect("generates");
        if field.deploy_a.center.y.abs() > 4.0 || field.deploy_b.center.y.abs() > 4.0 {
            off_centre += 1;
        }
        if (field.deploy_a.center.y - field.deploy_b.center.y).abs() > 6.0 {
            apart += 1;
        }
    }
    assert!(
        off_centre >= 10,
        "deployments off centre on {off_centre}/40"
    );
    assert!(apart >= 5, "deployment heights apart on {apart}/40");
}

#[test]
fn a_river_runs_parallel_beside_a_ridge_not_through_it() {
    let rows = TerrainTuning::default();
    let mut apart = 0;
    for seed in 0..30u64 {
        let spec = BattlefieldSpec {
            seed: seed * 8191 + 11,
            river: Some(north_south()),
            mountain: 0.8,
            ..BattlefieldSpec::default()
        };
        let field = generate(&spec, &rows).expect("generates");
        let river = mean_x_share(&field, TerrainKind::Deep).expect("river");
        let ridge = mean_x_share(&field, TerrainKind::Rock).expect("ridge");
        if (river - ridge).abs() > 0.12 {
            apart += 1;
        }
    }
    assert!(apart >= 15, "river and ridge apart on {apart}/30 seeds");
}

#[test]
fn forest_thins_across_the_field_instead_of_spreading_evenly() {
    let rows = TerrainTuning::default();
    let mut skewed = 0;
    for seed in 0..30u64 {
        let spec = archetype("forest")
            .expect("archetype")
            .spec(seed * 3571 + 13);
        let field = generate(&spec, &rows).expect("generates");
        let (width, height) = field.terrain.dims();
        let (mut west, mut east) = (0usize, 0usize);
        for y in 0..height {
            for x in 0..width {
                if field.terrain.at_tile(x, y) == Some(TerrainKind::Forest) {
                    if x < width / 2 {
                        west += 1;
                    } else {
                        east += 1;
                    }
                }
            }
        }
        let (lo, hi) = (west.min(east) as f32, west.max(east) as f32);
        if hi > 0.0 && lo / hi < 0.55 {
            skewed += 1;
        }
    }
    assert!(
        skewed >= 10,
        "forest skewed to a flank on {skewed}/30 seeds"
    );
}

#[test]
fn a_transition_biome_takes_one_flank_and_fades() {
    let rows = TerrainTuning::default();
    let mut flanked = 0;
    for seed in 0..20u64 {
        let spec = BattlefieldSpec {
            seed: seed * 1299709 + 17,
            biome: Biome::Grassland,
            transition_biome: Some(Biome::Snowfield),
            forest_density: 0.15,
            ..BattlefieldSpec::default()
        };
        let field = generate(&spec, &rows).expect("generates");
        let (width, height) = field.terrain.dims();
        let (mut west, mut east) = (0usize, 0usize);
        for y in 0..height {
            for x in 0..width {
                if field.terrain.at_tile(x, y) == Some(TerrainKind::Snow) {
                    if x < width / 3 {
                        west += 1;
                    } else if x >= width * 2 / 3 {
                        east += 1;
                    }
                }
            }
        }
        assert!(west + east > 20, "seed {seed}: snow transition painted");
        let (lo, hi) = (west.min(east) as f32, west.max(east) as f32);
        if lo / hi < 0.4 {
            flanked += 1;
        }
    }
    assert!(flanked >= 15, "snow held one flank on {flanked}/20 seeds");
}
