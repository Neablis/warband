use sim::company::SquadOrder;
use sim::soldier::Identity;

use super::*;

/// A refused generation must not be fought on flat ground and
/// counted in the archetype's rates: the scenario and the arm
/// both fail, naming the archetype, the seed and the error.
#[test]
fn a_failed_generation_fails_the_arm_instead_of_fighting_flat() {
    let mut spec = ARCHETYPES[0].spec(0);
    spec.size = (1.0, 1.0);
    let broken = BattlefieldArchetype {
        name: "broken",
        spec,
    };
    let tuning = Tuning::default();
    let Err(scenario_error) = archetype_scenario(&broken, &tuning, 7) else {
        panic!("a refused spec still made a scenario");
    };
    for part in ["broken", "seed 7", "size.0"] {
        assert!(
            scenario_error.contains(part),
            "no {part:?} in {scenario_error}"
        );
    }
    let Err(arm_error) = arm(&broken, &tuning, 7, 1, true) else {
        panic!("a refused spec still fought an arm");
    };
    assert_eq!(arm_error, scenario_error);
}

/// `--jobs` bounds the arms in flight; only an absent flag takes
/// every core the machine has.
#[test]
fn the_jobs_flag_bounds_the_terrain_arms() {
    assert_eq!(arm_jobs(Some(1)), 1);
    assert_eq!(arm_jobs(Some(3)), 3);
    assert!(arm_jobs(None) >= 1);
}

/// Odd seeds deploy blue east and red west, so their fighters and
/// squad anchors start facing west and east: toward the opposing
/// deployment, not as their colour usually faces. Even seeds are
/// left exactly as spawned.
#[test]
fn swapped_deployments_face_the_opposing_bank() -> Result<(), String> {
    let tuning = Tuning::default();
    for (seed, blue_facing, red_facing) in [(1, Vec2::NEG_X, Vec2::X), (2, Vec2::X, Vec2::NEG_X)] {
        let scenario = archetype_scenario(&ARCHETYPES[0], &tuning, seed)?;
        let mut world = World::new(&scenario, tuning.clone(), seed);
        let spawned: Vec<Vec2> = world.fighters.iter().map(|f| f.pos).collect();
        face_opposing_deployment(&mut world);
        for fighter in &world.fighters {
            let want = if fighter.side == Side::Blue {
                blue_facing
            } else {
                red_facing
            };
            assert_eq!(fighter.facing, want, "seed {seed} {:?}", fighter.side);
        }
        for squad in world.squads() {
            let want = if squad.side == Side::Blue {
                blue_facing
            } else {
                red_facing
            };
            assert_eq!(squad.anchor.facing, want, "seed {seed} {:?}", squad.side);
            assert_eq!(world.executed_order(squad.id), Some(SquadOrder::HoldRank));
        }
        if seed % 2 == 0 {
            let placed: Vec<Vec2> = world.fighters.iter().map(|f| f.pos).collect();
            assert_eq!(placed, spawned, "an unswapped deployment moved");
        }
    }
    Ok(())
}

fn quiet_scenario(objective: Objective, blue_at: Vec2) -> Scenario {
    let spawn = |side, pos| Spawn {
        side,
        level: 3,
        ai_skill: 0.5,
        pos,
        stands: false,
        troop: TroopKind::Warrior,
        order: Some(Order::Hold),
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    };
    Scenario {
        name: "quiet".to_owned(),
        spawns: vec![
            spawn(Side::Blue, blue_at),
            spawn(Side::Red, Vec2::new(30.0, 0.0)),
        ],
        player: None,
        stalemate_draw: true,
        line_fight: true,
        objective,
        battlefield: None,
    }
}

/// Holding the ground uncontested takes 30 seconds with no blow
/// struck, past the 20-second quiet cutoff: an objective battle
/// runs until the capture lands, and only the overall limit
/// stops one where nobody captures. Without an objective the
/// quiet cutoff still ends the stalemate.
#[test]
fn the_quiet_cutoff_does_not_stop_an_objective_capture() {
    let tuning = Tuning::default();
    let objective = Objective::HoldGround {
        center: Vec2::ZERO,
        radius: 6.0,
        hold_steps: 1800,
    };
    let captured = fight(
        &quiet_scenario(objective, Vec2::ZERO),
        &tuning,
        1,
        false,
        false,
    );
    assert_eq!(captured.winner, Some(Side::Blue));
    assert!(
        captured.steps > QUIET_STEPS && captured.steps <= MAX_STEPS,
        "{} steps",
        captured.steps
    );

    let uncaptured = fight(
        &quiet_scenario(objective, Vec2::new(-30.0, 0.0)),
        &tuning,
        1,
        false,
        false,
    );
    assert_eq!(uncaptured.winner, None);
    assert_eq!(uncaptured.steps, MAX_STEPS);

    let stalemate = fight(
        &quiet_scenario(Objective::None, Vec2::ZERO),
        &tuning,
        1,
        false,
        false,
    );
    assert_eq!(stalemate.winner, None);
    assert_eq!(stalemate.steps, QUIET_STEPS);
}

/// The measure reads the archetype table, not a list of its own:
/// every archetype in the table — the locale rows included, as
/// they land — makes a measured scenario under its own name, so
/// a new archetype is measured without touching this file.
#[test]
fn every_archetype_makes_a_measured_scenario() {
    let tuning = Tuning::default();
    for archetype in ARCHETYPES {
        let scenario = archetype_scenario(&archetype, &tuning, 7)
            .unwrap_or_else(|why| panic!("{}: {why}", archetype.name));
        assert_eq!(scenario.name, format!("terrain-{}", archetype.name));
        assert_eq!(scenario.spawns.len(), 44, "{} companies", archetype.name);
    }
}
