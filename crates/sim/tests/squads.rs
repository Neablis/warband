//! Squads at spawn: who joins whom, and what each squad is called.

use glam::Vec2;
use sim::ai::{Mind, decide};
use sim::company::{Squad, SquadOrder};
use sim::execution::bow_target_shootable;
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const NAMES_FILE: &str = include_str!("../../../content/squad-names.ron");

/// A fight of `groups`: side, class, and the squad's name if the file gives one.
/// Each group is two strong, in a rank of its own.
fn fight(groups: &[(&str, &str, Option<&str>)], seed: u64) -> Result<World, String> {
    let rows: String = groups
        .iter()
        .enumerate()
        .map(|(at, (side, class, squad))| {
            let x = if *side == "Blue" { -5.0 } else { 5.0 };
            let y = at as f32 * 4.0;
            let squad = squad.map_or(String::new(), |name| format!(", squad: Some(\"{name}\")"));
            format!(
                "(id: \"g{at}\", side: {side}, count: 2, class: {class}, at: ({x:?}, {y:?}){squad}),"
            )
        })
        .collect();
    let file = ScenarioFile::from_ron(&format!("(version: 1, groups: [{rows}])"))?;
    Ok(World::new(&file.expand(seed), Tuning::default(), seed))
}

fn names(world: &World) -> Vec<&str> {
    world.squads().iter().map(|s| s.name.as_str()).collect()
}

fn troops(world: &World, squad: &Squad) -> Vec<TroopKind> {
    let who = |id: &sim::fighter::FighterId| world.fighters.iter().find(|f| f.id == *id);
    squad
        .members
        .iter()
        .filter_map(who)
        .map(|f| f.troop)
        .collect()
}

#[test]
fn groups_with_one_squad_name_are_one_squad_whatever_they_hold() {
    use TroopKind::{Archer, Shield};
    let world = fight(
        &[
            ("Blue", "Shield", Some("Ash Company")),
            ("Blue", "Archer", Some("Ash Company")),
            ("Red", "Shield", Some("Iron Crows")),
        ],
        1,
    )
    .unwrap();
    assert_eq!(names(&world), ["Ash Company", "Iron Crows"]);
    assert_eq!(
        troops(&world, &world.squads()[0]),
        [Shield, Shield, Archer, Archer]
    );
}

#[test]
fn a_squad_name_does_not_join_two_sides() {
    let world = fight(
        &[
            ("Blue", "Shield", Some("Ash Company")),
            ("Red", "Shield", Some("Ash Company")),
        ],
        1,
    )
    .unwrap();
    let sides: Vec<Side> = world.squads().iter().map(|s| s.side).collect();
    assert_eq!(sides, [Side::Blue, Side::Red]);
}

/// Unnamed spawns group by side and weapon, as before names: a named squad of
/// the same weapon takes none of them in, and two names stay two squads.
#[test]
fn spawns_with_no_squad_name_group_by_side_and_weapon() {
    use TroopKind::{Shield, Warrior};
    let world = fight(
        &[
            ("Blue", "Shield", Some("Ash Company")),
            ("Blue", "Shield", None),
            ("Blue", "Warrior", None),
            ("Blue", "Shield", None),
            ("Red", "Shield", None),
            ("Blue", "Shield", Some("The Long Watch")),
        ],
        1,
    )
    .unwrap();
    let grouped: Vec<(Side, Vec<TroopKind>)> = world
        .squads()
        .iter()
        .map(|s| (s.side, troops(&world, s)))
        .collect();
    assert_eq!(
        grouped,
        [
            (Side::Blue, vec![Shield; 2]),
            (Side::Blue, vec![Shield; 4]),
            (Side::Blue, vec![Warrior; 2]),
            (Side::Red, vec![Shield; 2]),
            (Side::Blue, vec![Shield; 2]),
        ]
    );
}

/// The shipped list for one side, read from the file itself.
fn listed(side: &str) -> Option<Vec<String>> {
    let after = NAMES_FILE.split_once(&format!("{side}: ["))?.1;
    let list = after.split_once(']')?.0;
    let quoted = list.split('"').skip(1).step_by(2);
    Some(quoted.map(str::to_owned).collect())
}

#[test]
fn an_unnamed_squad_takes_the_name_at_its_place_on_its_side() {
    let groups = [
        ("Blue", "Shield", None),
        ("Red", "Shield", None),
        ("Blue", "Warrior", None),
        ("Red", "Warrior", None),
    ];
    let (blue, red) = (listed("blue").unwrap(), listed("red").unwrap());
    let world = fight(&groups, 1).unwrap();
    assert_eq!(names(&world), [&blue[0], &red[0], &blue[1], &red[1]]);
    // No dice: the same again, from this seed and from any other.
    for seed in [1, 2, 99] {
        assert_eq!(names(&fight(&groups, seed).unwrap()), names(&world));
    }
}

#[test]
fn the_two_lists_of_names_share_none() {
    let (blue, red) = (listed("blue").unwrap(), listed("red").unwrap());
    let mut all: Vec<&String> = blue.iter().chain(&red).collect();
    let count = all.len();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), count, "a name is listed twice");
    // One unnamed squad for each weapon is the most a side starts with.
    assert!(blue.len() >= TroopKind::ALL.len() && red.len() >= TroopKind::ALL.len());
}

