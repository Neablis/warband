//! Dynamic terrain (M8): a sparse overlay over the painted grid.
//!
//! The painted tiles are what generation dealt; the overlay is what
//! the battle does to them. Blood where soldiers are hurt and fall,
//! ground churned slow where fighting is heavy, and a movable
//! bridge placed tile by tile over water that was impassable and
//! lifted again to move the crossing. Entries are sparse — only
//! changed tiles are stored, sorted by tile then kind, so iteration
//! and hashing are deterministic and an untouched battlefield
//! carries nothing (invariant 4, and the flat regression guard:
//! no terrain, no overlay, bit-identical).
//!
//! What an overlay kind *does* is its row below, as with terrain
//! kinds (invariant 5): pace factor or override, passability,
//! cover, and whether routing must care. Blood's row is visual
//! only — pace 1, no routing — so a hurt never invalidates a flow
//! field; bridge and churned ground change routes, and bump the
//! routing revision flow fields check. A new deforming state
//! (rubble, fire, a siege ramp) is a variant plus a row.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use super::{ARROW_HEIGHT_METRES, Terrain, TerrainKind};
use crate::tuning::TerrainTuning;

/// One kind of dynamic change to a tile. Identity only; the row
/// below says what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OverlayKind {
    /// Blood from injury and death. Visual state: the ground
    /// remembers where men fell, and walks the same.
    Blood,
    /// Ground churned by heavy fighting: slower to cross.
    Churned,
    /// A movable bridge deck over impassable or slow ground.
    Bridge,
}

impl OverlayKind {
    pub const ALL: [OverlayKind; 3] = [
        OverlayKind::Blood,
        OverlayKind::Churned,
        OverlayKind::Bridge,
    ];

    pub fn name(self) -> &'static str {
        match self {
            OverlayKind::Blood => "blood",
            OverlayKind::Churned => "churned",
            OverlayKind::Bridge => "bridge",
        }
    }

    /// What this kind does, as data. Strength scales the row:
    /// a faint bloodstain and a soaked tile are one kind at two
    /// strengths, a damaged bridge is a bridge at low strength.
    pub fn row(self) -> OverlayRow {
        match self {
            OverlayKind::Blood => OverlayRow {
                pace_factor: 1.0,
                pace_override: None,
                makes_passable: false,
                cover_add: 0.0,
                affects_routing: false,
            },
            OverlayKind::Churned => OverlayRow {
                pace_factor: 0.7,
                pace_override: None,
                makes_passable: false,
                cover_add: 0.0,
                affects_routing: true,
            },
            OverlayKind::Bridge => OverlayRow {
                pace_factor: 1.0,
                // A placed deck walks at the painted bridge row's
                // pace: one bridge number in tuning, not two.
                pace_override: Some(TerrainKind::Bridge),
                makes_passable: true,
                cover_add: 0.0,
                affects_routing: true,
            },
        }
    }
}

/// What one overlay kind does at full strength (255).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverlayRow {
    /// Walk pace multiplier the overlay applies, scaled in by
    /// strength: at strength 0 the tile walks as painted.
    pub pace_factor: f32,
    /// Pace taken from this terrain kind's tuning row instead of
    /// the painted tile's, blended in by strength.
    pub pace_override: Option<TerrainKind>,
    /// The tile may be stood and pathed on despite a painted
    /// movement block (deep water, a low wall). It never overrides
    /// a solid obstacle — a base that blocks sight or projectiles
    /// stays unstandable, deck or no deck.
    pub makes_passable: bool,
    /// Cover added at full strength, scaled by strength.
    pub cover_add: f32,
    /// Whether flow fields must rebuild when this changes. Blood
    /// never does: hurts are frequent and routes do not care.
    pub affects_routing: bool,
}

/// One changed tile: row-major tile index, kind, strength 1..=255.
/// A tile may carry several kinds at once (blood on a bridge).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlayEntry {
    pub tile: u32,
    pub kind: OverlayKind,
    pub strength: u8,
}

/// Strength step at which a routing overlay's change is worth a
/// flow-field rebuild. Churn creeps up by hurts; routes rebuild
/// per bucket crossed, not per blow.
const ROUTING_BUCKET: u8 = 32;

impl Terrain {
    /// Every dynamic change, sorted by tile then kind. Empty on a
    /// battlefield the battle has not touched yet.
    pub fn overlays(&self) -> &[OverlayEntry] {
        &self.overlays
    }

    /// Bumps on any overlay change; the view respawns only its
    /// sparse overlay sprites when this moves.
    pub fn overlay_revision(&self) -> u64 {
        self.overlay_revision
    }

