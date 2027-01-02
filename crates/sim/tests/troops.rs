//! M4: the first three troops. Numbers are the design's starting values, with
//! M3's tuning as the baseline they scale from; nothing here is tuned to a band.

use glam::Vec2;
use sim::command::Command;
use sim::driver::Driver;
use sim::fighter::{FighterId, Side, Stance};
use sim::library::Library;
use sim::scenario::{Scenario, Spawn};
use sim::soldier::Identity;
use sim::troops::{Order, TroopKind, troop};
use sim::tuning::Tuning;
use sim::world::World;

fn spawn(side: Side, kind: TroopKind, x: f32, y: f32) -> Spawn {
    Spawn {
        side,
        level: 1,
        ai_skill: 0.2,
        pos: Vec2::new(x, y),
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

fn world(spawns: Vec<Spawn>) -> World {
    let scenario = Scenario {
        name: "test".into(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 7)
}

/// Takes the spread out of a bow: these tests are about what an arrow does
/// when it arrives, and `aiming.rs` about where it goes.
fn sure_aim(world: &mut World) {
    world.tuning.archery.aim.wide_cone = 0.0;
    world.tuning.archery.aim.full_cone = 0.0;
}

/// Steps with the archer (id 0) shooting flat at whoever is in front, the rest
/// holding guard, until `steps` pass.
fn shoot_at(world: &mut World, steps: u32) {
    sure_aim(world);
    let mut events = Vec::new();
    for step in 0..steps {
        let commands: Vec<Command> = world
            .fighters
            .iter()
            .map(|f| {
                if f.id == FighterId(0) {
                    Command {
                        face: Vec2::X,
                        shoot_pressed: step == 0,
                        shoot_held: step < 90,
                        ..Command::default()
                    }
                } else {
                    Command {
                        face: Vec2::NEG_X,
                        guard: true,
                        ..Command::default()
                    }
                }
            })
            .collect();
        world.step(&commands, &mut events);
    }
}

#[test]
fn the_three_types_carry_the_design_numbers() {
    // Identity in `troops`, numbers in the tuning data (M5 part 1).
    let tuning = Tuning::default();
    let shield = troop(TroopKind::Shield);
    assert!(shield.guard_stops_arrows && shield.has_heavy && !shield.has_bow);
    let row = tuning.classes.shield;
    assert_eq!((row.health, row.guard), (100.0, 150.0));
    assert_eq!(row.guard_arc_deg, 160.0);
    assert_eq!(row.walk_speed, 2.8);
    // Heavy front, exposed flank (M7 arrow armor).
    assert_eq!((row.arrow_mult_front, row.arrow_mult_flank), (0.35, 1.2));
    assert_eq!((row.quick_health, row.quick_guard), (11.0, 20.0));
    assert_eq!((row.heavy_health, row.heavy_guard), (25.0, 35.0));
    // A spear: half as long again as a sword, half as wide a sweep.
    let spear = row.weapon;
    assert_eq!(
        (spear.reach_mult, spear.arc_mult, spear.heavy_push),
        (1.5, 0.5, 1.5)
    );

    let warrior = troop(TroopKind::Warrior);
    assert!(!warrior.guard_stops_arrows && warrior.has_heavy && !warrior.has_bow);
    let row = tuning.classes.warrior;
    assert_eq!((row.health, row.guard), (100.0, 100.0));
    assert_eq!(row.guard_arc_deg, 120.0);
    // Cavalry-like pace (Mitchell, 2026-12-31), and light armor: a
    // 25-damage arrow lands for 100, one close arrow kills.
    assert_eq!(row.walk_speed, 4.0);
    assert_eq!((row.arrow_mult_front, row.arrow_mult_flank), (4.0, 4.0));
    assert_eq!((row.quick_health, row.quick_guard), (25.0, 25.0));
    // M3's tuning wins over the design table's 50/60 where they differ.
    assert_eq!((row.heavy_health, row.heavy_guard), (50.0, 60.0));

    let archer = troop(TroopKind::Archer);
    assert!(!archer.has_heavy && archer.has_bow);
    let row = tuning.classes.archer;
    assert_eq!((row.health, row.guard), (80.0, 60.0));
    // Light armor: one close arrow takes 60 of 80 health.
    assert_eq!((row.arrow_mult_front, row.arrow_mult_flank), (2.4, 2.4));
    let bow = tuning.bow(TroopKind::Archer).expect("archers carry a bow");
    assert_eq!(bow.arrows, 20);
    assert_eq!(bow.damage, 25.0);
    assert_eq!(bow.guard_damage, 5.0);
    assert!(tuning.bow(TroopKind::Warrior).is_none());
}

#[test]
fn a_shields_guard_stops_an_arrow_and_a_warriors_does_not() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    let shield = &w.fighters[1];
    assert_eq!(shield.health, 100.0, "the arrow reached health");
    assert!(
        shield.guard < 150.0 && shield.guard >= 145.0,
        "guard {}",
        shield.guard
    );

    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 0.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    // Guard up or not, the arrow lands: 25 damage at the warrior's
    // 4x light armor is the whole 100 health.
    assert_eq!(w.fighters[1].health, 0.0);
}

#[test]
fn an_arrow_hit_knocks_and_slows_but_a_stopping_guard_takes_neither() {
    // Mitchell's experiment, 2026-12-30: knock 0.3 m, slow to 0.6x for 1 s.
    // The target is an archer: a warrior's 4x light armor makes one
    // arrow lethal, so there is no slow left to observe on him. At
    // 2.4x she takes 60 of 80 and stands, slowed.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Archer, 0.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    let archer = &w.fighters[1];
    assert!((archer.health - 20.0).abs() < 0.01, "{}", archer.health);
    assert!(archer.slowed_left > 0, "arrow hit did not slow");
    assert!(
        archer.pos.x > 0.1,
        "arrow hit did not knock: {}",
        archer.pos.x
    );

    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    let shield = &w.fighters[1];
    assert_eq!(shield.slowed_left, 0, "blocked arrow slowed the shield");
    assert_eq!(shield.pos.x, 0.0, "blocked arrow knocked the shield");
}

#[test]
fn a_friendly_arrow_does_half_damage_and_is_counted() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Blue, TroopKind::Warrior, 0.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 30.0, 0.0),
    ]);
    shoot_at(&mut w, 150);
    // Half of 25 damage at 4x light armor is 50, half his health.
    assert_eq!(w.fighters[1].health, 50.0);
    assert_eq!(w.friendly_hits, vec![(FighterId(0), FighterId(1))]);
}

#[test]
fn arrows_run_out() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    let mut events = Vec::new();
    for _ in 0..(20 * 160) {
        let commands = vec![
            Command {
                face: Vec2::X,
                shoot_pressed: true,
                ..Command::default()
            },
            Command {
                face: Vec2::NEG_X,
                guard: true,
                ..Command::default()
            },
        ];
        world_step(&mut w, &commands, &mut events);
    }
    assert_eq!(w.fighters[0].arrows_left, 0);
    assert!(w.projectiles.is_empty());
}

fn world_step(w: &mut World, commands: &[Command], events: &mut Vec<sim::combat::Event>) {
    w.step(commands, events);
}

#[test]
fn an_archer_ai_holds_fire_with_a_friend_in_the_lane() {
    // Friend between archer and enemy: no shot while holding fire (the default).
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Blue, TroopKind::Warrior, -5.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 0.0, 0.0),
    ]);
    w.fighters[1].stands = true;
    w.fighters[2].stands = true;
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    for _ in 0..300 {
        driver.step(&mut w, Command::default(), &mut events);
    }
    // It may sidestep to a clear lane and shoot then; it must never hit the friend.
    assert!(w.friendly_hits.is_empty(), "{:?}", w.friendly_hits);
    assert_eq!(w.fighters[1].health, 100.0);
}

