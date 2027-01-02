//! A scenario as it is written in `content/scenarios/`, and how it becomes a fight.
//!
//! A file holds groups of fighters in formation. `expand` turns it into the
//! [`Scenario`] a fight starts from, drawing what is left to chance from the seed,
//! so each fight of many is expanded for itself. A file's name is its scenario's.

use std::path::{Path, PathBuf};

use ron::ser::PrettyConfig;
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

use crate::battlefield::BattlefieldSpec;
use crate::dice::Dice;
use crate::fighter::Side;
use crate::library::Library;
use crate::scenario::{Objective, Scenario, Spawn};
use crate::skills;
use crate::troops::Order;

mod groups;

pub use groups::{Class, Exception, Group, Shape, Slot, Terrain};
use groups::{Place, check, room, too_near};

/// The only version of the format there is.
const VERSION: u32 = 1;
/// More than this in one file is taken for a slip of the pen.
const MOST_FIGHTERS: usize = 5000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioFile {
    /// The file's name without its ending, not written inside it.
    #[serde(skip)]
    pub name: String,
    pub version: u32,
    #[serde(default)]
    pub terrain: Terrain,
    /// Fighters are numbered in the order of the groups, then within each.
    pub groups: Vec<Group>,
    /// Who a person controls, if anyone.
    #[serde(default)]
    pub player: Option<Slot>,
    /// A fight in a batch with no blow landed for 20 seconds is a draw. `false`
    /// lets it run to the time limit.
    #[serde(default = "yes")]
    pub stalemate_draw: bool,
    #[serde(default)]
    pub line_fight: bool,
    #[serde(default)]
    pub objective: Objective,
    /// The battlefield asked for (M8). Absent is flat, as shipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battlefield: Option<BattlefieldSpec>,
    /// Not yet: must be left out.
    #[serde(default, skip_serializing)]
    pub player_policy: NotYet,
}

/// A field for what is not built: whether a file has it, whatever it says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NotYet(bool);

impl<'de> Deserialize<'de> for NotYet {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<NotYet, D::Error> {
        IgnoredAny::deserialize(from).map(|_| NotYet(true))
    }
}

fn yes() -> bool {
    true
}

