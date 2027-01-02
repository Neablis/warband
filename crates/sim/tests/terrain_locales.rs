//! Terrain locales: kinds, biomes, locale recipes, layouts,
//! archetypes and hand specials, with the pre-locale fields pinned
//! by golden hashes captured on origin/main before this change.

use sim::battlefield::{
    ARCHETYPES, BattlefieldSpec, Biome, Locale, SPECIALS, archetype, generate, special,
};
use sim::terrain::TerrainKind;
use sim::tuning::TerrainTuning;

/// FNV-1a over tiles, heights, anchors and re-rolls: a field's
/// identity in one number, stable across builds.
fn field_hash(field: &sim::battlefield::GeneratedBattlefield) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for kind in field.terrain.tiles() {
        for byte in kind.name().bytes() {
            mix(byte);
        }
        mix(0xff);
    }
    for height in field.terrain.heights() {
        mix(*height as u8);
    }
    for value in [
        field.deploy_a.center.x,
        field.deploy_a.center.y,
        field.deploy_a.radius,
        field.deploy_b.center.x,
        field.deploy_b.center.y,
        field.deploy_b.radius,
        field.objective.x,
        field.objective.y,
    ] {
        for byte in value.to_bits().to_le_bytes() {
            mix(byte);
        }
    }
    for byte in field.report.rerolls.to_le_bytes() {
        mix(byte);
    }
    hash
}

fn count(field: &sim::battlefield::GeneratedBattlefield, kind: TerrainKind) -> usize {
    field.terrain.tiles().iter().filter(|k| **k == kind).count()
}

#[test]
fn old_archetype_fields_are_pinned() {
    // Captured on origin/main (3980da8) before locales existed;
    // mountain_pass re-captured after spawn-footprint clearing.
    // All re-captured for asymmetric generation (2027-01-02):
    // the seed now places rivers, crossings, deployments and
    // cover off centre, so every old field moved on purpose.
    // Re-captured again for river courses (2027-01-02): rivers
    // and ridges paint as paths, crossings stand at a share along
    // the course, the road joins deployments and edges whichever
    // sides they stand on, and wall gaps cover deployment rows —
    // every field with a river, ridge, road or wall moved; the
    // cavern, with none of those, is byte-identical.
    // Re-captured again for landscape blocks (2027-01-02): a
    // forest, town or mountain field may roll a catalogue piece,
    // and the roll itself moves the road's dice.
    let golden: [(&str, u64, u64); 14] = [
        ("river_bridge", 7, 0x1ead_7c4e_c905_0cff),
        ("river_bridge", 42, 0x7192_ad48_0e2b_93e5),
        ("river_ford", 7, 0x7732_9d1e_ecb7_1020),
        ("river_ford", 42, 0x4feb_3a2f_9b74_8948),
        ("forest", 7, 0xca0b_f9b9_e3a7_dc34),
        ("forest", 42, 0xd2b7_47f4_e068_9b58),
        ("town", 7, 0xdbc1_59fc_d3a6_8f16),
        ("town", 42, 0x4f28_787b_3715_7e82),
        ("mountain_pass", 7, 0x1c17_59a9_ed01_38b8),
        ("mountain_pass", 42, 0x210f_c1ec_fcab_91fc),
        ("cavern", 7, 0xf422_9503_51d7_a1fc),
        ("cavern", 42, 0x3c6d_a1ed_6c47_cacc),
        ("walled_field", 7, 0xd291_eecb_a52b_dbab),
        ("walled_field", 42, 0x3b01_08d4_e206_7d9b),
    ];
    let rows = TerrainTuning::default();
    for (name, seed, want) in golden {
        let field = generate(&archetype(name).expect("old archetype").spec(seed), &rows)
            .expect("generates");
        assert_eq!(field_hash(&field), want, "{name} seed {seed} moved");
    }
}

#[test]
fn new_kinds_have_the_contract_rows() {
    let rows = TerrainTuning::default();
    let row = |kind| rows.row(kind);
    assert_eq!(TerrainKind::ALL.len(), 21);
    assert_eq!(row(TerrainKind::Sand).move_mult, 0.85);
    assert_eq!(row(TerrainKind::Snow).move_mult, 0.7);
    assert_eq!(row(TerrainKind::Marsh).move_mult, 0.45);
    assert_eq!(row(TerrainKind::Marsh).cover, 0.2);
    assert!(row(TerrainKind::Lava).blocks_move);
    assert_eq!(row(TerrainKind::Ruin).move_mult, 0.7);
    assert_eq!(row(TerrainKind::Ruin).cover, 0.35);
    assert!(!row(TerrainKind::Ruin).blocks_move);
    assert_eq!(row(TerrainKind::AncientForest), row(TerrainKind::Forest));
    assert_eq!(row(TerrainKind::StoneHall), row(TerrainKind::Building));
    for kind in TerrainKind::ALL {
        assert_eq!(TerrainKind::from_name(kind.name()), Some(kind));
    }
}

