//! Movement and bodies, through the same `Command`s players and AI send.

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use glam::{Vec2, vec2};
use sim::bodies::Grid;
use sim::command::{Command, orders};
use sim::dice::Dice;
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, level: u8, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level,
        ai_skill: 0.5,
        pos,
        stands: false,
        troop: Default::default(),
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
        name: "test".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 1)
}

/// Two level 1 fighters facing each other on the x axis.
fn duel_at(distance: f32) -> World {
    world_of(vec![
        spawn(Side::Blue, 1, vec2(0.0, 0.0)),
        spawn(Side::Red, 1, vec2(distance, 0.0)),
    ])
}

fn only(id: u32, command: Command) -> Vec<Command> {
    orders([(FighterId(id), command)])
}

fn none() -> Vec<Command> {
    Vec::new()
}

fn walk(mv: Vec2) -> Command {
    Command {
        mv,
        ..Command::default()
    }
}

/// How far fighter 0 gets in a second.
fn metres_in_a_second(w: &mut World, command: Command) -> f32 {
    let start = w.fighters[0].pos;
    for _ in 0..60 {
        w.step(&only(0, command), &mut Vec::new());
    }
    w.fighters[0].pos.distance(start)
}

#[test]
fn walks_at_tuned_speed() {
    // The default troop is the warrior: pace 4.0 since 2026-12-31
    // (was 3.0, trailing shields at archer speed).
    let mut w = duel_at(10.0);
    let moved = metres_in_a_second(&mut w, walk(vec2(0.0, 1.0)));
    assert!((moved - 4.0).abs() < 0.05, "moved {moved}");
}

#[test]
fn diagonal_is_not_faster() {
    let mut w = duel_at(10.0);
    let moved = metres_in_a_second(&mut w, walk(vec2(1.0, 1.0)));
    assert!((moved - 4.0).abs() < 0.05, "moved {moved}");
}

#[test]
fn a_move_that_is_not_a_number_is_ignored() {
    let mut w = duel_at(10.0);
    let moved = metres_in_a_second(&mut w, walk(vec2(f32::NAN, 1.0)));
    assert_eq!(moved, 0.0);
    assert!(w.fighters[0].pos.is_finite());
}

#[test]
fn stance_decides_speed() {
    let forward = vec2(0.0, 1.0);
    let dodge = vec2(1.0, 0.0);
    let kind = AttackKind::Quick;
    let stances = [
        Stance::Ready,
        Stance::Guarding,
        Stance::WindUp { kind, elapsed: 0 },
        Stance::Active { kind, left: 200 },
        Stance::Recovery { left: 200 },
        Stance::Staggered { left: 200 },
        Stance::Dodging {
            dir: dodge,
            left: 200,
        },
        Stance::Broken { left: 200 },
        Stance::Down,
    ];
    for stance in stances {
        // Metres a second. Warrior pace 4.0; guard pace is the
        // tuning's 1.5 scaled by that pace over the 3.0 baseline.
        let velocity = match stance {
            Stance::Ready => forward * 4.0,
            Stance::Guarding | Stance::WindUp { .. } => forward * 2.0,
            Stance::Dodging { .. } => dodge * 7.0,
            Stance::Active { .. }
            | Stance::Recovery { .. }
            | Stance::Staggered { .. }
            | Stance::Drawing { .. }
            | Stance::Broken { .. }
            | Stance::Down => Vec2::ZERO,
        };
        let mut w = duel_at(10.0);
        w.fighters[0].stance = stance;
        let command = Command {
            guard: stance == Stance::Guarding,
            ..walk(forward)
        };
        w.step(&only(0, command), &mut Vec::new());
        let moved = w.fighters[0].pos;
        assert!(
            moved.distance(velocity / 60.0) < 1e-5,
            "{stance:?} moved {moved}"
        );
    }
}

