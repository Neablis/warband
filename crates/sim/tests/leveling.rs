//! Experience, levels, auto level, and what is done between fights.

use glam::vec2;
use sim::combat::Event;
use sim::command::Command;
use sim::fighter::Side;
use sim::leveling::{
    Attribute, auto_level, award, by_soldier, capacity, cost, equip, give, muster, pick, place,
    share_evenly, take_back,
};
use sim::library::Library;
use sim::scenario::{Scenario, Spawn};
use sim::soldier::{Identity, Roster, Soldier};
use sim::stats::Abilities;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const GROWTH: &str = include_str!("../../../content/growth.ron");
/// A book of its own, so that the sword's shipped skills can change under it.
const BOOK: &str = r#"(
    trees: [
        (key: "Reaper", name: "Reaper", gear: Some(Warrior)),
        (key: "Breaker", name: "Breaker", gear: Some(Warrior)),
        (key: "Wall", name: "Wall", gear: Some(Shield)),
        (key: "Protector", name: "Protector", gear: Some(Shield)),
        (key: "Deadeye", name: "Deadeye", gear: Some(Archer)),
        (key: "Skirmisher", name: "Skirmisher", gear: Some(Archer)),
    ],
    skills: [
        (key: "B3", name: "B3", tree: "Breaker", tier: 3, stage: Experimental, worth: 1.0,
         text: "", effects: [Always(Gain(Stamina, 1.0))]),
        (key: "R3", name: "R3", tree: "Reaper", tier: 3, stage: Experimental, worth: 1.0,
         text: "", effects: [Always(Gain(Stamina, 1.0))]),
        (key: "R5", name: "R5", tree: "Reaper", tier: 5, stage: Experimental, worth: 1.0,
         text: "", effects: [Always(Gain(Stamina, 1.0))]),
    ],
    mixing: (synergy: 1.0, damage: 1.0, refire: 1.0, focus: 0.0),
)"#;

#[expect(clippy::unwrap_used, reason = "a test helper")]
fn library() -> Library {
    Library::from_ron(BOOK, GROWTH).unwrap()
}

fn soldier(name: &str, race: &str, kit: TroopKind) -> Soldier {
    Soldier {
        identity: Identity {
            name: name.into(),
            race: race.into(),
            squad: String::new(),
        },
        level: 1,
        experience: 0,
        hired: Abilities::START,
        attributes: Abilities::START,
        skills: Vec::new(),
        kit,
        auto: true,
        points: 0,
        picks: 0,
    }
}

/// Everything it costs to go from `from` to `to`.
fn price(from: u8, to: u8) -> u32 {
    (from..to).map(|l| cost(l, &library().growth)).sum()
}

/// Levels a soldier out of a pool that holds just enough.
fn raise(soldier: &mut Soldier, to: u8) {
    let mut roster = Roster::new(vec![soldier.clone()]);
    roster.pool = price(soldier.level, to);
    let pool = roster.pool;
    assert_eq!(give(&mut roster, 0, pool, &library()), pool);
    *soldier = roster.soldiers.remove(0);
    assert_eq!((soldier.level, soldier.experience), (to, 0));
}

fn spawn(name: &str, side: Side, level: u8, x: f32) -> Spawn {
    Spawn {
        side,
        level,
        ai_skill: 1.0,
        pos: vec2(x, 0.0),
        stands: false,
        troop: TroopKind::Warrior,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity {
            name: name.into(),
            ..Identity::default()
        },
    }
}

fn scenario(spawns: Vec<Spawn>) -> Scenario {
    Scenario {
        name: "leveling".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    }
}

