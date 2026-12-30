//! The opponent: what it may know, and what it does with it.

use std::collections::BTreeMap;

use glam::{Vec2, vec2};
use sim::ai::{self, Intent, Mind};
use sim::combat::Event;
use sim::command::Command;
use sim::driver::Driver;
use sim::fight;
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::scenario::{self, Scenario, Spawn};
use sim::tuning::Tuning;
use sim::world::World;

/// The AI under test.
const AI: FighterId = FighterId(0);
/// The fighter the test drives.
const FOE: FighterId = FighterId(1);

fn world(skill: f32, distance: f32, seed: u64) -> World {
    let spawn = |side, ai_skill, x| Spawn {
        side,
        level: 1,
        ai_skill,
        pos: vec2(x, 0.0),
        stands: false,
    };
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: vec![
            spawn(Side::Blue, skill, 0.0),
            spawn(Side::Red, 0.5, distance),
        ],
        player: None,
    };
    World::new(&scenario, Tuning::default(), seed)
}

/// Turns toward the AI and does `then`.
fn facing_ai(w: &World, then: Command) -> Command {
    let between = w.fighters[0].pos - w.fighters[1].pos;
    Command {
        face: between,
        ..then
    }
}

/// Runs `steps` steps with `foe` driving the other fighter. Returns every event.
fn play(
    w: &mut World,
    driver: &mut Driver,
    steps: u32,
    mut foe: impl FnMut(&World) -> Command,
) -> Vec<Event> {
    driver.possessed = Some(FOE);
    let mut events = Vec::new();
    for _ in 0..steps {
        let command = foe(w);
        events.extend(driver.step(w, command));
    }
    events
}

/// The AI's command for each step against a foe who does what `foe` says, told the
/// steps since `start`.
fn ai_commands(seed: u64, start: u32, foe: fn(u32) -> Command) -> Vec<Command> {
    // Out of the reach of both attacks, but near enough that it has choices to make.
    let mut w = world(1.0, 2.3, seed);
    let mut mind = Mind::new(seed, AI);
    (0u32..60)
        .map(|step| {
            let command = ai::decide(&w, AI, &mut mind);
            let theirs = step.checked_sub(start).map_or_else(Command::default, foe);
            w.step(&BTreeMap::from([(AI, command), (FOE, theirs)]));
            // Held where it started, or it would walk into reach and be hit.
            w.fighters[0].pos = Vec2::ZERO;
            command
        })
        .collect()
}

fn nothing(_: u32) -> Command {
    Command::default()
}

fn quick_at_0(step: u32) -> Command {
    Command {
        attack_pressed: step == 0,
        ..Command::default()
    }
}

fn heavy_at_0(step: u32) -> Command {
    Command {
        attack_held: true,
        ..quick_at_0(step)
    }
}

/// The two foes look the same until `apart` steps after their attacks start. Over 100
/// seeds, and every point of the AI's six step thinking cycle, the AI must ask the same
/// of its fighter for a further 15 steps, and somewhere after that stop doing so.
fn assert_blind_for_a_reaction(apart: u32, a: fn(u32) -> Command, b: fn(u32) -> Command) {
    let mut ever_differed = false;
    for seed in 0..100 {
        for start in 0..6 {
            let one = ai_commands(seed, start, a);
            let other = ai_commands(seed, start, b);
            let first = (0u32..)
                .zip(one.iter().zip(&other))
                .find(|(_, (x, y))| x != y);
            if let Some((first, _)) = first {
                ever_differed = true;
                let earliest = start + apart + 16;
                assert!(
                    first >= earliest,
                    "seed {seed}: the AI answered on step {first}, before step {earliest}"
                );
            }
        }
    }
    assert!(
        ever_differed,
        "the AI never answered, so this proves nothing"
    );
}

#[test]
fn cannot_react_faster_than_a_person() {
    assert_blind_for_a_reaction(0, nothing, quick_at_0);
}

#[test]
fn cannot_know_a_heavy_before_its_tell() {
    // They part at the tell, a quick wind-up's length after they start.
    assert_blind_for_a_reaction(14, quick_at_0, heavy_at_0);
}

