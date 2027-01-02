//! PR64 fix part B (Mitchell's playtest): archers focused one far
//! point and kept firing at empty ground after the battle was
//! decided, with no spread of fire; and nerve-broken troops could be
//! rallied by forcing orders on them. These tests pin the sim rules:
//! a bow's target must be a living, unrouted enemy she can actually
//! shoot (range and lane), fire spreads across targets up to a
//! tuning cap of shooters per target, nobody looses once the battle
//! is decided, and routed troops ignore squad orders until the
//! rally conditions (time, clear ground, nerve) are met.

use glam::{Vec2, vec2};
use sim::ai::{Mind, decide};
use sim::combat::Event;
use sim::command::{Command, orders};
use sim::company::{Anchor, SquadOrder, TargetPolicy, Verb};
use sim::driver::Driver;
use sim::fighter::{FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, kind: TroopKind, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.5,
        pos,
        stands: false,
        troop: kind,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

fn world_of(spawns: Vec<Spawn>) -> World {
    let scenario = Scenario {
        name: "archer-nerve".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: true,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 7)
}

fn decide_one(world: &World, who: u32, mind: &mut Mind) -> Command {
    let mut places = vec![0u8; world.fighters.len()];
    decide(world, FighterId(who), mind, &mut places)
}

/// Six blue archers in a knot, six red warriors standing in a line
/// 15 m east: every archer's nearest enemy is the same central man.
fn knot_and_line() -> World {
    let mut spawns = Vec::new();
    for i in 0..6 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Archer,
            vec2(-15.0, (i as f32 - 2.5) * 0.8),
        ));
    }
    for i in 0..6 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Warrior,
            vec2(0.0, (i as f32 - 2.5) * 4.0),
        ));
    }
    let mut world = world_of(spawns);
    for f in world.fighters.iter_mut().skip(6) {
        f.stands = true;
    }
    world
}

#[test]
fn archers_spread_fire_instead_of_all_claiming_one_far_point() {
    let mut world = knot_and_line();
    let mut driver = Driver::new(&world, 7);
    let mut events = Vec::new();
    // One volley: draw and loose. Longer outlives the fight now
    // that a close arrow kills a warrior (arrow armor 4): the
    // first volley decides it, the rest rout, and the claims are
    // pruned with nobody left to claim.
    for _ in 0..90 {
        driver.step(&mut world, Command::default(), &mut events);
    }
    let squad = world.squad_of(FighterId(0)).expect("archer squad");
    let claims = world.claimed_targets(squad);
    assert!(!claims.is_empty(), "archers claimed targets");
    let mut per_target: Vec<(FighterId, usize)> = Vec::new();
    for (_, target) in &claims {
        match per_target.iter_mut().find(|(id, _)| id == target) {
            Some((_, count)) => *count += 1,
            None => per_target.push((*target, 1)),
        }
    }
    let cap = usize::from(world.tuning.archery.max_shooters_per_target);
    assert!(cap > 0, "the spread cap is tuning data");
    for (target, count) in &per_target {
        assert!(
            *count <= cap,
            "{count} archers claim {target:?}, over the cap of {cap}: {claims:?}"
        );
    }
    assert!(
        per_target.len() >= 3,
        "six archers spread over only {} targets: {claims:?}",
        per_target.len()
    );
    // The cap is data: raising it lets more bows share a target.
    let names: Vec<&str> = Tuning::fields().iter().map(|f| f.name).collect();
    assert!(names.contains(&"archery.max_shooters_per_target"));
}

#[test]
fn a_far_focus_target_is_not_shot_while_a_near_enemy_stands() {
    // Focus names red 2, 45 m east, past the bow's arc range; red 1
    // stands 15 m east, well inside it.
    let mut world = world_of(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(45.0, 0.0)),
    ]);
    let squad = world.squad_of(FighterId(0)).expect("squad");
    assert!(world.set_target_policy(squad, TargetPolicy::Focus(FighterId(2))));
    assert_eq!(
        world.policy_target(squad, FighterId(0)),
        Some(FighterId(1)),
        "an out-of-range focus does not hold the bow off a shootable enemy"
    );
    let mut mind = Mind::new(7, FighterId(0));
    let command = decide_one(&world, 0, &mut mind);
    assert!(command.shoot_pressed, "she shoots the near enemy");
    assert_eq!(mind.target, Some(FighterId(1)));

    // With nobody in range the focus stands as the facing target:
    // she holds her slot and looses nothing at empty ground.
    world.fighters[1].pos = vec2(60.0, 0.0);
    assert_eq!(world.policy_target(squad, FighterId(0)), Some(FighterId(2)));
    let mut mind = Mind::new(7, FighterId(0));
    let command = decide_one(&world, 0, &mut mind);
    assert!(!command.shoot_pressed && !command.shoot_held);
}