#[test]
fn stance_decides_turning() {
    let kind = AttackKind::Quick;
    let stances = [
        Stance::Ready,
        Stance::Guarding,
        Stance::WindUp { kind, elapsed: 0 },
        Stance::Active { kind, left: 200 },
        Stance::Recovery { left: 200 },
        Stance::Staggered { left: 200 },
        Stance::Dodging {
            dir: vec2(1.0, 0.0),
            left: 200,
        },
        Stance::Broken { left: 200 },
        Stance::Down,
    ];
    for stance in stances {
        let turns = match stance {
            Stance::Ready
            | Stance::Guarding
            | Stance::WindUp { .. }
            | Stance::Recovery { .. }
            | Stance::Drawing { .. }
            | Stance::Dodging { .. } => true,
            Stance::Active { .. }
            | Stance::Staggered { .. }
            | Stance::Broken { .. }
            | Stance::Down => false,
        };
        let mut w = duel_at(10.0);
        w.fighters[0].stance = stance;
        let before = w.fighters[0].facing;
        let command = Command {
            face: vec2(0.0, 1.0),
            guard: stance == Stance::Guarding,
            ..Command::default()
        };
        w.step(&only(0, command), &mut Vec::new());
        assert_eq!(w.fighters[0].facing != before, turns, "{stance:?}");
    }
}

#[test]
fn a_step_counts_itself_and_remembers_where_everyone_was() {
    let mut w = duel_at(10.0);
    w.step(&only(0, walk(vec2(0.0, 1.0))), &mut Vec::new());
    let before = w.fighters[0].pos;
    w.step(&only(0, walk(vec2(0.0, 1.0))), &mut Vec::new());
    assert_eq!(w.tick, 2);
    assert_eq!(w.fighters[0].prev_pos, before);
    assert_ne!(w.fighters[0].pos, before);
}

#[test]
fn the_fallen_do_not_turn() {
    let mut w = duel_at(10.0);
    w.fighters[0].stance = Stance::Down;
    let before = w.fighters[0].facing;
    let up = Command {
        face: vec2(0.0, 1.0),
        ..Command::default()
    };
    w.step(&only(0, up), &mut Vec::new());
    assert_eq!(w.fighters[0].facing, before);
}

#[test]
fn half_a_turn_takes_a_quarter_second() {
    let mut w = duel_at(10.0);
    let back = Command {
        face: vec2(-1.0, 0.0),
        ..Command::default()
    };
    for _ in 0..14 {
        w.step(&only(0, back), &mut Vec::new());
    }
    assert!(w.fighters[0].facing.distance(vec2(-1.0, 0.0)) > 0.1);
    w.step(&only(0, back), &mut Vec::new());
    w.step(&only(0, back), &mut Vec::new());
    assert!(w.fighters[0].facing.distance(vec2(-1.0, 0.0)) < 1e-4);
}

#[test]
fn an_exact_half_turn_always_goes_the_same_way() {
    let turned = |y: f32| {
        let mut w = duel_at(10.0);
        let command = Command {
            face: vec2(1.0, y),
            ..Command::default()
        };
        // Fighter 1 faces -x, where the two zeroes would turn opposite ways.
        w.step(&only(1, command), &mut Vec::new());
        w.fighters[1].facing
    };
    assert!(turned(0.0).distance(turned(-0.0)) < 1e-6);
}

#[test]
fn no_face_keeps_the_facing() {
    let mut w = duel_at(10.0);
    let before = w.fighters[0].facing;
    w.step(&only(0, Command::default()), &mut Vec::new());
    assert_eq!(w.fighters[0].facing, before);
}

#[test]
fn facing_is_locked_during_a_swing() {
    let mut w = duel_at(10.0);
    w.fighters[0].stance = Stance::Active {
        kind: AttackKind::Quick,
        left: 200,
    };
    let before = w.fighters[0].facing;
    let up = Command {
        face: vec2(0.0, 1.0),
        ..Command::default()
    };
    w.step(&only(0, up), &mut Vec::new());
    assert_eq!(w.fighters[0].facing, before);
}

#[test]
fn bodies_do_not_overlap() {
    let mut w = duel_at(0.5);
    for _ in 0..30 {
        w.step(&none(), &mut Vec::new());
    }
    assert!(w.fighters[0].pos.distance(w.fighters[1].pos) >= 0.69);
}

