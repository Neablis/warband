//! M7 part A: three linked battles at overwhelming odds.
//!
//! The chain is the proof instrument for all three command levels: the
//! same roster fights [`CHAIN_BATTLES`] linked battles against at
//! least twice its number, survivors carry, the dead stay dead, and
//! the score rewards casualties minimized. It is additive bookkeeping
//! around battles — it spawns nothing, changes no tuning and no
//! battle rule, and a fight run without a chain is untouched. A
//! caller runs each battle however it likes (individual, squad member
//! or army seat, AI commander or player), then records who survived.
//!
//! The individual seat is judged visibly after each battle from an
//! [`IndividualContribution`]: followed orders and buffed, ignored
//! orders and did great things, or failed and punished. The
//! consequence lands on the next battle as starting nerve/health
//! modifiers on the roster entry — data the battle setup reads, not a
//! tuning change. Consequences replace, never stack.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::fighter::{Fighter, Stance};
use crate::troops::TroopKind;

/// Battles in one chain. Three: enough for casualties to compound and
/// a judgement to come due, short enough to replay.
pub const CHAIN_BATTLES: usize = 3;

/// Compliance at or above this reads as having followed orders.
const FOLLOWED_COMPLIANCE: f32 = 0.6;
/// Contribution at or above this, standing at the end, reads as great
/// things done despite ignoring orders.
const GREAT_CONTRIBUTION: f32 = 0.65;

/// Which command level the player holds for the chain. The chain
/// itself is seat-blind except for endings: an individual's death ends
/// their chain, while a squad or army seat continues with who is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChainSeat {
    /// One soldier receiving orders, judged on following them.
    Individual,
    /// A member of one squad, commanding it from inside.
    SquadMember,
    /// The whole army, never possessing a soldier.
    Army,
}

impl ChainSeat {
    /// The seat as a short readable label.
    pub fn label(self) -> &'static str {
        match self {
            ChainSeat::Individual => "individual",
            ChainSeat::SquadMember => "squad member",
            ChainSeat::Army => "army",
        }
    }
}

/// One named soldier carried through the chain. Identity is the
/// caller's `id`, stable across battles; whoever dies stays dead.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainRosterEntry {
    pub id: u32,
    pub name: String,
    pub troop: TroopKind,
    pub level: u8,
    pub alive: bool,
    /// The player's own soldier, where the seat has one. The
    /// individual judgement's consequence lands here.
    pub is_player: bool,
    /// Starting nerve adjustment for the next battle, in nerve points:
    /// positive is a buff, negative a punishment. Set by judgement,
    /// read by battle setup, reset for everyone else each battle.
    pub nerve_modifier: f32,
    /// Starting health adjustment for the next battle, as a fraction
    /// of maximum: `0.10` starts a tenth above full, `-0.10` a tenth
    /// below.
    pub health_modifier: f32,
    pub battles_survived: u32,
}

impl ChainRosterEntry {
    /// A living soldier with no consequence carried into battle one.
    pub fn new(id: u32, name: impl Into<String>, troop: TroopKind, level: u8) -> Self {
        Self {
            id,
            name: name.into(),
            troop,
            level,
            alive: true,
            is_player: false,
            nerve_modifier: 0.0,
            health_modifier: 0.0,
            battles_survived: 0,
        }
    }

    /// The player's own soldier.
    pub fn player(id: u32, name: impl Into<String>, troop: TroopKind, level: u8) -> Self {
        Self {
            is_player: true,
            ..Self::new(id, name, troop, level)
        }
    }

    /// Starting nerve for the next battle: the base the setup would
    /// give, adjusted by the carried consequence, held to 0..100.
    pub fn starting_nerve(&self, base: f32) -> f32 {
        let base = if base.is_finite() { base } else { 0.0 };
        let modifier = if self.nerve_modifier.is_finite() {
            self.nerve_modifier
        } else {
            0.0
        };
        (base + modifier).clamp(0.0, 100.0)
    }

    /// Starting health for the next battle: maximum adjusted by the
    /// carried fraction, never below nothing or above double.
    pub fn starting_health(&self, max_health: f32) -> f32 {
        let max_health = if max_health.is_finite() {
            max_health.max(0.0)
        } else {
            0.0
        };
        let modifier = if self.health_modifier.is_finite() {
            self.health_modifier.clamp(-0.9, 1.0)
        } else {
            0.0
        };
        max_health * (1.0 + modifier)
    }
}

