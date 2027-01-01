//! What a commander decided, and why: the order, the reason, and
//! the readable log line. The decision log is the instrument
//! Mitchell reads to judge whether the AI commander copes — on
//! terrain (M8 part 5) the reason names the ground.

use serde::{Deserialize, Serialize};

use crate::company::{SquadId, SquadOrder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DecisionReason {
    FlankThreat,
    ArchersExposed,
    LossesOrNerve,
    Objective,
    ReserveCommit,
    Advance,
    Hold,
    FallBack,
    /// Blocking ground bars the way; crossing where the route
    /// crosses (bridge, ford, pass, gap, placed bridge).
    TerrainCrossing,
    /// Archers into cover or onto high ground.
    TerrainCover,
    /// Routing around slow ground where a faster way exists.
    TerrainAvoidSlow,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CommanderOrder {
    pub squad: SquadId,
    pub order: SquadOrder,
    pub reason: DecisionReason,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DecisionLogEntry {
    pub tick: u32,
    pub squad: SquadId,
    pub order: SquadOrder,
    pub reason: DecisionReason,
    /// What the commander saw, in words with the numbers in them.
    pub detail: String,
}

pub type DecisionLog = Vec<DecisionLogEntry>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommanderDecision {
    pub tick: u32,
    pub orders: Vec<CommanderOrder>,
    pub log: DecisionLog,
}

impl CommanderDecision {
    pub fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }
    pub(crate) fn empty(tick: u32) -> Self {
        Self {
            tick,
            ..Self::default()
        }
    }
}
