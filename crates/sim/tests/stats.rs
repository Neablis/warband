//! Character stats: D&D proxies boxed over derived numbers, gear modifiers,
//! melee splash and archer multishot. Defaults must be today's fight exactly.

use glam::{Vec2, vec2};
use sim::command::{Command, orders};
use sim::fighter::{FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::stats::{Abilities, StatField, StatModifier, class_base, derive, sheet_lines};
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, kind: TroopKind, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.2,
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

fn world(spawns: Vec<Spawn>, tuning: Tuning) -> World {
    let scenario = Scenario {
        name: "stats".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, tuning, 7)
}

#[test]
fn class_base_abilities_are_neutral_and_reproduce_current_numbers() {
    let tuning = Tuning::default();
    for kind in TroopKind::ALL {
        let base = class_base(kind);
        let d = derive(kind, 1, 0.2, &[], base, &[], &tuning);
        let row = tuning.class(kind);
        assert_eq!(d.max_health, row.health, "{kind:?} health");
        assert_eq!(d.max_guard, row.guard, "{kind:?} guard");
        assert_eq!(d.max_stamina, tuning.max_stamina, "{kind:?} stamina");
        assert_eq!(d.walk_speed, row.walk_speed, "{kind:?} walk");
        assert_eq!(d.guard_arc_deg, row.guard_arc_deg, "{kind:?} arc");
        assert_eq!(d.quick_health_damage, row.quick_health, "{kind:?} quick");
        assert_eq!(
            d.quick_guard_damage, row.quick_guard,
            "{kind:?} quick guard"
        );
        assert_eq!(d.quick_windup, tuning.quick.windup);
        assert_eq!(d.quick_recovery, tuning.quick.recovery);
        assert_eq!(d.heavy_windup, tuning.heavy.windup);
        assert_eq!(d.heavy_recovery, tuning.heavy.recovery);
        // Splash defaults are the old behaviour: heavy hits three at full
        // damage, quick hits one.
        assert_eq!(d.heavy_splash_share, 1.0);
        assert_eq!(d.heavy_splash_max_targets, 3);
        assert!(d.heavy_splash_radius > 10.0);
        assert_eq!(d.quick_splash_max_targets, 1);
        assert_eq!(d.multishot_count, 1);
        assert_eq!(d.nerve, 100.0);
    }
    let archer = derive(
        TroopKind::Archer,
        1,
        0.2,
        &[],
        class_base(TroopKind::Archer),
        &[],
        &tuning,
    );
    let bow = tuning.bow(TroopKind::Archer).expect("bow");
    assert_eq!(archer.draw_steps, bow.draw_steps);
    assert_eq!(archer.refire_steps, bow.recover_steps);
    assert_eq!(archer.arrow_speed, bow.flat_speed);
    assert_eq!(archer.arrow_range, bow.flat_range);
    assert_eq!(archer.arrow_damage, 25.0);
    assert_eq!(archer.flat_spread_mult, 1.0);
    assert_eq!(archer.arc_scatter_mult, 1.0);
    // Reaction at ordinary skill is what the AI has always used.
    assert_eq!(archer.reaction_steps, 22);
    assert_eq!(archer.targeting_steps, 6);
    // The three classes really do have different proxy sheets.
    assert_ne!(
        class_base(TroopKind::Shield),
        class_base(TroopKind::Warrior)
    );
    assert_ne!(
        class_base(TroopKind::Warrior),
        class_base(TroopKind::Archer)
    );
}

#[test]
fn abilities_move_the_derived_stats_they_claim_to() {
    let tuning = Tuning::default();
    let base = class_base(TroopKind::Warrior);
    let strong = derive(
        TroopKind::Warrior,
        1,
        0.2,
        &[],
        Abilities {
            str_: base.str_ + 6,
            ..base
        },
        &[],
        &tuning,
    );
    let plain = derive(TroopKind::Warrior, 1, 0.2, &[], base, &[], &tuning);
    assert!(strong.quick_health_damage > plain.quick_health_damage);
    assert!(strong.heavy_splash_radius > plain.heavy_splash_radius);

    let abase = class_base(TroopKind::Archer);
    let deft = derive(
        TroopKind::Archer,
        1,
        0.2,
        &[],
        Abilities {
            dex: abase.dex + 6,
            int: abase.int + 6,
            wis: abase.wis + 6,
            ..abase
        },
        &[],
        &tuning,
    );
    let aplain = derive(TroopKind::Archer, 1, 0.2, &[], abase, &[], &tuning);
    assert!(deft.draw_steps < aplain.draw_steps, "DEX draws faster");
    assert!(
        deft.refire_steps < aplain.refire_steps,
        "DEX refires faster"
    );
    assert!(deft.flat_spread_mult < aplain.flat_spread_mult);
    assert!(
        deft.targeting_steps < aplain.targeting_steps,
        "INT targets faster"
    );
    assert_eq!(deft.multishot_count, 2, "INT +6 buys a second arrow");
    assert!(
        deft.reaction_steps < aplain.reaction_steps,
        "WIS reacts faster"
    );
    assert!(
        deft.arc_scatter_mult < aplain.arc_scatter_mult,
        "WIS arcs tighter"
    );
}

#[test]
fn gear_modifiers_add_then_multiply_with_a_total_cap() {
    let tuning = Tuning::default();
    let base = class_base(TroopKind::Warrior);
    let mods = [
        StatModifier {
            field: StatField::MaxHealth,
            add: 20.0,
            mult: 3.0,
        },
        StatModifier {
            field: StatField::MaxHealth,
            add: 0.0,
            mult: 3.0,
        },
        StatModifier {
            field: StatField::MultishotCount,
            add: 99.0,
            mult: 1.0,
        },
        StatModifier {
            field: StatField::HeavySplashShare,
            add: 99.0,
            mult: 1.0,
        },
    ];
    let d = derive(TroopKind::Warrior, 1, 0.2, &[], base, &mods, &tuning);
    // (100 + 20) * clamp(3 * 3, 0.5, 2.0) = 240, not 1080.
    assert_eq!(d.max_health, 240.0);
    assert_eq!(d.multishot_count, 5, "counts are capped");
    assert_eq!(d.heavy_splash_share, 1.0, "a share cannot pass full");
}

const IDLE: Command = Command {
    mv: Vec2::ZERO,
    face: Vec2::ZERO,
    attack_pressed: false,
    attack_held: false,
    guard: false,
    dodge_pressed: false,
    shove_pressed: false,
    shoot_pressed: false,
    shoot_held: false,
    arcing: false,
    aim: Vec2::ZERO,
    order: None,
    fire_anyway: None,
    squad_order: None,
    squad_policy: None,
    split_squad: None,
    merge_squads: None,
    verb: None,
    adopt_target: None,
};

#[test]
fn splash_pays_full_to_the_primary_and_the_share_beyond_it() {
    // Heavy tuned to half splash within 1 m of the primary, at most three.
    let mut tuning = Tuning::default();
    tuning.heavy.splash_share = 0.5;
    tuning.heavy.splash_radius = 1.0;
    let mut w = world(
        vec![
            spawn(Side::Blue, TroopKind::Warrior, Vec2::ZERO),
            spawn(Side::Red, TroopKind::Warrior, vec2(1.4, 0.0)),
            // Within splash radius of the primary, inside the swing arc.
            spawn(Side::Red, TroopKind::Warrior, vec2(1.4, 0.8)),
            // In the arc and reach, but too far from the primary to splash.
            spawn(Side::Red, TroopKind::Warrior, vec2(0.9, -1.2)),
        ],
        tuning,
    );
    let hold = Command {
        attack_pressed: true,
        attack_held: true,
        ..IDLE
    };
    let keep = Command {
        attack_held: true,
        ..IDLE
    };
    let mut events = Vec::new();
    for step in 0..60 {
        let cmd = match step {
            0 => hold,
            1..=50 => keep,
            _ => IDLE,
        };
        w.step(&orders([(FighterId(0), cmd)]), &mut events);
    }
    assert_eq!(w.fighters[1].health, 50.0, "primary takes the full heavy");
    assert_eq!(w.fighters[2].health, 75.0, "splash takes the share");
    assert_eq!(
        w.fighters[3].health, 100.0,
        "outside splash radius: untouched"
    );
}

#[test]
fn multishot_looses_extra_arrows_and_pays_for_each() {
    let mut s = spawn(Side::Blue, TroopKind::Archer, Vec2::ZERO);
    s.modifiers = vec![StatModifier {
        field: StatField::MultishotCount,
        add: 2.0,
        mult: 1.0,
    }];
    let mut w = world(
        vec![s, spawn(Side::Red, TroopKind::Warrior, vec2(30.0, 0.0))],
        Tuning::default(),
    );
    assert_eq!(w.fighters[0].stats.multishot_count, 3);
    let before = w.fighters[0].arrows_left;
    w.fighters[0].stance = Stance::Drawing {
        left: 0,
        arcing: false,
        aim: vec2(20.0, 0.0),
        drawn: 80,
        held: 0,
    };
    let mut events = Vec::new();
    w.step(&orders([(FighterId(0), IDLE)]), &mut events);
    assert_eq!(w.projectiles.len(), 3, "three arrows in the air");
    assert_eq!(w.fighters[0].arrows_left, before - 3, "an arrow each");
    // The extra arrows fan out either side of the middle one.
    let angles: Vec<f32> = w.projectiles.iter().map(|p| p.vel.to_angle()).collect();
    assert!(angles[0] < angles[1] && angles[1] < angles[2], "{angles:?}");
}

#[test]
fn the_sheet_names_the_proxies_and_the_numbers_under_them() {
    let w = world(
        vec![
            spawn(Side::Blue, TroopKind::Archer, Vec2::ZERO),
            spawn(Side::Red, TroopKind::Warrior, vec2(10.0, 0.0)),
        ],
        Tuning::default(),
    );
    let sheet = sheet_lines(&w.fighters[0]).join("\n");
    for wanted in [
        "STR",
        "DEX",
        "CON",
        "INT",
        "WIS",
        "CHA",
        "health",
        "draw",
        "multishot",
    ] {
        assert!(sheet.contains(wanted), "sheet lacks {wanted}:\n{sheet}");
    }
}

#[test]
fn examine_translates_the_sheet_into_play() {
    use sim::stats::examine;
    let mut s = spawn(Side::Blue, TroopKind::Warrior, Vec2::ZERO);
    s.modifiers = vec![StatModifier {
        field: StatField::MaxHealth,
        add: 20.0,
        mult: 1.0,
    }];
    let w = world(
        vec![s, spawn(Side::Red, TroopKind::Archer, vec2(10.0, 0.0))],
        Tuning::default(),
    );
    let panel = examine(&w.fighters[0], &Tuning::default());
    assert!(panel.title.contains("warrior"), "{}", panel.title);
    assert!(panel.title.contains("level 1"), "{}", panel.title);
    assert_eq!(panel.skills, "no skills");
    assert!(
        panel.current.contains("health 120/120"),
        "{}",
        panel.current
    );
    assert!(panel.current.contains("arrows 0"), "{}", panel.current);
    assert_eq!(panel.proxies.len(), 6);
    assert_eq!(panel.proxies[0].name, "STR");
    assert!(panel.proxies[0].fill > 0.0 && panel.proxies[0].fill < 1.0);
    let groups: Vec<&str> = panel.groups.iter().map(|(name, _)| *name).collect();
    assert_eq!(groups, ["Body", "Melee", "Bow", "Guard", "Nerve & command"]);
    let melee = &panel.groups[1].1;
    // Heavy guard damage 60 against a shield's 150: three heavies.
    assert!(
        melee
            .iter()
            .any(|l| l.plain.contains("breaks a shield's guard in 3")),
        "{melee:?}"
    );
    assert_eq!(panel.modifiers, ["+20.0 max health"]);

    let archer = examine(&w.fighters[1], &Tuning::default());
    let bow = &archer.groups[2].1;
    assert!(
        bow.iter().any(|l| l.value.contains("1.25s")),
        "draw is 75 steps: {bow:?}"
    );
    assert!(
        bow.iter().any(|l| l.plain.contains("circle at 25 m")),
        "{bow:?}"
    );
}

#[test]
fn a_scenario_group_may_carry_abilities_and_modifiers() {
    use sim::scenario_file::ScenarioFile;
    let text = r#"(
        version: 1,
        groups: [
            (id: "blue", side: Blue, count: 1, class: Archer, at: (-5.0, 0.0),
             abilities: Some((str: 10, dex: 22, con: 10, int: 18, wis: 14, cha: 8)),
             modifiers: [(field: MultishotCount, add: 1.0, mult: 1.0)]),
            (id: "red", side: Red, count: 1, class: Warrior, at: (5.0, 0.0)),
        ],
    )"#;
    let file = ScenarioFile::from_ron(text).expect("loads");
    let scenario = file.expand(0);
    let w = World::new(&scenario, Tuning::default(), 7);
    // INT 18 is +6 over the archer base, plus one from the modifier.
    assert_eq!(w.fighters[0].stats.multishot_count, 3);
    assert!(w.fighters[0].stats.draw_steps < 75, "DEX 22 draws faster");
    // The group without them is the class sheet, untouched.
    assert_eq!(w.fighters[1].abilities, class_base(TroopKind::Warrior));
    assert!(w.fighters[1].modifiers.is_empty());
    // Out-of-range scores are refused by name.
    let bad = text.replace("dex: 22", "dex: 99");
    let error = ScenarioFile::from_ron(&bad).unwrap_err();
    assert!(error.contains("abilities.dex"), "{error}");
}

