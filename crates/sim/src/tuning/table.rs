//! The whole field table: the base rows, the terrain rows, and the spear
//! and shield-wall rows, end to end.

use super::fields::{BASE_FIELDS, Field, real};
use super::terrain::TERRAIN_FIELDS;

/// Each class's weapon shape, and the shape of a shield wall.
static WALL_FIELDS: [Field; 14] = [
    real!(0.5, 3.0, classes.shield.weapon.reach_mult),
    real!(0.1, 2.0, classes.shield.weapon.arc_mult),
    real!(0.0, 10.0, classes.shield.weapon.heavy_push),
    real!(0.5, 3.0, classes.warrior.weapon.reach_mult),
    real!(0.1, 2.0, classes.warrior.weapon.arc_mult),
    real!(0.0, 10.0, classes.warrior.weapon.heavy_push),
    real!(0.5, 3.0, classes.archer.weapon.reach_mult),
    real!(0.1, 2.0, classes.archer.weapon.arc_mult),
    real!(0.0, 10.0, classes.archer.weapon.heavy_push),
    real!(0.5, 3.0, orders.shield_wall_spacing),
    real!(0.0, 3.0, orders.shield_wall_standoff),
    real!(0.0, 1.0, orders.shield_wall_recovery_share),
    real!(0.5, 3.0, orders.shield_wall_thrust_mult),
    real!(0.0, 360.0, orders.shield_wall_turn_rate),
];

const BASE: usize = BASE_FIELDS.len();
const TERRAIN: usize = TERRAIN_FIELDS.len();
const ALL: usize = BASE + TERRAIN + WALL_FIELDS.len();

/// Counts are the arrays' own.
const fn joined() -> [Field; ALL] {
    let mut out = [BASE_FIELDS[0]; ALL];
    let mut i = 0;
    while i < ALL {
        out[i] = if i < BASE {
            BASE_FIELDS[i]
        } else if i < BASE + TERRAIN {
            TERRAIN_FIELDS[i - BASE]
        } else {
            WALL_FIELDS[i - BASE - TERRAIN]
        };
        i += 1;
    }
    out
}

pub(super) static FIELDS: [Field; ALL] = joined();
