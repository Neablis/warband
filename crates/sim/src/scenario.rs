//! Who stands where when a fight starts.

use glam::Vec2;

use crate::fighter::Side;

#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub side: Side,
    pub level: u8,
    /// 0 to 1.
    pub ai_skill: f32,
    pub pos: Vec2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub name: String,
    pub spawns: Vec<Spawn>,
    /// Which of `spawns` a person controls.
    pub player: Option<usize>,
}
