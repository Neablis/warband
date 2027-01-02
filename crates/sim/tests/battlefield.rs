//! M8 part 3 generation: archetype specs in, a valid deterministic
//! battlefield out. Validity here is checked independently of the
//! generator's own checker — a flood fill over passable tiles — so a
//! generator that merely believes itself cannot pass.

use std::collections::VecDeque;

use glam::Vec2;
use sim::battlefield::{
    ARCHETYPES, BattlefieldSpec, GeneratedBattlefield, RiverSpec, archetype, generate,
};
use sim::terrain::TerrainKind;
use sim::tuning::TerrainTuning;

fn count(field: &GeneratedBattlefield, kind: TerrainKind) -> usize {
    field.terrain.tiles().iter().filter(|k| **k == kind).count()
}

/// Tiles reachable from `start` over tiles `open` accepts.
fn flood(
    field: &GeneratedBattlefield,
    start: (usize, usize),
    open: impl Fn(TerrainKind) -> bool,
) -> Vec<bool> {
    let (width, height) = field.terrain.dims();
    let mut seen = vec![false; width * height];
    let mut queue = VecDeque::new();
    if open(
        field
            .terrain
            .at_tile(start.0, start.1)
            .unwrap_or(TerrainKind::Grass),
    ) {
        seen[start.1 * width + start.0] = true;
        queue.push_back(start);
    }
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
                && open(field.terrain.at_tile(nx, ny).unwrap_or(TerrainKind::Grass))
            {
                seen[ny * width + nx] = true;
                queue.push_back((nx, ny));
            }
        }
    }
    seen
}

fn tile_of(field: &GeneratedBattlefield, pos: Vec2) -> Result<(usize, usize), String> {
    field
        .terrain
        .tile_at(pos)
        .ok_or_else(|| format!("{pos:?} is off the grid"))
}

/// The validity bar, stated from outside: both deployments and the
/// objective reachable from each other, no passable tile sealed away,
/// legal spawn ground, crossings and road as asked.
fn validity(
    spec: &BattlefieldSpec,
    field: &GeneratedBattlefield,
    rows: &TerrainTuning,
) -> Result<(), String> {
    let (width, height) = field.terrain.dims();
    let passable = |kind: TerrainKind| !rows.row(kind).blocks_move;
    for (name, zone) in [("deploy_a", field.deploy_a), ("deploy_b", field.deploy_b)] {
        if !field.terrain.passable(zone.center, rows) {
            return Err(format!("{name} centre is not legal spawn ground"));
        }
        // The inner spawn disc must be wholly legal ground.
        let (cx, cy) = tile_of(field, zone.center)?;
        for y in cy.saturating_sub(2)..=(cy + 2).min(height - 1) {
            for x in cx.saturating_sub(2)..=(cx + 2).min(width - 1) {
                let kind = field.terrain.at_tile(x, y).unwrap_or(TerrainKind::Grass);
                if !passable(kind) {
                    return Err(format!("{name} spawn disc holds {kind:?}"));
                }
            }
        }
    }
    if !field.terrain.passable(field.objective, rows) {
        return Err("objective is not passable".into());
    }
    let reached = flood(field, tile_of(field, field.deploy_a.center)?, passable);
    let at = |pos: Vec2| tile_of(field, pos).is_ok_and(|(x, y)| reached[y * width + x]);
    if !at(field.deploy_b.center) {
        return Err("deploy_b is sealed from deploy_a".into());
    }
    if !at(field.objective) {
        return Err("objective is sealed".into());
    }
    for y in 0..height {
        for x in 0..width {
            let kind = field.terrain.at_tile(x, y).unwrap_or(TerrainKind::Grass);
            if passable(kind) && !reached[y * width + x] {
                return Err(format!("sealed passable tile {kind:?} at ({x}, {y})"));
            }
        }
    }
    if let Some(river) = &spec.river {
        if count(field, TerrainKind::Deep) == 0 {
            return Err("river asked for, no deep water".into());
        }
        if river.bridge && count(field, TerrainKind::Bridge) == 0 {
            return Err("bridge asked for, none painted".into());
        }
        if river.ford && count(field, TerrainKind::Shallow) == 0 {
            return Err("ford asked for, no shallow water".into());
        }
    }
    if spec.road {
        // The road through the objective reaches both deployments
        // and two different edges, whichever sides the river's
        // course put the armies on.
        let road = |kind: TerrainKind| matches!(kind, TerrainKind::Road | TerrainKind::Bridge);
        let (ox, oy) = tile_of(field, field.objective)?;
        if !road(field.terrain.at_tile(ox, oy).unwrap_or(TerrainKind::Grass)) {
            return Err("objective is not on the road".into());
        }
        let reached = flood(field, (ox, oy), road);
        let edges = [
            (0..width).any(|x| reached[(height - 1) * width + x]),
            (0..height).any(|y| reached[y * width + width - 1]),
            (0..width).any(|x| reached[x]),
            (0..height).any(|y| reached[y * width]),
        ];
        if edges.iter().filter(|edge| **edge).count() < 2 {
            return Err(format!("road reaches fewer than two edges: {edges:?}"));
        }
        for (name, zone) in [("deploy_a", field.deploy_a), ("deploy_b", field.deploy_b)] {
            let (x, y) = tile_of(field, zone.center)?;
            if !reached[y * width + x] {
                return Err(format!("{name} is not on the road network"));
            }
        }
    }
    Ok(())
}

