//! The eight line-ups as they were before scenarios were files, for replaying the
//! fight logs of that time, which hold a name and no line-up. Never edit them: the
//! shipped files in `content/scenarios` are what changes now.

use glam::Vec2;

use crate::fighter::Side;
use crate::scenario::{Scenario, Spawn};
use crate::soldier::Identity;

/// An ordinary soldier's skill at that time.
const ORDINARY_SKILL: f32 = 0.2;

pub fn by_name(name: &str) -> Option<Scenario> {
    let scenario = match name {
        "duel" => duel(name, 1, 0.5, ORDINARY_SKILL),
        "duel-veteran" => duel(name, 1, 0.5, 0.5),
        "duel-master" => duel(name, 1, 0.5, 0.95),
        "champions" => duel(name, 9, 0.8, 0.8),
        "one-v-three" => against_three(name, false),
        "champion-v-twenty" => champion_against(name, 20),
        "still-v-three" => against_three(name, true),
        "crowd-500" => crowd(name),
        _ => return None,
    };
    Some(scenario)
}

/// Blue, which a person may control, six metres from Red.
fn duel(name: &str, level: u8, blue_skill: f32, red_skill: f32) -> Scenario {
    let spawn = |side, ai_skill, x| Spawn {
        side,
        level,
        ai_skill,
        pos: Vec2::new(x, 0.0),
        stands: false,
        troop: Default::default(),
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    };
    Scenario {
        name: name.to_owned(),
        spawns: vec![
            spawn(Side::Blue, blue_skill, -3.0),
            spawn(Side::Red, red_skill, 3.0),
        ],
        player: Some(0),
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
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
        troop: Default::default(),
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }];
    spawns.extend([-1.5, 0.0, 1.5].map(|y| recruit(Vec2::new(3.0, y))));
    Scenario {
        name: name.to_owned(),
        spawns,
        player: (!stands).then_some(0),
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    }
}

/// A level 9 champion against `recruits` ordinary soldiers in ranks of five.
fn champion_against(name: &str, recruits: u16) -> Scenario {
    let mut spawns = vec![Spawn {
        side: Side::Blue,
        level: 9,
        ai_skill: 0.8,
        pos: Vec2::new(-4.0, 0.0),
        stands: false,
        troop: Default::default(),
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }];
    spawns.extend((0..recruits).map(|i| {
        let (rank, place) = (f32::from(i / 5), f32::from(i % 5));
        recruit(Vec2::new(3.0 + 1.2 * rank, 1.2 * (place - 2.0)))
    }));
    Scenario {
        name: name.to_owned(),
        spawns,
        player: Some(0),
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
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
                    troop: Default::default(),
                    order: None,
                    fire_anyway: false,
                    arrows: None,
                    skills: Vec::new(),
                    abilities: None,
                    modifiers: Vec::new(),
                    identity: Identity::default(),
                });
            }
        }
    }
    Scenario {
        name: name.to_owned(),
        spawns,
        player: Some(usize::from(FILES / 2 - 1)),
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    }
}

fn recruit(pos: Vec2) -> Spawn {
    Spawn {
        side: Side::Red,
        level: 1,
        ai_skill: ORDINARY_SKILL,
        pos,
        stands: false,
        troop: Default::default(),
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 8] = [
        "duel",
        "duel-veteran",
        "duel-master",
        "champions",
        "one-v-three",
        "champion-v-twenty",
        "still-v-three",
        "crowd-500",
    ];

    /// FNV-1a over all eight written out.
    #[test]
    fn nobody_has_edited_them() {
        let text: String = NAMES
            .iter()
            .filter_map(|name| by_name(name))
            .filter_map(|scenario| ron::to_string(&scenario).ok())
            .collect();
        let digest = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
        assert_eq!(format!("{digest:016x}"), "a4485afaccadce1c");
    }
}
