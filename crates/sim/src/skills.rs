//! What a fighter's skills make of it, read from the book (`library`). The bow's
//! skills change the archer's own numbers; synergy is within a tree, so an archer
//! who mixes trees pays full price for parts that do not compound. Nothing here
//! knows a skill by name.

use crate::library::{BowNumber, Change, Effect, Hold, Library, Op, SkillBook, SkillId};
use crate::troops::TroopKind;

/// The skills someone knows, and the weapon in their hand.
#[derive(Clone, Copy, Debug)]
pub struct Known<'a> {
    pub book: &'a SkillBook,
    pub ids: &'a [SkillId],
    pub gear: TroopKind,
}

impl Known<'_> {
    /// The skill with this key, if known and not tied to other gear.
    pub fn awake(&self, key: &str) -> Option<SkillId> {
        self.ids.iter().copied().find(|&id| {
            self.book.get(id).is_some_and(|s| s.key == key) && usable(self.book, id, self.gear)
        })
    }
}

/// Whether a skill works with this weapon in hand.
pub fn usable(book: &SkillBook, id: SkillId, gear: TroopKind) -> bool {
    book.get(id)
        .and_then(|skill| book.tree(&skill.tree))
        .is_some_and(|tree| tree.gear.is_none_or(|needs| needs == gear))
}

/// Whether the shipped book holds this key, which tuning rows are keyed by.
pub(crate) fn in_book(key: &str) -> bool {
    Library::shipped().skills.id(key).is_some()
}

/// A skill by its key or its shown name.
pub fn from_name(book: &SkillBook, name: &str) -> Option<SkillId> {
    book.skills()
        .find(|(_, s)| s.key == name || s.name == name)
        .map(|(id, _)| id)
}

/// The bow's numbers for one fighter, worked out once at spawn and kept on the
/// derived sheet (`stats::DerivedStats`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcherProfile {
    pub draw_steps: u16,
    pub recover_steps: u16,
    pub full_damage_mult: f32,
    /// Damage share at zero draw; partial value rises to full.
    pub partial_floor: f32,
    pub hold_drain_per_step: f32,
    pub move_draw_share: f32,
    pub arrows: u16,
    /// Share of a stopping guard's arrow that reaches health.
    pub pierce_share: f32,
    pub stamina_refund_on_hit: f32,
    pub spread_mult: f32,
    /// Multiplier on the arcing scatter circle: the late-game accuracy
    /// upgrade.
    pub arc_scatter_mult: f32,
    /// Steps for the arc ring to sweep minimum to maximum range.
    pub arc_sweep_steps: u16,
    /// How long an AI holds a draw: its one tree's, or to full with none or
    /// more than one.
    pub hold: Hold,
    pub synergy: f32,
    points: f32,
}

impl ArcherProfile {
    /// An archer with no skills.
    fn plain() -> Self {
        ArcherProfile {
            draw_steps: 75,
            recover_steps: 75,
            full_damage_mult: 1.0,
            partial_floor: 0.35,
            hold_drain_per_step: 0.22,
            move_draw_share: 0.18,
            arrows: 20,
            pierce_share: 0.0,
            stamina_refund_on_hit: 0.0,
            spread_mult: 1.0,
            arc_scatter_mult: 1.0,
            arc_sweep_steps: 150,
            hold: Hold::default(),
            synergy: 1.0,
            points: 1.0,
        }
    }

    pub fn points(&self) -> f32 {
        self.points
    }

    fn change(&mut self, number: BowNumber, op: Op) {
        // `as` saturates, and a whole number of steps or arrows is meant.
        let whole = |value: u16| op.apply(f32::from(value)) as u16;
        match number {
            BowNumber::Draw => self.draw_steps = whole(self.draw_steps),
            BowNumber::Recover => self.recover_steps = whole(self.recover_steps),
            BowNumber::FullDamage => self.full_damage_mult = op.apply(self.full_damage_mult),
            BowNumber::PartialFloor => self.partial_floor = op.apply(self.partial_floor),
            BowNumber::HoldDrain => {
                self.hold_drain_per_step = op.apply(self.hold_drain_per_step);
            }
            BowNumber::MoveShare => self.move_draw_share = op.apply(self.move_draw_share),
            BowNumber::Arrows => self.arrows = whole(self.arrows),
            BowNumber::Pierce => self.pierce_share = op.apply(self.pierce_share),
            BowNumber::StaminaRefund => {
                self.stamina_refund_on_hit = op.apply(self.stamina_refund_on_hit);
            }
            BowNumber::Spread => self.spread_mult = op.apply(self.spread_mult),
            BowNumber::ArcScatter => self.arc_scatter_mult = op.apply(self.arc_scatter_mult),
            BowNumber::ArcSweep => self.arc_sweep_steps = whole(self.arc_sweep_steps),
        }
    }
}

