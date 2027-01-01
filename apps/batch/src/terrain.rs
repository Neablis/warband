//! M8 part 7 measurement: generated-battlefield validity,
//! archetype win rates under command, and 500-soldier step cost
//! with terrain against flat. `batch --terrain [--fights N]
//! [--seed S] [--format json]`, wrapped by
//! `scripts/terrain-measure.mjs`.
//!
//! Win rates are fought on freshly generated fields per seed —
//! symmetric companies deployed in the generator's own deploy
//! zones — so the table reads the archetype, not one painting.
//! Two arms: both sides under their AI commander, and blue naive
//! (holding as deployed, no commander) against a commanded red,
//! which is the commanded-beats-naive read on the river.

use std::time::Instant;

use glam::Vec2;
use sim::battlefield::{ARCHETYPES, BattlefieldArchetype, RejectionReason, generate};
use sim::command::Command;
use sim::commander::{AiCommander, DecisionReason};
use sim::driver::Driver;
use sim::fighter::Side;
use sim::pathing::StuckMeasure;
use sim::scenario::{Objective, Scenario, Spawn};
use sim::troops::{Order, TroopKind};
use sim::tuning::Tuning;
use sim::world::World;

use crate::Format;

/// Steps a measured fight may take: two minutes, as `run_many`.
const MAX_STEPS: u32 = 120 * 60;
/// Steps without a blow before a measured fight is a stalemate.
const QUIET_STEPS: u32 = 20 * 60;

pub(crate) fn terrain_report(tuning: &Tuning, fights: u32, seed: u64, format: Format) -> String {
    let validity = validity_sample(tuning);
    // Arms are independent and deterministic per seed, so they
    // fight in parallel; results are gathered in archetype order
    // whatever order threads finish in.
    let jobs = std::thread::available_parallelism().map_or(1, usize::from);
    let mut rows: Vec<(&str, Arm, Arm)> = Vec::new();
    let mut pending: Vec<(&BattlefieldArchetype, bool)> = ARCHETYPES
        .iter()
        .flat_map(|archetype| [(archetype, true), (archetype, false)])
        .collect();
    let mut done: Vec<(&str, bool, Arm)> = Vec::new();
    while !pending.is_empty() {
        let batch: Vec<_> = pending.drain(..jobs.min(pending.len())).collect();
        let results: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = batch
                .iter()
                .map(|(archetype, commanded)| {
                    scope.spawn(move || {
                        (
                            archetype.name,
                            *commanded,
                            arm(archetype, tuning, seed, fights, *commanded),
                        )
                    })
                })
                .collect();
            handles
                .into_iter()
                .zip(batch.iter())
                .map(|(handle, (archetype, commanded))| {
                    // A panicked arm thread reruns inline: arms
                    // are deterministic, so the report is the same.
                    handle.join().unwrap_or_else(|_| {
                        (
                            archetype.name,
                            *commanded,
                            arm(archetype, tuning, seed, fights, *commanded),
                        )
                    })
                })
                .collect()
        });
        done.extend(results);
    }
    for archetype in ARCHETYPES {
        let take = |done: &mut Vec<(&str, bool, Arm)>, commanded: bool| {
            done.iter()
                .position(|(name, arm_commanded, _)| {
                    *name == archetype.name && *arm_commanded == commanded
                })
                .map_or_else(Arm::default, |at| done.remove(at).2)
        };
        let commanded = take(&mut done, true);
        let naive = take(&mut done, false);
        rows.push((archetype.name, commanded, naive));
    }
    let perf = perf_500(tuning);
    match format {
        Format::Json => json(&validity, &rows, &perf, fights, seed),
        Format::Text => text(&validity, &rows, &perf, fights, seed),
    }
}

struct Validity {
    sampled: u32,
    valid: u32,
    rerolls: u32,
    reroll_max: u32,
    rejections: Vec<(RejectionReason, u32)>,
    failures: Vec<String>,
}