#[test]
fn overlapping_bodies_are_pushed_equally() {
    let mut w = duel_at(0.5);
    w.step(&none(), &mut Vec::new());
    let middle = (w.fighters[0].pos + w.fighters[1].pos) * 0.5;
    assert!(middle.distance(vec2(0.25, 0.0)) < 1e-5, "{middle}");
}

#[test]
fn identical_positions_separate_cleanly() {
    let mut w = duel_at(0.0);
    for _ in 0..60 {
        w.step(&none(), &mut Vec::new());
    }
    assert!(w.fighters.iter().all(|f| f.pos.is_finite()));
    assert!(w.fighters[0].pos.distance(w.fighters[1].pos) >= 0.69);
}

#[test]
fn a_crowd_walking_inward_comes_to_rest() {
    // The champion and twenty recruits, all pressing toward one point.
    let mut dice = Dice::new(11);
    let spawns = (0..21)
        .map(|_| {
            let pos = vec2(dice.range(-3.0, 3.0), dice.range(-3.0, 3.0));
            spawn(Side::Blue, 1, pos)
        })
        .collect();
    let mut w = world_of(spawns);
    for _ in 0..540 {
        w.step(&converge(&w), &mut Vec::new());
    }
    for step in 540..600 {
        w.step(&converge(&w), &mut Vec::new());
        for f in &w.fighters {
            // A walking step is 4/60 m.
            let moved = f.pos.distance(f.prev_pos);
            assert!(moved < 0.02, "step {step}: {:?} moved {moved}", f.id);
            for other in w.fighters.iter().filter(|o| o.id > f.id) {
                let apart = f.pos.distance(other.pos);
                assert!(apart > 0.5, "step {step}: centres {apart} apart");
            }
        }
    }
}

#[test]
fn five_hundred_pressing_together_do_not_thrash() {
    let mut dice = Dice::new(11);
    let spawns = (0..500)
        .map(|_| {
            let pos = vec2(dice.range(-10.0, 10.0), dice.range(-10.0, 10.0));
            spawn(Side::Blue, 1, pos)
        })
        .collect();
    let mut w = world_of(spawns);
    for _ in 0..540 {
        w.step(&converge(&w), &mut Vec::new());
    }
    for step in 540..600 {
        w.step(&converge(&w), &mut Vec::new());
        for f in &w.fighters {
            // A walking step.
            let moved = f.pos.distance(f.prev_pos);
            assert!(moved < 0.05, "step {step}: {:?} moved {moved}", f.id);
        }
    }
}

#[test]
fn a_pile_on_one_spot_is_not_thrown_apart() {
    let mut w = world_of(vec![spawn(Side::Blue, 1, Vec2::ZERO); 30]);
    for _ in 0..60 {
        w.step(&none(), &mut Vec::new());
        for f in &w.fighters {
            // Two body widths.
            let moved = f.pos.distance(f.prev_pos);
            assert!(moved < 1.4, "moved {moved}");
        }
    }
}

#[test]
fn the_fallen_do_not_collide() {
    let mut w = duel_at(0.2);
    w.fighters[1].stance = Stance::Down;
    for _ in 0..30 {
        w.step(&none(), &mut Vec::new());
    }
    assert_eq!(w.fighters[0].pos, vec2(0.0, 0.0));
    assert_eq!(w.fighters[1].pos, vec2(0.2, 0.0));
}

#[test]
fn a_side_with_no_one_standing_loses() {
    let mut w = duel_at(10.0);
    assert_eq!(w.winner(), None);
    assert!(!w.is_over());
    w.fighters[1].stance = Stance::Down;
    assert_eq!(w.winner(), Some(Side::Blue));
    assert!(w.is_over());
    w.fighters[0].stance = Stance::Down;
    assert_eq!(w.winner(), None);
}

#[test]
fn champion_has_the_health_of_his_con_but_equal_stamina() {
    let scores = sim::stats::Abilities {
        str_: 99,
        con: 99,
        cha: 20,
        ..sim::stats::Abilities::START
    };
    let w = world_of(vec![Spawn {
        abilities: Some(scores),
        ..spawn(Side::Blue, 9, Vec2::ZERO)
    }]);
    let champion = &w.fighters[0];
    assert!((champion.health - 401.2).abs() < 1e-2);
    assert!((champion.guard - 401.2).abs() < 1e-2);
    assert_eq!(champion.stamina, 100.0);
}