#[test]
fn archetypes_are_data_and_paint_what_they_name() {
    let rows = TerrainTuning::default();
    let names: Vec<_> = ARCHETYPES.iter().map(|a| a.name).collect();
    for name in [
        "river_bridge",
        "river_ford",
        "forest",
        "town",
        "mountain_pass",
        "cavern",
        "walled_field",
    ] {
        assert!(names.contains(&name), "no {name} archetype in {names:?}");
        assert_eq!(archetype(name).map(|a| a.name), Some(name));
    }
    assert!(archetype("lava").is_none());

    let field = |name: &str| {
        let spec = archetype(name).expect("an archetype").spec(7);
        let field = generate(&spec, &rows).expect("it generates");
        validity(&spec, &field, &rows).expect("it is valid");
        field
    };
    let bridge = field("river_bridge");
    assert!(count(&bridge, TerrainKind::Deep) > 40);
    assert!(
        count(&bridge, TerrainKind::Bridge) >= 4,
        "a bridge of sane width"
    );
    let ford = field("river_ford");
    assert!(
        count(&ford, TerrainKind::Shallow) >= 4,
        "a ford of sane width"
    );
    let forest = field("forest");
    let share = count(&forest, TerrainKind::Forest) as f32 / forest.terrain.tiles().len() as f32;
    assert!(share > 0.15, "forest share {share}");
    let town = field("town");
    assert!(count(&town, TerrainKind::Building) > 20);
    assert!(count(&town, TerrainKind::Town) > 40);
    let pass = field("mountain_pass");
    assert!(count(&pass, TerrainKind::Rock) > 40);
    assert!(
        pass.terrain.heights().iter().any(|h| *h >= 2),
        "high ground"
    );
    let cavern = field("cavern");
    assert!(count(&cavern, TerrainKind::CavernWall) > 200);
    assert!(count(&cavern, TerrainKind::CavernFloor) > 100);
    let walled = field("walled_field");
    let walls = count(&walled, TerrainKind::LowWall) + count(&walled, TerrainKind::HighWall);
    assert!(walls > 20, "wall lines painted, gaps proven by validity");
}