#[test]
fn new_biomes_name_their_base_ground() {
    assert_eq!(Biome::ALL.len(), 10);
    for (biome, name, base) in [
        (Biome::Coast, "coast", TerrainKind::Sand),
        (Biome::Desert, "desert", TerrainKind::Sand),
        (Biome::Snowfield, "snowfield", TerrainKind::Snow),
        (Biome::Marshland, "marshland", TerrainKind::Marsh),
        (Biome::Volcanic, "volcanic", TerrainKind::Rock),
    ] {
        assert_eq!(biome.name(), name);
        assert_eq!(biome.base_kind(), base);
        assert!(Biome::ALL.contains(&biome));
    }
}

#[test]
fn every_biome_generates_without_a_locale() {
    let rows = TerrainTuning::default();
    for biome in Biome::ALL {
        for seed in [1u64, 7, 42] {
            let spec = BattlefieldSpec {
                seed,
                biome,
                ..BattlefieldSpec::default()
            };
            let field = generate(&spec, &rows)
                .unwrap_or_else(|why| panic!("{} seed {seed}: {why}", biome.name()));
            assert!(field.terrain.passable(field.objective, &rows));
        }
    }
    // The volcanic biome's rock base scatters over ash ground
    // instead of filling a field nobody can stand on.
    let spec = BattlefieldSpec {
        seed: 7,
        biome: Biome::Volcanic,
        ..BattlefieldSpec::default()
    };
    let field = generate(&spec, &rows).expect("volcanic biome");
    assert!(count(&field, TerrainKind::Lava) > 0);
    assert!(count(&field, TerrainKind::Mud) > count(&field, TerrainKind::Rock));
}

#[test]
fn locale_defaults_to_none_and_old_specs_load_unchanged() {
    assert_eq!(BattlefieldSpec::default().locale, None);
    let old: BattlefieldSpec =
        ron::from_str("(seed: 7, biome: Forest, forest_density: 0.4)").expect("old spec parses");
    assert_eq!(old.locale, None);
    let asked: BattlefieldSpec = ron::from_str("(seed: 7, locale: Some(Beach))").expect("parses");
    assert_eq!(asked.locale, Some(Locale::Beach));
    assert_eq!(Locale::ALL.len(), 11);
    for locale in Locale::ALL {
        assert_eq!(Locale::from_name(locale.name()), Some(locale));
    }
}

/// One row per locale: archetype name, its locale, and the kinds
/// that must actually be painted for the place to be itself.
const LOCALES: [(&str, Locale, &[TerrainKind]); 11] = [
    (
        "beach",
        Locale::Beach,
        &[TerrainKind::Sand, TerrainKind::Deep],
    ),
    ("cliff_race", Locale::CliffRace, &[TerrainKind::Rock]),
    (
        "dwarf_city",
        Locale::DwarfCity,
        &[TerrainKind::StoneHall, TerrainKind::Town],
    ),
    (
        "elf_forest",
        Locale::ElfForest,
        &[TerrainKind::AncientForest],
    ),
    (
        "marsh_crossing",
        Locale::MarshCrossing,
        &[TerrainKind::Marsh, TerrainKind::Deep],
    ),
    (
        "snow_pass",
        Locale::SnowPass,
        &[TerrainKind::Snow, TerrainKind::Rock],
    ),
    (
        "desert_ruins",
        Locale::DesertRuins,
        &[TerrainKind::Sand, TerrainKind::Ruin],
    ),
    (
        "volcanic_field",
        Locale::VolcanicField,
        &[TerrainKind::Lava, TerrainKind::Rock],
    ),
    (
        "harbor_town",
        Locale::HarborTown,
        &[TerrainKind::Deep, TerrainKind::Building],
    ),
    ("canyon", Locale::Canyon, &[TerrainKind::Rock]),
    (
        "demon_volcanic",
        Locale::DemonVolcanic,
        &[TerrainKind::Lava, TerrainKind::Rock, TerrainKind::StoneHall],
    ),
];

