//! The stuck-soldier measure (M8 measurement): watches whether
//! routing works, counting soldiers ordered to move who make no
//! progress toward their slot. Read-only; see `StuckMeasure`.

use glam::Vec2;

use crate::company::SquadOrder;
use crate::execution;
use crate::fighter::{FighterId, Stance};
use crate::world::{STEPS_PER_SECOND, World};

/// Seconds without progress, while ordered to move and still far
/// from the slot, before a soldier counts as stuck. Five seconds is
/// long enough for a bridge queue to shuffle forward and short
/// enough that a sealed order shows in a battle report.
pub const STUCK_SECONDS: u32 = 5;

/// Metres closer to the slot that counts as progress, resetting the
/// stuck clock. A shuffle in a queue is progress; jitter is not.
const PROGRESS_METRES: f32 = 0.25;

/// How far from the slot a soldier must be for standing still to be
/// stuck rather than dressed.
const DRESSED_METRES: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
struct Watched {
    /// The anchor being dressed at; a new anchor resets the clock.
    anchor: Vec2,
    /// Least route cost (or distance, on flat ground) seen since
    /// the clock started.
    best: f32,
    /// Steps since progress of `PROGRESS_METRES` was last made.
    since_progress: u32,
}

/// The stuck-soldier count (M8 measurement): fed the world once a
/// step, it counts soldiers who are ordered to dress at an anchor,
/// are still far from their slot, and have made no progress toward
/// it for `STUCK_SECONDS`. It only reads the world, so a fight is
/// the same watched or not. Part 7's archetype runs report it per
/// battle; a crossing that works counts nobody.
#[derive(Clone, Debug, Default)]
pub struct StuckMeasure {
    watched: Vec<Option<Watched>>,
    /// Ever counted stuck this battle, by fighter id. Kept apart
    /// from the resettable watchers: an anchor change, death, rout
    /// or a non-movement order clears a soldier's clock, never the
    /// record that he was stuck, or a batch count loses every
    /// failure that ended before the battle did.
    ever_stuck: Vec<bool>,
}

impl StuckMeasure {
    pub fn new() -> StuckMeasure {
        StuckMeasure::default()
    }

    /// Watches one step of `world`, before it steps.
    pub fn observe(&mut self, world: &World) {
        if self.watched.len() < world.fighters.len() {
            self.watched.resize(world.fighters.len(), None);
            self.ever_stuck.resize(world.fighters.len(), false);
        }
        let Self {
            watched,
            ever_stuck,
        } = self;
        for f in &world.fighters {
            let at = usize::try_from(f.id.0).unwrap_or(usize::MAX);
            let Some(slot) = watched.get_mut(at) else {
                continue;
            };
            let squad = world.squad_of(f.id);
            let order = squad.and_then(|squad| world.executed_order(squad));
            let advancing = matches!(order, Some(SquadOrder::Advance | SquadOrder::Charge));
            let ordered = f.stance != Stance::Down
                && !f.routed
                && order.is_some_and(|order| {
                    matches!(
                        order,
                        SquadOrder::MoveTo(_)
                            | SquadOrder::HoldRank
                            | SquadOrder::Advance
                            | SquadOrder::Charge
                    )
                });
            if !ordered {
                *slot = None;
                continue;
            }
            // Advancing soldiers are watched against the advance
            // destination and its field's route cost: a bank-slide
            // chase makes no route progress and counts, a bridge
            // detour does and does not.
            let anchor = if advancing {
                squad
                    .and_then(|squad| world.advance_dest(squad))
                    .unwrap_or(f.pos)
            } else {
                squad
                    .and_then(|squad| world.squad(squad))
                    .map_or(f.pos, |squad| squad.anchor.pos)
            };
            if slot.is_some_and(|watched| watched.anchor != anchor) {
                *slot = None;
            }
            let dressed = if advancing {
                anchor
            } else {
                execution::dressed_slot(world, f)
            };
            let distance = f.pos.distance(dressed);
            // Progress is route cost where terrain routes him, plain
            // distance where it does not: the detour to a bridge is
            // progress, though the slot is no nearer.
            let field = if advancing {
                squad.and_then(|s| world.advance_field(s))
            } else {
                squad.and_then(|s| world.flow_field(s))
            };
            let progress = match (&world.terrain, field) {
                (Some(terrain), Some(field)) => field
                    .cost_at(terrain, f.pos)
                    .map_or(distance, |cost| cost + distance.min(terrain.tile_metres())),
                _ => distance,
            };
            if distance <= if advancing { 6.0 } else { DRESSED_METRES } {
                // Dressed: the clock resets, but a soldier counted
                // stuck on the way stays counted for the battle.
                if let Some(watched) = slot {
                    watched.best = progress;
                    watched.since_progress = 0;
                }
                continue;
            }
            match slot {
                None => {
                    *slot = Some(Watched {
                        anchor,
                        best: progress,
                        since_progress: 0,
                    });
                }
                Some(watched) => {
                    if progress < watched.best - PROGRESS_METRES {
                        watched.best = progress;
                        watched.since_progress = 0;
                    } else {
                        watched.since_progress = watched.since_progress.saturating_add(1);
                        if watched.since_progress >= STUCK_SECONDS * u32::from(STEPS_PER_SECOND)
                            && let Some(ever) = ever_stuck.get_mut(at)
                        {
                            *ever = true;
                        }
                    }
                }
            }
        }
    }

    /// Soldiers counted stuck so far this battle, in id order:
    /// the cumulative record, not only those whose watcher still
    /// stands.
    pub fn stuck(&self) -> Vec<FighterId> {
        self.ever_stuck
            .iter()
            .enumerate()
            .filter_map(|(at, ever)| {
                ever.then_some(FighterId(u32::try_from(at).unwrap_or(u32::MAX)))
            })
            .collect()
    }

    /// How many soldiers have counted as stuck so far.
    pub fn stuck_count(&self) -> usize {
        self.stuck().len()
    }
}