/// A warrior kills an idle enemy of `level`: what the killer then has, and the
/// pool. The killing blow is always past zero.
fn lone_kill(level: u8) -> (u32, u32) {
    let killer = spawn("Ann", Side::Blue, 1, -0.6);
    let enemy = spawn("Foe", Side::Red, level, 0.6);
    let mut world = World::new(&scenario(vec![killer, enemy]), Tuning::default(), 3);
    let mut events = Vec::new();
    let mut strike = Command {
        face: vec2(1.0, 0.0),
        ..Command::default()
    };
    while world.fighters[1].health > 0.0 {
        assert!(world.tick < 7200, "nobody was killed");
        strike.attack_pressed = !strike.attack_pressed;
        world.step(&[strike, Command::default()], &mut events);
    }
    assert!(events.iter().any(|e| matches!(e, Event::Fell { .. })));

    let mut earner = soldier("Ann", "human", TroopKind::Warrior);
    earner.level = 9;
    let stayed = soldier("Bo", "human", TroopKind::Warrior);
    let mut roster = Roster::new(vec![earner, stayed]);
    let earned = by_soldier(&roster, &world);
    assert_eq!(earned[1], 0.0, "he was not there");
    award(&mut roster, &earned, &library());
    (roster.soldiers[0].experience, roster.pool)
}

#[test]
fn a_lone_kill_pays_half_to_the_killer_and_half_to_the_pool() {
    assert_eq!(lone_kill(1), (50, 50));
    assert_eq!(lone_kill(5), (63, 62));
}

#[test]
fn a_parting_hit_pays_the_enemy_it_was_given_ground_to() {
    let mut leaver = spawn("Ann", Side::Blue, 1, -0.6);
    leaver.stands = true;
    let enemy = spawn("Foe", Side::Red, 1, 0.6);
    let tuning = Tuning::default();
    let hit = tuning.engagement.opportunity_damage;
    let mut fight = scenario(vec![leaver, enemy]);
    // Only a line fight has contact, and so parting hits.
    fight.line_fight = true;
    let mut world = World::new(&fight, tuning, 3);
    let mut events = Vec::new();
    let away = Command {
        mv: vec2(-1.0, 0.0),
        face: vec2(1.0, 0.0),
        ..Command::default()
    };
    // The first step finds the two in contact, the second gives ground.
    for _ in 0..2 {
        world.step(&[away, Command::default()], &mut events);
    }
    let full = world.fighters[0].stats.max_health;
    assert_eq!(world.fighters[0].health, full - hit, "no parting hit");
    let earned = world.earned();
    assert!((earned[1] - hit / full).abs() < 1e-5, "{earned:?}");
    assert_eq!(earned[0], 0.0);
}

#[test]
fn ten_shared_by_twelve_loses_nothing() {
    let library = library();
    let soldiers = (0..12)
        .map(|i| soldier(&i.to_string(), "human", TroopKind::Warrior))
        .collect();
    let mut roster = Roster::new(soldiers);
    roster.pool = 1000;
    share_evenly(&mut roster, &library);
    let shares: Vec<u32> = roster.soldiers.iter().map(|s| s.experience).collect();
    assert_eq!(shares, [84, 84, 84, 84, 83, 83, 83, 83, 83, 83, 83, 83]);
    assert_eq!(roster.pool, 0);
}

#[test]
fn an_even_share_leaves_out_who_can_take_no_more() {
    let mut top = soldier("Ann", "human", TroopKind::Warrior);
    raise(&mut top, 12);
    let bo = soldier("Bo", "human", TroopKind::Warrior);
    let mut roster = Roster::new(vec![top, bo]);
    roster.pool = 100;
    share_evenly(&mut roster, &library());
    assert_eq!((roster.soldiers[1].experience, roster.pool), (100, 0));
}

#[test]
fn a_level_costs_twice_the_points_of_that_level_and_the_rest_carries() {
    let growth = library().growth;
    let costs: Vec<u32> = (1..=5).map(|l| cost(l, &growth)).collect();
    assert_eq!(costs, [200, 216, 233, 251, 269]);
    assert_eq!(price(1, 12), 3203);
    let mut roster = Roster::new(vec![soldier("Ann", "human", TroopKind::Warrior)]);
    roster.pool = 250;
    give(&mut roster, 0, 250, &library());
    let ann = &roster.soldiers[0];
    assert_eq!((ann.level, ann.experience, roster.pool), (2, 50, 0));
}