#[test]
fn orders_hold_advance_and_fall_back_move_a_type() {
    for (order, sign) in [(Order::Advance, 1.0), (Order::FallBack, -1.0)] {
        let mut w = world(vec![
            spawn(Side::Blue, TroopKind::Warrior, -12.0, 0.0),
            spawn(Side::Red, TroopKind::Shield, 12.0, 0.0),
        ]);
        w.fighters[1].stands = true;
        w.set_order(Side::Blue, TroopKind::Warrior, order);
        let mut driver = Driver::new(&w, 7);
        let mut events = Vec::new();
        for _ in 0..300 {
            driver.step(&mut w, Command::default(), &mut events);
        }
        assert!(
            (w.fighters[0].pos.x + 12.0) * sign > 2.0,
            "{order:?} left them at {}",
            w.fighters[0].pos.x
        );
    }
    // Hold: a warrior who would chase stays near where they started.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Warrior, -12.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 12.0, 0.0),
    ]);
    w.fighters[1].stands = true;
    w.set_order(Side::Blue, TroopKind::Warrior, Order::Hold);
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    for _ in 0..300 {
        driver.step(&mut w, Command::default(), &mut events);
    }
    assert!(
        w.fighters[0].pos.x < -8.0,
        "held warrior chased to {}",
        w.fighters[0].pos.x
    );
    assert_ne!(w.fighters[0].stance, Stance::Down);
}

/// Section 10's grid, recorded as measurements. Ignored: it is a measuring run,
/// not a gate, and no number is tuned to make it pass a band.
/// Run: cargo test --profile sim-test -p sim --test troops measure -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_the_triangle() {
    use sim::fight::{self, Control};
    use sim::scenario_file::ScenarioFile;
    let control = Control {
        jobs: 4,
        ..Control::default()
    };
    let tuning = Tuning::default();
    let run = |name: &str, text: String| {
        let file = ScenarioFile::from_ron(&text).expect("scenario loads");
        let s = fight::run_many(&file, &tuning, 1, 400, &control);
        println!(
            "{name}: blue {} red {} draws {} (no-blows {}, time-ups {}) median {:.1}s",
            s.wins[0], s.wins[1], s.draws, s.no_blows, s.time_ups, s.median_seconds
        );
    };
    let pair = |blue: &str, red: &str, count: u16| {
        let ranks = if count >= 40 { 4 } else { 2 };
        format!(
            "(version: 1, groups: [\
             (id: \"blue\", side: Blue, count: {count}, class: {blue}, order: Some(Advance), at: (-12.5, 0.0), shape: Line(ranks: {ranks}, spacing: 1.2)), \
             (id: \"red\", side: Red, count: {count}, class: {red}, order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: {ranks}, spacing: 1.2))])"
        )
    };
    for count in [1u16, 10, 40] {
        for (blue, red) in [
            ("Shield", "Archer"),
            ("Archer", "Warrior"),
            ("Warrior", "Shield"),
            ("Shield", "Shield"),
            ("Warrior", "Warrior"),
            ("Archer", "Archer"),
        ] {
            run(
                &format!("{blue} v {red} {count}v{count}"),
                pair(blue, red, count),
            );
        }
    }
    // Mixed against each single type, same size (12), and fire-anyway both ways.
    let mixed = |red: &str, anyway: bool| {
        format!(
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 4, class: Shield, order: Some(Advance), at: (-12.5, 0.0)), \
             (id: \"bw\", side: Blue, count: 3, class: Warrior, order: Some(Advance), at: (-14.0, 0.0)), \
             (id: \"ba\", side: Blue, count: 5, class: Archer, order: Some(Advance), fire_anyway: {anyway}, at: (-16.0, 0.0)), \
             (id: \"red\", side: Red, count: 12, class: {red}, order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: 2, spacing: 1.2))])"
        )
    };
    for red in ["Shield", "Warrior", "Archer"] {
        run(&format!("Mixed v {red} 12v12"), mixed(red, false));
    }
    // The same mixed battle, archers holding fire against firing anyway.
    let both = |anyway: bool| {
        format!(
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 4, class: Shield, order: Some(Advance), at: (-12.5, 0.0)), \
             (id: \"bw\", side: Blue, count: 3, class: Warrior, order: Some(Advance), at: (-14.0, 0.0)), \
             (id: \"ba\", side: Blue, count: 5, class: Archer, order: Some(Advance), fire_anyway: {anyway}, at: (-16.0, 0.0)), \
             (id: \"rs\", side: Red, count: 4, class: Shield, order: Some(Advance), at: (12.5, 0.0)), \
             (id: \"rw\", side: Red, count: 3, class: Warrior, order: Some(Advance), at: (14.0, 0.0)), \
             (id: \"ra\", side: Red, count: 5, class: Archer, order: Some(Advance), at: (16.0, 0.0))])"
        )
    };
    run("Mixed holding fire (blue) v mixed", both(false));
    run("Mixed firing anyway (blue) v mixed", both(true));
}

#[test]
fn large_mixed_battles_ship_for_performance() {
    use sim::scenario_file::ScenarioFile;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    for (name, a_side) in [
        ("mixed-40", 40),
        ("mixed-100", 100),
        ("mixed-500", 250),
        ("mixed-2000", 1000),
    ] {
        let file = ScenarioFile::find(std::path::Path::new(folder), name)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let scenario = file.expand(0);
        for side in [Side::Blue, Side::Red] {
            let ours: Vec<_> = scenario.spawns.iter().filter(|s| s.side == side).collect();
            assert_eq!(ours.len(), a_side, "{name} {side:?}");
            for kind in [TroopKind::Shield, TroopKind::Warrior, TroopKind::Archer] {
                assert!(
                    ours.iter().any(|s| s.troop == kind),
                    "{name} {side:?} has no {kind:?}"
                );
            }
        }
        assert!(scenario.player.is_some(), "{name} has no player slot");
    }
}

#[test]
fn a_held_archer_still_shoots() {
    // Hold means hold ground, not hold fire: an archer in range looses.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -15.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 0.0, 0.0),
    ]);
    w.fighters[1].stands = true;
    w.set_order(Side::Blue, TroopKind::Archer, Order::Hold);
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    let mut shots = 0;
    for _ in 0..600 {
        events.clear();
        driver.step(&mut w, Command::default(), &mut events);
        shots += events
            .iter()
            .filter(|e| matches!(e, sim::combat::Event::Shot { .. }))
            .count();
    }
    assert!(shots > 0, "a held archer never shot");
    assert!(
        w.fighters[0].pos.x < -10.0,
        "held archer left its ground: {}",
        w.fighters[0].pos.x
    );
}

#[test]
fn advance_does_not_repeal_fear_of_a_champion() {
    // Twenty recruits ordered to advance on a champion: the M2 fear cap
    // still holds, so they ring him instead of piling in all at once.
    let mut spawns = vec![spawn(Side::Red, TroopKind::Warrior, 0.0, 0.0)];
    spawns[0].level = 9;
    // A level alone no longer makes anyone feared.
    spawns[0].abilities = Some(sim::stats::Abilities {
        str_: 99,
        con: 99,
        cha: 20,
        ..sim::stats::Abilities::START
    });
    for i in 0..20 {
        let at = Vec2::from_angle(i as f32 / 20.0 * std::f32::consts::TAU) * 10.0;
        spawns.push(spawn(Side::Blue, TroopKind::Warrior, at.x, at.y));
    }
    let mut w = world(spawns);
    w.fighters[0].stands = true;
    w.fighters[0].health = 100_000.0;
    w.set_order(Side::Blue, TroopKind::Warrior, Order::Advance);
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    let mut near_total = 0usize;
    let mut samples = 0usize;
    for step in 0..900 {
        driver.step(&mut w, Command::default(), &mut events);
        if step >= 600 {
            near_total += w
                .fighters
                .iter()
                .skip(1)
                .filter(|f| f.stance != Stance::Down && f.pos.length() <= 3.0)
                .count();
            samples += 1;
        }
    }
    let mean_near = near_total as f32 / samples as f32;
    assert!(
        mean_near <= 8.0,
        "advance piled {mean_near:.1} recruits onto the champion at once"
    );
}

