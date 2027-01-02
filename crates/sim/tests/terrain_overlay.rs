//! M8 dynamic terrain: a sparse overlay over the painted grid.
//! Blood from injury and death, ground churned slow by fighting,
//! and a movable bridge that makes deep water passable where it is
//! placed and impassable again where it is lifted from. Flat
//! battles have no terrain and so no overlay: bit-identical, as
//! the regression guard asks. Blood is visual state in the sim
//! (deterministic, hashed, sparse) and never touches routing.

use glam::{Vec2, vec2};
use sim::command::Command;
use sim::company::{Anchor, SquadOrder};
use sim::driver::Driver;
use sim::fighter::{FighterId, Side, Stance};
use sim::pathing::FlowField;
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::terrain::{OverlayKind, Terrain, TerrainKind};
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, troop: TroopKind, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.5,
        pos,
        stands: false,
        troop,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

fn world(spawns: Vec<Spawn>, terrain: Option<Terrain>) -> World {
    let scenario = Scenario {
        name: "terrain overlay".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: true,
        objective: Default::default(),
        battlefield: None,
    };
    let mut world = World::new(&scenario, Tuning::default(), 7);
    world.terrain = terrain;
    world
}

/// Grass with a deep river two tiles wide down the middle and no
/// crossing painted: x in [-2, 2) is water.
fn river() -> Terrain {
    let mut terrain = Terrain::new(2.0, 20, 12, TerrainKind::Grass);
    for y in 0..12 {
        for x in [9, 10] {
            assert!(terrain.set_tile(x, y, TerrainKind::Deep));
        }
    }
    terrain
}

#[test]
fn blood_is_sparse_deterministic_and_never_routes() {
    let rows = Tuning::default().terrain;
    let mut one = river();
    let mut two = river();
    assert!(one.overlays().is_empty());
    let routing = one.routing_revision();
    // A death at the west bank: centre strongest, neighbours less,
    // nothing beyond the ring, and the same splat on a twin grid is
    // the same state entry for entry.
    one.splat_blood(vec2(-3.0, 0.0), 200);
    two.splat_blood(vec2(-3.0, 0.0), 200);
    assert_eq!(one.overlays(), two.overlays());
    assert!(one.overlays().len() <= 9, "{:?}", one.overlays());
    let centre = one.overlay_at(vec2(-3.0, 0.0), OverlayKind::Blood);
    let neighbour = one.overlay_at(vec2(-5.0, 0.0), OverlayKind::Blood);
    assert!(centre > neighbour && neighbour > 0, "{centre} {neighbour}");
    assert_eq!(one.overlay_at(vec2(-9.0, 0.0), OverlayKind::Blood), 0);
    // Saturating, never wrapping: more blood only darkens.
    one.splat_blood(vec2(-3.0, 0.0), 255);
    assert_eq!(one.overlay_at(vec2(-3.0, 0.0), OverlayKind::Blood), 255);
    // Blood is seen, not walked through differently: pace and
    // passability are the base tile's, and no flow field is
    // invalidated by it (the perf rule: hurts are frequent).
    assert_eq!(one.routing_revision(), routing);
    assert_eq!(one.move_mult(vec2(-3.0, 0.0), &rows), 1.0);
    assert!(one.passable(vec2(-3.0, 0.0), &rows));
}

#[test]
fn churned_ground_slows_the_tile_and_invalidates_routing() {
    let rows = Tuning::default().terrain;
    let mut terrain = Terrain::new(2.0, 20, 12, TerrainKind::Grass);
    let routing = terrain.routing_revision();
    assert!(terrain.add_overlay(vec2(0.0, 0.0), OverlayKind::Churned, 255));
    let pace = terrain.move_mult(vec2(0.0, 0.0), &rows);
    assert!(pace < 0.85 && pace > 0.5, "churned pace {pace}");
    // The tile beside it is untouched: sparse means sparse.
    assert_eq!(terrain.move_mult(vec2(4.0, 0.0), &rows), 1.0);
    assert!(terrain.routing_revision() > routing);
    // A flow field built before the churn no longer answers.
    let field = FlowField::build(
        &Terrain::new(2.0, 20, 12, TerrainKind::Grass),
        &rows,
        vec2(10.0, 0.0),
    );
    assert!(!field.answers_for(&terrain, &rows, vec2(10.0, 0.0)));
    // Clearing the overlay restores the painted pace exactly.
    assert!(terrain.clear_overlay(vec2(0.0, 0.0), OverlayKind::Churned));
    assert_eq!(terrain.move_mult(vec2(0.0, 0.0), &rows), 1.0);
    assert!(terrain.overlays().is_empty());
}

