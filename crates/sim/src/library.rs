//! Skills and race growth as data (ADR-005): `content/skills.ron` and
//! `content/growth.ron`, read and checked. No rule names a skill or a race.

use std::sync::{Arc, LazyLock};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::fighter::AttackKind;
use crate::stats::StatModifier;
use crate::troops::TroopKind;

/// A level's picks sit at these.
const TIERS: [u8; 3] = [3, 5, 7];
/// Attribute points every race gains a level, and every build shares out.
const POINTS_A_LEVEL: u32 = 4;

const SHIPPED_SKILLS: &str = include_str!("../../../content/skills.ron");
const SHIPPED_GROWTH: &str = include_str!("../../../content/growth.ron");

/// A skill's place in the book, which only the book hands out. Files use its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SkillId(u16);

// As a fieldless enum hashes its discriminant, which is how skills hashed before
// the book: the bow's six, first in the book and in that order, leave every state
// hash where it was.
impl std::hash::Hash for SkillId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_usize(usize::from(self.0));
    }
}

/// Whether the game may load it (AGENTS.md, invariant 6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Stage {
    Experimental,
    Proven,
}

/// How long an AI archer of this tree holds a draw: `draw * times / over + plus`
/// steps, in whole numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hold {
    pub times: u16,
    pub over: u16,
    pub plus: u16,
}