/// Archer/shield AI measurements: hit rate, concentration, shield outcomes.
/// Run: cargo test --release -p sim --test troops measure_ai -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_ai_in_bulk() {
    use sim::combat::Event;
    use sim::fighter::AttackKind;
    use sim::scenario_file::ScenarioFile;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    for (name, seeds) in [
        ("shield-v-archer", 40u64),
        ("archer-v-warrior", 40),
        ("mixed-40", 40),
        ("mixed-100", 20),
        ("mixed-500", 4),
    ] {
        let file = ScenarioFile::find(std::path::Path::new(folder), name).expect(name);
        let (mut shots, mut hits, mut blocked, mut arrow_kills, mut breaks) = (0, 0, 0, 0, 0);
        let (mut conc_sum, mut conc_n) = (0.0f64, 0u64);
        let (mut blue, mut red, mut draws) = (0, 0, 0);
        let (mut shields_up, mut shields_all, mut cohesion, mut coh_n) = (0u64, 0u64, 0.0f64, 0u64);
        for seed in 1..=seeds {
            let scenario = file.expand(seed);
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            let mut events = Vec::new();
            let mut last_blow = 0u32;
            while !w.is_over() && w.tick < 120 * 60 && w.tick - last_blow < 20 * 60 {
                events.clear();
                driver.step(&mut w, Command::default(), &mut events);
                for e in &events {
                    match e {
                        Event::Shot { .. } => shots += 1,
                        Event::Hurt {
                            kind: AttackKind::Arrow,
                            ..
                        } => hits += 1,
                        Event::Blocked {
                            kind: AttackKind::Arrow,
                            ..
                        } => blocked += 1,
                        Event::Fell {
                            kind: AttackKind::Arrow,
                            ..
                        } => arrow_kills += 1,
                        Event::GuardBroke { .. } => breaks += 1,
                        Event::Hurt { .. } | Event::Fell { .. } => last_blow = w.tick,
                        _ => {}
                    }
                    if matches!(e, Event::Hurt { .. } | Event::Fell { .. }) {
                        last_blow = w.tick;
                    }
                }
                if w.tick % 60 == 0 {
                    // Concentration: largest share of one side's archers on one target.
                    for side in [Side::Blue, Side::Red] {
                        let targets: Vec<_> = w
                            .fighters
                            .iter()
                            .filter(|f| {
                                f.side == side
                                    && f.troop == TroopKind::Archer
                                    && f.stance != Stance::Down
                            })
                            .filter_map(|f| f.target)
                            .collect();
                        if targets.len() >= 4 {
                            let mut counts = std::collections::BTreeMap::new();
                            for t in &targets {
                                *counts.entry(t.0).or_insert(0u32) += 1;
                            }
                            let most = *counts.values().max().unwrap_or(&0);
                            conc_sum += f64::from(most) / targets.len() as f64;
                            conc_n += 1;
                        }
                    }
                    // Shield cohesion: mean distance to nearest shield ally.
                    let shields: Vec<_> = w
                        .fighters
                        .iter()
                        .filter(|f| f.troop == TroopKind::Shield && f.stance != Stance::Down)
                        .collect();
                    for s in &shields {
                        let near = shields
                            .iter()
                            .filter(|o| o.id != s.id && o.side == s.side)
                            .map(|o| o.pos.distance(s.pos))
                            .fold(f32::MAX, f32::min);
                        if near < f32::MAX {
                            cohesion += f64::from(near);
                            coh_n += 1;
                        }
                    }
                }
            }
            match w.winner() {
                Some(Side::Blue) => blue += 1,
                Some(Side::Red) => red += 1,
                None => draws += 1,
            }
            shields_up += w
                .fighters
                .iter()
                .filter(|f| f.troop == TroopKind::Shield && f.stance != Stance::Down)
                .count() as u64;
            shields_all += w
                .fighters
                .iter()
                .filter(|f| f.troop == TroopKind::Shield)
                .count() as u64;
        }
        println!(
            "{name} x{seeds}: blue {blue} red {red} draws {draws} | shots {shots} arrow-hits {hits} ({:.1}%) blocked {blocked} arrow-kills {arrow_kills} arrows/kill {:.1} guard-breaks {breaks} | concentration {:.2} | shields up {shields_up}/{shields_all} cohesion {:.2}m",
            100.0 * hits as f64 / shots.max(1) as f64,
            shots as f64 / arrow_kills.max(1) as f64,
            conc_sum / conc_n.max(1) as f64,
            cohesion / coh_n.max(1) as f64
        );
    }
}

#[test]
fn archers_in_bulk_spread_their_targets() {
    let mut spawns = Vec::new();
    for i in 0..8 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Archer,
            -15.0,
            i as f32 * 2.0 - 7.0,
        ));
    }
    for i in 0..8 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Warrior,
            0.0,
            i as f32 * 2.0 - 7.0,
        ));
    }
    let mut w = world(spawns);
    for f in w.fighters.iter_mut().skip(8) {
        f.stands = true;
    }
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    for _ in 0..30 {
        driver.step(&mut w, Command::default(), &mut events);
    }
    let mut targets: Vec<_> = w.fighters[..8].iter().filter_map(|f| f.target).collect();
    targets.sort();
    targets.dedup();
    assert!(
        targets.len() >= 5,
        "8 archers chose only {} targets",
        targets.len()
    );
}

#[test]
fn an_archer_leads_a_crossing_target() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -15.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 0.0, -6.0),
    ]);
    sure_aim(&mut w);
    let mut driver = Driver::new(&w, 7);
    driver.possessed = Some(FighterId(1));
    let mut events = Vec::new();
    for _ in 0..300 {
        driver.step(
            &mut w,
            Command {
                mv: Vec2::Y,
                face: Vec2::NEG_X,
                ..Command::default()
            },
            &mut events,
        );
        if w.fighters[1].health < 100.0 {
            break;
        }
    }
    assert!(
        w.fighters[1].health < 100.0,
        "archer never hit a crossing warrior, arrows left {}",
        w.fighters[0].arrows_left
    );
}

#[test]
fn shields_advance_as_a_line_behind_their_guards() {
    let mut spawns = Vec::new();
    for i in 0..10 {
        spawns.push(spawn(
            Side::Blue,
            TroopKind::Shield,
            -12.5,
            i as f32 * 1.2 - 5.4,
        ));
    }
    for i in 0..10 {
        spawns.push(spawn(
            Side::Red,
            TroopKind::Archer,
            12.5,
            i as f32 * 1.2 - 5.4,
        ));
    }
    let mut w = world(spawns);
    w.set_order(Side::Blue, TroopKind::Shield, Order::Advance);
    w.set_order(Side::Red, TroopKind::Archer, Order::Advance);
    let mut driver = Driver::new(&w, 7);
    let mut events = Vec::new();
    let mut guarding = 0usize;
    let mut samples = 0usize;
    for step in 0..1800 {
        driver.step(&mut w, Command::default(), &mut events);
        if step > 300 && step % 30 == 0 {
            let up: Vec<_> = w.fighters[..10]
                .iter()
                .filter(|f| f.stance != Stance::Down)
                .collect();
            if !up.is_empty() {
                guarding += up.iter().filter(|f| f.stance == Stance::Guarding).count();
                samples += up.len();
            }
        }
    }
    let up = w.fighters[..10]
        .iter()
        .filter(|f| f.stance != Stance::Down)
        .count();
    assert!(up >= 5, "only {up} shields standing");
    assert!(
        samples > 0 && guarding as f32 / samples as f32 > 0.08,
        "shields timed no guards under fire: {guarding}/{samples}"
    );
}

