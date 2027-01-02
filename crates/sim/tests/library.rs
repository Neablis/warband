//! The skill book and the growth rows: what loads, what is refused, and that the
//! bow's rows hold the numbers the skills had as code.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use sim::library::{
    BowNumber, Change, Effect, Growth, Hold, Library, LiveSheet, NextBlow, Points, SkillBook,
    SkillId, Stage,
};
use sim::scenario::Scenario;
use sim::scenario_file::ScenarioFile;
use sim::skills::{ArcherProfile, profile};
use sim::soldier::{Identity, Roster, Soldier};
use sim::stats::class_base;
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const SKILLS_FILE: &str = include_str!("../../../content/skills.ron");
const GROWTH_FILE: &str = include_str!("../../../content/growth.ron");

#[test]
fn the_shipped_files_load() {
    let library = Library::from_ron(SKILLS_FILE, GROWTH_FILE).unwrap();
    assert_eq!(*Library::shipped(), library);
}

/// Key, shown name, tier, worth and tree, as the skills were written in code.
const BOWS_SIX: [(&str, &str, u8, f32, &str); 6] = [
    ("SteadyHands", "Steady Hands", 3, 1.08, "Deadeye"),
    ("QuickFingers", "Quick Fingers", 3, 1.08, "Skirmisher"),
    ("PiercingShot", "Piercing Shot", 5, 1.12, "Deadeye"),
    ("MovingDraw", "Moving Draw", 5, 1.12, "Skirmisher"),
    ("Patience", "Patience", 7, 1.15, "Deadeye"),
    ("Rhythm", "Rhythm", 7, 1.15, "Skirmisher"),
];

#[test]
fn the_bows_six_are_first_and_hold_their_rows() {
    let library = Library::shipped();
    let rows: Vec<_> = library.skills.skills().take(BOWS_SIX.len()).collect();
    assert_eq!(rows.len(), BOWS_SIX.len());
    for ((id, row), (key, name, tier, worth, tree)) in rows.into_iter().zip(BOWS_SIX) {
        assert_eq!(row.key, key);
        assert_eq!(library.skills.id(&row.key), Some(id));
        assert_eq!(row.name, name);
        assert_eq!(row.tier, tier, "{key}");
        assert_eq!(row.worth.to_bits(), worth.to_bits(), "{key}");
        assert_eq!(row.tree, tree, "{key}");
        assert_eq!(row.stage, Stage::Experimental, "{key}");
    }
}

/// An archer of level 7 with these skills.
fn bow(keys: &[&str]) -> ArcherProfile {
    let book = &Library::shipped().skills;
    let ids: Vec<SkillId> = keys.iter().filter_map(|key| book.id(key)).collect();
    assert_eq!(ids.len(), keys.len(), "{keys:?}");
    profile(book, &ids, 7, TroopKind::Archer)
}

/// The plain archer's numbers with the book's effects for `keys` applied in order,
/// as `[draw, recover, damage, floor, drain, move, arrows, pierce, refund, spread,
/// scatter, sweep]`.
fn from_book(keys: &[&str]) -> [f32; 12] {
    let mut numbers = of(&bow(&[]));
    let library = Library::shipped();
    for key in keys {
        let id = library.skills.id(key);
        let effects = id.and_then(|id| library.skills.get(id)).map(|s| &s.effects);
        for effect in effects.into_iter().flatten() {
            if let Effect::Always(Change::Bow(number, op)) = effect {
                let at = match number {
                    BowNumber::Draw => 0,
                    BowNumber::Recover => 1,
                    BowNumber::FullDamage => 2,
                    BowNumber::PartialFloor => 3,
                    BowNumber::HoldDrain => 4,
                    BowNumber::MoveShare => 5,
                    BowNumber::Arrows => 6,
                    BowNumber::Pierce => 7,
                    BowNumber::StaminaRefund => 8,
                    BowNumber::Spread => 9,
                    BowNumber::ArcScatter => 10,
                    BowNumber::ArcSweep => 11,
                };
                numbers[at] = op.apply(numbers[at]);
            }
        }
    }
    numbers
}