impl Default for Hold {
    /// To full draw and no longer.
    fn default() -> Self {
        Hold {
            times: 1,
            over: 1,
            plus: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreeRow {
    pub key: String,
    pub name: String,
    /// The weapon its skills need, if any.
    pub gear: Option<TroopKind>,
    #[serde(default)]
    pub hold: Hold,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillRow {
    pub key: String,
    pub name: String,
    /// Plain facts, for the screen.
    pub text: String,
    /// A tree's key.
    pub tree: String,
    pub tier: u8,
    pub stage: Stage,
    /// What it multiplies a fighter's price by.
    pub worth: f32,
    pub effects: Vec<Effect>,
}

/// What mixing the bow's trees costs and keeping to one pays.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mixing {
    /// The synergy a mixed archer reports.
    pub synergy: f32,
    /// A mixed archer's arrow damage and refire are multiplied by these.
    pub damage: f32,
    pub refire: f32,
    /// Added to the damage multiplier for each skill of one tree past the first.
    pub focus: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Effect {
    Always(Change),
    While(Condition, To, Change),
    When(Trigger, To, Change, Limit),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Change {
    Stat(StatModifier),
    /// Multiplies one of the [`LiveSheet`]'s shares.
    Live(LiveShare, f32),
    Gain(Pool, f32),
    NextBlow(NextBlow),
    Immune(Against),
    GuardCannotBreak {
        stamina_per_guard: f32,
    },
    /// One of the bow's own numbers.
    Bow(BowNumber, Op),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum LiveShare {
    ArrowTaken,
    GuardRegen,
    GuardWalk,
    StaminaRegen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Pool {
    Stamina,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Against {
    HeavyStagger,
    Shove,
}

/// What is done to the next blow, and for how long it waits.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NextBlow {
    /// Guard damage is multiplied by this.
    #[serde(default = "one")]
    pub guard: f32,
    /// Wind-up steps are multiplied by this.
    #[serde(default = "one")]
    pub windup: f32,
    /// Steps a shove pins for.
    #[serde(default)]
    pub pin: Option<u16>,
    /// Steps before it lapses. On a [`LiveSheet`], the steps left.
    pub within: u16,
}

fn one() -> f32 {
    1.0
}

/// A field of `skills::ArcherProfile`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum BowNumber {
    Draw,
    Recover,
    FullDamage,
    PartialFloor,
    HoldDrain,
    MoveShare,
    Arrows,
    Pierce,
    StaminaRefund,
    Spread,
    ArcScatter,
    ArcSweep,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Op {
    Set(f32),
    Times(f32),
    AtLeast(f32),
    AtMost(f32),
}

impl Op {
    pub fn apply(self, value: f32) -> f32 {
        match self {
            Op::Set(to) => to,
            Op::Times(by) => value * by,
            Op::AtLeast(floor) => value.max(floor),
            Op::AtMost(ceiling) => value.min(ceiling),
        }
    }

    fn number(self) -> f32 {
        match self {
            Op::Set(n) | Op::Times(n) | Op::AtLeast(n) | Op::AtMost(n) => n,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum Trigger {
    Felled,
    MyBlowBlocked(AttackKind),
    BrokeGuard,
    IBlocked(AttackKind),
    /// A share of maximum health.
    HealthBelow(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Condition {
    /// Standing behind a raised guard for this many steps.
    StillBehindGuard(u16),
    FriendEachSide,
    FriendBehind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum To {
    Me,
    FriendsBehind,
}

/// How often a trigger may act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Limit {
    Every,
    /// At most `times`, until `quiet` steps pass without the trigger.
    InARow {
        times: u16,
        quiet: u16,
    },
    /// Once a battle, lasting so many steps.
    Once {
        lasts: u16,
    },
}

/// What skills change on a fighter in the middle of a fight. All neutral at
/// spawn; only the skill engine writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveSheet {
    pub arrow_taken: f32,
    pub guard_regen: f32,
    pub guard_walk: f32,
    pub stamina_regen: f32,
    pub no_heavy_stagger: bool,
    pub no_shove: bool,
    /// Stamina paid for each point of guard damage, while the guard cannot break.
    pub guard_to_stamina: Option<f32>,
    pub next_blow: Option<NextBlow>,
}

impl Default for LiveSheet {
    fn default() -> Self {
        LiveSheet {
            arrow_taken: 1.0,
            guard_regen: 1.0,
            guard_walk: 1.0,
            stamina_regen: 1.0,
            no_heavy_stagger: false,
            no_shove: false,
            guard_to_stamina: None,
            next_blow: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillBook {
    trees: Vec<TreeRow>,
    skills: Vec<SkillRow>,
    pub mixing: Mixing,
}

impl SkillBook {
    pub fn from_ron(text: &str) -> Result<SkillBook, String> {
        let book: SkillBook = parse("skills", text)?;
        book.validate().map_err(|why| format!("skills: {why}"))?;
        Ok(book)
    }

    pub fn trees(&self) -> &[TreeRow] {
        &self.trees
    }

    pub fn tree(&self, key: &str) -> Option<&TreeRow> {
        self.trees.iter().find(|t| t.key == key)
    }

    /// Every skill with its id, in the file's order.
    pub fn skills(&self) -> impl Iterator<Item = (SkillId, &SkillRow)> {
        (0..=u16::MAX).map(SkillId).zip(&self.skills)
    }

    pub fn get(&self, id: SkillId) -> Option<&SkillRow> {
        self.skills.get(usize::from(id.0))
    }

    pub fn id(&self, key: &str) -> Option<SkillId> {
        self.skills().find(|(_, s)| s.key == key).map(|(id, _)| id)
    }

    fn validate(&self) -> Result<(), String> {
        for (at, tree) in self.trees.iter().enumerate() {
            let key = &tree.key;
            if self.trees.iter().take(at).any(|t| t.key == *key) {
                return Err(format!("two trees have the key `{key}`"));
            }
            if tree.hold.over == 0 {
                return Err(format!("tree `{key}`: hold.over is 0"));
            }
        }
        let Mixing {
            synergy,
            damage,
            refire,
            focus,
        } = self.mixing;
        finite("mixing", &[synergy, damage, refire, focus])?;
        if self.skills.len() > usize::from(u16::MAX) {
            return Err("too many skills".to_owned());
        }
        for (at, skill) in self.skills.iter().enumerate() {
            let row = format!("skill `{}`", skill.key);
            let before = || self.skills.iter().take(at);
            if before().any(|s| s.key == skill.key) {
                return Err(format!("two skills have the key `{}`", skill.key));
            }
            if self.tree(&skill.tree).is_none() {
                return Err(format!("{row}: unknown tree `{}`", skill.tree));
            }
            if !TIERS.contains(&skill.tier) {
                return Err(format!("{row}: tier {} must be 3, 5 or 7", skill.tier));
            }
            if let Some(other) = before().find(|s| s.tree == skill.tree && s.tier == skill.tier) {
                return Err(format!(
                    "{row}: tree `{}` already has `{}` at tier {}",
                    skill.tree, other.key, skill.tier
                ));
            }
            finite(&row, &[skill.worth])?;
            if skill.effects.is_empty() {
                return Err(format!("{row}: the effect list is empty"));
            }
            for effect in &skill.effects {
                check_effect(effect).map_err(|why| format!("{row}: {why}"))?;
            }
        }
        Ok(())
    }
}

fn finite(row: &str, numbers: &[f32]) -> Result<(), String> {
    match numbers.iter().find(|n| !n.is_finite()) {
        Some(n) => Err(format!("{row}: {n} is not a finite number")),
        None => Ok(()),
    }
}

fn check_effect(effect: &Effect) -> Result<(), String> {
    let change = match effect {
        Effect::Always(change) | Effect::While(_, _, change) => change,
        Effect::When(trigger, _, change, _) => {
            if let Trigger::HealthBelow(share) = trigger {
                finite("HealthBelow", &[*share])?;
            }
            change
        }
    };
    match change {
        Change::Stat(modifier) => modifier.validate(),
        Change::Live(_, n) | Change::Gain(_, n) => finite("effect", &[*n]),
        Change::NextBlow(blow) => finite("NextBlow", &[blow.guard, blow.windup]),
        Change::GuardCannotBreak { stamina_per_guard } => {
            finite("GuardCannotBreak", &[*stamina_per_guard])
        }
        Change::Bow(_, op) => finite("Bow", &[op.number()]),
        Change::Immune(_) => Ok(()),
    }
}

/// So many points in each attribute.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Points {
    #[serde(rename = "str")]
    pub str_: u8,
    pub dex: u8,
    pub con: u8,
    pub int: u8,
    pub wis: u8,
    pub cha: u8,
}

impl Points {
    pub fn total(self) -> u32 {
        [self.str_, self.dex, self.con, self.int, self.wis, self.cha]
            .into_iter()
            .map(u32::from)
            .sum()
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Race {
    pub key: String,
    pub name: String,
    /// Added on reaching a level.
    pub nature: Points,
    /// Left to place on reaching a level.
    pub placed: u8,
}

/// What auto level steers towards, for one tree.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    /// A tree's key in the skill book.
    pub tree: String,
    /// Of every four points gained.
    pub share: Points,
}

/// One word for each attribute, then the words for someone with no skills.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Titles {
    #[serde(rename = "str")]
    pub str_: String,
    pub dex: String,
    pub con: String,
    pub int: String,
    pub wis: String,
    pub cha: String,
    /// An attribute earns its word once it has grown this much.
    pub grown: u16,
    pub shield: String,
    pub warrior: String,
    pub archer: String,
    pub recruit: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Experience {
    /// A level costs this times what the soldier is worth (`power::points`).
    pub cost_per_worth: f32,
    /// The share of what is earned that goes to who earned it; the rest is pooled.
    pub earner_share: f32,
    pub top_level: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Growth {
    pub races: Vec<Race>,
    pub builds: Vec<Build>,
    pub titles: Titles,
    pub experience: Experience,
}

impl Growth {
    pub fn from_ron(text: &str) -> Result<Growth, String> {
        let growth: Growth = parse("growth", text)?;
        growth.validate().map_err(|why| format!("growth: {why}"))?;
        Ok(growth)
    }

    pub fn race(&self, key: &str) -> Option<&Race> {
        self.races.iter().find(|r| r.key == key)
    }

    fn validate(&self) -> Result<(), String> {
        for (at, race) in self.races.iter().enumerate() {
            let key = &race.key;
            if self.races.iter().take(at).any(|r| r.key == *key) {
                return Err(format!("two races have the key `{key}`"));
            }
            let total = race.nature.total() + u32::from(race.placed);
            if total != POINTS_A_LEVEL {
                return Err(format!(
                    "race `{key}`: natural and placed points total {total}, but must total {POINTS_A_LEVEL}"
                ));
            }
        }
        for (at, build) in self.builds.iter().enumerate() {
            let tree = &build.tree;
            if self.builds.iter().take(at).any(|b| b.tree == *tree) {
                return Err(format!("two builds are for the tree `{tree}`"));
            }
            let total = build.share.total();
            if total != POINTS_A_LEVEL {
                return Err(format!(
                    "build `{tree}`: shares total {total}, but must total {POINTS_A_LEVEL}"
                ));
            }
        }
        let Experience {
            cost_per_worth,
            earner_share,
            top_level,
        } = self.experience;
        finite("experience", &[cost_per_worth, earner_share])?;
        if cost_per_worth <= 0.0 || !(0.0..=1.0).contains(&earner_share) || top_level == 0 {
            return Err(
                "experience: the cost and top level must be above 0, and the share from 0 to 1"
                    .to_owned(),
            );
        }
        Ok(())
    }
}

/// The skill book and the growth rows, which `Tuning` carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub skills: SkillBook,
    pub growth: Growth,
}

impl Library {
    /// Reads both files' text. The error names the file and the row.
    pub fn from_ron(skills: &str, growth: &str) -> Result<Library, String> {
        let skills = SkillBook::from_ron(skills)?;
        let growth = Growth::from_ron(growth)?;
        for build in &growth.builds {
            if skills.tree(&build.tree).is_none() {
                return Err(format!("growth: build: unknown tree `{}`", build.tree));
            }
        }
        Ok(Library { skills, growth })
    }

    /// The shipped files, read once.
    pub fn shipped() -> Arc<Library> {
        #[expect(
            clippy::expect_used,
            reason = "the text is compiled in, and `the_shipped_files_load` reads it"
        )]
        static SHIPPED: LazyLock<Arc<Library>> = LazyLock::new(|| {
            Arc::new(Library::from_ron(SHIPPED_SKILLS, SHIPPED_GROWTH).expect("shipped library"))
        });
        Arc::clone(&SHIPPED)
    }
}

fn parse<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, String> {
    ron::from_str(text).map_err(|e| {
        let line = text.lines().nth(e.span.start.line.saturating_sub(1));
        format!("{file}: {e}, in line `{}`", line.unwrap_or_default().trim())
    })
}