#[test]
fn a_weakest_policy_does_not_pick_a_far_man_over_a_shootable_one() {
    let mut world = world_of(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(45.0, 0.0)),
    ]);
    world.fighters[2].health = 1.0;
    let squad = world.squad_of(FighterId(0)).expect("squad");
    assert!(world.set_target_policy(squad, TargetPolicy::Weakest));
    assert_eq!(world.policy_target(squad, FighterId(0)), Some(FighterId(1)));
}

#[test]
fn a_lane_blocked_by_a_friend_retargets_to_a_clear_lane() {
    // Blue warrior 1 stands in archer 0's lane to red 2; red 3 has a
    // clear lane. The arc is on cooldown, so red 2 cannot be shot
    // safely at all: the bow takes red 3 instead of standing idle
    // (or loosing through her friend).
    let mut world = world_of(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
        spawn(Side::Blue, TroopKind::Warrior, vec2(7.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 8.0)),
    ]);
    world.fighters[0].arc_left = 300;
    let mut mind = Mind::new(7, FighterId(0));
    let command = decide_one(&world, 0, &mut mind);
    assert_eq!(mind.target, Some(FighterId(3)), "clear lane wins");
    assert!(command.shoot_pressed);
    assert_eq!(
        command.verb,
        Some(Verb::PersonalShot {
            target: Some(FighterId(3)),
            arcing: false
        })
    );
}

/// An archer with two enemies to shoot, a friend off to one side, and her mind
/// made up, `extra` steps into the thinking rhythm. Her arc is on cooldown.
fn aiming(extra: u32) -> (World, Mind) {
    let mut world = world_of(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
        spawn(Side::Blue, TroopKind::Warrior, vec2(-5.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 8.0)),
    ]);
    world.fighters[0].arc_left = 300;
    let mut mind = Mind::new(7, FighterId(0));
    for _ in 0..12 + extra {
        decide_one(&world, 0, &mut mind);
        world.tick += 1;
    }
    (world, mind)
}

/// Stands the friend halfway to `who`.
fn block(world: &mut World, who: FighterId) {
    world.fighters[1].pos = world.fighters[who.0 as usize].pos * 0.5;
}

#[test]
fn a_shot_just_blocked_is_moved_to_another_man_on_that_step() {
    // Whichever step of the rhythm it falls on: a wait lets the draw down.
    for extra in 0..6 {
        let (mut world, mut mind) = aiming(extra);
        let target = mind.target.expect("someone to shoot");
        block(&mut world, target);
        decide_one(&world, 0, &mut mind);
        assert_ne!(mind.target, Some(target), "{extra} steps in");
    }
}

#[test]
fn a_bow_with_no_shot_looks_again_ten_times_a_second() {
    let mut waits = Vec::new();
    for extra in 0..6 {
        let (mut world, mut mind) = aiming(extra);
        let target = mind.target.expect("someone to shoot");
        let other = FighterId(5 - target.0);
        // Nobody to shoot, and she has looked and seen as much.
        block(&mut world, target);
        let away = world.fighters[other.0 as usize].pos;
        world.fighters[other.0 as usize].pos = vec2(900.0, 0.0);
        for _ in 0..6 {
            decide_one(&world, 0, &mut mind);
            world.tick += 1;
        }
        assert_eq!(mind.target, Some(target), "nobody better");
        world.fighters[other.0 as usize].pos = away;
        let waited = (0..6).find(|_| {
            decide_one(&world, 0, &mut mind);
            world.tick += 1;
            mind.target == Some(other)
        });
        waits.push(waited.expect("found within a tenth of a second"));
    }
    waits.sort_unstable();
    assert_eq!(waits, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn nobody_looses_once_the_battle_is_decided() {
    // Rout victory for blue, red still standing in bow range: the
    // sandbox keeps stepping after `is_over`, and the archers must
    // not keep firing into the beaten side.
    let mut world = knot_and_line();
    world.rout_winner = Some(Side::Blue);
    assert!(world.is_over());
    let arrows: Vec<u16> = world.fighters.iter().map(|f| f.arrows_left).collect();
    let mut driver = Driver::new(&world, 7);
    let mut events = Vec::new();
    for _ in 0..300 {
        driver.step(&mut world, Command::default(), &mut events);
    }
    assert!(
        !events.iter().any(|e| matches!(e, Event::Shot { .. })),
        "shots after the rout victory: {events:?}"
    );
    assert!(world.projectiles.is_empty());
    for (f, before) in world.fighters.iter().zip(arrows) {
        assert_eq!(f.arrows_left, before, "fighter {:?} spent an arrow", f.id);
    }
}

#[test]
fn a_draw_is_let_down_not_loosed_when_its_target_falls() {
    // Archer 0 is mid-draw on red 1; red 1 falls and the only other
    // enemy is out of range. The stale aim must not loose at the
    // empty ground where he stood.
    let mut world = world_of(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(60.0, 0.0)),
    ]);
    world.fighters[0].stance = Stance::Drawing {
        left: 10,
        arcing: false,
        aim: vec2(15.0, 0.0),
        drawn: 65,
        held: 0,
    };
    let arrows = world.fighters[0].arrows_left;
    world.fighters[1].stance = Stance::Down;
    world.fighters[1].health = 0.0;
    let mut mind = Mind::new(7, FighterId(0));
    mind.target = Some(FighterId(1));
    let command = decide_one(&world, 0, &mut mind);
    let mut events = Vec::new();
    world.step(&orders([(FighterId(0), command)]), &mut events);
    assert!(world.projectiles.is_empty(), "loosed at a corpse's ground");
    assert_eq!(world.fighters[0].arrows_left, arrows);
    assert!(
        !matches!(world.fighters[0].stance, Stance::Drawing { .. }),
        "the draw is let down"
    );
}