/// The archer's numbers: every awake skill the level has reached, applied in the
/// order they are listed. Skills tied to other gear are left out.
pub fn profile(book: &SkillBook, skills: &[SkillId], level: u8, gear: TroopKind) -> ArcherProfile {
    let active = || {
        skills
            .iter()
            .filter(|&&id| usable(book, id, gear))
            .filter_map(|&id| book.get(id))
            .filter(|skill| level >= skill.tier)
    };
    // How many of each of the bow's trees, which is what mixing is about.
    let mut trees: Vec<(&str, u16)> = Vec::new();
    for skill in active() {
        let bows = book
            .tree(&skill.tree)
            .is_some_and(|t| t.gear == Some(TroopKind::Archer));
        if !bows {
            continue;
        }
        match trees.iter_mut().find(|(key, _)| *key == skill.tree) {
            Some((_, held)) => *held += 1,
            None => trees.push((&skill.tree, 1)),
        }
    }
    let mixing = book.mixing;
    let mixed = trees.len() > 1;
    let mut p = ArcherProfile::plain();
    p.points = active().map(|s| s.worth).product::<f32>().max(1.0);
    p.synergy = if mixed {
        mixing.synergy
    } else {
        let focused = trees.first().map_or(0, |&(_, held)| held);
        1.0 + mixing.focus * f32::from(focused.saturating_sub(1))
    };
    if let [(key, _)] = trees[..] {
        p.hold = book.tree(key).map_or_else(Hold::default, |t| t.hold);
    }
    for effect in active().flat_map(|s| &s.effects) {
        if let Effect::Always(Change::Bow(number, op)) = *effect {
            p.change(number, op);
        }
    }
    if mixed {
        // Anti-synergy: the trees' kits fight each other.
        p.full_damage_mult *= mixing.damage;
        p.recover_steps = (f32::from(p.recover_steps) * mixing.refire) as u16;
    } else {
        p.full_damage_mult *= p.synergy;
    }
    p
}

pub fn validate(book: &SkillBook, skills: &[SkillId], level: u8) -> Result<(), String> {
    let mut taken = Vec::new();
    for skill in skills.iter().filter_map(|&id| book.get(id)) {
        if level < skill.tier {
            return Err(format!("{} needs level {}", skill.name, skill.tier));
        }
        if taken.contains(&skill.tier) {
            return Err(format!("two level {} choices", skill.tier));
        }
        taken.push(skill.tier);
    }
    Ok(())
}

/// A skill id in saved data, written as its key in the shipped book: ids are
/// places in a book and mean nothing outside it.
pub(crate) mod by_key {
    use serde::de::{Deserializer, Error as _};
    use serde::ser::{Error as _, Serializer};
    use serde::{Deserialize, Serialize};

    use super::{Library, SkillId};

    #[derive(Serialize, Deserialize)]
    #[serde(transparent)]
    struct Key(#[serde(with = "self")] SkillId);

    /// The same, for a list of them.
    pub(crate) mod list {
        use super::{Deserialize, Deserializer, Key, Serialize, Serializer, SkillId};

        pub fn serialize<S: Serializer>(ids: &[SkillId], to: S) -> Result<S::Ok, S::Error> {
            let keys: Vec<Key> = ids.iter().copied().map(Key).collect();
            keys.serialize(to)
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<SkillId>, D::Error> {
            let keys = Vec::<Key>::deserialize(from)?;
            Ok(keys.into_iter().map(|Key(id)| id).collect())
        }
    }

    pub fn serialize<S: Serializer>(id: &SkillId, serializer: S) -> Result<S::Ok, S::Error> {
        match Library::shipped().skills.get(*id) {
            Some(row) => serializer.serialize_str(&row.key),
            None => Err(S::Error::custom("a skill the book does not hold")),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SkillId, D::Error> {
        let key = String::deserialize(deserializer)?;
        Library::shipped()
            .skills
            .id(&key)
            .ok_or_else(|| D::Error::custom(format!("unknown skill `{key}`")))
    }
}
