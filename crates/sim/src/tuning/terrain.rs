//! Terrain numbers (M8 part 1): one row per kind, all of them data.
//! No kind has private code (invariant 5): movement, sight, projectile
//! and cover rules read these fields and nothing else, so a new biome
//! or obstacle is a new row here plus a `TerrainKind` name for it —
//! never a new branch in a rule. Identity (the kind names) stays in
//! `terrain`; every number is here, so a kind can be swept from data.

use serde::{Deserialize, Serialize};

use super::fields::{Field, real};
use crate::terrain::TerrainKind;

/// What one kind of ground does, as data. The same six fields for
/// every kind: a wall, a river and a cavern differ only in values.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainKindRow {
    /// Share of walk speed kept on this ground. 1 is grass pace, a
    /// road is above 1, mud and shallow water below. Where
    /// `blocks_move` is set this is 0 and never read for pace.
    pub move_mult: f32,
    /// Nobody may stand or path here: deep water, buildings, walls.
    pub blocks_move: bool,
    /// Sight does not cross it (subject to height: see
    /// `Terrain::line_of_sight`). Forest does not set this; it is
    /// cover, not a wall.
    pub blocks_sight: bool,
    /// A flat projectile does not cross it. A low wall does not set
    /// this: shots pass it and cover does the work. An arcing shot
    /// clears a blocker shorter than its apex (part 4 reads
    /// `height` for that).
    pub blocks_projectiles: bool,
    /// Protection conferred on a soldier in or behind this tile, as
    /// a share 0 to 1 of a projectile's effect removed. One number,
    /// applied by part 4; shown in the examine panel.
    pub cover: f32,
    /// How tall the obstacle stands above its tile's ground level,
    /// in metres: a low wall about waist height, a high wall above
    /// a head. Ground kinds are 0. This is not the tile's elevation
    /// level (`Terrain::height`); the two add where sight and arcs
    /// are judged.
    pub height: f32,
}

impl TerrainKindRow {
    const fn new(
        move_mult: f32,
        blocks_move: bool,
        blocks_sight: bool,
        blocks_projectiles: bool,
        cover: f32,
        height: f32,
    ) -> TerrainKindRow {
        TerrainKindRow {
            move_mult,
            blocks_move,
            blocks_sight,
            blocks_projectiles,
            cover,
            height,
        }
    }
}

/// The kind table and the tile size. Field order is
/// `TerrainKind::ALL` order, which is also the order of the file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainTuning {
    /// Metres a tile spans. The starting guess is 2: a soldier is
    /// about a third of a tile wide, a bridge a tile or two.
    pub tile_metres: f32,
    pub grass: TerrainKindRow,
    pub mud: TerrainKindRow,
    /// Shallow water: a ford. Slow, never blocking.
    pub shallow: TerrainKindRow,
    /// Deep water: a hard block for everyone (M8 decision 3's
    /// recommendation); the bridge and the ford are the decision.
    pub deep: TerrainKindRow,
    pub forest: TerrainKindRow,
    /// Rock and mountain ground: blocking, sight-stopping cover.
    pub rock: TerrainKindRow,
    pub road: TerrainKindRow,
    pub bridge: TerrainKindRow,
    /// Town ground: streets and yards between buildings.
    pub town: TerrainKindRow,
    pub building: TerrainKindRow,
    pub low_wall: TerrainKindRow,
    pub high_wall: TerrainKindRow,
    pub cavern_floor: TerrainKindRow,
    pub cavern_wall: TerrainKindRow,
    pub sand: TerrainKindRow,
    pub snow: TerrainKindRow,
    pub marsh: TerrainKindRow,
    /// Blocks movement only; lava damage is a future primitive.
    pub lava: TerrainKindRow,
    pub ruin: TerrainKindRow,
    /// The forest row's values: identity differs, numbers do not.
    pub ancient_forest: TerrainKindRow,
    /// The building row's values: identity differs, numbers do not.
    pub stone_hall: TerrainKindRow,
}

impl Default for TerrainTuning {
    fn default() -> Self {
        default_terrain()
    }
}

