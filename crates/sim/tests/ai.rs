//! The opponent: what it may know, and what it does with it.

use glam::{Vec2, vec2};
use sim::ai::{self, Intent, Mind};
use sim::combat::Event;
use sim::command::{Command, orders};
use sim::driver::Driver;
use sim::fight;
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use sim::scenario::{self, Scenario, Spawn};
use sim::soldier::Identity;
use sim::stats::Abilities;
use sim::troops::Order;
use sim::tuning::Tuning;
use sim::world::World;

/// What makes a fighter a champion here, worth 16.10 recruits: a level alone no
/// longer does.
const CHAMPION: Abilities = Abilities {
    str_: 99,
    con: 99,
    cha: 20,
    ..Abilities::START
};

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
        troop: Default::default(),
        order: Some(Order::Advance),
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    };
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: vec![
            spawn(Side::Blue, skill, 0.0),
            spawn(Side::Red, 0.5, distance),
        ],
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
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
        driver.step(w, command, &mut events);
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
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 2]);
            let theirs = step.checked_sub(start).map_or_else(Command::default, foe);
            w.step(&orders([(AI, command), (FOE, theirs)]), &mut Vec::new());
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
    // Measured 1.13 at warrior pace 4 (0.62 at pace 3: the same
    // clumsy approach steps, taken faster); 10.7 when a dropped
    // guard walked on into the foe.
    assert!(furthest <= 1.5, "pushed a still foe {furthest} m");

    // A foe it never sees attack gives it no opening to miss, so this one does.
    let furthest = (0..100)
        .map(|seed| pushed(seed, spaced_heavies))
        .fold(0.0, f32::max);
    println!("pushed a foe who throws heavies {furthest} m at most");
    // Measured 1.95 at warrior pace 4 (1.05 at pace 3); 3.17 when
    // a missed opening walked in.
    assert!(
        furthest <= 2.5,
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
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 2]);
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
            let mut events = Vec::new();
            w.step(&orders([(AI, command), (FOE, theirs)]), &mut events);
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
            driver.step(&mut w, Command::default(), &mut Vec::new());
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
        let command = ai::decide(&w, AI, &mut mind, &mut [0; 2]);
        // Once what it sees is of an enemy already walking.
        if step >= 30 {
            let there = w.fighters[1].pos - w.fighters[0].pos;
            let off = command.face.angle_to(there).to_degrees().abs();
            assert!(off < 0.5, "step {step}: aimed {off} degrees off");
        }
        w.step(&orders([(AI, command), (FOE, walk)]), &mut Vec::new());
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
        driver.step(&mut w, Command::default(), &mut Vec::new());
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
                driver.step(&mut w, Command::default(), &mut Vec::new());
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
        let result = fight::run(&duel, &Tuning::default(), seed, 120 * 60, None);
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
                driver.step(&mut w, Command::default(), &mut Vec::new());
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
        troop: Default::default(),
        order: Some(Order::Advance),
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: (level >= 5).then_some(CHAMPION),
        modifiers: Vec::new(),
        identity: Identity::default(),
    };
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: vec![
            spawn(Side::Blue, standing, 0.0, true),
            spawn(Side::Red, moving, distance, false),
        ],
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), seed)
}

/// A target is feared from 4 times a recruit's worth: STR 99 alone is worth
/// 4.01 and STR 98 alone 3.97.
#[test]
fn recruits_fear_from_four_times_their_worth() {
    for (str_, feared) in [(99, true), (98, false)] {
        for seed in 0..100 {
            let mut w = match_up(1, 1, 6.0, seed);
            let scores = Abilities {
                str_,
                ..Abilities::START
            };
            w.fighters[0].abilities = scores;
            w.fighters[0].stats = sim::stats::derive(
                w.fighters[0].troop,
                scenario::ORDINARY_SKILL,
                &[],
                scores,
                &[],
                &w.tuning,
            );
            let mut driver = Driver::new(&w, seed);
            let mut hung_back = false;
            for _ in 0..600 {
                driver.step(&mut w, Command::default(), &mut Vec::new());
                // A decided or routed fight says HangBack for other reasons.
                if w.is_over() || w.fighters[1].routed {
                    break;
                }
                hung_back |= driver.minds[1].intent == Intent::HangBack;
            }
            assert_eq!(hung_back, feared, "STR {str_}, seed {seed}");
        }
    }
}