    /// Bumps only when routing-relevant ground changes (bridge,
    /// churned bucket); flow fields answer for one revision.
    pub fn routing_revision(&self) -> u64 {
        self.routing_revision
    }

    fn overlay_index(&self, tile: u32, kind: OverlayKind) -> Result<usize, usize> {
        self.overlays
            .binary_search_by(|entry| (entry.tile, entry.kind).cmp(&(tile, kind)))
    }

    /// Strength of one overlay kind on one tile, 0 where absent.
    pub fn overlay_at_tile(&self, x: usize, y: usize, kind: OverlayKind) -> u8 {
        let Some(index) = self.index(x, y) else {
            return 0;
        };
        self.overlay_strength(index as u32, kind)
    }

    /// Strength of one overlay kind under a place, 0 off the grid.
    pub fn overlay_at(&self, pos: Vec2, kind: OverlayKind) -> u8 {
        self.tile_at(pos)
            .map_or(0, |(x, y)| self.overlay_at_tile(x, y, kind))
    }

    fn overlay_strength(&self, tile: u32, kind: OverlayKind) -> u8 {
        if self.overlays.is_empty() {
            return 0;
        }
        self.overlay_index(tile, kind)
            .map_or(0, |at| self.overlays[at].strength)
    }

    /// Sets one overlay's strength; 0 clears it. True where the
    /// state changed. The one write every deforming rule goes
    /// through, so revisions and sorting cannot be forgotten.
    pub fn set_overlay(&mut self, pos: Vec2, kind: OverlayKind, strength: u8) -> bool {
        let Some((x, y)) = self.tile_at(pos) else {
            return false;
        };
        self.set_overlay_tile(x, y, kind, strength)
    }

    pub fn set_overlay_tile(
        &mut self,
        x: usize,
        y: usize,
        kind: OverlayKind,
        strength: u8,
    ) -> bool {
        let Some(index) = self.index(x, y) else {
            return false;
        };
        let tile = index as u32;
        let old = self.overlay_strength(tile, kind);
        if old == strength {
            return false;
        }
        match self.overlay_index(tile, kind) {
            Ok(at) if strength == 0 => {
                self.overlays.remove(at);
            }
            Ok(at) => self.overlays[at].strength = strength,
            Err(at) => self.overlays.insert(
                at,
                OverlayEntry {
                    tile,
                    kind,
                    strength,
                },
            ),
        }
        self.overlay_revision = self.overlay_revision.wrapping_add(1);
        let row = kind.row();
        // Routing rebuilds on presence changes and bucket
        // crossings, not on every point of creeping churn.
        if row.affects_routing
            && ((old == 0) != (strength == 0) || old / ROUTING_BUCKET != strength / ROUTING_BUCKET)
        {
            self.routing_revision = self.routing_revision.wrapping_add(1);
        }
        true
    }

    /// Adds strength, saturating at 255. True where it changed.
    pub fn add_overlay(&mut self, pos: Vec2, kind: OverlayKind, amount: u8) -> bool {
        let Some((x, y)) = self.tile_at(pos) else {
            return false;
        };
        let old = self.overlay_at_tile(x, y, kind);
        self.set_overlay_tile(x, y, kind, old.saturating_add(amount))
    }

    /// Clears one overlay kind at a place. True where one stood.
    pub fn clear_overlay(&mut self, pos: Vec2, kind: OverlayKind) -> bool {
        self.set_overlay(pos, kind, 0)
    }

    /// Clears every dynamic change: the painted battlefield again.
    pub fn clear_overlays(&mut self) {
        if self.overlays.is_empty() {
            return;
        }
        let routing = self
            .overlays
            .iter()
            .any(|entry| entry.kind.row().affects_routing);
        self.overlays.clear();
        self.overlay_revision = self.overlay_revision.wrapping_add(1);
        if routing {
            self.routing_revision = self.routing_revision.wrapping_add(1);
        }
    }

