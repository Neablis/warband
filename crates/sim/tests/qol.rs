//! M6 QoL part A: dead squads, pre-battle placement, reset cleanup,
//! and archer arrow scavenging, through the public sim API the view
//! part integrates against.

use glam::{Vec2, vec2};
use sim::ai::{Mind, decide};
use sim::command::orders;
use sim::company::{Anchor, SquadOrder, TargetPolicy};
use sim::fighter::{FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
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

fn scenario(spawns: Vec<Spawn>) -> Scenario {
    Scenario {
        name: "qol".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    }
}

/// Blue archers (0..3) and warriors (3..6), red warriors far east.
fn company() -> World {
    let mut spawns = Vec::new();
    for i in 0..3 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Archer,
            vec2(-10.0, (i as f32 - 1.0) * 2.0),
        ));
    }
    for i in 0..3 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Warrior,
            vec2(-6.0, (i as f32 - 1.0) * 2.0),
        ));
    }
    for i in 0..3 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Warrior,
            vec2(30.0, (i as f32 - 1.0) * 2.0),
        ));
    }
    World::new(&scenario(spawns), Tuning::default(), 1)
}

fn kill(world: &mut World, ids: &[u32]) {
    for id in ids {
        let f = &mut world.fighters[*id as usize];
        f.stance = Stance::Down;
        f.health = 0.0;
    }
}

fn step_n(world: &mut World, n: u32) {
    for _ in 0..n {
        world.step(&[], &mut Vec::new());
    }
}

#[test]
fn a_dead_squad_is_not_selectable_and_takes_no_orders() {
    let mut world = company();
    let archers = world.squad_of(FighterId(0)).expect("archers");
    let warriors = world.squad_of(FighterId(3)).expect("warriors");
    // An order queued while alive must not land after the squad wipes.
    assert!(world.issue_squad_order(warriors, SquadOrder::Advance));
    kill(&mut world, &[3, 4, 5]);

    assert!(world.squad_is_dead(warriors));
    assert!(!world.squad_is_dead(archers));
    assert_eq!(world.squad_standing(warriors), 0);
    assert_eq!(world.selectable_squads(Side::Blue), vec![archers]);
    assert_eq!(
        world.next_selectable_squad(Side::Blue, Some(warriors), false),
        Some(archers)
    );
    assert_eq!(
        world.next_selectable_squad(Side::Blue, Some(archers), false),
        Some(archers),
        "cycling wraps past the dead squad to the only living one"
    );
    assert_eq!(
        world.next_selectable_squad(Side::Blue, Some(archers), true),
        Some(archers)
    );

    assert!(!world.issue_squad_order(warriors, SquadOrder::Charge));
    assert!(!world.set_target_policy(warriors, TargetPolicy::Weakest));
    assert_eq!(world.policy_target(warriors, FighterId(3)), None);
    assert!(
        world
            .company_snapshot()
            .squads
            .iter()
            .all(|s| s.id != warriors),
        "the overlay snapshot carries no dead squad to select"
    );

    step_n(&mut world, 200);
    assert_eq!(
        world.executed_order(warriors),
        Some(SquadOrder::HoldRank),
        "the queued advance never landed"
    );
    assert_eq!(world.executed_order_changes(warriors), 0);
    assert!(
        world.adoption_events().iter().all(|e| e.squad != warriors),
        "no adoption is calculated for a dead squad"
    );
}

#[test]
fn a_dead_squad_stops_compliance_and_aura_calculation() {
    let mut world = company();
    // A veteran warrior beside the archers is an aura source.
    world.fighters[3].level = 9;
    world.fighters[3].pos = vec2(-9.0, 0.0);
    for f in &mut world.fighters[0..3] {
        f.order_compliance = 0.9;
        f.order_buff = true;
        f.squad_coherence = 0.9;
        f.shield_wall_locked = true;
    }
    kill(&mut world, &[0, 1, 2]);
    step_n(&mut world, 2);
    for f in &world.fighters[0..3] {
        assert_eq!(f.order_compliance, 0.0);
        assert!(!f.order_buff);
        assert_eq!(f.squad_coherence, 0.0);
        assert!(!f.shield_wall_locked);
        let field = world.aura_field(f.id);
        assert!(field.sources.is_empty(), "the down read no aura field");
        let state = world.order_compliance(f.id).expect("state");
        assert!(!state.buff_active);
        assert_eq!(state.compliance, 0.0);
    }
    assert!(
        world
            .order_compliances()
            .iter()
            .all(|s| !matches!(s.who, FighterId(0..=2))),
        "the compliance list skips the down"
    );
    assert!(
        world
            .company_snapshot()
            .affected
            .iter()
            .all(|f| !matches!(f.fighter, FighterId(0..=2))),
        "the overlay aura list skips the down"
    );
}