#[test]
fn breaks_a_guard_that_never_drops() {
    let broke = (0..100)
        .filter(|&seed| {
            let mut w = world(0.5, 4.0, seed);
            let mut driver = Driver::new(&w, seed);
            let guard = Command {
                guard: true,
                ..Command::default()
            };
            play(&mut w, &mut driver, 1200, |w| facing_ai(w, guard))
                .iter()
                .any(|e| matches!(e, Event::GuardBroke { who: FOE, .. }))
        })
        .count();
    assert!(broke >= 90, "broke the guard in {broke} of 100 fights");
}

#[test]
fn sometimes_guards_before_a_quick_lands() {
    let blocked = (0..100)
        .filter(|&seed| {
            let mut w = world(1.0, 4.0, seed);
            let mut driver = Driver::new(&w, seed);
            play(&mut w, &mut driver, 600, |w| {
                let attack = w.fighters[1].stance == Stance::Ready
                    && w.fighters[1].pos.distance(w.fighters[0].pos) < 1.85;
                let walk = (w.fighters[0].pos - w.fighters[1].pos).normalize_or_zero();
                facing_ai(
                    w,
                    Command {
                        mv: walk,
                        attack_pressed: attack,
                        ..Command::default()
                    },
                )
            })
            .iter()
            .any(|e| {
                matches!(
                    e,
                    Event::Blocked {
                        who: AI,
                        kind: AttackKind::Quick,
                        ..
                    }
                )
            })
        })
        .count();
    // Measured 100; 8 with the AI never choosing to guard.
    assert!(blocked >= 90, "blocked a quick in {blocked} of 100 fights");
}

/// The foe's steps from one quick to the next.
const BETWEEN_QUICKS: u32 = 70;

/// Over 100 seeds, fifteen seconds each, the quicks a fighter of `skill` blocks from a
/// foe who walks up to it and throws one every so often. The foe keeps its own time, or
/// one that was hit more would be answered by fewer. Neither tires or wears down.
fn quicks_blocked(skill: f32) -> u32 {
    let mut blocked = 0;
    for seed in 0..100 {
        let mut w = world(skill, 4.0, seed);
        let mut driver = Driver::new(&w, seed);
        for step in 0..900 {
            refresh(&mut w);
            let events = play(&mut w, &mut driver, 1, |w| {
                let apart = w.fighters[0].pos - w.fighters[1].pos;
                let attack = step % BETWEEN_QUICKS == 40 && apart.length() < 1.85;
                facing_ai(
                    w,
                    Command {
                        mv: apart.normalize_or_zero(),
                        attack_pressed: attack,
                        ..Command::default()
                    },
                )
            });
            for event in events {
                if matches!(
                    event,
                    Event::Blocked {
                        who: AI,
                        kind: AttackKind::Quick,
                        ..
                    }
                ) {
                    blocked += 1;
                }
            }
        }
    }
    blocked
}

fn refresh(w: &mut World) {
    for f in &mut w.fighters {
        f.health = 100.0;
        f.guard = 100.0;
        f.stamina = 100.0;
    }
}

/// The foe's steps from one heavy to the next: longer than a heavy takes, or the next
/// would be chained from the recovery of the last.
const BETWEEN_HEAVIES: u32 = 100;

/// Over 100 seeds, fifteen seconds each, a foe in reach throws a heavy every so often
/// facing away, so there is nothing to dodge. Returns the wind-ups that a fighter of
/// `skill` hit with a blow it began while it could see them.
fn windups_punished(skill: f32) -> u32 {
    // The AI's reaction time at this skill, in steps.
    let delay = if skill < 0.5 { 22 } else { 20 };
    let mut punished = 0;
    for seed in 0..100 {
        let mut w = world(skill, 1.5, seed);
        let mut driver = Driver::new(&w, seed);
        let mut saw_it = false;
        for step in 0..900 {
            refresh(&mut w);
            w.fighters[1].pos = vec2(1.5, 0.0);
            let seen = w.seen(FOE, delay).map(|seen| seen.stance);
            let winding = matches!(
                w.fighters[1].stance,
                Stance::WindUp {
                    kind: AttackKind::Heavy,
                    ..
                }
            );
            let events = play(&mut w, &mut driver, 1, |w| {
                let mut command = facing_ai(
                    w,
                    Command {
                        attack_pressed: step % BETWEEN_HEAVIES == 40,
                        attack_held: true,
                        ..Command::default()
                    },
                );
                command.face = -command.face;
                command
            });
            for event in events {
                match event {
                    Event::WindUpStarted { who: AI, .. } => {
                        saw_it = matches!(seen, Some(Stance::WindUp { .. }));
                    }
                    Event::Hurt { who: FOE, .. } if winding && saw_it => {
                        punished += 1;
                        saw_it = false;
                    }
                    _ => {}
                }
            }
        }
    }
    punished
}

