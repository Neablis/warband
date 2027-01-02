//! Experience, levels and what is done with them between fights (ADR-005).
//! A level is only attributes: nothing here is read by a fight rule. Auto
//! level steers by the builds in `content/growth.ron` and is never stored.

use crate::library::{Build, Growth, Library, Points, SkillId};
use crate::power;
use crate::scenario::{Scenario, Spawn};
use crate::skills;
use crate::soldier::{Roster, Soldier};
use crate::stats::Abilities;
use crate::troops::TroopKind;
use crate::world::World;

/// A skill pick arrives on reaching each of these.
const PICK_LEVELS: [u8; 3] = [3, 5, 7];
/// The most a file may hold in one attribute (`Abilities::validate`).
const TOP_SCORE: i16 = 999;

/// One of the six scores. Ties go in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attribute {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

impl Attribute {
    pub const ALL: [Attribute; 6] = [
        Attribute::Str,
        Attribute::Dex,
        Attribute::Con,
        Attribute::Int,
        Attribute::Wis,
        Attribute::Cha,
    ];

    pub fn of(self, scores: &Abilities) -> i16 {
        match self {
            Attribute::Str => scores.str_,
            Attribute::Dex => scores.dex,
            Attribute::Con => scores.con,
            Attribute::Int => scores.int,
            Attribute::Wis => scores.wis,
            Attribute::Cha => scores.cha,
        }
    }

    /// Its share in a race's or a build's row.
    pub fn in_points(self, points: Points) -> u8 {
        match self {
            Attribute::Str => points.str_,
            Attribute::Dex => points.dex,
            Attribute::Con => points.con,
            Attribute::Int => points.int,
            Attribute::Wis => points.wis,
            Attribute::Cha => points.cha,
        }
    }

    fn add(self, scores: &mut Abilities, by: i16) {
        let score = match self {
            Attribute::Str => &mut scores.str_,
            Attribute::Dex => &mut scores.dex,
            Attribute::Con => &mut scores.con,
            Attribute::Int => &mut scores.int,
            Attribute::Wis => &mut scores.wis,
            Attribute::Cha => &mut scores.cha,
        };
        *score = score.saturating_add(by).min(TOP_SCORE);
    }
}

/// How much an attribute has grown since the soldier was hired.
pub(crate) fn grown(soldier: &Soldier, attribute: Attribute) -> i32 {
    i32::from(attribute.of(&soldier.attributes)) - i32::from(attribute.of(&soldier.hired))
}

/// What reaching the next level costs, in hundredths.
pub fn cost(level: u8, growth: &Growth) -> u32 {
    // `as` saturates, and a whole number of hundredths is meant.
    (growth.experience.cost_per_worth * power::points(level) * 100.0).round() as u32
}

/// What each soldier did in `world`, in roster order. A soldier is the first
/// fighter of the same name; one without a name did nothing.
pub fn by_soldier(roster: &Roster, world: &World) -> Vec<f32> {
    let earned = world.earned();
    roster
        .soldiers
        .iter()
        .map(|soldier| {
            let name = &soldier.identity.name;
            world
                .fighters
                .iter()
                .zip(&earned)
                .find(|(f, _)| !name.is_empty() && f.identity.name == *name)
                .map_or(0.0, |(_, &worth)| worth)
        })
        .collect()
}

/// Shares out a fight's `earned`, in roster order: part to each who earned it,
/// the rest to the pool. What a soldier can no longer take goes to the pool too.
pub fn award(roster: &mut Roster, earned: &[f32], library: &Library) {
    let share = library.growth.experience.earner_share;
    for (soldier, &worth) in roster.soldiers.iter_mut().zip(earned) {
        // `as` saturates, and anything below nothing is nothing.
        let whole = (worth * 100.0).round() as u32;
        let own = (whole as f32 * share).round() as u32;
        let taken = take(soldier, own, library);
        roster.pool = roster.pool.saturating_add(whole.saturating_sub(taken));
    }
}

/// Moves up to `amount` from the pool to the soldier at `who`, and says how
/// much was moved.
pub fn give(roster: &mut Roster, who: usize, amount: u32, library: &Library) -> u32 {
    let Some(soldier) = roster.soldiers.get_mut(who) else {
        return 0;
    };
    let taken = take(soldier, amount.min(roster.pool), library);
    roster.pool -= taken;
    taken
}