#[test]
fn placing_before_the_battle_teleports_and_dresses_instantly() {
    let mut world = company();
    let archers = world.squad_of(FighterId(0)).expect("archers");
    assert!(!world.battle_started());
    let anchor = Anchor {
        pos: vec2(-20.0, 5.0),
        facing: Vec2::Y,
        width: 4.0,
        shape: Default::default(),
    };
    assert!(world.place_squad_before_battle(archers, anchor));
    assert!(!world.battle_started(), "placement is not the battle");
    assert_eq!(world.squad(archers).expect("squad").anchor, anchor);
    assert_eq!(
        world.executed_order(archers),
        Some(SquadOrder::MoveTo(anchor))
    );
    assert_eq!(world.squad(archers).expect("squad").commitment_until, 0);
    assert!(world.adoption_events().is_empty(), "nothing was queued");
    // Dressed along the anchor now, facing as ordered, homes matching.
    let want = [vec2(-18.0, 5.0), vec2(-20.0, 5.0), vec2(-22.0, 5.0)];
    for (f, at) in world.fighters[0..3].iter().zip(want) {
        assert_eq!(f.pos, at);
        assert_eq!(f.prev_pos, at);
        assert_eq!(f.home, at);
        assert_eq!(f.facing, Vec2::Y);
    }

    world.start_battle();
    assert!(world.battle_started());
    let elsewhere = Anchor {
        pos: vec2(0.0, 0.0),
        ..anchor
    };
    assert!(
        !world.place_squad_before_battle(archers, elsewhere),
        "once started, placement is an order again, not a teleport"
    );
    assert_eq!(world.fighters[1].pos, vec2(-20.0, 5.0));

    // Stepping also starts the battle, with no explicit start call.
    let mut stepped = company();
    let squad = stepped.squad_of(FighterId(0)).expect("archers");
    step_n(&mut stepped, 1);
    assert!(stepped.battle_started());
    assert!(!stepped.place_squad_before_battle(squad, anchor));
}

#[test]
fn a_narrow_anchor_dresses_deep_and_a_wide_one_shallow() {
    // Twelve blue warriors: the drag preview wraps them into ranks
    // behind the facing when the line is too narrow to hold them
    // abreast, and the sim must dress them in those same ranks, not
    // squeeze all twelve onto the one line.
    let mut spawns = Vec::new();
    for i in 0..12 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Warrior,
            vec2(-10.0, (i as f32 - 5.5) * 2.0),
        ));
    }
    for i in 0..3 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Warrior,
            vec2(30.0, (i as f32 - 1.0) * 2.0),
        ));
    }
    let mut world = World::new(&scenario(spawns), Tuning::default(), 1);
    let squad = world.squad_of(FighterId(0)).expect("warriors");

    // Narrow: 2.4 m holds three abreast at slot spacing, so twelve
    // dress four ranks deep behind the eastward facing.
    let narrow = Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width: 2.4,
        shape: Default::default(),
    };
    assert!(world.place_squad_before_battle(squad, narrow));
    for (i, f) in world.fighters[0..12].iter().enumerate() {
        let (rank, file) = (i / 3, i % 3);
        let want = vec2(-1.2 * rank as f32, (file as f32 - 1.0) * 1.2);
        assert!(
            f.pos.distance(want) < 1e-5,
            "fighter {i} not in its preview rank: {:?}",
            f.pos
        );
        assert_eq!(f.home, f.pos, "fighter {i} home is not its rank slot");
    }

    // Wide: 13.2 m holds all twelve abreast, one shallow rank.
    let wide = Anchor {
        width: 13.2,
        shape: Default::default(),
        ..narrow
    };
    assert!(world.place_squad_before_battle(squad, wide));
    for (i, f) in world.fighters[0..12].iter().enumerate() {
        let want = vec2(0.0, -6.6 + 1.2 * i as f32);
        assert!(
            f.pos.distance(want) < 1e-5,
            "fighter {i} not abreast on the wide line: {:?}",
            f.pos
        );
        assert_eq!(f.home, f.pos);
    }
}

