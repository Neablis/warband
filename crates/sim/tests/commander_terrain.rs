//! M8 part 5: the AI commander reads the ground. It crosses at a
//! bridge or ford instead of advancing into deep water, puts its
//! archers in cover, and routes around mud where a road is faster
//! — each order logged with the terrain reason in words. Flat
//! ground is the old commander exactly: no terrain reasons.

use glam::{Vec2, vec2};
use sim::command::Command;
use sim::commander::{AiCommander, DecisionReason};
use sim::company::SquadOrder;
use sim::driver::Driver;
use sim::fighter::{Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::terrain::{Terrain, TerrainKind};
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
        name: "commander terrain".to_owned(),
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

fn rank(side: Side, troop: TroopKind, x: f32, count: usize) -> Vec<Spawn> {
    (0..count)
        .map(|i| {
            spawn(
                side,
                troop,
                vec2(x, (i as f32 - (count - 1) as f32 / 2.0) * 1.2),
            )
        })
        .collect()
}

/// A river two tiles wide down the middle (x in [-2, 2)), one
/// bridge row north of centre (y in [4, 6)).
fn river_with_bridge() -> Terrain {
    let mut terrain = Terrain::new(2.0, 20, 12, TerrainKind::Grass);
    for y in 0..12 {
        for x in [9, 10] {
            assert!(terrain.set_tile(x, y, TerrainKind::Deep));
        }
    }
    for x in [9, 10] {
        assert!(terrain.set_tile(x, 8, TerrainKind::Bridge));
    }
    terrain
}

#[test]
fn the_commander_crosses_at_the_bridge_and_logs_why() {
    let mut spawns = rank(Side::Blue, TroopKind::Warrior, -10.0, 6);
    spawns.extend(rank(Side::Red, TroopKind::Warrior, 14.0, 6));
    let w = world(spawns, Some(river_with_bridge()));
    let mut commander = AiCommander::new(Side::Blue);
    let decision = commander.decide(&w);
    let crossing: Vec<_> = decision
        .orders
        .iter()
        .filter(|order| order.reason == DecisionReason::TerrainCrossing)
        .collect();
    assert_eq!(crossing.len(), 1, "{decision:?}");
    let SquadOrder::MoveTo(anchor) = crossing[0].order else {
        panic!("a crossing is a MoveTo, got {:?}", crossing[0].order);
    };
    assert!(anchor.pos.x > 2.0, "anchor east of the river: {anchor:?}");
    let entry = decision
        .log
        .iter()
        .find(|entry| entry.reason == DecisionReason::TerrainCrossing)
        .expect("log entry");
    assert!(entry.detail.contains("deep"), "{}", entry.detail);
    assert!(entry.detail.contains("bridge"), "{}", entry.detail);
}

#[test]
fn the_ai_crosses_the_river_unaided_under_its_commander() {
    let mut spawns = rank(Side::Blue, TroopKind::Warrior, -10.0, 6);
    spawns.extend(rank(Side::Red, TroopKind::Warrior, 16.0, 3));
    let terrain = river_with_bridge();
    let mut w = world(spawns, Some(terrain.clone()));
    for f in &mut w.fighters[6..] {
        f.stands = true;
    }
    let mut commander = AiCommander::new(Side::Blue);
    let mut driver = Driver::new(&w, 7);
    let mut log = Vec::new();
    let mut crossed_bridge = false;
    for _ in 0..7200 {
        let decision = commander.decide(&w);
        log.extend(decision.log.iter().cloned());
        commander.apply(&mut w, &decision);
        driver.step(&mut w, Command::default(), &mut Vec::new());
        for f in &w.fighters[..6] {
            assert_ne!(
                terrain.at(f.pos),
                TerrainKind::Deep,
                "in deep water at {:?}",
                f.pos
            );
            crossed_bridge |= terrain.at(f.pos) == TerrainKind::Bridge;
        }
        if w.fighters[..6]
            .iter()
            .all(|f| f.pos.x > 4.0 && f.stance != Stance::Down)
        {
            break;
        }
    }
    assert!(
        crossed_bridge,
        "nobody stood on the bridge: pos {:?}",
        w.fighters[..6].iter().map(|f| f.pos).collect::<Vec<_>>()
    );
    assert!(
        w.fighters[..6].iter().all(|f| f.pos.x > 4.0),
        "blue did not get across: {:?}",
        w.fighters[..6].iter().map(|f| f.pos).collect::<Vec<_>>()
    );
    assert!(
        log.iter()
            .any(|entry| entry.reason == DecisionReason::TerrainCrossing),
        "the decision log never named the crossing"
    );
}

#[test]
fn the_commander_puts_archers_in_cover() {
    // Archers on open grass, a forest copse just behind them, the
    // enemy in bow range to the east: the order is into the trees.
    let mut terrain = Terrain::new(2.0, 24, 16, TerrainKind::Grass);
    for y in 6..10 {
        for x in 7..10 {
            assert!(terrain.set_tile(x, y, TerrainKind::Forest));
        }
    }
    let mut spawns = rank(Side::Blue, TroopKind::Archer, -3.0, 4);
    spawns.extend(rank(Side::Red, TroopKind::Warrior, 14.0, 4));
    let w = world(spawns, Some(terrain.clone()));
    let mut commander = AiCommander::new(Side::Blue);
    let decision = commander.decide(&w);
    let cover: Vec<_> = decision
        .orders
        .iter()
        .filter(|order| order.reason == DecisionReason::TerrainCover)
        .collect();
    assert_eq!(cover.len(), 1, "{decision:?}");
    let SquadOrder::MoveTo(anchor) = cover[0].order else {
        panic!("cover is a MoveTo, got {:?}", cover[0].order);
    };
    assert_eq!(
        terrain.at(anchor.pos),
        TerrainKind::Forest,
        "anchor in the forest: {anchor:?}"
    );
    let entry = decision
        .log
        .iter()
        .find(|entry| entry.reason == DecisionReason::TerrainCover)
        .expect("log entry");
    assert!(entry.detail.contains("forest"), "{}", entry.detail);
    assert!(entry.detail.contains("cover"), "{}", entry.detail);
}

#[test]
fn the_commander_routes_around_mud_where_a_road_is_faster() {
    // A mud patch across the direct line east, a road row north
    // of it: the detour is genuinely faster than wading.
    let mut terrain = Terrain::new(2.0, 24, 16, TerrainKind::Grass);
    for y in 5..11 {
        for x in 11..15 {
            assert!(terrain.set_tile(x, y, TerrainKind::Mud));
        }
    }
    for x in 0..24 {
        assert!(terrain.set_tile(x, 12, TerrainKind::Road));
    }
    let mut spawns = rank(Side::Blue, TroopKind::Warrior, -14.0, 6);
    spawns.extend(rank(Side::Red, TroopKind::Warrior, 16.0, 6));
    let w = world(spawns, Some(terrain));
    let mut commander = AiCommander::new(Side::Blue);
    let decision = commander.decide(&w);
    let avoid: Vec<_> = decision
        .orders
        .iter()
        .filter(|order| order.reason == DecisionReason::TerrainAvoidSlow)
        .collect();
    assert_eq!(avoid.len(), 1, "{decision:?}");
    let SquadOrder::MoveTo(anchor) = avoid[0].order else {
        panic!(
            "avoiding mud is a MoveTo waypoint, got {:?}",
            avoid[0].order
        );
    };
    assert!(anchor.pos.y > 4.0, "waypoint bends north: {anchor:?}");
    let entry = decision
        .log
        .iter()
        .find(|entry| entry.reason == DecisionReason::TerrainAvoidSlow)
        .expect("log entry");
    assert!(entry.detail.contains("mud"), "{}", entry.detail);
    assert!(entry.detail.contains("road"), "{}", entry.detail);
}

#[test]
fn flat_ground_gets_no_terrain_reasons() {
    let mut spawns = rank(Side::Blue, TroopKind::Warrior, -10.0, 6);
    spawns.extend(rank(Side::Red, TroopKind::Warrior, 14.0, 6));
    let w = world(spawns, None);
    let mut commander = AiCommander::new(Side::Blue);
    let decision = commander.decide(&w);
    assert!(
        decision.orders.iter().all(|order| !matches!(
            order.reason,
            DecisionReason::TerrainCrossing
                | DecisionReason::TerrainCover
                | DecisionReason::TerrainAvoidSlow
        )),
        "{decision:?}"
    );
}