/// Mitchell's strategem criteria, measured: few archers vs more charging
/// warriors, and shields defending one archer vs many archers. Ratios sweep
/// to the break-even. Run: cargo test --release -p sim --test troops
/// measure_strategems -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_strategems() {
    use sim::combat::Event;
    use sim::fighter::AttackKind;
    use sim::scenario_file::ScenarioFile;
    let run = |name: &str, text: String, seeds: u64| {
        let file = ScenarioFile::from_ron(&text).expect("scenario loads");
        let (mut blue, mut red, mut draws) = (0, 0, 0);
        let (mut shots, mut hits, mut blocked, mut breaks) = (0, 0, 0, 0);
        let (mut archer_up, mut archer_all) = (0u64, 0u64);
        for seed in 1..=seeds {
            let scenario = file.expand(seed);
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            let mut events = Vec::new();
            let mut last_blow = 0u32;
            while !w.is_over() && w.tick < 120 * 60 && w.tick - last_blow < 20 * 60 {
                events.clear();
                driver.step(&mut w, Command::default(), &mut events);
                for e in &events {
                    match e {
                        Event::Shot { .. } => shots += 1,
                        Event::Hurt {
                            kind: AttackKind::Arrow,
                            ..
                        } => hits += 1,
                        Event::Blocked {
                            kind: AttackKind::Arrow,
                            ..
                        } => blocked += 1,
                        Event::GuardBroke { .. } => breaks += 1,
                        _ => {}
                    }
                    if matches!(e, Event::Hurt { .. } | Event::Fell { .. }) {
                        last_blow = w.tick;
                    }
                }
            }
            match w.winner() {
                Some(Side::Blue) => blue += 1,
                Some(Side::Red) => red += 1,
                None => draws += 1,
            }
            // The protected archer is blue's only archer in the shield test;
            // in the charge test this counts all blue archers.
            archer_up += w
                .fighters
                .iter()
                .filter(|f| {
                    f.side == Side::Blue && f.troop == TroopKind::Archer && f.stance != Stance::Down
                })
                .count() as u64;
            archer_all += w
                .fighters
                .iter()
                .filter(|f| f.side == Side::Blue && f.troop == TroopKind::Archer)
                .count() as u64;
        }
        println!(
            "{name} x{seeds}: blue {blue} ({:.0}%) red {red} draws {draws} | shots {shots} hits {hits} ({:.1}%) blocked {blocked} guard-breaks {breaks} | blue archers up {archer_up}/{archer_all}",
            100.0 * blue as f64 / seeds as f64,
            100.0 * hits as f64 / shots.max(1) as f64
        );
    };
    for (archers, warriors) in [(3u16, 5u16), (5, 8), (5, 10), (5, 12), (3, 8)] {
        run(
            &format!("{archers} archers v {warriors} charging warriors"),
            format!(
                "(version: 1, groups: [\
                 (id: \"ba\", side: Blue, count: {archers}, class: Archer, order: Some(Hold), at: (-15.0, 0.0), shape: Line(ranks: 1, spacing: 1.6)), \
                 (id: \"rw\", side: Red, count: {warriors}, class: Warrior, order: Some(Advance), at: (10.0, 0.0), shape: Line(ranks: 2, spacing: 1.2))])"
            ),
            100,
        );
    }
    for (shields, attackers) in [(3u16, 6u16), (3, 8), (3, 10), (3, 12), (2, 10), (4, 12)] {
        run(
            &format!("{shields} shields + 1 archer v {attackers} archers"),
            format!(
                "(version: 1, groups: [\
                 (id: \"bs\", side: Blue, count: {shields}, class: Shield, order: Some(Advance), at: (-10.0, 0.0), shape: Line(ranks: 1, spacing: 1.2)), \
                 (id: \"ba\", side: Blue, count: 1, class: Archer, order: Some(Hold), at: (-13.0, 0.0)), \
                 (id: \"ra\", side: Red, count: {attackers}, class: Archer, order: Some(Advance), at: (12.0, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
            ),
            100,
        );
    }
}

/// Shared measuring harness for the arrow experiments and shield-role
/// measures below. Returns blue/red/draws, shots, arrow hits, blocked,
/// blue archers up / all, red down, blue down.
#[allow(clippy::too_many_arguments, clippy::expect_used)]
fn measure(
    text: &str,
    tuning: Tuning,
    seeds: u64,
    naive_shields: bool,
) -> (u64, u64, u64, u64, u64, u64, u64, u64, u64, u64) {
    use sim::combat::Event;
    use sim::fighter::AttackKind;
    use sim::scenario_file::ScenarioFile;
    let file = ScenarioFile::from_ron(text).expect("scenario loads");
    let (mut blue, mut red, mut draws) = (0, 0, 0);
    let (mut shots, mut hits, mut blocked) = (0, 0, 0);
    let (mut archer_up, mut archer_all, mut red_down, mut blue_down) = (0, 0, 0, 0);
    for seed in 1..=seeds {
        let mut scenario = file.expand(seed);
        if naive_shields {
            // The no-role baseline: shields only face and hold guard, the
            // archer is as exposed as the role AI leaves her.
            for spawn in scenario.spawns.iter_mut() {
                if spawn.side == Side::Blue && spawn.troop == TroopKind::Shield {
                    spawn.stands = true;
                    spawn.order = None;
                }
            }
        }
        let mut w = World::new(&scenario, tuning.clone(), seed);
        let mut driver = Driver::new(&w, seed);
        let mut events = Vec::new();
        let mut last_blow = 0u32;
        while !w.is_over() && w.tick < 180 * 60 && w.tick - last_blow < 20 * 60 {
            events.clear();
            driver.step(&mut w, Command::default(), &mut events);
            for e in &events {
                match e {
                    Event::Shot { .. } => shots += 1,
                    Event::Hurt {
                        kind: AttackKind::Arrow,
                        ..
                    } => hits += 1,
                    Event::Blocked {
                        kind: AttackKind::Arrow,
                        ..
                    } => blocked += 1,
                    _ => {}
                }
                if matches!(e, Event::Hurt { .. } | Event::Fell { .. }) {
                    last_blow = w.tick;
                }
            }
        }
        match w.winner() {
            Some(Side::Blue) => blue += 1,
            Some(Side::Red) => red += 1,
            None => draws += 1,
        }
        for f in &w.fighters {
            if f.side == Side::Blue && f.troop == TroopKind::Archer {
                archer_all += 1;
                if f.stance != Stance::Down {
                    archer_up += 1;
                }
            }
            if f.stance == Stance::Down {
                if f.side == Side::Red {
                    red_down += 1;
                } else {
                    blue_down += 1;
                }
            }
        }
    }
    (
        blue, red, draws, shots, hits, blocked, archer_up, archer_all, red_down, blue_down,
    )
}

fn charge_text(archers: u16, warriors: u16) -> String {
    format!(
        "(version: 1, groups: [\
         (id: \"ba\", side: Blue, count: {archers}, class: Archer, order: Some(Hold), at: (-15.0, 0.0), shape: Line(ranks: 1, spacing: 1.6)), \
         (id: \"rw\", side: Red, count: {warriors}, class: Warrior, order: Some(Advance), at: (10.0, 0.0), shape: Line(ranks: 2, spacing: 1.2))])"
    )
}

fn versus_text(a: &str, b: &str, n: u16, m: u16) -> String {
    format!(
        "(version: 1, groups: [\
         (id: \"ba\", side: Blue, count: {n}, class: {a}, order: Some(Advance), at: (-12.5, 0.0), shape: Line(ranks: 2, spacing: 1.4)), \
         (id: \"rb\", side: Red, count: {m}, class: {b}, order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
    )
}

/// Mitchell-proposed arrow experiments, 2026-12-30: knockback, slow, and a
/// guard that does not stop arrows being worse than none. Run: cargo test
/// --release -p sim --test troops measure_arrow_variants -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_arrow_variants() {
    let variants: Vec<(&str, Tuning)> = vec![
        ("baseline", Tuning::default()),
        (
            "knock 0.3",
            Tuning {
                arrow_knockback: 0.3,
                ..Tuning::default()
            },
        ),
        (
            "knock 0.6",
            Tuning {
                arrow_knockback: 0.6,
                ..Tuning::default()
            },
        ),
        (
            "slow 0.6x 1.0s",
            Tuning {
                arrow_slow_speed: 0.6,
                arrow_slow_steps: 60,
                ..Tuning::default()
            },
        ),
        (
            "slow 0.5x 1.5s",
            Tuning {
                arrow_slow_speed: 0.5,
                arrow_slow_steps: 90,
                ..Tuning::default()
            },
        ),
        (
            "knock0.3+slow0.6/1s",
            Tuning {
                arrow_knockback: 0.3,
                arrow_slow_speed: 0.6,
                arrow_slow_steps: 60,
                ..Tuning::default()
            },
        ),
        (
            "knock0.6+slow0.5/1.5s",
            Tuning {
                arrow_knockback: 0.6,
                arrow_slow_speed: 0.5,
                arrow_slow_steps: 90,
                ..Tuning::default()
            },
        ),
        (
            "guard-mult 1.5",
            Tuning {
                arrow_vs_guard_mult: 1.5,
                ..Tuning::default()
            },
        ),
        (
            "guard-mult 2.0",
            Tuning {
                arrow_vs_guard_mult: 2.0,
                ..Tuning::default()
            },
        ),
    ];
    for (name, tuning) in &variants {
        for (a, w) in [(3u16, 5u16), (5, 8), (5, 10)] {
            let (blue, red, draws, ..) = measure(&charge_text(a, w), tuning.clone(), 100, false);
            println!("{name:22} {a}v{w} charge: blue {blue}% red {red} draws {draws}");
        }
        // Side effects on the triangle.
        for (label, text, seeds) in [
            (
                "archer10vwarrior10",
                versus_text("Archer", "Warrior", 10, 10),
                100,
            ),
            (
                "archer40vwarrior40",
                versus_text("Archer", "Warrior", 40, 40),
                40,
            ),
            (
                "shield10varcher10",
                versus_text("Shield", "Archer", 10, 10),
                100,
            ),
            (
                "warrior10vshield10",
                versus_text("Warrior", "Shield", 10, 10),
                100,
            ),
        ] {
            let (blue, red, draws, ..) = measure(&text, tuning.clone(), seeds, false);
            println!(
                "{name:22} {label}: blue {blue}/{seeds} ({:.0}%) red {red} draws {draws}",
                100.0 * blue as f64 / seeds as f64
            );
        }
    }
}

