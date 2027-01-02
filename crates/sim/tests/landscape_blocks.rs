//! Landscape blocks: hand-built pieces from a tagged catalogue,
//! dropped into procedural fields — explicitly by name, picked by
//! tag, or rolled sparingly by biome and locale so sometimes a
//! forest is just a forest and sometimes it holds a lumber camp.
//! Measured from outside: catalogue integrity, what got placed,
//! where it stands relative to its fit, and that nothing seals.

use std::collections::VecDeque;

use sim::battlefield::{
    BLOCK_SETS, BLOCKS, BattlefieldSpec, Biome, BlockRole, BlockTag, FitZone, Locale, RiverSpec,
    block, generate,
};
use sim::terrain::TerrainKind;
use sim::tuning::TerrainTuning;

#[expect(clippy::expect_used, reason = "a test helper")]
fn generated(spec: &BattlefieldSpec) -> sim::battlefield::GeneratedBattlefield {
    generate(spec, &TerrainTuning::default()).expect("field generates")
}

#[test]
fn the_catalogue_is_sound() {
    assert!(BLOCKS.len() >= 18, "a broad catalogue: {}", BLOCKS.len());
    let legend = ".,~#TA^=B:HwWcs*%LrDgEO";
    let mut names = Vec::new();
    for entry in BLOCKS {
        assert!(!names.contains(&entry.name), "duplicate {}", entry.name);
        names.push(entry.name);
        assert_eq!(block(entry.name).map(|found| found.name), Some(entry.name));
        assert!(!entry.tags.is_empty(), "{} has tags", entry.name);
        assert!(!entry.fit.is_empty(), "{} has fit zones", entry.name);
        assert!(entry.spacing > 0.0, "{} spacing", entry.name);
        let width = entry.rows[0].chars().count();
        assert!(width >= 5 && entry.rows.len() >= 5, "{} size", entry.name);
        let mut entrances = 0;
        for row in entry.rows {
            assert_eq!(row.chars().count(), width, "{} rectangular", entry.name);
            for ch in row.chars() {
                assert!(legend.contains(ch), "{} legend has '{ch}'", entry.name);
                entrances += usize::from(ch == 'E');
            }
        }
        assert!(entrances >= 1, "{} has an entrance", entry.name);
        if let Some(heights) = entry.heights {
            assert_eq!(heights.len(), entry.rows.len(), "{} heights", entry.name);
            for row in heights {
                assert_eq!(row.chars().count(), width, "{} height rows", entry.name);
            }
        }
        for partner in entry.combos {
            assert!(
                block(partner).is_some(),
                "{} combo {partner} exists",
                entry.name
            );
        }
        if entry.tags.contains(&BlockTag::Night) {
            assert!(!entry.night.is_empty(), "{} night note", entry.name);
        }
    }
    for set in BLOCK_SETS {
        assert!(set.blocks.len() >= 2, "set {} is composed", set.name);
        for name in set.blocks {
            assert!(block(name).is_some(), "set {} block {name}", set.name);
        }
    }
    // The required pieces and a spread of biome combinations.
    for name in [
        "lumberjack_camp",
        "walled_village_gate",
        "castle_courtyard",
        "wizard_tower",
        "harbor_quay",
        "lighthouse_rock",
        "marsh_drowned_chapel",
        "desert_oasis",
        "caravanserai",
        "snow_trappers_camp",
        "ice_shrine",
        "obsidian_observatory",
        "cliff_monastery",
        "watermill",
        "bridge_tollhouse",
        "quarry",
        "vineyard_terraces",
        "battlefield_memorial",
    ] {
        assert!(block(name).is_some(), "catalogue holds {name}");
    }
    let landmarks = BLOCKS
        .iter()
        .filter(|b| b.role == BlockRole::Landmark)
        .count();
    let supporting = BLOCKS
        .iter()
        .filter(|b| b.role == BlockRole::Supporting)
        .count();
    assert!(
        landmarks >= 5 && supporting >= 5,
        "{landmarks} landmarks, {supporting} supporting"
    );
}