#[test]
fn ordinary_guards_quicks_less_often() {
    let ordinary = quicks_blocked(scenario::ORDINARY_SKILL);
    let veteran = quicks_blocked(0.5);
    println!("blocked {ordinary} at ordinary skill, {veteran} at 0.5");
    // Measured 377 and 805.
    assert!(
        veteran > 0 && ordinary * 100 <= veteran * 60,
        "blocked {ordinary} quicks at ordinary skill, {veteran} at 0.5"
    );
}

#[test]
fn ordinary_misses_more_windups() {
    let ordinary = windups_punished(scenario::ORDINARY_SKILL);
    let veteran = windups_punished(0.5);
    println!("punished {ordinary} wind-ups at ordinary skill, {veteran} at 0.5");
    // Measured 32 and 64.
    assert!(
        veteran > 0 && ordinary * 100 <= veteran * 60,
        "punished {ordinary} wind-ups at ordinary skill, {veteran} at 0.5"
    );
}

/// Over `steps` steps a foe in reach presses for a heavy every `every` steps, facing
/// away. Returns how many heavies an ordinary soldier saw through, and how many of
/// those it meant to strike while it could see them.
fn heavies_gone_for(seed: u64, every: u32, steps: u32) -> (u16, u16) {
    let mut w = world(scenario::ORDINARY_SKILL, 1.5, seed);
    let mut driver = Driver::new(&w, seed);
    let (mut gone_for, mut seen_thrown) = (0u16, 0u16);
    // Steps it has seen the present attack for, and whether it has meant to strike it.
    let (mut for_steps, mut meant, mut was_winding) = (0u16, false, false);
    for step in 0..steps {
        refresh(&mut w);
        w.fighters[1].pos = vec2(1.5, 0.0);
        let seen = w.seen(FOE, 22).map(|seen| seen.stance);
        let winding = matches!(seen, Some(Stance::WindUp { .. }));
        let attacking =
            winding || matches!(seen, Some(Stance::Active { .. } | Stance::Recovery { .. }));
        play(&mut w, &mut driver, 1, |w| {
            let mut command = facing_ai(
                w,
                Command {
                    attack_pressed: step % every == 40 % every,
                    attack_held: true,
                    ..Command::default()
                },
            );
            command.face = -command.face;
            command
        });
        // Over when nothing is left to see, or when the next is chained onto it.
        if for_steps > 0 && (!attacking || (winding && !was_winding)) {
            seen_thrown += 1;
            gone_for += u16::from(meant);
            (for_steps, meant) = (0, false);
        }
        if attacking {
            for_steps += 1;
            // Until it has had time to think, it is still on its last choice.
            meant |=
                for_steps > 6 && matches!(driver.minds[0].intent, Intent::Strike | Intent::Punish);
        }
        was_winding = winding;
    }
    assert!(seen_thrown > 0, "seed {seed}: it never saw a heavy thrown");
    (gone_for, seen_thrown)
}

/// Over 100 seeds, the share of spaced heavies it means to strike.
fn share_of_heavies_gone_for() -> f32 {
    let (mut gone_for, mut seen_thrown) = (0u16, 0u16);
    for seed in 0..100 {
        let (gone, seen) = heavies_gone_for(seed, BETWEEN_HEAVIES, 900);
        gone_for += gone;
        seen_thrown += seen;
    }
    f32::from(gone_for) / f32::from(seen_thrown)
}

#[test]
fn ordinary_weighs_the_opening_of_each_of_a_string_of_attacks() {
    // Pressing this often, about a third of the heavies are chained from the recovery of
    // the last. The rest start afresh, after the soldier's blow has broken the string.
    let shares: Vec<f32> = (0..100)
        .map(|seed| {
            let (gone, seen) = heavies_gone_for(seed, 6, 1800);
            f32::from(gone) / f32::from(seen)
        })
        .collect();
    let least = shares.iter().copied().fold(1.0, f32::min);
    let most = shares.iter().copied().fold(0.0, f32::max);
    println!("meant to strike between {least} and {most} of a string of heavies");
    // Measured 0.2 and 0.69.
    assert!(
        least >= 0.05 && most <= 0.95,
        "meant to strike between {least} and {most} of a string of heavies"
    );
}