/// Shield-role measures redesigned to reward playing the role: role AI
/// against the naive no-role baseline (shields stand and guard, archer
/// exposed), scored on outcome, trade, survival and arrows blocked.
/// Run: cargo test --release -p sim --test troops measure_shield_role
/// -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_shield_role() {
    let scenarios: Vec<(&str, String)> = vec![
        (
            "hold-ground 3S+1A v 6A(6 arrows)",
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 3, class: Shield, order: Some(Hold), at: (-10.0, 0.0), shape: Line(ranks: 1, spacing: 1.2)), \
             (id: \"ba\", side: Blue, count: 1, class: Archer, order: Some(Hold), at: (-13.0, 0.0)), \
             (id: \"ra\", side: Red, count: 6, class: Archer, arrows: Some(6), order: Some(Advance), at: (12.0, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
                .into(),
        ),
        (
            "hold-ground resupply 3S+1A(40) v 6A(6)",
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 3, class: Shield, order: Some(Hold), at: (-10.0, 0.0), shape: Line(ranks: 1, spacing: 1.2)), \
             (id: \"ba\", side: Blue, count: 1, class: Archer, arrows: Some(40), order: Some(Hold), at: (-13.0, 0.0)), \
             (id: \"ra\", side: Red, count: 6, class: Archer, arrows: Some(6), order: Some(Advance), at: (12.0, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
                .into(),
        ),
        (
            "advance 3S+1A v 6A(8 arrows)",
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 3, class: Shield, order: Some(Advance), at: (-10.0, 0.0), shape: Line(ranks: 1, spacing: 1.2)), \
             (id: \"ba\", side: Blue, count: 1, class: Archer, order: Some(Hold), at: (-13.0, 0.0)), \
             (id: \"ra\", side: Red, count: 6, class: Archer, arrows: Some(8), order: Some(Advance), at: (12.0, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
                .into(),
        ),
        (
            "flank split 3S+1A v 3A+3A",
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 3, class: Shield, order: Some(Hold), at: (-10.0, 0.0), shape: Line(ranks: 1, spacing: 1.2)), \
             (id: \"ba\", side: Blue, count: 1, class: Archer, order: Some(Hold), at: (-13.0, 0.0)), \
             (id: \"ra\", side: Red, count: 3, class: Archer, arrows: Some(8), order: Some(Advance), at: (12.0, 10.0), shape: Line(ranks: 1, spacing: 1.4)), \
             (id: \"rb\", side: Red, count: 3, class: Archer, arrows: Some(8), order: Some(Advance), at: (12.0, -10.0), shape: Line(ranks: 1, spacing: 1.4))])"
                .into(),
        ),
        (
            "old overwhelming 3S+1A v 6A(20 arrows)",
            "(version: 1, groups: [\
             (id: \"bs\", side: Blue, count: 3, class: Shield, order: Some(Advance), at: (-10.0, 0.0), shape: Line(ranks: 1, spacing: 1.2)), \
             (id: \"ba\", side: Blue, count: 1, class: Archer, order: Some(Hold), at: (-13.0, 0.0)), \
             (id: \"ra\", side: Red, count: 6, class: Archer, order: Some(Advance), at: (12.0, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
                .into(),
        ),
    ];
    for (name, text) in &scenarios {
        for (label, naive) in [("role AI", false), ("naive  ", true)] {
            let (blue, red, draws, shots, hits, blocked, up, all, red_down, blue_down) =
                measure(text, Tuning::default(), 100, naive);
            println!(
                "{name} [{label}]: blue {blue}% red {red} draws {draws} | trade red-down {red_down} blue-down {blue_down} | archer up {up}/{all} | shots {shots} hits {hits} blocked {blocked} ({:.1}/shield/fight)",
                blocked as f64 / 300.0
            );
        }
    }
}

#[test]
fn archer_paths_are_exclusive_synergies_not_free_power() {
    use sim::skills::{ArcherProfile, profile};
    let book = &Library::shipped().skills;
    let of = |keys: [&str; 3]| -> ArcherProfile {
        let ids = keys.map(|key| book.id(key).expect("a shipped skill"));
        profile(book, &ids, 7, TroopKind::Archer)
    };
    let deadeye = of(["SteadyHands", "PiercingShot", "Patience"]);
    let skirmisher = of(["QuickFingers", "MovingDraw", "Rhythm"]);
    let hybrid = of(["SteadyHands", "MovingDraw", "Rhythm"]);
    assert!(deadeye.full_damage_mult > skirmisher.full_damage_mult * 3.0);
    assert!(skirmisher.draw_steps < deadeye.draw_steps);
    assert!((hybrid.points() - deadeye.points()).abs() < 0.001);
    assert!(hybrid.synergy < deadeye.synergy && hybrid.synergy < skirmisher.synergy);
}

/// Archer paths + line fights, measured. Run release ignored measure_paths_line.
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_paths_and_line() {
    use sim::fight::{self, Control};
    use sim::scenario_file::ScenarioFile;
    let control = Control {
        jobs: 4,
        ..Control::default()
    };
    let run = |name: &str, text: String, fights: u32| {
        let file = ScenarioFile::from_ron(&text).expect(name);
        let s = fight::run_many(&file, &Tuning::default(), 1, fights, &control);
        println!(
            "{name}: blue {} red {} draws {} median {:.1}s",
            s.wins[0], s.wins[1], s.draws, s.median_seconds
        );
    };
    let archers = |skills: &str| format!("skills: [{skills}], levels: [7], skill: (0.6, 0.6),");
    let pair = |blue: &str, red: &str, count: u16, class_red: &str| {
        format!(
            "(version: 1, groups: [(id: \"blue\", side: Blue, count: {count}, class: Archer, {blue} order: Some(Advance), at: (-12.5, 0.0), shape: Line(ranks: 2, spacing: 1.4)), (id: \"red\", side: Red, count: {count}, class: {class_red}, {red} order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: 2, spacing: 1.4))])"
        )
    };
    let dead = archers("\"SteadyHands\", \"PiercingShot\", \"Patience\"");
    let skir = archers("\"QuickFingers\", \"MovingDraw\", \"Rhythm\"");
    let hyb = archers("\"SteadyHands\", \"MovingDraw\", \"Rhythm\"");
    run(
        "archer mirror 1v1 plain",
        pair(
            "levels: [3], skill: (0.6,0.6),",
            "levels: [3], skill: (0.6,0.6),",
            1,
            "Archer",
        ),
        200,
    );
    run(
        "deadeye v skirmisher 5v5",
        pair(&dead, &skir, 5, "Archer"),
        200,
    );
    run(
        "skirmisher v deadeye 5v5",
        pair(&skir, &dead, 5, "Archer"),
        200,
    );
    run("hybrid v deadeye 5v5", pair(&hyb, &dead, 5, "Archer"), 200);
    run(
        "hybrid v skirmisher 5v5",
        pair(&hyb, &skir, 5, "Archer"),
        200,
    );
    run(
        "deadeye v warrior7 5v5",
        pair(&dead, "levels: [7],", 5, "Warrior"),
        100,
    );
    run(
        "skirmisher v warrior7 5v5",
        pair(&skir, "levels: [7],", 5, "Warrior"),
        100,
    );
    run(
        "deadeye v shield7 5v5",
        pair(&dead, "levels: [7],", 5, "Shield"),
        100,
    );
    run(
        "skirmisher v shield7 5v5",
        pair(&skir, "levels: [7],", 5, "Shield"),
        100,
    );
    // Line strategems: reserve, flank, hold-ground vs frontal charge.
    let mixed = |blue_order: &str, line: bool, objective: &str| {
        format!(
            "(version: 1, line_fight: {line}, {objective} groups: [\
         (id: \"bs\", side: Blue, count: 16, class: Shield, order: Some(Advance), at: (-12.5, 0.0), shape: Line(ranks: 2, spacing: 1.2)), \
         (id: \"bw\", side: Blue, count: 12, class: Warrior, order: Some({blue_order}), at: (-17.0, 0.0), shape: Line(ranks: 2, spacing: 1.2)), \
         (id: \"ba\", side: Blue, count: 12, class: Archer, order: Some(Advance), at: (-20.0, 0.0), shape: Line(ranks: 2, spacing: 1.2)), \
         (id: \"rs\", side: Red, count: 16, class: Shield, order: Some(Advance), at: (12.5, 0.0), shape: Line(ranks: 2, spacing: 1.2)), \
         (id: \"rw\", side: Red, count: 12, class: Warrior, order: Some(Advance), at: (15.9, 0.0), shape: Line(ranks: 2, spacing: 1.2)), \
         (id: \"ra\", side: Red, count: 12, class: Archer, order: Some(Advance), at: (19.3, 0.0), shape: Line(ranks: 2, spacing: 1.2))])"
        )
    };
    run("mixed40 no-line all-in", mixed("Advance", false, ""), 100);
    run("mixed40 line all-in", mixed("Advance", true, ""), 100);
    run(
        "mixed40 line reserve warriors",
        mixed("Reserve", true, ""),
        100,
    );
    run(
        "mixed40 hold-ground",
        mixed(
            "Advance",
            true,
            "objective: HoldGround(center: (0.0,0.0), radius: 7.0, hold_steps: 1800),",
        ),
        100,
    );
}