#[test]
fn an_explicit_block_drops_in_by_name() {
    let spec = BattlefieldSpec {
        seed: 7,
        landscape_blocks: vec!["wizard_tower".to_owned()],
        ..BattlefieldSpec::default()
    };
    let field = generated(&spec);
    assert_eq!(field.placed_blocks.len(), 1);
    let placed = &field.placed_blocks[0];
    assert_eq!(placed.name, "wizard_tower");
    assert!(placed.rotation < 4);
    let entry = block("wizard_tower").expect("catalogue");
    let (w, h) = (entry.rows[0].chars().count(), entry.rows.len());
    let want = if placed.rotation % 2 == 0 {
        (w, h)
    } else {
        (h, w)
    };
    assert_eq!(placed.size, want, "size follows rotation");
    assert!(
        field.terrain.tiles().contains(&TerrainKind::StoneHall),
        "the tower stands on the field"
    );
    // Same seed, same placement.
    let again = self::generated(&spec);
    assert_eq!(field.placed_blocks, again.placed_blocks);
    assert_eq!(field.terrain.tiles(), again.terrain.tiles());
}

#[test]
fn every_catalogue_block_drops_on_plain_ground() {
    // The catalogue sheet asks each piece for plain grassland;
    // a template that seals its own interior (an entrance
    // facing its own wall) can never place there.
    for entry in BLOCKS {
        let spec = BattlefieldSpec {
            seed: 7,
            size: (64.0, 64.0),
            landscape_blocks: vec![entry.name.to_owned()],
            ..BattlefieldSpec::default()
        };
        let field = generated(&spec);
        assert_eq!(field.placed_blocks.len(), 1, "{}", entry.name);
        assert_eq!(field.placed_blocks[0].name, entry.name);
    }
}

#[test]
fn an_unknown_block_name_is_refused_by_name() {
    let spec = BattlefieldSpec {
        landscape_blocks: vec!["dragon_roost".to_owned()],
        ..BattlefieldSpec::default()
    };
    let why = generate(&spec, &TerrainTuning::default()).unwrap_err();
    assert!(why.contains("dragon_roost"), "{why}");
}

#[test]
fn tags_pick_matching_blocks_and_repeats_count() {
    let spec = BattlefieldSpec {
        seed: 11,
        biome: Biome::Forest,
        forest_density: 0.4,
        block_tags: vec![BlockTag::Forest],
        ..BattlefieldSpec::default()
    };
    let field = generated(&spec);
    assert!(!field.placed_blocks.is_empty(), "a forest block placed");
    let first = block(&field.placed_blocks[0].name).expect("catalogue");
    assert!(
        first.tags.contains(&BlockTag::Forest),
        "{} is forest-tagged",
        first.name
    );

    let spec = BattlefieldSpec {
        seed: 3,
        block_tags: vec![BlockTag::Farm, BlockTag::Farm],
        ..BattlefieldSpec::default()
    };
    let field = generated(&spec);
    let farms = field
        .placed_blocks
        .iter()
        .filter(|placed| {
            block(&placed.name)
                .expect("catalogue")
                .tags
                .contains(&BlockTag::Farm)
        })
        .count();
    assert!(
        farms >= 2,
        "repeated tag, two farm blocks (combo partners may join)"
    );
    assert_ne!(
        field.placed_blocks[0].center, field.placed_blocks[1].center,
        "standing apart"
    );
}

#[test]
fn placement_respects_its_fit_zone() {
    // A tollhouse belongs on the riverbank: near deep water, not
    // in it, and clear of the bridge it tolls.
    let spec = BattlefieldSpec {
        seed: 15,
        river: Some(RiverSpec::default()),
        road: true,
        landscape_blocks: vec!["bridge_tollhouse".to_owned()],
        ..BattlefieldSpec::default()
    };
    let field = generated(&spec);
    let placed = &field.placed_blocks[0];
    let (width, height) = field.terrain.dims();
    let centre = field.terrain.tile_at(placed.center).expect("centre tile");
    let mut nearest_deep = f32::INFINITY;
    for y in 0..height {
        for x in 0..width {
            if field.terrain.at_tile(x, y) == Some(TerrainKind::Deep) {
                let (dx, dy) = (x as f32 - centre.0 as f32, y as f32 - centre.1 as f32);
                nearest_deep = nearest_deep.min((dx * dx + dy * dy).sqrt());
            }
        }
    }
    assert!(
        nearest_deep <= placed.size.0.max(placed.size.1) as f32,
        "tollhouse {nearest_deep:.1} tiles from the water"
    );
    assert!(
        block("bridge_tollhouse")
            .expect("catalogue")
            .fit
            .contains(&FitZone::Riverbank)
    );
}