/// Starting guesses, to be measured per archetype (M8 parts 2, 4, 7);
/// flat-ground scenarios never read them, so no fight moves.
pub(super) fn default_terrain() -> TerrainTuning {
    // move_mult, blocks_move, blocks_sight, blocks_projectiles, cover, height
    TerrainTuning {
        tile_metres: 2.0,
        grass: TerrainKindRow::new(1.0, false, false, false, 0.0, 0.0),
        mud: TerrainKindRow::new(0.55, false, false, false, 0.0, 0.0),
        shallow: TerrainKindRow::new(0.5, false, false, false, 0.0, 0.0),
        deep: TerrainKindRow::new(0.0, true, false, false, 0.0, 0.0),
        forest: TerrainKindRow::new(0.75, false, false, false, 0.4, 0.0),
        rock: TerrainKindRow::new(0.0, true, true, true, 0.5, 2.5),
        road: TerrainKindRow::new(1.25, false, false, false, 0.0, 0.0),
        bridge: TerrainKindRow::new(1.1, false, false, false, 0.0, 0.0),
        town: TerrainKindRow::new(1.0, false, false, false, 0.0, 0.0),
        building: TerrainKindRow::new(0.0, true, true, true, 0.6, 4.0),
        low_wall: TerrainKindRow::new(0.0, true, false, false, 0.5, 1.0),
        high_wall: TerrainKindRow::new(0.0, true, true, true, 0.6, 3.0),
        cavern_floor: TerrainKindRow::new(1.0, false, false, false, 0.0, 0.0),
        cavern_wall: TerrainKindRow::new(0.0, true, true, true, 0.6, 4.0),
        sand: TerrainKindRow::new(0.85, false, false, false, 0.0, 0.0),
        snow: TerrainKindRow::new(0.7, false, false, false, 0.0, 0.0),
        marsh: TerrainKindRow::new(0.45, false, false, false, 0.2, 0.0),
        lava: TerrainKindRow::new(0.0, true, false, false, 0.0, 0.0),
        ruin: TerrainKindRow::new(0.7, false, false, false, 0.35, 0.0),
        ancient_forest: TerrainKindRow::new(0.75, false, false, false, 0.4, 0.0),
        stone_hall: TerrainKindRow::new(0.0, true, true, true, 0.6, 4.0),
    }
}

impl TerrainTuning {
    /// One kind's row. This match is the table, not behaviour: rules
    /// read the row's fields and never match on the kind.
    pub fn row(&self, kind: TerrainKind) -> &TerrainKindRow {
        match kind {
            TerrainKind::Grass => &self.grass,
            TerrainKind::Mud => &self.mud,
            TerrainKind::Shallow => &self.shallow,
            TerrainKind::Deep => &self.deep,
            TerrainKind::Forest => &self.forest,
            TerrainKind::Rock => &self.rock,
            TerrainKind::Road => &self.road,
            TerrainKind::Bridge => &self.bridge,
            TerrainKind::Town => &self.town,
            TerrainKind::Building => &self.building,
            TerrainKind::LowWall => &self.low_wall,
            TerrainKind::HighWall => &self.high_wall,
            TerrainKind::CavernFloor => &self.cavern_floor,
            TerrainKind::CavernWall => &self.cavern_wall,
            TerrainKind::Sand => &self.sand,
            TerrainKind::Snow => &self.snow,
            TerrainKind::Marsh => &self.marsh,
            TerrainKind::Lava => &self.lava,
            TerrainKind::Ruin => &self.ruin,
            TerrainKind::AncientForest => &self.ancient_forest,
            TerrainKind::StoneHall => &self.stone_hall,
        }
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        if !(0.5..=10.0).contains(&self.tile_metres) {
            return Err(format!(
                "tuning: terrain.tile_metres is {}, but must be from 0.5 to 10",
                self.tile_metres
            ));
        }
        for kind in TerrainKind::ALL {
            let row = self.row(kind);
            for (field, value, min, max) in [
                ("move_mult", row.move_mult, 0.0, 3.0),
                ("cover", row.cover, 0.0, 1.0),
                ("height", row.height, 0.0, 20.0),
            ] {
                // NaN is inside no range, so this refuses it too.
                if !(min..=max).contains(&value) {
                    return Err(format!(
                        "tuning: terrain.{}.{field} is {value}, but must be from {min} to {max}",
                        kind.name()
                    ));
                }
            }
        }
        Ok(())
    }
}