#[test]
fn reset_clears_squad_commands_and_compliance_between_fights() {
    let mut world = company();
    let archers = world.squad_of(FighterId(0)).expect("archers");
    assert!(world.issue_squad_order(archers, SquadOrder::Advance));
    assert!(world.issue_squad_order(archers, SquadOrder::HoldFire));
    assert!(world.set_target_policy(archers, TargetPolicy::Weakest));
    step_n(&mut world, 200);
    assert_eq!(world.executed_order(archers), Some(SquadOrder::Advance));
    assert!(world.hold_fire(archers));
    world.fighters[0].order_compliance = 0.9;
    world.fighters[0].order_buff = true;
    world.field_arrows.push(vec2(0.0, 0.0));

    world.clear_squad_commands();
    assert_eq!(world.executed_order(archers), Some(SquadOrder::HoldRank));
    assert!(!world.hold_fire(archers));
    assert!(!world.shield_wall(archers));
    assert_eq!(
        world.squad(archers).expect("squad").target_policy,
        TargetPolicy::Nearest
    );
    assert!(world.adoption_events().is_empty());
    assert_eq!(world.executed_order_changes(archers), 0);
    assert_eq!(world.fighters[0].order_compliance, 0.0);
    assert!(!world.fighters[0].order_buff);
    assert_eq!(world.fighters[0].squad_coherence, 0.0);

    // A full reset is a fresh fight: nobody down, nothing queued.
    kill(&mut world, &[0, 1, 2]);
    let fresh = scenario(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(-10.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(30.0, 0.0)),
    ]);
    world.reset(&fresh, Tuning::default(), 7);
    assert_eq!(world.tick, 0);
    assert!(!world.battle_started());
    assert!(world.fighters.iter().all(|f| f.stance != Stance::Down));
    assert!(world.field_arrows.is_empty());
    assert!(world.adoption_events().is_empty());
    let squad = world.squad_of(FighterId(0)).expect("squad");
    assert_eq!(world.executed_order(squad), Some(SquadOrder::HoldRank));
    // Compliance is the fresh spawn reading, not the last fight's.
    let fresh_world = World::new(&fresh, Tuning::default(), 7);
    assert_eq!(
        world.fighters[0].order_compliance,
        fresh_world.fighters[0].order_compliance
    );
    assert!(!world.fighters[0].order_buff);
}

/// One blue archer at the origin, one red warrior `enemy_at` east.
fn archer_world(arrows: u16, enemy_at: f32) -> World {
    let mut world = World::new(
        &scenario(vec![
            spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
            spawn(Side::Red, TroopKind::Warrior, vec2(enemy_at, 0.0)),
        ]),
        Tuning::default(),
        1,
    );
    world.fighters[0].arrows_left = arrows;
    // Isolate scavenging from the quiet out-of-combat replenish.
    world.tuning.arrow_replenish_steps = 0;
    world
}

fn decide_archer(world: &World, mind: &mut Mind) -> sim::command::Command {
    let mut places = vec![0u8; world.fighters.len()];
    decide(world, FighterId(0), mind, &mut places)
}

#[test]
fn a_low_archer_scavenges_a_ground_arrow_then_resumes_her_order() {
    let mut world = archer_world(2, 45.0);
    world.field_arrows.push(vec2(-3.0, 0.0));
    let mut mind = Mind::new(1, FighterId(0));
    let command = decide_archer(&world, &mut mind);
    assert!(
        command.mv.x < -0.5,
        "low and safe, she walks to the ground arrow: {:?}",
        command.mv
    );
    assert!(!command.shoot_pressed);

    // Walk it out through the real step: pickup, then back to her slot.
    let mut resumed = false;
    for _ in 0..600 {
        let command = decide_archer(&world, &mut mind);
        if world.fighters[0].arrows_left > 2 && command.mv.x > 0.1 {
            resumed = true;
            break;
        }
        world.step(&orders([(FighterId(0), command)]), &mut Vec::new());
    }
    assert_eq!(world.fighters[0].arrows_left, 3, "the arrow was picked up");
    assert!(world.field_arrows.is_empty());
    assert!(resumed, "with no source left she dresses back to her slot");
}