#[test]
fn a_holding_shield_fights_the_enemy_inside_its_leash() {
    // No protect assignment chooses this: the slipper between shield
    // and archer is inside the shield's leash and is its policy
    // (nearest) target, so local execution turns for it. Placement
    // put the shield there; the order is hold.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Shield, -1.5, 0.0),
        spawn(Side::Blue, TroopKind::Archer, -5.0, 0.0),
        spawn(Side::Red, TroopKind::Archer, 8.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, -3.2, 0.7),
    ]);
    w.set_order(Side::Blue, TroopKind::Shield, Order::Hold);
    let mut driver = Driver::new(&w, 7);
    driver.possessed = Some(FighterId(1));
    let mut events = Vec::new();
    let mut ever = false;
    for _ in 0..240 {
        driver.step(&mut w, Command::default(), &mut events);
        ever |= driver.minds[0].target == Some(FighterId(3));
    }
    assert!(ever, "shield never took the slipper as its target");
    assert!(
        w.fighters[1].health >= 30.0,
        "archer was reached: health {}",
        w.fighters[1].health
    );
}

#[test]
fn a_holding_shield_does_not_leave_its_anchor_to_protect() {
    // The macro protect assignment is stripped: an enemy closing on an
    // archer placed far behind the line is outside the shield's leash,
    // and the shield holds where the commander placed it instead of
    // inventing a rescue. Archers placed exposed die exposed; moving
    // the shield is an order.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0),
        spawn(Side::Blue, TroopKind::Archer, -14.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, -11.0, 0.0),
    ]);
    w.set_order(Side::Blue, TroopKind::Shield, Order::Hold);
    let mut driver = Driver::new(&w, 7);
    driver.possessed = Some(FighterId(1));
    let mut events = Vec::new();
    for _ in 0..600 {
        driver.step(&mut w, Command::default(), &mut events);
    }
    assert!(
        w.fighters[0].pos.length() < 1.5,
        "shield left its anchor to protect: {:?}",
        w.fighters[0].pos
    );
}

#[test]
fn holding_shields_spread_across_the_enemies_in_reach() {
    // Three shields, three warriors closing from three sides: local
    // target choice (nearest, stickiness, claimed accounting) spreads
    // them instead of piling every shield on one enemy.
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Shield, 0.0, -1.4),
        spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0),
        spawn(Side::Blue, TroopKind::Shield, 0.0, 1.4),
        spawn(Side::Blue, TroopKind::Archer, -4.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, -2.0, 4.5),
        spawn(Side::Red, TroopKind::Warrior, 3.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, -2.0, -4.5),
    ]);
    w.set_order(Side::Blue, TroopKind::Shield, Order::Hold);
    let mut driver = Driver::new(&w, 7);
    driver.possessed = Some(FighterId(3));
    let mut events = Vec::new();
    let mut targets = Vec::new();
    for _ in 0..180 {
        driver.step(&mut w, Command::default(), &mut events);
        targets.extend(driver.minds[..3].iter().filter_map(|m| m.target));
    }
    targets.sort();
    targets.dedup();
    assert!(
        targets.len() >= 2,
        "3 shields chose only {} targets: {:?}",
        targets.len(),
        driver.minds[..3]
            .iter()
            .map(|m| m.target)
            .collect::<Vec<_>>()
    );
}

/// Naive-baseline execution measures (M6 part 5): the role scenarios
/// under orders executed locally, no macro AI. Archer survival,
/// enemies reaching her, time past the shield line, dead share per
/// side and off-policy swaps per minute, recorded per composition so
/// part 7 can judge "not visibly dumber than the naive baseline".
/// Run: cargo test --release -p sim --test troops measure_execution
/// -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate"]
#[allow(clippy::too_many_lines)]
fn measure_execution_naive_baseline() {
    use sim::scenario_file::ScenarioFile;
    let scenarios: Vec<(&str, &str, u64)> = vec![
        (
            "shields-hold-ground",
            include_str!("../../../content/scenarios/shields-hold-ground.ron"),
            100,
        ),
        (
            "shields-flank-split",
            include_str!("../../../content/scenarios/shields-flank-split.ron"),
            100,
        ),
        (
            "shields-guard-archer",
            include_str!("../../../content/scenarios/shields-guard-archer.ron"),
            100,
        ),
        (
            "mixed-40",
            include_str!("../../../content/scenarios/mixed-40.ron"),
            40,
        ),
        (
            "mixed-100",
            include_str!("../../../content/scenarios/mixed-100.ron"),
            20,
        ),
    ];
    for (name, text, seeds) in scenarios {
        let file = ScenarioFile::from_ron(text).expect("scenario loads");
        let (mut blue, mut red, mut draws) = (0u64, 0u64, 0u64);
        let (mut archer_up, mut archer_all, mut red_down) = (0u64, 0u64, 0u64);
        let (mut blue_down, mut blue_all, mut red_all) = (0u64, 0u64, 0u64);
        let (mut reaching, mut past_steps, mut switches, mut minutes) = (0u64, 0u64, 0u64, 0.0f64);
        for seed in 1..=seeds {
            let scenario = file.expand(seed);
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            let mut events = Vec::new();
            let mut last_blow = 0u32;
            let mut was_reaching = false;
            while !w.is_over() && w.tick < 180 * 60 && w.tick - last_blow < 20 * 60 {
                events.clear();
                driver.step(&mut w, Command::default(), &mut events);
                if events.iter().any(|e| {
                    matches!(
                        e,
                        sim::combat::Event::Hurt { .. } | sim::combat::Event::Fell { .. }
                    )
                }) {
                    last_blow = w.tick;
                }
                // Blue shields' centroid x is the line; red melee past it
                // (smaller x, blue defends the left) counts as past.
                let shields: Vec<_> = w
                    .fighters
                    .iter()
                    .filter(|f| {
                        f.side == Side::Blue
                            && f.troop == TroopKind::Shield
                            && f.stance != Stance::Down
                    })
                    .collect();
                if !shields.is_empty() {
                    let line_x =
                        shields.iter().map(|f| f.pos.x).sum::<f32>() / shields.len() as f32;
                    let archers: Vec<_> = w
                        .fighters
                        .iter()
                        .filter(|f| {
                            f.side == Side::Blue
                                && f.troop == TroopKind::Archer
                                && f.stance != Stance::Down
                        })
                        .collect();
                    let mut now_reaching = false;
                    for e in w.fighters.iter().filter(|f| {
                        f.side == Side::Red
                            && f.troop != TroopKind::Archer
                            && f.stance != Stance::Down
                    }) {
                        if e.pos.x < line_x {
                            past_steps += 1;
                        }
                        if archers.iter().any(|a| e.pos.distance(a.pos) < 2.5) {
                            now_reaching = true;
                        }
                    }
                    if now_reaching && !was_reaching {
                        reaching += 1;
                    }
                    was_reaching = now_reaching;
                }
            }
            minutes += f64::from(w.tick) / 3600.0;
            switches += driver
                .minds
                .iter()
                .map(|m| u64::from(m.off_policy_swaps))
                .sum::<u64>();
            match w.winner() {
                Some(Side::Blue) => blue += 1,
                Some(Side::Red) => red += 1,
                None => draws += 1,
            }
            for f in &w.fighters {
                if f.side == Side::Blue && f.troop == TroopKind::Archer {
                    archer_all += 1;
                    if f.stance != Stance::Down {
                        archer_up += 1;
                    }
                }
                if f.side == Side::Red {
                    red_all += 1;
                    if f.stance == Stance::Down {
                        red_down += 1;
                    }
                }
                if f.side == Side::Blue {
                    blue_all += 1;
                    if f.stance == Stance::Down {
                        blue_down += 1;
                    }
                }
            }
        }
        println!(
            "{name} x{seeds}: blue {blue} red {red} draws {draws} | blue archers up {archer_up}/{archer_all} | dead blue {blue_down}/{blue_all} ({:.3}) red {red_down}/{red_all} ({:.3}) exchange {:.2} | reaching-archer events {reaching} past-line enemy-seconds {:.1} | off-policy swaps {switches} ({:.2}/min)",
            blue_down as f64 / blue_all.max(1) as f64,
            red_down as f64 / red_all.max(1) as f64,
            red_down as f64 / blue_down.max(1) as f64,
            past_steps as f64 / 60.0,
            switches as f64 / minutes.max(0.01)
        );
    }
}

