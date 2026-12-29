//! What a fighter is told to do for one step, by a player or by the AI.

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// The default does nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Command {
    /// Which way to walk. Longer than 1 counts as 1.
    pub mv: Vec2,
    /// Which way to turn toward, of any length. Zero keeps the facing.
    pub face: Vec2,
    pub attack_pressed: bool,
    pub attack_held: bool,
    pub guard: bool,
    pub dodge_pressed: bool,
    pub shove_pressed: bool,
}
