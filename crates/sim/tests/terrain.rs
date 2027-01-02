//! M8 part 1 contracts: the terrain kind table, the tile grid, the
//! battlefield generation, and flat-by-default scenarios. Part 4 adds
//! cover, projectile blocking, height range and targeting sight.

use glam::Vec2;
use sim::arrows::Projectile;
use sim::battlefield::{BattlefieldSpec, Biome, RiverSpec, generate};
use sim::command::{Command, orders};
use sim::execution::bow_target_shootable;
use sim::fighter::{FighterId, Side, Stance};
use sim::scenario_file::ScenarioFile;
use sim::terrain::{Terrain, TerrainKind};
use sim::troops::TroopKind;
use sim::tuning::{TerrainTuning, Tuning};
use sim::world::World;

#[test]
fn every_kind_is_a_named_row() {
    let names: Vec<_> = TerrainKind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(
        names,
        [
            "grass",
            "mud",
            "shallow",
            "deep",
            "forest",
            "rock",
            "road",
            "bridge",
            "town",
            "building",
            "low_wall",
            "high_wall",
            "cavern_floor",
            "cavern_wall",
            "sand",
            "snow",
            "marsh",
            "lava",
            "ruin",
            "ancient_forest",
            "stone_hall",
        ]
    );
    for kind in TerrainKind::ALL {
        assert_eq!(TerrainKind::from_name(kind.name()), Some(kind));
    }
    assert_eq!(TerrainKind::from_name("obsidian"), None);
}

#[test]
fn the_rows_say_what_the_milestone_says() {
    let rows = TerrainTuning::default();
    let row = |kind| rows.row(kind);
    // Speed through tiles: mud and shallow water slow, road speeds.
    assert!(row(TerrainKind::Mud).move_mult < row(TerrainKind::Grass).move_mult);
    assert!(row(TerrainKind::Shallow).move_mult < row(TerrainKind::Grass).move_mult);
    assert!(row(TerrainKind::Road).move_mult > row(TerrainKind::Grass).move_mult);
    assert!(!row(TerrainKind::Shallow).blocks_move);
    assert!(!row(TerrainKind::Bridge).blocks_move);
    assert!(!row(TerrainKind::CavernFloor).blocks_move);
    // Hard blocks: deep water, buildings, rock, walls, cavern wall.
    for kind in [
        TerrainKind::Deep,
        TerrainKind::Rock,
        TerrainKind::Building,
        TerrainKind::LowWall,
        TerrainKind::HighWall,
        TerrainKind::CavernWall,
    ] {
        assert!(row(kind).blocks_move, "{kind:?} should block movement");
    }
    // A low wall gives cover but sight and projectiles pass it.
    let low = row(TerrainKind::LowWall);
    assert!(low.cover > 0.0 && !low.blocks_sight && !low.blocks_projectiles);
    // A high wall and a building stop sight and projectiles.
    for kind in [TerrainKind::HighWall, TerrainKind::Building] {
        assert!(row(kind).blocks_sight, "{kind:?}");
        assert!(row(kind).blocks_projectiles, "{kind:?}");
        assert!(row(kind).height > low.height, "{kind:?}");
    }
    // Forest is cover you can stand in, not a sight blocker.
    let forest = row(TerrainKind::Forest);
    assert!(forest.cover > 0.0 && !forest.blocks_move && !forest.blocks_sight);
}

#[test]
fn the_grid_answers_at_a_place() {
    let rows = TerrainTuning::default();
    // 5x5 tiles of 2 m, centred on the origin: -5..5 on both axes.
    let mut terrain = Terrain::new(2.0, 5, 5, TerrainKind::Grass);
    assert_eq!(terrain.dims(), (5, 5));
    assert_eq!(terrain.at(Vec2::ZERO), TerrainKind::Grass);
    assert!(terrain.set_tile(1, 2, TerrainKind::Mud));
    assert!(terrain.set_tile(3, 2, TerrainKind::Deep));
    assert!(terrain.set_tile(2, 2, TerrainKind::Forest));
    assert!(terrain.set_height(2, 2, 1));
    assert!(!terrain.set_tile(5, 2, TerrainKind::Mud));

    let mud = terrain.tile_center(1, 2);
    assert_eq!(terrain.at(mud), TerrainKind::Mud);
    assert_eq!(terrain.tile_at(mud), Some((1, 2)));
    assert!(terrain.move_mult(mud, &rows) < 1.0);
    assert!(terrain.passable(mud, &rows));

    let deep = terrain.tile_center(3, 2);
    assert!(!terrain.passable(deep, &rows));
    assert!(!terrain.passable_tile(3, 2, &rows));

    let forest = terrain.tile_center(2, 2);
    assert!(terrain.cover(forest, &rows) > 0.0);
    assert_eq!(terrain.height(forest), 1);
    assert_eq!(terrain.height(mud), 0);

    // Off the grid is flat grass: nobody is trapped by the edge.
    let outside = Vec2::new(100.0, 0.0);
    assert!(!terrain.contains(outside));
    assert_eq!(terrain.tile_at(outside), None);
    assert_eq!(terrain.at(outside), TerrainKind::Grass);
    assert!(terrain.passable(outside, &rows));
    assert_eq!(terrain.cover(outside, &rows), 0.0);
    assert_eq!(terrain.height(outside), 0);
}