#[test]
fn holding_guard_is_free_and_spamming_it_drains_stamina() {
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 20.0, 0.0),
    ]);
    let mut events = Vec::new();
    for _ in 0..(20 * 60) {
        w.step(
            &[
                Command {
                    face: Vec2::X,
                    guard: true,
                    ..Command::default()
                },
                Command::default(),
            ],
            &mut events,
        );
    }
    // M5 reconciliation: holding a guard costs pace, not breath; the
    // M4 hold drain is retired so a shield under fire is charged once
    // per blocked blow, not for standing behind its shield.
    assert!(
        w.fighters[0].stamina > 90.0,
        "holding guard 20s left stamina {}",
        w.fighters[0].stamina
    );
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0),
        spawn(Side::Red, TroopKind::Warrior, 20.0, 0.0),
    ]);
    for step in 0..240 {
        w.step(
            &[
                Command {
                    face: Vec2::X,
                    guard: step % 2 == 0,
                    ..Command::default()
                },
                Command::default(),
            ],
            &mut events,
        );
    }
    assert!(
        w.fighters[0].stamina < 60.0,
        "guard spam left stamina {}",
        w.fighters[0].stamina
    );
}

#[test]
fn a_timed_intercept_costs_less_than_holding_through_the_volley() {
    let mut held = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    shoot_at(&mut held, 150);
    let mut timed = world(vec![
        spawn(Side::Blue, TroopKind::Archer, -10.0, 0.0),
        spawn(Side::Red, TroopKind::Shield, 0.0, 0.0),
    ]);
    let mut events = Vec::new();
    for step in 0..150 {
        timed.step(
            &[
                Command {
                    face: Vec2::X,
                    shoot_pressed: step == 0,
                    shoot_held: step < 90,
                    ..Command::default()
                },
                Command {
                    face: Vec2::NEG_X,
                    guard: step >= 105,
                    ..Command::default()
                },
            ],
            &mut events,
        );
    }
    assert_eq!(timed.fighters[1].health, 100.0, "timed raise missed");
    assert!(
        timed.fighters[1].guard > held.fighters[1].guard,
        "timed guard {} vs held {}",
        timed.fighters[1].guard,
        held.fighters[1].guard
    );
    assert!(
        timed.fighters[1].stamina > held.fighters[1].stamina,
        "timed stamina {} vs held {}",
        timed.fighters[1].stamina,
        held.fighters[1].stamina
    );
}

#[test]
fn an_empty_quiver_archer_scavenges_on_its_own() {
    // Empty archers fetch arrows (Mitchell, 2026-12-31: commanded
    // archers never picked arrows up). An empty quiver overrides
    // the scavenge safety gate, under hold as under advance: she
    // walks to the fallen quiver behind her rather than standing
    // empty under orders. (This test asserted the opposite before
    // that change.)
    for order in [Order::Hold, Order::Advance] {
        let mut s = spawn(Side::Red, TroopKind::Archer, 8.0, 0.0);
        s.order = Some(order);
        s.arrows = Some(0);
        let mut fallen = spawn(Side::Red, TroopKind::Archer, 14.0, 0.0);
        fallen.arrows = Some(9);
        let mut w = world(vec![
            spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0),
            s,
            fallen,
        ]);
        w.fighters[2].stance = Stance::Down;
        w.fighters[2].health = 0.0;
        let mut driver = Driver::new(&w, 7);
        let mut events = Vec::new();
        for _ in 0..(12 * 60) {
            driver.step(&mut w, Command::default(), &mut events);
            if w.fighters[1].arrows_left > 0 {
                break;
            }
        }
        assert!(
            w.fighters[1].arrows_left > 0,
            "{order:?} never scavenged, still at {}",
            w.fighters[1].pos.x
        );
    }
}

#[test]
fn field_arrows_and_quiet_replenish_refill_the_quiver() {
    let mut s = spawn(Side::Blue, TroopKind::Archer, 0.0, 0.0);
    s.arrows = Some(0);
    let mut w = world(vec![s, spawn(Side::Red, TroopKind::Warrior, 60.0, 0.0)]);
    w.field_arrows.push(Vec2::new(0.5, 0.0));
    let mut events = Vec::new();
    w.step(&[Command::default(), Command::default()], &mut events);
    assert!(w.fighters[0].arrows_left >= 1, "field arrow not picked up");
    for _ in 0..(60 * 60) {
        w.step(&[Command::default(), Command::default()], &mut events);
        if w.fighters[0].arrows_left >= 4 {
            break;
        }
    }
    assert!(
        w.fighters[0].arrows_left >= 4,
        "quiet replenish stalled at {}",
        w.fighters[0].arrows_left
    );
}

/// Guard + quiver measures. Run release ignored measure_guard_quiver.
#[test]
#[ignore = "a measuring run, not a gate"]
fn measure_guard_quiver() {
    use sim::combat::Event;
    for label in ["hold", "timed", "spam"] {
        let (mut blocked, mut hits, mut breaks) = (0u64, 0u64, 0u64);
        let mut stamina_left = 0.0f64;
        for seed in 1..=20u64 {
            let mut spawns = vec![spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0)];
            for i in 0..6 {
                spawns.push(spawn(
                    Side::Red,
                    TroopKind::Archer,
                    14.0,
                    (i as f32 - 2.5) * 1.6,
                ));
            }
            let scenario = Scenario {
                name: "volley".into(),
                spawns,
                player: None,
                stalemate_draw: true,
                line_fight: false,
                objective: Default::default(),
                battlefield: None,
            };
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            driver.possessed = Some(FighterId(0));
            let mut events = Vec::new();
            for step in 0..(45 * 60) {
                let incoming = w.projectiles.iter().any(|a| {
                    a.side == Side::Red
                        && (a.pos.distance(w.fighters[0].pos) < 7.0 || (a.arcing && a.left <= 16))
                });
                let guard = match label {
                    "hold" => true,
                    "spam" => step % 2 == 0,
                    _ => incoming,
                };
                events.clear();
                driver.step(
                    &mut w,
                    Command {
                        face: Vec2::X,
                        guard,
                        ..Command::default()
                    },
                    &mut events,
                );
                for e in &events {
                    match e {
                        Event::Blocked { who, .. } if *who == FighterId(0) => blocked += 1,
                        Event::Hurt { who, .. } if *who == FighterId(0) => hits += 1,
                        Event::GuardBroke { who, .. } if *who == FighterId(0) => breaks += 1,
                        _ => {}
                    }
                }
                if w.fighters[0].stance == Stance::Down {
                    break;
                }
            }
            stamina_left += f64::from(w.fighters[0].stamina);
        }
        println!(
            "shield {label}: blocked {blocked} hits {hits} breaks {breaks} stamina-left {:.1}",
            stamina_left / 20.0
        );
    }
}

