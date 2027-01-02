//! The measurement arms a fight can run with one turned off.

use serde::{Deserialize, Serialize};

/// Measurement arms, settable from tuning/scenario data. An ablation
/// switch is a measuring instrument, not a gameplay option: all on is
/// the game, one off is an experiment. A partial data row names only
/// the arm it turns off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Ablations {
    #[serde(default = "on")]
    pub adoption: bool,
    #[serde(default = "on")]
    pub policy: bool,
    #[serde(default = "on")]
    pub formation: bool,
    #[serde(default = "on")]
    pub aura: bool,
}

/// The serde default for an ablation arm: on, unless data says off.
fn on() -> bool {
    true
}

impl Default for Ablations {
    fn default() -> Self {
        Self {
            adoption: true,
            policy: true,
            formation: true,
            aura: true,
        }
    }
}