#[test]
fn level_twelve_takes_no_more() {
    let library = library();
    let mut ann = soldier("Ann", "human", TroopKind::Warrior);
    raise(&mut ann, 12);
    let mut roster = Roster::new(vec![ann]);
    roster.pool = 500;
    assert_eq!(give(&mut roster, 0, 500, &library), 0);
    share_evenly(&mut roster, &library);
    assert_eq!(roster.pool, 500);
    award(&mut roster, &[1.0], &library);
    let ann = &roster.soldiers[0];
    assert_eq!((ann.level, ann.experience, roster.pool), (12, 0, 600));
}

#[test]
fn a_human_on_auto_with_a_sword_grows_str_and_con_evenly() {
    let mut ann = soldier("Ann", "human", TroopKind::Warrior);
    assert_eq!((ann.attributes.str_, ann.attributes.con), (10, 10));
    raise(&mut ann, 3);
    assert_eq!((ann.attributes.str_, ann.attributes.con), (14, 14));
    assert_eq!(ann.points, 0);
}

#[test]
fn an_elf_on_auto_with_a_bow_gains_three_dex_and_one_con() {
    let base = Abilities::START;
    let mut ela = soldier("Ela", "elf", TroopKind::Archer);
    raise(&mut ela, 2);
    assert_eq!(
        (ela.attributes.dex, ela.attributes.con),
        (base.dex + 3, base.con + 1)
    );
}

#[test]
fn a_reaper_on_auto_picks_reaper_skills_and_with_a_bow_builds_to_what_grew() {
    let mut ann = soldier("Ann", "human", TroopKind::Warrior);
    ann.skills.push("R3".into());
    raise(&mut ann, 5);
    // The pick at 3 is the next tier, 5; the one at 5 has no tier 7 to take.
    assert_eq!(ann.skills, ["R3", "R5"]);
    assert_eq!(ann.picks, 1);

    // Grown 8 STR and 8 CON, no skill of the bow's: Deadeye is nearest.
    let before = ann.attributes;
    equip(&mut ann, TroopKind::Archer);
    raise(&mut ann, 6);
    let gained = |a: Attribute| a.of(&ann.attributes) - a.of(&before);
    assert_eq!(
        (
            gained(Attribute::Str),
            gained(Attribute::Dex),
            gained(Attribute::Con)
        ),
        (0, 3, 1)
    );
    assert_eq!(ann.skills, ["R3", "R5"]);

    // With a skill, its tree counts before the nearer shares do: without one,
    // level 3 would turn to Reaper.
    let mut bo = soldier("Bo", "human", TroopKind::Warrior);
    bo.skills.push("B3".into());
    raise(&mut bo, 3);
    let base = Abilities::START;
    assert_eq!(
        (bo.attributes.str_, bo.attributes.con),
        (base.str_ + 6, base.con + 2)
    );
}

#[test]
fn a_pick_is_the_next_tier_for_the_weapon_in_hand() {
    let library = library();
    let id = |key| library.skills.id(key).unwrap();
    let mut ann = soldier("Ann", "human", TroopKind::Warrior);
    assert!(!pick(&mut ann, id("R3"), &library), "no pick waiting");
    ann.picks = 2;
    assert!(!pick(&mut ann, id("R5"), &library), "tier 5 first");
    equip(&mut ann, TroopKind::Archer);
    assert!(
        !pick(&mut ann, id("R3"), &library),
        "a sword's skill with a bow"
    );
    equip(&mut ann, TroopKind::Warrior);
    assert!(pick(&mut ann, id("R3"), &library));
    assert!(!pick(&mut ann, id("B3"), &library), "tier 3 twice");
    assert!(pick(&mut ann, id("R5"), &library));
    assert_eq!((ann.skills.len(), ann.picks), (2, 0));
}

