//! Stand-ins for the player: what fills the player's slot when nobody holds it. Each
//! sends the same `Command` a person does (invariant 3), knows others only as they
//! were its reaction time ago, and draws nothing that does not come from the seed.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use crate::ai::{self, Mind};
use crate::command::Command;
use crate::dice::Dice;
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
    /// Holds its guard up, and attacks only an enemy it sees unable to answer, or
    /// whose blow it has just blocked.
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
    accounts: &ai::Accounts,
) -> Command {
    match player {
        Player::Ai(_) => ai::decide(world, me, mind, places, accounts),
        Player::Passive | Player::Reckless | Player::Cautious => scripted(player, world, me),
        Player::Absent => Command::default(),
    }
}

// How a scripted player presses, in steps of a sixtieth of a second. These are what
// a person can do, not what makes it win.

/// An opening is tapped at about five times a second.
const TAP_EVERY: u32 = 12;
/// Each tap lands anywhere in this many steps, since nobody times a finger to one:
/// about a tenth of a second, and so no two are nearer than 7 steps.
const TAP_SPREAD: u16 = 6;
/// A blow on one's own guard is answered 150 to 250 ms later: a simple reaction with
/// one answer ready, quicker than reading what the enemy does, which the slot's
/// reaction time stands for. A person is told of the block by a flash and a clang
/// (there is no rumble), so the low end is as fast as a person gets.
const FELT_AFTER: u16 = 9;
const FELT_SPREAD: u16 = 7;

/// From 0 up to `spread`, fixed by the seed, the fighter and `of`.
fn jitter(world: &World, me: FighterId, of: u32, spread: u16) -> u16 {
    let own = world.seed ^ (u64::from(me.0) + 1).wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut dice = Dice::new(own ^ (u64::from(of) + 1).wrapping_mul(0xA24B_AED4_963E_E407));
    let roll = dice.range(0.0, f32::from(spread));
    (0..spread).find(|&n| roll < f32::from(n + 1)).unwrap_or(0)
}

/// Whether the hand, tapping away, comes down on this step.
fn taps(world: &World, me: FighterId) -> bool {
    let at = jitter(world, me, world.tick / TAP_EVERY, TAP_SPREAD);
    world.tick % TAP_EVERY == u32::from(at)
}

