//! Gate helpers split from `fun_gate` for the code-size cap.

use glam::Vec2;

use crate::company::{Anchor, SquadOrder};
use crate::fighter::{FighterId, Side};
use crate::tuning::Tuning;

use super::Facts;

/// Agency proxy a live minute for one phase (0 approach, 1 contact,
/// 2 resolution) from pooled facts.
pub fn phase_agency(facts: &Facts, phase: usize) -> Option<f64> {
    let ticks = *facts.phase_ticks.get(phase)?;
    (ticks > 0).then(|| f64::from(facts.phase_agency[phase]) * 3600.0 / f64::from(ticks))
}

/// A rate a minute of fight from a pooled count.
pub fn per_minute(count: u32, facts: &Facts) -> Option<f64> {
    (facts.steps > 0).then(|| f64::from(count) * 3600.0 / f64::from(facts.steps))
}

/// Source swap: the same recipe row emitted as veteran (level), banner
/// (item) and high-CHA rookie (charisma) gives the same field. Returns
/// the largest channel difference across the three at sample distances.
pub fn source_swap_max_diff(tuning: &Tuning) -> f32 {
    use crate::company::{AuraEmitter, AuraSourceId, AuraSourceKind, ItemId};
    use crate::stats::aura;
    let row = &tuning.aura.level;
    let sources = [
        row.source(
            AuraSourceId(1),
            AuraSourceKind::Level,
            AuraEmitter::Troop(FighterId(1)),
            1.0,
        ),
        row.source(
            AuraSourceId(1),
            AuraSourceKind::Item,
            AuraEmitter::Item(ItemId(1)),
            1.0,
        ),
        row.source(
            AuraSourceId(1),
            AuraSourceKind::Charisma,
            AuraEmitter::Troop(FighterId(1)),
            1.0,
        ),
    ];
    let mut worst = 0f32;
    for distance in [0.0, 4.0, 8.0, 12.0, 16.0, 20.0] {
        let fields: Vec<_> = sources
            .iter()
            .map(|source| {
                let resolved = [aura::ResolvedAura {
                    source: source.clone(),
                    pos: Vec2::ZERO,
                    side: Side::Blue,
                }];
                aura::field_for(
                    FighterId(2),
                    Vec2::new(distance, 0.0),
                    Side::Blue,
                    &resolved,
                    &tuning.aura,
                )
                .channels
            })
            .collect();
        for pair in fields.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            worst = worst
                .max((a.latency - b.latency).abs())
                .max((a.correction - b.correction).abs())
                .max((a.discipline - b.discipline).abs())
                .max((a.nerve - b.nerve).abs())
                .max((a.recovery - b.recovery).abs());
        }
    }
    worst
}

/// The anchor a preset drag would issue, for tests that a `MoveTo`
/// dresses where it says. Kept beside the arms that measure presets.
pub fn preset_anchor(pos: Vec2, facing: Vec2, width: f32) -> SquadOrder {
    SquadOrder::MoveTo(Anchor {
        pos,
        facing,
        width,
        shape: Default::default(),
    })
}