fn of(p: &ArcherProfile) -> [f32; 12] {
    [
        f32::from(p.draw_steps),
        f32::from(p.recover_steps),
        p.full_damage_mult,
        p.partial_floor,
        p.hold_drain_per_step,
        p.move_draw_share,
        f32::from(p.arrows),
        p.pierce_share,
        p.stamina_refund_on_hit,
        p.spread_mult,
        p.arc_scatter_mult,
        f32::from(p.arc_sweep_steps),
    ]
}

/// Each skill alone, as code made it, in the order of [`of`].
#[test]
fn each_bow_skill_makes_the_numbers_it_made_as_code() {
    #[rustfmt::skip]
    let numbers: [[f32; 12]; 6] = [
        [72.0, 75.0, 1.0, 0.35, 0.077, 0.18, 20.0, 0.0, 0.0, 0.18, 0.45, 165.0],
        [52.0, 46.0, 0.58, 0.68, 0.22, 0.18, 20.0, 0.0, 0.0, 1.0, 1.15, 105.0],
        [78.0, 75.0, 1.65, 0.35, 0.22, 0.08, 12.0, 0.55, 0.0, 1.0, 1.0, 150.0],
        [42.0, 30.0, 0.82, 0.35, 0.22, 0.78, 20.0, 0.0, 0.0, 1.0, 1.0, 90.0],
        [75.0, 58.0, 1.9, 0.35, 0.099, 0.18, 8.0, 0.0, 0.0, 1.0, 0.7, 180.0],
        [75.0, 34.0, 0.9, 0.35, 0.22, 0.18, 40.0, 0.0, 9.0, 1.0, 1.0, 150.0],
    ];
    for ((key, ..), expected) in BOWS_SIX.into_iter().zip(numbers) {
        assert_eq!(of(&bow(&[key])), expected, "{key}");
        assert_eq!(from_book(&[key]), expected, "{key}");
    }
}

#[test]
fn the_mixing_numbers_are_the_books() {
    let mixing = Library::shipped().skills.mixing;

    let mixed = bow(&["SteadyHands", "MovingDraw"]);
    let mut expected = from_book(&["SteadyHands", "MovingDraw"]);
    expected[1] = (expected[1] * mixing.refire).trunc();
    expected[2] *= mixing.damage;
    assert_eq!(of(&mixed), expected);
    assert_eq!(mixed.synergy.to_bits(), mixing.synergy.to_bits());

    let focused = ["SteadyHands", "PiercingShot", "Patience"];
    let mut expected = from_book(&focused);
    expected[2] *= 1.0 + mixing.focus * 2.0;
    assert_eq!(of(&bow(&focused)), expected);
}

#[test]
fn the_bow_trees_hold_a_draw_as_the_ai_did() {
    let library = Library::shipped();
    let hold = |tree: &str| library.skills.tree(tree).map(|t| t.hold);
    let (times, over, plus) = (1, 1, 4);
    assert_eq!(hold("Deadeye"), Some(Hold { times, over, plus }));
    let (times, over, plus) = (3, 5, 0);
    assert_eq!(hold("Skirmisher"), Some(Hold { times, over, plus }));
    assert_eq!(
        bow(&["SteadyHands"]).hold,
        Hold {
            times: 1,
            over: 1,
            plus: 4
        }
    );
    assert_eq!(bow(&[]).hold, Hold::default());
    assert_eq!(bow(&["SteadyHands", "MovingDraw"]).hold, Hold::default());
}