#[test]
fn grid_matches_brute_force() {
    let mut dice = Dice::new(7);
    let spawns = (0..200)
        .map(|_| {
            let pos = vec2(dice.range(-10.0, 10.0), dice.range(-10.0, 10.0));
            spawn(Side::Blue, 1, pos)
        })
        .collect();
    let mut w = world_of(spawns);
    w.fighters[3].stance = Stance::Down;
    let grid = Grid::build(&w.fighters, 1.0);
    let mut found = 0;
    for query in 0..20 {
        // The first query stands on the fallen fighter.
        let pos = if query == 0 {
            w.fighters[3].pos
        } else {
            vec2(dice.range(-10.0, 10.0), dice.range(-10.0, 10.0))
        };
        let radius = dice.range(0.5, 4.0);
        let expected: Vec<FighterId> = w
            .fighters
            .iter()
            .filter(|f| f.stance != Stance::Down && f.pos.distance(pos) <= radius)
            .map(|f| f.id)
            .collect();
        let got: Vec<FighterId> = grid.near(pos, radius).collect();
        assert_eq!(got, expected, "at {pos} within {radius}");
        found += got.len();
    }
    assert!(found > 0);
}

#[test]
fn a_boundless_search_finds_everyone_promptly() {
    let w = duel_at(10.0);
    let grid = Grid::build(&w.fighters, 1.0);
    let (done, answer) = mpsc::channel();
    // On another thread, so that a search walking every square fails instead of hanging.
    thread::spawn(move || {
        let found = [1.0e9, f32::INFINITY].map(|radius| grid.near(Vec2::ZERO, radius).count());
        done.send(found)
    });
    assert_eq!(answer.recv_timeout(Duration::from_secs(10)), Ok([2, 2]));
}

/// Thirty fighters, to be walked at and turned toward the middle.
fn crowd() -> World {
    let mut dice = Dice::new(11);
    let spawns = (0..30)
        .map(|i| {
            let side = if i % 2 == 0 { Side::Blue } else { Side::Red };
            spawn(side, 1, vec2(dice.range(-3.0, 3.0), dice.range(-3.0, 3.0)))
        })
        .collect();
    world_of(spawns)
}

fn converge(w: &World) -> Vec<Command> {
    orders(w.fighters.iter().map(|f| {
        let inward = -f.pos;
        (
            f.id,
            Command {
                face: inward,
                ..walk(inward)
            },
        )
    }))
}

#[test]
fn same_seed_same_hash() {
    let mut a = crowd();
    let mut b = crowd();
    for step in 0..300 {
        let commands = converge(&a);
        a.step(&commands, &mut Vec::new());
        b.step(&commands, &mut Vec::new());
        assert_eq!(a.state_hash(), b.state_hash(), "step {step}");
    }
}

#[test]
fn the_hash_sees_any_change() {
    let base = duel_at(10.0).state_hash();
    let changed = |change: fn(&mut World)| {
        let mut w = duel_at(10.0);
        change(&mut w);
        w.state_hash()
    };
    assert_ne!(changed(|w| w.fighters[1].pos.x += 0.001), base);
    assert_ne!(changed(|w| w.fighters[1].pos.y += 0.001), base);
    assert_ne!(changed(|w| w.fighters[1].health -= 1.0), base);
    assert_ne!(changed(|w| w.fighters[1].stance = Stance::Guarding), base);
    assert_ne!(
        changed(|w| w.fighters[1].stance = Stance::Recovery { left: 3 }),
        changed(|w| w.fighters[1].stance = Stance::Recovery { left: 4 })
    );
    assert_ne!(changed(|w| w.tick += 1), base);
    assert_ne!(changed(|w| w.fighters[1].struck.push(FighterId(0))), base);
    assert_ne!(changed(|w| w.fighters[1].slipped.push(FighterId(0))), base);
    assert_ne!(changed(|w| w.fighters[1].recoil = 8), base);
    assert_ne!(changed(|w| w.fighters[1].target = Some(FighterId(0))), base);
    assert_ne!(changed(|w| w.fighters[1].knock.x = 0.1), base);
    assert_ne!(changed(|w| w.fighters[1].knock.y = 0.1), base);
    assert_ne!(changed(|w| w.fighters[1].knock_left = 3), base);
}