#[test]
fn recruits_hang_back_from_a_fresh_champion() {
    let tuning = Tuning::default();
    let heavy_reaches = tuning.heavy.reach + tuning.body_radius;
    // Both have the champion's scores: worth 16.10 recruits at either level.
    for level in [5, 9] {
        for seed in 0..100 {
            let mut w = match_up(level, 1, 6.0, seed);
            let mut driver = Driver::new(&w, seed);
            for step in 0..600 {
                driver.step(&mut w, Command::default(), &mut Vec::new());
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
                driver.step(&mut w, Command::default(), &mut Vec::new());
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
    /// No opening: two allies near, and three a little too far off.
    TwoAllies,
    FarAllies,
    Broken,
    Recovering,
    Tired,
    BackTurned,
    ThreeAllies,
}

#[test]
fn recruits_commit_on_an_opening() {
    use Opening::{BackTurned, Broken, FarAllies, Recovering, ThreeAllies, Tired, TwoAllies};
    for opening in [
        TwoAllies,
        FarAllies,
        Broken,
        Recovering,
        Tired,
        BackTurned,
        ThreeAllies,
    ] {
        for seed in 0..20 {
            // Trained, so that it never lets an opening go by.
            let spawn = |side, level, pos, stands| Spawn {
                side,
                level,
                ai_skill: 0.5,
                pos,
                stands,
                troop: Default::default(),
                order: Some(Order::Advance),
                fire_anyway: false,
                arrows: None,
                skills: Vec::new(),
                abilities: (level == 9).then_some(CHAMPION),
                modifiers: Vec::new(),
                identity: Identity::default(),
            };
            let mut spawns = vec![
                spawn(Side::Blue, 9, Vec2::ZERO, true),
                spawn(Side::Red, 1, vec2(2.6, 0.0), false),
            ];
            // On the far side of the champion: within three metres of it, or a metre out.
            let allies: &[Vec2] = match opening {
                ThreeAllies => &[vec2(-2.6, -1.0), vec2(-2.6, 0.0), vec2(-2.6, 1.0)],
                TwoAllies => &[vec2(-2.6, -1.0), vec2(-2.6, 1.0)],
                FarAllies => &[vec2(-4.0, -1.0), vec2(-4.0, 0.0), vec2(-4.0, 1.0)],
                Broken | Recovering | Tired | BackTurned => &[],
            };
            for &pos in allies {
                spawns.push(spawn(Side::Red, 1, pos, true));
            }
            let scenario = Scenario {
                name: "test".to_owned(),
                spawns,
                player: None,
                stalemate_draw: true,
                line_fight: false,
                objective: Default::default(),
                battlefield: None,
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
                    TwoAllies | FarAllies | ThreeAllies => {}
                }
                driver.step(&mut w, Command::default(), &mut Vec::new());
                matches!(driver.minds[1].intent, Intent::Strike | Intent::Punish)
            });
            let due = !matches!(opening, TwoAllies | FarAllies);
            assert_eq!(committed, due, "{opening:?}, seed {seed}: went for it");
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
                troop: Default::default(),
                order: Some(Order::Advance),
                fire_anyway: false,
                arrows: None,
                skills: Vec::new(),
                abilities: None,
                modifiers: Vec::new(),
                identity: Identity::default(),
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
                stalemate_draw: true,
                line_fight: false,
                objective: Default::default(),
                battlefield: None,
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
                let mut events = Vec::new();
                driver.step(&mut w, Command::default(), &mut events);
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

#[test]
fn ai_does_not_shove_alone() {
    let duel = scenario::by_name("duel").unwrap();
    for seed in 1..=100 {
        let mut w = World::new(&duel, Tuning::default(), seed);
        let mut driver = Driver::new(&w, seed);
        while !w.is_over() && w.tick < fight::MAX_STEPS {
            let mut events = Vec::new();
            driver.step(&mut w, Command::default(), &mut events);
            assert!(
                !events.iter().any(|e| matches!(e, Event::Pinned { .. })),
                "seed {seed}, step {}",
                w.tick
            );
        }
    }
}

#[test]
fn shoves_for_an_ally_behind_the_enemy() {
    let spawn = |side, x| Spawn {
        side,
        level: 1,
        ai_skill: 1.0,
        pos: vec2(x, 0.0),
        stands: false,
        troop: Default::default(),
        order: Some(Order::Advance),
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    };
    // The AI in front of the enemy, and its ally at the enemy's back.
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: vec![
            spawn(Side::Blue, 0.0),
            spawn(Side::Red, 1.2),
            spawn(Side::Blue, 2.4),
        ],
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    let mut shoved = 0;
    for seed in 0..100 {
        let mut w = World::new(&scenario, Tuning::default(), seed);
        let mut mind = Mind::new(seed, AI);
        shoved += u32::from((0..12).any(|_| {
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 3]);
            w.step(&Vec::new(), &mut Vec::new());
            command.shove_pressed
        }));
    }
    // Some seeds make a wrong choice instead.
    assert!(shoved >= 80, "{shoved} of 100");
}

#[test]
fn hang_back_ends_when_the_champion_is_pinned() {
    for seed in 0..100 {
        let mut w = match_up(9, 1, 2.3, seed);
        w.fighters[0].pinned_left = 200;
        let mut mind = Mind::new(seed, FOE);
        // Long enough for the recruit to see the pin.
        for _ in 0..30 {
            w.step(&Vec::new(), &mut Vec::new());
        }
        ai::decide(&w, FOE, &mut mind, &mut [0; 2]);
        assert_ne!(mind.intent, Intent::HangBack, "seed {seed}");
    }
}

/// Holds every fighter where `at` puts it, fresh, so only what they mean to do changes.
fn hold(w: &mut World, at: &[Vec2]) {
    for (f, &pos) in w.fighters.iter_mut().zip(at) {
        f.pos = pos;
        f.health = 100.0;
        f.guard = 100.0;
        f.stamina = 100.0;
    }
}

/// Fighters of one level and full skill at `at`. The first is Blue, the others Red.
fn standing_at(level: u8, at: &[Vec2], stands: bool, seed: u64) -> World {
    let spawns = at
        .iter()
        .enumerate()
        .map(|(i, &pos)| Spawn {
            side: if i == 0 { Side::Blue } else { Side::Red },
            level,
            ai_skill: 1.0,
            pos,
            stands: stands && i > 0,
            troop: Default::default(),
            order: Some(Order::Advance),
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
            identity: Identity::default(),
        })
        .collect();
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), seed)
}

/// Over 100 seeds, the share of the time the first fighter means to strike, with the
/// others held around it doing nothing.
fn share_striking(at: &[Vec2]) -> f32 {
    let mut striking = 0u16;
    for seed in 0..100 {
        let mut w = standing_at(1, at, false, seed);
        let mut mind = Mind::new(seed, AI);
        for step in 0..120 {
            hold(&mut w, at);
            for f in &mut w.fighters {
                f.stance = Stance::Ready;
            }
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 3]);
            w.step(&orders([(AI, command)]), &mut Vec::new());
            striking += u16::from(step >= 60 && mind.intent == Intent::Strike);
        }
    }
    f32::from(striking) / 6000.0
}

