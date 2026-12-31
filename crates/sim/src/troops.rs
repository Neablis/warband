//! The basic troop types: identity only. No type gets private code: a type
//! is numbers, actions it may take, and a default behavior the AI reads.
//!
//! The numbers live in `content/tuning.ron` under `classes` (M5 part 1), so
//! a matchup can be swept from data. What stays here is what a type *is*:
//! its name, whether its guard stops arrows, and whether it throws a heavy
//! or carries a bow. A special troop with a shield has the shield's guard
//! property by the same flag, not by being the shield class.

use serde::{Deserialize, Serialize};

/// A bow's numbers, as data in the tuning. Kept under this name for the
/// callers that pass one around.
pub use crate::tuning::BowTuning as Bow;

/// Which basic type a fighter is. `Warrior` is the fighter of M1-M3, so old
/// scenarios fight exactly as they did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TroopKind {
    Shield,
    #[default]
    Warrior,
    Archer,
}

impl TroopKind {
    pub const ALL: [TroopKind; 3] = [TroopKind::Shield, TroopKind::Warrior, TroopKind::Archer];

    pub fn name(self) -> &'static str {
        troop(self).name
    }

    /// Its place in per-type tables, such as a side's orders.
    pub fn index(self) -> usize {
        match self {
            TroopKind::Shield => 0,
            TroopKind::Warrior => 1,
            TroopKind::Archer => 2,
        }
    }
}

/// The old per-type orders, kept only as a translation shim while the
/// consumers outside part 2's files (the macro AI in part 5, the command
/// UI in part 6, scenario data) still speak it. The command language is
/// `company::SquadOrder`; `world` translates this into it at spawn and
/// back for those readers, and no new code should issue these. It goes
/// when parts 5 and 6 land, not kept as a second language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Order {
    Hold,
    Advance,
    FallBack,
    Reserve,
    Commit,
}

/// What one basic type is. Its numbers are `Tuning::class`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TroopType {
    pub name: &'static str,
    /// A property of the guard, not the class: any special troop with a shield
    /// has it.
    pub guard_stops_arrows: bool,
    /// Whether a held quick can become a heavy.
    pub has_heavy: bool,
    /// Whether it carries a bow and may shoot.
    pub has_bow: bool,
}

const SHIELD: TroopType = TroopType {
    name: "shield",
    guard_stops_arrows: true,
    has_heavy: true,
    has_bow: false,
};

const WARRIOR: TroopType = TroopType {
    name: "warrior",
    guard_stops_arrows: false,
    has_heavy: true,
    has_bow: false,
};

const ARCHER: TroopType = TroopType {
    name: "archer",
    guard_stops_arrows: false,
    has_heavy: false,
    has_bow: true,
};

/// The identity of one type.
pub fn troop(kind: TroopKind) -> &'static TroopType {
    match kind {
        TroopKind::Shield => &SHIELD,
        TroopKind::Warrior => &WARRIOR,
        TroopKind::Archer => &ARCHER,
    }
}