#[test]
fn routed_enemies_are_not_shot_without_a_charge() {
    // Every red is routed and fleeing in bow range, no charge ordered:
    // fleeing ends the shooting, it does not start a turkey shoot.
    let mut world = world_of(vec![
        spawn(Side::Blue, TroopKind::Archer, vec2(0.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(15.0, 0.0)),
        spawn(Side::Red, TroopKind::Warrior, vec2(18.0, 3.0)),
    ]);
    for f in world.fighters.iter_mut().skip(1) {
        f.routed = true;
    }
    let squad = world.squad_of(FighterId(0)).expect("squad");
    assert_eq!(world.policy_target(squad, FighterId(0)), None);
    let mut mind = Mind::new(7, FighterId(0));
    let command = decide_one(&world, 0, &mut mind);
    assert!(!command.shoot_pressed && !command.shoot_held);
    assert_eq!(mind.target, None);
}

/// Blue squad of four warriors, reds far east. Fighter 0 is routed.
fn routed_world() -> World {
    let mut spawns = Vec::new();
    for i in 0..4 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Warrior,
            vec2(0.0, i as f32 * 2.0),
        ));
    }
    for i in 0..4 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Warrior,
            // Close enough that he has not simply fled the field
            // (the escape rule), far enough to run.
            vec2(12.0, i as f32 * 2.0),
        ));
    }
    let mut world = world_of(spawns);
    world.fighters[0].routed = true;
    world.fighters[0].home = vec2(-20.0, 0.0);
    world
}