#[test]
fn does_not_wait_behind_its_guard_when_flanked() {
    let flanked = share_striking(&[Vec2::ZERO, vec2(1.3, 0.0), vec2(-1.5, 0.0)]);
    let before_it = share_striking(&[Vec2::ZERO, vec2(1.3, 0.0), vec2(1.5, 0.9)]);
    println!("struck {flanked} flanked, {before_it} with both in front");
    assert!(flanked >= 0.8, "struck only {flanked} of the time, flanked");
    assert!(
        before_it <= 0.3,
        "struck {before_it} of the time with both in front"
    );
}

/// Two foes stand on opposite sides of a lone fighter who is out of breath, so it backs
/// off the nearer one. Straight back would be into the other.
#[test]
fn gets_two_foes_onto_one_side() {
    let start = [Vec2::ZERO, vec2(3.0, 0.0), vec2(-3.0, 0.3)];
    let mut one_side = 0u16;
    for seed in 0..100 {
        let mut w = standing_at(1, &start, true, seed);
        let mut driver = Driver::new(&w, seed);
        for step in 0..600 {
            let own = w.fighters[0].pos;
            hold(&mut w, &[own, start[1], start[2]]);
            w.fighters[0].stamina = 10.0;
            driver.step(&mut w, Command::default(), &mut Vec::new());
            let own = w.fighters[0].pos;
            one_side += u16::from(step >= 300 && span(own, &[start[1], start[2]]) < 90.0);
        }
    }
    let share = f32::from(one_side) / 30_000.0;
    println!("had both on one side {share} of the time");
    // Measured 1; 0 with no thought for the second foe.
    assert!(
        share >= 0.8,
        "had both on one side only {share} of the time"
    );
}

/// An equal facing +x, held there, with one attacker in front and one ally off to the
/// side: the attacker makes for its back, not only for the side away from the ally.
#[test]
fn makes_for_the_targets_back() {
    let target = Vec2::ZERO;
    let ally = vec2(0.0, -2.0);
    let mut total = 0.0;
    for seed in 0..100 {
        let mut w = standing_at(1, &[target, vec2(2.0, 0.2), ally], false, seed);
        w.fighters[2].stands = true;
        let mut driver = Driver::new(&w, seed);
        driver.possessed = Some(AI);
        for step in 0..600 {
            let attacker = w.fighters[1].pos;
            hold(&mut w, &[target, attacker, ally]);
            w.fighters[0].facing = Vec2::X;
            driver.step(&mut w, Command::default(), &mut Vec::new());
            if step >= 300 {
                total += w.fighters[1].pos.angle_to(Vec2::X).abs().to_degrees();
            }
        }
    }
    let angle = total / 30_000.0;
    println!("stood {angle} degrees round from the target's facing");
    // Measured 112; 76 with no wish for the back.
    assert!(angle >= 105.0, "stood only {angle} degrees round");
}

/// Recruits the AI has going at a champion: past their reach-keeping, or mid-swing.
fn going(w: &World, driver: &Driver) -> Vec<usize> {
    (1..w.fighters.len())
        .filter(|&i| {
            let (f, mind) = (&w.fighters[i], &driver.minds[i]);
            f.stance != Stance::Down
                && driver.possessed != Some(f.id)
                && (matches!(
                    f.stance,
                    Stance::WindUp { .. } | Stance::Active { .. } | Stance::Recovery { .. }
                ) || !matches!(
                    mind.intent,
                    Intent::HangBack | Intent::BackOff | Intent::Dodge
                ))
        })
        .collect()
}

/// The most of eight recruits that go at once at a champion who does nothing, over 100
/// fights, with `set` applied to the champion before each step.
fn most_going_at_a_champion(set: fn(&mut Fighter)) -> usize {
    let mut most_of_all = 0;
    for seed in 0..100 {
        let mut scenario = scenario::champion_against("test", 8);
        scenario.spawns[0].stands = true;
        let mut w = World::new(&scenario, Tuning::default(), seed);
        let mut driver = Driver::new(&w, seed);
        for step in 0..900 {
            w.fighters[0].health = 100.0;
            w.fighters[0].guard = 100.0;
            set(&mut w.fighters[0]);
            driver.step(&mut w, Command::default(), &mut Vec::new());
            let count = going(&w, &driver).len();
            assert!(count <= 2, "seed {seed}, step {step}: {count} went at it");
            most_of_all = most_of_all.max(count);
        }
    }
    most_of_all
}

#[test]
fn never_more_than_two_go_at_a_champion() {
    let most = most_going_at_a_champion(|_| {});
    assert_eq!(most, 2, "so few went at it that the limit was not tried");
}

/// A pin is an opening, and opens no more places.
#[test]
fn a_pinned_champion_still_has_only_two_places() {
    let most = most_going_at_a_champion(|champion| champion.pinned_left = 200);
    assert_eq!(most, 2, "so few went at it that the limit was not tried");
}

/// Each way a goer stops using its place.
#[derive(Clone, Copy, Debug)]
enum Leaves {
    Falls,
    Possessed,
    Tires,
}

#[test]
fn a_place_given_up_is_taken_by_another() {
    for leaves in [Leaves::Falls, Leaves::Possessed, Leaves::Tires] {
        for seed in 0..100 {
            let mut scenario = scenario::champion_against("test", 8);
            scenario.spawns[0].stands = true;
            let mut w = World::new(&scenario, Tuning::default(), seed);
            let mut driver = Driver::new(&w, seed);
            let step = |w: &mut World, driver: &mut Driver| {
                w.fighters[0].health = 100.0;
                w.fighters[0].guard = 100.0;
                driver.step(w, Command::default(), &mut Vec::new());
            };
            let settled = (0..900).any(|_| {
                step(&mut w, &mut driver);
                going(&w, &driver).len() == 2
            });
            assert!(settled, "{leaves:?}, seed {seed}: two never went at it");
            let gone = going(&w, &driver)[0];
            match leaves {
                Leaves::Falls => w.fighters[gone].stance = Stance::Down,
                Leaves::Possessed => driver.possessed = Some(w.fighters[gone].id),
                Leaves::Tires => {}
            }
            // Within a second, and a second more for a swing under way to end.
            let replaced = (0..120).any(|_| {
                if matches!(leaves, Leaves::Tires) {
                    w.fighters[gone].stamina = 10.0;
                }
                step(&mut w, &mut driver);
                let others = going(&w, &driver);
                others.len() == 2 && !others.contains(&gone)
            });
            assert!(replaced, "{leaves:?}, seed {seed}: its place stayed taken");
        }
    }
}