#[test]
fn ordinary_decides_once_about_each_opening() {
    let share = share_of_heavies_gone_for();
    println!("meant to strike {share} of the heavies");
    // It has the habit half the time. Deciding afresh as it goes would give it many
    // chances at each heavy, and it would go for more. Measured 0.42; 0.61 deciding
    // every step.
    assert!(
        (0.3..=0.52).contains(&share),
        "meant to strike {share} of the heavies"
    );
}

/// Over fifteen seconds, the share of the quicks of a foe who never stops pressing that
/// an ordinary soldier blocks. Each quick is chained from the recovery of the last.
fn share_blocked_of_a_masher(seed: u64) -> f32 {
    let mut w = world(scenario::ORDINARY_SKILL, 1.5, seed);
    let mut driver = Driver::new(&w, seed);
    let (mut blocked, mut swung) = (0u16, 0u16);
    for step in 0..900 {
        refresh(&mut w);
        let events = play(&mut w, &mut driver, 1, |w| {
            facing_ai(
                w,
                Command {
                    attack_pressed: step % 6 == 0,
                    ..Command::default()
                },
            )
        });
        for event in events {
            match event {
                Event::Swung { who: FOE, .. } => swung += 1,
                Event::Blocked { who: AI, .. } => blocked += 1,
                _ => {}
            }
        }
    }
    assert!(swung > 0, "seed {seed}: the foe never swung");
    f32::from(blocked) / f32::from(swung)
}

#[test]
fn ordinary_weighs_each_of_a_string_of_attacks() {
    let shares: Vec<f32> = (0..100).map(share_blocked_of_a_masher).collect();
    let least = shares.iter().copied().fold(1.0, f32::min);
    let most = shares.iter().copied().fold(0.0, f32::max);
    println!("blocked between {least} and {most} of a masher's quicks");
    // A habit rolled once for the whole string leaves some fights with none blocked
    // and others with all of them (0 and 1). Measured 0.2 and 0.75.
    assert!(
        least >= 0.05 && most <= 0.8,
        "blocked between {least} and {most} of a masher's quicks"
    );
}

/// How far a foe who never moves of itself is pushed from where it stood, over fifteen
/// seconds. `foe` says what else it does, told the step, and it does so facing away.
fn pushed(seed: u64, foe: fn(u32) -> Command) -> f32 {
    let mut w = world(scenario::ORDINARY_SKILL, 1.5, seed);
    let mut driver = Driver::new(&w, seed);
    let stood = w.fighters[1].pos;
    let mut furthest = 0.0f32;
    for step in 0..900 {
        refresh(&mut w);
        play(&mut w, &mut driver, 1, |w| {
            let mut command = facing_ai(w, foe(step));
            command.face = -command.face;
            command
        });
        furthest = furthest.max(w.fighters[1].pos.distance(stood));
    }
    furthest
}

fn spaced_heavies(step: u32) -> Command {
    heavy_at_0(step % BETWEEN_HEAVIES)
}

#[test]
fn ordinary_does_not_walk_a_still_foe_about() {
    let furthest = (0..100)
        .map(|seed| pushed(seed, nothing))
        .fold(0.0, f32::max);
    println!("pushed a still foe {furthest} m at most");
    // Measured 0.62; 10.7 when a dropped guard walked on into the foe.
    assert!(furthest <= 1.0, "pushed a still foe {furthest} m");

    // A foe it never sees attack gives it no opening to miss, so this one does.
    let furthest = (0..100)
        .map(|seed| pushed(seed, spaced_heavies))
        .fold(0.0, f32::max);
    println!("pushed a foe who throws heavies {furthest} m at most");
    // Measured 1.05; 3.17 when a missed opening walked in.
    assert!(
        furthest <= 2.0,
        "pushed a foe who throws heavies {furthest} m"
    );
}

#[test]
fn punishes_a_broken_guard() {
    for seed in 0..100 {
        let mut w = world(1.0, 2.5, seed);
        let mut driver = Driver::new(&w, seed);
        w.fighters[1].stance = Stance::Broken { left: 60 };
        let mut struck = false;
        for _ in 0..30 {
            play(&mut w, &mut driver, 1, |_| Command::default());
            struck |= matches!(driver.minds[0].intent, Intent::Strike | Intent::Punish);
        }
        assert!(struck, "seed {seed}: never went for the broken guard");
    }
}