#[test]
fn an_empty_archer_loots_a_fallen_quiver_when_safe() {
    let mut world = World::new(
        &scenario(vec![
            spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
            spawn(Side::Blue, TroopKind::Archer, vec2(-4.0, 0.0)),
            spawn(Side::Red, TroopKind::Warrior, vec2(45.0, 0.0)),
        ]),
        Tuning::default(),
        1,
    );
    world.tuning.arrow_replenish_steps = 0;
    world.fighters[0].arrows_left = 0;
    world.fighters[1].arrows_left = 7;
    kill(&mut world, &[1]);
    let mut mind = Mind::new(1, FighterId(0));
    let command = decide_archer(&world, &mut mind);
    assert!(
        command.mv.x < -0.5,
        "to the fallen quiver: {:?}",
        command.mv
    );
    for _ in 0..600 {
        if world.fighters[0].arrows_left > 0 {
            break;
        }
        let command = decide_archer(&world, &mut mind);
        world.step(&orders([(FighterId(0), command)]), &mut Vec::new());
    }
    assert_eq!(world.fighters[0].arrows_left, 7);
}

#[test]
fn scavenging_is_gated_by_stock_safety_distance_and_tuning() {
    // Stocked: no detour for one more arrow.
    let mut world = archer_world(10, 45.0);
    world.field_arrows.push(vec2(-3.0, 0.0));
    let mut mind = Mind::new(1, FighterId(0));
    assert!(decide_archer(&world, &mut mind).mv.x >= -0.1);

    // Low but the source is past the tweakable reach.
    let mut world = archer_world(1, 45.0);
    world.field_arrows.push(vec2(-30.0, 0.0));
    let mut mind = Mind::new(1, FighterId(0));
    assert!(decide_archer(&world, &mut mind).mv.x >= -0.1);

    // Low, source near, but an enemy is close: fight, do not scavenge
    // toward the arrow lying toward him.
    let mut world = archer_world(1, 8.0);
    world.field_arrows.push(vec2(3.0, 0.0));
    let mut mind = Mind::new(1, FighterId(0));
    let command = decide_archer(&world, &mut mind);
    assert!(
        command.mv.x < 0.5,
        "no walk toward the arrow under threat: {:?}",
        command.mv
    );

    // The thresholds are tuning data with slider fields.
    let mut world = archer_world(2, 45.0);
    world.field_arrows.push(vec2(-3.0, 0.0));
    world.tuning.archery.scavenge_below_arrows = 1;
    let mut mind = Mind::new(1, FighterId(0));
    assert!(
        decide_archer(&world, &mut mind).mv.x >= -0.1,
        "above the tuned low threshold she stays on her order"
    );
    let names: Vec<&str> = Tuning::fields().iter().map(|f| f.name).collect();
    for name in [
        "archery.scavenge_below_arrows",
        "archery.scavenge_max_distance_metres",
        "archery.scavenge_safe_enemy_metres",
        "archery.scavenge_source_safe_enemy_metres",
    ] {
        assert!(names.contains(&name), "slider field {name}");
    }
}

#[test]
fn an_empty_commanded_archer_fetches_arrows_behind_her_under_threat() {
    // Mitchell, 2026-12-31: commanded archers never picked arrows
    // up — the safety gate blocked every fetch once the enemy was
    // in bow range. Empty, she fetches a source behind her even
    // with the enemy close; she still never walks toward him.
    let mut world = archer_world(0, 10.0);
    world.field_arrows.push(vec2(-3.0, 0.0));
    let mut mind = Mind::new(1, FighterId(0));
    let command = decide_archer(&world, &mut mind);
    assert!(
        command.mv.x < -0.5,
        "empty, she fetches behind her: {:?}",
        command.mv
    );

    let mut world = archer_world(0, 10.0);
    world.field_arrows.push(vec2(3.0, 0.0));
    let mut mind = Mind::new(1, FighterId(0));
    let command = decide_archer(&world, &mut mind);
    assert!(
        command.mv.x < 0.5,
        "never toward the enemy for arrows: {:?}",
        command.mv
    );
}
