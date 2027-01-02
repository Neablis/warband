//! Picking a squad by click, split from `command.rs` for the
//! code-size cap.

use std::cmp::Reverse;

use bevy::prelude::*;
use sim::company::{SquadId, SquadOrder};
use sim::fighter::{Fighter, Stance};
use sim::troops::TroopKind;

use crate::SimState;
use crate::overlay::{fighter_of, standing, weapons_standing};

/// The squad a command click picks: nearest anchor, or nearest member
/// when the click is on a soldier rather than the line. Within the
/// tuning's pick radius of either, or nothing.
pub(super) fn pick_squad(sim: &SimState, at: Vec2, radius: f32) -> Option<SquadId> {
    let snapshot = sim.world.squads_snapshot();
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
                .filter_map(|id| fighter_of(&sim.world.fighters, *id))
                .filter(|f| f.stance != Stance::Down)
                .map(|f| f.pos.distance(at))
                .fold(f32::MAX, f32::min);
            (squad.id, anchor.min(member))
        })
        .filter(|(_, near)| *near <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// The weapon most of a squad's standing members hold, which is what 1, 2
/// and 3 pick it by. A tie goes to the earlier key.
pub(super) fn kind_of(fighters: &[Fighter], squad: &sim::company::Squad) -> Option<TroopKind> {
    weapons_standing(fighters, squad)
        .into_iter()
        .filter(|(_, holding)| *holding > 0)
        // The first of equals, which is the earlier key.
        .min_by_key(|(_, holding)| Reverse(*holding))
        .map(|(kind, _)| kind)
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

#[cfg(test)]
mod tests {
    use sim::scenario_file::ScenarioFile;
    use sim::tuning::Tuning;
    use sim::world::World;

    use super::*;

    /// One squad of `shields`, `swords` and `bows`, and one enemy.
    fn squad_of(shields: u16, swords: u16, bows: u16) -> World {
        let rows: String = [("Shield", shields), ("Warrior", swords), ("Archer", bows)]
            .into_iter()
            .enumerate()
            .filter(|(_, (_, count))| *count > 0)
            .map(|(at, (class, count))| {
                let y = at as f32 * 4.0;
                format!(
                    "(id: \"{class}\", side: Blue, count: {count}, class: {class}, \
                     at: (-5.0, {y:?}), squad: Some(\"Ash Company\")),"
                )
            })
            .collect();
        let file = ScenarioFile::from_ron(&format!(
            "(version: 1, groups: [{rows} \
             (id: \"red\", side: Red, count: 1, at: (5.0, 0.0))])"
        ))
        .unwrap();
        World::new(&file.expand(1), Tuning::default(), 1)
    }

    fn kind(world: &World) -> Option<TroopKind> {
        kind_of(&world.fighters, &world.squads()[0])
    }

    fn down(world: &mut World, of: TroopKind, count: usize) {
        for f in world
            .fighters
            .iter_mut()
            .filter(|f| f.troop == of && f.stance != Stance::Down)
            .take(count)
        {
            f.stance = Stance::Down;
        }
    }

    #[test]
    fn a_squad_is_picked_by_the_weapon_most_still_standing() {
        use TroopKind::{Archer, Shield, Warrior};
        // Shields come first in the squad and are the fewer.
        assert_eq!(kind(&squad_of(1, 3, 0)), Some(Warrior));
        assert_eq!(kind(&squad_of(1, 2, 3)), Some(Archer));
        // A tie goes to the earlier key.
        assert_eq!(kind(&squad_of(2, 2, 2)), Some(Shield));
        assert_eq!(kind(&squad_of(0, 2, 2)), Some(Warrior));
        // The fallen do not count.
        let mut world = squad_of(0, 3, 2);
        down(&mut world, Warrior, 2);
        assert_eq!(kind(&world), Some(Archer));
        down(&mut world, Warrior, 1);
        down(&mut world, Archer, 2);
        assert_eq!(kind(&world), None);
    }
}
