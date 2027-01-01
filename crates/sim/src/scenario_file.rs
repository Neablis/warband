//! A scenario as it is written in `content/scenarios/`, and how it becomes a fight.
//!
//! A file holds groups of fighters in formation. `expand` turns it into the
//! [`Scenario`] a fight starts from, drawing what is left to chance from the seed,
//! so each fight of many is expanded for itself. A file's name is its scenario's.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

use glam::Vec2;
use ron::ser::PrettyConfig;
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize};

use crate::dice::Dice;
use crate::fighter::Side;
use crate::maths;
use crate::scenario::{ORDINARY_SKILL, Objective, Scenario, SideData, Spawn};
use crate::skills::{self, Skill};
use crate::stats::{Abilities, StatModifier};
use crate::troops::{Order, TroopKind};
use crate::tuning::Tuning;

/// The only version of the format there is.
const VERSION: u32 = 1;
/// Levels run from 1 to this.
const TOP_LEVEL: u8 = 20;
/// More than this in one file is taken for a slip of the pen.
const MOST_FIGHTERS: usize = 5000;
/// Metres from the middle that a group may be placed.
const FARTHEST: f32 = 1000.0;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Terrain {
    #[default]
    Flat,
    /// Named so that asking for it says "not yet".
    Hill,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Class {
    /// The warrior of M1-M3, under its old name.
    #[default]
    Fighter,
    Shield,
    Warrior,
    Archer,
}

impl Class {
    pub fn troop(self) -> TroopKind {
        match self {
            Class::Fighter | Class::Warrior => TroopKind::Warrior,
            Class::Shield => TroopKind::Shield,
            Class::Archer => TroopKind::Archer,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: String,
    #[serde(with = "SideData")]
    pub side: Side,
    pub count: u16,
    #[serde(default)]
    pub class: Class,
    /// Dealt out across the formation: whoever is in rank `r` and file `f` takes
    /// the one at `(r + f) % levels.len()`.
    #[serde(default = "lowest_level")]
    pub levels: Vec<u8>,
    /// Each fighter's skill is drawn from the first to the second.
    #[serde(default = "ordinary")]
    pub skill: (f32, f32),
    /// The middle of the front rank, or of the ring or scatter.
    pub at: Vec2,
    #[serde(default)]
    pub shape: Shape,
    /// Their AI only turns to face and holds its guard up.
    #[serde(default)]
    pub stands: bool,
    /// The order this group starts under. It goes to the whole type on the side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<Order>,
    /// Archers may fire with a friend at risk. Default: hold fire.
    #[serde(default, skip_serializing_if = "is_no")]
    pub fire_anyway: bool,
    /// Arrows each of the group carries, overriding the bow's count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrows: Option<u16>,
    /// Fighters who differ from the rest of the group.
    #[serde(default)]
    pub except: Vec<Exception>,
    /// Not yet: must be empty.
    #[serde(default)]
    pub gear: Vec<String>,
    /// Not yet: must be empty.
    #[serde(default)]
    pub skills: Vec<String>,
    /// Proxy scores in place of the class base, for the whole group.
    /// Left out, the class base stands and the fight is as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<Abilities>,
    /// Gear-shaped modifiers to each member's derived sheet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<StatModifier>,
}

/// Ranks run back from the enemy: towards -x for Blue and +x for Red. Files run
/// from -y to +y, and a last rank that is not full is filled from -y.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Shape {
    /// So many ranks deep, as wide as that takes.
    Line { ranks: u16, spacing: f32 },
    /// So many files wide, as deep as that takes.
    Column { files: u16, spacing: f32 },
    /// One at the point, then two, then three.
    Wedge { spacing: f32 },
    /// Evenly round a circle.
    Ring { radius: f32 },
    /// A square block, each moved at random within its own place.
    Scatter { spacing: f32 },
}

impl Default for Shape {
    fn default() -> Self {
        Shape::Line {
            ranks: 1,
            spacing: 1.2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    /// Counted from 0 within the group.
    pub slot: u16,
    pub level: u8,
    pub skill: (f32, f32),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub group: String,
    /// Counted from 0 within the group.
    pub slot: u16,
}

fn yes() -> bool {
    true
}

fn is_no(value: &bool) -> bool {
    !*value
}

fn lowest_level() -> Vec<u8> {
    vec![1]
}

fn ordinary() -> (f32, f32) {
    (ORDINARY_SKILL, ORDINARY_SKILL)
}

/// Where one of a group is meant to stand, before any scattering.
struct Place {
    pos: Vec2,
    rank: u16,
    file: u16,
    /// The most it may be moved each way on each axis.
    jitter: f32,
}

/// The shipped size of a body. A file is checked against this whatever the
/// tuning in force, so that a slider cannot make a file stop loading.
fn diameter() -> f32 {
    2.0 * Tuning::default().body_radius
}

impl Group {
    fn place(&self, i: u16) -> Place {
        let back = match self.side {
            Side::Blue => -1.0,
            Side::Red => 1.0,
        };
        let grid = |files: u16, spacing: f32| {
            let files = files.max(1);
            let (rank, file) = (i / files, i % files);
            let across = f32::from(file) - f32::from(files - 1) / 2.0;
            let offset = Vec2::new(back * (spacing * f32::from(rank)), spacing * across);
            (offset, rank, file)
        };
        let ((offset, rank, file), jitter) = match self.shape {
            Shape::Line { ranks, spacing } => {
                (grid(self.count.div_ceil(ranks.max(1)), spacing), 0.0)
            }
            Shape::Column { files, spacing } => (grid(files, spacing), 0.0),
            Shape::Wedge { spacing } => {
                let (mut rank, mut file) = (0u16, i);
                while file > rank {
                    rank += 1;
                    file -= rank;
                }
                let across = f32::from(file) - f32::from(rank) / 2.0;
                let offset = Vec2::new(back * (spacing * f32::from(rank)), spacing * across);
                ((offset, rank, file), 0.0)
            }
            Shape::Ring { radius } => {
                let angle = TAU * f32::from(i) / f32::from(self.count.max(1));
                let offset = radius * Vec2::new(maths::cos(angle), maths::sin(angle));
                ((offset, 0, i), 0.0)
            }
            Shape::Scatter { spacing } => {
                let mut files = 1u16;
                while u32::from(files) * u32::from(files) < u32::from(self.count) {
                    files += 1;
                }
                // Centred front to back as well, unlike a rank.
                let ranks = self.count.div_ceil(files);
                let (offset, rank, file) = grid(files, spacing);
                let middle = back * spacing * f32::from(ranks.saturating_sub(1)) / 2.0;
                let offset = offset - Vec2::new(middle, 0.0);
                ((offset, rank, file), (spacing - diameter()) / 2.0)
            }
        };
        Place {
            pos: self.at + offset,
            rank,
            file,
            jitter,
        }
    }

    /// The level and skill range of the one at `slot`, in that place.
    fn kind(&self, slot: u16, place: &Place) -> (u8, (f32, f32)) {
        if let Some(other) = self.except.iter().find(|e| e.slot == slot) {
            return (other.level, other.skill);
        }
        let turn = usize::from(place.rank) + usize::from(place.file);
        let level = self.levels.get(turn % self.levels.len().max(1));
        (level.copied().unwrap_or(1), self.skill)
    }
}

/// Whether two could stand in one place.
fn too_near(one: &Place, other: &Place) -> bool {
    // Touching is allowed, give or take the last digit.
    let room = diameter() - 1e-4;
    // The nearest the two could come, scattered towards each other.
    let jitter = Vec2::splat(one.jitter + other.jitter);
    let gap = ((one.pos - other.pos).abs() - jitter).max(Vec2::ZERO);
    gap.length_squared() < room * room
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
        (0..group.count)
            .map(|i| group.place(i))
            .any(|place| others.iter().any(|other| too_near(&place, other)))
    }

    /// Refuses two bodies in one place, under any seed.
    fn check_room(&self) -> Result<(), String> {
        let places: Vec<(&str, Place)> = self
            .groups
            .iter()
            .flat_map(|g| (0..g.count).map(|i| (g.id.as_str(), g.place(i))))
            .collect();
        for (at, (id, place)) in places.iter().enumerate() {
            for (other_id, other) in places.iter().skip(at + 1) {
                if too_near(place, other) {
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
                        .filter_map(|n| Skill::from_name(n))
                        .collect(),
                    abilities: group.abilities,
                    modifiers: group.modifiers.clone(),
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
        }
    }
}

/// What is wrong with one group by itself.
fn check(group: &Group) -> Result<(), String> {
    if group.count == 0 {
        return Err("count is 0".to_owned());
    }
    if !group.gear.is_empty() {
        return Err("gear, not yet".to_owned());
    }
    let parsed: Result<Vec<Skill>, String> = group
        .skills
        .iter()
        .map(|n| Skill::from_name(n).ok_or_else(|| format!("unknown skill {n}")))
        .collect();
    let parsed = parsed?;
    if let Some(abilities) = &group.abilities {
        abilities.validate()?;
    }
    for modifier in &group.modifiers {
        modifier.validate()?;
    }
    for level in &group.levels {
        skills::validate(&parsed, *level)?;
    }
    if group.levels.is_empty() {
        return Err("levels is empty".to_owned());
    }
    let others = group.except.iter().map(|e| (e.level, e.skill));
    let all = group.levels.iter().map(|&level| (level, group.skill));
    for (level, (low, high)) in all.chain(others) {
        if !(1..=TOP_LEVEL).contains(&level) {
            return Err(format!("level {level} must be from 1 to {TOP_LEVEL}"));
        }
        if !(0.0 <= low && low <= high && high <= 1.0) {
            return Err(format!(
                "skill ({low}, {high}) must go from low to high within 0 to 1"
            ));
        }
    }
    for (at, other) in group.except.iter().enumerate() {
        if other.slot >= group.count {
            return Err(format!("except: slot {} is past the end", other.slot));
        }
        if group.except.iter().take(at).any(|e| e.slot == other.slot) {
            return Err(format!("except: slot {} is there twice", other.slot));
        }
    }
    // NaN is inside no range, so these refuse it too.
    if !(group.at.x.abs() <= FARTHEST && group.at.y.abs() <= FARTHEST) {
        return Err(format!("at is farther than {FARTHEST} m out"));
    }
    let fits = |spacing: f32| {
        if (diameter()..=FARTHEST).contains(&spacing) {
            Ok(())
        } else {
            Err(format!(
                "spacing {spacing} would overlap bodies, or is too wide: from {} to {FARTHEST}",
                diameter()
            ))
        }
    };
    match group.shape {
        Shape::Line { ranks: 0, .. } => Err("ranks is 0".to_owned()),
        Shape::Column { files: 0, .. } => Err("files is 0".to_owned()),
        Shape::Line { spacing, .. }
        | Shape::Column { spacing, .. }
        | Shape::Wedge { spacing }
        | Shape::Scatter { spacing } => fits(spacing),
        Shape::Ring { radius } if (0.0..=FARTHEST).contains(&radius) => Ok(()),
        Shape::Ring { radius } => Err(format!("radius {radius} must be from 0 to {FARTHEST}")),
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