/// The AI's command each step, guarding within reach of a foe who throws a quick that
/// either reaches it or, thrown facing away, misses. And the step the AI blocked it on.
fn commands_round_a_block(seed: u64, away: bool) -> (Vec<Command>, Option<usize>) {
    let mut w = world(1.0, 1.5, seed);
    let mut mind = Mind::new(seed, AI);
    let mut blocked = None;
    let commands = (0usize..90)
        .map(|step| {
            let command = ai::decide(&w, AI, &mut mind);
            let mut theirs = facing_ai(
                &w,
                Command {
                    attack_pressed: step == 30,
                    ..Command::default()
                },
            );
            if away {
                theirs.face = -theirs.face;
            }
            let events = w.step(&BTreeMap::from([(AI, command), (FOE, theirs)]));
            if events
                .iter()
                .any(|e| matches!(e, Event::Blocked { who: AI, .. }))
            {
                blocked.get_or_insert(step);
            }
            command
        })
        .collect();
    (commands, blocked)
}

/// A block is the AI's own, but it is the enemy's blow it learns of by it.
#[test]
fn cannot_answer_a_blow_on_its_guard_faster_than_a_person() {
    let mut blocks = 0;
    let mut ever_differed = false;
    for seed in 0..600 {
        let (hit, blocked) = commands_round_a_block(seed, false);
        let Some(blocked) = blocked else {
            continue;
        };
        blocks += 1;
        let (miss, _) = commands_round_a_block(seed, true);
        if let Some(first) = (0..hit.len()).find(|&i| hit[i] != miss[i]) {
            ever_differed = true;
            assert!(
                first >= blocked + 15,
                "seed {seed}: the AI answered its block {} steps after it",
                first - blocked
            );
        }
    }
    assert!(blocks >= 300, "blocked in only {blocks} of 600 fights");
    assert!(
        ever_differed,
        "the AI never answered, so this proves nothing"
    );
}

/// An AI that always rethinks on the same steps of the six for one id answers sooner or
/// later than the other id does, every time.
#[test]
fn neither_id_has_a_thinking_step_of_its_own() {
    let duel = scenario::by_name("duel").unwrap();
    // For each id, how many fights had it thinking on each of the six steps.
    let mut counts = [[0u32; 6]; 2];
    for seed in 0..600 {
        let mut w = World::new(&duel, Tuning::default(), seed);
        let mut driver = Driver::new(&w, seed);
        let mut seen = [None, None];
        let mut before = [driver.minds[0].intent, driver.minds[1].intent];
        while !w.is_over() && w.tick < 600 {
            let tick = w.tick;
            driver.step(&mut w, Command::default());
            for id in 0..2 {
                let now = driver.minds[id].intent;
                // Every mind thinks on its first step, whatever its turn.
                if tick > 0 && now != before[id] {
                    let phase = tick % 6;
                    assert_eq!(
                        *seen[id].get_or_insert(phase),
                        phase,
                        "seed {seed}: id {id} changed its mind off its step"
                    );
                }
                before[id] = now;
            }
        }
        for (count, phase) in counts.iter_mut().zip(seen) {
            if let Some(phase) = phase {
                count[phase as usize] += 1;
            }
        }
    }
    // An even share is 100 of 600.
    for (id, count) in counts.iter().enumerate() {
        assert!(
            count.iter().all(|n| (60..=140).contains(n)),
            "id {id} thought on each step in {count:?} fights"
        );
    }
}

/// What the AI did against a foe stood facing it, close enough to strike.
struct Watched {
    /// How many of `steps` steps it meant each of these.
    blocking: u32,
    striking: u32,
    events: Vec<Event>,
    steps: u32,
    dodged: bool,
}

/// The foe never tires or wears down and never moves. `foe` says what else it does,
/// told the step.
fn watch(seed: u64, steps: u32, foe: fn(u32) -> Command) -> Watched {
    let mut w = world(1.0, 1.5, seed);
    let mut driver = Driver::new(&w, seed);
    let mut watched = Watched {
        blocking: 0,
        striking: 0,
        events: Vec::new(),
        steps,
        dodged: false,
    };
    for step in 0..steps {
        w.fighters[0].stamina = 100.0;
        w.fighters[1].guard = 100.0;
        w.fighters[1].health = 100.0;
        w.fighters[1].pos = vec2(1.5, 0.0);
        watched
            .events
            .extend(play(&mut w, &mut driver, 1, |w| facing_ai(w, foe(step))));
        watched.dodged |= matches!(w.fighters[0].stance, Stance::Dodging { .. });
        watched.blocking += u32::from(driver.minds[0].intent == Intent::Block);
        watched.striking += u32::from(matches!(
            driver.minds[0].intent,
            Intent::Strike | Intent::Feint
        ));
    }
    watched
}

