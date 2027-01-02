//! Who a fighter is, and what is kept of a soldier between fights. A title or a
//! class is never stored (ADR-005).

use serde::{Deserialize, Serialize};

use crate::stats::Abilities;
use crate::troops::TroopKind;

/// Who a fighter is. No fight rule reads it, and all empty is nobody in particular.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Identity {
    pub name: String,
    /// A race's key in `content/growth.ron`.
    pub race: String,
    /// A squad's name.
    pub squad: String,
}

impl Identity {
    pub fn is_empty(&self) -> bool {
        *self == Identity::default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Soldier {
    pub identity: Identity,
    pub level: u8,
    /// Towards the next level, in hundredths.
    pub experience: u32,
    pub hired: Abilities,
    pub attributes: Abilities,
    /// Keys in the skill book: a [`SkillId`](crate::library::SkillId) holds only
    /// for the book that gave it, and the book can be read again.
    pub skills: Vec<String>,
    /// The weapon kit.
    pub kit: TroopKind,
    /// Whether points and picks are spent as they arrive.
    pub auto: bool,
    /// Attribute points not yet placed.
    pub points: u16,
    /// Skill picks not yet made.
    pub picks: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Roster {
    pub soldiers: Vec<Soldier>,
    /// Experience not yet handed out, in hundredths.
    pub pool: u32,
}

impl Roster {
    /// These soldiers, in this order, with an empty pool.
    pub fn new(soldiers: Vec<Soldier>) -> Roster {
        Roster { soldiers, pool: 0 }
    }
}
