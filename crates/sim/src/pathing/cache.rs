//! Shared destination flow fields: one Dijkstra per destination,
//! however many soldiers follow it.

use glam::Vec2;

use super::{FlowField, Terrain, TerrainTuning};

/// How many shared destination fields a battle keeps. Squads,
/// advance destinations and side centroids are a handful; the cap
/// only refuses pathological destination churn, evicting the
/// least recently built in a fixed order (invariant 4).
pub const FLOW_CACHE_FIELDS: usize = 24;

/// Shared destination fields, keyed by destination tile and the
/// terrain revision they were built under: every soldier routing
/// to the same place reads the same field, so a destination costs
/// one Dijkstra however many follow it. Fields are rebuilt only
/// where the destination changes tile or routing ground changes
/// (a placed bridge, churn crossing a bucket); blood and ordinary
/// soldier movement never invalidate one.
#[derive(Clone, Debug, Default)]
pub struct FlowCache {
    fields: Vec<FlowField>,
    /// Builds so far, the measure's numerator: sharing is working
    /// where this stays near the destination count, not the
    /// soldier count.
    builds: u64,
}

impl FlowCache {
    pub fn new() -> FlowCache {
        FlowCache::default()
    }

    /// The field draining to `dest`, built where none current
    /// answers for it.
    pub fn field(&mut self, terrain: &Terrain, rows: &TerrainTuning, dest: Vec2) -> &FlowField {
        if let Some(at) = self
            .fields
            .iter()
            .position(|field| field.answers_for(terrain, rows, dest))
        {
            // Most recently used last; eviction takes the front.
            let field = self.fields.remove(at);
            self.fields.push(field);
            let last = self.fields.len() - 1;
            return &self.fields[last];
        }
        if self.fields.len() >= FLOW_CACHE_FIELDS {
            self.fields.remove(0);
        }
        self.builds = self.builds.saturating_add(1);
        self.fields.push(FlowField::build(terrain, rows, dest));
        let last = self.fields.len() - 1;
        &self.fields[last]
    }

    /// A current field for `dest` where one already stands, never
    /// building: the read path during a step, where destinations
    /// were refreshed at the last step's end.
    pub fn standing(
        &self,
        terrain: &Terrain,
        rows: &TerrainTuning,
        dest: Vec2,
    ) -> Option<&FlowField> {
        self.fields
            .iter()
            .rev()
            .find(|field| field.answers_for(terrain, rows, dest))
    }

    /// Fields built so far.
    pub fn builds(&self) -> u64 {
        self.builds
    }

    /// Fields standing now.
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}
