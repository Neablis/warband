//! Each company scenario asks something of its commander: holding as placed
//! is a gamble, and there is an order that answers it. The orders here are
//! ones a player can give, from the paused start, to the shipped files.

use glam::Vec2;
use sim::command::Command;
use sim::company::{Anchor, Squad, SquadOrder};
use sim::driver::Driver;
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

/// An order for blue's squad of one type, made from the squad as it stands.
type Order = (TroopKind, fn(&Squad) -> SquadOrder);

/// A plan: the squads' orders, and whether the archers fire past friends.
struct Plan {
    orders: &'static [Order],
    fire_anyway: bool,
}

const AS_PLACED: Plan = Plan {
    orders: &[],
    fire_anyway: false,
};

const LESSONS: [(&str, Plan); 5] = [
    (
        "company-mixed",
        Plan {
            orders: &[
                (TroopKind::Shield, |_| SquadOrder::Advance),
                (TroopKind::Warrior, |_| SquadOrder::Advance),
            ],
            fire_anyway: false,
        },
    ),
    (
        "company-archers-hold",
        Plan {
            orders: &[],
            fire_anyway: true,
        },
    ),
    (
        "company-shield-archer",
        Plan {
            orders: &[],
            fire_anyway: true,
        },
    ),
    (
        // The shields slide toward the flank, the warriors stand by the bows.
        "company-guards-archers",
        Plan {
            orders: &[
                (TroopKind::Shield, |s| line(s, Vec2::new(-3.8, 2.0), 4.8)),
                (TroopKind::Warrior, |s| line(s, Vec2::new(-8.2, 0.0), 6.4)),
            ],
            fire_anyway: false,
        },
    ),
    (
        "chain-3-the-army",
        Plan {
            orders: &[(TroopKind::Warrior, |_| SquadOrder::Advance)],
            fire_anyway: false,
        },
    ),
];

fn line(squad: &Squad, pos: Vec2, width: f32) -> SquadOrder {
    SquadOrder::MoveTo(Anchor {
        pos,
        width,
        ..squad.anchor
    })
}

/// Whether blue wins one fight under `orders`, given as it starts.
fn won(file: &ScenarioFile, tuning: &Tuning, plan: &Plan, seed: u64) -> bool {
    let mut world = World::new(&file.expand(seed), tuning.clone(), seed);
    if plan.fire_anyway {
        world.set_fire_anyway(Side::Blue, TroopKind::Archer, true);
    }
    for (troop, order) in plan.orders {
        let squads = world.squads().to_vec();
        let of_type = squads.iter().filter(|s| {
            s.side == Side::Blue
                && s.members.iter().any(|m| {
                    world
                        .fighters
                        .iter()
                        .any(|f| f.id == *m && f.troop == *troop)
                })
        });
        let given: Vec<_> = of_type.map(|s| (s.id, order(s))).collect();
        assert!(!given.is_empty(), "no {troop:?} squad");
        for (squad, order) in given {
            assert!(world.issue_squad_order(squad, order));
        }
    }
    let mut driver = Driver::new(&world, seed);
    let mut events = Vec::new();
    while !world.is_over() && world.tick < 7200 {
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
    }
    world.winner() == Some(Side::Blue)
}

/// Fights won of `seeds`. Each is its own world, so the count is the same on
/// any number of threads.
#[expect(clippy::expect_used, reason = "a test helper")]
fn wins(name: &str, plan: &Plan, seeds: u64) -> usize {
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .expect("the shipped tuning loads");
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let file = ScenarioFile::find(std::path::Path::new(folder), name).expect("its file loads");
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    std::thread::scope(|scope| {
        let hands: Vec<_> = (0..threads)
            .map(|hand| {
                let (file, tuning) = (&file, &tuning);
                scope.spawn(move || {
                    (1..=seeds)
                        .filter(|s| s % threads == hand && won(file, tuning, plan, *s))
                        .count()
                })
            })
            .collect();
        hands
            .into_iter()
            .map(|hand| hand.join().expect("a fight panicked"))
            .sum()
    })
}

/// Out of 40 fights. Few more attackers turn a fight right over, so the
/// room is wide: what matters is that the plan is worth having.
#[test]
fn a_better_order_beats_holding_as_placed() {
    for (name, plan) in LESSONS {
        let (held, planned) = (wins(name, &AS_PLACED, 40), wins(name, &plan, 40));
        assert!(
            (4..=22).contains(&held) && planned >= 26,
            "{name}: {held} of 40 won as placed, {planned} with the plan"
        );
    }
}