fn hold_guard(_: u32) -> Command {
    Command {
        guard: true,
        ..Command::default()
    }
}

#[test]
fn goes_at_a_held_guard_with_heavies() {
    let (mut striking, mut steps, mut heavies) = (0, 0, 0);
    for seed in 0..100 {
        let watched = watch(seed, 300, hold_guard);
        striking += watched.striking;
        steps += watched.steps;
        heavies += u32::from(watched.events.iter().any(|e| {
            matches!(
                e,
                Event::Swung {
                    who: AI,
                    kind: AttackKind::Heavy
                }
            )
        }));
    }
    // Measured 24339 of 30000 (81%), and a heavy in all 100 fights.
    assert!(
        striking * 100 >= steps * 60,
        "meant to strike on {striking} of {steps} steps"
    );
    assert!(heavies >= 90, "swung a heavy in {heavies} of 100 fights");
}

#[test]
fn sometimes_feints() {
    let feinted = (0..100)
        .filter(|&seed| {
            watch(seed, 300, hold_guard)
                .events
                .contains(&Event::Feinted { who: AI })
        })
        .count();
    // Measured 25.
    assert!(feinted >= 10, "feinted in {feinted} of 100 fights");
}

#[test]
fn guards_in_reach_of_a_free_enemy() {
    let (mut blocking, mut steps) = (0, 0);
    for seed in 0..100 {
        let watched = watch(seed, 120, nothing);
        blocking += watched.blocking;
        steps += watched.steps;
    }
    // Measured 11401 of 12000 (95%).
    assert!(
        blocking * 100 >= steps * 80,
        "guarded on {blocking} of {steps} steps"
    );
}

#[test]
fn dodges_a_heavy_it_sees_coming() {
    let dodged = (0..100)
        .filter(|&seed| watch(seed, 120, |step| heavy_at_0(step.wrapping_sub(30))).dodged)
        .count();
    // Measured 23. In the other fights it mostly steps out of reach first.
    assert!(dodged >= 10, "dodged the heavy in {dodged} of 100 fights");
}

#[test]
fn aims_where_a_walking_enemy_has_got_to() {
    let mut w = world(1.0, 6.0, 1);
    let mut mind = Mind::new(1, AI);
    let walk = Command {
        mv: Vec2::Y,
        ..Command::default()
    };
    for step in 0..60 {
        let command = ai::decide(&w, AI, &mut mind);
        // Once what it sees is of an enemy already walking.
        if step >= 30 {
            let there = w.fighters[1].pos - w.fighters[0].pos;
            let off = command.face.angle_to(there).to_degrees().abs();
            assert!(off < 0.5, "step {step}: aimed {off} degrees off");
        }
        w.step(&BTreeMap::from([(AI, command), (FOE, walk)]));
    }
}

#[test]
fn backs_off_when_exhausted() {
    for seed in 0..100 {
        let mut w = world(1.0, 2.0, seed);
        let mut driver = Driver::new(&w, seed);
        w.fighters[0].stamina = 10.0;
        let mut backed = 0;
        for _ in 0..30 {
            play(&mut w, &mut driver, 1, |_| Command::default());
            backed += u32::from(driver.minds[0].intent == Intent::BackOff);
        }
        // A wrong choice now and then is allowed; at full skill, 5 in 100.
        assert!(
            backed >= 18,
            "seed {seed}: backed off on {backed} of 30 steps"
        );
    }
}

#[test]
fn possessed_fighter_obeys_only_the_player() {
    let mut w = world(1.0, 3.0, 1);
    let mut driver = Driver::new(&w, 1);
    driver.possessed = Some(AI);
    for _ in 0..600 {
        driver.step(&mut w, Command::default());
        assert_eq!(w.fighters[0].pos, Vec2::ZERO);
        // Its foe may knock it about, but it starts nothing of its own.
        assert!(matches!(
            w.fighters[0].stance,
            Stance::Ready | Stance::Staggered { .. }
        ));
        // The other one is its AI's, and the player has no health to lose to it here.
        w.fighters[0].health = 100.0;
    }
    assert_ne!(w.fighters[1].pos, vec2(3.0, 0.0), "the AI never moved");
}

