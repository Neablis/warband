//! Who wins, over many fights. Run with `--profile sim-test`.

use glam::{Vec2, vec2};
use sim::command::Command;
use sim::dice::Dice;
use sim::driver::Driver;
use sim::fight::{self, Summary};
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use sim::scenario::{self, Scenario, Spawn};
use sim::tuning::Tuning;
use sim::world::World;

const FIGHTS: u32 = 400;

fn with_skills(mut duel: Scenario, blue_skill: f32, red_skill: f32) -> Scenario {
    duel.spawns[0].ai_skill = blue_skill;
    duel.spawns[1].ai_skill = red_skill;
    duel
}

fn many(scenario: &Scenario) -> Summary {
    fight::run_many(scenario, &Tuning::default(), 1, FIGHTS)
}

fn percent(wins: u32) -> f32 {
    100.0 * wins as f32 / FIGHTS as f32
}

#[test]
fn mirrored_duel_is_fair() {
    let result = many(&scenario::by_name("duel").unwrap());
    for wins in result.wins {
        assert!((43.0..=57.0).contains(&percent(wins)), "{result:?}");
    }
}

#[test]
fn better_duelist_usually_wins() {
    let duel = scenario::by_name("duel").unwrap();
    let result = many(&with_skills(duel, 0.9, 0.3));
    assert!(percent(result.wins[0]) >= 75.0, "{result:?}");
}

#[test]
fn duels_are_neither_instant_nor_a_slog() {
    for name in ["duel", "champions"] {
        let result = many(&scenario::by_name(name).unwrap());
        assert!(
            (6.0..=40.0).contains(&result.median_seconds),
            "{name}: {result:?}"
        );
    }
}

/// How a fighter in `no_single_habit_wins` fights.
#[derive(Clone, Copy, Debug)]
enum Habit {
    Quicks,
    Heavies,
    Waits,
    BreaksGuard,
    /// The AI at skill 0.5.
    Ai,
}

/// Steps late a scripted fighter sees the other.
const LATE: u16 = 15;

/// A scripted fighter's command. `heavy` is its memory: hold this attack into a heavy.
fn scripted(habit: Habit, w: &World, me: &Fighter, them: FighterId, heavy: &mut bool) -> Command {
    let Some(seen) = w.seen(them, LATE) else {
        return Command::default();
    };
    let face = seen.pos - me.pos;
    let distance = face.length();
    let t = &w.tuning;
    let quick_range = t.quick.reach + t.body_radius - 0.1;
    let heavy_range = t.heavy.reach + t.body_radius - 0.1;
    let free = matches!(me.stance, Stance::Ready | Stance::Guarding);
    let broken = matches!(seen.stance, Stance::Broken { .. });
    // Those who guard never let go, so attacking is never a feint.
    let guard = matches!(habit, Habit::Waits | Habit::BreaksGuard);
    // The attack to start now, if any.
    let start = match habit {
        Habit::Quicks => Some(AttackKind::Quick),
        Habit::Heavies => Some(AttackKind::Heavy),
        Habit::Waits => {
            (broken || matches!(seen.stance, Stance::Recovery { .. })).then_some(AttackKind::Quick)
        }
        Habit::BreaksGuard => match seen.stance {
            Stance::Guarding => Some(AttackKind::Heavy),
            Stance::Broken { .. } => Some(AttackKind::Quick),
            _ => None,
        },
        Habit::Ai => None,
    };
    let range = match start {
        Some(AttackKind::Heavy) => heavy_range,
        _ => quick_range,
    };
    let mut command = Command {
        face,
        guard,
        mv: if distance > quick_range {
            face.normalize_or_zero()
        } else {
            Vec2::ZERO
        },
        ..Command::default()
    };
    if let Some(kind) = start
        && free
        && distance <= range
    {
        *heavy = kind == AttackKind::Heavy;
        command.attack_pressed = true;
    }
    command.attack_held =
        *heavy && (command.attack_pressed || matches!(me.stance, Stance::WindUp { .. }));
    command
}

/// One fight. The seed decides how far apart they start and which side is which.
fn bout(first: Habit, second: Habit, seed: u64) -> Option<usize> {
    let apart = Dice::new(seed).range(2.0, 8.0);
    // The first habit is Blue in even fights and Red in odd ones.
    let swapped = seed % 2 == 1;
    let habits = if swapped {
        [second, first]
    } else {
        [first, second]
    };
    let spawn = |side, x| Spawn {
        side,
        level: 1,
        ai_skill: 0.5,
        pos: vec2(x, 0.0),
    };
    let scenario = Scenario {
        name: "bout".to_owned(),
        spawns: vec![
            spawn(Side::Blue, -apart / 2.0),
            spawn(Side::Red, apart / 2.0),
        ],
        player: None,
    };
    let mut w = World::new(&scenario, Tuning::default(), seed);
    let mut driver = Driver::new(&w, seed);
    let mut heavy = [false, false];
    // At most one of the two is the AI, so the other is the possessed one. Two
    // scripts need both commands, so those are sent to the world directly.
    while !w.is_over() && w.tick < fight::MAX_STEPS {
        let [blue_heavy, red_heavy] = &mut heavy;
        let command = |i: usize, them: u32, heavy: &mut bool| {
            (!matches!(habits[i], Habit::Ai))
                .then(|| scripted(habits[i], &w, &w.fighters[i], FighterId(them), heavy))
        };
        match (command(0, 1, blue_heavy), command(1, 0, red_heavy)) {
            (Some(a), Some(b)) => {
                w.step(&[(FighterId(0), a), (FighterId(1), b)].into());
            }
            (Some(player), None) => {
                driver.possessed = Some(FighterId(0));
                driver.step(&mut w, player);
            }
            (None, Some(player)) => {
                driver.possessed = Some(FighterId(1));
                driver.step(&mut w, player);
            }
            (None, None) => {
                driver.step(&mut w, Command::default());
            }
        }
    }
    let winner = w.winner()?;
    Some(usize::from((winner == Side::Red) != swapped))
}

/// `first`'s wins and `second`'s, over `FIGHTS` bouts.
fn bouts(first: Habit, second: Habit) -> [u32; 2] {
    let mut wins = [0, 0];
    for seed in 1..=u64::from(FIGHTS) {
        if let Some(who) = bout(first, second, seed) {
            wins[who] += 1;
        }
    }
    wins
}

#[test]
fn no_single_habit_wins() {
    use Habit::{Ai, BreaksGuard, Heavies, Quicks, Waits};
    let mut report = String::new();
    let mut failed = false;
    for (better, worse) in [
        (Quicks, Heavies),
        (Waits, Quicks),
        (BreaksGuard, Waits),
        (Ai, Quicks),
        (Ai, Heavies),
        (Ai, Waits),
    ] {
        let [won, lost] = bouts(better, worse);
        let decided = won + lost;
        let holds = decided * 2 >= FIGHTS && won * 10 >= decided * 6;
        failed |= !holds;
        report += &format!(
            "\n{better:?} v {worse:?}: {won} to {lost}, {} of {FIGHTS} decided{}",
            decided,
            if holds { "" } else { "  <- does not hold" }
        );
    }
    println!("{report}");
    assert!(!failed, "{report}");
}