/// A level 9 champion, 4 m from `count` recruits who only turn and guard.
fn champion_before(count: u16, seed: u64) -> World {
    let mut scenario = scenario::champion_against("test", count);
    for (i, spawn) in (0..count).zip(&mut scenario.spawns[1..]) {
        spawn.pos = vec2(0.0, 1.2 * (f32::from(i) - f32::from(count - 1) / 2.0));
        spawn.stands = true;
    }
    World::new(&scenario, Tuning::default(), seed)
}

#[test]
fn reaches_and_strikes_a_group_standing_ahead() {
    for count in [3, 4, 6] {
        for seed in 0..40 {
            let mut w = champion_before(count, seed);
            let mut driver = Driver::new(&w, seed);
            let mut events = Vec::new();
            let struck = (0..1800).any(|_| {
                events.clear();
                driver.step(&mut w, Command::default(), &mut events);
                events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Hurt { by: AI, .. } | Event::Blocked { by: AI, .. }
                    )
                })
            });
            assert!(struck, "{count} ahead, seed {seed}: never struck one");
        }
    }
}

/// With foes crowded ahead, keeping apart from them all is a strong pull backwards.
#[test]
fn never_steps_back_from_the_one_it_means_to_attack() {
    let at = [Vec2::ZERO, vec2(1.2, 0.0), vec2(1.5, 0.9), vec2(1.5, -0.9)];
    let mut checked = 0;
    let mut punishing = 0;
    for (seed, recovering) in (0..100).flat_map(|seed| [(seed, false), (seed, true)]) {
        let mut w = standing_at(1, &at, true, seed);
        let mut mind = Mind::new(seed, AI);
        for step in 0..120 {
            hold(&mut w, &at);
            // The near foe is left open, which is what there is to punish.
            if recovering {
                w.fighters[1].stance = Stance::Recovery { left: 200 };
            }
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 4]);
            if matches!(
                mind.intent,
                Intent::Approach | Intent::Strike | Intent::Punish | Intent::Feint | Intent::Block
            ) {
                checked += 1;
                punishing += u32::from(mind.intent == Intent::Punish);
                let back = -command.mv.dot(command.face.normalize());
                assert!(back < 1e-3, "seed {seed}, step {step}: stepped back {back}");
            }
            w.step(&orders([(AI, command)]), &mut Vec::new());
        }
    }
    assert!(checked > 12000, "meant to attack on only {checked} steps");
    assert!(
        punishing > 3000,
        "meant to punish on only {punishing} steps"
    );
}

/// The foes behind a fighter do not turn its dodge back into the blow it dodges.
#[test]
fn dodges_away_from_a_heavy_with_foes_behind() {
    let at = [
        Vec2::ZERO,
        vec2(1.5, 0.0),
        vec2(-3.5, 0.0),
        vec2(-3.5, 0.8),
        vec2(-3.5, -0.8),
    ];
    let mut dodges = 0;
    for seed in 0..100 {
        let mut w = standing_at(1, &at, true, seed);
        let mut mind = Mind::new(seed, AI);
        for step in 0..120 {
            hold(&mut w, &at);
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 5]);
            if command.dodge_pressed {
                dodges += 1;
                let toward = command.face.normalize();
                assert!(
                    command.mv.dot(toward) < 0.0,
                    "seed {seed}, step {step}: dodged along {}",
                    command.mv
                );
            }
            let theirs = Command {
                face: at[0] - at[1],
                attack_pressed: step == 30,
                attack_held: step >= 30,
                ..Command::default()
            };
            w.step(&orders([(AI, command), (FOE, theirs)]), &mut Vec::new());
        }
    }
    assert!(dodges >= 10, "dodged only {dodges} times");
}

/// A feared champion that is tired, and not guarding, is struck.
#[test]
fn strikes_a_tired_champion_that_is_not_guarding() {
    let mut striking = 0u16;
    for seed in 0..100 {
        let spawn = |side, level, x| Spawn {
            side,
            level,
            ai_skill: 0.5,
            pos: vec2(x, 0.0),
            stands: false,
            troop: Default::default(),
            order: Some(Order::Advance),
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: (level == 9).then_some(CHAMPION),
            modifiers: Vec::new(),
            identity: Identity::default(),
        };
        let scenario = Scenario {
            name: "test".to_owned(),
            spawns: vec![spawn(Side::Blue, 9, 0.0), spawn(Side::Red, 1, 2.6)],
            player: None,
            stalemate_draw: true,
            line_fight: false,
            objective: Default::default(),
            battlefield: None,
        };
        let mut w = World::new(&scenario, Tuning::default(), seed);
        let mut driver = Driver::new(&w, seed);
        driver.possessed = Some(AI);
        for step in 0..120 {
            let champion = &mut w.fighters[0];
            champion.stamina = 10.0;
            champion.health = 100.0;
            champion.facing = Vec2::X;
            w.fighters[1].pos = vec2(2.6, 0.0);
            w.fighters[1].stamina = 100.0;
            driver.step(&mut w, Command::default(), &mut Vec::new());
            striking += u16::from(step >= 60 && driver.minds[1].intent == Intent::Strike);
        }
    }
    let share = f32::from(striking) / 6000.0;
    println!("meant to strike {share} of the time");
    assert!(share >= 0.6, "meant to strike only {share} of the time");
}