    /// Blood on the tile under `pos` and its ring: centre full,
    /// orthogonal neighbours a quarter, diagonals an eighth, so
    /// one pool stays small and neighbouring pools only join
    /// where blood has genuinely accumulated. Sparse by
    /// construction — nine tiles at most, saturating.
    pub fn splat_blood(&mut self, pos: Vec2, amount: u8) {
        let Some((cx, cy)) = self.tile_at(pos) else {
            return;
        };
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                let share = match (dx == 0, dy == 0) {
                    (true, true) => amount,
                    (true, false) | (false, true) => amount / 4,
                    (false, false) => amount / 8,
                };
                if share == 0 {
                    continue;
                }
                let (Ok(x), Ok(y)) = (
                    usize::try_from(cx as i64 + dx),
                    usize::try_from(cy as i64 + dy),
                ) else {
                    continue;
                };
                if self.index(x, y).is_some() {
                    let old = self.overlay_at_tile(x, y, OverlayKind::Blood);
                    self.set_overlay_tile(x, y, OverlayKind::Blood, old.saturating_add(share));
                }
            }
        }
    }

    /// Whether a bridge deck may be placed at `pos`: on the grid,
    /// no deck already there, and the deck buys something — the
    /// painted tile blocks movement or walks slower than a bridge.
    /// A road refuses a bridge; deep water and a ford accept one.
    /// A solid obstacle refuses one too: a deck over a building,
    /// high wall, rock or cavern wall would leave a soldier
    /// standing inside it, walkable while sight and arrows still
    /// stop there. A low wall, which stops neither, takes a deck.
    pub fn can_place_bridge(&self, pos: Vec2, rows: &TerrainTuning) -> bool {
        let Some((x, y)) = self.tile_at(pos) else {
            return false;
        };
        if self.overlay_at_tile(x, y, OverlayKind::Bridge) > 0 {
            return false;
        }
        let base = rows.row(self.at(pos));
        !base.blocks_sight
            && !base.blocks_projectiles
            && (base.blocks_move || base.move_mult < rows.bridge.move_mult)
    }

    /// Places one bridge tile at full strength. The crossing a
    /// squad can use is as many tiles as are placed; each is
    /// state the battle owns, not paint generation dealt.
    pub fn place_bridge(&mut self, pos: Vec2, rows: &TerrainTuning) -> bool {
        self.can_place_bridge(pos, rows) && self.set_overlay(pos, OverlayKind::Bridge, u8::MAX)
    }

    /// Lifts one bridge tile: the painted ground rules again.
    /// Occupancy is the world's guard (`World::remove_bridge`);
    /// this is the tile state alone.
    pub fn remove_bridge(&mut self, pos: Vec2) -> bool {
        self.clear_overlay(pos, OverlayKind::Bridge)
    }

    /// Moves one bridge tile, atomically: a refused destination
    /// leaves the deck where it stood.
    pub fn move_bridge(&mut self, from: Vec2, to: Vec2, rows: &TerrainTuning) -> bool {
        if self.overlay_at(from, OverlayKind::Bridge) == 0
            || self.tile_at(from) == self.tile_at(to)
            || !self.can_place_bridge(to, rows)
        {
            return false;
        }
        let strength = self.overlay_at(from, OverlayKind::Bridge);
        self.clear_overlay(from, OverlayKind::Bridge);
        self.set_overlay(to, OverlayKind::Bridge, strength)
    }

    /// Effective walk pace on one tile: the painted row, then each
    /// present overlay's row as `cover_tile` reads them — pace
    /// overrides blended in by strength first, pace factors scaled
    /// in after, so a churned bridge walks at bridge pace slowed
    /// by churn rather than the override wiping the factor out.
    /// A new overlay kind supplies its behaviour through its row
    /// alone; no kind is named here.
    pub(crate) fn pace_tile(&self, x: usize, y: usize, rows: &TerrainTuning) -> f32 {
        let Some(kind) = self.at_tile(x, y) else {
            return 1.0;
        };
        let mut pace = rows.row(kind).move_mult;
        if self.overlays.is_empty() {
            return pace;
        }
        for overlay in OverlayKind::ALL {
            let strength = self.overlay_at_tile(x, y, overlay);
            if strength > 0
                && let Some(override_kind) = overlay.row().pace_override
            {
                let share = f32::from(strength) / 255.0;
                pace += (rows.row(override_kind).move_mult - pace) * share;
            }
        }
        for overlay in OverlayKind::ALL {
            let strength = self.overlay_at_tile(x, y, overlay);
            if strength > 0 {
                let share = f32::from(strength) / 255.0;
                pace *= 1.0 + (overlay.row().pace_factor - 1.0) * share;
            }
        }
        pace
    }

    /// Effective passability: the painted row, or any present
    /// overlay whose row makes the tile passable — over a movement
    /// block only, never inside a solid obstacle (one that blocks
    /// sight or projectiles), whatever overlay state was written.
    pub(crate) fn passable_overlay_tile(&self, x: usize, y: usize, rows: &TerrainTuning) -> bool {
        let Some(kind) = self.at_tile(x, y) else {
            return false;
        };
        let base = rows.row(kind);
        if !base.blocks_move {
            return true;
        }
        if base.blocks_sight || base.blocks_projectiles || self.overlays.is_empty() {
            return false;
        }
        OverlayKind::ALL
            .into_iter()
            .any(|overlay| overlay.row().makes_passable && self.overlay_at_tile(x, y, overlay) > 0)
    }

    /// Effective cover: painted row plus overlay rows' cover.
    pub(crate) fn cover_tile(&self, x: usize, y: usize, rows: &TerrainTuning) -> f32 {
        let Some(kind) = self.at_tile(x, y) else {
            return 0.0;
        };
        let mut cover = rows.row(kind).cover;
        if !self.overlays.is_empty() {
            for overlay in OverlayKind::ALL {
                let strength = self.overlay_at_tile(x, y, overlay);
                if strength > 0 {
                    cover += overlay.row().cover_add * f32::from(strength) / 255.0;
                }
            }
        }
        cover.clamp(0.0, 1.0)
    }

    /// Whether a melee blow from `from` to `to` crosses a solid
    /// obstacle: a crossed tile whose row blocks sight or
    /// projectiles and whose top rises above the blow's line
    /// between the two ground levels (at arrow height, as a flat
    /// shot is judged), so a high wall or building stops a swing
    /// and height strikes over one. A low wall blocks neither and
    /// is fought over. Endpoint tiles count: a man inside a solid
    /// tile is not struck through its wall either.
    pub(crate) fn melee_blocked(&self, from: Vec2, to: Vec2, rows: &TerrainTuning) -> bool {
        let line = |pos: Vec2| self.ground_metres(pos) + ARROW_HEIGHT_METRES;
        let (line_from, line_to) = (line(from), line(to));
        let mut blocked = false;
        self.crossed(from, to, |tile, entered, leaves| {
            if let Some((x, y)) = tile
                && self.at_tile(x, y).is_some_and(|kind| {
                    let row = rows.row(kind);
                    row.blocks_sight || row.blocks_projectiles
                })
            {
                let mid = (entered + leaves.min(1.0)) / 2.0;
                if self.top_at_tile(x, y, rows) > line_from + (line_to - line_from) * mid {
                    blocked = true;
                    return false;
                }
            }
            true
        });
        blocked
    }

    /// Share of walk speed kept at a place, overlay included:
    /// a placed bridge walks at bridge pace, churned ground
    /// slower. Off the grid, flat grass pace.
    pub fn move_mult(&self, pos: Vec2, rows: &TerrainTuning) -> f32 {
        self.tile_at(pos)
            .map_or(rows.grass.move_mult, |(x, y)| self.pace_tile(x, y, rows))
    }

    /// Walk pace on one tile, overlay included.
    pub fn move_mult_tile(&self, x: usize, y: usize, rows: &TerrainTuning) -> f32 {
        self.pace_tile(x, y, rows)
    }

    /// Whether a soldier may stand at a place: painted ground
    /// that does not block, or a bridge deck over ground that
    /// does. Off the grid is flat grass and passable.
    pub fn passable(&self, pos: Vec2, rows: &TerrainTuning) -> bool {
        self.tile_at(pos)
            .is_none_or(|(x, y)| self.passable_overlay_tile(x, y, rows))
    }

    pub fn passable_tile(&self, x: usize, y: usize, rows: &TerrainTuning) -> bool {
        self.passable_overlay_tile(x, y, rows)
    }

    /// Cover conferred at a place, 0 to 1, overlay included.
    pub fn cover(&self, pos: Vec2, rows: &TerrainTuning) -> f32 {
        self.tile_at(pos)
            .map_or(0.0, |(x, y)| self.cover_tile(x, y, rows))
    }
}

impl super::Terrain {
    /// The field's rectangle: origin corner to far corner. Troops
    /// fight inside it; only a rout may leave (escape).
    pub fn bounds(&self) -> (Vec2, Vec2) {
        (
            self.origin,
            self.origin
                + Vec2::new(
                    self.width as f32 * self.tile_metres,
                    self.height as f32 * self.tile_metres,
                ),
        )
    }

    /// `pos` held inside the field, `margin` metres from the edge
    /// so a body does not half-stand off the map.
    pub fn clamp_inside(&self, pos: Vec2, margin: f32) -> Vec2 {
        let (lo, hi) = self.bounds();
        let margin = margin.min(self.tile_metres);
        pos.clamp(lo + Vec2::splat(margin), hi - Vec2::splat(margin))
    }
}
