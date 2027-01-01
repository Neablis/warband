//! What a step says happened in it.

use serde::{Deserialize, Serialize};

use crate::casualties::RoutCause;
use crate::fighter::{AttackKind, FighterId};

/// What a target was doing when a blow landed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Caught {
    Open,
    FromBehind,
    WindingUp(AttackKind),
    Swinging,
    Recovering,
    Staggered,
    DodgingLate,
    GuardBroken,
}

/// Something that happened in a step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    WindUpStarted {
        who: FighterId,
        kind: AttackKind,
    },
    Swung {
        who: FighterId,
        kind: AttackKind,
    },
    Hurt {
        who: FighterId,
        by: FighterId,
        kind: AttackKind,
        amount: f32,
        caught: Caught,
    },
    Staggered {
        who: FighterId,
    },
    Fell {
        who: FighterId,
        by: FighterId,
        kind: AttackKind,
        caught: Caught,
    },
    TooTired {
        who: FighterId,
    },
    Blocked {
        who: FighterId,
        by: FighterId,
        kind: AttackKind,
        guard_lost: f32,
        stamina_lost: f32,
    },
    GuardBroke {
        who: FighterId,
        by: FighterId,
    },
    Dodged {
        who: FighterId,
        by: FighterId,
    },
    Feinted {
        who: FighterId,
    },
    Pinned {
        who: FighterId,
        by: FighterId,
    },
    ShoveResisted {
        who: FighterId,
        by: FighterId,
    },
    Shot {
        who: FighterId,
        arcing: bool,
    },
    Routed {
        who: FighterId,
        /// Logs from before causes were kept leave it out.
        #[serde(default)]
        cause: RoutCause,
    },
    /// Got away alive while routed, and is out of the fight.
    Escaped {
        who: FighterId,
    },
    Rallied {
        who: FighterId,
    },
}