#[test]
fn a_grid_built_from_tiles_refuses_the_wrong_count() {
    let tiles = vec![TerrainKind::Grass; 4];
    assert!(Terrain::from_tiles(2.0, 2, 2, tiles.clone(), vec![0; 4]).is_ok());
    assert!(Terrain::from_tiles(2.0, 3, 2, tiles, vec![0; 6]).is_err());
    assert!(Terrain::from_tiles(0.0, 2, 2, vec![TerrainKind::Grass; 4], vec![0; 4]).is_err());
}

#[test]
fn sight_crosses_low_walls_and_forest_but_not_high_walls() {
    let rows = TerrainTuning::default();
    let mut terrain = Terrain::new(2.0, 7, 3, TerrainKind::Grass);
    let a = terrain.tile_center(0, 1);
    let b = terrain.tile_center(6, 1);
    assert!(terrain.line_of_sight(a, b, &rows));

    assert!(terrain.set_tile(3, 1, TerrainKind::LowWall));
    assert!(terrain.line_of_sight(a, b, &rows));
    assert!(terrain.set_tile(3, 1, TerrainKind::Forest));
    assert!(terrain.line_of_sight(a, b, &rows));

    assert!(terrain.set_tile(3, 1, TerrainKind::HighWall));
    assert!(!terrain.line_of_sight(a, b, &rows));
    assert!(terrain.set_tile(3, 1, TerrainKind::Building));
    assert!(!terrain.line_of_sight(a, b, &rows));

    // From a hill at both ends, the same high wall no longer blocks.
    assert!(terrain.set_tile(3, 1, TerrainKind::HighWall));
    assert!(terrain.set_height(0, 1, 2));
    assert!(terrain.set_height(6, 1, 2));
    assert!(terrain.line_of_sight(a, b, &rows));
}

#[test]
fn a_spec_validates_its_numbers_by_name() {
    assert!(BattlefieldSpec::default().validate().is_ok());
    let bad = BattlefieldSpec {
        forest_density: 1.5,
        ..BattlefieldSpec::default()
    };
    assert!(bad.validate().unwrap_err().contains("forest_density"));
    let bad = BattlefieldSpec {
        size: (0.0, 80.0),
        ..BattlefieldSpec::default()
    };
    assert!(bad.validate().unwrap_err().contains("size"));
    let bad = BattlefieldSpec {
        river: Some(RiverSpec {
            width_metres: 0.0,
            ..RiverSpec::default()
        }),
        ..BattlefieldSpec::default()
    };
    assert!(bad.validate().unwrap_err().contains("river.width_metres"));
}

#[test]
fn the_generator_paints_the_spec_it_was_asked_for() {
    let rows = TerrainTuning::default();
    let spec = BattlefieldSpec {
        seed: 7,
        river: Some(RiverSpec::default()),
        ..BattlefieldSpec::default()
    };
    let one = generate(&spec, &rows).expect("a spec generates");
    let two = generate(&spec, &rows).expect("a spec generates");
    assert_eq!(one.terrain, two.terrain);
    // 80 m at 2 m tiles; a river with a bridge, not flat grass.
    assert_eq!(one.terrain.dims(), (40, 40));
    assert!(one.terrain.tiles().contains(&TerrainKind::Deep));
    assert!(one.terrain.tiles().contains(&TerrainKind::Bridge));
    assert!(one.deploy_a.center.x < 0.0 && one.deploy_b.center.x > 0.0);
    assert!(one.terrain.passable(one.objective, &rows));

    let cavern = BattlefieldSpec {
        biome: Biome::Cavern,
        interior: true,
        ..BattlefieldSpec::default()
    };
    let inside = generate(&cavern, &rows).expect("a cavern generates");
    assert!(inside.terrain.tiles().contains(&TerrainKind::CavernFloor));
    assert!(inside.terrain.tiles().contains(&TerrainKind::CavernWall));
}