/// The terrain rows' sliders (M8 part 1), joined into the field
/// table by `fields`. The three numbers of each kind have sliders;
/// the three blocking flags are shape, not numbers, and have none
/// (the aura banner flag's precedent).
pub(super) static TERRAIN_FIELDS: [Field; 64] = [
    real!(0.5, 10.0, terrain.tile_metres),
    real!(0.0, 3.0, terrain.grass.move_mult),
    real!(0.0, 1.0, terrain.grass.cover),
    real!(0.0, 20.0, terrain.grass.height),
    real!(0.0, 3.0, terrain.mud.move_mult),
    real!(0.0, 1.0, terrain.mud.cover),
    real!(0.0, 20.0, terrain.mud.height),
    real!(0.0, 3.0, terrain.shallow.move_mult),
    real!(0.0, 1.0, terrain.shallow.cover),
    real!(0.0, 20.0, terrain.shallow.height),
    real!(0.0, 3.0, terrain.deep.move_mult),
    real!(0.0, 1.0, terrain.deep.cover),
    real!(0.0, 20.0, terrain.deep.height),
    real!(0.0, 3.0, terrain.forest.move_mult),
    real!(0.0, 1.0, terrain.forest.cover),
    real!(0.0, 20.0, terrain.forest.height),
    real!(0.0, 3.0, terrain.rock.move_mult),
    real!(0.0, 1.0, terrain.rock.cover),
    real!(0.0, 20.0, terrain.rock.height),
    real!(0.0, 3.0, terrain.road.move_mult),
    real!(0.0, 1.0, terrain.road.cover),
    real!(0.0, 20.0, terrain.road.height),
    real!(0.0, 3.0, terrain.bridge.move_mult),
    real!(0.0, 1.0, terrain.bridge.cover),
    real!(0.0, 20.0, terrain.bridge.height),
    real!(0.0, 3.0, terrain.town.move_mult),
    real!(0.0, 1.0, terrain.town.cover),
    real!(0.0, 20.0, terrain.town.height),
    real!(0.0, 3.0, terrain.building.move_mult),
    real!(0.0, 1.0, terrain.building.cover),
    real!(0.0, 20.0, terrain.building.height),
    real!(0.0, 3.0, terrain.low_wall.move_mult),
    real!(0.0, 1.0, terrain.low_wall.cover),
    real!(0.0, 20.0, terrain.low_wall.height),
    real!(0.0, 3.0, terrain.high_wall.move_mult),
    real!(0.0, 1.0, terrain.high_wall.cover),
    real!(0.0, 20.0, terrain.high_wall.height),
    real!(0.0, 3.0, terrain.cavern_floor.move_mult),
    real!(0.0, 1.0, terrain.cavern_floor.cover),
    real!(0.0, 20.0, terrain.cavern_floor.height),
    real!(0.0, 3.0, terrain.cavern_wall.move_mult),
    real!(0.0, 1.0, terrain.cavern_wall.cover),
    real!(0.0, 20.0, terrain.cavern_wall.height),
    real!(0.0, 3.0, terrain.sand.move_mult),
    real!(0.0, 1.0, terrain.sand.cover),
    real!(0.0, 20.0, terrain.sand.height),
    real!(0.0, 3.0, terrain.snow.move_mult),
    real!(0.0, 1.0, terrain.snow.cover),
    real!(0.0, 20.0, terrain.snow.height),
    real!(0.0, 3.0, terrain.marsh.move_mult),
    real!(0.0, 1.0, terrain.marsh.cover),
    real!(0.0, 20.0, terrain.marsh.height),
    real!(0.0, 3.0, terrain.lava.move_mult),
    real!(0.0, 1.0, terrain.lava.cover),
    real!(0.0, 20.0, terrain.lava.height),
    real!(0.0, 3.0, terrain.ruin.move_mult),
    real!(0.0, 1.0, terrain.ruin.cover),
    real!(0.0, 20.0, terrain.ruin.height),
    real!(0.0, 3.0, terrain.ancient_forest.move_mult),
    real!(0.0, 1.0, terrain.ancient_forest.cover),
    real!(0.0, 20.0, terrain.ancient_forest.height),
    real!(0.0, 3.0, terrain.stone_hall.move_mult),
    real!(0.0, 1.0, terrain.stone_hall.cover),
    real!(0.0, 20.0, terrain.stone_hall.height),
];
