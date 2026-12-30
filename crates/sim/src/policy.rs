//! Stand-ins for the player: what fills the player's slot when nobody holds it. Each
//! sends the same `Command` a person does (invariant 3), knows others only as they
//! were its reaction time ago, and draws nothing that does not come from the seed.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use crate::ai::{self, Mind};
use crate::command::Command;
use crate::fight::PerSeed;
use crate::fighter::{Fighter, FighterId, Stance};
use crate::scenario::Scenario;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Player {
    /// The game's own AI at this skill, from 0 to 1.
    Ai(f32),
    /// Turns to the nearest enemy and guards. Never walks or attacks.
    Passive,
    /// The slot is empty: that fighter is not in the fight.
    Absent,
    /// Walks at the nearest enemy and attacks. Never guards or dodges.
    Reckless,
    /// Holds its guard up, and attacks only an enemy it sees unable to answer.
    Cautious,
}

impl FromStr for Player {
    type Err = String;

    fn from_str(text: &str) -> Result<Player, String> {
        match text {
            "passive" => Ok(Player::Passive),
            "absent" => Ok(Player::Absent),
            "reckless" => Ok(Player::Reckless),
            "cautious" => Ok(Player::Cautious),
            _ => text
                .strip_prefix("ai:")
                .and_then(|skill| skill.parse::<f32>().ok())
                .filter(|skill| (0.0..=1.0).contains(skill))
                .map(Player::Ai)
                .ok_or_else(|| {
                    "expected passive, absent, reckless, cautious or ai:<skill from 0 to 1>"
                        .to_owned()
                }),
        }
    }
}

impl fmt::Display for Player {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Player::Ai(skill) => write!(f, "ai:{skill}"),
            Player::Passive => f.write_str("passive"),
            Player::Absent => f.write_str("absent"),
            Player::Reckless => f.write_str("reckless"),
            Player::Cautious => f.write_str("cautious"),
        }
    }
}

/// The same fights with a stand-in in the player's slot. A scenario with no player
/// is fought as it is. `Player::Absent` is carried out by the fight itself, which
/// takes the fighter out without moving anyone else's id.
pub struct Played<'a, S>(pub &'a S, pub Player);

impl<S: PerSeed> PerSeed for Played<'_, S> {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        let mut scenario = self.0.per_seed(seed).into_owned();
        if let Some(spawn) = scenario.player.and_then(|at| scenario.spawns.get_mut(at)) {
            spawn.stands = false;
            if let Player::Ai(skill) = self.1 {
                spawn.ai_skill = skill;
            }
        }
        Cow::Owned(scenario)
    }

    fn stalemate_draw(&self) -> bool {
        self.0.stalemate_draw()
    }

    fn player(&self) -> Option<Player> {
        Some(self.1)
    }

    fn groups(&self) -> Vec<&str> {
        self.0.groups()
    }
}

/// What the stand-in does this step. `mind` and `places` are the AI's, and only
/// `Player::Ai` uses them.
pub(crate) fn command(
    player: Player,
    world: &World,
    me: FighterId,
    mind: &mut Mind,
    places: &mut [u8],
) -> Command {
    match player {
        Player::Ai(_) => ai::decide(world, me, mind, places),
        Player::Passive | Player::Reckless | Player::Cautious => scripted(player, world, me),
        Player::Absent => Command::default(),
    }
}

/// The three with one habit each.
fn scripted(player: Player, world: &World, me: FighterId) -> Command {
    let own = usize::try_from(me.0)
        .ok()
        .and_then(|i| world.fighters.get(i));
    let Some(own) = own.filter(|f| f.stance != Stance::Down) else {
        return Command::default();
    };
    let Some(enemy) = nearest(world, own) else {
        return Command::default();
    };
    let face = enemy.pos - own.pos;
    let reach = world.tuning.quick.reach + world.tuning.body_radius - 0.1;
    let in_reach = face.length() <= reach;
    // A person presses and lets go: not on the step after a press, and again only
    // when the one the fighter remembers is about to lapse, so not two steps running
    // while a press is remembered for more than a step.
    // Never for a swing it cannot pay for.
    let ready = !matches!(own.stance, Stance::WindUp { elapsed: 0, .. })
        && own.remembered.is_none_or(|r| r.left <= 1)
        && own.stamina >= world.tuning.quick.stamina;
    let walk = if in_reach {
        glam::Vec2::ZERO
    } else {
        face.normalize_or_zero()
    };
    match player {
        Player::Reckless => Command {
            face,
            mv: walk,
            attack_pressed: in_reach && ready,
            ..Command::default()
        },
        Player::Cautious => {
            let attack = in_reach && ready && unable_to_answer(enemy.stance, enemy.pinned);
            // While its own swing is under way the guard stays as it was, since a new
            // press would cancel it.
            let swinging = matches!(own.stance, Stance::WindUp { .. });
            Command {
                face,
                mv: walk,
                attack_pressed: attack,
                guard: if attack || swinging {
                    own.guard_was_held
                } else {
                    true
                },
                ..Command::default()
            }
        }
        Player::Passive | Player::Ai(_) | Player::Absent => Command {
            face,
            guard: true,
            ..Command::default()
        },
    }
}

/// Whether an enemy in `stance` cannot strike back or block. A pin stops only walking
/// and dodging, so one behind its guard can still answer.
pub(crate) fn unable_to_answer(stance: Stance, pinned: bool) -> bool {
    match stance {
        Stance::Recovery { .. } | Stance::Staggered { .. } | Stance::Broken { .. } => true,
        Stance::Guarding => false,
        Stance::Ready
        | Stance::WindUp { .. }
        | Stance::Active { .. }
        | Stance::Dodging { .. }
        | Stance::Down => pinned,
    }
}

/// The nearest enemy still up, as `own` sees it. The first of equals.
fn nearest(world: &World, own: &Fighter) -> Option<crate::world::Seen> {
    let delay = ai::reaction_steps(own.ai_skill.clamp(0.0, 1.0));
    world
        .fighters
        .iter()
        .filter(|f| f.side != own.side)
        .filter_map(|f| world.seen(f.id, delay))
        .filter(|seen| seen.stance != Stance::Down)
        .min_by(|a, b| {
            let from = |s: &&crate::world::Seen| s.pos.distance_squared(own.pos);
            from(a).total_cmp(&from(b))
        })
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario_file::ScenarioFile;
    use crate::tuning::Tuning;

    /// Cautious's command against an enemy within reach that it has seen pinned for
    /// long enough, its guard up or not.
    fn against_the_pinned(guarding: bool) -> Command {
        let file = ScenarioFile::from_ron(&format!(
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-0.5, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: (0.5, 0.0), stands: {guarding})])"
        ))
        .expect("a scenario");
        let mut world = World::new(&file.expand(1), Tuning::default(), 1);
        for f in world.fighters.iter_mut().skip(1) {
            f.pinned_left = 200;
        }
        let enemy = FighterId(1);
        let hold = Command {
            guard: guarding,
            ..Command::default()
        };
        for _ in 0..40 {
            world.step(&crate::command::orders([(enemy, hold)]), &mut Vec::new());
        }
        scripted(Player::Cautious, &world, FighterId(0))
    }

    #[test]
    fn a_pinned_enemy_behind_its_guard_is_no_opening_for_cautious() {
        assert!(against_the_pinned(false).attack_pressed);
        assert!(!against_the_pinned(true).attack_pressed);
    }
}
