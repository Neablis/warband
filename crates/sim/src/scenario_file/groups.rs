//! The pieces a scenario file is written from: groups of fighters in
//! formation, and what is wrong with one group by itself. Split from
//! `scenario_file` when the M8 battlefield field crossed its size
//! ratchet; the names are re-exported there, so nothing outside
//! moved.

use std::f32::consts::TAU;

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::fighter::Side;
use crate::library::{Library, SkillId};
use crate::maths;
use crate::scenario::{ORDINARY_SKILL, SideData};
use crate::skills;
use crate::soldier::Identity;
use crate::stats::{Abilities, StatModifier};
use crate::troops::{Order, TroopKind};
use crate::tuning::Tuning;

/// Levels run from 1 to this.
const TOP_LEVEL: u8 = 20;
/// Metres from the middle that a group may be placed.
const FARTHEST: f32 = 1000.0;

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
    /// Proxy scores for the whole group. Left out, each member has what
    /// `attributes::placed` gives its weapon and level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abilities: Option<Abilities>,
    /// Gear-shaped modifiers to each member's derived sheet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modifiers: Vec<StatModifier>,
    /// The squad its fighters belong to, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub squad: Option<String>,
    /// Their race, by its key in `content/growth.ron`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<String>,
    /// Their names, from slot 0. Those past the end of the list have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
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
pub(crate) struct Place {
    pub(crate) pos: Vec2,
    pub(crate) rank: u16,
    pub(crate) file: u16,
    /// The most it may be moved each way on each axis.
    pub(crate) jitter: f32,
}

/// The shipped size of a body. A file is checked against this whatever the
/// tuning in force, so that a slider cannot make a file stop loading.
fn diameter() -> f32 {
    2.0 * Tuning::default().body_radius
}

impl Group {
    /// Who the one at `slot` is.
    pub(crate) fn identity(&self, slot: u16) -> Identity {
        Identity {
            name: self
                .names
                .get(usize::from(slot))
                .cloned()
                .unwrap_or_default(),
            race: self.race.clone().unwrap_or_default(),
            squad: self.squad.clone().unwrap_or_default(),
        }
    }

    pub(crate) fn place(&self, i: u16) -> Place {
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
    pub(crate) fn kind(&self, slot: u16, place: &Place) -> (u8, (f32, f32)) {
        if let Some(other) = self.except.iter().find(|e| e.slot == slot) {
            return (other.level, other.skill);
        }
        let turn = usize::from(place.rank) + usize::from(place.file);
        let level = self.levels.get(turn % self.levels.len().max(1));
        (level.copied().unwrap_or(1), self.skill)
    }
}

/// How far apart two bodies must be: touching is allowed, give or take the last
/// digit. Worked out once for a whole file: asking means
/// making every number of the tuning, and a battle has millions of pairs.
pub(crate) fn room() -> f32 {
    diameter() - 1e-4
}

/// Whether two could stand in one place.
pub(crate) fn too_near(one: &Place, other: &Place, room: f32) -> bool {
    // The nearest the two could come, scattered towards each other.
    let jitter = Vec2::splat(one.jitter + other.jitter);
    let gap = ((one.pos - other.pos).abs() - jitter).max(Vec2::ZERO);
    gap.length_squared() < room * room
}

/// What is wrong with one group by itself.
pub(crate) fn check(group: &Group) -> Result<(), String> {
    if group.count == 0 {
        return Err("count is 0".to_owned());
    }
    if group.names.len() > usize::from(group.count) {
        return Err("there are more names than fighters".to_owned());
    }
    if !group.gear.is_empty() {
        return Err("gear, not yet".to_owned());
    }
    let book = &Library::shipped().skills;
    let parsed: Result<Vec<SkillId>, String> = group
        .skills
        .iter()
        .map(|n| skills::from_name(book, n).ok_or_else(|| format!("unknown skill {n}")))
        .collect();
    let parsed = parsed?;
    if let Some(abilities) = &group.abilities {
        abilities.validate()?;
    }
    for modifier in &group.modifiers {
        modifier.validate()?;
    }
    let excepted = group.except.iter().map(|e| &e.level);
    for level in group.levels.iter().chain(excepted) {
        skills::validate(book, &parsed, *level)?;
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