// ---- M6 part 2: orders, intent adoption, squad grouping ----

use sim::company::{AdoptionKind, Anchor, SquadId, SquadOrder, TargetPolicy, Verb};
use sim::soldier::Identity;
use sim::troops::TroopKind;

fn typed(side: Side, kind: TroopKind, pos: Vec2) -> Spawn {
    Spawn {
        troop: kind,
        ..spawn(side, 1, pos)
    }
}

/// Blue: 3 archers (0..3), 2 warriors (3..5); red: 3 warriors (5..8).
fn company_world() -> World {
    world_of(vec![
        typed(Side::Blue, TroopKind::Archer, vec2(-10.0, -2.0)),
        typed(Side::Blue, TroopKind::Archer, vec2(-10.0, 0.0)),
        typed(Side::Blue, TroopKind::Archer, vec2(-10.0, 2.0)),
        typed(Side::Blue, TroopKind::Warrior, vec2(-8.0, -1.0)),
        typed(Side::Blue, TroopKind::Warrior, vec2(-8.0, 1.0)),
        typed(Side::Red, TroopKind::Warrior, vec2(10.0, -2.0)),
        typed(Side::Red, TroopKind::Warrior, vec2(10.0, 0.0)),
        typed(Side::Red, TroopKind::Warrior, vec2(10.0, 2.0)),
    ])
}

fn step_n(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step(&none(), &mut Vec::new());
    }
}

#[test]
fn squads_group_by_side_and_type_at_spawn_with_anchor() {
    let mut w = company_world();
    assert_eq!(w.squads().len(), 3);
    let archers = w.squad_of(FighterId(0)).expect("archer squad");
    assert_eq!(w.squad(archers).expect("squad").members.len(), 3);
    assert_ne!(archers, w.squad_of(FighterId(3)).expect("warrior squad"));
    let anchor = w.squad(archers).expect("squad").anchor;
    assert_eq!(anchor.pos, vec2(-10.0, 0.0));
    assert_eq!(anchor.width, 4.0);
    // No order invented: holding rank, executed from tick 0.
    assert_eq!(w.executed_order(archers), Some(SquadOrder::HoldRank));
    let snap = w.company_snapshot();
    assert_eq!(snap.squads.len(), 3);
    assert!(snap.adoptions.is_empty());
    // The cheap one: the same squads, less any with nobody standing.
    assert_eq!(w.squads_snapshot().squads, snap.squads);
    for f in &mut w.fighters[0..3] {
        f.stance = Stance::Down;
    }
    let left = w.squads_snapshot();
    assert_eq!(left.squads.len(), 2, "a dead squad can be selected");
    assert!(left.squads.iter().all(|s| s.id != archers));
}

#[test]
fn an_order_executes_at_its_commitment_tick_not_before() {
    let mut w = company_world();
    let squad = w.squad_of(FighterId(3)).expect("squad");
    assert!(w.issue_squad_order(squad, SquadOrder::Advance));
    let commit = w.squad(squad).expect("squad").commitment_until;
    // Rookie latency: 3x the slowest member reaction (24 steps at skill 0.5
    // is 20, so 60); whatever the stat data says, it is not instant.
    assert!(commit > w.tick, "commit {commit} tick {}", w.tick);
    let wait = commit - w.tick - 1;
    step_n(&mut w, wait);
    assert_eq!(w.executed_order(squad), Some(SquadOrder::HoldRank));
    step_n(&mut w, 1);
    assert_eq!(w.tick, commit);
    assert_eq!(w.executed_order(squad), Some(SquadOrder::Advance));
    // Adopted wholesale, exactly once, at the commitment tick.
    let adopted: Vec<_> = w
        .adoption_events()
        .iter()
        .filter(|e| e.kind == AdoptionKind::OrderAdopted)
        .collect();
    assert_eq!(adopted.len(), 1);
    assert_eq!(adopted[0].tick, commit);
}

