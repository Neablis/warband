//! Dynamic terrain in a battle (M8): blood and churned ground
//! from the blows a step lands, and the movable bridge's
//! placement rules where soldiers stand. The tile state itself
//! is `terrain::overlay`; this is who may change it and when.
//!
//! Flat battles have no terrain and so no blood state at all —
//! the regression guard. Blood is visual state in the sim, not a
//! view effect, so it is deterministic, hashed and replayable;
//! it never changes pace or routing (its overlay row says so).

use glam::Vec2;

use super::*;
use crate::combat::Event;
use crate::terrain::OverlayKind;

impl World {
    /// Places one movable-bridge tile at `pos`. False on flat
    /// ground, off the grid, over an existing deck, or where a
    /// deck buys nothing (a road). Player and AI placement, when
    /// a verb arrives, goes through this same door (invariant 3).
    pub fn place_bridge(&mut self, pos: Vec2) -> bool {
        let rows = self.tuning.terrain;
        self.terrain
            .as_mut()
            .is_some_and(|terrain| terrain.place_bridge(pos, &rows))
    }

    /// Lifts one bridge tile. Refused while a standing soldier is
    /// on it: a deck is not pulled from under a man's feet, and
    /// nobody is left standing in deep water by an order.
    pub fn remove_bridge(&mut self, pos: Vec2) -> bool {
        if self.bridge_occupied(pos) {
            return false;
        }
        self.terrain
            .as_mut()
            .is_some_and(|terrain| terrain.remove_bridge(pos))
    }

    /// Moves one bridge tile to `to`, atomically: refused where
    /// the deck is occupied or the destination takes no deck,
    /// and a refusal changes nothing.
    pub fn move_bridge(&mut self, from: Vec2, to: Vec2) -> bool {
        if self.bridge_occupied(from) {
            return false;
        }
        let rows = self.tuning.terrain;
        self.terrain
            .as_mut()
            .is_some_and(|terrain| terrain.move_bridge(from, to, &rows))
    }

    fn bridge_occupied(&self, pos: Vec2) -> bool {
        let Some(terrain) = &self.terrain else {
            return false;
        };
        let tile = terrain.tile_at(pos);
        tile.is_some()
            && self
                .fighters
                .iter()
                .any(|f| f.stance != Stance::Down && terrain.tile_at(f.pos) == tile)
    }

    /// Blood and churn from one step's blows, gradual by design:
    /// a hurt (arrow hits included — they arrive as Hurt) leaves
    /// a few points, a fall a small pool, and only death after
    /// death on the same ground soaks it. Deterministic in the
    /// events, which are deterministic in the seed. Only where
    /// terrain stands: flat fights keep no blood state.
    pub(super) fn deform_from_events(&mut self, events: &[Event]) {
        if self.terrain.is_none() {
            return;
        }
        // Victim places first: the terrain borrow and the fighter
        // borrow cannot overlap, and events are few a step.
        let mut splats: Vec<(Vec2, u8, u8)> = Vec::new();
        for event in events {
            let (who, blood, churn) = match *event {
                Event::Hurt { who, amount, .. } => {
                    // Sublinear: a scratch and a killing arrow both
                    // mark the ground, neither floods it.
                    let blood = (2.0 + amount / 8.0).clamp(2.0, 14.0) as u8;
                    (who, blood, (amount / 4.0).clamp(0.0, 8.0) as u8)
                }
                Event::Fell { who, .. } => (who, 24, 16),
                _ => continue,
            };
            if let Some(victim) = self.fighters.iter().find(|f| f.id == who).map(|f| f.pos) {
                splats.push((victim, blood, churn));
            }
        }
        let Some(terrain) = &mut self.terrain else {
            return;
        };
        for (pos, blood, churn) in splats {
            terrain.splat_blood(pos, blood);
            if churn > 0 {
                terrain.add_overlay(pos, OverlayKind::Churned, churn);
            }
        }
    }
}