#[test]
fn aura_sources_derive_through_stats_and_feed_examine_and_overlay() {
    use sim::company::{AuraSourceId, AuraSourceKind};
    use sim::library::Library;
    use sim::skills::Known;
    use sim::stats::aura::{self, AuraTuning, ResolvedAura};
    use sim::stats::aura_source_for;
    let library = Library::shipped();
    let none = Known {
        book: &library.skills,
        ids: &[],
        gear: TroopKind::Warrior,
    };
    let tuning = AuraTuning::default();
    let base = class_base(TroopKind::Warrior);
    // Ordinary rookie: no source. Veteran, charismatic rookie, banner:
    // same field schema, different rows.
    assert!(aura_source_for(AuraSourceId(1), FighterId(1), base, 1, none, &tuning).is_none());
    let veteran = aura_source_for(AuraSourceId(1), FighterId(1), base, 9, none, &tuning)
        .expect("level recipe");
    assert_eq!(veteran.kind, AuraSourceKind::Level);
    let charismatic = aura_source_for(
        AuraSourceId(2),
        FighterId(2),
        Abilities { cha: 20, ..base },
        5,
        none,
        &tuning,
    )
    .expect("charisma recipe");
    assert_eq!(charismatic.kind, AuraSourceKind::Charisma);
    assert_eq!(charismatic.channels, veteran.channels);
    let sources = vec![ResolvedAura {
        source: veteran,
        pos: vec2(0.0, 0.0),
        side: Side::Blue,
    }];
    let troops = [(FighterId(9), vec2(2.0, 0.0), Side::Blue)];
    let (auras, affected) = aura::overlay(&sources, &troops, &tuning);
    assert_eq!(auras.len(), 1);
    assert_eq!(affected.len(), 1);
    let examine = aura::examine(&affected[0], &sources, vec2(2.0, 0.0), &tuning);
    assert_eq!(examine.latency_ticks, 24);
    assert_eq!(examine.rookie_latency_ticks, 72);
    assert_eq!(examine.sources[0].kind, AuraSourceKind::Level);
}