#[test]
fn order_spam_executes_strictly_fewer_changes_than_committed_orders() {
    let run = |every: u32| {
        let mut w = company_world();
        let squad = w.squad_of(FighterId(3)).expect("squad");
        let mut flip = false;
        while w.tick < 600 {
            if w.tick.is_multiple_of(every) {
                flip = !flip;
                w.issue_squad_order(
                    squad,
                    if flip {
                        SquadOrder::Advance
                    } else {
                        SquadOrder::FallBack
                    },
                );
            }
            w.step(&none(), &mut Vec::new());
        }
        (w.executed_order_changes(squad), w.state_hash())
    };
    let (spam, spam_hash) = run(10);
    // Once per commitment window: latency is at most 72 ticks, so 90 is past it.
    let (committed, _) = run(90);
    println!("spam executed {spam}, committed executed {committed}, spam hash {spam_hash:016x}");
    assert!(spam < committed, "spam {spam} committed {committed}");
}

#[test]
fn reissuing_before_commitment_costs_nerve_and_time() {
    let mut w = company_world();
    let squad = w.squad_of(FighterId(3)).expect("squad");
    let nerve_before = w.fighters[3].nerve;
    w.issue_squad_order(squad, SquadOrder::Advance);
    let first_commit = w.squad(squad).expect("squad").commitment_until;
    step_n(&mut w, 10);
    w.issue_squad_order(squad, SquadOrder::FallBack);
    assert!(w.squad(squad).expect("squad").commitment_until > first_commit);
    assert!(w.fighters[3].nerve < nerve_before);
}

#[test]
fn a_possessed_archers_target_is_a_fact_not_an_order() {
    let mut w = company_world();
    let squad = w.squad_of(FighterId(0)).expect("squad");
    // Archer 0 (possessed) chooses red 7; the fact is adopted exactly once
    // however often the same choice is reported.
    let command = Command {
        verb: Some(Verb::PersonalShot {
            target: Some(FighterId(7)),
            arcing: false,
        }),
        ..Command::default()
    };
    for _ in 0..5 {
        w.step(&only(0, command), &mut Vec::new());
    }
    let facts: Vec<_> = w
        .adoption_events()
        .iter()
        .filter(|e| matches!(e.kind, AdoptionKind::FactAdopted { .. }))
        .collect();
    assert_eq!(facts.len(), 1);
    assert_eq!(
        facts[0].kind,
        AdoptionKind::FactAdopted {
            who: FighterId(0),
            target: FighterId(7)
        }
    );
    // Claimed-target accounting: other archers stay off 7 under Nearest,
    // the claimant keeps her own target, and Focus overrides the claim.
    assert_eq!(w.policy_target(squad, FighterId(0)), Some(FighterId(7)));
    assert_ne!(w.policy_target(squad, FighterId(1)), Some(FighterId(7)));
    assert!(w.set_target_policy(squad, TargetPolicy::Focus(FighterId(7))));
    assert_eq!(w.policy_target(squad, FighterId(1)), Some(FighterId(7)));
    // The squad order itself was never rewritten by the fact.
    assert_eq!(w.executed_order(squad), Some(SquadOrder::HoldRank));
}

#[test]
fn target_policies_pick_what_they_name() {
    let mut w = company_world();
    let squad = w.squad_of(FighterId(3)).expect("squad");
    w.fighters[6].health = 5.0;
    assert!(w.set_target_policy(squad, TargetPolicy::Weakest));
    assert_eq!(w.policy_target(squad, FighterId(3)), Some(FighterId(6)));
    w.fighters[6].health = 100.0;
    assert!(w.set_target_policy(squad, TargetPolicy::Nearest));
    assert_eq!(w.policy_target(squad, FighterId(3)), Some(FighterId(5)));
    // RangedFirst: no red archers here, so it falls back to nearest.
    assert!(w.set_target_policy(squad, TargetPolicy::RangedFirst));
    assert_eq!(w.policy_target(squad, FighterId(3)), Some(FighterId(5)));
}

