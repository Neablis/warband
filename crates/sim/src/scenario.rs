//! Who stands where when a fight starts.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::battlefield::BattlefieldSpec;
use crate::fighter::Side;
use crate::library::SkillId;
use crate::scenario_file::ScenarioFile;
use crate::soldier::Identity;
use crate::stats::{Abilities, StatModifier};
use crate::troops::{Order, TroopKind};

/// The skill of an ordinary soldier, who has the habits of one (see `ai`).
pub const ORDINARY_SKILL: f32 = 0.2;

/// How `Side` is written down, in scenario files and fight logs.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Side")]
pub(crate) enum SideData {
    Blue,
    Red,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spawn {
    #[serde(with = "SideData")]
    pub side: Side,
    pub level: u8,
    /// 0 to 1.
    pub ai_skill: f32,
    pub pos: Vec2,
    /// Its AI only turns to face and holds its guard up.
    pub stands: bool,
    #[serde(default, skip_serializing_if = "is_warrior")]
    pub troop: TroopKind,
    /// The order this fighter's type starts under, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Order>,
    #[serde(default, skip_serializing_if = "is_no")]
    pub fire_anyway: bool,
    /// Arrows carried, where the scenario gives fewer (or more) than the bow's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrows: Option<u16>,
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        with = "crate::skills::by_key::list"
    )]
    pub skills: Vec<SkillId>,
    /// Proxy scores, where a scenario says so; otherwise `attributes::placed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<Abilities>,
    /// Gear-shaped modifiers to the derived sheet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<StatModifier>,
    /// Who this is; empty for nobody in particular.
    #[serde(default, skip_serializing_if = "Identity::is_empty")]
    pub identity: Identity,
}

fn is_warrior(kind: &TroopKind) -> bool {
    *kind == TroopKind::Warrior
}

fn is_none_objective(value: &Objective) -> bool {
    *value == Objective::None
}
fn is_no(value: &bool) -> bool {
    !*value
}

/// A fight as it starts: what a `ScenarioFile` expands to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Objective {
    #[default]
    None,
    HoldGround {
        center: Vec2,
        radius: f32,
        hold_steps: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub name: String,
    pub spawns: Vec<Spawn>,
    /// Which of `spawns` a person controls.
    pub player: Option<usize>,
    /// A fight in a batch with no blow landed for 20 seconds is a draw.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub stalemate_draw: bool,
    #[serde(default, skip_serializing_if = "is_no")]
    pub line_fight: bool,
    #[serde(default, skip_serializing_if = "is_none_objective")]
    pub objective: Objective,
    /// The battlefield asked for, if any. Absent is flat ground and
    /// exactly the battle there has always been (M8 regression
    /// guard); present, `World` generates its terrain from this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battlefield: Option<BattlefieldSpec>,
}

fn yes() -> bool {
    true
}

/// Left out of what is written when it is the usual one.
fn is_yes(value: &bool) -> bool {
    *value
}

/// The shipped files as they were when this was compiled, for tests. Programs read
/// the folder instead.
macro_rules! shipped {
    ($($name:literal),*) => {
        [$(($name, include_str!(concat!("../../../content/scenarios/", $name, ".ron")))),*]
    };
}

const SHIPPED: [(&str, &str); 8] = shipped!(
    "duel",
    "duel-veteran",
    "duel-master",
    "champions",
    "one-v-three",
    "champion-v-ten",
    "still-v-three",
    "crowd-500"
);

fn shipped_file(name: &str) -> Option<ScenarioFile> {
    let (name, text) = SHIPPED.iter().find(|(n, _)| *n == name)?;
    let mut file = ScenarioFile::from_ron(text).ok()?;
    file.name = (*name).to_owned();
    Some(file)
}

/// The shipped scenarios, each expanded under seed 0: none of them leaves
/// anything to chance.
pub fn builtin() -> Vec<Scenario> {
    SHIPPED
        .iter()
        .filter_map(|(name, _)| by_name(name))
        .collect()
}

pub fn by_name(name: &str) -> Option<Scenario> {
    shipped_file(name).map(|file| file.expand(0))
}

/// `champion-v-ten` with `recruits` in place of its ten.
pub fn champion_against(name: &str, recruits: u16) -> Scenario {
    let mut file = shipped_file("champion-v-ten");
    if let Some(file) = &mut file {
        file.name = name.to_owned();
        if let Some(group) = file.groups.iter_mut().find(|g| g.id == "recruits") {
            group.count = recruits;
        }
    }
    // The file is compiled in and `builtin_files_all_load` reads it.
    file.map_or_else(
        || Scenario {
            name: name.to_owned(),
            spawns: Vec::new(),
            player: None,
            stalemate_draw: true,
            line_fight: false,
            objective: Objective::None,
            battlefield: None,
        },
        |file| file.expand(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_files_all_load() {
        let names: Vec<_> = builtin().into_iter().map(|s| s.name).collect();
        assert_eq!(names, SHIPPED.map(|(name, _)| name));
    }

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