/// What the individual seat did in one battle, as the judgement reads
/// it. Both scores are normalized 0..1 by whoever measured them
/// (order compliance and contribution accounting already exist in the
/// fight); bad values read as nothing done.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct IndividualContribution {
    /// How well orders were followed, 0..1.
    pub compliance: f32,
    /// How much the soldier personally contributed, 0..1.
    pub contribution: f32,
    /// Standing at the battle's end.
    pub alive: bool,
    /// Routed at the battle's end.
    pub routed: bool,
}

impl IndividualContribution {
    pub fn new(compliance: f32, contribution: f32, alive: bool, routed: bool) -> Self {
        Self {
            compliance,
            contribution,
            alive,
            routed,
        }
    }

    /// Read compliance and standing straight off the fighter, with the
    /// caller's measured contribution score beside them.
    pub fn from_fighter(fighter: &Fighter, contribution: f32) -> Self {
        Self {
            compliance: fighter.order_compliance,
            contribution,
            alive: fighter.stance != Stance::Down,
            routed: fighter.routed,
        }
    }
}

/// The visible verdict on the individual seat, one per battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IndividualJudgement {
    /// Followed orders: buffed for the next battle.
    FollowedBuffed,
    /// Ignored orders and did great things, standing at the end:
    /// recognized anyway, with a smaller buff.
    IgnoredGreat,
    /// Ignored orders and contributed little, or did not stand:
    /// punished for the next battle.
    FailedPunished,
}

impl IndividualJudgement {
    /// The verdict as a short readable label.
    pub fn label(self) -> &'static str {
        match self {
            IndividualJudgement::FollowedBuffed => "followed orders, buffed",
            IndividualJudgement::IgnoredGreat => "ignored orders, did great things",
            IndividualJudgement::FailedPunished => "failed, punished",
        }
    }

    /// The next battle's starting `(nerve, health)` modifiers this
    /// verdict carries. Data on the roster entry, never tuning.
    pub fn modifiers(self) -> (f32, f32) {
        match self {
            IndividualJudgement::FollowedBuffed => (10.0, 0.10),
            IndividualJudgement::IgnoredGreat => (5.0, 0.05),
            IndividualJudgement::FailedPunished => (-15.0, -0.10),
        }
    }
}

/// Judges one battle's individual contribution. Following orders is
/// enough on its own; ignoring them needs greatness and standing at
/// the end to escape punishment.
pub fn judge_individual(contribution: &IndividualContribution) -> IndividualJudgement {
    let sane = |score: f32| {
        if score.is_finite() {
            score.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    if sane(contribution.compliance) >= FOLLOWED_COMPLIANCE {
        IndividualJudgement::FollowedBuffed
    } else if contribution.alive
        && !contribution.routed
        && sane(contribution.contribution) >= GREAT_CONTRIBUTION
    {
        IndividualJudgement::IgnoredGreat
    } else {
        IndividualJudgement::FailedPunished
    }
}

/// The next battle as the chain sets it: who is left against how many.
/// Enemy numbers are set from the starting roster and escalate, so
/// casualties make later odds worse, never better.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainBattleSpec {
    /// Zero-based battle number within the chain.
    pub battle_index: usize,
    /// Roster members still alive to field.
    pub own_count: usize,
    /// Enemy to field against them: at least double, escalating.
    pub enemy_count: usize,
    /// Enemy per own soldier fielded.
    pub odds: f32,
}

/// What a caller reports after running one battle: the outcome and
/// exactly who survived, by roster id. Everyone alive before and not
/// named a survivor is a casualty.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainBattleResult {
    pub won: bool,
    pub survivors: Vec<u32>,
    /// Enemy fielded, for the record and the score.
    pub enemy_total: usize,
    /// Enemy put down, for the record and the score.
    pub enemy_casualties: usize,
    /// The individual seat's contribution, where the seat has one.
    pub contribution: Option<IndividualContribution>,
}

impl ChainBattleResult {
    /// A battle outcome with no enemy tally or contribution yet.
    pub fn new(won: bool, survivors: Vec<u32>) -> Self {
        Self {
            won,
            survivors,
            enemy_total: 0,
            enemy_casualties: 0,
            contribution: None,
        }
    }

    /// Adds the enemy tally.
    pub fn with_enemy(mut self, enemy_total: usize, enemy_casualties: usize) -> Self {
        self.enemy_total = enemy_total;
        self.enemy_casualties = enemy_casualties;
        self
    }