#[test]
fn every_locale_archetype_paints_its_place() {
    let rows = TerrainTuning::default();
    assert_eq!(ARCHETYPES.len(), 18);
    for (name, locale, kinds) in LOCALES {
        let spec = archetype(name).expect("locale archetype").spec(7);
        assert_eq!(spec.locale, Some(locale), "{name}");
        let field = generate(&spec, &rows).unwrap_or_else(|why| panic!("{name}: {why}"));
        for kind in kinds {
            assert!(count(&field, *kind) > 10, "{name} paints little {kind:?}");
        }
        // The objective stands on legal ground a squad can hold.
        assert!(field.terrain.passable(field.objective, &rows), "{name}");
    }
    // Layout identity, not just kinds: the beach's water holds one
    // flank, the canyon's rock holds north and south.
    let beach = generate(&archetype("beach").expect("beach").spec(7), &rows).expect("beach");
    let (w, h) = beach.terrain.dims();
    let deep_west = (0..h)
        .filter(|&y| beach.terrain.at_tile(0, y) == Some(TerrainKind::Deep))
        .count();
    let deep_east = (0..h)
        .filter(|&y| beach.terrain.at_tile(w - 1, y) == Some(TerrainKind::Deep))
        .count();
    assert!(
        deep_west.max(deep_east) > h / 2 && deep_west.min(deep_east) == 0,
        "beach water on one flank: west {deep_west} east {deep_east}"
    );
    let canyon = generate(&archetype("canyon").expect("canyon").spec(7), &rows).expect("canyon");
    let (w, h) = canyon.terrain.dims();
    for y in [0, h - 1] {
        let rock = (0..w)
            .filter(|&x| canyon.terrain.at_tile(x, y) == Some(TerrainKind::Rock))
            .count();
        assert!(rock > w / 2, "canyon wall row {y}: {rock}/{w} rock");
    }
    let cliff = generate(&archetype("cliff_race").expect("cliff").spec(7), &rows).expect("cliff");
    assert!(
        cliff.terrain.heights().iter().any(|level| *level >= 2),
        "cliff race has a high shelf"
    );
    // A locale asked for directly, with no archetype densities,
    // still paints its place: the recipe is the floor.
    let direct = BattlefieldSpec {
        seed: 3,
        locale: Some(Locale::DemonVolcanic),
        biome: Biome::Volcanic,
        ..BattlefieldSpec::default()
    };
    let field = generate(&direct, &rows).expect("demon volcanic direct");
    assert!(count(&field, TerrainKind::Lava) > 10);
    assert!(count(&field, TerrainKind::StoneHall) > 10);
}

#[test]
fn locale_generation_is_deterministic() {
    let rows = TerrainTuning::default();
    for (name, _, _) in LOCALES {
        let spec = archetype(name).expect("locale archetype").spec(42);
        let one = generate(&spec, &rows).expect("generates");
        let two = generate(&spec, &rows).expect("generates");
        assert_eq!(one.terrain, two.terrain, "{name}");
        assert_eq!(one.objective, two.objective, "{name}");
        let other =
            generate(&archetype(name).expect("archetype").spec(43), &rows).expect("generates");
        assert_ne!(
            one.terrain.tiles(),
            other.terrain.tiles(),
            "{name} seed moves it"
        );
    }
}