fn line_world(leader_level: u8) -> World {
    let mut leader = spawn(Side::Blue, TroopKind::Warrior, vec2(0.0, 0.0));
    leader.level = leader_level;
    let rookie = spawn(Side::Blue, TroopKind::Warrior, vec2(2.0, 0.0));
    let enemy = spawn(Side::Red, TroopKind::Warrior, vec2(60.0, 0.0));
    let scenario = Scenario {
        name: "aura-line".into(),
        spawns: vec![leader, rookie, enemy],
        player: None,
        stalemate_draw: true,
        line_fight: true,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 7)
}

#[test]
fn nerve_recovery_runs_faster_inside_a_veterans_aura() {
    // Rookie nerve recovery per sample, leader level 1 vs level 9.
    let gain = |leader_level: u8| {
        let mut w = line_world(leader_level);
        w.fighters[1].nerve = 50.0;
        let mut events = Vec::new();
        sim::line::update(&mut w, &mut events);
        w.fighters[1].nerve - 50.0
    };
    let unaided = gain(1);
    let aided = gain(9);
    assert!(unaided > 0.0, "rookies recover unaided: {unaided}");
    // The level-1 leader still emits a small CHA source, so the
    // ratio against him is under the channel's full +50% (measured
    // 0.272 -> 0.390, x1.43); the channel cap itself is pinned in
    // the aura unit tests.
    assert!(
        aided > unaided * 1.4,
        "nerve channel: unaided {unaided}, aided {aided}"
    );
}

#[test]
fn a_fallen_aura_source_dips_its_sides_nerve_once_more() {
    // The dip is the aura engine's source-loss shock, applied by the
    // world step that first sees the source gone (part 5 wiring):
    // one capped dip at full strength for the rookie 2 m away, on top
    // of whatever the ordinary fall shock did in the same step. Here
    // no blow falls, so the whole difference is the dip.
    let nerve_after_fall = |leader_level: u8| {
        let mut w = line_world(leader_level);
        w.fighters[0].stance = Stance::Down;
        w.fighters[1].nerve = 80.0;
        let mut events = Vec::new();
        w.step(&[IDLE, IDLE, IDLE], &mut events);
        w.fighters[1].nerve
    };
    let plain = nerve_after_fall(1);
    let veteran = nerve_after_fall(9);
    // The step's nerve recovery still read the field as it was, so
    // the aided rookie recovered a little faster before the dip.
    assert!(
        (7.5..=8.0).contains(&(plain - veteran)),
        "capped dip: plain {plain}, veteran {veteran}"
    );
}