#[test]
fn the_road_winds_from_edge_to_feature() {
    let rows = TerrainTuning::default();
    let spec = archetype("river_bridge").expect("an archetype").spec(11);
    assert!(spec.road);
    let field = generate(&spec, &rows).expect("it generates");
    validity(&spec, &field, &rows).expect("road connected");
    // A winding road is not a straight stripe: its rows vary.
    let (width, height) = field.terrain.dims();
    let mut rows_used = vec![false; height];
    for (y, used) in rows_used.iter_mut().enumerate() {
        *used = (0..width).any(|x| field.terrain.at_tile(x, y) == Some(TerrainKind::Road));
    }
    let span = rows_used.iter().filter(|used| **used).count();
    assert!(span > 4, "road spans only {span} rows: not winding");
}

#[test]
fn generation_is_deterministic_from_seed_and_spec() {
    let rows = TerrainTuning::default();
    for archetype in ARCHETYPES.iter() {
        let spec = archetype.spec(42);
        let one = generate(&spec, &rows).expect("it generates");
        let two = generate(&spec, &rows).expect("it generates");
        assert_eq!(one.terrain, two.terrain, "{}", archetype.name);
        assert_eq!(one.deploy_a, two.deploy_a);
        assert_eq!(one.deploy_b, two.deploy_b);
        assert_eq!(one.objective, two.objective);
        assert_eq!(one.report, two.report);
    }
    // A different seed is a different field, not the same painting.
    let spec = archetype("river_bridge").expect("an archetype").spec(1);
    let other = archetype("river_bridge").expect("an archetype").spec(2);
    assert_ne!(
        generate(&spec, &rows)
            .expect("it generates")
            .terrain
            .tiles(),
        generate(&other, &rows)
            .expect("it generates")
            .terrain
            .tiles()
    );
}

#[test]
fn a_thousand_sampled_specs_are_valid() {
    let rows = TerrainTuning::default();
    let mut valid = 0;
    let mut failures: Vec<String> = Vec::new();
    let mut rerolls = 0u32;
    for i in 0..1000u64 {
        let archetype = &ARCHETYPES[(i as usize) % ARCHETYPES.len()];
        let mut spec = archetype.spec(i.wrapping_mul(2_654_435_761));
        // Vary size and the asked densities deterministically, so the
        // sample is specs, not one spec a thousand times.
        let size = [64.0, 80.0, 96.0, 120.0][(i as usize / ARCHETYPES.len()) % 4];
        spec.size = (size, size);
        let jitter = ((i * 37) % 50) as f32 / 100.0;
        if spec.forest_density > 0.0 {
            spec.forest_density = (spec.forest_density + jitter - 0.25).clamp(0.05, 0.8);
        }
        if spec.mountain > 0.0 {
            spec.mountain = (spec.mountain + jitter - 0.25).clamp(0.1, 1.0);
        }
        if spec.town > 0.0 {
            spec.town = (spec.town + jitter - 0.25).clamp(0.1, 1.0);
        }
        match generate(&spec, &rows) {
            Ok(field) => {
                rerolls += field.report.rerolls;
                assert_eq!(
                    field.report.rerolls as usize,
                    field
                        .report
                        .rejections
                        .len()
                        .min(field.report.rerolls as usize),
                    "report counts its re-rolls"
                );
                match validity(&spec, &field, &rows) {
                    Ok(()) => valid += 1,
                    Err(why) => {
                        failures.push(format!("{} seed {}: {why}", archetype.name, spec.seed))
                    }
                }
            }
            Err(why) => failures.push(format!("{} seed {}: {why}", archetype.name, spec.seed)),
        }
    }
    eprintln!(
        "1000-spec sample: {valid} valid, {rerolls} re-rolls, {} failures",
        failures.len()
    );
    assert!(
        valid >= 990,
        "{valid}/1000 valid ({rerolls} re-rolls); first failures: {:?}",
        &failures[..failures.len().min(5)]
    );
}