/// Whether this is the step on which the blow last felt on the guard is answered.
fn answers_the_block(world: &World, me: FighterId, since: u16) -> bool {
    let blocked_at = world.tick.saturating_sub(u32::from(since));
    since == FELT_AFTER + jitter(world, me, blocked_at, FELT_SPREAD)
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
    // Never for a swing it cannot pay for. What the game remembers of a press is not
    // shown to a player, so it has no part in when the next one comes.
    let can_pay = own.stamina >= world.tuning.quick.stamina;
    let walk = if in_reach {
        glam::Vec2::ZERO
    } else {
        face.normalize_or_zero()
    };
    match player {
        Player::Reckless => Command {
            face,
            mv: walk,
            attack_pressed: in_reach && can_pay && taps(world, me),
            ..Command::default()
        },
        Player::Cautious => {
            // Just after a block the one answer is what the hand is doing: a tap
            // beside it would come sooner after it than a hand can.
            let quiet = FELT_AFTER + FELT_SPREAD + TAP_SPREAD;
            let press = if own.since_guard_hit < quiet {
                answers_the_block(world, me, own.since_guard_hit)
            } else {
                unable_to_answer(enemy.stance, enemy.pinned) && taps(world, me)
            };
            let attack = in_reach && can_pay && press;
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
        | Stance::Drawing { .. }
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

    /// One against one, within reach, the enemy guarding or not, after time to be
    /// seen as it now stands.
    fn face_to_face(tuning: Tuning, guarding: bool, pinned: u16) -> World {
        let file = ScenarioFile::from_ron(&format!(
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-0.5, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: (0.5, 0.0), stands: {guarding})])"
        ))
        .expect("a scenario");
        let mut world = World::new(&file.expand(1), tuning, 1);
        for f in world.fighters.iter_mut().skip(1) {
            f.pinned_left = pinned;
        }
        for _ in 0..40 {
            let orders = crate::command::orders([(FighterId(1), hold(guarding))]);
            world.step(&orders, &mut Vec::new());
        }
        world
    }

    fn hold(guard: bool) -> Command {
        Command {
            guard,
            ..Command::default()
        }
    }

    /// The steps between one press and the next, over 2000 steps against an enemy
    /// that is always an opening, with health and stamina never running out.
    fn gaps_between_presses(player: Player, press_memory_steps: u16) -> Vec<u32> {
        let tuning = Tuning {
            press_memory_steps,
            ..Tuning::default()
        };
        let mut world = face_to_face(tuning, false, u16::MAX);
        let mut presses = Vec::new();
        for _ in 0..2000 {
            for f in &mut world.fighters {
                f.health = 100.0;
                f.stamina = 100.0;
                f.pinned_left = if f.id == FighterId(1) { u16::MAX } else { 0 };
                f.pos = f.prev_pos;
                f.knock_left = 0;
            }
            let command = scripted(player, &world, FighterId(0));
            if command.attack_pressed {
                presses.push(world.tick);
            }
            let orders =
                crate::command::orders([(FighterId(0), command), (FighterId(1), hold(false))]);
            world.step(&orders, &mut Vec::new());
        }
        presses
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some(b - a),
                _ => None,
            })
            .collect()
    }

    /// A hand taps about five times a second and does not land on the same step each
    /// time, whatever the game remembers of a press.
    #[test]
    fn presses_come_at_a_hands_pace_whatever_is_remembered() {
        for player in [Player::Reckless, Player::Cautious] {
            for memory in [0, 1, 10] {
                let gaps = gaps_between_presses(player, memory);
                let low = gaps.iter().min().copied().unwrap_or(0);
                let high = gaps.iter().max().copied().unwrap_or(0);
                assert!(low >= 7, "{player}, memory {memory}: {low} steps apart");
                assert!(high <= 17, "{player}, memory {memory}: {high} steps apart");
                assert!(low < high, "{player}, memory {memory}: always {low}");
            }
        }
    }

    /// The steps after a blow on its guard at which Cautious presses, against an
    /// enemy that shows it no opening.
    fn counters(blocked_at: u32) -> Vec<u16> {
        let mut world = face_to_face(Tuning::default(), false, 0);
        (1..=20)
            .filter(|&since| {
                world.tick = blocked_at + u32::from(since);
                if let Some(own) = world.fighters.first_mut() {
                    own.since_guard_hit = since;
                }
                scripted(Player::Cautious, &world, FighterId(0)).attack_pressed
            })
            .collect()
    }

    /// The hundreds of fights behind one rate must not share one hand.
    #[test]
    fn each_seed_gives_the_hand_its_own_timing() {
        let mut world = face_to_face(Tuning::default(), false, 0);
        let mut tapped = |seed| {
            world.seed = seed;
            (0..600)
                .filter(|&tick| {
                    world.tick = tick;
                    taps(&world, FighterId(0))
                })
                .collect::<Vec<u32>>()
        };
        assert_ne!(tapped(1), tapped(2));
    }

    #[test]
    fn a_blocked_blow_is_answered_once_after_a_persons_reaction() {
        let mut delays = Vec::new();
        for blocked_at in (100..2000).step_by(37) {
            let pressed = counters(blocked_at);
            let [delay] = pressed.as_slice() else {
                panic!("blocked at {blocked_at}: pressed at {pressed:?}");
            };
            assert!((9..=15).contains(delay), "{delay} steps after the block");
            delays.push(*delay);
        }
        delays.sort_unstable();
        delays.dedup();
        assert!(delays.len() > 3, "always about the same: {delays:?}");
    }

    /// Against an opening the answer still comes first, no tap crowds it, and the
    /// tapping takes up again soon after.
    #[test]
    fn tapping_resumes_after_the_answer_to_a_block() {
        let mut world = face_to_face(Tuning::default(), false, 200);
        for blocked_at in (100..2000).step_by(37) {
            let pressed: Vec<u16> = (1..=40)
                .filter(|&since| {
                    world.tick = blocked_at + u32::from(since);
                    if let Some(own) = world.fighters.first_mut() {
                        own.since_guard_hit = since;
                    }
                    scripted(Player::Cautious, &world, FighterId(0)).attack_pressed
                })
                .collect();
            let [answer, next, ..] = pressed.as_slice() else {
                panic!("blocked at {blocked_at}: pressed at {pressed:?}");
            };
            assert!((9..=15).contains(answer), "first press at {answer}");
            assert!(next - answer >= 7, "pressed at {pressed:?}");
            assert!(*next <= 39, "no tap again until {next}");
        }
    }

    /// Whether Cautious presses, over a second, against an enemy within reach that it
    /// has seen pinned for long enough, its guard up or not.
    fn presses_on_the_pinned(guarding: bool) -> bool {
        let mut world = face_to_face(Tuning::default(), guarding, 200);
        (0..60).any(|_| {
            let pressed = scripted(Player::Cautious, &world, FighterId(0)).attack_pressed;
            let orders = crate::command::orders([(FighterId(1), hold(guarding))]);
            world.step(&orders, &mut Vec::new());
            pressed
        })
    }

    #[test]
    fn a_pinned_enemy_behind_its_guard_is_no_opening_for_cautious() {
        assert!(presses_on_the_pinned(false));
        assert!(!presses_on_the_pinned(true));
    }
}