    /// Adds the individual seat's contribution for judgement.
    pub fn with_contribution(mut self, contribution: IndividualContribution) -> Self {
        self.contribution = Some(contribution);
        self
    }
}

/// One recorded battle: the facts the result and any report read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainBattleRecord {
    pub battle_index: usize,
    pub won: bool,
    /// Roster members alive when the battle started.
    pub own_starting: usize,
    pub survivors: Vec<u32>,
    /// Who died in this battle, in roster order. Dead stay dead.
    pub casualties: Vec<u32>,
    pub enemy_total: usize,
    pub enemy_casualties: usize,
    pub judgement: Option<IndividualJudgement>,
}

/// The chain's result so far. `score` rewards wins and survivors and
/// prices every casualty, so minimizing casualties is the way to a
/// better score at the same wins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainResult {
    pub seat: ChainSeat,
    pub battles_fought: usize,
    pub battles_won: usize,
    pub starting_count: usize,
    pub survivors: usize,
    pub casualties: usize,
    /// All [`CHAIN_BATTLES`] fought. A chain ended early by death is
    /// over but not completed.
    pub completed: bool,
    pub score: i32,
    pub judgements: Vec<IndividualJudgement>,
}

/// Why a battle result was refused. A refusal changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ChainError {
    /// The chain is already over.
    Complete,
    /// A survivor id no roster entry carries.
    UnknownEntry(u32),
    /// A survivor who died in an earlier battle. The dead stay dead.
    DeadReturned(u32),
    /// The same survivor named twice.
    DuplicateSurvivor(u32),
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChainError::Complete => write!(f, "the chain is already over"),
            ChainError::UnknownEntry(id) => write!(f, "no roster entry {id}"),
            ChainError::DeadReturned(id) => {
                write!(f, "roster entry {id} died earlier and stays dead")
            }
            ChainError::DuplicateSurvivor(id) => {
                write!(f, "roster entry {id} named a survivor twice")
            }
        }
    }
}

impl std::error::Error for ChainError {}

/// One chain: a seat, a roster carried through three battles, and the
/// record of each. Plain data; running the battles is the caller's.
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    seat: ChainSeat,
    roster: Vec<ChainRosterEntry>,
    starting_count: usize,
    battles: Vec<ChainBattleRecord>,
}

impl Chain {
    /// A fresh chain over `roster`. Whoever starts dead (an entry
    /// built that way) counts in neither the starting strength nor
    /// the odds.
    pub fn new(seat: ChainSeat, roster: Vec<ChainRosterEntry>) -> Self {
        let starting_count = roster.iter().filter(|entry| entry.alive).count();
        Self {
            seat,
            roster,
            starting_count,
            battles: Vec::new(),
        }
    }

    pub fn seat(&self) -> ChainSeat {
        self.seat
    }

    pub fn roster(&self) -> &[ChainRosterEntry] {
        &self.roster
    }

    pub fn battles(&self) -> &[ChainBattleRecord] {
        &self.battles
    }

    /// Roster members alive at the chain's start.
    pub fn starting_count(&self) -> usize {
        self.starting_count
    }

    /// Roster members still alive.
    pub fn alive_count(&self) -> usize {
        self.roster.iter().filter(|entry| entry.alive).count()
    }

    /// Over when all battles are fought, nobody is left, or the
    /// individual seat's own soldier died.
    pub fn is_complete(&self) -> bool {
        self.battles.len() >= CHAIN_BATTLES
            || self.alive_count() == 0
            || (self.seat == ChainSeat::Individual
                && self
                    .roster
                    .iter()
                    .any(|entry| entry.is_player && !entry.alive))
    }

    /// The next battle's terms, or `None` when the chain is over.
    /// Enemy strength escalates from the starting roster: double,
    /// then two and a half, then triple.
    pub fn next_battle_spec(&self) -> Option<ChainBattleSpec> {
        if self.is_complete() {
            return None;
        }
        let battle_index = self.battles.len();
        let (numerator, denominator) = [(2, 1), (5, 2), (3, 1)][battle_index];
        let enemy_count = (self.starting_count * numerator).div_ceil(denominator);
        let own_count = self.alive_count();
        Some(ChainBattleSpec {
            battle_index,
            own_count,
            enemy_count,
            odds: if own_count > 0 {
                enemy_count as f32 / own_count as f32
            } else {
                0.0
            },
        })
    }