#[test]
fn only_points_placed_in_this_visit_are_taken_back() {
    let library = library();
    let mut ann = soldier("Ann", "human", TroopKind::Warrior);
    ann.auto = false;
    raise(&mut ann, 2);
    assert!(place(&mut ann, Attribute::Str));
    let visit = ann.clone();
    assert!(!take_back(&mut ann, Attribute::Str, &visit, &library));
    raise(&mut ann, 3);
    // Nature's CON of this visit is not a point to take back.
    assert!(!take_back(&mut ann, Attribute::Con, &visit, &library));
    assert!(place(&mut ann, Attribute::Con));
    assert!(take_back(&mut ann, Attribute::Con, &visit, &library));
    assert!(!take_back(&mut ann, Attribute::Con, &visit, &library));
    assert_eq!(ann.points, 5);
    // Over two levels, nature's CON is still not one to take back.
    let mut bo = soldier("Bo", "human", TroopKind::Warrior);
    bo.auto = false;
    let visit = bo.clone();
    raise(&mut bo, 3);
    assert!(place(&mut bo, Attribute::Con));
    assert!(take_back(&mut bo, Attribute::Con, &visit, &library));
    ann.points = 0;
    assert!(!place(&mut ann, Attribute::Str), "nothing to spend");
}

#[test]
fn waiting_points_are_spent_on_auto() {
    let mut ann = soldier("Ann", "orc", TroopKind::Warrior);
    ann.auto = false;
    raise(&mut ann, 3);
    assert_eq!((ann.points, ann.picks), (2, 1));
    auto_level(&mut ann, &library());
    assert_eq!((ann.points, ann.picks), (0, 0));
    assert_eq!(ann.skills, ["B3"]);
}

#[test]
fn with_nothing_grown_auto_follows_the_share_and_passes_a_full_score() {
    let library = library();
    let mut ela = soldier("Ela", "elf", TroopKind::Archer);
    ela.points = 1;
    let mut full = ela.clone();
    auto_level(&mut ela, &library);
    // Deadeye is first in the file, and DEX first in its tie.
    assert_eq!(ela.attributes.dex, ela.hired.dex + 1);
    (full.hired.dex, full.attributes.dex) = (99, 99);
    auto_level(&mut full, &library);
    assert_eq!((full.attributes.con, full.points), (full.hired.con + 1, 0));
    // Nature stops at the most a file may hold.
    full.attributes.dex = 98;
    raise(&mut full, 2);
    assert_eq!(full.attributes.dex, 99);
    assert!(full.attributes.validate().is_ok());
}

#[test]
fn no_race_can_reach_every_total_another_can() {
    let races = ["human", "elf", "orc"];
    // The most of one attribute each race can hold at the top level.
    let most = |race: &str, attribute: Attribute| {
        let mut one = soldier("Ann", race, TroopKind::Warrior);
        one.auto = false;
        raise(&mut one, 12);
        while place(&mut one, attribute) {}
        attribute.of(&one.attributes)
    };
    for a in races {
        for b in races.into_iter().filter(|&b| b != a) {
            assert!(
                Attribute::ALL.into_iter().any(|x| most(a, x) > most(b, x)),
                "{b} can reach everything {a} can"
            );
        }
    }
}

#[test]
fn the_next_battle_has_each_soldier_as_they_now_are() {
    let library = library();
    let mut ann = soldier("Ann", "human", TroopKind::Warrior);
    ann.skills.push("R3".into());
    raise(&mut ann, 2);
    equip(&mut ann, TroopKind::Archer);
    ann.identity.squad = "Ash Company".into();
    assert_eq!(capacity(&ann), u16::try_from(ann.attributes.cha).unwrap());
    let roster = Roster::new(vec![ann.clone()]);
    let mut written = spawn("Ann", Side::Blue, 1, 0.0);
    written.arrows = Some(3);
    let other = spawn("Foe", Side::Red, 4, 5.0);
    let spawns = muster(&roster, &scenario(vec![other.clone(), written]), &library);
    assert_eq!(spawns[0], other);
    let next = &spawns[1];
    assert_eq!(
        (next.troop, next.level, next.abilities, next.arrows),
        (TroopKind::Archer, 2, Some(ann.attributes), None)
    );
    assert_eq!(next.skills, [library.skills.id("R3").unwrap()]);
    assert_eq!(next.identity, ann.identity);
}