#[test]
fn full_ai_duel_is_repeatable() {
    let duel = scenario::by_name("duel").unwrap();
    for seed in 0..20 {
        let run = || {
            let mut w = World::new(&duel, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            while !w.is_over() && w.tick < fight::MAX_STEPS {
                driver.step(&mut w, Command::default());
            }
            (w.state_hash(), w.tick)
        };
        assert_eq!(run(), run(), "seed {seed}");
    }
}

#[test]
fn duel_always_ends() {
    let duel = scenario::by_name("duel").unwrap();
    for seed in 0..100 {
        let result = fight::run(&duel, &Tuning::default(), seed, 120 * 60);
        assert!(
            result.standing.contains(&0),
            "seed {seed}: both still up after {} steps",
            result.steps
        );
    }
}

/// The degrees of the circle round `centre` that `points` are spread over.
fn span(centre: Vec2, points: &[Vec2]) -> f32 {
    let mut bearings: Vec<f32> = points
        .iter()
        .map(|&p| (p - centre).to_angle().to_degrees())
        .collect();
    bearings.sort_by(f32::total_cmp);
    let wrap = bearings.first().map_or(0.0, |first| first + 360.0);
    let mut gap: f32 = 0.0;
    let mut previous = None;
    for bearing in bearings.into_iter().chain([wrap]) {
        if let Some(previous) = previous {
            gap = gap.max(bearing - previous);
        }
        previous = Some(bearing);
    }
    360.0 - gap
}

#[test]
fn three_equals_surround() {
    let scenario = scenario::by_name("still-v-three").unwrap();
    let surrounded = (0..100)
        .filter(|&seed| {
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            (0..300).any(|_| {
                // Kept up, so that there is someone to surround for all five seconds.
                w.fighters[0].health = 100.0;
                w.fighters[0].guard = 100.0;
                driver.step(&mut w, Command::default());
                let target = w.fighters[0].pos;
                let near: Vec<Vec2> = w.fighters[1..]
                    .iter()
                    .filter(|f| f.stance != Stance::Down && f.pos.distance(target) < 3.0)
                    .map(|f| f.pos)
                    .collect();
                w.fighters[0].stance != Stance::Down
                    && near.len() == 3
                    && span(target, &near) > 180.0
            })
        })
        .count();
    println!("surrounded in {surrounded} of 100 fights");
    assert!(surrounded >= 90, "surrounded in {surrounded} of 100 fights");
}

/// A fighter of each level, `distance` apart. The first stands its ground.
fn match_up(standing: u8, moving: u8, distance: f32, seed: u64) -> World {
    let spawn = |side, level, x, stands| Spawn {
        side,
        level,
        ai_skill: scenario::ORDINARY_SKILL,
        pos: vec2(x, 0.0),
        stands,
    };
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: vec![
            spawn(Side::Blue, standing, 0.0, true),
            spawn(Side::Red, moving, distance, false),
        ],
        player: None,
    };
    World::new(&scenario, Tuning::default(), seed)
}

#[test]
fn recruits_hang_back_from_a_fresh_champion() {
    let tuning = Tuning::default();
    let heavy_reaches = tuning.heavy.reach + tuning.body_radius;
    // Level 5 is worth just four recruits, and level 9 sixteen.
    for level in [5, 9] {
        for seed in 0..100 {
            let mut w = match_up(level, 1, 6.0, seed);
            let mut driver = Driver::new(&w, seed);
            for step in 0..600 {
                driver.step(&mut w, Command::default());
                assert_eq!(
                    driver.minds[1].intent,
                    Intent::HangBack,
                    "level {level}, seed {seed}, step {step}"
                );
                let apart = w.fighters[0].pos.distance(w.fighters[1].pos);
                assert!(
                    apart > heavy_reaches,
                    "level {level}, seed {seed}, step {step}: {apart} m away"
                );
            }
            // Near enough to pounce, not fled.
            let apart = w.fighters[0].pos.distance(w.fighters[1].pos);
            assert!(apart < 4.0, "level {level}, seed {seed}: {apart} m away");
        }
    }
}