/// Splits the pool among those who can still take some. A remainder goes one
/// hundredth each in roster order. What nobody can take stays.
pub fn share_evenly(roster: &mut Roster, library: &Library) {
    let top = library.growth.experience.top_level;
    let takers = roster.soldiers.iter().filter(|s| s.level < top).count();
    let Ok(takers) = u32::try_from(takers) else {
        return;
    };
    if takers == 0 {
        return;
    }
    let (each, mut over) = (roster.pool / takers, roster.pool % takers);
    for who in 0..roster.soldiers.len() {
        if roster.soldiers[who].level >= top {
            continue;
        }
        let extra = u32::from(over > 0);
        over -= extra;
        give(roster, who, each + extra, library);
    }
}

/// Adds experience, levelling as it goes, and says how much was taken. Nothing
/// is taken past the top level.
fn take(soldier: &mut Soldier, amount: u32, library: &Library) -> u32 {
    let growth = &library.growth;
    let top = growth.experience.top_level;
    let mut left = amount;
    while left > 0 && soldier.level < top {
        let need = cost(soldier.level, growth).saturating_sub(soldier.experience);
        let step = left.min(need);
        soldier.experience = soldier.experience.saturating_add(step);
        left -= step;
        if step == need {
            soldier.experience = 0;
            level_up(soldier, library);
        }
    }
    amount - left
}

fn level_up(soldier: &mut Soldier, library: &Library) {
    soldier.level = soldier.level.saturating_add(1);
    if let Some(race) = library.growth.race(&soldier.identity.race) {
        for attribute in Attribute::ALL {
            let natural = i16::from(attribute.in_points(race.nature));
            attribute.add(&mut soldier.attributes, natural);
        }
        soldier.points = soldier.points.saturating_add(u16::from(race.placed));
    }
    if PICK_LEVELS.contains(&soldier.level) {
        soldier.picks = soldier.picks.saturating_add(1);
    }
    if soldier.auto {
        auto_level(soldier, library);
    }
}

/// Spends one free point. `false` with none to spend.
pub fn place(soldier: &mut Soldier, attribute: Attribute) -> bool {
    if soldier.points == 0 || attribute.of(&soldier.attributes) >= TOP_SCORE {
        return false;
    }
    soldier.points -= 1;
    attribute.add(&mut soldier.attributes, 1);
    true
}

/// Takes back a point placed in this visit. `visit` is the soldier as the
/// visit began: what they had then, and what nature has added since, stays.
pub fn take_back(
    soldier: &mut Soldier,
    attribute: Attribute,
    visit: &Soldier,
    library: &Library,
) -> bool {
    let natural = library
        .growth
        .race(&soldier.identity.race)
        .map_or(0, |race| i32::from(attribute.in_points(race.nature)));
    let levels = i32::from(soldier.level) - i32::from(visit.level);
    let placed = i32::from(attribute.of(&soldier.attributes))
        - i32::from(attribute.of(&visit.attributes))
        - natural * levels;
    if placed <= 0 {
        return false;
    }
    attribute.add(&mut soldier.attributes, -1);
    soldier.points = soldier.points.saturating_add(1);
    true
}

/// How many of the soldier's skills are in the tree.
fn held(soldier: &Soldier, tree: &str, library: &Library) -> usize {
    let book = &library.skills;
    soldier
        .skills
        .iter()
        .filter_map(|key| book.id(key).and_then(|id| book.get(id)))
        .filter(|skill| skill.tree == tree)
        .count()
}

/// Whether the tree is for the weapon kit, or for any.
fn for_kit(tree: &str, kit: TroopKind, library: &Library) -> bool {
    library
        .skills
        .tree(tree)
        .is_some_and(|t| t.gear.is_none_or(|needs| needs == kit))
}

/// The tier the next pick is from, for the weapon in hand.
fn next_tier(soldier: &Soldier, library: &Library) -> Option<u8> {
    let known = library
        .skills
        .trees()
        .iter()
        .filter(|t| for_kit(&t.key, soldier.kit, library))
        .map(|t| held(soldier, &t.key, library))
        .sum::<usize>();
    PICK_LEVELS.get(known).copied()
}