/// An ally seen on the very spot the enemy is on gives no side to step to.
#[test]
fn fighters_on_one_spot_still_walk() {
    let at = [Vec2::ZERO, vec2(4.0, 0.0), Vec2::ZERO];
    let mut w = standing_at(1, &at, false, 1);
    // The attacker is the second; the third, on its side, stands on the target.
    let command = ai::decide(&w, FOE, &mut Mind::new(1, FOE), &mut [0; 3]);
    assert!(command.mv.is_finite(), "{:?}", command.mv);
    w.step(&orders([(FOE, command)]), &mut Vec::new());
    assert_ne!(w.fighters[1].pos, at[1], "it did not walk");
}

/// The AI first, at `at[0]`; the enemy it would shove second, facing -x throughout, at
/// `at[1]`; an ally of the AI third, at `at[2]`. The other two do nothing.
fn shove_scene(levels: [u8; 3], at: [Vec2; 3], seed: u64) -> World {
    let spawns = [Side::Blue, Side::Red, Side::Blue]
        .into_iter()
        .zip(levels)
        .zip(at)
        .map(|((side, level), pos)| Spawn {
            side,
            level,
            ai_skill: 1.0,
            pos,
            stands: false,
            troop: Default::default(),
            order: Some(Order::Advance),
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: (level == 9).then_some(CHAMPION),
            modifiers: Vec::new(),
            identity: Identity::default(),
        })
        .collect();
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), seed)
}

/// Whether the AI means to shove, or presses it, in half a second of `shove_scene`,
/// with `set` applied before each step.
fn means_to_shove(mut w: World, seed: u64, places: [u8; 3], set: fn(&mut World)) -> bool {
    let at: Vec<Vec2> = w.fighters.iter().map(|f| f.pos).collect();
    let mut mind = Mind::new(seed, AI);
    let held = |w: &mut World| {
        for (f, &pos) in w.fighters.iter_mut().zip(&at) {
            f.pos = pos;
        }
        w.fighters[1].facing = Vec2::NEG_X;
        set(w);
    };
    // Long enough for the AI to see it as it is held, not as it started.
    for _ in 0..30 {
        held(&mut w);
        w.step(&Vec::new(), &mut Vec::new());
    }
    (0..30).any(|_| {
        held(&mut w);
        let command = ai::decide(&w, AI, &mut mind, &mut places.clone());
        w.step(&Vec::new(), &mut Vec::new());
        command.shove_pressed || mind.intent == Intent::Shove
    })
}

#[test]
fn does_not_shove_where_no_ally_gains_by_it() {
    let enemy = vec2(1.2, 0.0);
    let behind = vec2(2.4, 0.0);
    let front = Vec2::ZERO;
    for (what, at) in [
        (
            "the ally is in front, beside it",
            [front, enemy, vec2(0.2, 0.7)],
        ),
        (
            "the ally behind is out of reach",
            [front, enemy, vec2(5.0, 0.0)],
        ),
        ("it is at the back itself", [behind, enemy, vec2(1.2, 1.1)]),
        ("the enemy is far off", [vec2(-3.0, 0.0), enemy, behind]),
    ] {
        for seed in 0..100 {
            let w = shove_scene([1, 1, 1], at, seed);
            assert!(
                !means_to_shove(w, seed, [0; 3], |_| {}),
                "{what}, seed {seed}"
            );
        }
    }
}

#[test]
fn does_not_shove_one_that_cannot_be_pinned() {
    let at = [Vec2::ZERO, vec2(1.2, 0.0), vec2(2.4, 0.0)];
    for seed in 0..100 {
        let w = shove_scene([1, 1, 1], at, seed);
        let resting = |w: &mut World| w.fighters[1].pin_immune_left = 90;
        assert!(!means_to_shove(w, seed, [0; 3], resting), "seed {seed}");
    }
}

/// A shover going at a feared target holds one of its places like anyone else.
#[test]
fn does_not_shove_a_champion_whose_places_are_taken() {
    let at = [Vec2::ZERO, vec2(1.2, 0.0), vec2(2.4, 0.0)];
    let tired = |w: &mut World| w.fighters[1].stamina = 10.0;
    let (mut free, mut taken) = (0u16, 0u16);
    for seed in 0..100 {
        let scene = || shove_scene([1, 9, 1], at, seed);
        free += u16::from(means_to_shove(scene(), seed, [0; 3], tired));
        taken += u16::from(means_to_shove(scene(), seed, [0, 2, 0], tired));
    }
    // Some seeds make a wrong choice instead.
    assert!(free >= 80, "shoved in only {free} of 100 with a place free");
    assert_eq!(taken, 0, "shoved in {taken} of 100 with both places taken");
}

/// A second enemy beyond the one to be shoved asks for a step back, which a fighter
/// meaning to attack does not give.
#[test]
fn a_shover_does_not_give_ground_to_keep_two_enemies_on_one_side() {
    let at = [Vec2::ZERO, vec2(1.6, 0.0), vec2(2.4, 0.0), vec2(2.8, 1.2)];
    let mut walked = 0u16;
    for seed in 0..100 {
        let mut scenario = scenario::champion_against("test", 3);
        for (i, spawn) in scenario.spawns.iter_mut().enumerate() {
            spawn.level = 1;
            spawn.ai_skill = 1.0;
            spawn.pos = at[i];
            spawn.side = if i == 1 || i == 3 {
                Side::Red
            } else {
                Side::Blue
            };
        }
        let mut w = World::new(&scenario, Tuning::default(), seed);
        let mut mind = Mind::new(seed, AI);
        for _ in 0..60 {
            hold(&mut w, &at);
            w.fighters[1].facing = Vec2::NEG_X;
            let command = ai::decide(&w, AI, &mut mind, &mut [0; 4]);
            w.step(&Vec::new(), &mut Vec::new());
            if mind.intent == Intent::Shove {
                let forward = command.mv.x;
                assert!(forward >= 0.999, "seed {seed}: stepped {forward} toward");
                walked += 1;
            }
        }
    }
    assert!(walked >= 1000, "meant to shove on only {walked} steps");
}