const DUEL: &str = r#"(
    version: 1,
    groups: [
        (id: "blue", side: Blue, count: 1, at: (-3.0, 0.0)),
        (id: "red", side: Red, count: 1, at: (3.0, 0.0)),
    ],
)"#;

#[test]
fn absent_battlefield_is_flat_and_present_battlefield_rides_along() {
    let flat = ScenarioFile::from_ron(DUEL).expect("a duel loads");
    assert_eq!(flat.battlefield, None);
    let scenario = flat.expand(0);
    assert_eq!(scenario.battlefield, None);
    let world = World::new(&scenario, Tuning::default(), 1);
    assert!(world.terrain.is_none());

    // The duel's own spots are in the river on this field; the
    // battlefield duel deploys in the generated zones instead, as
    // startup now refuses a spawn standing in deep water.
    let text = DUEL
        .replacen(
            "version: 1,",
            "version: 1, battlefield: Some((seed: 7, river: Some((bridge: true, ford: false)))),",
            1,
        )
        .replace("at: (-3.0, 0.0)", "at: (-23.0, 1.0)")
        .replace("at: (3.0, 0.0)", "at: (23.0, 1.0)");
    let file = ScenarioFile::from_ron(&text).expect("a battlefield spec loads");
    let spec = file.battlefield.clone().expect("the spec is there");
    assert_eq!(spec.seed, 7);
    assert_eq!(spec.size, (80.0, 80.0));
    assert!(spec.river.expect("a river").bridge);
    // And it writes back out as itself, for the editor's save.
    assert_eq!(
        ScenarioFile::from_ron(&file.to_ron()).expect("it reloads"),
        file
    );
    let scenario = file.expand(0);
    assert_eq!(scenario.battlefield, Some(spec));
    let world = World::new(&scenario, Tuning::default(), 1);
    assert!(world.terrain.is_some());

    // A spec whose numbers cannot be fought is refused by name.
    let bad = DUEL.replacen(
        "version: 1,",
        "version: 1, battlefield: Some((forest_density: 2.0)),",
        1,
    );
    let why = ScenarioFile::from_ron(&bad).unwrap_err();
    assert!(why.contains("forest_density"), "{why}");
}

#[test]
fn terrain_numbers_are_tuning_rows_with_sliders() {
    let mut tuning = Tuning::default();
    assert_eq!(tuning.terrain, TerrainTuning::default());
    for name in [
        "terrain.tile_metres",
        "terrain.grass.move_mult",
        "terrain.mud.move_mult",
        "terrain.forest.cover",
        "terrain.low_wall.height",
        "terrain.cavern_wall.cover",
    ] {
        assert!(
            Tuning::fields().iter().any(|f| f.name == name),
            "no slider for {name}"
        );
    }
    let mud = Tuning::fields()
        .iter()
        .find(|f| f.name == "terrain.mud.move_mult")
        .expect("a mud slider");
    (mud.set)(&mut tuning, 0.25);
    assert_eq!(tuning.terrain.row(TerrainKind::Mud).move_mult, 0.25);

    tuning.terrain.forest.cover = 2.0;
    let why = tuning.validate().unwrap_err();
    assert!(why.contains("terrain.forest.cover"), "{why}");
}

/// A 62x10 m field of 2 m tiles: tile centres on even x, y = 0 the
/// middle row. Tile 15 is centred on x = 0, tile 16 on x = 2.
fn field() -> Terrain {
    Terrain::new(2.0, 31, 5, TerrainKind::Grass)
}

/// An archer at `shooter` and a warrior at `target` on `terrain`,
/// the warrior with health to spare so a hit can be measured whole:
/// a plain 25-damage arrow takes 100 from a warrior facing it.
fn shot_world(terrain: Terrain, shooter: Vec2, target: Vec2) -> Result<World, String> {
    let scenario = ScenarioFile::from_ron(DUEL)?.expand(0);
    let mut world = World::new(&scenario, Tuning::default(), 1);
    world.terrain = Some(terrain);
    world.fighters[0].troop = TroopKind::Archer;
    world.fighters[0].pos = shooter;
    world.fighters[0].stamina = 100.0;
    world.fighters[1].troop = TroopKind::Warrior;
    world.fighters[1].pos = target;
    world.fighters[1].facing = Vec2::NEG_X;
    world.fighters[1].stance = Stance::Ready;
    world.fighters[1].health = 1000.0;
    Ok(world)
}

