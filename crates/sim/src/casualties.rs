//! What became of every soldier: who was killed, who was wounded, who
//! broke and ran, and who got away. One record each, kept by the fight
//! itself, so the screen, the log and later the career all read the same
//! numbers. Nothing here changes a fight.

use serde::{Deserialize, Serialize};

use crate::combat::Event;
use crate::company::{Anchor, SquadId, SquadOrder};
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::troops::TroopKind;
use crate::world::World;

/// Why a soldier broke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutCause {
    /// His own nerve gave out while the battle was still on.
    #[default]
    Nerve,
    /// His side had already lost, and it ran together.
    Defeat,
}

/// Where a soldier stands at the moment he is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fate {
    Fighting,
    /// Routed, and still on the field.
    Running,
    /// Routed and got away alive.
    Escaped {
        step: u32,
    },
    Killed {
        step: u32,
        /// `None` when no blow named a killer.
        by: Option<FighterId>,
    },
}

/// One soldier's battle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoldierRecord {
    pub who: FighterId,
    #[serde(with = "crate::scenario::SideData")]
    pub side: Side,
    pub troop: TroopKind,
    pub level: u8,
    pub fate: Fate,
    pub health: f32,
    pub max_health: f32,
    /// Blows and arrows that drew blood.
    pub hits_taken: u16,
    /// Times his own nerve gave out. The flight of a beaten army is not one.
    pub times_broke: u16,
    pub times_rallied: u16,
    pub first_broke: Option<u32>,
}

impl SoldierRecord {
    pub fn killed(&self) -> bool {
        matches!(self.fate, Fate::Killed { .. })
    }

    /// Hurt, and alive. He may have run as well.
    pub fn wounded(&self) -> bool {
        !self.killed() && self.health < self.max_health
    }

    /// Running when asked, or already away.
    pub fn ran(&self) -> bool {
        matches!(self.fate, Fate::Running | Fate::Escaped { .. })
    }

    pub fn escaped(&self) -> bool {
        matches!(self.fate, Fate::Escaped { .. })
    }
}

/// One side's records added up. `fighting`, `ran` and `killed` make up
/// `total`; the rest overlap them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub total: usize,
    pub fighting: usize,
    pub killed: usize,
    pub ran: usize,
    /// Of those who ran, the ones already away.
    pub escaped: usize,
    pub wounded: usize,
    /// Soldiers whose own nerve gave out at least once.
    pub broke: usize,
    /// Soldiers who came back from it at least once.
    pub rallied: usize,
}

impl Tally {
    pub fn of(records: &[SoldierRecord], side: Side) -> Tally {
        let mut tally = Tally::default();
        for record in records.iter().filter(|r| r.side == side) {
            tally.total += 1;
            match record.fate {
                Fate::Fighting => tally.fighting += 1,
                Fate::Running => tally.ran += 1,
                Fate::Escaped { .. } => {
                    tally.ran += 1;
                    tally.escaped += 1;
                }
                Fate::Killed { .. } => tally.killed += 1,
            }
            tally.wounded += usize::from(record.wounded());
            tally.broke += usize::from(record.times_broke > 0);
            tally.rallied += usize::from(record.times_rallied > 0);
        }
        tally
    }
}

/// What settled a battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// The winner held the objective for long enough.
    HeldGround,
    /// Too much of the losing side was running.
    Broke,
    /// The losing side had no one left on the field.
    LastStanding,
}

/// An order given to a squad from outside the step: by the person in the
/// command seat or by an AI commander. With the commands of each step,
/// these are all a fight needs to be played again.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum GivenOrder {
    Ordered {
        squad: SquadId,
        order: SquadOrder,
    },
    /// Put there at once, before the battle.
    Placed {
        squad: SquadId,
        anchor: Anchor,
    },
}