/// Level 1 Blue and Red of `level` at each spot, Blue first. With `stands` one only
/// turns and guards.
fn crowd(spawns: &[(Side, u8, Vec2, bool)]) -> World {
    let scenario = Scenario {
        name: "test".to_owned(),
        spawns: spawns
            .iter()
            .map(|&(side, level, pos, stands)| Spawn {
                side,
                level,
                ai_skill: 1.0,
                pos,
                stands,
                troop: Default::default(),
                order: Some(Order::Advance),
                fire_anyway: false,
                arrows: None,
                skills: Vec::new(),
                abilities: (level == 9).then_some(CHAMPION),
                modifiers: Vec::new(),
                identity: Identity::default(),
            })
            .collect(),
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 1)
}

/// One step with every fighter put back on its spot after it.
fn held_step(w: &mut World, driver: &mut Driver, spots: &[Vec2]) {
    driver.step(w, Command::default(), &mut Vec::new());
    for (f, &spot) in w.fighters.iter_mut().zip(spots) {
        f.pos = spot;
    }
}

#[test]
fn keeps_its_enemy_until_another_is_clearly_closer() {
    let (first, later) = (FighterId(1), FighterId(2));
    let mut spots = [Vec2::ZERO, vec2(4.0, 0.0), vec2(0.0, 9.0)];
    let mut w = crowd(&[
        (Side::Blue, 1, spots[0], false),
        (Side::Red, 1, spots[1], true),
        (Side::Red, 1, spots[2], true),
    ]);
    let mut driver = Driver::new(&w, 1);
    for _ in 0..40 {
        held_step(&mut w, &mut driver, &spots);
    }
    assert_eq!(driver.minds[0].target, Some(first));

    // A little closer than the one it has, and long enough to be seen.
    spots[2] = vec2(0.0, 3.7);
    w.fighters[2].pos = spots[2];
    for _ in 0..40 {
        held_step(&mut w, &mut driver, &spots);
    }
    assert_eq!(driver.minds[0].target, Some(first), "a little closer");

    spots[2] = vec2(0.0, 1.0);
    w.fighters[2].pos = spots[2];
    for _ in 0..40 {
        held_step(&mut w, &mut driver, &spots);
    }
    assert_eq!(driver.minds[0].target, Some(later), "clearly closer");
}

/// Three recruits round a champion with its back to them, and a free enemy farther
/// off. The champion is the fourth fighter.
fn champion_and_a_free_enemy(stickiness: f32) -> (World, Driver, [Vec2; 5]) {
    let spots = [
        vec2(-1.4, 0.0),
        vec2(0.0, -1.4),
        vec2(0.0, 2.2),
        Vec2::ZERO,
        vec2(0.0, 7.0),
    ];
    let mut w = crowd(&[
        (Side::Blue, 1, spots[0], false),
        (Side::Blue, 1, spots[1], false),
        (Side::Blue, 1, spots[2], false),
        (Side::Red, 9, spots[3], true),
        (Side::Red, 1, spots[4], true),
    ]);
    w.tuning.target_stickiness = stickiness;
    let driver = Driver::new(&w, 1);
    (w, driver, spots)
}

/// Its back to all three, which is the opening that lets them at it.
fn open_back_step(w: &mut World, driver: &mut Driver, spots: &[Vec2]) {
    w.fighters[3].facing = vec2(1.0, -1.0).normalize();
    held_step(w, driver, spots);
}

#[test]
fn leaves_a_champion_with_no_place_for_a_free_enemy() {
    let (champion, free) = (FighterId(3), FighterId(4));
    let (mut w, mut driver, spots) = champion_and_a_free_enemy(1.0);
    // The two going for the champion, from the first step one of the three is not.
    let mut split: Option<[bool; 3]> = None;
    for step in 0..120 {
        open_back_step(&mut w, &mut driver, &spots);
        let target = |i: usize| driver.minds[i].target;
        let at_champion = [0, 1, 2].map(|i| target(i) == Some(champion));
        let going_for_free = (0..3).filter(|&i| target(i) == Some(free)).count();
        match split {
            // A holder of a place does not count itself out of it.
            Some(held) => assert_eq!(at_champion, held, "step {step}: they changed places"),
            None if going_for_free == 1 && at_champion.iter().filter(|&&at| at).count() == 2 => {
                split = Some(at_champion);
            }
            None => {}
        }
    }
    assert!(
        split.is_some(),
        "the one left out never went for the free one"
    );
}

#[test]
fn with_no_stickiness_nobody_passes_over_a_full_champion_or_keeps_a_target() {
    let free = FighterId(4);
    let (mut w, mut driver, spots) = champion_and_a_free_enemy(0.0);
    for step in 0..120 {
        open_back_step(&mut w, &mut driver, &spots);
        for (i, mind) in driver.minds.iter().take(3).enumerate() {
            assert_ne!(mind.target, Some(free), "step {step}: {i} left the nearest");
        }
        let kept = w.fighters.iter().find_map(|f| f.target);
        assert_eq!(kept, None, "step {step}: a target was kept");
    }
}

#[test]
fn the_possessed_and_the_fallen_keep_no_target() {
    let (mut w, mut driver, spots) = champion_and_a_free_enemy(1.0);
    for _ in 0..40 {
        open_back_step(&mut w, &mut driver, &spots);
    }
    assert!(w.fighters[..2].iter().all(|f| f.target.is_some()));

    driver.possessed = Some(w.fighters[0].id);
    w.fighters[1].stance = Stance::Down;
    open_back_step(&mut w, &mut driver, &spots);
    assert_eq!(w.fighters[0].target, None, "possessed");
    assert_eq!(w.fighters[1].target, None, "down");
}

