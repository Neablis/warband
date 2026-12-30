//! The five alarms for a broken minute, read from each player kind's raw measures
//! (`fun::Raw`), and the file that lists the players and scenarios they are asked of
//! (`content/fun-baselines.ron`). An alarm can stop a change. It approves nothing.

use serde::Deserialize;

use crate::fun::{Measure, Raw};
use crate::policy::Player;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Alarm {
    /// The player waits for over 40% of the time it is up.
    DeadShare,
    /// Acting cannot be shown to beat standing still: the range of the win rate
    /// over the passive player's does not lie wholly above zero. It holds zero, or
    /// the passive player wins more.
    WinOverPassive,
    /// Over half of the player's deaths came from a blow it did not see.
    UnseenDeathShare,
    /// Over 5% of fights are drawn.
    DrawShare,
    /// One action is over 70% of those started with an enemy within reach.
    TopActionShare,
}

pub const ALARMS: [Alarm; 5] = [
    Alarm::DeadShare,
    Alarm::WinOverPassive,
    Alarm::UnseenDeathShare,
    Alarm::DrawShare,
    Alarm::TopActionShare,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clear,
    /// The range holds the line, so these fights cannot say which side of it
    /// the scenario is on.
    CannotTell,
    Crossed,
    /// There was nothing to measure, such as deaths where nobody died.
    NoMeasure,
}

/// Which side of `line` a measure that must not pass it is on.
fn over(measure: Measure, line: f64) -> Verdict {
    if measure.low > line {
        Verdict::Crossed
    } else if measure.high > line {
        Verdict::CannotTell
    } else {
        Verdict::Clear
    }
}

impl Alarm {
    /// The name of the measure it reads, as `batch --fun` prints it.
    pub fn measure_name(self) -> &'static str {
        match self {
            Alarm::DeadShare => "dead_share",
            Alarm::WinOverPassive => "win_over_passive",
            Alarm::UnseenDeathShare => "unseen_death_share",
            Alarm::DrawShare => "draw_share",
            Alarm::TopActionShare => "top_action_share",
        }
    }

    pub fn measure(self, raw: &Raw) -> Option<Measure> {
        match self {
            Alarm::DeadShare => raw.dead_share,
            Alarm::WinOverPassive => raw.win_over_passive,
            Alarm::UnseenDeathShare => raw.unseen_death_share,
            Alarm::DrawShare => raw.draw_share,
            Alarm::TopActionShare => raw.top_action_share,
        }
    }

    pub fn judge(self, raw: &Raw) -> Verdict {
        let Some(m) = self.measure(raw) else {
            return Verdict::NoMeasure;
        };
        match self {
            Alarm::DeadShare => over(m, 0.40),
            Alarm::WinOverPassive => {
                if m.low <= 0.0 {
                    Verdict::Crossed
                } else {
                    Verdict::Clear
                }
            }
            Alarm::UnseenDeathShare => over(m, 0.50),
            Alarm::DrawShare => over(m, 0.05),
            Alarm::TopActionShare => over(m, 0.70),
        }
    }
}

/// A line a scenario is known to cross, the player kinds that cross it, and why.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub alarm: Alarm,
    /// Those of the baseline's `players` the reason is true of. It excuses no other.
    pub players: Vec<String>,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    /// The name of a scenario file.
    pub name: String,
    #[serde(default)]
    pub known: Vec<Known>,
}

/// A scenario the alarms are not asked of, and why.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LeftOut {
    pub name: String,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    /// The first seed. Each fight takes the next, the same ones for the player
    /// and for the passive player it is set beside.
    pub seed: u64,
    pub fights: u32,
    /// The player kinds the measures are read from, as `--player-policy` names them.
    pub players: Vec<String>,
    pub scenarios: Vec<Listed>,
    #[serde(default)]
    pub left_out: Vec<LeftOut>,
}

/// What one alarm says of one scenario.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finding<'a> {
    pub alarm: Alarm,
    pub verdict: Verdict,
    pub measure: Option<Measure>,
    /// The reason written for this player kind crossing this line here.
    pub reason: Option<&'a str>,
}

impl Finding<'_> {
    /// Crossed, with no reason written.
    pub fn fails(&self) -> bool {
        self.verdict == Verdict::Crossed && self.reason.is_none()
    }
}

impl Listed {
    /// What the alarms say of `raw`, the measures of the player kind `player`.
    pub fn findings(&self, player: &str, raw: &Raw) -> [Finding<'_>; 5] {
        ALARMS.map(|alarm| Finding {
            alarm,
            verdict: alarm.judge(raw),
            measure: alarm.measure(raw),
            reason: self
                .known
                .iter()
                .find(|k| k.alarm == alarm && k.players.iter().any(|p| p == player))
                .map(|k| k.reason.as_str()),
        })
    }
}

impl Baseline {
    pub fn from_ron(text: &str) -> Result<Baseline, String> {
        let baseline: Baseline = ron::from_str(text).map_err(|e| format!("baselines: {e}"))?;
        baseline.player_kinds()?;
        for listed in &baseline.scenarios {
            for player in listed.known.iter().flat_map(|k| &k.players) {
                if !baseline.players.contains(player) {
                    let name = &listed.name;
                    return Err(format!(
                        "baselines: {name} has a reason for {player}, which is not read"
                    ));
                }
            }
            if listed.known.iter().any(|k| k.players.is_empty()) {
                let name = &listed.name;
                return Err(format!("baselines: {name} has a reason for no player"));
            }
        }
        if baseline.fights == 0 {
            return Err("baselines: fights is 0".to_owned());
        }
        let reasons = baseline
            .scenarios
            .iter()
            .flat_map(|s| s.known.iter().map(move |k| (&s.name, &k.reason)))
            .chain(baseline.left_out.iter().map(|l| (&l.name, &l.reason)));
        for (name, reason) in reasons {
            if reason.trim().is_empty() {
                return Err(format!("baselines: {name} has an empty reason"));
            }
        }
        Ok(baseline)
    }

    pub fn player_kinds(&self) -> Result<Vec<Player>, String> {
        if self.players.is_empty() {
            return Err("baselines: players is empty".to_owned());
        }
        self.players
            .iter()
            .map(|p| p.parse().map_err(|e| format!("baselines: players: {e}")))
            .collect()
    }

    /// Those of `names` that are neither listed nor left out.
    pub fn uncovered<'a>(&self, names: &'a [String]) -> Vec<&'a str> {
        names
            .iter()
            .map(String::as_str)
            .filter(|&name| {
                !self.scenarios.iter().any(|s| s.name == name)
                    && !self.left_out.iter().any(|l| l.name == name)
            })
            .collect()
    }
}
