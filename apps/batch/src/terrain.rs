//! M8 part 7 measurement: generated-battlefield validity,
//! archetype win rates under command, and 500-soldier step cost
//! with terrain against flat. `batch --terrain [--fights N]
//! [--seed S] [--jobs J] [--format json]`, wrapped by
//! `scripts/terrain-measure.mjs`.
//!
//! Win rates are fought on freshly generated fields per seed —
//! symmetric companies deployed in the generator's own deploy
//! zones — so the table reads the archetype, not one painting.
//! Two arms: both sides under their AI commander, and blue naive
//! (holding as deployed, no commander) against a commanded red,
//! which is the commanded-beats-naive read on the river.

use glam::Vec2;
use sim::battlefield::{ARCHETYPES, BattlefieldArchetype, RejectionReason, generate};
use sim::command::Command;
use sim::commander::{AiCommander, DecisionReason};
use sim::company::Anchor;
use sim::driver::Driver;
use sim::fighter::Side;
use sim::pathing::StuckMeasure;
use sim::scenario::{Objective, Scenario, Spawn};
use sim::troops::{Order, TroopKind};
use sim::tuning::Tuning;
use sim::world::World;

use crate::Format;

#[path = "terrain_perf.rs"]
mod perf;

use perf::{Perf, StepTimes, perf_500};

/// Steps a measured fight may take: two minutes, as `run_many`.
const MAX_STEPS: u32 = 120 * 60;
/// Steps without a blow before a measured fight is a stalemate.
const QUIET_STEPS: u32 = 20 * 60;

/// Arms in flight at once: the `--jobs` the caller asked for, or
/// every core the machine has when they did not ask.
fn arm_jobs(requested: Option<u32>) -> usize {
    requested
        .map_or_else(
            || std::thread::available_parallelism().map_or(1, usize::from),
            |jobs| jobs as usize,
        )
        .max(1)
}

pub(crate) fn terrain_report(
    tuning: &Tuning,
    fights: u32,
    seed: u64,
    requested_jobs: Option<u32>,
    format: Format,
) -> Result<String, String> {
    let validity = validity_sample(tuning);
    // Arms are independent and deterministic per seed, so they
    // fight in parallel; results are gathered in archetype order
    // whatever order threads finish in.
    let jobs = arm_jobs(requested_jobs);
    let mut rows: Vec<(&str, Arm, Arm)> = Vec::new();
    let mut pending: Vec<(&BattlefieldArchetype, bool)> = ARCHETYPES
        .iter()
        .flat_map(|archetype| [(archetype, true), (archetype, false)])
        .collect();
    let mut done: Vec<(&str, bool, Result<Arm, String>)> = Vec::new();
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
    for archetype in ARCHETYPES.iter() {
        let mut take = |commanded: bool| {
            done.iter()
                .position(|(name, arm_commanded, _)| {
                    *name == archetype.name && *arm_commanded == commanded
                })
                .map(|at| done.remove(at).2)
                .unwrap_or_else(|| {
                    Err(format!(
                        "terrain measure: {} {} arm never reported",
                        archetype.name,
                        if commanded { "commanded" } else { "naive" }
                    ))
                })
        };
        // A failed arm fails the measurement in archetype order,
        // whichever thread finished first: its rates would read
        // ground nobody generated.
        let commanded = take(true)?;
        let naive = take(false)?;
        rows.push((archetype.name, commanded, naive));
    }
    let perf = perf_500(tuning)?;
    Ok(match format {
        Format::Json => json(&validity, &rows, &perf, fights, seed),
        Format::Text => text(&validity, &rows, &perf, fights, seed),
    })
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
) -> Result<Arm, String> {
    let mut arm = Arm::default();
    let mut seconds = Vec::new();
    let mut stuck = 0usize;
    for i in 0..fights {
        let fight_seed = seed + u64::from(i);
        let scenario = archetype_scenario(archetype, tuning, fight_seed)?;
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
    Ok(arm)
}

/// Symmetric companies in the generator's deploy zones on a fresh
/// field of this archetype and seed.
fn archetype_scenario(
    archetype: &BattlefieldArchetype,
    tuning: &Tuning,
    seed: u64,
) -> Result<Scenario, String> {
    let spec = archetype.spec(seed);
    // A refused archetype spec is a generator bug: fail the
    // measurement naming it, rather than fight on flat ground
    // and count the result in this archetype's rates.
    let field = generate(&spec, &tuning.terrain).map_err(|why| {
        format!(
            "terrain measure: {} seed {seed}: generation failed: {why}",
            archetype.name
        )
    })?;
    let (deploy_a, deploy_b, objective) = (field.deploy_a, field.deploy_b, field.objective);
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
        let other = if side == Side::Blue {
            zones[1].1.center
        } else {
            zones[0].1.center
        };
        let front = (other - zone.center).normalize_or_zero();
        let flank = Vec2::new(-front.y, front.x);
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
                        + front * ahead
                        + flank * ((i as f32 - (count - 1) as f32 / 2.0) * 1.2),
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
    Ok(Scenario {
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
        battlefield: Some(spec),
    })
}

struct FightResult {
    winner: Option<Side>,
    steps: u32,
    stuck: usize,
    crossings: u32,
    cover_orders: u32,
    avoid_orders: u32,
}

/// `World` starts blue facing east and red west whatever bank
/// each deployed on, so a swapped (odd-seed) deployment would
/// start with both backs to the enemy. Where a squad's anchor
/// faces away from the opposing deployment, re-place it before
/// the battle at the same anchor turned toward that deployment:
/// fighter facings, anchor and homes turn together. Placement
/// leaves the squad executing a move to its anchor, so commands
/// are cleared back to the holding rank it spawned under.
/// Unswapped squads are untouched, positions included.
fn face_opposing_deployment(world: &mut World) {
    let centroid = |side: Side| {
        let (mut sum, mut count) = (Vec2::ZERO, 0.0f32);
        for fighter in world.fighters.iter().filter(|f| f.side == side) {
            sum += fighter.pos;
            count += 1.0;
        }
        (count > 0.0).then(|| sum / count)
    };
    let (Some(blue), Some(red)) = (centroid(Side::Blue), centroid(Side::Red)) else {
        return;
    };
    let squads: Vec<_> = world
        .squads()
        .iter()
        .map(|squad| (squad.id, squad.side, squad.anchor))
        .collect();
    let mut placed = false;
    for (id, side, anchor) in squads {
        let toward = match side {
            Side::Blue => red - blue,
            Side::Red => blue - red,
        };
        let facing = toward.normalize_or_zero();
        if facing == Vec2::ZERO {
            continue;
        }
        if anchor.facing.dot(facing) < 0.99 {
            placed |= world.place_squad_before_battle(id, Anchor { facing, ..anchor });
        }
    }
    if placed {
        world.clear_squad_commands();
    }
}

fn fight(
    scenario: &Scenario,
    tuning: &Tuning,
    seed: u64,
    blue_commanded: bool,
    red_commanded: bool,
) -> FightResult {
    let mut world = World::new(scenario, tuning.clone(), seed);
    face_opposing_deployment(&mut world);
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
        // No quiet cutoff where there is ground to hold: an
        // uncontested capture banks its 30 seconds with no blow
        // struck, past the 20 quiet ones. The overall limit
        // still ends a battle nobody captures.
        if scenario.objective == Objective::None && world.tick - last_blow >= QUIET_STEPS {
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

#[cfg(test)]
#[path = "terrain_tests.rs"]
mod tests;
