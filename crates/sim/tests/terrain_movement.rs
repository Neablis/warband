//! M8 part 2: movement and pathing on terrain. Speed comes from the
//! tile underfoot, the same for a possessed soldier and an AI one;
//! squads route around blocking ground by a flow field from their
//! order anchor and re-dress in their slots on the far side; nobody
//! stands in deep water. Flat ground is the battle it always was.

use glam::{Vec2, vec2};
use sim::command::{Command, orders};
use sim::company::{Anchor, SquadOrder};
use sim::driver::Driver;
use sim::fighter::{FighterId, Side, Stance};
use sim::pathing::{FlowField, StuckMeasure};
use sim::scenario::{Scenario, Spawn};
use sim::scenario_file::ScenarioFile;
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
        name: "terrain movement".to_owned(),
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

/// A grid of one kind, big enough that a walk stays on it.
fn ground(kind: TerrainKind) -> Terrain {
    Terrain::new(2.0, 20, 12, kind)
}

/// Steps a lone blue warrior east under a hand command, on `terrain`,
/// and returns how far east he got. The red stands far off so the
/// battle is not decided; only the blue command is given, which is
/// the possessed soldier's path through the step.
fn walked_east(terrain: Option<Terrain>, steps: u32) -> f32 {
    let mut w = world(
        vec![
            spawn(Side::Blue, TroopKind::Warrior, Vec2::ZERO),
            spawn(Side::Red, TroopKind::Warrior, vec2(18.0, 10.0)),
        ],
        terrain,
    );
    w.fighters[1].stands = true;
    let east = Command {
        mv: Vec2::X,
        face: Vec2::X,
        ..Command::default()
    };
    for _ in 0..steps {
        w.step(&orders([(FighterId(0), east)]), &mut Vec::new());
    }
    w.fighters[0].pos.x
}

#[test]
fn the_tile_underfoot_sets_the_pace() {
    // One second of walking east. Grass is the baseline pace; mud and
    // shallow water slow by their rows, road speeds by its row. The
    // shares are the tuning rows themselves, not a second table.
    let rows = Tuning::default().terrain;
    let grass = walked_east(Some(ground(TerrainKind::Grass)), 60);
    assert!(grass > 0.0, "grass walk went nowhere");
    for kind in [
        TerrainKind::Mud,
        TerrainKind::Shallow,
        TerrainKind::Forest,
        TerrainKind::Road,
        TerrainKind::Bridge,
    ] {
        let got = walked_east(Some(ground(kind)), 60);
        let want = grass * rows.row(kind).move_mult / rows.row(TerrainKind::Grass).move_mult;
        assert!(
            (got - want).abs() < 0.02,
            "{kind:?}: walked {got:.3} m in a second, its row says {want:.3}"
        );
    }
    assert!(walked_east(Some(ground(TerrainKind::Mud)), 60) < grass);
    assert!(walked_east(Some(ground(TerrainKind::Road)), 60) > grass);
}

#[test]
fn flat_ground_walks_exactly_as_it_always_did() {
    // No terrain at all and an all-grass grid are the same walk, to
    // the bit: the regression guard in miniature. (The golden file
    // is the guard at battle scale.)
    let flat = walked_east(None, 137);
    let grass = walked_east(Some(ground(TerrainKind::Grass)), 137);
    assert_eq!(flat, grass);
}