    /// Records one fought battle: survivors carry, everyone else who
    /// was alive dies and stays dead, and an individual contribution
    /// is judged with its consequence set for the next battle.
    /// Refused results (unknown, duplicate or returned-dead survivors,
    /// a finished chain) change nothing.
    pub fn record_battle(
        &mut self,
        result: ChainBattleResult,
    ) -> Result<ChainBattleRecord, ChainError> {
        if self.is_complete() {
            return Err(ChainError::Complete);
        }
        for (at, id) in result.survivors.iter().enumerate() {
            if result.survivors[..at].contains(id) {
                return Err(ChainError::DuplicateSurvivor(*id));
            }
            match self.roster.iter().find(|entry| entry.id == *id) {
                None => return Err(ChainError::UnknownEntry(*id)),
                Some(entry) if !entry.alive => return Err(ChainError::DeadReturned(*id)),
                Some(_) => {}
            }
        }
        let own_starting = self.alive_count();
        let judgement = result.contribution.as_ref().map(judge_individual);
        let mut casualties = Vec::new();
        for entry in &mut self.roster {
            if !entry.alive {
                continue;
            }
            if result.survivors.contains(&entry.id) {
                entry.battles_survived = entry.battles_survived.saturating_add(1);
                entry.nerve_modifier = 0.0;
                entry.health_modifier = 0.0;
            } else {
                entry.alive = false;
                casualties.push(entry.id);
            }
        }
        if let Some(judgement) = judgement {
            let (nerve, health) = judgement.modifiers();
            for entry in &mut self.roster {
                if entry.is_player && entry.alive {
                    entry.nerve_modifier = nerve;
                    entry.health_modifier = health;
                }
            }
        }
        let record = ChainBattleRecord {
            battle_index: self.battles.len(),
            won: result.won,
            own_starting,
            survivors: result.survivors,
            casualties,
            enemy_total: result.enemy_total,
            enemy_casualties: result.enemy_casualties,
            judgement,
        };
        self.battles.push(record.clone());
        Ok(record)
    }

    /// The result so far, score included. Score: 1000 a win, 100 a
    /// survivor, 10 an enemy put down, 500 for fighting all three,
    /// minus 150 a casualty — casualties minimized is the headline.
    pub fn result(&self) -> ChainResult {
        let battles_won = self.battles.iter().filter(|battle| battle.won).count();
        let survivors = self.alive_count();
        let casualties = self.starting_count.saturating_sub(survivors);
        let enemy_casualties: usize = self
            .battles
            .iter()
            .map(|battle| battle.enemy_casualties)
            .sum();
        let completed = self.battles.len() >= CHAIN_BATTLES;
        let count = |value: usize| i32::try_from(value).unwrap_or(i32::MAX);
        let score = count(battles_won) * 1000
            + count(survivors) * 100
            + count(enemy_casualties) * 10
            + if completed { 500 } else { 0 }
            - count(casualties) * 150;
        ChainResult {
            seat: self.seat,
            battles_fought: self.battles.len(),
            battles_won,
            starting_count: self.starting_count,
            survivors,
            casualties,
            completed,
            score,
            judgements: self
                .battles
                .iter()
                .filter_map(|battle| battle.judgement)
                .collect(),
        }
    }