#[test]
fn a_placed_bridge_makes_the_river_passable_and_moving_it_moves_the_crossing() {
    let rows = Tuning::default().terrain;
    let mut terrain = river();
    assert!(!terrain.passable(vec2(0.0, 0.0), &rows));
    let field = FlowField::build(&terrain, &rows, vec2(10.0, 0.0));
    assert!(!field.reachable(&terrain, vec2(-10.0, 0.0)));

    // Placed over the west half of the river, then the east half:
    // a bridge is tiles, each placed, and the crossing exists only
    // where they stand.
    assert!(terrain.place_bridge(vec2(-1.0, 0.0), &rows));
    assert!(terrain.passable(vec2(-1.0, 0.0), &rows));
    assert!(!terrain.passable(vec2(1.0, 0.0), &rows));
    assert!(terrain.place_bridge(vec2(1.0, 0.0), &rows));
    let pace = terrain.move_mult(vec2(0.0, 0.0), &rows);
    assert!(
        (pace - rows.bridge.move_mult).abs() < 0.01,
        "bridge pace {pace}, row says {}",
        rows.bridge.move_mult
    );
    let field = FlowField::build(&terrain, &rows, vec2(10.0, 0.0));
    assert!(field.reachable(&terrain, vec2(-10.0, 0.0)));
    // The pre-bridge field is stale and says so.
    assert!(
        !FlowField::build(&river(), &rows, vec2(10.0, 0.0)).answers_for(
            &terrain,
            &rows,
            vec2(10.0, 0.0)
        )
    );

    // Moving the crossing north: the old tiles are water again.
    assert!(terrain.move_bridge(vec2(-1.0, 0.0), vec2(-1.0, 6.0), &rows));
    assert!(terrain.move_bridge(vec2(1.0, 0.0), vec2(1.0, 6.0), &rows));
    assert!(!terrain.passable(vec2(0.0, 0.0), &rows));
    assert!(terrain.passable(vec2(0.0, 6.0), &rows));
    // A bridge where it buys nothing (a road is already faster) and
    // a move with no bridge to move are refused, changing nothing.
    let mut road = Terrain::new(2.0, 20, 12, TerrainKind::Road);
    assert!(!road.place_bridge(vec2(0.0, 0.0), &rows));
    assert!(road.overlays().is_empty());
    assert!(!terrain.move_bridge(vec2(0.0, -6.0), vec2(0.0, 0.0), &rows));
}