/// The part of a soldier's record that his own state does not show.
#[derive(Clone, Copy, Debug, Default)]
struct Marks {
    hits_taken: u16,
    times_broke: u16,
    times_rallied: u16,
    first_broke: Option<u32>,
    killed_by: Option<FighterId>,
    /// The step he was killed or got away in.
    out: Option<u32>,
}

/// The fight's own account of itself. It follows from the steps and is
/// never read by a rule, so the state hash leaves it out.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ledger {
    marks: Vec<Marks>,
    pub(crate) given: Vec<GivenOrder>,
}

impl Ledger {
    /// Takes down one step's events, and whoever left the fight in it.
    pub(crate) fn note(&mut self, fighters: &[Fighter], tick: u32, events: &[Event]) {
        self.marks.resize(fighters.len(), Marks::default());
        for event in events {
            match *event {
                Event::Hurt { who, .. } => {
                    self.mark(who, |m| m.hits_taken = m.hits_taken.saturating_add(1));
                }
                Event::Fell { who, by, .. } => self.mark(who, |m| m.killed_by = Some(by)),
                Event::Routed {
                    who,
                    cause: RoutCause::Nerve,
                } => self.mark(who, |m| {
                    m.times_broke = m.times_broke.saturating_add(1);
                    m.first_broke = m.first_broke.or(Some(tick));
                }),
                Event::Rallied { who } => {
                    self.mark(who, |m| m.times_rallied = m.times_rallied.saturating_add(1));
                }
                Event::Routed {
                    cause: RoutCause::Defeat,
                    ..
                }
                | Event::Escaped { .. }
                | Event::WindUpStarted { .. }
                | Event::Swung { .. }
                | Event::Staggered { .. }
                | Event::TooTired { .. }
                | Event::Blocked { .. }
                | Event::GuardBroke { .. }
                | Event::Dodged { .. }
                | Event::Feinted { .. }
                | Event::Pinned { .. }
                | Event::ShoveResisted { .. }
                | Event::Shot { .. } => {}
            }
        }
        // By stance and not by event: a parting hit on a man giving ground
        // can kill with no event of its own.
        for (f, marks) in fighters.iter().zip(&mut self.marks) {
            if f.stance == Stance::Down && marks.out.is_none() {
                marks.out = Some(tick);
            }
        }
    }

    fn mark(&mut self, who: FighterId, change: impl FnOnce(&mut Marks)) {
        let index = usize::try_from(who.0).unwrap_or(usize::MAX);
        if let Some(marks) = self.marks.get_mut(index) {
            change(marks);
        }
    }
}

impl World {
    /// Every soldier's record as it stands now, in id order.
    pub fn soldier_records(&self) -> Vec<SoldierRecord> {
        self.fighters
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let marks = self.ledger.marks.get(i).copied().unwrap_or_default();
                let step = marks.out.unwrap_or(self.tick);
                let fate = if f.escaped {
                    Fate::Escaped { step }
                } else if f.stance == Stance::Down {
                    Fate::Killed {
                        step,
                        by: marks.killed_by,
                    }
                } else if f.routed {
                    Fate::Running
                } else {
                    Fate::Fighting
                };
                SoldierRecord {
                    who: f.id,
                    side: f.side,
                    troop: f.troop,
                    level: f.level,
                    fate,
                    health: f.health,
                    max_health: f.stats.max_health,
                    hits_taken: marks.hits_taken,
                    times_broke: marks.times_broke,
                    times_rallied: marks.times_rallied,
                    first_broke: marks.first_broke,
                }
            })
            .collect()
    }

    /// What settled the battle. `None` while there is no winner.
    pub fn decided_by(&self) -> Option<Decision> {
        // In the order `winner` reads them.
        if self.objective_winner.is_some() {
            Some(Decision::HeldGround)
        } else if self.rout_winner.is_some() {
            Some(Decision::Broke)
        } else {
            self.winner().map(|_| Decision::LastStanding)
        }
    }

    /// Every order taken from outside the steps so far, oldest first.
    pub fn given_orders(&self) -> &[GivenOrder] {
        &self.ledger.given
    }
}