    /// The score alone, for measurement rows.
    pub fn score(&self) -> i32 {
        self.result().score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::troops::TroopKind;

    fn roster(count: u32) -> Vec<ChainRosterEntry> {
        (0..count)
            .map(|id| ChainRosterEntry::new(id, format!("soldier-{id}"), TroopKind::Warrior, 1))
            .collect()
    }

    fn player_roster(count: u32) -> Vec<ChainRosterEntry> {
        let mut entries = roster(count);
        entries[0] = ChainRosterEntry::player(0, "you", TroopKind::Warrior, 1);
        entries
    }

    #[test]
    fn chain_dead_stay_dead_and_survivors_carry_through_three_battles() {
        let mut chain = Chain::new(ChainSeat::Army, roster(4));
        assert_eq!(chain.starting_count(), 4);
        assert_eq!(chain.alive_count(), 4);
        assert!(!chain.is_complete());

        let first = chain
            .record_battle(ChainBattleResult::new(true, vec![0, 1, 2]).with_enemy(8, 5))
            .expect("battle 1");
        assert_eq!(first.battle_index, 0);
        assert_eq!(first.casualties, vec![3]);
        assert_eq!(chain.alive_count(), 3);
        assert!(!chain.roster()[3].alive);
        assert_eq!(chain.roster()[0].battles_survived, 1);

        // The dead do not return: naming soldier 3 a survivor is an
        // error and changes nothing.
        let err = chain
            .record_battle(ChainBattleResult::new(true, vec![0, 1, 3]))
            .expect_err("dead returned");
        assert_eq!(err, ChainError::DeadReturned(3));
        assert_eq!(chain.battles().len(), 1);
        assert_eq!(chain.alive_count(), 3);

        chain
            .record_battle(ChainBattleResult::new(false, vec![0, 1]).with_enemy(10, 4))
            .expect("battle 2");
        assert_eq!(chain.alive_count(), 2);
        let third = chain
            .record_battle(ChainBattleResult::new(true, vec![0, 1]).with_enemy(12, 7))
            .expect("battle 3");
        assert_eq!(third.battle_index, 2);
        assert!(chain.is_complete());
        assert_eq!(chain.next_battle_spec(), None);

        let result = chain.result();
        assert_eq!(result.seat, ChainSeat::Army);
        assert_eq!(result.battles_fought, 3);
        assert_eq!(result.battles_won, 2);
        assert_eq!(result.starting_count, 4);
        assert_eq!(result.survivors, 2);
        assert_eq!(result.casualties, 2);
        assert!(result.completed);

        // A fourth battle is refused.
        assert_eq!(
            chain.record_battle(ChainBattleResult::new(true, vec![0, 1])),
            Err(ChainError::Complete)
        );
    }

    #[test]
    fn chain_battles_are_overwhelming_and_escalate() {
        let mut chain = Chain::new(ChainSeat::SquadMember, roster(10));
        let mut enemy_counts = Vec::new();
        for survivors in [10, 8, 6] {
            let spec = chain.next_battle_spec().expect("spec");
            assert_eq!(spec.own_count, chain.alive_count());
            assert!(
                spec.enemy_count >= spec.own_count * 2,
                "odds not overwhelming: {spec:?}"
            );
            assert!(spec.odds >= 2.0, "{spec:?}");
            enemy_counts.push(spec.enemy_count);
            chain
                .record_battle(ChainBattleResult::new(true, (0..survivors).collect()))
                .expect("battle");
        }
        assert!(
            enemy_counts[0] < enemy_counts[1] && enemy_counts[1] < enemy_counts[2],
            "{enemy_counts:?}"
        );
        assert_eq!(CHAIN_BATTLES, 3);
    }

    #[test]
    fn chain_judgement_follows_compliance_and_contribution() {
        let judge = |compliance, contribution, alive, routed| {
            judge_individual(&IndividualContribution::new(
                compliance,
                contribution,
                alive,
                routed,
            ))
        };
        // Followed orders: buffed, whatever the personal tally.
        assert_eq!(
            judge(0.9, 0.1, true, false),
            IndividualJudgement::FollowedBuffed
        );
        assert_eq!(
            judge(0.6, 0.0, true, false),
            IndividualJudgement::FollowedBuffed
        );
        // Ignored orders and did great things, standing at the end.
        assert_eq!(
            judge(0.2, 0.9, true, false),
            IndividualJudgement::IgnoredGreat
        );
        // Ignored and contributed little, or did not stand: punished.
        assert_eq!(
            judge(0.2, 0.2, true, false),
            IndividualJudgement::FailedPunished
        );
        assert_eq!(
            judge(0.2, 0.9, false, false),
            IndividualJudgement::FailedPunished
        );
        assert_eq!(
            judge(0.2, 0.9, true, true),
            IndividualJudgement::FailedPunished
        );
        // Bad inputs read as nothing done, never as greatness.
        assert_eq!(
            judge(f32::NAN, f32::INFINITY, true, false),
            IndividualJudgement::FailedPunished
        );
    }

    #[test]
    fn chain_judgement_consequence_is_next_battles_starting_modifiers() {
        let mut chain = Chain::new(ChainSeat::Individual, player_roster(4));
        let record = chain
            .record_battle(
                ChainBattleResult::new(true, vec![0, 1, 2, 3])
                    .with_contribution(IndividualContribution::new(0.9, 0.4, true, false)),
            )
            .expect("battle 1");
        assert_eq!(record.judgement, Some(IndividualJudgement::FollowedBuffed));
        let you = &chain.roster()[0];
        assert!(you.nerve_modifier > 0.0, "{you:?}");
        assert!(you.health_modifier > 0.0, "{you:?}");
        assert!(you.starting_nerve(80.0) > 80.0);
        assert!(you.starting_health(100.0) > 100.0);
        // Everyone else starts the next battle unmodified.
        assert_eq!(chain.roster()[1].nerve_modifier.to_bits(), 0.0f32.to_bits());
        assert_eq!(
            chain.roster()[1].health_modifier.to_bits(),
            0.0f32.to_bits()
        );

        // Ignoring orders greatly replaces the buff with a smaller one;
        // consequences do not stack.
        let buffed_nerve = you.nerve_modifier;
        chain
            .record_battle(
                ChainBattleResult::new(true, vec![0, 1, 2, 3])
                    .with_contribution(IndividualContribution::new(0.1, 0.95, true, false)),
            )
            .expect("battle 2");
        let you = &chain.roster()[0];
        assert!(
            you.nerve_modifier > 0.0 && you.nerve_modifier < buffed_nerve,
            "{you:?}"
        );

        // Failing replaces it with a punishment, clamped at sane starts.
        chain
            .record_battle(
                ChainBattleResult::new(false, vec![0, 1])
                    .with_contribution(IndividualContribution::new(0.1, 0.1, true, false)),
            )
            .expect("battle 3");
        let you = &chain.roster()[0];
        assert!(you.nerve_modifier < 0.0, "{you:?}");
        assert!(you.health_modifier < 0.0, "{you:?}");
        assert!(you.starting_nerve(5.0) >= 0.0);
        assert!(you.starting_health(100.0) < 100.0);
        assert_eq!(
            chain.result().judgements,
            vec![
                IndividualJudgement::FollowedBuffed,
                IndividualJudgement::IgnoredGreat,
                IndividualJudgement::FailedPunished,
            ]
        );
    }

    #[test]
    fn chain_score_rewards_minimized_casualties() {
        let play = |survivors: Vec<u32>| {
            let mut chain = Chain::new(ChainSeat::Army, roster(10));
            for _ in 0..CHAIN_BATTLES {
                chain
                    .record_battle(
                        ChainBattleResult::new(true, survivors.clone()).with_enemy(20, 10),
                    )
                    .expect("battle");
            }
            chain
        };
        let intact = play((0..10).collect());
        let mauled = play((0..5).collect());
        assert_eq!(intact.result().casualties, 0);
        assert_eq!(mauled.result().casualties, 5);
        assert!(
            intact.score() > mauled.score(),
            "intact {} vs mauled {}",
            intact.score(),
            mauled.score()
        );
        assert_eq!(intact.score(), intact.result().score);
    }

    #[test]
    fn chain_individual_death_ends_the_chain_but_army_command_continues() {
        let mut individual = Chain::new(ChainSeat::Individual, player_roster(4));
        individual
            .record_battle(
                ChainBattleResult::new(false, vec![1, 2])
                    .with_contribution(IndividualContribution::new(0.1, 0.9, false, false)),
            )
            .expect("battle 1");
        assert!(individual.is_complete());
        assert!(!individual.result().completed);
        assert_eq!(individual.next_battle_spec(), None);

        // The same loss from above: the seat continues with who is left.
        let mut army = Chain::new(ChainSeat::Army, player_roster(4));
        army.record_battle(ChainBattleResult::new(false, vec![1, 2]))
            .expect("battle 1");
        assert!(!army.is_complete());
        assert_eq!(army.next_battle_spec().expect("spec").own_count, 2);

        // Nobody left ends any chain.
        let mut wiped = Chain::new(ChainSeat::SquadMember, roster(2));
        wiped
            .record_battle(ChainBattleResult::new(false, Vec::new()))
            .expect("battle 1");
        assert!(wiped.is_complete());
        assert_eq!(wiped.result().survivors, 0);
    }

    #[test]
    fn chain_rejects_unknown_and_duplicate_survivors() {
        let mut chain = Chain::new(ChainSeat::Army, roster(3));
        assert_eq!(
            chain.record_battle(ChainBattleResult::new(true, vec![0, 99])),
            Err(ChainError::UnknownEntry(99))
        );
        assert_eq!(
            chain.record_battle(ChainBattleResult::new(true, vec![0, 0, 1])),
            Err(ChainError::DuplicateSurvivor(0))
        );
        // Neither refusal recorded a battle or killed anyone.
        assert!(chain.battles().is_empty());
        assert_eq!(chain.alive_count(), 3);
    }
}