fn hashed(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// The fieldless enum the skills used to be: the golden hashes were taken with
/// its hash.
#[derive(Debug, Hash)]
enum Old {
    SteadyHands,
    QuickFingers,
    PiercingShot,
    MovingDraw,
    Patience,
    Rhythm,
}

#[test]
fn a_skill_id_hashes_as_the_old_enum_did() {
    let library = Library::shipped();
    let ids: Vec<SkillId> = library.skills.skills().map(|(id, _)| id).take(6).collect();
    let old = [
        Old::SteadyHands,
        Old::QuickFingers,
        Old::PiercingShot,
        Old::MovingDraw,
        Old::Patience,
        Old::Rhythm,
    ];
    for (id, skill) in ids.iter().zip(&old) {
        assert_eq!(hashed(id), hashed(skill), "{skill:?}");
    }
    assert_eq!(hashed(&ids), hashed(&old.into_iter().collect::<Vec<_>>()));
}

const TREE: &str = r#"(key: "T", name: "T", gear: None)"#;

fn row(key: &str, tree: &str, tier: u8, worth: &str, effects: &str) -> String {
    format!(
        r#"(key: "{key}", name: "n", text: "t", tree: "{tree}", tier: {tier},
            stage: Experimental, worth: {worth}, effects: [{effects}])"#
    )
}

fn refusal(rows: &[String]) -> String {
    let text = format!(
        "(trees: [{TREE}], skills: [{}], mixing: (synergy: 1, damage: 1, refire: 1, focus: 0))",
        rows.join(",")
    );
    SkillBook::from_ron(&text).err().unwrap_or_default()
}

const FINE: &str = "Always(Immune(Shove))";

#[test]
fn a_good_row_is_not_refused() {
    assert_eq!(refusal(&[row("good", "T", 3, "1", FINE)]), "");
}

#[test]
fn a_key_used_twice_is_refused() {
    let why = refusal(&[
        row("twin", "T", 3, "1", FINE),
        row("twin", "T", 5, "1", FINE),
    ]);
    assert!(why.contains("two skills have the key `twin`"), "{why}");
}

#[test]
fn an_unknown_tree_is_refused() {
    let why = refusal(&[row("lost", "Nowhere", 3, "1", FINE)]);
    assert!(
        why.contains("skill `lost`: unknown tree `Nowhere`"),
        "{why}"
    );
}

#[test]
fn two_skills_in_one_tree_and_tier_are_refused() {
    let why = refusal(&[
        row("first", "T", 5, "1", FINE),
        row("second", "T", 5, "1", FINE),
    ]);
    assert!(why.contains("skill `second`"), "{why}");
    assert!(why.contains("already has `first` at tier 5"), "{why}");
}

#[test]
fn a_tier_that_is_not_a_pick_is_refused() {
    let why = refusal(&[row("early", "T", 4, "1", FINE)]);
    assert!(why.contains("skill `early`: tier 4"), "{why}");
}

#[test]
fn a_number_that_is_not_finite_is_refused() {
    let rows = [
        ("inf", FINE),
        ("1", "Always(Bow(Draw, Set(NaN)))"),
        ("1", "Always(Live(GuardWalk, inf))"),
        ("1", "Always(Gain(Stamina, NaN))"),
        ("1", "Always(NextBlow((guard: inf, within: 1)))"),
        ("1", "Always(GuardCannotBreak(stamina_per_guard: NaN))"),
        ("1", "When(HealthBelow(NaN), Me, Immune(Shove), Every)"),
        ("1", "Always(Stat((field: MaxHealth, add: inf)))"),
    ];
    for (worth, effect) in rows {
        let why = refusal(&[row("wild", "T", 3, worth, effect)]);
        assert!(why.contains("skill `wild`"), "{effect}: {why}");
    }
}

#[test]
fn an_empty_effect_list_is_refused() {
    let why = refusal(&[row("idle", "T", 3, "1", "")]);
    assert!(
        why.contains("skill `idle`: the effect list is empty"),
        "{why}"
    );
}