#[test]
fn a_possessed_soldier_and_an_ai_soldier_pay_the_same_mud() {
    // Invariant 3 at the tile: one blue is driven by hand east, the
    // other is an AI soldier ordered east by his squad anchor. Both
    // cross the same mud; neither gets a private pace. The AI's
    // correction pace is a share of walk speed, so compare each
    // against his own grass walk: the mud share must match.
    let ai_walked = |terrain: Option<Terrain>| {
        let mut w = world(
            vec![
                spawn(Side::Blue, TroopKind::Warrior, vec2(-10.0, 0.0)),
                spawn(Side::Red, TroopKind::Warrior, vec2(18.0, 10.0)),
            ],
            terrain,
        );
        w.fighters[1].stands = true;
        let squad = w.squad_of(FighterId(0)).expect("a squad");
        let anchor = Anchor {
            pos: vec2(10.0, 0.0),
            facing: Vec2::X,
            width: 0.0,
            shape: Default::default(),
        };
        assert!(w.issue_squad_order(squad, SquadOrder::MoveTo(anchor)));
        let mut driver = Driver::new(&w, 7);
        // Let the order land, then measure two seconds of the walk.
        for _ in 0..240 {
            driver.step(&mut w, Command::default(), &mut Vec::new());
        }
        let start = w.fighters[0].pos.x;
        for _ in 0..120 {
            driver.step(&mut w, Command::default(), &mut Vec::new());
        }
        w.fighters[0].pos.x - start
    };
    let hand_share = walked_east(Some(ground(TerrainKind::Mud)), 60) / walked_east(None, 60);
    let ai_share =
        ai_walked(Some(ground(TerrainKind::Mud))) / ai_walked(Some(ground(TerrainKind::Grass)));
    let mud = Tuning::default().terrain.mud.move_mult;
    assert!(
        (hand_share - mud).abs() < 0.03,
        "mud costs the hand {hand_share:.3} of pace, its row says {mud:.3}"
    );
    assert!(
        (hand_share - ai_share).abs() < 0.03,
        "mud costs the hand {hand_share:.3} of pace, the AI {ai_share:.3}"
    );
}

#[test]
fn blocking_ground_refuses_a_walk_and_lets_a_soldier_slide_along_it() {
    // A deep column at x in [0, 2): walking east into it stops at the
    // bank, walking north-east slides north along it. Nobody stands
    // in the deep tile at any step.
    let mut terrain = ground(TerrainKind::Grass);
    for y in 0..12 {
        assert!(terrain.set_tile(10, y, TerrainKind::Deep));
    }
    let rows = Tuning::default().terrain;
    let mut w = world(
        vec![
            spawn(Side::Blue, TroopKind::Warrior, vec2(-3.0, 0.0)),
            spawn(Side::Red, TroopKind::Warrior, vec2(18.0, 10.0)),
        ],
        Some(terrain.clone()),
    );
    w.fighters[1].stands = true;
    let north_east = Command {
        mv: vec2(1.0, 1.0),
        face: Vec2::X,
        ..Command::default()
    };
    for _ in 0..180 {
        w.step(&orders([(FighterId(0), north_east)]), &mut Vec::new());
        let pos = w.fighters[0].pos;
        assert!(
            terrain.passable(pos, &rows),
            "stood in blocking ground at {pos:?}"
        );
    }
    let pos = w.fighters[0].pos;
    assert!(pos.x < 0.0, "crossed into the deep column: {pos:?}");
    assert!(pos.y > 2.0, "did not slide along the bank: {pos:?}");
    // A knock east is refused the same way: nobody is shoved in.
    w.fighters[0].knock = vec2(1.0, 0.0);
    w.fighters[0].knock_left = 1;
    w.step(&orders([]), &mut Vec::new());
    assert!(
        terrain.passable(w.fighters[0].pos, &rows),
        "knocked into blocking ground at {:?}",
        w.fighters[0].pos
    );
}

