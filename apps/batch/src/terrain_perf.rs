//! The 500-soldier step-cost measure of the terrain report,
//! split from `terrain.rs` for the code-size cap. Same ownership.

use std::time::Instant;

use glam::Vec2;
use sim::battlefield::{ARCHETYPES, generate};
use sim::command::Command;
use sim::commander::AiCommander;
use sim::driver::Driver;
use sim::fighter::Side;
use sim::scenario::{Objective, Scenario, Spawn};
use sim::troops::{Order, TroopKind};
use sim::tuning::Tuning;
use sim::world::World;

pub(super) struct Perf {
    pub(super) flat: StepTimes,
    pub(super) terrain: StepTimes,
    pub(super) overlay_entries: usize,
}

#[derive(Default)]
pub(super) struct StepTimes {
    pub(super) steps: u32,
    pub(super) mean_ms: f64,
    pub(super) p50_ms: f64,
    pub(super) p99_ms: f64,
    pub(super) max_ms: f64,
}

/// 500 soldiers, commanders on both sides, river-bridge terrain
/// against the same spawns flat, first 600 steps (10 seconds:
/// the armies meet and the overlay starts filling). Step cost includes commander
/// cadence decisions, flow fields, blood overlay and the step.
pub(super) fn perf_500(tuning: &Tuning) -> Result<Perf, String> {
    // Companies deploy in the generator's zones: the river's
    // seed-placed column need not leave the old authored spawn
    // lines dry, and the measure is step cost, not spawn luck.
    let mut spec = ARCHETYPES[0].spec(7);
    spec.size = (120.0, 80.0);
    let field = generate(&spec, &tuning.terrain)
        .map_err(|why| format!("terrain perf: perf field: {why}"))?;
    let mut spawns = Vec::new();
    for (side, zone, other) in [
        (Side::Blue, field.deploy_a, field.deploy_b),
        (Side::Red, field.deploy_b, field.deploy_a),
    ] {
        let front = (other.center - zone.center).normalize_or_zero();
        let flank = Vec2::new(-front.y, front.x);
        for (troop, count, ahead) in [
            (TroopKind::Shield, 100, 2.0),
            (TroopKind::Warrior, 75, -5.0),
            (TroopKind::Archer, 75, -12.0),
        ] {
            for i in 0..count {
                let rank = (i / 20) as f32;
                let file = (i % 20) as f32;
                spawns.push(Spawn {
                    side,
                    level: 1,
                    ai_skill: 0.5,
                    pos: zone.center + front * (ahead - rank * 1.2) + flank * ((file - 9.5) * 1.2),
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
    with_terrain.battlefield = Some(spec);
    let (flat, _) = timed(&base, tuning);
    let (terrain, overlay_entries) = timed(&with_terrain, tuning);
    Ok(Perf {
        flat,
        terrain,
        overlay_entries,
    })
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