#[test]
fn the_three_effect_shapes_load() {
    let effects = "While(StillBehindGuard(60), Me, Immune(HeavyStagger)),
        While(FriendBehind, FriendsBehind, Live(ArrowTaken, 0.5)),
        When(MyBlowBlocked(Quick), Me, NextBlow((guard: 1.5, within: 120)), Every),
        When(Felled, Me, Gain(Stamina, 15), InARow(times: 3, quiet: 300)),
        When(IBlocked(Heavy), Me, NextBlow((pin: Some(90), within: 60)), Once(lasts: 0))";
    assert_eq!(refusal(&[row("all", "T", 3, "1", effects)]), "");
}

#[test]
fn a_next_blow_that_says_nothing_changes_nothing() {
    let text = SKILLS_FILE.replace(
        "Always(Bow(HoldDrain, Times(0.35))),",
        "Always(NextBlow((within: 60))),",
    );
    let book = SkillBook::from_ron(&text).unwrap();
    let first = book.skills().next().and_then(|(_, s)| s.effects.first());
    let neutral = NextBlow {
        guard: 1.0,
        windup: 1.0,
        pin: None,
        within: 60,
    };
    assert_eq!(first, Some(&Effect::Always(Change::NextBlow(neutral))));
}

#[test]
fn each_build_has_a_tree_for_its_gear() {
    let trees = Library::shipped().skills.trees().to_vec();
    let gear: Vec<_> = trees.iter().map(|t| (&*t.key, t.gear)).collect();
    let (sword, shield, bow) = (TroopKind::Warrior, TroopKind::Shield, TroopKind::Archer);
    assert_eq!(
        gear,
        [
            ("Reaper", Some(sword)),
            ("Breaker", Some(sword)),
            ("Wall", Some(shield)),
            ("Protector", Some(shield)),
            ("Deadeye", Some(bow)),
            ("Skirmisher", Some(bow)),
        ]
    );
}

#[test]
fn more_skills_than_an_id_can_count_are_refused() {
    let rows = vec![row("many", "T", 3, "1", FINE); usize::from(u16::MAX) + 1];
    let why = refusal(&rows);
    assert!(why.contains("too many skills"), "{why}");
    // One fewer gets past the count, to the next thing wrong with these rows.
    let why = refusal(&rows[1..]);
    assert!(why.contains("two skills have the key"), "{why}");
}

#[test]
fn an_experience_rule_that_cannot_work_is_refused() {
    for (old, new) in [
        ("cost_per_worth: 2.0", "cost_per_worth: 0.0"),
        ("earner_share: 0.5", "earner_share: 1.5"),
        ("top_level: 12", "top_level: 0"),
    ] {
        let why = Growth::from_ron(&GROWTH_FILE.replace(old, new)).err();
        let why = why.unwrap_or_default();
        assert!(why.starts_with("growth: experience:"), "{new}: {why}");
    }
}

#[test]
fn a_race_that_does_not_total_four_is_refused() {
    for (placed, total) in [(4, 5), (2, 3)] {
        let text = GROWTH_FILE.replace(
            "nature: (con: 1), placed: 3",
            &format!("nature: (con: 1), placed: {placed}"),
        );
        let why = Growth::from_ron(&text).unwrap_err();
        let expected = format!("race `human`: natural and placed points total {total}");
        assert!(why.contains(&expected), "{why}");
    }
}

#[test]
fn a_build_for_a_tree_the_book_lacks_is_refused() {
    let growth = GROWTH_FILE.replace("tree: \"Wall\"", "tree: \"Fence\"");
    let why = Library::from_ron(SKILLS_FILE, &growth).unwrap_err();
    assert!(why.contains("unknown tree `Fence`"), "{why}");
}

#[test]
fn a_build_that_does_not_share_four_points_is_refused() {
    let growth = GROWTH_FILE.replace("(dex: 3, con: 1)", "(dex: 3)");
    let why = Growth::from_ron(&growth).unwrap_err();
    assert!(why.contains("build `Skirmisher`: shares total 3"), "{why}");
}