/// A river two tiles wide down the middle, one bridge row north of
/// centre. Returns the terrain; the bridge is at y in [4, 6).
fn river_with_bridge() -> Terrain {
    let mut terrain = ground(TerrainKind::Grass);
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
fn the_flow_field_routes_around_blocking_ground_to_the_anchor() {
    let terrain = river_with_bridge();
    let rows = Tuning::default().terrain;
    let anchor = vec2(10.0, 0.0);
    let field = FlowField::build(&terrain, &rows, anchor);
    // From west of the river, due west of the anchor, the way on is
    // not east into deep water: the field bends north to the bridge.
    let start = vec2(-10.0, 0.0);
    let way = field.direction(&terrain, &rows, start, anchor);
    assert!(
        way.y > 0.2,
        "flow from {start:?} should bend toward the bridge, got {way:?}"
    );
    // Following the field tile by tile reaches the anchor's tile
    // without ever entering a blocking tile.
    let mut pos = start;
    for _ in 0..400 {
        if pos.distance(anchor) < 2.0 {
            break;
        }
        let step = field.direction(&terrain, &rows, pos, anchor);
        assert!(step.length() > 0.5, "field gave no way at {pos:?}");
        pos += step * 0.5;
        assert!(
            terrain.passable(pos, &rows),
            "field led into blocking ground at {pos:?}"
        );
    }
    assert!(
        pos.distance(anchor) < 2.0,
        "following the field ended at {pos:?}, anchor {anchor:?}"
    );
    // A sealed anchor has no route: the field says so instead of
    // inventing one through the wall.
    let mut sealed = ground(TerrainKind::Grass);
    for y in 0..12 {
        assert!(sealed.set_tile(10, y, TerrainKind::HighWall));
    }
    let field = FlowField::build(&sealed, &rows, anchor);
    assert!(!field.reachable(&sealed, start));
    assert!(field.reachable(&sealed, vec2(10.0, 0.0)));
}

#[test]
fn a_squad_crosses_the_bridge_and_redresses_none_in_deep_water() {
    let terrain = river_with_bridge();
    let mut spawns: Vec<Spawn> = (0..8)
        .map(|i| {
            spawn(
                Side::Blue,
                TroopKind::Warrior,
                vec2(-10.0, -4.2 + 1.2 * i as f32),
            )
        })
        .collect();
    // Due east of the anchor, so auto-face leaves the ordered line
    // alone and the slots under test are the slots ordered.
    spawns.push(spawn(Side::Red, TroopKind::Warrior, vec2(19.0, 0.0)));
    let mut w = world(spawns, Some(terrain.clone()));
    w.fighters[8].stands = true;
    let squad = w.squad_of(FighterId(0)).expect("a squad");
    let anchor = Anchor {
        pos: vec2(10.0, 0.0),
        facing: Vec2::X,
        width: 8.4,
        shape: Default::default(),
    };
    assert!(w.issue_squad_order(squad, SquadOrder::MoveTo(anchor)));
    let mut driver = Driver::new(&w, 7);
    let mut stuck = StuckMeasure::new();
    let mut crossed_bridge = false;
    // A minute and a half of battle: order latency, the detour north,
    // single file over the bridge, and re-dressing east of the river.
    for _ in 0..5400 {
        stuck.observe(&w);
        driver.step(&mut w, Command::default(), &mut Vec::new());
        for f in &w.fighters[..8] {
            assert_ne!(
                terrain.at(f.pos),
                TerrainKind::Deep,
                "{} stood in deep water at {:?}",
                f.id.0,
                f.pos
            );
            if terrain.at(f.pos) == TerrainKind::Bridge {
                crossed_bridge = true;
            }
        }
        let dressed = anchor
            .dressed_slots(8)
            .iter()
            .zip(&w.fighters[..8])
            .all(|(slot, f)| f.pos.distance(*slot) < 0.6);
        if dressed {
            break;
        }
    }
    assert!(crossed_bridge, "nobody ever stood on the bridge");
    for (i, slot) in anchor.dressed_slots(8).iter().enumerate() {
        let f = &w.fighters[i];
        assert!(f.stance != Stance::Down, "{i} fell crossing");
        assert!(
            f.pos.distance(*slot) < 0.6,
            "{i} ended at {:?}, its slot is {slot:?}",
            f.pos
        );
    }
    assert_eq!(
        stuck.stuck_count(),
        0,
        "the crossing left soldiers stuck: {:?}",
        stuck.stuck()
    );
}

#[test]
fn a_slot_in_blocking_ground_dresses_on_passable_ground() {
    // The anchor is dragged onto the river: slots that fall in deep
    // water dress on the nearest passable ground instead, so the
    // order is obeyable and nobody is asked to stand in the river.
    let terrain = river_with_bridge();
    let rows = Tuning::default().terrain;
    let mut w = world(
        vec![
            spawn(Side::Blue, TroopKind::Warrior, vec2(-10.0, 0.0)),
            spawn(Side::Blue, TroopKind::Warrior, vec2(-10.0, 1.2)),
            spawn(Side::Red, TroopKind::Warrior, vec2(18.0, -10.0)),
        ],
        Some(terrain.clone()),
    );
    w.fighters[2].stands = true;
    let squad = w.squad_of(FighterId(0)).expect("a squad");
    // Anchor in the deep column, facing east: both slots in the river.
    let anchor = Anchor {
        pos: vec2(0.0, 0.0),
        facing: Vec2::X,
        width: 1.2,
        shape: Default::default(),
    };
    assert!(w.issue_squad_order(squad, SquadOrder::MoveTo(anchor)));
    let mut driver = Driver::new(&w, 7);
    for _ in 0..3600 {
        driver.step(&mut w, Command::default(), &mut Vec::new());
        for f in &w.fighters[..2] {
            assert!(
                terrain.passable(f.pos, &rows),
                "in the river at {:?}",
                f.pos
            );
        }
    }
    // They got to the river and dressed by it, not left where they
    // started and not in the water.
    for f in &w.fighters[..2] {
        assert!(f.pos.x > -4.0, "never approached the anchor: {:?}", f.pos);
    }
}

#[test]
fn the_stuck_measure_counts_no_progress_under_orders() {
    // Sealed by a high wall with no gap: ordered east, the squad
    // reaches the wall and makes no progress. The measure counts
    // them stuck; a squad that arrives counts nobody.
    let mut sealed = ground(TerrainKind::Grass);
    for y in 0..12 {
        assert!(sealed.set_tile(10, y, TerrainKind::HighWall));
    }
    let run = |terrain: Terrain| {
        let mut w = world(
            vec![
                spawn(Side::Blue, TroopKind::Warrior, vec2(-6.0, 0.0)),
                spawn(Side::Blue, TroopKind::Warrior, vec2(-6.0, 1.2)),
                spawn(Side::Red, TroopKind::Warrior, vec2(18.0, -10.0)),
            ],
            Some(terrain),
        );
        w.fighters[2].stands = true;
        let squad = w.squad_of(FighterId(0)).expect("a squad");
        let anchor = Anchor {
            pos: vec2(10.0, 0.0),
            facing: Vec2::X,
            width: 1.2,
            shape: Default::default(),
        };
        assert!(w.issue_squad_order(squad, SquadOrder::MoveTo(anchor)));
        let mut driver = Driver::new(&w, 7);
        let mut stuck = StuckMeasure::new();
        for _ in 0..3600 {
            stuck.observe(&w);
            driver.step(&mut w, Command::default(), &mut Vec::new());
        }
        (stuck, w)
    };
    let (mut sealed_run, mut sealed_world) = run(sealed);
    assert_eq!(
        sealed_run.stuck_count(),
        2,
        "both soldiers are sealed out: {:?}",
        sealed_run.stuck()
    );
    // Death and rout clear a soldier's watcher; the battle's
    // stuck record must not lose them with it, or a batch count
    // only ever sees failures still standing at the end.
    sealed_world.fighters[0].stance = Stance::Down;
    sealed_world.fighters[1].routed = true;
    sealed_run.observe(&sealed_world);
    assert_eq!(
        sealed_run.stuck_count(),
        2,
        "stuck record lost with the watchers: {:?}",
        sealed_run.stuck()
    );
    let (open_run, _) = run(ground(TerrainKind::Grass));
    assert_eq!(open_run.stuck_count(), 0, "{:?}", open_run.stuck());
}

#[test]
fn an_advancing_shield_routes_over_the_bridge_to_the_archer() {
    // Mitchell's screenshot: a shield advancing on an archer across
    // the river slid up and down the bank instead of routing to the
    // bridge, because only the squad anchor had a flow field and the
    // chase steered straight at the enemy.
    let terrain = river_with_bridge();
    let mut w = world(
        vec![
            spawn(Side::Blue, TroopKind::Shield, vec2(-10.0, 0.0)),
            spawn(Side::Blue, TroopKind::Shield, vec2(-10.0, 1.2)),
            spawn(Side::Red, TroopKind::Archer, vec2(10.0, 0.0)),
        ],
        Some(terrain.clone()),
    );
    w.fighters[2].stands = true;
    let squad = w.squad_of(FighterId(0)).expect("a squad");
    assert!(w.issue_squad_order(squad, SquadOrder::Advance));
    let mut driver = Driver::new(&w, 7);
    let mut stuck = StuckMeasure::new();
    let mut crossed = false;
    for _ in 0..5400 {
        stuck.observe(&w);
        driver.step(&mut w, Command::default(), &mut Vec::new());
        if w.fighters[..2]
            .iter()
            .any(|f| terrain.at(f.pos) == TerrainKind::Bridge)
        {
            crossed = true;
        }
        if w.fighters[..2].iter().all(|f| f.pos.x > 4.0) {
            break;
        }
    }
    assert!(crossed, "no shield ever stood on the bridge");
    for f in &w.fighters[..2] {
        assert!(
            f.pos.x > 4.0,
            "shield never crossed to the archer: {:?}",
            f.pos
        );
    }
    assert_eq!(
        stuck.stuck_count(),
        0,
        "advancing shields counted stuck: {:?}",
        stuck.stuck()
    );
}

#[test]
fn troops_stay_on_the_field_and_only_a_rout_leaves() {
    let terrain = river_with_bridge();
    let (lo, hi) = terrain.bounds();
    let mut w = world(
        vec![
            spawn(Side::Blue, TroopKind::Warrior, vec2(hi.x - 3.0, 0.0)),
            spawn(Side::Red, TroopKind::Warrior, vec2(-18.0, -10.0)),
        ],
        Some(terrain),
    );
    w.fighters[1].stands = true;
    let east = Command {
        mv: Vec2::X,
        face: Vec2::X,
        ..Command::default()
    };
    for _ in 0..600 {
        w.step(&orders([(FighterId(0), east)]), &mut Vec::new());
        assert!(
            w.fighters[0].pos.x <= hi.x && w.fighters[0].pos.x >= lo.x,
            "left the field at {:?}",
            w.fighters[0].pos
        );
    }
    // A rout may leave: that is escape, and bounds never drag a
    // routed soldier back onto the field.
    w.fighters[0].routed = true;
    w.fighters[0].pos.x = hi.x + 5.0;
    w.step(&orders([]), &mut Vec::new());
    assert!(
        w.fighters[0].pos.x > hi.x,
        "routed soldier was dragged back: {:?}",
        w.fighters[0].pos
    );
}

#[test]
fn a_lunge_into_blocking_ground_is_refused_before_it_applies() {
    // A compliant warrior a step west of a deep column, his enemy
    // just east of it at lunge range: the step-in would land in
    // deep water, so it is refused and he swings from the bank.
    // The backstop in separation cannot catch this alone, because
    // the lunge moves `prev_pos` with it.
    let mut terrain = ground(TerrainKind::Grass);
    for y in 0..12 {
        assert!(terrain.set_tile(10, y, TerrainKind::Deep));
    }
    let rows = Tuning::default().terrain;
    let mut spawns: Vec<Spawn> = [-1.8, -0.6, 0.6, 1.8]
        .iter()
        .map(|y| spawn(Side::Blue, TroopKind::Warrior, vec2(-0.1, *y)))
        .collect();
    spawns.push(spawn(Side::Red, TroopKind::Warrior, vec2(2.1, 0.0)));
    let mut w = world(spawns, Some(terrain.clone()));
    w.fighters[4].stands = true;
    let attack = Command {
        face: Vec2::X,
        attack_pressed: true,
        ..Command::default()
    };
    w.step(&orders([(FighterId(1), attack)]), &mut Vec::new());
    let pos = w.fighters[1].pos;
    assert!(
        terrain.passable(pos, &rows) && pos.x < 0.0,
        "lunged into blocking ground at {pos:?}"
    );
}

#[test]
fn advancing_warriors_route_over_the_bridge() {
    // Advance is a movement goal, not only slot correction: a
    // warrior squad ordered to advance on an archer across the
    // river routes over the bridge instead of stopping at the
    // bank, on shared fields (builds track destinations and
    // anchor tiles crossed, not soldiers times steps).
    let terrain = river_with_bridge();
    let mut spawns: Vec<Spawn> = (0..8)
        .map(|i| {
            spawn(
                Side::Blue,
                TroopKind::Warrior,
                vec2(-10.0, -4.2 + 1.2 * i as f32),
            )
        })
        .collect();
    spawns.push(spawn(Side::Red, TroopKind::Archer, vec2(10.0, 0.0)));
    let mut w = world(spawns, Some(terrain.clone()));
    w.fighters[8].stands = true;
    let squad = w.squad_of(FighterId(0)).expect("a squad");
    assert!(w.issue_squad_order(squad, SquadOrder::Advance));
    let mut driver = Driver::new(&w, 7);
    let mut stuck = StuckMeasure::new();
    let mut crossed = false;
    for _ in 0..5400 {
        stuck.observe(&w);
        driver.step(&mut w, Command::default(), &mut Vec::new());
        if w.fighters[..8]
            .iter()
            .any(|f| terrain.at(f.pos) == TerrainKind::Bridge)
        {
            crossed = true;
        }
        if w.fighters[..8].iter().all(|f| f.pos.x > 4.0) {
            break;
        }
    }
    assert!(crossed, "no warrior ever stood on the bridge");
    for f in &w.fighters[..8] {
        assert!(f.pos.x > 4.0, "warrior never crossed: {:?}", f.pos);
    }
    assert_eq!(stuck.stuck_count(), 0, "stuck: {:?}", stuck.stuck());
    assert!(
        w.flow_field_builds() < 200,
        "field builds track soldiers, not destinations: {}",
        w.flow_field_builds()
    );
}

#[test]
fn terrain_mixed_500_blue_advance_reaches_the_bridge() {
    // The shipped 500 on a river-bridge field, blue under its
    // initial Advance orders: the companies route to the crossing
    // instead of piling along the west bank. Ends the step a blue
    // soldier stands on the bridge; half a minute at army scale is
    // already the expensive way to prove it.
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let file = ScenarioFile::find(std::path::Path::new(folder), "terrain-mixed-500")
        .expect("terrain-mixed-500 loads");
    let scenario = file.expand(1);
    let mut w = World::new(&scenario, Tuning::default(), 1);
    let terrain = w.terrain.clone().expect("terrain stands");
    let mut driver = Driver::new(&w, 1);
    let mut stuck = StuckMeasure::new();
    let mut blue_on_bridge = false;
    for _ in 0..1800 {
        stuck.observe(&w);
        driver.step(&mut w, Command::default(), &mut Vec::new());
        if w.fighters
            .iter()
            .any(|f| f.side == Side::Blue && terrain.at(f.pos) == TerrainKind::Bridge)
        {
            blue_on_bridge = true;
            break;
        }
    }
    assert!(
        blue_on_bridge,
        "no blue soldier stood on the bridge in half a minute; stuck {:?}",
        stuck.stuck()
    );
}
