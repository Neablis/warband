//! Scenario files: what loads, what is refused, and what a seed changes.

use std::path::Path;

use sim::fight::{self, Control, PerSeed};
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::tuning::Tuning;

/// A ten against ten, as someone might write it by hand.
const TEN: &str = r#"(
    version: 1,
    groups: [
        (id: "blue", side: Blue, count: 10, order: Some(Advance), at: (-4.0, 0.0), skill: (0.1, 0.9),
         shape: Line(ranks: 2, spacing: 1.2)),
        (id: "red", side: Red, count: 10, order: Some(Advance), at: (6.0, 0.0), shape: Scatter(spacing: 1.5)),
    ],
    player: Some((group: "blue", slot: 9)),
)"#;

const DRAWN: [[u32; 3]; 3] = [
    [1061692621, 3229614080, 3222903194],
    [1061731533, 3229614080, 3214514586],
    [1045220557, 1082678246, 3221641984],
];

fn refusal(from: &str, to: &str) -> String {
    let text = TEN.replacen(from, to, 1);
    assert_ne!(text, TEN, "`{from}` is not in the file");
    let loaded = ScenarioFile::from_ron(&text).err();
    loaded.unwrap_or_else(|| "it loaded".to_owned())
}

#[test]
fn every_file_in_the_folder_loads() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let files = ScenarioFile::load_folder(Path::new(folder)).expect("the folder reads");
    assert!(files.len() >= 8, "only {} files", files.len());
    let wrong: Vec<_> = files.into_iter().filter_map(Result::err).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_unknown_field_is_refused_by_name() {
    for (from, to) in [
        ("version: 1,", "version: 1, wether: 2,"),
        ("count: 10,", "count: 10, wether: 2,"),
        ("spacing: 1.5", "spacing: 1.5, wether: 2"),
    ] {
        let why = refusal(from, to);
        assert!(why.contains("wether"), "{why}");
    }
}

#[test]
fn what_is_not_built_is_refused_by_name() {
    for (from, to, named) in [
        ("version: 1,", "version: 1, terrain: Hill,", "terrain: Hill"),
        ("count: 10,", "count: 10, class: Cleric,", "Cleric"),
        ("count: 10,", "count: 10, gear: [\"axe\"],", "gear, not yet"),
        (
            "count: 10,",
            "count: 10, skills: [\"rally\"],",
            "unknown skill rally",
        ),
        ("version: 1,", "version: 2,", "version is 2"),
        (
            "version: 1,",
            "version: 1, objective: Eliminate,",
            "Eliminate",
        ),
        (
            "version: 1,",
            "version: 1, player_policy: Ai(0.5),",
            "player_policy, not yet",
        ),
    ] {
        let why = refusal(from, to);
        assert!(why.contains(named), "no `{named}` in {why}");
    }
}

#[test]
fn overlapping_bodies_are_refused_by_name() {
    for (from, to) in [
        // One group on top of the other.
        ("at: (6.0, 0.0)", "at: (-4.0, 0.0)"),
        // Its own ranks too close.
        ("spacing: 1.2", "spacing: 0.5"),
        ("Line(ranks: 2, spacing: 1.2)", "Ring(radius: 0.5)"),
    ] {
        let why = refusal(from, to);
        assert!(why.contains("overlap"), "{to}: {why}");
    }
    // As written Red's nearest is 0.9 m from Blue's front, more than a body's
    // 0.7, but each may be moved 0.4 m.
    let why = refusal("at: (6.0, 0.0)", "at: (-1.6, 0.0)");
    assert!(why.contains("overlap"), "{why}");
}

#[test]
fn a_player_slot_past_the_end_is_refused_by_name() {
    let why = refusal("slot: 9", "slot: 10");
    assert!(why.contains("player: slot 10"), "{why}");
    let why = refusal("group: \"blue\"", "group: \"green\"");
    assert!(why.contains("player: there is no group `green`"), "{why}");
}

