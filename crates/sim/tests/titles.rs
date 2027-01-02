//! What a soldier is called.

use sim::library::Library;
use sim::soldier::{Identity, Soldier};
use sim::stats::class_base;
use sim::titles::title;
use sim::troops::TroopKind;

const GROWTH: &str = include_str!("../../../content/growth.ron");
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
        (key: "R3", name: "R3", tree: "Reaper", tier: 3, stage: Experimental, worth: 1.0,
         text: "", effects: [Always(Gain(Stamina, 1.0))]),
        (key: "B3", name: "B3", tree: "Breaker", tier: 3, stage: Experimental, worth: 1.0,
         text: "", effects: [Always(Gain(Stamina, 1.0))]),
        (key: "B5", name: "B5", tree: "Breaker", tier: 5, stage: Experimental, worth: 1.0,
         text: "", effects: [Always(Gain(Stamina, 1.0))]),
    ],
    mixing: (synergy: 1.0, damage: 1.0, refire: 1.0, focus: 0.0),
)"#;

#[expect(clippy::unwrap_used, reason = "a test helper")]
fn called(str_: i16, con: i16, skills: &[&str], kit: TroopKind) -> String {
    let library = Library::from_ron(BOOK, GROWTH).unwrap();
    let hired = class_base(TroopKind::Warrior);
    let mut attributes = hired;
    attributes.str_ += str_;
    attributes.con += con;
    let soldier = Soldier {
        identity: Identity::default(),
        level: 1,
        experience: 0,
        hired,
        attributes,
        skills: skills.iter().map(|s| (*s).to_owned()).collect(),
        kit,
        auto: true,
        points: 0,
        picks: 0,
    };
    title(&soldier, &library)
}

#[test]
fn a_title_is_what_grew_most_and_the_skills_that_work_now() {
    use TroopKind::{Archer, Shield, Warrior};
    assert_eq!(called(6, 0, &["R3"], Warrior), "Mighty Reaper");
    assert_eq!(called(6, 0, &["R3"], Archer), "Mighty Bowhand");
    assert_eq!(called(0, 6, &[], Shield), "Stout Shieldbearer");
    assert_eq!(called(6, 0, &[], Warrior), "Mighty Swordhand");
    // Most skills, not first in the file.
    assert_eq!(called(6, 0, &["R3", "B3", "B5"], Warrior), "Mighty Breaker");
}

#[test]
fn an_attribute_earns_its_word_at_six_and_alone() {
    let warrior = TroopKind::Warrior;
    assert_eq!(called(5, 0, &[], warrior), "Recruit");
    assert_eq!(called(6, 6, &[], warrior), "Recruit");
    assert_eq!(called(6, 6, &["R3"], warrior), "Reaper");
    assert_eq!(called(7, 6, &[], warrior), "Mighty Swordhand");
}