#[test]
fn rotation_varies_by_seed() {
    let mut rotations = Vec::new();
    for seed in 0..40u64 {
        let spec = BattlefieldSpec {
            seed: seed * 613 + 5,
            landscape_blocks: vec!["walled_village_gate".to_owned()],
            ..BattlefieldSpec::default()
        };
        let placed = &generated(&spec).placed_blocks[0];
        if !rotations.contains(&placed.rotation) {
            rotations.push(placed.rotation);
        }
    }
    assert!(rotations.len() >= 2, "rotations seen: {rotations:?}");
}

#[test]
fn blocks_never_seal_the_field() {
    let rows = TerrainTuning::default();
    for seed in 0..30u64 {
        let spec = BattlefieldSpec {
            seed: seed * 8191 + 11,
            river: Some(RiverSpec::default()),
            mountain: 0.7,
            town: 0.5,
            walls: true,
            road: true,
            forest_density: 0.2,
            landscape_blocks: vec![
                "castle_courtyard".to_owned(),
                "wizard_tower".to_owned(),
                "farmstead".to_owned(),
            ],
            ..BattlefieldSpec::default()
        };
        let field = generate(&spec, &rows).unwrap_or_else(|why| panic!("seed {seed}: {why}"));
        assert_eq!(field.placed_blocks.len(), 3, "seed {seed} all placed");
        let (width, height) = field.terrain.dims();
        let passable = |x: usize, y: usize| field.terrain.passable_tile(x, y, &rows);
        let start = field
            .terrain
            .tile_at(field.deploy_a.center)
            .expect("deploy a");
        let mut seen = vec![false; width * height];
        let mut queue = VecDeque::from([start]);
        seen[start.1 * width + start.0] = true;
        while let Some((x, y)) = queue.pop_front() {
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < width && ny < height && !seen[ny * width + nx] && passable(nx, ny) {
                    seen[ny * width + nx] = true;
                    queue.push_back((nx, ny));
                }
            }
        }
        let covers = |pos: glam::Vec2| {
            field
                .terrain
                .tile_at(pos)
                .is_some_and(|(x, y)| seen[y * width + x])
        };
        assert!(covers(field.deploy_b.center), "seed {seed}: B reachable");
        assert!(covers(field.objective), "seed {seed}: objective reachable");
        let sealed =
            (0..height).any(|y| (0..width).any(|x| passable(x, y) && !seen[y * width + x]));
        assert!(!sealed, "seed {seed}: no sealed pocket");
    }
}

#[test]
fn procedural_fields_are_sometimes_plain_sometimes_built() {
    // A grassland with no ask stays plain.
    let plain = generated(&BattlefieldSpec {
        seed: 9,
        ..BattlefieldSpec::default()
    });
    assert!(plain.placed_blocks.is_empty(), "plain field, no blocks");

    // A forest locale sometimes holds a piece, sometimes not,
    // and a harbour tag sometimes brings its combo partner.
    let (mut built, mut bare) = (0, 0);
    for seed in 0..60u64 {
        let spec = BattlefieldSpec {
            seed: seed * 3571 + 13,
            locale: Some(Locale::ElfForest),
            ..BattlefieldSpec::default()
        };
        if generated(&spec).placed_blocks.is_empty() {
            bare += 1;
        } else {
            built += 1;
        }
    }
    assert!(
        built >= 5 && bare >= 5,
        "elf forest built {built}/60, bare {bare}/60"
    );

    let mut combos = 0;
    for seed in 0..60u64 {
        let spec = BattlefieldSpec {
            seed: seed * 1299709 + 17,
            locale: Some(Locale::HarborTown),
            block_tags: vec![BlockTag::Harbor],
            ..BattlefieldSpec::default()
        };
        if generated(&spec).placed_blocks.len() >= 2 {
            combos += 1;
        }
    }
    assert!(combos >= 3, "harbour combos on {combos}/60 seeds");
}

#[test]
fn block_asks_stay_out_of_the_file_when_empty() {
    let text = ron::to_string(&BattlefieldSpec::default()).expect("serializes");
    assert!(!text.contains("landscape_blocks"), "{text}");
    assert!(!text.contains("block_tags"), "{text}");
    let spec = BattlefieldSpec {
        landscape_blocks: vec!["farmstead".to_owned()],
        block_tags: vec![BlockTag::Night],
        ..BattlefieldSpec::default()
    };
    let text = ron::to_string(&spec).expect("serializes");
    let back: BattlefieldSpec = ron::from_str(&text).expect("parses");
    assert_eq!(back.landscape_blocks, spec.landscape_blocks);
    assert_eq!(back.block_tags, spec.block_tags);
}