#[test]
fn a_bridge_cannot_be_lifted_from_under_a_soldier_and_a_squad_crosses_it() {
    let mut spawns: Vec<Spawn> = (0..6)
        .map(|i| {
            spawn(
                Side::Blue,
                TroopKind::Warrior,
                vec2(-10.0, -3.0 + 1.2 * i as f32),
            )
        })
        .collect();
    spawns.push(spawn(Side::Red, TroopKind::Warrior, vec2(19.0, 0.0)));
    let mut w = world(spawns, Some(river()));
    w.fighters[6].stands = true;
    // No crossing exists until the bridge is placed, tile by tile.
    assert!(w.place_bridge(vec2(-1.0, 0.0)));
    assert!(w.place_bridge(vec2(1.0, 0.0)));
    let squad = w.squad_of(FighterId(0)).expect("a squad");
    let anchor = Anchor {
        pos: vec2(10.0, 0.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    assert!(w.issue_squad_order(squad, SquadOrder::MoveTo(anchor)));
    let mut driver = Driver::new(&w, 7);
    let mut crossed = false;
    for _ in 0..5400 {
        driver.step(&mut w, Command::default(), &mut Vec::new());
        if w.fighters[..6].iter().any(|f| f.pos.x > 2.0) {
            crossed = true;
        }
        if w.fighters[..6].iter().all(|f| f.pos.x > 6.0) {
            break;
        }
    }
    assert!(crossed, "nobody crossed the placed bridge");
    assert!(
        w.fighters[..6].iter().all(|f| f.pos.x > 6.0),
        "the squad did not dress east of the river: {:?}",
        w.fighters[..6].iter().map(|f| f.pos).collect::<Vec<_>>()
    );
    // With a soldier standing on it, the bridge stays.
    w.fighters[0].pos = vec2(0.0, 0.0);
    assert!(!w.remove_bridge(vec2(1.0, 0.0)));
    w.fighters[0].pos = vec2(10.0, 0.0);
    assert!(w.remove_bridge(vec2(1.0, 0.0)));
    let rows = Tuning::default().terrain;
    assert!(
        !w.terrain
            .as_ref()
            .expect("terrain")
            .passable(vec2(1.0, 0.0), &rows)
    );
}

#[test]
fn injury_and_death_blood_the_nearby_tiles_only_where_terrain_stands() {
    // Two warriors on grass terrain, left to fight: hurts and the
    // fall blood the tiles around the victim, deterministically.
    let fight = |terrain: Option<Terrain>| {
        let mut w = world(
            vec![
                spawn(Side::Blue, TroopKind::Warrior, vec2(-1.0, 0.0)),
                spawn(Side::Red, TroopKind::Warrior, vec2(1.0, 0.0)),
            ],
            terrain,
        );
        let mut driver = Driver::new(&w, 7);
        for _ in 0..3600 {
            driver.step(&mut w, Command::default(), &mut Vec::new());
            if w.fighters.iter().any(|f| f.stance == Stance::Down) {
                break;
            }
        }
        w
    };
    let grass = || Some(Terrain::new(2.0, 20, 12, TerrainKind::Grass));
    let one = fight(grass());
    let two = fight(grass());
    let blood: Vec<_> = one
        .terrain
        .as_ref()
        .expect("terrain")
        .overlays()
        .iter()
        .filter(|entry| entry.kind == OverlayKind::Blood)
        .collect();
    assert!(!blood.is_empty(), "a fight to the fall left no blood");
    assert_eq!(
        one.terrain.as_ref().expect("terrain").overlays(),
        two.terrain.as_ref().expect("terrain").overlays(),
        "same seed, same blood"
    );
    assert_eq!(one.state_hash(), two.state_hash());
    // The overlay is hashed state: clearing it changes the hash,
    // and a terrain fight with no overlay hashes as the same fight
    // always did (sparse: absent means absent).
    let mut cleared = fight(grass());
    let before = cleared.state_hash();
    if let Some(terrain) = &mut cleared.terrain {
        terrain.clear_overlays();
    }
    assert_ne!(cleared.state_hash(), before);
    // Flat: no terrain, and so no blood state. Absence is all
    // this shows; that the flat fight itself is unchanged from
    // before M8 is the golden tests' claim (`tests/golden.rs`),
    // not this one's.
    let flat = fight(None);
    assert!(flat.terrain.is_none(), "a flat fight grew terrain state");
}

#[test]
fn a_bridge_deck_refuses_solid_obstacles_and_never_makes_them_passable() {
    let rows = Tuning::default().terrain;
    // A deck buys a crossing over water, a ford, even a low wall it
    // ramps over — never a floor inside a building, high wall, rock
    // or cavern wall, where sight and arrows still stop.
    for kind in [
        TerrainKind::Building,
        TerrainKind::HighWall,
        TerrainKind::CavernWall,
        TerrainKind::Rock,
    ] {
        let mut terrain = Terrain::new(2.0, 20, 12, kind);
        assert!(
            !terrain.can_place_bridge(vec2(0.0, 0.0), &rows),
            "{kind:?} accepted a bridge deck"
        );
        assert!(!terrain.place_bridge(vec2(0.0, 0.0), &rows), "{kind:?}");
        assert!(terrain.overlays().is_empty(), "{kind:?}");
        // Even state written past placement (a loaded overlay) does
        // not make a solid obstacle standable.
        assert!(terrain.set_overlay(vec2(0.0, 0.0), OverlayKind::Bridge, 255));
        assert!(
            !terrain.passable(vec2(0.0, 0.0), &rows),
            "{kind:?} passable"
        );
    }
    for kind in [TerrainKind::Deep, TerrainKind::LowWall] {
        let mut terrain = Terrain::new(2.0, 20, 12, kind);
        assert!(terrain.place_bridge(vec2(0.0, 0.0), &rows), "{kind:?}");
        assert!(terrain.passable(vec2(0.0, 0.0), &rows), "{kind:?}");
    }
}

#[test]
fn overlay_rows_compose_pace_override_then_factor() {
    let rows = Tuning::default().terrain;
    let mut terrain = river();
    assert!(terrain.place_bridge(vec2(-1.0, 0.0), &rows));
    assert!(terrain.add_overlay(vec2(-1.0, 0.0), OverlayKind::Churned, 255));
    // The deck's pace override, then churn's factor on top of it:
    // a churned bridge is slower than a clean one, not restored to
    // the painted water's pace.
    let expected = rows.bridge.move_mult * OverlayKind::Churned.row().pace_factor;
    let pace = terrain.move_mult(vec2(-1.0, 0.0), &rows);
    assert!(
        (pace - expected).abs() < 0.001,
        "pace {pace}, want {expected}"
    );
}

#[test]
fn blood_builds_gradually_and_only_many_deaths_soak_the_ground() {
    let mut terrain = Terrain::new(2.0, 20, 12, TerrainKind::Grass);
    // One death's worth (the world sends 24) is a small pool:
    // centre visible, ring faint, nowhere near soaked.
    terrain.splat_blood(vec2(-3.0, 0.0), 24);
    let centre = terrain.overlay_at(vec2(-3.0, 0.0), OverlayKind::Blood);
    let neighbour = terrain.overlay_at(vec2(-5.0, 0.0), OverlayKind::Blood);
    assert!((16..48).contains(&centre), "one death centre {centre}");
    assert!(neighbour > 0 && neighbour <= centre / 3, "ring {neighbour}");
    // Death after death on the same ground is what soaks it.
    for _ in 0..9 {
        terrain.splat_blood(vec2(-3.0, 0.0), 24);
    }
    assert!(terrain.overlay_at(vec2(-3.0, 0.0), OverlayKind::Blood) >= 220);
    assert!(terrain.overlay_at(vec2(-5.0, 0.0), OverlayKind::Blood) >= 48);
}