/// Learns a skill, if a pick is waiting and the skill is on the next untaken
/// tier for the weapon in hand.
pub fn pick(soldier: &mut Soldier, skill: SkillId, library: &Library) -> bool {
    let Some(row) = library.skills.get(skill) else {
        return false;
    };
    if soldier.picks == 0
        || !for_kit(&row.tree, soldier.kit, library)
        || Some(row.tier) != next_tier(soldier, library)
        || soldier.skills.contains(&row.key)
    {
        return false;
    }
    soldier.picks -= 1;
    soldier.skills.push(row.key.clone());
    true
}

/// How far what has grown is from a build's shares: nothing when exact.
fn distance(soldier: &Soldier, build: &Build) -> i32 {
    let total: i32 = Attribute::ALL.iter().map(|&a| grown(soldier, a)).sum();
    let whole: i32 = Attribute::ALL
        .iter()
        .map(|a| i32::from(a.in_points(build.share)))
        .sum();
    Attribute::ALL
        .iter()
        .map(|&a| (grown(soldier, a) * whole - i32::from(a.in_points(build.share)) * total).abs())
        .sum()
}

/// What auto level steers towards: among the builds for the weapon in hand, the
/// one with most of the soldier's skills, then the nearest to what has grown,
/// then the first in the file.
fn build<'a>(soldier: &Soldier, library: &'a Library) -> Option<&'a Build> {
    library
        .growth
        .builds
        .iter()
        .filter(|b| for_kit(&b.tree, soldier.kit, library))
        .min_by_key(|b| {
            (
                std::cmp::Reverse(held(soldier, &b.tree, library)),
                distance(soldier, b),
            )
        })
}

/// Spends what is waiting. A pick with no skill on its tier in the build's tree
/// keeps waiting.
pub fn auto_level(soldier: &mut Soldier, library: &Library) {
    while soldier.points > 0 {
        let Some(share) = build(soldier, library).map(|b| b.share) else {
            break;
        };
        let after: i32 = Attribute::ALL
            .iter()
            .map(|&a| grown(soldier, a))
            .sum::<i32>()
            + 1;
        let whole: i32 = Attribute::ALL
            .iter()
            .map(|a| i32::from(a.in_points(share)))
            .sum();
        let behind =
            |a: Attribute| i32::from(a.in_points(share)) * after - grown(soldier, a) * whole;
        // `min_by_key` keeps the first of equals, which is the order ties go in.
        let furthest = Attribute::ALL
            .into_iter()
            .filter(|a| a.of(&soldier.attributes) < TOP_SCORE)
            .min_by_key(|&a| -behind(a));
        if !furthest.is_some_and(|a| place(soldier, a)) {
            break;
        }
    }
    while soldier.picks > 0 {
        let Some(tree) = build(soldier, library).map(|b| b.tree.as_str()) else {
            break;
        };
        let tier = next_tier(soldier, library);
        let found = library
            .skills
            .skills()
            .find(|(_, s)| s.tree == tree && Some(s.tier) == tier)
            .map(|(id, _)| id);
        if !found.is_some_and(|id| pick(soldier, id, library)) {
            break;
        }
    }
}

/// Changes the weapon kit. Attributes, skills and squad stay.
pub fn equip(soldier: &mut Soldier, weapon: TroopKind) {
    soldier.kit = weapon;
}

/// How many the soldier can command.
pub fn capacity(soldier: &Soldier) -> u16 {
    u16::try_from(soldier.attributes.cha).unwrap_or(0)
}

/// The next battle's spawns: the scenario's, with each soldier in the place of
/// the spawn of the same name. Whoever else the scenario holds is as written.
pub fn muster(roster: &Roster, scenario: &Scenario, library: &Library) -> Vec<Spawn> {
    let mut spawns = scenario.spawns.clone();
    for soldier in &roster.soldiers {
        let name = &soldier.identity.name;
        let Some(spawn) = spawns
            .iter_mut()
            .find(|s| !name.is_empty() && s.identity.name == *name)
        else {
            continue;
        };
        // The scenario's arrow count is for the weapon it wrote.
        if spawn.troop != soldier.kit {
            spawn.arrows = None;
        }
        spawn.troop = soldier.kit;
        spawn.level = soldier.level;
        spawn.abilities = Some(soldier.attributes);
        spawn.skills = soldier
            .skills
            .iter()
            .filter_map(|key| skills::from_name(&library.skills, key))
            .collect();
        spawn.identity = soldier.identity.clone();
    }
    spawns
}