#[test]
fn a_routed_troop_ignores_squad_orders_until_rallied() {
    let mut world = routed_world();
    let squad = world.squad_of(FighterId(0)).expect("squad");

    // No enemy in reach and a MoveTo order east: he still runs for
    // his own home ground, not the ordered anchor, and the order
    // does not move his home (his rally point) east with the squad.
    let anchor = Anchor {
        pos: vec2(25.0, 0.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    assert!(world.issue_squad_order(squad, SquadOrder::MoveTo(anchor)));
    for _ in 0..400 {
        world.step(&[], &mut Vec::new());
        if world.executed_order(squad) == Some(SquadOrder::MoveTo(anchor)) {
            break;
        }
    }
    assert_eq!(
        world.executed_order(squad),
        Some(SquadOrder::MoveTo(anchor))
    );
    assert_eq!(
        world.fighters[0].home,
        vec2(-20.0, 0.0),
        "an order must not relocate a routed troop's rally point"
    );
    assert_ne!(
        world.fighters[1].home,
        vec2(0.0, 2.0),
        "the unrouted squadmates dress on the anchor as ordered"
    );

    // His AI command is the rout, whatever the squad is executing:
    // west toward home, no attack, no verb.
    let mut mind = Mind::new(7, FighterId(0));
    let command = decide_one(&world, 0, &mut mind);
    assert!(command.mv.x < -0.5, "runs home: {:?}", command.mv);
    assert!(!command.attack_pressed && command.verb.is_none());

    // Orders-reward does not read him as following orders, and he
    // takes no target policy and claims no target while broken.
    world.step(&[], &mut Vec::new());
    let state = world.order_compliance(FighterId(0)).expect("state");
    assert_eq!(state.compliance, 0.0);
    assert!(!state.buff_active);
    assert_eq!(world.policy_target(squad, FighterId(0)), None);
    assert!(!world.adopt_fact(FighterId(0), FighterId(4)));
}

#[test]
fn rally_needs_time_clear_ground_and_nerve() {
    // 8v8 so nerve runs as a company fight; fighter 0 routed with
    // full nerve from the first step.
    let mut spawns = Vec::new();
    for i in 0..8 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Warrior,
            vec2(-20.0, i as f32 * 2.0 - 7.0),
        ));
    }
    for i in 0..8 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Warrior,
            vec2(20.0, i as f32 * 2.0 - 7.0),
        ));
    }
    let mut world = world_of(spawns);
    assert!(world.line_fight);
    let nerve = world.tuning.nerve;
    assert!(
        nerve.rally_min_routed_steps > 0,
        "rally time is tuning data"
    );
    assert!(
        nerve.rally_enemy_clear_metres > 0.0,
        "rally distance is data"
    );
    let names: Vec<&str> = Tuning::fields().iter().map(|f| f.name).collect();
    for name in [
        "nerve.rally_min_routed_steps",
        "nerve.rally_enemy_clear_metres",
        "nerve.rally_aura_clear_share",
    ] {
        assert!(names.contains(&name), "slider field {name}");
    }

    let rout = |world: &mut World, routed_steps: u32, enemy_at: f32| {
        world.fighters[0].routed = true;
        world.fighters[0].escaped = false;
        world.fighters[0].stance = Stance::Ready;
        world.fighters[0].pos = vec2(-20.0, 0.0);
        // Home is still west of him: reaching it with the enemy
        // well away is fleeing the field (the escape rule), a
        // different end from rallying on the way there.
        world.fighters[0].home = vec2(-35.0, 0.0);
        world.fighters[0].nerve = world.fighters[0].stats.nerve;
        world.fighters[0].routed_steps = routed_steps;
        // One red at the stated distance; the rest far east.
        world.fighters[8].pos = vec2(-20.0 + enemy_at, 0.0);
        world.tick = 6;
        world.step(&[], &mut Vec::new());
    };

    // Full nerve and clear ground, but the rout has only just broken:
    // no instant rally, however the orders read.
    rout(&mut world, 0, 30.0);
    assert!(world.fighters[0].routed, "rallied the step he broke");

    // Long enough routed and full nerve, but an enemy stands inside
    // the clear distance: he keeps running.
    rout(
        &mut world,
        nerve.rally_min_routed_steps + 60,
        nerve.rally_enemy_clear_metres - 3.0,
    );
    assert!(world.fighters[0].routed, "rallied under the enemy's nose");

    // Time served, ground clear, nerve recovered: he rallies.
    rout(
        &mut world,
        nerve.rally_min_routed_steps + 60,
        nerve.rally_enemy_clear_metres + 4.0,
    );
    assert!(
        !world.fighters[0].routed,
        "never rallies when conditions met"
    );
}

#[test]
fn when_the_battle_is_decided_the_losers_break_and_run() {
    let mut spawns = Vec::new();
    for i in 0..4 {
        spawns.push(spawn(Side::Blue, TroopKind::Shield, vec2(0.0, i as f32)));
        spawns.push(spawn(Side::Red, TroopKind::Warrior, vec2(6.0, i as f32)));
    }
    let mut world = world_of(spawns);
    world.objective_winner = Some(Side::Blue);
    let start: Vec<Vec2> = world.fighters.iter().map(|f| f.pos).collect();
    let mut driver = Driver::new(&world, 7);
    let mut events = Vec::new();
    for _ in 0..360 {
        driver.step(&mut world, Command::default(), &mut events);
    }
    for f in &world.fighters {
        if f.side == Side::Red && f.stance != Stance::Down {
            assert!(f.routed || f.escaped, "loser {f:?} did not break");
        }
        if f.side == Side::Blue {
            assert!(!f.routed, "victor routed");
        }
    }
    let fled: f32 = world
        .fighters
        .iter()
        .filter(|f| f.side == Side::Red)
        .map(|f| f.pos.distance(start[f.id.0 as usize]))
        .sum();
    let escaped = world
        .fighters
        .iter()
        .filter(|f| f.side == Side::Red && f.escaped)
        .count();
    assert!(
        fled > 3.0 || escaped > 0,
        "losers barely moved: {fled}, escaped {escaped}"
    );
}
