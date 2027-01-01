//! Picking a squad by click, split from `command.rs` for the
//! code-size cap.

use bevy::prelude::*;
use sim::company::{SquadId, SquadOrder};
use sim::fighter::{Fighter, Stance};
use sim::troops::TroopKind;

use crate::SimState;
use crate::overlay::standing;

/// The squad a command click picks: nearest anchor, or nearest member
/// when the click is on a soldier rather than the line. Within the
/// tuning's pick radius of either, or nothing.
pub(super) fn pick_squad(sim: &SimState, at: Vec2, radius: f32) -> Option<SquadId> {
    let snapshot = sim.world.company_snapshot();
    snapshot
        .squads
        .iter()
        // A dead squad is not selectable: neither its anchor nor its
        // fallen members answer a click.
        .filter(|squad| standing(squad, &sim.world.fighters) > 0)
        .map(|squad| {
            let anchor = squad.anchor.pos.distance(at);
            let member = squad
                .members
                .iter()
                .filter_map(|id| sim.world.fighters.iter().find(|f| f.id == *id))
                .filter(|f| f.stance != Stance::Down)
                .map(|f| f.pos.distance(at))
                .fold(f32::MAX, f32::min);
            (squad.id, anchor.min(member))
        })
        .filter(|(_, near)| *near <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// A squad's type, from its first member: squads start as one type.
pub(super) fn kind_of(fighters: &[Fighter], squad: &sim::company::Squad) -> Option<TroopKind> {
    squad
        .members
        .first()
        .and_then(|id| fighters.iter().find(|f| f.id == *id).map(|f| f.troop))
}

/// Banner-button orders waiting for the command seat's next frame:
/// the panel draws read-only, so this queue is the seam.
#[derive(Default)]
pub(super) struct PanelOrders(Vec<(SquadId, SquadOrder)>);

impl PanelOrders {
    pub(super) fn push(&mut self, squad: SquadId, order: SquadOrder) {
        if self.0.len() < 16 {
            self.0.push((squad, order));
        }
    }
    pub(super) fn take(&mut self) -> Vec<(SquadId, SquadOrder)> {
        std::mem::take(&mut self.0)
    }
}

static PANEL_ORDERS: std::sync::Mutex<PanelOrders> = std::sync::Mutex::new(PanelOrders(Vec::new()));

/// Queues one banner-button order for the squad it was clicked for.
pub fn queue_panel_order(squad: SquadId, order: SquadOrder) {
    if let Ok(mut queued) = PANEL_ORDERS.lock() {
        queued.push(squad, order);
    }
}

pub(super) fn take_panel_orders() -> Vec<(SquadId, SquadOrder)> {
    match PANEL_ORDERS.lock() {
        Ok(mut queued) => queued.take(),
        Err(_) => Vec::new(),
    }
}