/// The 1000-spec sample the battlefield test judges independently;
/// here it is reported: pass rate, re-roll cost, refusal reasons.
fn validity_sample(tuning: &Tuning) -> Validity {
    let rows = &tuning.terrain;
    let (mut valid, mut rerolls, mut reroll_max) = (0, 0, 0);
    let mut rejections: Vec<(RejectionReason, u32)> =
        RejectionReason::ALL.iter().map(|r| (*r, 0)).collect();
    let mut failures = Vec::new();
    for i in 0..1000u64 {
        let archetype = &ARCHETYPES[(i as usize) % ARCHETYPES.len()];
        let mut spec = archetype.spec(i.wrapping_mul(2_654_435_761));
        let size = [64.0, 80.0, 96.0, 120.0][(i as usize / ARCHETYPES.len()) % 4];
        spec.size = (size, size);
        let jitter = ((i * 37) % 50) as f32 / 100.0;
        if spec.forest_density > 0.0 {
            spec.forest_density = (spec.forest_density + jitter - 0.25).clamp(0.05, 0.8);
        }
        if spec.mountain > 0.0 {
            spec.mountain = (spec.mountain + jitter - 0.25).clamp(0.1, 1.0);
        }
        if spec.town > 0.0 {
            spec.town = (spec.town + jitter - 0.25).clamp(0.1, 1.0);
        }
        match generate(&spec, rows) {
            Ok(field) => {
                valid += 1;
                rerolls += field.report.rerolls;
                reroll_max = reroll_max.max(field.report.rerolls);
                for reason in &field.report.rejections {
                    if let Some((_, count)) = rejections.iter_mut().find(|(r, _)| r == reason) {
                        *count += 1;
                    }
                }
            }
            Err(why) => failures.push(format!("{} seed {}: {why}", archetype.name, spec.seed)),
        }
    }
    Validity {
        sampled: 1000,
        valid,
        rerolls,
        reroll_max,
        rejections,
        failures,
    }
}

#[derive(Default)]
struct Arm {
    blue_wins: u32,
    red_wins: u32,
    draws: u32,
    median_seconds: f32,
    stuck_per_fight: f32,
    crossings: u32,
    cover_orders: u32,
    avoid_orders: u32,
}

impl Arm {
    fn fights(&self) -> u32 {
        self.blue_wins + self.red_wins + self.draws
    }
    fn blue_rate(&self) -> f32 {
        self.blue_wins as f32 / self.fights().max(1) as f32
    }
    fn red_rate(&self) -> f32 {
        self.red_wins as f32 / self.fights().max(1) as f32
    }
}

/// One archetype arm over `fights` generated fields. Blue is
/// commanded or naive; red is always commanded, so the naive arm
/// reads what command buys blue against the same opponent.
fn arm(
    archetype: &BattlefieldArchetype,
    tuning: &Tuning,
    seed: u64,
    fights: u32,
    blue_commanded: bool,
) -> Arm {
    let mut arm = Arm::default();
    let mut seconds = Vec::new();
    let mut stuck = 0usize;
    for i in 0..fights {
        let fight_seed = seed + u64::from(i);
        let scenario = archetype_scenario(archetype, tuning, fight_seed);
        let result = fight(&scenario, tuning, fight_seed, blue_commanded, true);
        match result.winner {
            Some(Side::Blue) => arm.blue_wins += 1,
            Some(Side::Red) => arm.red_wins += 1,
            None => arm.draws += 1,
        }
        seconds.push(result.steps as f32 / 60.0);
        stuck += result.stuck;
        arm.crossings += result.crossings;
        arm.cover_orders += result.cover_orders;
        arm.avoid_orders += result.avoid_orders;
    }
    seconds.sort_by(f32::total_cmp);
    arm.median_seconds = seconds.get(seconds.len() / 2).copied().unwrap_or(0.0);
    arm.stuck_per_fight = stuck as f32 / fights.max(1) as f32;
    arm
}

