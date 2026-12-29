//! Who stands where when a fight starts.

use glam::Vec2;

use crate::fighter::Side;

/// The skill of an ordinary soldier, who has the habits of one (see `ai`).
pub const ORDINARY_SKILL: f32 = 0.2;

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

/// The scenarios that can be asked for by name.
pub fn builtin() -> Vec<Scenario> {
    vec![
        duel("duel", 1, 0.5, ORDINARY_SKILL),
        duel("duel-veteran", 1, 0.5, 0.5),
        duel("duel-master", 1, 0.5, 0.95),
        duel("champions", 9, 0.8, 0.8),
    ]
}

pub fn by_name(name: &str) -> Option<Scenario> {
    builtin().into_iter().find(|s| s.name == name)
}

/// Blue, which a person may control, six metres from Red.
fn duel(name: &str, level: u8, blue_skill: f32, red_skill: f32) -> Scenario {
    let spawn = |side, ai_skill, x| Spawn {
        side,
        level,
        ai_skill,
        pos: Vec2::new(x, 0.0),
    };
    Scenario {
        name: name.to_owned(),
        spawns: vec![
            spawn(Side::Blue, blue_skill, -3.0),
            spawn(Side::Red, red_skill, 3.0),
        ],
        player: Some(0),
    }
}