#[test]
fn a_name_the_file_gives_is_not_handed_out_again() {
    let (blue, red) = (listed("blue").unwrap(), listed("red").unwrap());
    let world = fight(
        &[
            ("Blue", "Shield", None),
            ("Blue", "Warrior", Some(&blue[0])),
            ("Blue", "Archer", Some(&red[0])),
            ("Red", "Shield", None),
        ],
        1,
    )
    .unwrap();
    assert_eq!(names(&world), [&blue[1], &blue[0], &red[0], &red[1]]);
}

#[test]
fn a_side_whose_names_are_all_given_away_is_numbered() {
    let blue = listed("blue").unwrap();
    let mut groups: Vec<(&str, &str, Option<&str>)> = blue
        .iter()
        .map(|name| ("Blue", "Shield", Some(name.as_str())))
        .collect();
    groups.push(("Blue", "Warrior", None));
    groups.push(("Red", "Shield", Some("Iron Crows")));
    let world = fight(&groups, 1).unwrap();
    assert_eq!(
        names(&world)[blue.len()],
        format!("Squad {}", blue.len() + 1)
    );
}

#[test]
fn a_shield_and_a_bow_in_one_squad_take_both_toggles() {
    let world = fight(
        &[
            ("Blue", "Shield", Some("Ash Company")),
            ("Blue", "Archer", Some("Ash Company")),
            ("Red", "Shield", None),
        ],
        1,
    )
    .unwrap();
    let id = world.squads()[0].id;
    assert!(world.order_applies(id, SquadOrder::HoldFire));
    assert!(world.order_applies(id, SquadOrder::ShieldWall(true)));
}

/// Two files that differ only in what a squad is called are one fight, before
/// and after an order has put the squads into the hash.
#[test]
fn a_squads_name_is_not_in_the_state_hash() {
    let of = |name| {
        fight(
            &[("Blue", "Shield", Some(name)), ("Red", "Shield", None)],
            1,
        )
        .unwrap()
    };
    let (mut one, mut two) = (of("Ash Company"), of("The Long Watch"));
    assert_eq!(one.state_hash(), two.state_hash());
    for world in [&mut one, &mut two] {
        let id = world.squads()[0].id;
        // Not the order the squad is already on, which would change nothing.
        assert_ne!(world.squads()[0].order, SquadOrder::FallBack);
        assert!(world.issue_squad_order(id, SquadOrder::FallBack));
    }
    assert_eq!(one.state_hash(), two.state_hash());
}

/// Two bow squads of one side, only the second told to fire anyway. Each bow
/// has a friend in its lane and an enemy near enough that only a flat shot
/// is on offer.
#[test]
fn fire_anyway_is_asked_of_the_shooters_own_squad() {
    let group = |id: &str, side: &str, class: &str, x: f32, y: f32, extra: &str| {
        format!(
            "(id: \"{id}\", side: {side}, count: 1, class: {class}, at: ({x:?}, {y:?}){extra}),"
        )
    };
    let lane = |squad: &str, y: f32, anyway: bool| {
        let extra = format!(", squad: Some(\"{squad}\"), fire_anyway: {anyway}");
        [
            group(&format!("bow{y}"), "Blue", "Archer", 0.0, y, &extra),
            group(&format!("friend{y}"), "Blue", "Shield", 6.0, y, ""),
            group(&format!("foe{y}"), "Red", "Warrior", 11.0, y, ""),
        ]
        .concat()
    };
    let rows = lane("Ash Company", 0.0, false) + &lane("The Long Watch", 200.0, true);
    let file = ScenarioFile::from_ron(&format!("(version: 1, groups: [{rows}])")).unwrap();
    let mut world = World::new(&file.expand(1), Tuning::default(), 1);
    let places = [(0.0, 0.0), (6.0, 0.0), (11.0, 0.0)];
    for (at, f) in world.fighters.iter_mut().enumerate() {
        let (x, y) = places[at % 3];
        f.pos = Vec2::new(x, y + if at < 3 { 0.0 } else { 200.0 });
        f.arc_left = 300;
    }
    let shootable = |bow: usize| {
        bow_target_shootable(
            &world,
            &world.fighters[bow],
            &world.fighters[bow + 2],
            false,
        )
    };
    let shoots = |bow: usize| {
        let mut mind = Mind::new(1, world.fighters[bow].id);
        let mut places = vec![0u8; world.fighters.len()];
        decide(&world, world.fighters[bow].id, &mut mind, &mut places).shoot_pressed
    };
    assert_eq!(
        [shootable(0), shootable(3)],
        [false, true],
        "shootable, by the squad's own fire order"
    );
    assert_eq!(
        [shoots(0), shoots(3)],
        [false, true],
        "shoots, by the squad's own fire order"
    );
    // The display's question is about the troop kind: the first squad holding
    // it answers, until an order tells them all.
    assert!(!world.fire_anyway(Side::Blue, TroopKind::Archer));
    world.set_fire_anyway(Side::Blue, TroopKind::Archer, true);
    assert!(world.fire_anyway(Side::Blue, TroopKind::Archer));
}