#[test]
fn equals_do_not_hang_back() {
    // Level 4 is worth less than three recruits, so a recruit still has a go.
    for (theirs, own) in [(1, 1), (9, 9), (4, 1)] {
        for seed in 0..100 {
            let mut w = match_up(theirs, own, 6.0, seed);
            let mut driver = Driver::new(&w, seed);
            for step in 0..300 {
                driver.step(&mut w, Command::default());
                assert_ne!(
                    driver.minds[1].intent,
                    Intent::HangBack,
                    "level {own} against {theirs}, seed {seed}, step {step}"
                );
            }
        }
    }
}

/// What gives a recruit its chance at a champion.
#[derive(Clone, Copy, Debug)]
enum Opening {
    Broken,
    Recovering,
    Tired,
    BackTurned,
    ThreeAllies,
}

#[test]
fn recruits_commit_on_an_opening() {
    use Opening::{BackTurned, Broken, Recovering, ThreeAllies, Tired};
    for opening in [Broken, Recovering, Tired, BackTurned, ThreeAllies] {
        for seed in 0..20 {
            // Trained, so that it never lets an opening go by.
            let spawn = |side, level, pos, stands| Spawn {
                side,
                level,
                ai_skill: 0.5,
                pos,
                stands,
            };
            let mut spawns = vec![
                spawn(Side::Blue, 9, Vec2::ZERO, true),
                spawn(Side::Red, 1, vec2(2.6, 0.0), false),
            ];
            if matches!(opening, ThreeAllies) {
                // Within three metres of the champion, on the far side of it.
                for y in [-1.0, 0.0, 1.0] {
                    spawns.push(spawn(Side::Red, 1, vec2(-2.6, y), true));
                }
            }
            let scenario = Scenario {
                name: "test".to_owned(),
                spawns,
                player: None,
            };
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            // The champion is held as the opening has it, for long enough to be seen.
            let committed = (0..90).any(|_| {
                let toward = w.fighters[1].pos - w.fighters[0].pos;
                let champion = &mut w.fighters[0];
                // It would turn to whoever is nearest, showing this one its back.
                champion.facing = toward.normalize_or_zero();
                match opening {
                    Broken => champion.stance = Stance::Broken { left: 60 },
                    Recovering => champion.stance = Stance::Recovery { left: 60 },
                    Tired => champion.stamina = 10.0,
                    BackTurned => champion.facing = -champion.facing,
                    ThreeAllies => {}
                }
                driver.step(&mut w, Command::default());
                matches!(driver.minds[1].intent, Intent::Strike | Intent::Punish)
            });
            assert!(committed, "{opening:?}, seed {seed}: never went for it");
        }
    }
}

/// Two in front of the AI land a quick on its guard by turns, every 14 steps, which is
/// sooner than it can react to any one of them.
#[test]
fn counters_from_a_block_against_two() {
    let answered = (0..100)
        .filter(|&seed| {
            let spawn = |side, pos, stands| Spawn {
                side,
                level: 1,
                ai_skill: 1.0,
                pos,
                stands,
            };
            let beside = [vec2(1.3, 0.6), vec2(1.3, -0.6)];
            let scenario = Scenario {
                name: "test".to_owned(),
                spawns: vec![
                    spawn(Side::Blue, Vec2::ZERO, false),
                    spawn(Side::Red, beside[0], true),
                    spawn(Side::Red, beside[1], true),
                ],
                player: None,
            };
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            let mut blocked = None;
            (0u32..360).any(|step| {
                refresh(&mut w);
                w.fighters[0].pos = Vec2::ZERO;
                for (i, pos) in [(1, beside[0]), (2, beside[1])] {
                    w.fighters[i].pos = pos;
                }
                if step % 14 == 0 {
                    let foe = &mut w.fighters[1 + (step / 14 % 2) as usize];
                    foe.stance = Stance::Active {
                        kind: AttackKind::Quick,
                        left: 3,
                    };
                    foe.struck.clear();
                }
                let events = driver.step(&mut w, Command::default());
                if events
                    .iter()
                    .any(|e| matches!(e, Event::Blocked { who: AI, .. }))
                {
                    blocked.get_or_insert(step);
                }
                blocked.is_some_and(|first| step <= first + 300)
                    && events
                        .iter()
                        .any(|e| matches!(e, Event::WindUpStarted { who: AI, .. }))
            })
        })
        .count();
    println!("answered in {answered} of 100 fights");
    assert!(answered >= 95, "answered in {answered} of 100 fights");
}