/// Symmetric companies in the generator's deploy zones on a fresh
/// field of this archetype and seed.
fn archetype_scenario(archetype: &BattlefieldArchetype, tuning: &Tuning, seed: u64) -> Scenario {
    let spec = archetype.spec(seed);
    // A refused archetype spec is a generator bug the validity
    // sample reports; the arm still fights, on flat ground at
    // the standard deployments, rather than ending the report.
    let field = generate(&spec, &tuning.terrain).ok();
    let (deploy_a, deploy_b, objective) = match &field {
        Some(field) => (field.deploy_a, field.deploy_b, field.objective),
        None => (
            sim::battlefield::DeployZone {
                center: Vec2::new(-23.0, 1.0),
                radius: 6.0,
            },
            sim::battlefield::DeployZone {
                center: Vec2::new(23.0, 1.0),
                radius: 6.0,
            },
            Vec2::ZERO,
        ),
    };
    let mut spawns = Vec::new();
    // Orientation alternates by seed parity: flat mirror fights
    // favour the east / later-spawned side (KI-20261231-b), so
    // blue deploys west and spawns first on even seeds, east and
    // last on odd ones. Archetype rates then read the ground,
    // not that asymmetry.
    let mirror = seed % 2 == 1;
    let zones = if mirror {
        [(Side::Blue, deploy_b), (Side::Red, deploy_a)]
    } else {
        [(Side::Blue, deploy_a), (Side::Red, deploy_b)]
    };
    for (side, zone) in zones {
        let front = if zone.center.x <= 0.0 { 1.0 } else { -1.0 };
        for (troop, count, ahead) in [
            (TroopKind::Shield, 4, 2.0),
            (TroopKind::Warrior, 12, -1.0),
            (TroopKind::Archer, 6, -4.5),
        ] {
            for i in 0..count {
                spawns.push(Spawn {
                    side,
                    level: 3,
                    ai_skill: 0.5,
                    pos: zone.center
                        + Vec2::new(front * ahead, (i as f32 - (count - 1) as f32 / 2.0) * 1.2),
                    stands: false,
                    troop,
                    order: Some(Order::Hold),
                    fire_anyway: false,
                    arrows: None,
                    skills: Vec::new(),
                    abilities: None,
                    modifiers: Vec::new(),
                });
            }
        }
    }
    if mirror {
        spawns.reverse();
    }
    Scenario {
        name: format!("terrain-{}", archetype.name),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: true,
        // Hold the feature the archetype is about — the bridge,
        // the town centre, the pass — as the shipped scenarios do.
        objective: Objective::HoldGround {
            center: objective,
            radius: 6.0,
            hold_steps: 1800,
        },
        battlefield: field.map(|_| spec),
    }
}

struct FightResult {
    winner: Option<Side>,
    steps: u32,
    stuck: usize,
    crossings: u32,
    cover_orders: u32,
    avoid_orders: u32,
}

fn fight(
    scenario: &Scenario,
    tuning: &Tuning,
    seed: u64,
    blue_commanded: bool,
    red_commanded: bool,
) -> FightResult {
    let mut world = World::new(scenario, tuning.clone(), seed);
    let mut driver = Driver::new(&world, seed);
    let mut blue = AiCommander::new(Side::Blue);
    let mut red = AiCommander::new(Side::Red);
    let mut stuck = StuckMeasure::new();
    let mut events = Vec::new();
    let (mut crossings, mut cover_orders, mut avoid_orders) = (0, 0, 0);
    let mut last_blow = 0;
    while !world.is_over() && world.tick < MAX_STEPS {
        // Both commanders decide on the same snapshot, then both
        // apply: neither reacts to the other's orders this tick.
        // (Sequential decide/apply gave red a systematic edge:
        // blue 10-45% against red 50-75% on every archetype.)
        let blue_decision = blue_commanded.then(|| blue.decide(&world));
        let red_decision = red_commanded.then(|| red.decide(&world));
        for decision in [&blue_decision, &red_decision].into_iter().flatten() {
            for entry in &decision.log {
                match entry.reason {
                    DecisionReason::TerrainCrossing => crossings += 1,
                    DecisionReason::TerrainCover => cover_orders += 1,
                    DecisionReason::TerrainAvoidSlow => avoid_orders += 1,
                    _ => {}
                }
            }
        }
        if let Some(decision) = &blue_decision {
            blue.apply(&mut world, decision);
        }
        if let Some(decision) = &red_decision {
            red.apply(&mut world, decision);
        }
        stuck.observe(&world);
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
        if events.iter().any(|e| {
            matches!(
                e,
                sim::combat::Event::Hurt { .. } | sim::combat::Event::Fell { .. }
            )
        }) {
            last_blow = world.tick;
        }
        if world.tick - last_blow >= QUIET_STEPS {
            break;
        }
    }
    FightResult {
        winner: world.winner(),
        steps: world.tick,
        stuck: stuck.stuck_count(),
        crossings,
        cover_orders,
        avoid_orders,
    }
}