#[test]
fn combined_features_still_generate_a_valid_field() {
    let rows = TerrainTuning::default();
    // Everything at once, and the cavern with furniture: composition
    // is where generators seal zones.
    for spec in [
        BattlefieldSpec {
            seed: 5,
            river: Some(RiverSpec {
                bridge: true,
                ford: true,
                width_metres: 8.0,
                bridges: 0,
                ..RiverSpec::default()
            }),
            mountain: 0.7,
            forest_density: 0.35,
            town: 0.6,
            road: true,
            walls: true,
            ..BattlefieldSpec::default()
        },
        BattlefieldSpec {
            seed: 6,
            interior: true,
            river: Some(RiverSpec::default()),
            forest_density: 0.2,
            town: 0.4,
            road: true,
            walls: true,
            ..BattlefieldSpec::default()
        },
    ] {
        let field = generate(&spec, &rows).expect("it generates");
        validity(&spec, &field, &rows).expect("it is valid");
    }
}

#[test]
fn an_uncrossable_river_is_a_named_failure_not_a_hang() {
    let rows = TerrainTuning::default();
    let spec = BattlefieldSpec {
        seed: 3,
        river: Some(RiverSpec {
            bridge: false,
            ford: false,
            width_metres: 6.0,
            bridges: 0,
            ..RiverSpec::default()
        }),
        ..BattlefieldSpec::default()
    };
    let why = generate(&spec, &rows).unwrap_err();
    assert!(why.contains("no_crossing"), "{why}");
}

#[test]
fn dynamic_size_fits_the_armies_and_archetypes_scale() {
    use sim::battlefield::{ARCHETYPES, BattlefieldSpec, generate};
    use sim::tuning::Tuning;
    let rows = Tuning::default().terrain;
    let dynamic = BattlefieldSpec {
        size: (0.0, 0.0),
        ..BattlefieldSpec::default()
    };
    let small = dynamic.sized_for(12, 0.0);
    let company = dynamic.sized_for(72, 6.0);
    let host = dynamic.sized_for(500, 6.0);
    assert!(small.size.0 < company.size.0 && company.size.0 < host.size.0);
    assert!(host.size.0 <= 176.0 && small.size.0 >= 56.0);
    // Explicit size is the author's, unchanged.
    assert_eq!(
        BattlefieldSpec::default().sized_for(500, 6.0).size,
        (80.0, 80.0)
    );
    // Every archetype generates valid at skirmish, company and
    // host sizes: attributes scale, they are not painted for 80m.
    for archetype in ARCHETYPES.iter() {
        for total in [16usize, 72, 500] {
            let spec = archetype.spec_for(11, total, 6.0);
            generate(&spec, &rows).unwrap_or_else(|why| {
                panic!(
                    "{} at {total} soldiers ({}x{}): {why}",
                    archetype.name, spec.size.0, spec.size.1
                )
            });
        }
    }
}

#[test]
fn hand_authored_specials_generate_in_the_same_spec_format() {
    use sim::battlefield::{BattlefieldSpec, HandMap, generate, special};
    use sim::tuning::Tuning;
    let rows = Tuning::default().terrain;
    let spec = special("old_bridge_town").expect("a special");
    let made = generate(&spec, &rows).expect("hand map valid");
    assert_eq!(made.terrain.dims(), (30, 12));
    assert_eq!(made.report.rerolls, 0);
    // A sealed hand map is refused by name, never re-rolled.
    let sealed = BattlefieldSpec {
        hand: Some(HandMap {
            rows: (0..12).map(|_| ".....W....".to_owned()).collect(),
        }),
        ..BattlefieldSpec::default()
    };
    let why = generate(&sealed, &rows).expect_err("sealed refused");
    assert!(why.contains("sealed"), "{why}");
    // The spec round-trips through RON like a scenario file writes.
    let text = ron::to_string(&spec).expect("serializes");
    let back: BattlefieldSpec = ron::from_str(&text).expect("parses");
    assert_eq!(back, spec);
}
