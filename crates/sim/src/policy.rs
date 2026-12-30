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
/// is fought as it is.
pub struct Played<'a, S>(pub &'a S, pub Player);

impl<S: PerSeed> PerSeed for Played<'_, S> {
    fn per_seed(&self, seed: u64) -> Cow<'_, Scenario> {
        let mut scenario = self.0.per_seed(seed).into_owned();
        if let Some(at) = scenario.player.filter(|&at| at < scenario.spawns.len()) {
            if self.1 == Player::Absent {
                scenario.spawns.remove(at);
                scenario.player = None;
            } else if let Some(spawn) = scenario.spawns.get_mut(at) {
                spawn.stands = false;
                if let Player::Ai(skill) = self.1 {
                    spawn.ai_skill = skill;
                }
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
    let walk = if in_reach {
        glam::Vec2::ZERO
    } else {
        face.normalize_or_zero()
    };
    match player {
        Player::Reckless => Command {
            face,
            mv: walk,
            attack_pressed: in_reach,
            ..Command::default()
        },
        Player::Cautious => {
            let open = enemy.pinned
                || matches!(
                    enemy.stance,
                    Stance::Recovery { .. } | Stance::Staggered { .. } | Stance::Broken { .. }
                );
            let attack = in_reach && open;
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