#[test]
fn growth_holds_the_plans_races_and_builds() {
    let growth = &Library::shipped().growth;
    let points = |str_, dex, con, cha| Points {
        str_,
        dex,
        con,
        cha,
        ..Points::default()
    };
    for (key, nature, placed) in [
        ("human", points(0, 0, 1, 0), 3),
        ("elf", points(0, 3, 0, 0), 1),
        ("orc", points(3, 0, 0, 0), 1),
    ] {
        let race = growth.race(key).unwrap();
        assert_eq!((race.nature, race.placed), (nature, placed), "{key}");
    }
    let builds: Vec<_> = growth.builds.iter().map(|b| (&*b.tree, b.share)).collect();
    assert_eq!(
        builds,
        [
            ("Reaper", points(2, 0, 2, 0)),
            ("Breaker", points(3, 0, 1, 0)),
            ("Wall", points(1, 0, 3, 0)),
            ("Protector", points(1, 0, 2, 1)),
            ("Deadeye", points(0, 2, 2, 0)),
            ("Skirmisher", points(0, 3, 1, 0)),
        ]
    );
}

#[test]
fn a_saved_tuning_leaves_the_library_out_and_loads_with_it() {
    let mut tuning = Tuning::default();
    let text = tuning.to_ron();
    assert!(!text.contains("library"));
    let loaded = Tuning::from_ron(&text).unwrap();
    assert_eq!(loaded.library, tuning.library);
    // A book of its own is not saved: a loaded tuning has the shipped one.
    Arc::make_mut(&mut tuning.library).skills.mixing.focus = 0.5;
    let loaded = Tuning::from_ron(&tuning.to_ron()).unwrap();
    assert_eq!(loaded.library, Library::shipped());
}

const NAMED: &str = r#"(version: 1, groups: [
    (id: "a", side: Blue, count: 2, at: (-5.0, 0.0), squad: Some("Ash Company"),
     race: Some("elf"), names: ["Edda"]),
    (id: "b", side: Red, count: 1, at: (5.0, 0.0)),
])"#;

#[test]
fn a_groups_squad_race_and_names_reach_its_spawns() {
    let file = ScenarioFile::from_ron(NAMED).unwrap();
    let ids: Vec<Identity> = file
        .expand(1)
        .spawns
        .into_iter()
        .map(|s| s.identity)
        .collect();
    let elf = |name: &str| Identity {
        name: name.to_owned(),
        race: "elf".to_owned(),
        squad: "Ash Company".to_owned(),
    };
    assert_eq!(ids, [elf("Edda"), elf(""), Identity::default()]);
    assert_eq!(ScenarioFile::from_ron(&file.to_ron()).unwrap(), file);
}