#[test]
fn numbers_out_of_range_are_refused() {
    for (from, to, named) in [
        ("count: 10,", "count: 0,", "count is 0"),
        ("count: 10,", "count: 10, levels: [],", "levels is empty"),
        ("count: 10,", "count: 10, levels: [0],", "level 0"),
        ("skill: (0.1, 0.9)", "skill: (0.9, 0.1)", "skill (0.9, 0.1)"),
        (
            "count: 10,",
            "count: 10, except: [(slot: 10, level: 2, skill: (0.5, 0.5))],",
            "slot 10 is past the end",
        ),
        (
            "id: \"red\"",
            "id: \"blue\"",
            "two groups are called `blue`",
        ),
        ("ranks: 2", "ranks: 0", "ranks is 0"),
    ] {
        let why = refusal(from, to);
        assert!(why.contains(named), "no `{named}` in {why}");
    }
}

#[test]
fn the_seed_draws_each_fighters_skill_and_place() {
    let file = ScenarioFile::from_ron(TEN).expect("it loads");
    let (one, two) = (file.expand(1), file.expand(2));
    assert_eq!(one, file.expand(1), "the same seed gave another fight");
    assert_eq!(one.spawns.len(), 20);
    assert_eq!(one.player, Some(9));
    let skills: Vec<f32> = one.spawns.iter().take(10).map(|s| s.ai_skill).collect();
    assert!(skills.iter().all(|s| (0.1..0.9).contains(s)), "{skills:?}");
    assert!(
        skills.windows(2).any(|w| (w[0] - w[1]).abs() > 0.01),
        "one draw for all: {skills:?}"
    );
    assert_ne!(
        one.spawns[0].ai_skill.to_bits(),
        two.spawns[0].ai_skill.to_bits()
    );
    // Blue is in a line and does not move; Red is scattered.
    assert_eq!(one.spawns[0].pos, two.spawns[0].pos);
    assert_ne!(one.spawns[10].pos, two.spawns[10].pos);
    for (i, a) in one.spawns.iter().enumerate() {
        for b in one.spawns.iter().skip(i + 1) {
            assert!(a.pos.distance(b.pos) >= 0.69, "{} and {}", a.pos, b.pos);
        }
    }
}