/// M5 breath: with the ground rules on, a tired fighter knows moving
/// gives no breath back. It stands and breathes out of reach, turns its
/// back to leave while no blow can reach it, and hangs back slowly
/// enough to recover (and is caught if it only backs away facing).
fn breath_world(distance: f32, foe_level: u8) -> World {
    let mut w = world(1.0, distance, 7);
    w.tuning.blocked_quick_stamina = 5.0;
    w.tuning.blocked_heavy_stamina = 12.0;
    w.tuning.backward_speed_share = 0.5;
    w.tuning.recovery_max_speed_share = 0.7;
    w.fighters[1].level = foe_level;
    if foe_level == 9 {
        w.fighters[1].abilities = CHAMPION;
    } else {
        w.fighters[1].abilities = sim::attributes::placed(w.fighters[1].troop, foe_level);
    }
    w.fighters[1].stats = sim::stats::derive(
        w.fighters[1].troop,
        0.5,
        &[],
        w.fighters[1].abilities,
        &[],
        &w.tuning,
    );
    w
}

#[test]
fn a_tired_fighter_stands_and_breathes_out_of_reach() {
    let mut stood = 0;
    for seed in 0..40 {
        let mut w = breath_world(3.8, 1);
        w.fighters[0].stamina = 10.0;
        let mut mind = Mind::new(seed, AI);
        let command = ai::decide(&w, AI, &mut mind, &mut [0; 2]);
        if command.mv == Vec2::ZERO && !command.guard {
            stood += 1;
        }
    }
    assert!(stood >= 30, "stood and breathed in {stood}/40");
}

#[test]
fn a_tired_fighter_turns_its_back_to_leave() {
    let mut turned = 0;
    for seed in 0..40 {
        let mut w = breath_world(3.0, 1);
        w.fighters[0].stamina = 10.0;
        // The foe is recovering: no blow can reach the tired fighter.
        // Step so the recovery is in what the AI has seen.
        w.fighters[1].stance = Stance::Recovery { left: 60 };
        for _ in 0..20 {
            w.step(&orders([]), &mut Vec::new());
            w.fighters[0].pos = Vec2::ZERO;
            w.fighters[1].pos = vec2(3.0, 0.0);
        }
        w.fighters[0].stamina = 10.0;
        let mut mind = Mind::new(seed, AI);
        let command = ai::decide(&w, AI, &mut mind, &mut [0; 2]);
        if command.face.x < 0.0 && command.mv.x < -0.5 {
            turned += 1;
        }
    }
    assert!(turned >= 30, "turned its back in {turned}/40");
}

#[test]
fn hanging_back_is_slow_enough_to_breathe() {
    let mut slow = 0;
    for seed in 0..40 {
        let mut w = breath_world(2.45, 9);
        w.fighters[0].stamina = 40.0; // breath to win back
        let mut mind = Mind::new(seed, AI);
        let command = ai::decide(&w, AI, &mut mind, &mut [0; 2]);
        if mind.intent == Intent::HangBack && command.mv.length() <= 0.55 {
            slow += 1;
        }
    }
    assert!(slow >= 30, "hung back slowly in {slow}/40");
}

// --- M6 part 5: individual execution, macro AI stripped. ---

fn company_world(spawns: Vec<Spawn>, tuning: Tuning, seed: u64) -> World {
    let scenario = Scenario {
        name: "company".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: true,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, tuning, seed)
}

fn company_spawn(side: Side, troop: sim::troops::TroopKind, level: u8, pos: Vec2) -> Spawn {
    Spawn {
        side,
        level,
        ai_skill: 0.2,
        pos,
        stands: false,
        troop,
        order: None,
        fire_anyway: false,
        arrows: None,
        skills: Vec::new(),
        abilities: None,
        modifiers: Vec::new(),
        identity: Identity::default(),
    }
}

#[test]
fn with_no_order_a_squad_holds_its_anchor_and_invents_no_purpose() {
    // Blue has no order (HoldRank from spawn); red is 20 m away. Over
    // 600 ticks blue must not advance or chase: purpose is the
    // commander's, execution is the soldier's.
    let mut w = company_world(
        vec![
            company_spawn(Side::Blue, Default::default(), 1, vec2(0.0, 0.0)),
            company_spawn(Side::Blue, Default::default(), 1, vec2(0.0, 1.2)),
            company_spawn(Side::Red, Default::default(), 1, vec2(20.0, 0.0)),
        ],
        Tuning::default(),
        7,
    );
    w.fighters[2].stands = true;
    let homes: Vec<Vec2> = w.fighters[..2].iter().map(|f| f.home).collect();
    let mut driver = Driver::new(&w, 7);
    for _ in 0..600 {
        driver.step(&mut w, Command::default(), &mut Vec::new());
    }
    for (f, home) in w.fighters[..2].iter().zip(&homes) {
        assert!(
            f.pos.distance(*home) < 0.6,
            "fighter {} left its anchor: {:?} from {:?}",
            f.id.0,
            f.pos,
            home
        );
    }
}

#[test]
fn a_verb_on_a_command_resolves_in_the_world_step() {
    // Dash-strike through the same Command a player sends: exact
    // stamina row, movement, and a cooldown the world remembers.
    let tuning = Tuning::default();
    let mut w = company_world(
        vec![
            company_spawn(Side::Blue, Default::default(), 1, Vec2::ZERO),
            company_spawn(Side::Red, Default::default(), 1, vec2(30.0, 0.0)),
        ],
        tuning.clone(),
        3,
    );
    let dash = Command {
        verb: Some(sim::company::Verb::DashStrike { dir: Vec2::X }),
        ..Command::default()
    };
    let mut events = Vec::new();
    w.step(&orders([(AI, dash)]), &mut events);
    assert_eq!(
        w.fighters[0].stamina,
        w.fighters[0].stats.max_stamina - tuning.verbs.dash_stamina,
        "the dash row is paid exactly, in the step"
    );
    for _ in 0..30 {
        w.step(&orders([]), &mut events);
    }
    assert!(
        w.fighters[0].pos.x > 2.0,
        "the dash carried them: {:?}",
        w.fighters[0].pos
    );
    assert!(
        w.verb_cooldown(AI, sim::company::Verb::DashStrike { dir: Vec2::X }) > 0,
        "the cooldown is world state"
    );
}