fn arrow(world: &World, arcing: bool) -> Projectile {
    let (from, to) = (world.fighters[0].pos, world.fighters[1].pos);
    Projectile {
        by: FighterId(0),
        side: Side::Blue,
        pos: from,
        height: if arcing { 0.0 } else { 1.2 },
        vel: if arcing {
            Vec2::ZERO
        } else {
            (to - from).normalize_or_zero() * 30.0
        },
        arcing,
        landing: to,
        start: from,
        left: if arcing { 72 } else { 120 },
        flight: if arcing { 72 } else { 120 },
        level: 1,
        damage_mult: 1.0,
        damage: 25.0,
        guard_damage: 5.0,
        pierce_share: 0.0,
        stamina_refund: 0.0,
    }
}

/// Looses one arrow and runs the fight until it lands or stops:
/// the health the target lost.
fn health_lost(world: &mut World, arcing: bool) -> f32 {
    let shot = arrow(world, arcing);
    world.projectiles.push(shot);
    for _ in 0..160 {
        if world.projectiles.is_empty() {
            break;
        }
        let commands = orders([
            (FighterId(0), Command::default()),
            (FighterId(1), Command::default()),
        ]);
        let mut events = Vec::new();
        world.step(&commands, &mut events);
    }
    1000.0 - world.fighters[1].health
}

#[test]
fn cover_is_measured_for_forest_low_wall_and_building() {
    let shooter = Vec2::new(-10.0, 0.0);
    let target = Vec2::new(2.0, 0.0);
    // Flat grass on terrain is the old fight: the whole 100.
    let mut world = shot_world(field(), shooter, target).expect("a world");
    assert_eq!(health_lost(&mut world, false), 100.0);

    // Standing in forest: its 0.4 cover removes that share.
    let mut terrain = field();
    assert!(terrain.set_tile(16, 2, TerrainKind::Forest));
    let mut world = shot_world(terrain, shooter, target).expect("a world");
    assert_eq!(health_lost(&mut world, false), 60.0);

    // Just behind a forest edge, the same.
    let mut terrain = field();
    assert!(terrain.set_tile(15, 2, TerrainKind::Forest));
    let mut world = shot_world(terrain, shooter, target).expect("a world");
    assert_eq!(health_lost(&mut world, false), 60.0);

    // Just behind a low wall: flat shots pass it, half the effect gone.
    let mut terrain = field();
    assert!(terrain.set_tile(15, 2, TerrainKind::LowWall));
    let mut world = shot_world(terrain, shooter, target).expect("a world");
    assert_eq!(health_lost(&mut world, false), 50.0);

    // Forest behind the wall does not stack on it: strongest only.
    let mut terrain = field();
    assert!(terrain.set_tile(14, 2, TerrainKind::Forest));
    assert!(terrain.set_tile(15, 2, TerrainKind::LowWall));
    let mut world = shot_world(terrain, shooter, target).expect("a world");
    assert_eq!(health_lost(&mut world, false), 50.0);

    // A wall behind the target, or a tile too far in front of him,
    // is not cover against this shot.
    for wall_tile in [17, 14] {
        let mut terrain = field();
        assert!(terrain.set_tile(wall_tile, 2, TerrainKind::LowWall));
        let mut world = shot_world(terrain, shooter, target).expect("a world");
        assert_eq!(
            health_lost(&mut world, false),
            100.0,
            "wall tile {wall_tile}"
        );
    }

    // Behind a building an arc that clears it still loses the
    // building's 0.6 cover.
    let mut terrain = field();
    assert!(terrain.set_tile(15, 2, TerrainKind::Building));
    let mut world = shot_world(terrain, Vec2::new(-18.0, 0.0), target).expect("a world");
    assert_eq!(health_lost(&mut world, true), 40.0);
}

