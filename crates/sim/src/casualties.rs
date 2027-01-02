//! What became of every soldier: who was killed, who was wounded, who
//! broke and ran, and who got away. One record each, kept by the fight
//! itself, so the screen, the log and later the career all read the same
//! numbers, and the worth of the damage each did, which experience is paid
//! from. Nothing here changes a fight.

use serde::{Deserialize, Serialize};

use crate::combat::Event;
use crate::company::{Anchor, SquadId, SquadOrder};
use crate::fighter::{Fighter, FighterId, Side, Stance};
use crate::power;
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
    /// His health and his wait for a parting hit as last seen.
    health: f32,
    opportunity: u16,
    /// The worth of the damage he has done to enemies.
    earned: f32,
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
        // Everyone enters a fight unhurt.
        for f in fighters.iter().skip(self.marks.len()) {
            self.marks.push(Marks {
                health: f.stats.max_health,
                ..Marks::default()
            });
        }
        for event in events {
            match *event {
                Event::Hurt {
                    who, by, amount, ..
                } => {
                    self.mark(who, |m| m.hits_taken = m.hits_taken.saturating_add(1));
                    self.pay(fighters, who, by, amount);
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
        // A parting hit on a man giving ground has no event of its own. It
        // shows as a fresh wait for the next one, and as health that no event
        // took; the nearest enemy standing is paid for it.
        for (at, f) in fighters.iter().enumerate() {
            let Some(marks) = self.marks.get(at) else {
                break;
            };
            let parted = f.opportunity_left > marks.opportunity;
            let lost = marks.health - f.health;
            if parted
                && lost > 0.0
                && let Some(by) = nearest_enemy(fighters, f)
            {
                self.pay(fighters, f.id, by, lost);
            }
        }
        // By stance and not by event: a parting hit can kill.
        for (f, marks) in fighters.iter().zip(&mut self.marks) {
            marks.health = f.health;
            marks.opportunity = f.opportunity_left;
            if f.stance == Stance::Down && marks.out.is_none() {
                marks.out = Some(tick);
            }
        }
    }

    /// Takes `amount` of `who`'s health, not past nothing, and pays `by` that
    /// share of what `who` is worth. Friends are worth nothing.
    fn pay(&mut self, fighters: &[Fighter], who: FighterId, by: FighterId, amount: f32) {
        let find = |id: FighterId| fighters.get(usize::try_from(id.0).unwrap_or(usize::MAX));
        let (Some(victim), Some(striker)) = (find(who), find(by)) else {
            return;
        };
        let mut taken = 0.0;
        self.mark(who, |m| {
            taken = amount.min(m.health).max(0.0);
            m.health -= taken;
        });
        if victim.side == striker.side || victim.stats.max_health <= 0.0 {
            return;
        }
        let worth = taken / victim.stats.max_health * power::points(victim.level);
        self.mark(by, |m| m.earned += worth);
    }

    fn mark(&mut self, who: FighterId, change: impl FnOnce(&mut Marks)) {
        let index = usize::try_from(who.0).unwrap_or(usize::MAX);
        if let Some(marks) = self.marks.get_mut(index) {
            change(marks);
        }
    }
}

/// The enemy standing nearest, ties to the lower id.
fn nearest_enemy(fighters: &[Fighter], of: &Fighter) -> Option<FighterId> {
    fighters
        .iter()
        .filter(|f| f.side != of.side && f.stance != Stance::Down && !f.escaped)
        .min_by(|a, b| {
            let far = |f: &Fighter| f.pos.distance_squared(of.pos);
            far(a).total_cmp(&far(b)).then(a.id.cmp(&b.id))
        })
        .map(|f| f.id)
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

    /// The worth of the damage each fighter has done to enemies so far, in id
    /// order: the share of a victim's health taken, times what the victim is
    /// worth (`power::points`).
    pub fn earned(&self) -> Vec<f32> {
        (0..self.fighters.len())
            .map(|i| self.ledger.marks.get(i).map_or(0.0, |m| m.earned))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::Caught;
    use crate::fighter::AttackKind;
    use crate::scenario;

    fn hurt(who: u32, by: u32, amount: f32) -> Event {
        Event::Hurt {
            who: FighterId(who),
            by: FighterId(by),
            kind: AttackKind::Quick,
            amount,
            caught: Caught::Open,
        }
    }

    fn duel() -> Result<World, &'static str> {
        let duel = scenario::by_name("duel").ok_or("no duel")?;
        Ok(World::new(&duel, Default::default(), 1))
    }

    #[test]
    fn a_blow_past_zero_pays_for_the_health_that_was_there() -> Result<(), &'static str> {
        let mut world = duel()?;
        let full = world.fighters[1].stats.max_health;
        let mut ledger = Ledger::default();
        world.fighters[1].health = 20.0;
        ledger.note(&world.fighters, 0, &[hurt(1, 0, full - 20.0)]);
        let before = ledger.marks[0].earned;
        assert!((before - (full - 20.0) / full).abs() < 1e-5, "{before}");
        world.fighters[1].health = 0.0;
        ledger.note(&world.fighters, 1, &[hurt(1, 0, 50.0)]);
        let paid = ledger.marks[0].earned - before;
        assert!(
            (paid - 20.0 / full).abs() < 1e-5,
            "paid {paid}, of {full} health"
        );
        Ok(())
    }

    #[test]
    fn two_blows_in_one_step_pay_no_more_than_the_health_there_was() -> Result<(), &'static str> {
        let mut world = duel()?;
        let full = world.fighters[1].stats.max_health;
        let mut ledger = Ledger::default();
        world.fighters[1].health = 0.0;
        let blows = [hurt(1, 0, full * 0.6), hurt(1, 0, full * 0.6)];
        ledger.note(&world.fighters, 0, &blows);
        assert!((ledger.marks[0].earned - 1.0).abs() < 1e-5);
        Ok(())
    }

    #[test]
    fn health_lost_with_no_parting_hit_pays_nobody() -> Result<(), &'static str> {
        let mut world = duel()?;
        let mut ledger = Ledger::default();
        ledger.note(&world.fighters, 0, &[]);
        // As a tuning change mid-fight would.
        world.fighters[1].health -= 10.0;
        ledger.note(&world.fighters, 1, &[]);
        assert_eq!(ledger.marks[0].earned, 0.0);
        Ok(())
    }

    #[test]
    fn a_blow_on_a_friend_is_worth_nothing() -> Result<(), &'static str> {
        let mut world = duel()?;
        world.fighters[1].side = world.fighters[0].side;
        let mut ledger = Ledger::default();
        ledger.note(&world.fighters, 0, &[hurt(1, 0, 10.0)]);
        assert_eq!(ledger.marks[0].earned, 0.0);
        Ok(())
    }
}