/// A seed of its own for each fighter, far from those the fight's dice use.
fn own_seed(seed: u64, index: u64) -> u64 {
    // SplitMix64's finishing steps.
    let mut x = seed
        .wrapping_add(0x5CE4_A210_F11E_5EED)
        .wrapping_add(index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl ScenarioFile {
    /// Reads and validates a scenario file's text. The error says what is wrong.
    /// The name is left empty.
    pub fn from_ron(text: &str) -> Result<ScenarioFile, String> {
        let file: ScenarioFile = ron::from_str(text).map_err(|e| {
            let line = text.lines().nth(e.span.start.line.saturating_sub(1));
            format!(
                "scenario: {e}, in line `{}`",
                line.unwrap_or_default().trim()
            )
        })?;
        file.validate()?;
        Ok(file)
    }

    #[expect(
        clippy::expect_used,
        reason = "writing a struct of plain values to a string has nothing that can fail"
    )]
    pub fn to_ron(&self) -> String {
        let layout = PrettyConfig::new().new_line("\n");
        ron::ser::to_string_pretty(self, layout).expect("a scenario serializes")
    }

    /// Writes the file into `folder` under its name, unless what would be written
    /// does not load again as this: then nothing is touched. The comment at the
    /// head of an old file is kept. A new copy is renamed over the old one, so a
    /// write cut short leaves the old one whole.
    pub fn save(&self, folder: &Path) -> Result<PathBuf, String> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if self.name.is_empty() || !self.name.chars().all(plain) {
            return Err(format!(
                "the name `{}` must be letters, digits, - and _ only",
                self.name
            ));
        }
        self.validate()?;
        let path = folder.join(format!("{}.ron", self.name));
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        let head: String = old
            .lines()
            .take_while(|line| line.starts_with("//"))
            .map(|line| format!("{line}\n"))
            .collect();
        let text = format!("{head}{}\n", self.to_ron());
        let mut back = ScenarioFile::from_ron(&text)?;
        back.name.clone_from(&self.name);
        if back != *self {
            return Err("scenario: it would not load again as it is".to_owned());
        }
        let new = path.with_extension("ron.tmp");
        std::fs::write(&new, text)
            .and_then(|()| std::fs::rename(&new, &path))
            .map_err(|why| format!("{}: {why}", path.display()))?;
        Ok(path)
    }

    /// The file at `path`, named for it.
    pub fn load(path: &Path) -> Result<ScenarioFile, String> {
        let shown = path.display();
        let text = std::fs::read_to_string(path).map_err(|e| format!("{shown}: {e}"))?;
        let mut file = ScenarioFile::from_ron(&text).map_err(|e| format!("{shown}: {e}"))?;
        file.name = stem(path);
        Ok(file)
    }

    /// `wanted` is a path to a `.ron` file, or the name of one in `folder`.
    pub fn find(folder: &Path, wanted: &str) -> Result<ScenarioFile, String> {
        if wanted.ends_with(".ron") {
            return ScenarioFile::load(Path::new(wanted));
        }
        let path = folder.join(format!("{wanted}.ron"));
        if path.exists() {
            return ScenarioFile::load(&path);
        }
        let names: Vec<String> = paths(folder)
            .map_err(|why| format!("no scenario `{wanted}`: {why} (see --scenarios)"))?
            .iter()
            .map(|p| stem(p))
            .collect();
        Err(format!(
            "no scenario `{wanted}` in {}; there are: {}",
            folder.display(),
            names.join(", ")
        ))
    }

    /// Every file in `folder` in order of name, each loaded or refused.
    pub fn load_folder(folder: &Path) -> Result<Vec<Result<ScenarioFile, String>>, String> {
        Ok(paths(folder)?
            .iter()
            .map(|path| ScenarioFile::load(path))
            .collect())
    }

    /// Refuses what cannot be fought, and what is not built yet.
    pub fn validate(&self) -> Result<(), String> {
        let refuse = |why: String| Err(format!("scenario: {why}"));
        if self.version != VERSION {
            return refuse(format!(
                "version is {}, but must be {VERSION}",
                self.version
            ));
        }
        if self.terrain != Terrain::Flat {
            return refuse(format!("terrain: {:?}, not yet: only Flat", self.terrain));
        }
        if let Err(why) = self.battlefield.as_ref().map_or(Ok(()), |s| s.validate()) {
            return refuse(why);
        }
        if self.player_policy != NotYet::default() {
            return refuse("player_policy, not yet".to_owned());
        }
        let total: usize = self.groups.iter().map(|g| usize::from(g.count)).sum();
        if total == 0 || total > MOST_FIGHTERS {
            return refuse(format!(
                "there are {total} fighters, but must be from 1 to {MOST_FIGHTERS}"
            ));
        }
        for (at, group) in self.groups.iter().enumerate() {
            let id = &group.id;
            if self.groups.iter().take(at).any(|g| g.id == *id) {
                return refuse(format!("two groups are called `{id}`"));
            }
            if let Err(why) = check(group) {
                return refuse(format!("group `{id}`: {why}"));
            }
        }
        for side in [Side::Blue, Side::Red] {
            if !self.groups.iter().any(|g| g.side == side) {
                return refuse(format!("there is nobody on the {side:?} side"));
            }
        }
        if let Some(player) = &self.player {
            let Some(group) = self.groups.iter().find(|g| g.id == player.group) else {
                return refuse(format!("player: there is no group `{}`", player.group));
            };
            if player.slot >= group.count {
                return refuse(format!(
                    "player: slot {} is past the end of group `{}`, which has {} (counted from 0)",
                    player.slot, group.id, group.count
                ));
            }
        }
        self.check_room()
    }

    /// Whether a body of the group at `at` is in the place of another group's,
    /// under any seed.
    pub fn crowds(&self, at: usize) -> bool {
        let Some(group) = self.groups.get(at) else {
            return false;
        };
        let others: Vec<Place> = self
            .groups
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != at)
            .flat_map(|(_, g)| (0..g.count).map(|i| g.place(i)))
            .collect();
        let room = room();
        (0..group.count)
            .map(|i| group.place(i))
            .any(|place| others.iter().any(|other| too_near(&place, other, room)))
    }

    /// Refuses two bodies in one place, under any seed.
    fn check_room(&self) -> Result<(), String> {
        let places: Vec<(&str, Place)> = self
            .groups
            .iter()
            .flat_map(|g| (0..g.count).map(|i| (g.id.as_str(), g.place(i))))
            .collect();
        let room = room();
        for (at, (id, place)) in places.iter().enumerate() {
            for (other_id, other) in places.iter().skip(at + 1) {
                if too_near(place, other, room) {
                    return Err(format!(
                        "scenario: bodies overlap, in groups `{id}` and `{other_id}` near {}",
                        place.pos
                    ));
                }
            }
        }
        Ok(())
    }

    /// The group of each fighter `expand` makes, in its order, under any seed.
    pub(crate) fn group_of_each(&self) -> Vec<&str> {
        self.groups
            .iter()
            .flat_map(|g| (0..g.count).map(|_| g.id.as_str()))
            .collect()
    }

    /// The fight this file makes under `seed`.
    pub fn expand(&self, seed: u64) -> Scenario {
        let library = Library::shipped();
        let mut spawns = Vec::new();
        let mut player = None;
        for group in &self.groups {
            if let Some(slot) = self.player.as_ref().filter(|p| p.group == group.id) {
                player = Some(spawns.len() + usize::from(slot.slot));
            }
            for i in 0..group.count {
                let place = group.place(i);
                let (level, (low, high)) = group.kind(i, &place);
                let mut dice = Dice::new(own_seed(seed, spawns.len() as u64));
                let ai_skill = dice.range(low, high);
                let mut pos = place.pos;
                if place.jitter > 0.0 {
                    pos.x += dice.range(-place.jitter, place.jitter);
                    pos.y += dice.range(-place.jitter, place.jitter);
                }
                spawns.push(Spawn {
                    side: group.side,
                    level,
                    ai_skill,
                    pos,
                    stands: group.stands,
                    troop: group.class.troop(),
                    order: group.order.or(Some(Order::Advance)), // no order written = legacy Advance; Hold is said out loud
                    fire_anyway: group.fire_anyway,
                    arrows: group.arrows,
                    skills: group
                        .skills
                        .iter()
                        .filter_map(|n| skills::from_name(&library.skills, n))
                        .collect(),
                    abilities: group.abilities,
                    modifiers: group.modifiers.clone(),
                    identity: group.identity(i),
                });
            }
        }
        Scenario {
            name: self.name.clone(),
            spawns,
            player,
            stalemate_draw: self.stalemate_draw,
            line_fight: self.line_fight,
            objective: self.objective,
            battlefield: self.battlefield.clone(),
        }
    }
}

/// The `.ron` files in `folder`, in order of name.
fn paths(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let shown = folder.display();
    let entries = std::fs::read_dir(folder).map_err(|e| format!("{shown}: {e}"))?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "ron"))
        .collect();
    paths.sort();
    Ok(paths)
}

fn stem(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}