#[test]
fn flat_shots_stop_at_high_walls_and_buildings_and_arcs_clear_by_apex() {
    let target = Vec2::new(2.0, 0.0);
    for kind in [TerrainKind::HighWall, TerrainKind::Building] {
        // Flat, from 12 m: the wall or building at x = 0 stops it.
        let mut terrain = field();
        assert!(terrain.set_tile(15, 2, kind));
        let mut world = shot_world(terrain, Vec2::new(-10.0, 0.0), target).expect("a world");
        assert_eq!(health_lost(&mut world, false), 0.0, "{kind:?} flat");
        assert!(world.projectiles.is_empty(), "{kind:?} flat stopped");

        // Arcing the same 12 m: apex 3 m does not clear a 3 m high
        // wall or a 4 m building.
        let mut terrain = field();
        assert!(terrain.set_tile(15, 2, kind));
        let mut world = shot_world(terrain, Vec2::new(-10.0, 0.0), target).expect("a world");
        assert_eq!(health_lost(&mut world, true), 0.0, "{kind:?} short arc");

        // Arcing 20 m: apex 5 m clears both, and landing just behind
        // it takes the 0.6 cover.
        let mut terrain = field();
        assert!(terrain.set_tile(15, 2, kind));
        let mut world = shot_world(terrain, Vec2::new(-18.0, 0.0), target).expect("a world");
        assert_eq!(health_lost(&mut world, true), 40.0, "{kind:?} long arc");
    }

    // A long arc over a building to a target well behind it: clear,
    // and no cover, because he is not just behind it.
    let mut terrain = field();
    assert!(terrain.set_tile(15, 2, TerrainKind::Building));
    let mut world =
        shot_world(terrain, Vec2::new(-20.0, 0.0), Vec2::new(20.0, 0.0)).expect("a world");
    assert_eq!(health_lost(&mut world, true), 100.0);
}

#[test]
fn bow_targeting_respects_sight_and_whether_an_arc_clears() {
    let target = Vec2::new(2.0, 0.0);
    let shootable =
        |world: &World| bow_target_shootable(world, &world.fighters[0], &world.fighters[1], false);
    for kind in [TerrainKind::HighWall, TerrainKind::Building] {
        // 12 m: no sight for a flat shot, and the arc's apex does
        // not clear it either, so she does not loose at him.
        let mut terrain = field();
        assert!(terrain.set_tile(15, 2, kind));
        let world = shot_world(terrain, Vec2::new(-10.0, 0.0), target).expect("a world");
        assert!(!shootable(&world), "{kind:?} at 12 m");

        // 20 m: still no sight, but the arc clears, so he is a
        // target again.
        let mut terrain = field();
        assert!(terrain.set_tile(15, 2, kind));
        let world = shot_world(terrain, Vec2::new(-18.0, 0.0), target).expect("a world");
        assert!(shootable(&world), "{kind:?} at 20 m");
    }

    // Forest and a low wall never hide him from a flat shot.
    for kind in [TerrainKind::Forest, TerrainKind::LowWall] {
        let mut terrain = field();
        assert!(terrain.set_tile(15, 2, kind));
        let world = shot_world(terrain, Vec2::new(-10.0, 0.0), target).expect("a world");
        assert!(shootable(&world), "{kind:?}");
    }
}

#[test]
fn height_extends_archer_range_and_sight() {
    let shootable =
        |world: &World| bow_target_shootable(world, &world.fighters[0], &world.fighters[1], false);
    // 44 m is past the bow's 40 m arc range on the flat...
    let world = shot_world(field(), Vec2::new(-20.0, 0.0), Vec2::new(24.0, 0.0)).expect("a world");
    assert!(!shootable(&world), "44 m flat");

    // ...and inside it from two levels up, at a tenth more range
    // per level.
    let mut terrain = field();
    assert!(terrain.set_height(5, 2, 2));
    let world = shot_world(terrain, Vec2::new(-20.0, 0.0), Vec2::new(24.0, 0.0)).expect("a world");
    assert!(shootable(&world), "44 m from a hill");

    // Shooting up at him costs the same share: 38 m at two levels
    // up is past the shortened 36 m.
    let mut terrain = field();
    assert!(terrain.set_height(24, 2, 2));
    let world = shot_world(terrain, Vec2::new(-20.0, 0.0), Vec2::new(18.0, 0.0)).expect("a world");
    assert!(!shootable(&world), "38 m uphill");

    // Sight from a hill: a high wall just in front of her hides a
    // man 12 m off on the flat, where no arc clears it either;
    // two levels up she sees and shoots over it.
    let mut terrain = field();
    assert!(terrain.set_tile(11, 2, TerrainKind::HighWall));
    let world = shot_world(terrain, Vec2::new(-10.0, 0.0), Vec2::new(2.0, 0.0)).expect("a world");
    assert!(!shootable(&world), "wall at her feet, flat");

    let mut terrain = field();
    assert!(terrain.set_tile(11, 2, TerrainKind::HighWall));
    assert!(terrain.set_height(10, 2, 2));
    let world = shot_world(terrain, Vec2::new(-10.0, 0.0), Vec2::new(2.0, 0.0)).expect("a world");
    assert!(shootable(&world), "wall at her feet, from a hill");
}