#[test]
fn split_and_merge_keep_membership_anchor_and_order() {
    let mut w = company_world();
    let archers = w.squad_of(FighterId(0)).expect("squad");
    let anchor = Anchor {
        pos: vec2(-12.0, 3.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    w.issue_squad_order(archers, SquadOrder::MoveTo(anchor));
    let commit = w.squad(archers).expect("squad").commitment_until;
    step_n(&mut w, commit);
    // MoveTo auto-face may rotate the anchor a little toward threat;
    // place and width are the order, facing is autonomy's.
    let held = w.squad(archers).expect("squad").anchor;
    assert_eq!((held.pos, held.width), (anchor.pos, anchor.width));
    assert!(held.facing.dot(anchor.facing) > 0.99, "{held:?}");
    let split = w
        .split_squad(archers, &[FighterId(2)])
        .expect("split off one archer");
    assert_eq!(w.squad(split).expect("squad").members, vec![FighterId(2)]);
    assert_eq!(w.squad_of(FighterId(2)), Some(split));
    assert_eq!(w.squad_of(FighterId(0)), Some(archers));
    assert_eq!(w.squad(split).expect("squad").anchor, held);
    assert_eq!(w.executed_order(split), Some(SquadOrder::MoveTo(anchor)));
    // No member in two squads.
    let mut seen: Vec<FighterId> = w
        .squads()
        .iter()
        .flat_map(|s| s.members.iter().copied())
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 8);
    assert!(w.merge_squads(archers, split));
    assert_eq!(w.squad(archers).expect("squad").members.len(), 3);
    assert!(w.squad(split).is_none());
    assert_eq!(w.squad_of(FighterId(2)), Some(archers));
}

#[test]
fn move_to_dresses_members_along_the_anchor_width() {
    let mut w = company_world();
    let warriors = w.squad_of(FighterId(3)).expect("squad");
    let anchor = Anchor {
        pos: vec2(-6.0, 0.0),
        facing: Vec2::X,
        width: 4.0,
        shape: Default::default(),
    };
    w.issue_squad_order(warriors, SquadOrder::MoveTo(anchor));
    let commit = w.squad(warriors).expect("squad").commitment_until;
    step_n(&mut w, commit);
    // Homes are the dressed slots: ends of the 4 m line facing +x.
    assert_eq!(w.fighters[3].home, vec2(-6.0, -2.0));
    assert_eq!(w.fighters[4].home, vec2(-6.0, 2.0));
}

#[test]
fn hold_fire_and_shield_wall_are_toggles_beside_the_movement_order() {
    let mut w = world_of(vec![
        typed(Side::Blue, TroopKind::Shield, vec2(-5.0, 0.0)),
        typed(Side::Blue, TroopKind::Archer, vec2(-8.0, 0.0)),
        typed(Side::Red, TroopKind::Warrior, vec2(5.0, 0.0)),
    ]);
    let shields = w.squad_of(FighterId(0)).expect("squad");
    let archers = w.squad_of(FighterId(1)).expect("squad");
    w.issue_squad_order(shields, SquadOrder::Advance);
    w.issue_squad_order(shields, SquadOrder::ShieldWall(true));
    w.issue_squad_order(archers, SquadOrder::HoldFire);
    let commit = w
        .squads()
        .iter()
        .map(|s| s.commitment_until)
        .max()
        .expect("squads");
    step_n(&mut w, commit);
    assert!(w.shield_wall(shields));
    assert!(w.hold_fire(archers));
    // The movement order survived the toggle.
    assert_eq!(w.executed_order(shields), Some(SquadOrder::Advance));
    // Hold fire strips the shot; a personal shot (player trumps) does not.
    let shot = Command {
        shoot_pressed: true,
        shoot_held: true,
        face: Vec2::X,
        ..Command::default()
    };
    w.step(&only(1, shot), &mut Vec::new());
    assert!(!matches!(w.fighters[1].stance, Stance::Drawing { .. }));
    w.issue_squad_order(archers, SquadOrder::FireAtWill);
    let commit = w.squad(archers).expect("squad").commitment_until;
    let wait = commit - w.tick;
    step_n(&mut w, wait);
    assert!(!w.hold_fire(archers));
}

#[test]
fn a_toggle_can_flip_back_before_it_lands() {
    // Mitchell, 2026-12-31: H to Wall loose, H again did nothing.
    // The toggle read the landed state, so while paused (or in
    // latency) the second press re-issued the same order. The
    // ordered state is what keys and buttons flip from.
    let mut w = world_of(vec![
        typed(Side::Blue, TroopKind::Shield, vec2(-5.0, 0.0)),
        typed(Side::Red, TroopKind::Warrior, vec2(5.0, 0.0)),
    ]);
    let shields = w.squad_of(FighterId(0)).expect("squad");
    assert!(!w.ordered_shield_wall(shields));
    w.issue_squad_order(shields, SquadOrder::ShieldWall(true));
    assert!(!w.shield_wall(shields), "not landed yet");
    assert!(w.ordered_shield_wall(shields));
    // Flip back before it lands: the pending order is replaced.
    w.issue_squad_order(shields, SquadOrder::ShieldWall(false));
    assert!(!w.ordered_shield_wall(shields));
    let commit = w.squad(shields).expect("squad").commitment_until;
    step_n(&mut w, commit);
    assert!(!w.shield_wall(shields));
    assert!(!w.ordered_shield_wall(shields));
}

#[test]
fn squad_orders_ride_on_commands_like_everything_else() {
    let mut w = company_world();
    let warriors = w.squad_of(FighterId(3)).expect("squad");
    let command = Command {
        squad_order: Some((warriors, SquadOrder::Charge)),
        squad_policy: Some((warriors, TargetPolicy::Weakest)),
        ..Command::default()
    };
    w.step(&only(3, command), &mut Vec::new());
    assert_eq!(
        w.squad(warriors).expect("squad").target_policy,
        TargetPolicy::Weakest
    );
    let commit = w.squad(warriors).expect("squad").commitment_until;
    let wait = commit - w.tick;
    step_n(&mut w, wait);
    assert_eq!(w.executed_order(warriors), Some(SquadOrder::Charge));
    // The legacy per-type view the old AI reads follows the squad.
    assert_eq!(
        w.order(Side::Blue, TroopKind::Warrior),
        Some(sim::troops::Order::Commit)
    );
}

#[test]
fn same_seed_same_squad_hash_and_orders_move_it() {
    let run = |order: bool| {
        let mut w = company_world();
        if order {
            let squad = w.squad_of(FighterId(3)).expect("squad");
            w.issue_squad_order(squad, SquadOrder::Advance);
        }
        step_n(&mut w, 120);
        w.state_hash()
    };
    assert_eq!(run(true), run(true));
    assert_ne!(run(true), run(false));
}

#[test]
fn adoption_ablation_turns_off_claims_and_events() {
    let mut w = company_world();
    w.ablations.adoption = false;
    let squad = w.squad_of(FighterId(0)).expect("squad");
    assert!(!w.adopt_fact(FighterId(0), FighterId(7)));
    assert!(w.adoption_events().is_empty());
    // Without adoption accounting, policy may still pick the claimed target
    // for someone else if it is their policy target.
    assert!(w.set_target_policy(squad, TargetPolicy::Focus(FighterId(7))));
    assert_eq!(w.policy_target(squad, FighterId(1)), Some(FighterId(7)));
    let _ = SquadId(0);
}

#[test]
fn nonsensical_orders_are_refused_per_troop_type() {
    let mut w = world_of(vec![
        typed(Side::Blue, TroopKind::Warrior, vec2(-5.0, 0.0)),
        typed(Side::Blue, TroopKind::Shield, vec2(-8.0, 0.0)),
        typed(Side::Red, TroopKind::Archer, vec2(5.0, 0.0)),
    ]);
    let warriors = w.squad_of(FighterId(0)).expect("squad");
    let shields = w.squad_of(FighterId(1)).expect("squad");
    assert!(!w.issue_squad_order(warriors, SquadOrder::HoldFire));
    assert!(!w.issue_squad_order(warriors, SquadOrder::ShieldWall(true)));
    assert!(!w.issue_squad_order(shields, SquadOrder::HoldFire));
    assert!(w.issue_squad_order(shields, SquadOrder::ShieldWall(true)));
    assert!(w.issue_squad_order(warriors, SquadOrder::Charge));
}