struct Perf {
    flat: StepTimes,
    terrain: StepTimes,
    overlay_entries: usize,
}

#[derive(Default)]
struct StepTimes {
    steps: u32,
    mean_ms: f64,
    p50_ms: f64,
    p99_ms: f64,
    max_ms: f64,
}

/// 500 soldiers, commanders on both sides, river-bridge terrain
/// against the same spawns flat, first 600 steps (10 seconds:
/// the armies meet and the overlay starts filling). Step cost includes commander
/// cadence decisions, flow fields, blood overlay and the step.
fn perf_500(tuning: &Tuning) -> Perf {
    let mut spawns = Vec::new();
    for (side, sign) in [(Side::Blue, -1.0f32), (Side::Red, 1.0)] {
        for (troop, count, ahead) in [
            (TroopKind::Shield, 100, 12.5),
            (TroopKind::Warrior, 75, 19.5),
            (TroopKind::Archer, 75, 26.5),
        ] {
            for i in 0..count {
                let rank = (i / 20) as f32;
                let file = (i % 20) as f32;
                spawns.push(Spawn {
                    side,
                    level: 1,
                    ai_skill: 0.5,
                    pos: Vec2::new(sign * (ahead + rank * 1.2), (file - 9.5) * 1.2),
                    stands: false,
                    troop,
                    order: Some(Order::Advance),
                    fire_anyway: false,
                    arrows: None,
                    skills: Vec::new(),
                    abilities: None,
                    modifiers: Vec::new(),
                });
            }
        }
    }
    let base = Scenario {
        name: "terrain-perf-500".to_owned(),
        spawns,
        player: None,
        stalemate_draw: false,
        line_fight: true,
        objective: Objective::None,
        battlefield: None,
    };
    let mut with_terrain = base.clone();
    let mut spec = ARCHETYPES[0].spec(7);
    spec.size = (120.0, 80.0);
    with_terrain.battlefield = Some(spec);
    let (flat, _) = timed(&base, tuning);
    let (terrain, overlay_entries) = timed(&with_terrain, tuning);
    Perf {
        flat,
        terrain,
        overlay_entries,
    }
}