#[test]
fn a_thousand_locale_specs_are_valid() {
    let rows = TerrainTuning::default();
    let mut valid = 0;
    let mut rerolls = 0u32;
    let mut failures: Vec<String> = Vec::new();
    for i in 0..1000u64 {
        let (name, _, _) = LOCALES[(i as usize) % LOCALES.len()];
        let mut spec = archetype(name)
            .expect("locale archetype")
            .spec(i.wrapping_mul(2_654_435_761));
        spec.size = [(64.0, 64.0), (80.0, 80.0), (120.0, 96.0)][(i as usize / LOCALES.len()) % 3];
        match generate(&spec, &rows) {
            Ok(field) => {
                rerolls += field.report.rerolls;
                // Independent reachability, as in tests/battlefield.rs:
                // generate returning Ok is its own checker's word.
                let (width, height) = field.terrain.dims();
                let start = field
                    .terrain
                    .tile_at(field.deploy_a.center)
                    .expect("on grid");
                let mut seen = vec![false; width * height];
                let mut queue = std::collections::VecDeque::from([start]);
                seen[start.1 * width + start.0] = true;
                while let Some((x, y)) = queue.pop_front() {
                    for (nx, ny) in [
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ] {
                        if nx < width
                            && ny < height
                            && !seen[ny * width + nx]
                            && field.terrain.passable_tile(nx, ny, &rows)
                        {
                            seen[ny * width + nx] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
                let covers = |pos| {
                    field
                        .terrain
                        .tile_at(pos)
                        .is_some_and(|(x, y)| seen[y * width + x])
                };
                let sealed = (0..height).any(|y| {
                    (0..width)
                        .any(|x| field.terrain.passable_tile(x, y, &rows) && !seen[y * width + x])
                });
                if covers(field.deploy_b.center) && covers(field.objective) && !sealed {
                    valid += 1;
                } else {
                    failures.push(format!("{name} seed {}: sealed ground", spec.seed));
                }
            }
            Err(why) => failures.push(format!("{name} seed {}: {why}", spec.seed)),
        }
    }
    eprintln!(
        "1000 locale specs: {valid} valid, {rerolls} re-rolls, {} failures",
        failures.len()
    );
    assert!(
        valid >= 990,
        "{valid}/1000 valid ({rerolls} re-rolls); first: {:?}",
        &failures[..failures.len().min(5)]
    );
}

#[test]
fn hand_specials_paint_the_new_kinds() {
    let rows = TerrainTuning::default();
    let names: Vec<_> = SPECIALS.iter().map(|(name, _)| *name).collect();
    for (name, kinds) in [
        ("old_bridge_town", &[TerrainKind::Bridge][..]),
        (
            "dwarf_gate",
            &[TerrainKind::StoneHall, TerrainKind::Rock][..],
        ),
        ("elf_grove", &[TerrainKind::AncientForest][..]),
        ("beach_landing", &[TerrainKind::Sand, TerrainKind::Deep][..]),
        (
            "demon_gate",
            &[TerrainKind::Lava, TerrainKind::StoneHall][..],
        ),
    ] {
        assert!(names.contains(&name), "no {name} in {names:?}");
        let spec = special(name).expect("a special");
        let field = generate(&spec, &rows).unwrap_or_else(|why| panic!("{name}: {why}"));
        for kind in kinds {
            assert!(count(&field, *kind) > 0, "{name} paints no {kind:?}");
        }
    }
    // Every legend character of the contract paints its kind.
    let rows_text: Vec<String> = vec![
        "s*%LrAD...".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
        "..........".into(),
    ];
    let spec = BattlefieldSpec {
        hand: Some(sim::battlefield::HandMap { rows: rows_text }),
        ..BattlefieldSpec::default()
    };
    let field = generate(&spec, &rows).expect("legend map valid");
    for kind in [
        TerrainKind::Sand,
        TerrainKind::Snow,
        TerrainKind::Marsh,
        TerrainKind::Lava,
        TerrainKind::Ruin,
        TerrainKind::AncientForest,
        TerrainKind::StoneHall,
    ] {
        assert_eq!(count(&field, kind), 1, "{kind:?}");
    }
}

/// The company footprint the measure and shipped scenarios deploy
/// (shields ahead, warriors in a 12-line, archers back) stands on
/// legal ground in both deploy zones, every archetype, many seeds:
/// a wall painted through a flank file is a generator bug.
#[test]
fn deploy_zones_hold_a_company_footprint() {
    let rows = TerrainTuning::default();
    for archetype in ARCHETYPES.iter() {
        for seed in 1..=12u64 {
            let field = generate(&archetype.spec(seed), &rows)
                .unwrap_or_else(|why| panic!("{} seed {seed}: {why}", archetype.name));
            for zone in [field.deploy_a, field.deploy_b] {
                let front = if zone.center.x <= 0.0 { 1.0 } else { -1.0 };
                for (count, ahead) in [(4, 2.0f32), (12, -1.0), (6, -4.5)] {
                    for i in 0..count {
                        let pos = zone.center
                            + glam::Vec2::new(
                                front * ahead,
                                (i as f32 - (count - 1) as f32 / 2.0) * 1.2,
                            );
                        assert!(
                            field.terrain.passable(pos, &rows),
                            "{} seed {seed}: spawn at {pos:?} on {:?}",
                            archetype.name,
                            field.terrain.at(pos)
                        );
                    }
                }
            }
        }
    }
}
