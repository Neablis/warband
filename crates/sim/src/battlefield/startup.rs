//! Battle startup on a generated battlefield: generating a
//! scenario's spec under the actual tuning, and checking the
//! authored spawns against the field that roll made.

use glam::Vec2;

use super::{GeneratedBattlefield, generate};
use crate::scenario::{Objective, Scenario};
use crate::terrain::Terrain;
use crate::tuning::TerrainTuning;

/// What battle startup stands on: the generated terrain (`None`
/// only where the scenario omits a battlefield) and the objective
/// with its ring on the generated feature.
pub fn startup(
    scenario: &Scenario,
    rows: &TerrainTuning,
) -> Result<(Option<Terrain>, Objective), String> {
    let generated = for_scenario(scenario, rows)?;
    let mut objective = scenario.objective;
    if let (Objective::HoldGround { center, .. }, Some(generated)) = (&mut objective, &generated) {
        *center = generated.objective;
    }
    Ok((generated.map(|generated| generated.terrain), objective))
}

/// The battlefield a scenario fights on, generated under the
/// caller's actual terrain tuning and sized for its armies and
/// objective where the spec asks dynamic. `None` means the scenario
/// omits a battlefield — flat ground, as shipped. A present spec
/// that cannot generate at this tuning (a 10x10m field passes file
/// validation, then is a 5x5 grid at 2m tiles), or whose authored
/// spawns no longer stand on legal ground on the generated field,
/// is a named error: battle startup must never silently fall back
/// to flat, or fight from spawns the retuned field stranded.
///
/// The generated placement is part of the answer, not decoration:
/// the caller places the objective ring on `objective` (the bridge,
/// pass or town the roll actually made), because retuning
/// `tile_metres` regenerates the field and the ring authored for
/// one tile size is not on the feature at another. Spawns stay
/// authored — formations are the scenario's — but are checked
/// against the generated field here.
fn for_scenario(
    scenario: &Scenario,
    rows: &TerrainTuning,
) -> Result<Option<GeneratedBattlefield>, String> {
    let Some(spec) = &scenario.battlefield else {
        return Ok(None);
    };
    let radius = match scenario.objective {
        Objective::HoldGround { radius, .. } => radius,
        Objective::None => 0.0,
    };
    let generated = generate(&spec.sized_for(scenario.spawns.len(), radius), rows)?;
    check_placement(scenario, &generated, rows)?;
    Ok(Some(generated))
}

/// Authored spawns against the generated field: every spawn on
/// passable ground inside the grid, and each side centred nearer
/// its own deployment than the other side's. A retune that moves
/// the river onto a spawn, rescales a hand map out from under its
/// formations, or swaps the sides' ground is refused by name
/// instead of fought as authored.
fn check_placement(
    scenario: &Scenario,
    generated: &GeneratedBattlefield,
    rows: &TerrainTuning,
) -> Result<(), String> {
    for (index, spawn) in scenario.spawns.iter().enumerate() {
        let on_field = generated.terrain.tile_at(spawn.pos).is_some();
        if !on_field || !generated.terrain.passable(spawn.pos, rows) {
            let ground = if on_field {
                generated.terrain.at(spawn.pos).name()
            } else {
                "off the field"
            };
            return Err(format!(
                "battlefield: spawn {index} ({:?}) at {} stands on {ground} \
                 under terrain.tile_metres {}; the authored spawns were placed \
                 for a different field, so move the spawn or retune \
                 tile_metres back",
                spawn.side, spawn.pos, rows.tile_metres
            ));
        }
    }
    for (side, own, other) in [
        (
            crate::fighter::Side::Blue,
            generated.deploy_a.center,
            generated.deploy_b.center,
        ),
        (
            crate::fighter::Side::Red,
            generated.deploy_b.center,
            generated.deploy_a.center,
        ),
    ] {
        let ours: Vec<Vec2> = scenario
            .spawns
            .iter()
            .filter(|spawn| spawn.side == side)
            .map(|spawn| spawn.pos)
            .collect();
        if ours.is_empty() {
            continue;
        }
        let centre = ours.iter().sum::<Vec2>() / ours.len() as f32;
        if centre.distance(other) < centre.distance(own) {
            return Err(format!(
                "battlefield: {side:?} spawns centre on {centre}, nearer the \
                 other deployment {other} than their own {own} under \
                 terrain.tile_metres {}; the authored spawns were placed for \
                 a different field, so move the spawns or retune \
                 tile_metres back",
                rows.tile_metres
            ));
        }
    }
    Ok(())
}