#[test]
fn class_stats_are_sweepable_data_with_todays_defaults() {
    // M5 part 1: the class rows live in tuning data, defaults exactly the
    // numbers the fight has always used, so hashes do not move.
    let tuning = Tuning::default();
    let shield = &tuning.classes.shield;
    assert_eq!(
        (shield.health, shield.guard, shield.walk_speed),
        (100.0, 150.0, 2.8)
    );
    assert_eq!((shield.quick_health, shield.heavy_guard), (11.0, 35.0));
    let archer = &tuning.classes.archer;
    assert_eq!((archer.health, archer.guard), (80.0, 60.0));
    assert_eq!(archer.bow.arrows, 20);
    assert_eq!(archer.bow.damage, 25.0);
    // Sweepable: every class and nerve number has a field.
    for name in [
        "classes.shield.guard",
        "classes.warrior.quick_health",
        "classes.archer.bow.damage",
        "classes.archer.bow.draw_steps",
        "nerve.rout_at",
        "nerve.shock_base",
        "engagement.radius",
        "engagement.give_ground_speed",
    ] {
        assert!(
            Tuning::fields().iter().any(|f| f.name == name),
            "no sweepable field {name}"
        );
    }
    // And a swept class number reaches the derived sheet.
    let mut swept = Tuning::default();
    swept.classes.shield.guard = 300.0;
    let w = {
        let scenario = Scenario {
            name: "swept".into(),
            spawns: vec![spawn(Side::Blue, TroopKind::Shield, 0.0, 0.0)],
            player: None,
            stalemate_draw: true,
            line_fight: false,
            objective: Default::default(),
            battlefield: None,
        };
        World::new(&scenario, swept, 7)
    };
    assert_eq!(w.fighters[0].stats.max_guard, 300.0);
}

/// The roadmap cheap test's proxy, not the test: a scripted warrior in
/// `mixed-40`'s player slot fights the nearest enemy and issues a type
/// order every ten seconds, and the measure records that the orders land
/// and the warrior keeps acting while giving them. A script has no
/// attention to run out of; whether Mitchell can fight and order at once
/// is his gate box in the M5 file, not this measure's.
/// Run: cargo test --release -p sim --test troops measure_mixed40_proxy -- --ignored --nocapture
#[test]
#[ignore = "a measuring run, not a gate; the cheap test itself is Mitchell's"]
fn measure_mixed40_proxy() {
    use sim::combat::Event;
    use sim::scenario_file::ScenarioFile;
    use std::path::Path;
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/scenarios");
    let file = ScenarioFile::find(Path::new(folder), "mixed-40").expect("mixed-40 loads");
    for seed in 1..=10u64 {
        let scenario = file.expand(seed);
        let player_at = scenario.player.expect("mixed-40 has a player slot");
        let mut world = World::new(&scenario, Tuning::default(), seed);
        let me = world.fighters[player_at].id;
        let mut driver = Driver::new(&world, seed);
        driver.possessed = Some(me);
        let mut events = Vec::new();
        let orders = [
            (TroopKind::Archer, Order::Hold),
            (TroopKind::Shield, Order::Advance),
            (TroopKind::Archer, Order::Advance),
            (TroopKind::Warrior, Order::FallBack),
            (TroopKind::Warrior, Order::Advance),
        ];
        let (mut given, mut landed, mut actions, mut caused, mut waiting, mut live) =
            (0, 0, 0, 0, 0, 0);
        let mut last_event = 0u32;
        while !world.is_over() && world.tick < 3600 {
            let own = &world.fighters[player_at];
            // A warrior's job is past the shield line: nearest enemy who
            // is not a shield, else the nearest shield.
            let enemy = world
                .fighters
                .iter()
                .filter(|f| {
                    f.side != own.side && f.stance != Stance::Down && f.troop != TroopKind::Shield
                })
                .min_by(|a, b| a.pos.distance(own.pos).total_cmp(&b.pos.distance(own.pos)))
                .or_else(|| {
                    world
                        .fighters
                        .iter()
                        .filter(|f| f.side != own.side && f.stance != Stance::Down)
                        .min_by(|a, b| a.pos.distance(own.pos).total_cmp(&b.pos.distance(own.pos)))
                });
            let (face, distance) = enemy.map_or((Vec2::X, f32::MAX), |e| {
                (e.pos - own.pos, e.pos.distance(own.pos))
            });
            if own.stance != Stance::Down {
                live += 1;
                if distance > 2.15 && world.tick.saturating_sub(last_event) > 120 {
                    waiting += 1;
                }
            }
            let mut command = Command {
                face,
                mv: if distance > 1.85 {
                    // Round the shield line, not through it.
                    (face.normalize_or_zero() + face.normalize_or_zero().perp() * 0.45)
                        .normalize_or_zero()
                } else {
                    Vec2::ZERO
                },
                guard: distance <= 2.15 && own.stamina < 30.0,
                attack_pressed: distance <= 1.85
                    && matches!(own.stance, Stance::Ready | Stance::Guarding)
                    && own.stamina >= 12.0,
                ..Command::default()
            };
            // An order every ten seconds, whatever the fight is doing:
            // the feasibility question is whether giving it costs the
            // warrior its fight, which the action count answers.
            if world.tick > 0 && world.tick.is_multiple_of(600) {
                let (kind, order) = orders[given % orders.len()];
                command.order = Some((kind, order));
                given += 1;
                driver.step(&mut world, command, &mut events);
                if world.order(Side::Blue, kind) == Some(order) {
                    landed += 1;
                }
            } else {
                driver.step(&mut world, command, &mut events);
            }
            for event in events.drain(..) {
                let mine = match event {
                    Event::WindUpStarted { who, .. } => who == me,
                    Event::Hurt { by, .. }
                    | Event::Fell { by, .. }
                    | Event::Blocked { by, .. }
                    | Event::GuardBroke { by, .. }
                    | Event::Pinned { by, .. } => by == me,
                    _ => false,
                };
                if mine {
                    last_event = world.tick;
                    caused += 1;
                    if matches!(event, Event::WindUpStarted { .. }) {
                        actions += 1;
                    }
                }
            }
        }
        println!(
            "seed {seed}: winner {:?} ticks {} orders {landed}/{given} landed, \
             warrior actions {actions}, caused events {caused}, no-contact-no-event {:.0}% of live steps (cruder than fun waiting)",
            world.winner(),
            world.tick,
            100.0 * waiting as f32 / live.max(1) as f32
        );
        assert_eq!(landed, given, "an order given mid-fight did not land");
    }
}

/// M6 part 2: splitting the warriors out of a mixed squad is a command,
/// given the same way by a player or the AI.
#[test]
fn splitting_warriors_out_of_a_squad_rides_on_a_command() {
    use sim::command::orders;
    let mut w = world(vec![
        spawn(Side::Blue, TroopKind::Shield, -10.0, -1.0),
        spawn(Side::Blue, TroopKind::Warrior, -10.0, 1.0),
        spawn(Side::Red, TroopKind::Warrior, 10.0, 0.0),
    ]);
    let shields = w.squad_of(FighterId(0)).expect("shield squad");
    let warriors = w.squad_of(FighterId(1)).expect("warrior squad");
    assert!(w.merge_squads(shields, warriors));
    assert_eq!(w.squad(shields).expect("squad").members.len(), 2);
    let command = Command {
        split_squad: Some((shields, TroopKind::Warrior)),
        ..Command::default()
    };
    w.step(&orders([(FighterId(0), command)]), &mut Vec::new());
    let split = w.squad_of(FighterId(1)).expect("split squad");
    assert_ne!(split, shields);
    assert_eq!(w.squad(split).expect("squad").members, vec![FighterId(1)]);
    assert_eq!(w.squad(shields).expect("squad").members, vec![FighterId(0)]);
}