#[test]
fn aura_latency_lands_an_order_sooner_and_ablation_restores_it() {
    // Rookies alone: 3x reaction. The same rookies beside a level 9
    // source: the latency channel cuts the commitment tick.
    let build = |with_source: bool| {
        let mut spawns = vec![
            company_spawn(Side::Blue, Default::default(), 1, Vec2::ZERO),
            company_spawn(Side::Blue, Default::default(), 1, vec2(0.0, 1.2)),
            company_spawn(Side::Red, Default::default(), 1, vec2(30.0, 0.0)),
        ];
        if with_source {
            spawns[1].level = 9;
        }
        company_world(spawns, Tuning::default(), 5)
    };
    let commit = |w: &mut World| {
        let squad = w.squad_of(AI).expect("a squad");
        assert!(w.issue_squad_order(squad, sim::company::SquadOrder::Advance));
        w.squad(squad).expect("squad").commitment_until
    };
    let rookie = commit(&mut build(false));
    let aided = commit(&mut build(true));
    assert!(
        aided < rookie,
        "aura latency {aided} should beat rookie {rookie}"
    );
    let mut ablated = build(true);
    ablated.ablations.aura = false;
    ablated.step(&orders([]), &mut Vec::new());
    assert_eq!(
        commit(&mut ablated),
        rookie + 1,
        "aura ablation off is the rookie latency again (one tick later)"
    );
}

#[test]
fn tuning_rows_carry_the_verb_and_aura_numbers() {
    let tuning = Tuning::from_ron(include_str!("../../../content/tuning.ron"))
        .expect("shipped tuning loads");
    assert_eq!(tuning, Tuning::default());
    assert!(tuning.verbs.dash_stamina > 0.0);
    assert_eq!(tuning.aura.rookie_latency_ticks, 72);
}

#[test]
fn survivors_redress_to_the_ordered_width_faster_inside_an_aura() {
    // Five in a line, the middle falls: the four survivors re-dress to
    // the anchor's width (no slot-chasing, no conga line), and the
    // correction channel makes it happen sooner.
    let ticks_to_dress = |aided: bool| {
        let mut spawns: Vec<Spawn> = (0..5)
            .map(|i| {
                company_spawn(
                    Side::Blue,
                    Default::default(),
                    if aided && i == 0 { 9 } else { 1 },
                    vec2(0.0, -2.4 + 1.2 * i as f32),
                )
            })
            .collect();
        spawns.push(company_spawn(
            Side::Red,
            Default::default(),
            1,
            vec2(30.0, 0.0),
        ));
        let mut w = company_world(spawns, Tuning::default(), 11);
        w.fighters[5].stands = true;
        let squad = w.squad_of(AI).expect("squad");
        let anchor = sim::company::Anchor {
            pos: Vec2::ZERO,
            facing: Vec2::X,
            width: 4.8,
            shape: Default::default(),
        };
        assert!(w.issue_squad_order(squad, sim::company::SquadOrder::MoveTo(anchor)));
        let mut driver = Driver::new(&w, 11);
        // Let the order land and the line dress, then the middle falls.
        for _ in 0..240 {
            driver.step(&mut w, Command::default(), &mut Vec::new());
        }
        w.fighters[2].health = 0.0;
        w.fighters[2].stance = Stance::Down;
        for tick in 0..600 {
            driver.step(&mut w, Command::default(), &mut Vec::new());
            let ys: Vec<f32> = w.fighters[..5]
                .iter()
                .filter(|f| f.stance != Stance::Down)
                .map(|f| f.pos.y)
                .collect();
            // New dressed slots across the same 4.8 m width.
            let slots = [-2.4, -0.8, 0.8, 2.4];
            let error: f32 = ys.iter().zip(slots).map(|(y, slot)| (y - slot).abs()).sum();
            if error < 0.3 {
                return tick;
            }
        }
        600
    };
    let unaided = ticks_to_dress(false);
    let aided = ticks_to_dress(true);
    assert!(unaided < 600, "unaided survivors never re-dressed");
    assert!(
        aided < unaided,
        "aura correction {aided} should beat unaided {unaided}"
    );
}

#[test]
fn discipline_channel_cuts_off_policy_target_swaps() {
    // Policy says focus the far enemy; the nearest tempts. Same seed,
    // the discipline channel means fewer off-policy choices.
    let swaps = |aided: bool| {
        let mut spawns = vec![
            company_spawn(Side::Blue, Default::default(), 1, Vec2::ZERO),
            company_spawn(
                Side::Blue,
                Default::default(),
                if aided { 9 } else { 1 },
                vec2(0.0, 1.0),
            ),
            company_spawn(Side::Red, Default::default(), 1, vec2(3.0, 0.0)),
            company_spawn(Side::Red, Default::default(), 1, vec2(10.0, 0.0)),
        ];
        spawns[2].stands = true;
        spawns[3].stands = true;
        let mut w = company_world(spawns, Tuning::default(), 13);
        let squad = w.squad_of(AI).expect("squad");
        assert!(w.set_target_policy(squad, sim::company::TargetPolicy::Focus(FighterId(3))));
        assert!(w.issue_squad_order(squad, sim::company::SquadOrder::Advance));
        let mut mind = Mind::new(13, AI);
        for _ in 0..1200 {
            let _ = ai::decide(&w, AI, &mut mind, &mut [0; 4]);
            w.step(&orders([]), &mut Vec::new());
            w.fighters[0].pos = Vec2::ZERO;
        }
        mind.off_policy_swaps
    };
    let unaided = swaps(false);
    let aided = swaps(true);
    assert!(unaided > 0, "no off-policy swaps to cut");
    assert!(
        aided < unaided,
        "discipline swaps aided {aided} should beat unaided {unaided}"
    );
}