fn timed(scenario: &Scenario, tuning: &Tuning) -> (StepTimes, usize) {
    let mut world = World::new(scenario, tuning.clone(), 7);
    let mut driver = Driver::new(&world, 7);
    let mut blue = AiCommander::new(Side::Blue);
    let mut red = AiCommander::new(Side::Red);
    let mut events = Vec::new();
    let mut times = Vec::new();
    while !world.is_over() && world.tick < 600 {
        let start = Instant::now();
        let blue_decision = blue.decide(&world);
        let red_decision = red.decide(&world);
        blue.apply(&mut world, &blue_decision);
        red.apply(&mut world, &red_decision);
        events.clear();
        driver.step(&mut world, Command::default(), &mut events);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let overlay_entries = world
        .terrain
        .as_ref()
        .map_or(0, |terrain| terrain.overlays().len());
    let steps = times.len() as u32;
    let mean_ms = times.iter().sum::<f64>() / times.len().max(1) as f64;
    times.sort_by(f64::total_cmp);
    let at = |share: f64| {
        times
            .get(((times.len() as f64 * share) as usize).min(times.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0.0)
    };
    (
        StepTimes {
            steps,
            mean_ms,
            p50_ms: at(0.50),
            p99_ms: at(0.99),
            max_ms: times.last().copied().unwrap_or(0.0),
        },
        overlay_entries,
    )
}

fn text(
    validity: &Validity,
    rows: &[(&str, Arm, Arm)],
    perf: &Perf,
    fights: u32,
    seed: u64,
) -> String {
    let pct = |rate: f32| format!("{:.0}%", rate * 100.0);
    let mut out = format!(
        "terrain measure: {fights} fights an archetype an arm from seed {seed}\n\n\
         validity: {}/{} sampled specs valid, {} re-rolls (max {} a spec)\n",
        validity.valid, validity.sampled, validity.rerolls, validity.reroll_max
    );
    let reasons: Vec<String> = validity
        .rejections
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(reason, count)| format!("{} x{count}", reason.name()))
        .collect();
    if !reasons.is_empty() {
        out += &format!("  refused rolls: {}\n", reasons.join(", "));
    }
    for failure in validity.failures.iter().take(5) {
        out += &format!("  failure: {failure}\n");
    }
    out += "\narchetype      commanded blue/red/draw   naive blue   median  stuck/fight  terrain orders (cross/cover/avoid)\n";
    for (name, commanded, naive) in rows {
        out += &format!(
            "{name:<15} {:>4} / {:>4} / {:>4}        {:>4}        {:>5.0}s  {:>6.2}       {}/{}/{}\n",
            pct(commanded.blue_rate()),
            pct(commanded.red_rate()),
            pct(commanded.draws as f32 / commanded.fights().max(1) as f32),
            pct(naive.blue_rate()),
            commanded.median_seconds,
            commanded.stuck_per_fight,
            commanded.crossings + naive.crossings,
            commanded.cover_orders + naive.cover_orders,
            commanded.avoid_orders + naive.avoid_orders,
        );
        if commanded.blue_rate() < 0.15 || commanded.red_rate() < 0.15 {
            out += &format!(
                "  !! {name}: a side under 15% commanded — generator/scenario bug until proven otherwise\n"
            );
        }
    }
    out += &format!(
        "\nperf 500 ({} steps, commanders both sides): flat mean {:.3}ms p50 {:.3} p99 {:.3} max {:.3}; \
         river_bridge terrain mean {:.3}ms p50 {:.3} p99 {:.3} max {:.3}; overlay entries at end {}\n",
        perf.terrain.steps,
        perf.flat.mean_ms,
        perf.flat.p50_ms,
        perf.flat.p99_ms,
        perf.flat.max_ms,
        perf.terrain.mean_ms,
        perf.terrain.p50_ms,
        perf.terrain.p99_ms,
        perf.terrain.max_ms,
        perf.overlay_entries,
    );
    out
}

fn json(
    validity: &Validity,
    rows: &[(&str, Arm, Arm)],
    perf: &Perf,
    fights: u32,
    seed: u64,
) -> String {
    let arm_json = |arm: &Arm| {
        format!(
            "{{\"blue_wins\":{},\"red_wins\":{},\"draws\":{},\"blue_rate\":{:.4},\"red_rate\":{:.4},\
             \"median_seconds\":{:.1},\"stuck_per_fight\":{:.3},\"crossings\":{},\"cover_orders\":{},\"avoid_orders\":{}}}",
            arm.blue_wins,
            arm.red_wins,
            arm.draws,
            arm.blue_rate(),
            arm.red_rate(),
            arm.median_seconds,
            arm.stuck_per_fight,
            arm.crossings,
            arm.cover_orders,
            arm.avoid_orders,
        )
    };
    let archetypes: Vec<String> = rows
        .iter()
        .map(|(name, commanded, naive)| {
            format!(
                "{{\"name\":\"{name}\",\"commanded\":{},\"naive_blue\":{}}}",
                arm_json(commanded),
                arm_json(naive)
            )
        })
        .collect();
    let rejections: Vec<String> = validity
        .rejections
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(reason, count)| format!("\"{}\":{count}", reason.name()))
        .collect();
    let times = |t: &StepTimes| {
        format!(
            "{{\"steps\":{},\"mean_ms\":{:.4},\"p50_ms\":{:.4},\"p99_ms\":{:.4},\"max_ms\":{:.4}}}",
            t.steps, t.mean_ms, t.p50_ms, t.p99_ms, t.max_ms
        )
    };
    format!(
        "{{\"fights\":{fights},\"seed\":{seed},\"validity\":{{\"sampled\":{},\"valid\":{},\"rerolls\":{},\
         \"reroll_max\":{},\"rejections\":{{{}}}}},\"archetypes\":[{}],\
         \"perf500\":{{\"flat\":{},\"terrain\":{},\"overlay_entries\":{}}}}}",
        validity.sampled,
        validity.valid,
        validity.rerolls,
        validity.reroll_max,
        rejections.join(","),
        archetypes.join(","),
        times(&perf.flat),
        times(&perf.terrain),
        perf.overlay_entries,
    )
}