#[test]
fn more_names_than_fighters_is_refused() {
    let text = NAMED.replace(r#"["Edda"]"#, r#"["Edda", "Wat", "Joan"]"#);
    let why = ScenarioFile::from_ron(&text).unwrap_err();
    assert!(why.contains("group `a`: there are more names"), "{why}");
    let text = NAMED.replace(r#"["Edda"]"#, r#"["Edda", "Wat"]"#);
    assert!(ScenarioFile::from_ron(&text).is_ok());
}

#[test]
fn a_written_scenario_keeps_who_each_spawn_is() {
    let scenario = ScenarioFile::from_ron(NAMED).unwrap().expand(1);
    let text = ron::to_string(&scenario).unwrap();
    assert_eq!(ron::from_str::<Scenario>(&text).unwrap(), scenario);
}

#[test]
fn a_fighter_keeps_who_it_is_and_the_state_hash_does_not_see_it() {
    let scenario = ScenarioFile::from_ron(NAMED).unwrap().expand(1);
    let named = World::new(&scenario, Tuning::default(), 1);
    assert_eq!(named.fighters[0].identity, scenario.spawns[0].identity);
    assert_eq!(named.fighters[0].live, LiveSheet::default());
    let mut nobody = scenario;
    for spawn in &mut nobody.spawns {
        spawn.identity = Identity::default();
    }
    let unnamed = World::new(&nobody, Tuning::default(), 1);
    assert_eq!(named.state_hash(), unnamed.state_hash());
}

#[test]
fn whatever_a_skill_changes_mid_fight_changes_the_state_hash() {
    let scenario = ScenarioFile::from_ron(NAMED).unwrap().expand(1);
    let mut world = World::new(&scenario, Tuning::default(), 1);
    let blow = NextBlow {
        guard: 1.5,
        windup: 1.0,
        pin: None,
        within: 60,
    };
    let changes: [fn(&mut LiveSheet); 10] = [
        |_| {},
        |l| l.arrow_taken = 0.5,
        |l| l.arrow_taken = 0.25,
        |l| l.guard_regen = 2.0,
        |l| l.guard_walk = 1.5,
        |l| l.stamina_regen = 2.0,
        |l| l.no_heavy_stagger = true,
        |l| l.no_shove = true,
        |l| l.guard_to_stamina = Some(1.0),
        |l| l.guard_to_stamina = Some(2.0),
    ];
    let mut sheets: Vec<LiveSheet> = changes
        .iter()
        .map(|change| {
            let mut sheet = LiveSheet::default();
            change(&mut sheet);
            sheet
        })
        .collect();
    // Each differs from the first in one field of the blow.
    let blows = [
        blow,
        NextBlow { guard: 2.0, ..blow },
        NextBlow {
            windup: 0.5,
            ..blow
        },
        NextBlow {
            pin: Some(30),
            ..blow
        },
        NextBlow {
            pin: Some(90),
            ..blow
        },
        NextBlow { within: 59, ..blow },
    ];
    sheets.extend(blows.map(|b| LiveSheet {
        next_blow: Some(b),
        ..LiveSheet::default()
    }));
    let hashes: Vec<u64> = sheets
        .iter()
        .map(|&sheet| {
            world.fighters[0].live = sheet;
            world.state_hash()
        })
        .collect();
    for (at, (sheet, hash)) in sheets.iter().zip(&hashes).enumerate() {
        for (other, earlier) in sheets.iter().zip(&hashes).take(at) {
            assert_ne!(hash, earlier, "{sheet:?} hashes as {other:?}");
        }
    }
}

#[test]
fn a_new_roster_has_an_empty_pool() {
    assert_eq!(Roster::new(Vec::new()).pool, 0);
}

#[test]
fn a_soldiers_skills_survive_a_row_leaving_the_book() {
    let soldier = Soldier {
        identity: Identity::default(),
        level: 5,
        experience: 0,
        hired: class_base(TroopKind::Archer),
        attributes: class_base(TroopKind::Archer),
        skills: vec!["PiercingShot".to_owned()],
        kit: TroopKind::Archer,
        auto: false,
        points: 0,
        picks: 0,
    };
    // A reload with the row above it taken out.
    let (start, end) = (
        SKILLS_FILE.find("key: \"QuickFingers\"").unwrap(),
        SKILLS_FILE.find("key: \"PiercingShot\"").unwrap(),
    );
    let (start, end) = (
        SKILLS_FILE[..start].rfind('(').unwrap(),
        SKILLS_FILE[..end].rfind('(').unwrap(),
    );
    let reloaded = SkillBook::from_ron(&SKILLS_FILE.replace(&SKILLS_FILE[start..end], "")).unwrap();
    assert_eq!(reloaded.id("QuickFingers"), None);
    let kept: Vec<_> = soldier
        .skills
        .iter()
        .map(|key| reloaded.id(key).and_then(|id| reloaded.get(id)))
        .map(|row| row.map(|s| s.name.as_str()))
        .collect();
    assert_eq!(kept, [Some("Piercing Shot")]);
}
