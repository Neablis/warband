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
        crowd("crowd-500"),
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

/// Soldiers in each of a crowd's ranks.
const FILES: u16 = 50;
const RANKS: u16 = 5;

/// 250 a side in five ranks, levels 1 to 3, with one level 9 champion in the middle of
/// each front rank. The person is the soldier beside the Blue champion.
fn crowd(name: &str) -> Scenario {
    let mut spawns = Vec::new();
    for (side, way) in [(Side::Blue, -1.0), (Side::Red, 1.0)] {
        for rank in 0..RANKS {
            for file in 0..FILES {
                let champion = rank == 0 && file == FILES / 2;
                let level = u8::try_from((rank + file) % 3).map_or(1, |l| l + 1);
                let place = f32::from(file) - f32::from(FILES - 1) / 2.0;
                spawns.push(Spawn {
                    side,
                    level: if champion { 9 } else { level },
                    ai_skill: if champion { 0.8 } else { ORDINARY_SKILL },
                    pos: Vec2::new(way * (3.0 + 1.2 * f32::from(rank)), 1.2 * place),
                    stands: false,
                });
            }
        }
    }
    Scenario {
        name: name.to_owned(),
        spawns,
        player: Some(usize::from(FILES / 2 - 1)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crowd_is_two_hundred_and_fifty_a_side() -> Result<(), &'static str> {
        let crowd = by_name("crowd-500").ok_or("no crowd")?;
        for side in [Side::Blue, Side::Red] {
            let ours: Vec<_> = crowd.spawns.iter().filter(|s| s.side == side).collect();
            assert_eq!(ours.len(), 250, "{side:?}");
            assert_eq!(ours.iter().filter(|s| s.level == 9).count(), 1, "{side:?}");
            for level in 1..=3 {
                assert!(ours.iter().any(|s| s.level == level), "no level {level}");
            }
        }
        let player = crowd.player.and_then(|i| crowd.spawns.get(i));
        let player = player.ok_or("no player")?;
        let front = crowd
            .spawns
            .iter()
            .filter(|s| s.side == Side::Blue)
            .map(|s| s.pos.x)
            .fold(f32::MIN, f32::max);
        assert!((player.pos.x - front).abs() < 0.01, "not in the front rank");
        assert_eq!((player.side, player.level), (Side::Blue, 1));
        Ok(())
    }
}
