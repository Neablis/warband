//! Shared destination flow fields, refreshed at each step's end:
//! squad anchors, advance destinations, side centroids, objective.
//! One field per destination in the cache, however many follow it.

use super::*;
use crate::fighter::Side;
use crate::pathing::FlowCache;
use crate::scenario::Objective;

impl World {
    /// Rebuilds each squad's flow field where the anchor has changed
    /// tile or the terrain rows have moved, and clears them all on
    /// flat ground. Called when a world is made and at each step's
    /// end, so the next step's decisions read a current field; an
    /// anchor moved between steps (placement) is caught by
    /// execution's own check and routed on the spot.
    pub(super) fn refresh_flow_fields(&mut self) {
        if self.terrain.is_none() {
            for extra in &mut self.squad_extra {
                extra.flow = None;
                extra.advance_dest = None;
            }
            self.flow_cache = FlowCache::default();
            return;
        };
        // Destinations first, in a fixed order: each squad's anchor,
        // each squad's advance destination (nearest enemy squad's
        // centroid, so the whole squad shares one field to the
        // fight), each side's enemy centroid for soldiers with no
        // squad, and the objective. The cache builds only where a
        // destination changed tile or routing ground moved.
        let centroids: Vec<Option<Vec2>> = self
            .squads
            .iter()
            .map(|squad| self.squad_centroid(squad))
            .collect();
        let mut destinations: Vec<Vec2> = Vec::new();
        for (at, squad) in self.squads.iter().enumerate() {
            destinations.push(squad.anchor.pos);
            let advance = self
                .squads
                .iter()
                .enumerate()
                .filter(|(_, other)| other.side != squad.side)
                .filter_map(|(other_at, _)| centroids[other_at])
                .min_by(|a, b| {
                    a.distance_squared(squad.anchor.pos)
                        .total_cmp(&b.distance_squared(squad.anchor.pos))
                })
                .or_else(|| self.side_centroid(squad.side.other()));
            // Hysteresis: the destination moves only where the
            // enemy centroid has left its tile by a margin, so a
            // melee centroid jittering across a tile edge does
            // not rebuild the field every step.
            let kept = self.squad_extra[at].advance_dest;
            self.squad_extra[at].advance_dest = match (kept, advance) {
                (Some(old), Some(new))
                    if old.distance(new)
                        <= self.terrain.as_ref().map_or(2.0, |t| t.tile_metres()) * 1.5 =>
                {
                    Some(old)
                }
                (_, advance) => advance,
            };
            // The place it keeps to, not the one just found: with no field for
            // it, everyone who meets a bank works out the whole map alone.
            if let Some(dest) = self.squad_extra[at].advance_dest {
                destinations.push(dest);
            }
        }
        for side in [Side::Blue, Side::Red] {
            if let Some(dest) = self.side_centroid(side.other()) {
                destinations.push(dest);
            }
        }
        if let Objective::HoldGround { center, .. } = self.objective {
            destinations.push(center);
        }
        // Split borrows: the cache builds against the terrain
        // without cloning it every step.
        let Self {
            terrain,
            flow_cache,
            tuning,
            squads,
            squad_extra,
            ..
        } = self;
        let Some(terrain) = terrain.as_ref() else {
            return;
        };
        for dest in destinations {
            flow_cache.field(terrain, &tuning.terrain, dest);
        }
        for (squad, extra) in squads.iter().zip(squad_extra.iter_mut()) {
            let current = extra
                .flow
                .as_ref()
                .is_some_and(|field| field.answers_for(terrain, &tuning.terrain, squad.anchor.pos));
            if !current {
                extra.flow = flow_cache
                    .standing(terrain, &tuning.terrain, squad.anchor.pos)
                    .cloned();
            }
        }
    }

    /// Standing members' centroid, where any stand.
    fn squad_centroid(&self, squad: &Squad) -> Option<Vec2> {
        let mut sum = Vec2::ZERO;
        let mut count = 0u32;
        for id in &squad.members {
            if let Some(f) = self
                .fighters
                .get(usize::try_from(id.0).unwrap_or(usize::MAX))
                .filter(|f| f.stance != Stance::Down)
            {
                sum += f.pos;
                count += 1;
            }
        }
        (count > 0).then(|| sum / count as f32)
    }

    /// Standing fighters of one side, centroid.
    fn side_centroid(&self, side: Side) -> Option<Vec2> {
        let mut sum = Vec2::ZERO;
        let mut count = 0u32;
        for f in self
            .fighters
            .iter()
            .filter(|f| f.side == side && f.stance != Stance::Down)
        {
            sum += f.pos;
            count += 1;
        }
        (count > 0).then(|| sum / count as f32)
    }

    /// Where this squad advances to, refreshed with the fields.
    pub(crate) fn advance_dest(&self, id: SquadId) -> Option<Vec2> {
        self.squad_at(id)
            .and_then(|at| self.squad_extra[at].advance_dest)
    }

    /// The shared field draining to `dest`, where one stands
    /// current. Never builds during a step.
    pub(crate) fn cached_field(&self, dest: Vec2) -> Option<&FlowField> {
        let terrain = self.terrain.as_ref()?;
        self.flow_cache
            .standing(terrain, &self.tuning.terrain, dest)
    }

    /// The shared field draining to this squad's advance
    /// destination, where one stands current.
    pub(crate) fn advance_field(&self, id: SquadId) -> Option<&FlowField> {
        self.advance_dest(id)
            .and_then(|dest| self.cached_field(dest))
    }

    /// Destination fields built so far: sharing is working where
    /// this tracks destinations, not soldiers.
    pub fn flow_field_builds(&self) -> u64 {
        self.flow_cache.builds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{OverlayKind, Terrain, TerrainKind};
    use crate::tuning::Tuning;
    use glam::vec2;

    /// A squad's destination stays put while the enemy only shuffles, and the
    /// ground changes under it all the time. Without a field for the place it
    /// kept, every soldier who met a bank worked out the whole map for himself.
    #[test]
    fn the_place_a_squad_keeps_to_has_a_field_after_the_ground_changes() {
        let duel = crate::scenario::by_name("duel").expect("built in");
        let mut world = World::new(&duel, Tuning::default(), 1);
        world.fighters[0].pos = vec2(-10.0, 0.0);
        world.fighters[1].pos = vec2(9.5, 0.5);
        world.terrain = Some(Terrain::new(2.0, 20, 12, TerrainKind::Grass));
        world.refresh_flow_fields();
        let squad = world.squad_of(FighterId(0)).expect("a squad");
        let kept = world.advance_dest(squad).expect("an enemy to go to");

        world.fighters[1].pos = vec2(10.5, 0.5);
        let terrain = world.terrain.as_mut().expect("terrain");
        assert_ne!(
            terrain.tile_at(kept),
            terrain.tile_at(vec2(10.5, 0.5)),
            "the enemy has to have changed tile"
        );
        assert!(terrain.set_overlay(vec2(0.0, 0.0), OverlayKind::Churned, 200));
        world.refresh_flow_fields();

        assert_eq!(world.advance_dest(squad), Some(kept), "it kept to it");
        assert!(world.advance_field(squad).is_some());
    }
}