/// Each formation from its front: Blue's ranks go towards -x, Red's towards +x.
#[test]
fn formations_stand_where_they_say() {
    let at = |side: &str, count: u16, shape: &str| {
        let other = if side == "Blue" { "Red" } else { "Blue" };
        let text = format!(
            "(version: 1, groups: [(id: \"a\", side: {side}, count: {count}, at: (1.0, 2.0), \
             shape: {shape}), (id: \"far\", side: {other}, count: 1, at: (50.0, 50.0))])"
        );
        let file = ScenarioFile::from_ron(&text).expect("it loads");
        let spawns = file.expand(0).spawns;
        spawns
            .iter()
            .take(usize::from(count))
            .map(|s| (format!("{:.2}", s.pos.x), format!("{:.2}", s.pos.y)))
            .map(|(x, y)| format!("{x},{y}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let line = "Line(ranks: 2, spacing: 2.0)";
    assert_eq!(
        at("Blue", 4, line),
        "1.00,1.00 1.00,3.00 -1.00,1.00 -1.00,3.00"
    );
    assert_eq!(
        at("Red", 4, line),
        "1.00,1.00 1.00,3.00 3.00,1.00 3.00,3.00"
    );
    assert_eq!(
        at("Blue", 4, "Column(files: 3, spacing: 2.0)"),
        "1.00,0.00 1.00,2.00 1.00,4.00 -1.00,0.00"
    );
    assert_eq!(
        at("Red", 4, "Wedge(spacing: 2.0)"),
        "1.00,2.00 3.00,1.00 3.00,3.00 5.00,0.00"
    );
    assert_eq!(
        at("Blue", 4, "Ring(radius: 2.0)"),
        "3.00,2.00 1.00,4.00 -1.00,2.00 1.00,0.00"
    );
    // Five to a side of three, a whole body apart, so that chance moves none.
    assert_eq!(
        at("Blue", 5, "Scatter(spacing: 0.7)"),
        "1.35,1.30 1.35,2.00 1.35,2.70 0.65,1.30 0.65,2.00"
    );
    assert_eq!(
        at("Blue", 4, "Scatter(spacing: 0.7)"),
        "1.35,1.65 1.35,2.35 0.65,1.65 0.65,2.35"
    );
}

/// Touching is as close as two may stand, and is allowed.
#[test]
fn bodies_that_only_touch_load() {
    let text = TEN.replacen("spacing: 1.2", "spacing: 0.7", 1);
    assert_eq!(ScenarioFile::from_ron(&text).err(), None);
}

#[test]
fn many_fights_expand_the_file_for_each_seed() {
    let file = ScenarioFile::from_ron(TEN).expect("it loads");
    let tuning = Tuning::default();
    let mut wins = [0, 0];
    // 40 seeds: at 30 the two win counts coincide with the ground rules
    // on, and the last assertion would prove nothing.
    for seed in 1..=40 {
        let result = fight::run(&*file.per_seed(seed), &tuning, seed, fight::MAX_STEPS, None);
        assert_eq!(file.per_seed(seed).into_owned(), file.expand(seed));
        wins[usize::from(result.winner == Some(Side::Red))] += u32::from(result.winner.is_some());
    }
    assert_eq!(
        fight::run_many(&file, &tuning, 1, 40, &Control::default()).wins,
        wins
    );
    let once = fight::run_many(&file.expand(1), &tuning, 1, 40, &Control::default());
    assert_ne!(once.wins, wins, "expanding once would pass this test too");
}

/// A seed goes on naming the same fight: these are what seed 1 drew when the
/// draws were written. A change to them breaks every seed anyone has noted down.
#[test]
fn a_seed_keeps_its_draws() {
    let file = ScenarioFile::from_ron(TEN).expect("it loads");
    let spawns = file.expand(1).spawns;
    let got = [0, 1, 10].map(|i: usize| {
        let s = &spawns[i];
        [s.ai_skill, s.pos.x, s.pos.y].map(f32::to_bits)
    });
    assert_eq!(got, DRAWN, "{got:?}");
}

#[test]
fn a_file_written_out_reads_back() {
    let file = ScenarioFile::from_ron(TEN).expect("it loads");
    assert_eq!(ScenarioFile::from_ron(&file.to_ron()), Ok(file));
}

#[test]
fn a_side_with_nobody_on_it_is_refused_by_name() {
    for (from, to, named) in [
        ("side: Red", "side: Blue", "nobody on the Red side"),
        ("side: Blue", "side: Red", "nobody on the Blue side"),
    ] {
        let why = refusal(from, to);
        assert!(why.contains(named), "no `{named}` in {why}");
    }
}

#[test]
fn a_scenario_that_cannot_be_found_says_which() {
    let missing = Path::new("no-such-folder");
    let why = ScenarioFile::find(missing, "duel").expect_err("there is no folder");
    assert!(why.contains("no scenario `duel`"), "{why}");
    assert!(why.contains("no-such-folder"), "{why}");
    assert!(why.contains("--scenarios"), "{why}");
    let why = ScenarioFile::find(missing, "typo/duel.ron").expect_err("there is no file");
    assert!(why.starts_with("typo/duel.ron: "), "{why}");
}

#[test]
fn saving_what_would_not_load_is_refused_and_the_old_file_stays() {
    let folder = std::env::temp_dir().join(format!("warband-save-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = folder.join("ten.ron");
    let old = format!("// Ten a side.\n{TEN}");
    std::fs::write(&path, &old).expect("the old file");
    let mut file = ScenarioFile::load(&path).expect("it loads");
    // Both sides in one place.
    file.groups[1].at = file.groups[0].at;
    let why = file
        .save(&folder)
        .expect_err("overlapping bodies were saved");
    assert!(why.contains("bodies overlap"), "{why}");
    assert_eq!(std::fs::read_to_string(&path).expect("still there"), old);

    let mut file = ScenarioFile::load(&path).expect("it loads");
    file.groups[0].count = 4;
    file.groups[0].skill = (0.3, 0.4);
    file.player = None;
    file.save(&folder).expect("a good one saves");
    assert_eq!(ScenarioFile::load(&path).expect("it loads again"), file);
    let written = std::fs::read_to_string(&path).expect("written");
    assert!(written.starts_with("// Ten a side.\n("), "{written}");

    "ten-v_ten2".clone_into(&mut file.name);
    file.save(&folder).expect("an ordinary name is refused");

    for name in ["", "../up", "a b", ".hidden"] {
        file.name = name.to_owned();
        let why = file.save(&folder).expect_err("a bad name was saved");
        assert!(why.contains("letters, digits"), "{why}");
    }
    std::fs::remove_dir_all(&folder).expect("tidy");
}
