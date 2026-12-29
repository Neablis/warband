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
    /// Its AI only turns to face and holds its guard up.
    pub stands: bool,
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
        against_three("one-v-three", false),
        champion_against("champion-v-twenty", 20),
        against_three("still-v-three", true),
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
        stands: false,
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

/// One Blue against three ordinary soldiers, all level 1. With `stands` the lone one
/// only guards and turns, as a measure of what moving is worth: it has no player.
fn against_three(name: &str, stands: bool) -> Scenario {
    let mut spawns = vec![Spawn {
        side: Side::Blue,
        level: 1,
        ai_skill: 0.5,
        pos: Vec2::new(-3.0, 0.0),
        stands,
    }];
    spawns.extend([-1.5, 0.0, 1.5].map(|y| recruit(Vec2::new(3.0, y))));
    Scenario {
        name: name.to_owned(),
        spawns,
        player: (!stands).then_some(0),
    }
}

/// A level 9 champion against `recruits` ordinary soldiers in ranks of five.
pub fn champion_against(name: &str, recruits: u16) -> Scenario {
    let mut spawns = vec![Spawn {
        side: Side::Blue,
        level: 9,
        ai_skill: 0.8,
        pos: Vec2::new(-4.0, 0.0),
        stands: false,
    }];
    spawns.extend((0..recruits).map(|i| {
        let (rank, place) = (f32::from(i / 5), f32::from(i % 5));
        recruit(Vec2::new(3.0 + 1.2 * rank, 1.2 * (place - 2.0)))
    }));
    Scenario {
        name: name.to_owned(),
        spawns,
        player: Some(0),
    }
}

fn recruit(pos: Vec2) -> Spawn {
    Spawn {
        side: Side::Red,
        level: 1,
        ai_skill: ORDINARY_SKILL,
        pos,
        stands: false,
    }
}
