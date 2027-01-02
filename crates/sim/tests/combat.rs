//! Blows, guard, dodge and stamina, through the same `Command`s players and AI send.
//!
//! A step is named by the tick it starts on, so a press on step 0 whose attack has
//! a 14 step wind-up lands on step 14.

use glam::{Vec2, vec2};
use sim::combat::{Caught, Event, VerbRefusal, VerbState, VerbTuning, advance_verbs, apply_verb};
use sim::command::{Command, orders};
use sim::company::Verb;
use sim::dice::Dice;
use sim::fighter::{AttackKind, FighterId, Side, Stance};
use sim::scenario::{Scenario, Spawn};
use sim::troops::TroopKind;
use sim::tuning::Tuning;
use sim::world::World;

const A: FighterId = FighterId(0);
const B: FighterId = FighterId(1);

const IDLE: Command = Command {
    mv: Vec2::ZERO,
    face: Vec2::ZERO,
    attack_pressed: false,
    attack_held: false,
    guard: false,
    dodge_pressed: false,
    shove_pressed: false,
    shoot_pressed: false,
    shoot_held: false,
    arcing: false,
    aim: Vec2::ZERO,
    order: None,
    fire_anyway: None,
    squad_order: None,
    squad_policy: None,
    split_squad: None,
    merge_squads: None,
    verb: None,
    adopt_target: None,
};
/// Down and up again within the step.
const CLICK: Command = Command {
    attack_pressed: true,
    ..IDLE
};
const HOLD: Command = Command {
    attack_held: true,
    ..IDLE
};
const GUARD: Command = Command {
    guard: true,
    ..IDLE
};
const SHOVE: Command = Command {
    shove_pressed: true,
    ..IDLE
};
const DODGE: Command = Command {
    dodge_pressed: true,
    ..IDLE
};

fn world_of(fighters: &[(Side, u8, Vec2)]) -> World {
    let spawns = fighters
        .iter()
        .map(|&(side, level, pos)| Spawn {
            side,
            level,
            ai_skill: 0.5,
            pos,
            stands: false,
            troop: Default::default(),
            order: None,
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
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
    World::new(&scenario, Tuning::default(), 1)
}

/// Blue at the origin and Red along +x, facing each other.
fn duel_of(blue: u8, red: u8, distance: f32) -> World {
    world_of(&[
        (Side::Blue, blue, Vec2::ZERO),
        (Side::Red, red, vec2(distance, 0.0)),
    ])
}

fn duel() -> World {
    duel_of(1, 1, 1.2)
}

/// Runs `steps` steps, asking `script` for what `A` and `B` do on each.
/// Returns every event with the step it happened on.
fn play(
    w: &mut World,
    steps: u32,
    script: impl Fn(u32) -> (Command, Command),
) -> Vec<(u32, Event)> {
    let mut seen = Vec::new();
    for _ in 0..steps {
        let step = w.tick;
        let (a, b) = script(step);
        let commands = orders([(A, a), (B, b)]);
        let mut now = Vec::new();
        w.step(&commands, &mut now);
        seen.extend(now.into_iter().map(|e| (step, e)));
    }
    seen
}

/// A clicks on step 0, and `b` says what B does.
fn a_clicks(w: &mut World, steps: u32, b: impl Fn(u32) -> Command) -> Vec<(u32, Event)> {
    play(w, steps, |s| (if s == 0 { CLICK } else { IDLE }, b(s)))
}

/// A presses on step 0 and keeps holding, which makes a heavy.
fn a_holds(w: &mut World, steps: u32, b: impl Fn(u32) -> Command) -> Vec<(u32, Event)> {
    play(w, steps, |s| (if s == 0 { CLICK } else { HOLD }, b(s)))
}

/// Step, who, by whom, amount and what they were caught doing.
fn hurts(events: &[(u32, Event)]) -> Vec<(u32, FighterId, FighterId, f32, Caught)> {
    events
        .iter()
        .filter_map(|&(step, e)| match e {
            Event::Hurt {
                who,
                by,
                amount,
                caught,
                ..
            } => Some((step, who, by, amount, caught)),
            _ => None,
        })
        .collect()
}

fn steps_of(events: &[(u32, Event)], wanted: impl Fn(&Event) -> bool) -> Vec<u32> {
    events
        .iter()
        .filter(|(_, e)| wanted(e))
        .map(|&(step, _)| step)
        .collect()
}

fn swings(events: &[(u32, Event)], by: FighterId) -> Vec<u32> {
    steps_of(
        events,
        |e| matches!(e, Event::Swung { who, .. } if *who == by),
    )
}

fn windups(events: &[(u32, Event)], by: FighterId) -> Vec<(u32, AttackKind)> {
    events
        .iter()
        .filter_map(|&(step, e)| match e {
            Event::WindUpStarted { who, kind } if who == by => Some((step, kind)),
            _ => None,
        })
        .collect()
}

fn staggers(events: &[(u32, Event)]) -> Vec<u32> {
    steps_of(events, |e| matches!(e, Event::Staggered { .. }))
}

#[test]
fn quick_attack_lands_after_its_windup() {
    let mut w = duel();
    let events = a_clicks(&mut w, 40, |_| IDLE);
    assert_eq!(swings(&events, A), [14]);
    assert_eq!(hurts(&events), [(14, B, A, 25.0, Caught::Open)]);
    assert_eq!(w.fighters[1].health, 75.0);
}

#[test]
fn holding_turns_quick_into_heavy() {
    let mut w = duel();
    let events = a_holds(&mut w, 43, |_| IDLE);
    assert_eq!(
        windups(&events, A),
        [(0, AttackKind::Quick), (14, AttackKind::Heavy)]
    );
    assert_eq!(hurts(&events), [(42, B, A, 50.0, Caught::Open)]);
    // Regeneration has not started, so this is the whole price.
    assert_eq!(w.fighters[0].stamina, 75.0);
}

#[test]
fn a_heavy_that_cannot_be_paid_for_lands_as_a_quick() {
    let mut w = duel();
    w.fighters[0].stamina = 20.0;
    let events = a_holds(&mut w, 30, |_| IDLE);
    assert_eq!(windups(&events, A), [(0, AttackKind::Quick)]);
    assert_eq!(hurts(&events), [(14, B, A, 25.0, Caught::Open)]);
    assert_eq!(w.fighters[0].stamina, 8.0);
}

#[test]
fn quick_hits_one_heavy_hits_three() {
    // All four are in both arcs and both reaches. The farthest has the lowest id.
    let four = || {
        world_of(&[
            (Side::Blue, 1, Vec2::ZERO),
            (Side::Red, 1, vec2(1.9, 0.0)),
            (Side::Red, 1, vec2(1.1, 0.0)),
            (Side::Red, 1, vec2(1.2, 0.75)),
            (Side::Red, 1, vec2(1.2, -0.75)),
        ])
    };
    let struck =
        |events: &[(u32, Event)]| -> Vec<u32> { hurts(events).iter().map(|h| h.1.0).collect() };
    let quick = a_clicks(&mut four(), 60, |_| IDLE);
    assert_eq!(struck(&quick), [2]);
    let heavy = a_holds(&mut four(), 80, |_| IDLE);
    assert_eq!(struck(&heavy), [2, 3, 4]);
}

#[test]
fn out_of_reach_or_behind_is_a_miss() {
    // Reach is 1.6 to the edge of a body 0.35 across the middle, and the arc 35 degrees a side.
    let hit_at = |pos: Vec2| {
        let mut w = world_of(&[(Side::Blue, 1, Vec2::ZERO), (Side::Red, 1, pos)]);
        let events = a_clicks(&mut w, 30, |_| IDLE);
        assert_eq!(swings(&events, A), [14]);
        !hurts(&events).is_empty()
    };
    assert!(hit_at(vec2(1.9, 0.0)), "body edge in reach");
    assert!(!hit_at(vec2(2.0, 0.0)), "out of reach");
    assert!(!hit_at(vec2(-1.2, 0.0)), "behind");
    assert!(hit_at(Vec2::from_angle(30f32.to_radians()) * 1.2), "in arc");
    assert!(
        !hit_at(Vec2::from_angle(40f32.to_radians()) * 1.2),
        "outside arc"
    );
}

#[test]
fn allies_are_not_hit() {
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Blue, 1, vec2(1.0, 0.0)),
        (Side::Red, 1, vec2(1.9, 0.0)),
    ]);
    let events = a_clicks(&mut w, 30, |_| IDLE);
    let struck: Vec<u32> = hurts(&events).iter().map(|h| h.1.0).collect();
    assert_eq!(struck, [2]);
}

#[test]
fn one_swing_hurts_each_target_once() {
    let quick = a_clicks(&mut duel(), 40, |_| IDLE);
    assert_eq!(hurts(&quick).len(), 1);
    let heavy = a_holds(&mut duel(), 60, |_| IDLE);
    assert_eq!(hurts(&heavy).len(), 1);
}

#[test]
fn simultaneous_killing_blows_kill_both() {
    let mut w = duel();
    w.fighters[0].health = 1.0;
    w.fighters[1].health = 1.0;
    assert!(!w.is_over());
    let events = play(&mut w, 15, |s| {
        let c = if s == 0 { CLICK } else { IDLE };
        (c, c)
    });
    let fell = steps_of(&events, |e| matches!(e, Event::Fell { .. }));
    assert_eq!(fell, [14, 14]);
    assert_eq!(w.winner(), None);
    assert!(w.is_over());
    assert!(
        w.fighters
            .iter()
            .all(|f| f.stance == Stance::Down && f.health == 0.0)
    );
}

#[test]
fn fell_names_the_largest_blow_then_the_lowest_id() {
    // Both Blues reach the Red on the same step; `levels` decides how hard.
    let felled_by = |levels: (u8, u8)| {
        let mut w = world_of(&[
            (Side::Blue, levels.0, vec2(0.0, 0.4)),
            (Side::Blue, levels.1, vec2(0.0, -0.4)),
            (Side::Red, 1, vec2(1.2, 0.0)),
        ]);
        w.fighters[2].health = 1.0;
        let events = play(&mut w, 15, |s| {
            let c = if s == 0 { CLICK } else { IDLE };
            (c, c)
        });
        let by: Vec<FighterId> = events
            .iter()
            .filter_map(|(_, e)| match e {
                Event::Fell { by, .. } => Some(*by),
                _ => None,
            })
            .collect();
        by
    };
    assert_eq!(felled_by((1, 1)), [A]);
    assert_eq!(felled_by((1, 3)), [B]);
}

#[test]
fn recruit_cannot_stagger_a_champion() {
    let quick = a_clicks(&mut duel_of(1, 9, 1.2), 30, |_| IDLE);
    assert_eq!(hurts(&quick), [(14, B, A, 25.0, Caught::Open)]);
    assert!(staggers(&quick).is_empty());
    let heavy = a_holds(&mut duel_of(1, 9, 1.2), 50, |_| IDLE);
    assert_eq!(hurts(&heavy), [(42, B, A, 50.0, Caught::Open)]);
    assert!(staggers(&heavy).is_empty());
}

#[test]
fn champion_quick_fells_an_unguarded_recruit() {
    let mut w = duel_of(9, 1, 1.2);
    let events = a_clicks(&mut w, 30, |_| IDLE);
    assert_eq!(hurts(&events), [(14, B, A, 100.0, Caught::Open)]);
    let fell = steps_of(
        &events,
        |e| matches!(e, Event::Fell { who, .. } if *who == B),
    );
    assert_eq!(fell, [14]);
    assert_eq!(w.winner(), Some(Side::Blue));
}

#[test]
fn equal_hit_interrupts_a_windup() {
    let mut w = duel();
    let events = a_clicks(&mut w, 15, |s| if s == 5 { CLICK } else { IDLE });
    assert_eq!(staggers(&events), [14]);
    assert_eq!(w.fighters[1].stance, Stance::Staggered { left: 12 });
    let later = a_clicks(&mut w, 40, |_| IDLE);
    assert!(swings(&later, B).is_empty());
    assert_eq!(w.fighters[0].health, 100.0);
}

#[test]
fn a_clean_hit_costs_the_target_their_turn() {
    let mut w = duel();
    let mut events = a_clicks(&mut w, 33, |s| if s > 14 { CLICK } else { IDLE });
    assert_eq!(w.fighters[0].stance, Stance::Recovery { left: 1 });
    events.extend(a_clicks(&mut w, 1, |_| CLICK));
    assert_eq!(w.fighters[0].stance, Stance::Ready, "A is free on step 33");
    events.extend(a_clicks(&mut w, 10, |_| IDLE));
    let answered: Vec<u32> = hurts(&events)
        .iter()
        .filter(|h| h.1 == A)
        .map(|h| h.0)
        .collect();
    // Free on step 26, and a quick takes 14.
    assert_eq!(answered, [40]);
}

#[test]
fn a_hit_never_frees_anyone_early() {
    // One step of each passes before the blow lands.
    for (stance, left) in [
        (Stance::Recovery { left: 21 }, 20),
        (Stance::Staggered { left: 21 }, 20),
        // The rest of the swing, then its recovery: 3 + 26.
        (
            Stance::Active {
                kind: AttackKind::Heavy,
                left: 4,
            },
            29,
        ),
    ] {
        let mut w = duel();
        a_clicks(&mut w, 14, |_| IDLE);
        w.fighters[1].stance = stance;
        a_clicks(&mut w, 1, |_| IDLE);
        assert_eq!(
            w.fighters[1].stance,
            Stance::Staggered { left },
            "{stance:?}"
        );
    }
}

#[test]
fn a_heavy_interrupted_in_its_windup_is_lost() {
    let mut w = duel();
    // B holds a heavy from step 0. A's quick lands on step 19, well before B's would.
    let script = |s: u32| {
        let a = if s == 5 { CLICK } else { IDLE };
        let b = if s == 0 { CLICK } else { HOLD };
        (a, b)
    };
    let mut events = play(&mut w, 31, script);
    assert_eq!(staggers(&events), [19]);
    assert_eq!(w.fighters[1].stance, Stance::Staggered { left: 1 });
    events.extend(play(&mut w, 1, |_| (IDLE, IDLE)));
    assert_eq!(w.fighters[1].stance, Stance::Ready, "free 12 steps on");
    events.extend(play(&mut w, 60, |_| (IDLE, IDLE)));
    assert!(swings(&events, B).is_empty());
}

#[test]
fn a_feint_forgets_an_earlier_press() {
    let guard_from_11 = |s: u32, early: Command| match s {
        0 => CLICK,
        6 => early,
        11.. => GUARD,
        _ => IDLE,
    };
    for early in [CLICK, DODGE] {
        let mut w = duel_of(1, 1, 5.0);
        let events = play(&mut w, 40, |s| (guard_from_11(s, early), IDLE));
        assert_eq!(windups(&events, A), [(0, AttackKind::Quick)], "{early:?}");
        assert_eq!(w.fighters[0].stance, Stance::Guarding, "{early:?}");
    }
    // A click on the feint's own step is newer than the wind-up, so it counts.
    let mut w = duel_of(1, 1, 5.0);
    let events = play(&mut w, 12, |s| {
        let a = if s == 11 {
            Command {
                guard: true,
                ..CLICK
            }
        } else {
            guard_from_11(s, IDLE)
        };
        (a, IDLE)
    });
    assert_eq!(
        windups(&events, A),
        [(0, AttackKind::Quick), (11, AttackKind::Quick)]
    );
}

#[test]
fn a_blocked_swing_hit_on_the_same_step_is_staggered_alike_in_either_order() {
    // X's quick is blocked by Y on the step Z's quick hits X.
    for (x, y) in [(0, 1), (1, 0)] {
        let mut spawns = [(Side::Blue, 1, Vec2::ZERO); 3];
        spawns[y] = (Side::Red, 1, vec2(1.2, 0.0));
        spawns[2] = (Side::Red, 1, vec2(0.0, 1.2));
        let mut w = world_of(&spawns);
        w.fighters[x].facing = Vec2::X;
        w.fighters[y].facing = -Vec2::X;
        w.fighters[2].facing = -Vec2::Y;
        let id = |i: usize| w.fighters[i].id;
        let commands = [(id(x), CLICK), (id(y), GUARD), (id(2), CLICK)];
        let mut events = Vec::new();
        for step in 0..15 {
            let now = commands.map(|(who, c)| {
                let later = if c.guard { GUARD } else { IDLE };
                (who, if step == 0 { c } else { later })
            });
            w.step(&orders(now), &mut events);
        }
        assert!(events.iter().any(|e| matches!(e, Event::Blocked { .. })));
        // 3 of the swing, 16 of recovery and 8 of recoil.
        assert_eq!(
            w.fighters[x].stance,
            Stance::Staggered { left: 27 },
            "X {x}"
        );
    }
}

#[test]
fn a_dodged_attacker_can_hit_with_the_next_swing() {
    let mut w = duel_of(1, 1, 1.0);
    let first = a_clicks(&mut w, 40, |s| if s == 12 { DODGE } else { IDLE });
    assert!(hurts(&first).is_empty());
    // The dodge carried B out of reach.
    w.fighters[1].pos = vec2(1.0, 0.0);
    let second = play(&mut w, 20, |s| (if s == 40 { CLICK } else { IDLE }, IDLE));
    assert_eq!(hurts(&second), [(54, B, A, 25.0, Caught::Open)]);
}

#[test]
fn recoil_ends_with_the_swing_it_slowed() {
    let mut w = duel();
    a_clicks(&mut w, 60, |_| GUARD);
    w.fighters[1].pos = vec2(8.0, 0.0);
    // A miss from step 60 leaves A free on step 93, as if nothing had been blocked.
    play(&mut w, 33, |s| (if s == 60 { CLICK } else { IDLE }, IDLE));
    assert_eq!(w.fighters[0].stance, Stance::Recovery { left: 1 });
    play(&mut w, 1, |_| (IDLE, IDLE));
    assert_eq!(w.fighters[0].stance, Stance::Ready);
}

#[test]
fn two_blockers_of_one_swing_give_one_recoil() {
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.5)),
        (Side::Red, 1, vec2(1.2, -0.5)),
    ]);
    // No shipped attack both reaches two and recoils.
    w.tuning.quick.max_targets = 2;
    let mut events = Vec::new();
    for step in 0..15 {
        let attack = if step == 0 { CLICK } else { IDLE };
        let commands = orders([(A, attack), (B, GUARD), (FighterId(2), GUARD)]);
        w.step(&commands, &mut events);
    }
    let blocked = events.iter().filter(|e| matches!(e, Event::Blocked { .. }));
    assert_eq!(blocked.count(), 2);
    assert_eq!(w.fighters[0].recoil, 8);
}

#[test]
fn two_blows_in_one_step_both_hurt() {
    let mut w = world_of(&[
        (Side::Blue, 1, vec2(0.0, 0.4)),
        (Side::Blue, 1, vec2(0.0, -0.4)),
        (Side::Red, 1, vec2(1.2, 0.0)),
    ]);
    for step in 0..15 {
        let attack = if step == 0 { CLICK } else { IDLE };
        w.step(&orders([(A, attack), (B, attack)]), &mut Vec::new());
    }
    assert_eq!(w.fighters[2].health, 50.0);
}

#[test]
fn of_two_equally_near_the_lower_id_is_struck() {
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.5)),
        (Side::Red, 1, vec2(1.2, -0.5)),
    ]);
    let events = a_clicks(&mut w, 15, |_| IDLE);
    let struck: Vec<u32> = hurts(&events).iter().map(|h| h.1.0).collect();
    assert_eq!(struck, [1]);
}

#[test]
fn dodge_wins_over_attack_on_one_step() {
    let both = Command {
        attack_pressed: true,
        ..DODGE
    };
    let mut w = duel_of(1, 1, 5.0);
    let events = play(&mut w, 1, |_| (both, IDLE));
    assert!(windups(&events, A).is_empty());
    assert!(matches!(w.fighters[0].stance, Stance::Dodging { .. }));
}

#[test]
fn a_remembered_press_refused_for_stamina_is_not_tried_again() {
    let mut w = duel_of(1, 1, 5.0);
    w.fighters[0].stance = Stance::Recovery { left: 5 };
    w.fighters[0].stamina = 0.0;
    w.fighters[0].since_stamina_use = 0;
    let events = a_clicks(&mut w, 20, |_| IDLE);
    assert_eq!(events, [(4, Event::TooTired { who: A })]);
}

#[test]
fn the_broken_recover_stamina_only_and_the_fallen_nothing() {
    let mut w = duel_of(1, 1, 10.0);
    for f in &mut w.fighters {
        f.stamina = 10.0;
        f.guard = 50.0;
    }
    w.fighters[0].stance = Stance::Broken { left: 200 };
    w.fighters[1].stance = Stance::Down;
    play(&mut w, 100, |_| (IDLE, IDLE));
    // 18 a second, over 100 steps.
    assert!((w.fighters[0].stamina - 40.0).abs() < 0.01);
    assert_eq!(w.fighters[0].guard, 50.0);
    assert_eq!((w.fighters[1].stamina, w.fighters[1].guard), (10.0, 50.0));
}

#[test]
fn the_knocked_cannot_turn() {
    for stance in [Stance::Staggered { left: 30 }, Stance::Broken { left: 30 }] {
        let mut w = duel();
        w.fighters[1].stance = stance;
        let before = w.fighters[1].facing;
        let turn = Command {
            face: vec2(0.0, 1.0),
            ..IDLE
        };
        play(&mut w, 20, |_| (IDLE, turn));
        assert_eq!(w.fighters[1].facing, before, "{stance:?}");
    }
}

#[test]
fn an_early_click_is_remembered() {
    // A's quick leaves A free again on step 33.
    let second_windup = |press: u32| {
        let mut w = duel_of(1, 1, 5.0);
        let events = play(&mut w, 60, |s| {
            let a = if s == 0 || s == press { CLICK } else { IDLE };
            (a, IDLE)
        });
        windups(&events, A)
            .iter()
            .skip(1)
            .map(|w| w.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(second_windup(23), [33]);
    assert!(second_windup(22).is_empty());
}

#[test]
fn a_later_press_replaces_the_remembered_one() {
    let mut w = duel_of(1, 1, 5.0);
    let events = play(&mut w, 40, |s| {
        let a = match s {
            0 | 25 => CLICK,
            28 => DODGE,
            _ => IDLE,
        };
        (a, IDLE)
    });
    assert_eq!(windups(&events, A).len(), 1);
    assert!(matches!(w.fighters[0].stance, Stance::Dodging { .. }));
}

#[test]
fn attacking_with_guard_held_is_not_a_feint() {
    let mut w = duel();
    let events = play(&mut w, 60, |s| {
        let a = if s == 5 {
            Command {
                guard: true,
                ..CLICK
            }
        } else {
            GUARD
        };
        (a, IDLE)
    });
    assert_eq!(swings(&events, A), [19]);
    assert!(steps_of(&events, |e| matches!(e, Event::Feinted { .. })).is_empty());
    assert_eq!(w.fighters[0].stance, Stance::Guarding);
}

#[test]
fn caught_names_what_the_target_was_doing() {
    // A's quick lands on step 14; `set` arranges B first, and `b` commands it.
    let caught = |set: fn(&mut World), b: fn(u32) -> Command| {
        let mut w = duel();
        set(&mut w);
        let events = a_clicks(&mut w, 15, b);
        hurts(&events)
            .iter()
            .filter(|h| h.1 == B)
            .map(|h| h.4)
            .collect::<Vec<_>>()
    };
    let nothing: fn(u32) -> Command = |_| IDLE;
    let still: fn(&mut World) = |_| {};
    let turned: fn(&mut World) = |w| w.fighters[1].facing = Vec2::X;
    assert_eq!(caught(still, nothing), [Caught::Open]);
    assert_eq!(caught(turned, nothing), [Caught::FromBehind]);
    assert_eq!(
        caught(still, |s| if s == 5 { CLICK } else { IDLE }),
        [Caught::WindingUp(AttackKind::Quick)]
    );
    assert_eq!(
        caught(
            |w| w.fighters[1].stance = Stance::WindUp {
                kind: AttackKind::Heavy,
                elapsed: 14
            },
            nothing
        ),
        [Caught::WindingUp(AttackKind::Heavy)]
    );
    assert_eq!(
        caught(still, |s| if s == 0 { CLICK } else { IDLE }),
        [Caught::Swinging]
    );
    assert_eq!(
        caught(
            |w| w.fighters[1].stance = Stance::Recovery { left: 60 },
            nothing
        ),
        [Caught::Recovering]
    );
    assert_eq!(
        caught(
            |w| w.fighters[1].stance = Stance::Staggered { left: 60 },
            nothing
        ),
        [Caught::Staggered]
    );
    // What they were doing says more than where the blow came from.
    assert_eq!(
        caught(
            |w| {
                w.fighters[1].facing = Vec2::X;
                w.fighters[1].stance = Stance::Recovery { left: 60 };
            },
            nothing
        ),
        [Caught::Recovering]
    );
}

#[test]
fn no_stamina_no_attack() {
    for press in [CLICK, DODGE] {
        let mut w = duel();
        w.fighters[0].stamina = 11.0;
        let events = play(&mut w, 3, |s| (if s == 0 { press } else { IDLE }, IDLE));
        assert_eq!(events, [(0, Event::TooTired { who: A })], "{press:?}");
        assert_eq!(w.fighters[0].stance, Stance::Ready);
    }
}

#[test]
fn equals_break_guard_in_four_quick_blows() {
    let mut w = duel();
    let script = |s: u32| (if s % 60 == 0 { CLICK } else { IDLE }, GUARD);
    let three = play(&mut w, 180, script);
    assert_eq!(
        steps_of(
            &three,
            |e| matches!(e, Event::Blocked { guard_lost, .. } if (guard_lost - 25.0).abs() < 1e-4)
        ),
        [14, 74, 134]
    );
    assert!(hurts(&three).is_empty());
    assert_eq!(w.fighters[1].guard, 25.0);
    let fourth = play(&mut w, 20, script);
    assert_eq!(
        steps_of(&fourth, |e| matches!(e, Event::GuardBroke { .. })),
        [194]
    );
    assert!(matches!(w.fighters[1].stance, Stance::Broken { .. }));
}

#[test]
fn champion_breaks_a_recruit_in_one() {
    let mut w = duel_of(9, 1, 1.2);
    let events = a_clicks(&mut w, 15, |_| GUARD);
    assert_eq!(
        steps_of(&events, |e| matches!(e, Event::GuardBroke { .. })),
        [14]
    );
    assert!(hurts(&events).is_empty());
    assert_eq!(w.fighters[1].guard, 0.0);
}

#[test]
fn equals_break_guard_in_two_heavies() {
    let mut w = duel();
    let script = |s: u32| (if s % 90 == 0 { CLICK } else { HOLD }, GUARD);
    let first = play(&mut w, 90, script);
    assert_eq!(
        steps_of(&first, |e| matches!(e, Event::Blocked { .. })),
        [42]
    );
    assert_eq!(staggers(&first), [42]);
    assert_eq!(w.fighters[1].guard, 40.0);
    // Up to the step the second lands.
    let second = play(&mut w, 43, script);
    assert_eq!(
        steps_of(&second, |e| matches!(e, Event::GuardBroke { .. })),
        [132]
    );
    assert!(staggers(&second).is_empty());
    assert_eq!(w.fighters[1].stance, Stance::Broken { left: 60 });
}

#[test]
fn two_blows_in_one_step_break_a_guard_without_recoil() {
    let mut w = world_of(&[
        (Side::Blue, 1, vec2(0.0, 0.4)),
        (Side::Blue, 1, vec2(0.0, -0.4)),
        (Side::Red, 1, vec2(1.2, 0.0)),
    ]);
    w.fighters[2].guard = 40.0;
    let mut events = Vec::new();
    for step in 0..15 {
        let attack = if step == 0 { CLICK } else { IDLE };
        let commands = orders([(A, attack), (B, attack), (FighterId(2), GUARD)]);
        w.step(&commands, &mut events);
    }
    let blows: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::Blocked { .. } | Event::GuardBroke { .. }))
        .collect();
    assert_eq!(
        blows,
        [
            &Event::GuardBroke {
                who: FighterId(2),
                by: A
            },
            &Event::Blocked {
                who: FighterId(2),
                by: B,
                kind: AttackKind::Quick,
                guard_lost: 25.0,
                // One of the two blocked quicks' breath cost; the
                // breaking blow reports as GuardBroke, not Blocked.
                stamina_lost: 5.0
            }
        ]
    );
    assert_eq!((w.fighters[0].recoil, w.fighters[1].recoil), (0, 0));
}

#[test]
fn blocked_quick_can_be_answered() {
    // Unanswered, A is free on step 41: 8 steps later than after a miss.
    let mut alone = duel();
    a_clicks(&mut alone, 41, |_| GUARD);
    assert_eq!(alone.fighters[0].stance, Stance::Recovery { left: 1 });
    a_clicks(&mut alone, 1, |_| GUARD);
    assert_eq!(alone.fighters[0].stance, Stance::Ready);

    let events = a_clicks(&mut duel(), 41, |s| {
        if s > 14 {
            Command {
                guard: true,
                ..CLICK
            }
        } else {
            GUARD
        }
    });
    let answered: Vec<u32> = hurts(&events).iter().map(|h| h.0).collect();
    assert_eq!(answered, [29]);
}

#[test]
fn blocked_heavy_cannot_be_answered() {
    let mut w = duel();
    // B presses on every step, so attacks as soon as it can.
    let b = |s: u32| {
        if s > 42 {
            Command {
                guard: true,
                ..CLICK
            }
        } else {
            GUARD
        }
    };
    let mut events = a_holds(&mut w, 72, b);
    events.extend(play(&mut w, 1, |s| (IDLE, b(s))));
    assert_eq!(w.fighters[0].stance, Stance::Ready, "A is free on step 72");
    events.extend(play(&mut w, 10, |s| (IDLE, b(s))));
    assert_eq!(windups(&events, B).first(), Some(&(66, AttackKind::Quick)));
    let answered: Vec<u32> = hurts(&events).iter().map(|h| h.0).collect();
    assert_eq!(answered, [80]);
}

#[test]
fn recruits_heavy_does_not_rock_a_champion() {
    let mut w = duel_of(1, 9, 1.2);
    let events = a_holds(&mut w, 43, |_| GUARD);
    assert_eq!(
        steps_of(&events, |e| matches!(e, Event::Blocked { .. })),
        [42]
    );
    assert!(staggers(&events).is_empty());
    assert_eq!(w.fighters[1].stance, Stance::Guarding);
}

#[test]
fn heavy_can_be_dodged_after_its_tell() {
    let mut w = duel_of(1, 1, 1.0);
    // The tell is on step 14.
    let events = a_holds(&mut w, 80, |s| if s == 36 { DODGE } else { IDLE });
    assert_eq!(
        steps_of(
            &events,
            |e| matches!(e, Event::Dodged { who, by } if *who == B && *by == A)
        ),
        [42]
    );
    assert!(hurts(&events).is_empty());
}

#[test]
fn a_swing_goes_on_past_a_dodger() {
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.0, 0.0)),
        (Side::Red, 1, vec2(1.3, 0.65)),
    ]);
    let events = a_clicks(&mut w, 30, |s| if s == 12 { DODGE } else { IDLE });
    assert_eq!(
        steps_of(
            &events,
            |e| matches!(e, Event::Dodged { who, .. } if *who == B)
        ),
        [14]
    );
    let struck: Vec<(u32, u32)> = hurts(&events).iter().map(|h| (h.0, h.1.0)).collect();
    assert_eq!(struck, [(14, 2)]);
}

#[test]
fn blows_from_behind_ignore_guard() {
    // Away, and side on: both outside the 60 degrees a side that guard covers.
    for facing in [Vec2::X, Vec2::Y] {
        let mut w = duel();
        w.fighters[1].facing = facing;
        let events = a_clicks(&mut w, 15, |_| GUARD);
        assert_eq!(
            hurts(&events),
            [(14, B, A, 25.0, Caught::FromBehind)],
            "{facing}"
        );
        assert_eq!(w.fighters[1].guard, 100.0);
    }
    let mut w = duel();
    w.fighters[1].facing = Vec2::from_angle(130f32.to_radians());
    let events = a_clicks(&mut w, 15, |_| GUARD);
    assert!(hurts(&events).is_empty(), "50 degrees off is in front");
}

#[test]
fn broken_fighter_takes_double_and_cannot_act() {
    let mut w = duel();
    w.fighters[1].stance = Stance::Broken { left: 60 };
    let events = a_clicks(&mut w, 30, |s| match s % 3 {
        0 => CLICK,
        1 => DODGE,
        _ => GUARD,
    });
    assert_eq!(hurts(&events), [(14, B, A, 50.0, Caught::GuardBroken)]);
    assert!(windups(&events, B).is_empty());
    assert_eq!(w.fighters[1].stance, Stance::Broken { left: 30 });
}

#[test]
fn guard_returns_to_half_after_breaking() {
    for (level, half) in [(1, 50.0), (9, 200.0)] {
        let mut w = duel_of(1, level, 1.2);
        w.fighters[1].guard = 25.0;
        a_clicks(&mut w, 74, |_| GUARD);
        assert_eq!(w.fighters[1].stance, Stance::Broken { left: 1 });
        assert_eq!(w.fighters[1].guard, 0.0);
        a_clicks(&mut w, 1, |_| GUARD);
        assert_eq!(w.fighters[1].stance, Stance::Guarding);
        assert!((w.fighters[1].guard - half).abs() < 0.01, "level {level}");
    }
}

#[test]
fn guard_does_not_regenerate_while_raised() {
    let mut w = duel_of(1, 1, 10.0);
    w.fighters[1].guard = 50.0;
    play(&mut w, 60, |_| (IDLE, GUARD));
    assert_eq!(w.fighters[1].guard, 50.0);
    play(&mut w, 60, |_| (IDLE, IDLE));
    assert!(
        (w.fighters[1].guard - 70.0).abs() < 0.01,
        "{}",
        w.fighters[1].guard
    );
}

#[test]
fn guard_and_stamina_wait_before_returning() {
    let mut w = duel();
    // Blocked on step 14, and 12 stamina paid on step 0.
    a_clicks(&mut w, 15, |_| GUARD);
    play(&mut w, 15, |_| (IDLE, IDLE));
    assert_eq!(w.fighters[0].stamina, 88.0, "30 steps have not passed");
    play(&mut w, 1, |_| (IDLE, IDLE));
    assert!(w.fighters[0].stamina > 88.0);
    play(&mut w, 43, |_| (IDLE, IDLE));
    assert_eq!(w.fighters[1].guard, 75.0, "60 steps have not passed");
    play(&mut w, 1, |_| (IDLE, IDLE));
    assert!(w.fighters[1].guard > 75.0);
}

#[test]
fn stamina_returns_at_half_rate_while_guarding() {
    let mut w = duel_of(1, 1, 10.0);
    for f in &mut w.fighters {
        f.stamina = 10.0;
    }
    play(&mut w, 100, |_| (IDLE, GUARD));
    // 18 a second, over 100 steps.
    assert!((w.fighters[0].stamina - 40.0).abs() < 0.01);
    assert!((w.fighters[1].stamina - 25.0).abs() < 0.01);
}

#[test]
fn dodge_avoids_early_but_not_late() {
    // The blow lands on step 14, which is the `nth` step of the dodge.
    for (nth, avoided) in [(4, true), (8, true), (9, false), (10, false)] {
        let mut w = duel_of(1, 1, 0.7);
        let events = a_clicks(&mut w, 15, |s| if s == 15 - nth { DODGE } else { IDLE });
        let dodged = steps_of(&events, |e| matches!(e, Event::Dodged { .. }));
        let caught: Vec<Caught> = hurts(&events).iter().map(|h| h.4).collect();
        if avoided {
            assert_eq!((dodged, caught), (vec![14], vec![]), "step {nth}");
        } else {
            assert_eq!(
                (dodged, caught),
                (vec![], vec![Caught::DodgingLate]),
                "step {nth}"
            );
        }
    }
}

#[test]
fn a_dodge_goes_where_it_is_steered_or_backwards() {
    let moved = |mv: Vec2| {
        let mut w = duel_of(1, 1, 10.0);
        let dodge = Command { mv, ..DODGE };
        play(&mut w, 30, |s| (if s == 0 { dodge } else { IDLE }, IDLE));
        assert_eq!(w.fighters[0].stance, Stance::Ready);
        w.fighters[0].pos
    };
    // 12 steps at 7 metres a second.
    assert!(moved(Vec2::ZERO).distance(vec2(-1.4, 0.0)) < 1e-4);
    assert!(moved(vec2(0.0, 0.5)).distance(vec2(0.0, 1.4)) < 1e-4);
}

#[test]
fn guard_cancels_a_heavy_as_a_feint() {
    let mut w = duel();
    let events = play(&mut w, 90, |s| {
        let a = match s {
            0 => CLICK,
            1..20 => HOLD,
            _ => Command {
                guard: true,
                ..HOLD
            },
        };
        (a, IDLE)
    });
    assert_eq!(
        steps_of(
            &events,
            |e| matches!(e, Event::Feinted { who } if *who == A)
        ),
        [20]
    );
    assert!(swings(&events, A).is_empty());
    assert_eq!(w.fighters[0].stance, Stance::Guarding);
    // 75 after the price, then 0.15 a step while guarding from step 44.
    assert!(
        (w.fighters[0].stamina - 81.9).abs() < 0.01,
        "{}",
        w.fighters[0].stamina
    );
}

#[test]
fn stamina_never_goes_negative() {
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.0)),
        (Side::Blue, 3, vec2(0.0, 1.0)),
        (Side::Red, 9, vec2(1.2, 1.0)),
    ]);
    let mut dice = Dice::new(5);
    let mut tired = 0;
    for step in 0..2000 {
        let mut given = Vec::new();
        for f in &w.fighters {
            let command = Command {
                mv: vec2(dice.range(-1.0, 1.0), dice.range(-1.0, 1.0)),
                face: vec2(1.2 - 2.0 * f.pos.x, -f.pos.y),
                attack_pressed: dice.chance(0.2),
                attack_held: dice.chance(0.8),
                guard: dice.chance(0.3),
                dodge_pressed: dice.chance(0.05),
                shove_pressed: false,
                ..Command::default()
            };
            given.push((f.id, command));
        }
        let commands = orders(given);
        let mut events = Vec::new();
        w.step(&commands, &mut events);
        tired += events
            .iter()
            .filter(|e| matches!(e, Event::TooTired { .. }))
            .count();
        for f in &mut w.fighters {
            let mult = sim::power::stat_mult(f.level);
            assert!(
                (0.0..=100.0).contains(&f.stamina),
                "step {step}: {}",
                f.stamina
            );
            assert!(
                (0.0..=100.0 * mult).contains(&f.guard),
                "step {step}: {}",
                f.guard
            );
            assert!(
                (0.0..=100.0 * mult).contains(&f.health),
                "step {step}: {}",
                f.health
            );
            // Keep everyone alive, so the whole run is fought.
            if f.stance == Stance::Down {
                f.stance = Stance::Ready;
                f.health = 100.0 * mult;
            }
        }
    }
    assert!(tired > 0, "nobody ever ran short");
}

/// `A` shoves on step 0, which lands at the end of its wind-up.
fn a_shoves(w: &mut World, steps: u32, b: impl Fn(u32) -> Command) -> Vec<(u32, Event)> {
    play(w, steps, |s| (if s == 0 { SHOVE } else { IDLE }, b(s)))
}

fn pins(events: &[(u32, Event)]) -> Vec<(u32, FighterId, FighterId)> {
    events
        .iter()
        .filter_map(|&(step, e)| match e {
            Event::Pinned { who, by } => Some((step, who, by)),
            _ => None,
        })
        .collect()
}

/// The shove's wind-up, after which it lands.
const LANDS: u32 = 10;

/// A duel whose shoves only pin, for the rules of the pin that need the two to stay in reach.
fn unmoved_duel() -> World {
    let mut w = duel();
    w.tuning.knockback_distance = 0.0;
    w
}

#[test]
fn shove_pins_without_damage() {
    let mut w = unmoved_duel();
    let events = a_shoves(&mut w, LANDS + 1, |_| IDLE);
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    assert!(hurts(&events).is_empty());
    assert!(staggers(&events).is_empty());
    assert_eq!(w.fighters[1].health, 100.0);
    assert_eq!(w.fighters[1].guard, 100.0);
    let (pos, facing) = (w.fighters[1].pos, w.fighters[1].facing);
    // Walking and turning away, and trying to dodge, on every step of the pin.
    let flee = Command {
        mv: Vec2::X,
        face: Vec2::Y,
        dodge_pressed: true,
        ..IDLE
    };
    for step in 0..w.tuning.pin_steps {
        play(&mut w, 1, |_| (IDLE, flee));
        let b = &w.fighters[1];
        assert_eq!((b.pos, b.facing), (pos, facing), "step {step}");
        assert!(!matches!(b.stance, Stance::Dodging { .. }), "step {step}");
    }
    play(&mut w, 1, |_| (IDLE, flee));
    assert!(w.fighters[1].pos != pos);
}

#[test]
fn shove_pins_a_guarding_champion() {
    let mut w = duel_of(1, 9, 1.2);
    let events = a_shoves(&mut w, LANDS + 1, |_| GUARD);
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    assert_eq!(w.fighters[1].guard, 400.0);
}

#[test]
fn pinned_fighter_can_still_strike_and_guard_forward() {
    let mut w = unmoved_duel();
    let events = a_shoves(&mut w, 40, |s| if s == LANDS + 2 { CLICK } else { IDLE });
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    let struck: Vec<_> = hurts(&events).iter().map(|h| (h.0, h.1, h.2)).collect();
    assert_eq!(struck, [(LANDS + 2 + 14, A, B)]);

    // A second attacker, in front of B and off to one side.
    let c = FighterId(2);
    let beside = vec2(0.3, 0.7);
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.0)),
        (Side::Blue, 1, beside),
    ]);
    w.tuning.knockback_distance = 0.0;
    let mut events = Vec::new();
    for step in 0..40 {
        let a = if step == 0 { SHOVE } else { IDLE };
        let b = if step > LANDS { GUARD } else { IDLE };
        let other = Command {
            face: vec2(1.2, 0.0) - beside,
            attack_pressed: step == 12,
            ..IDLE
        };
        let commands = orders([(A, a), (B, b), (c, other)]);
        let mut now = Vec::new();
        w.step(&commands, &mut now);
        events.extend(now.into_iter().map(|e| (step, e)));
    }
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    assert!(hurts(&events).is_empty(), "{events:?}");
    let blocked = steps_of(
        &events,
        |e| matches!(e, Event::Blocked { who, by, .. } if *who == B && *by == c),
    );
    assert_eq!(blocked, [12 + 14]);
}

#[test]
fn pinned_guard_does_not_cover_the_back() {
    let c = FighterId(2);
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.0)),
        (Side::Blue, 1, vec2(2.4, 0.0)),
    ]);
    let mut events = Vec::new();
    for step in 0..40 {
        let a = if step == 0 { SHOVE } else { IDLE };
        // Turns to the one behind as soon as the shove has landed.
        let b = Command {
            face: if step > LANDS { Vec2::X } else { Vec2::ZERO },
            ..GUARD
        };
        let behind = Command {
            face: Vec2::NEG_X,
            attack_pressed: step == 12,
            ..IDLE
        };
        w.step(&orders([(A, a), (B, b), (c, behind)]), &mut events);
    }
    assert!(
        events.iter().any(|e| matches!(e, Event::Pinned { .. })),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Hurt { who: B, by, .. } if *by == c)),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(e, Event::Blocked { .. })),
        "{events:?}"
    );
}

#[test]
fn cannot_be_pinned_again_at_once() {
    let mut w = unmoved_duel();
    // The pin ends `pin_steps` after it lands, and the second shove lands 10 after that.
    let again = LANDS + u32::from(w.tuning.pin_steps);
    let events = play(&mut w, again + LANDS + 5, |s| {
        (if s == 0 || s == again { SHOVE } else { IDLE }, IDLE)
    });
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    let resisted = steps_of(
        &events,
        |e| matches!(e, Event::ShoveResisted { who, by } if *who == B && *by == A),
    );
    assert_eq!(resisted, [again + LANDS]);
}

#[test]
fn dodge_avoids_a_shove() {
    let mut w = duel();
    // Toward the shover, so it stays in reach.
    let dodge = Command {
        mv: Vec2::NEG_X,
        ..DODGE
    };
    let events = a_shoves(
        &mut w,
        LANDS + 3,
        |s| {
            if s == LANDS - 4 { dodge } else { IDLE }
        },
    );
    assert!(pins(&events).is_empty(), "{events:?}");
    let dodged = steps_of(
        &events,
        |e| matches!(e, Event::Dodged { who, .. } if *who == B),
    );
    assert_eq!(dodged, [LANDS]);
}

/// The first pin ends at step 70, and the rest after it lasts `pin_immune_steps`, 90.
#[test]
fn can_be_pinned_again_only_once_the_rest_is_over() {
    for (again, pinned) in [(149, false), (150, true)] {
        let mut w = unmoved_duel();
        let events = play(&mut w, again + LANDS + 1, |s| {
            (if s == 0 || s == again { SHOVE } else { IDLE }, IDLE)
        });
        let landed: Vec<_> = pins(&events).iter().map(|p| p.0).collect();
        let expected = if pinned {
            vec![LANDS, again + LANDS]
        } else {
            vec![LANDS]
        };
        assert_eq!(landed, expected, "second shove on step {again}");
    }
}

/// A dodge already past its safe part, and another waiting its turn.
#[test]
fn a_pin_stops_a_dodge_and_forgets_the_next() {
    let mut w = duel();
    let dodge = Command {
        mv: Vec2::NEG_X,
        ..DODGE
    };
    let events = a_shoves(&mut w, LANDS + 1, |s| {
        if s == 1 || s == LANDS - 1 {
            dodge
        } else {
            IDLE
        }
    });
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    for step in 0..20 {
        let b = &w.fighters[1];
        assert!(
            !matches!(b.stance, Stance::Dodging { .. }),
            "{step} steps after the pin: {:?}",
            b.stance
        );
        play(&mut w, 1, |_| (IDLE, IDLE));
    }
}

#[test]
fn a_fall_ends_the_pin() {
    let c = FighterId(2);
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.0)),
        (Side::Blue, 1, vec2(2.4, 0.0)),
    ]);
    w.fighters[1].health = 1.0;
    // Turning round to face B takes a few steps.
    let turned = Command {
        face: Vec2::NEG_X,
        ..IDLE
    };
    let behind = Command {
        face: Vec2::NEG_X,
        ..CLICK
    };
    for step in 0..40 {
        let a = if step == 0 { SHOVE } else { IDLE };
        let other = if step == 15 { behind } else { turned };
        w.step(&orders([(A, a), (c, other)]), &mut Vec::new());
    }
    assert_eq!(w.fighters[1].stance, Stance::Down);
    assert_eq!(w.fighters[1].pinned_left, 0);
}

/// The blow and the shove land on the same step.
#[test]
fn a_shove_does_not_pin_one_felled_on_that_step() {
    let mut w = world_of(&[
        (Side::Blue, 1, Vec2::ZERO),
        (Side::Red, 1, vec2(1.2, 0.0)),
        (Side::Blue, 1, vec2(2.4, 0.0)),
    ]);
    w.fighters[1].health = 1.0;
    // Turning round to face B takes a few steps.
    let turned = Command {
        face: Vec2::NEG_X,
        ..IDLE
    };
    let behind = Command {
        face: Vec2::NEG_X,
        ..CLICK
    };
    let mut events = Vec::new();
    for step in 0..40 {
        let a = if step == 19 { SHOVE } else { IDLE };
        let other = if step == 15 { behind } else { turned };
        w.step(&orders([(A, a), (FighterId(2), other)]), &mut events);
    }
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Fell { who: B, .. })),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(e, Event::Pinned { .. })),
        "{events:?}"
    );
}

#[test]
fn a_shove_pressed_while_busy_is_remembered() {
    let mut w = duel();
    // The quick ends on step 33, so a press on step 25 is still held then.
    let events = play(&mut w, 40, |s| {
        let a = match s {
            0 => CLICK,
            25 => SHOVE,
            _ => IDLE,
        };
        (a, IDLE)
    });
    assert_eq!(
        windups(&events, A),
        [(0, AttackKind::Quick), (33, AttackKind::Shove)]
    );
}

#[test]
fn a_shove_knocks_its_target_back_by_the_tuned_distance() {
    let mut w = duel();
    let steps = u32::from(w.tuning.knockback_steps);
    let back = w.tuning.knockback_distance;
    let events = a_shoves(&mut w, LANDS + 1, |_| IDLE);
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    play(&mut w, steps, |_| (IDLE, IDLE));
    let pos = w.fighters[1].pos;
    assert!(pos.distance(vec2(1.2 + back, 0.0)) < 1e-3, "{pos}");
    play(&mut w, 10, |_| (IDLE, IDLE));
    assert_eq!(w.fighters[1].pos, pos, "it went on sliding");
    assert_eq!(w.fighters[0].pos, Vec2::ZERO);
}

#[test]
fn a_shove_knocks_back_a_guarding_target() {
    let mut w = duel();
    let steps = u32::from(w.tuning.knockback_steps);
    let back = w.tuning.knockback_distance;
    let events = a_shoves(&mut w, LANDS + 1, |_| GUARD);
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    play(&mut w, steps, |_| (IDLE, GUARD));
    assert_eq!(w.fighters[1].stance, Stance::Guarding);
    let pos = w.fighters[1].pos;
    assert!(pos.distance(vec2(1.2 + back, 0.0)) < 1e-3, "{pos}");
}

/// Off the line the shover faces, the knock follows the line between the two.
#[test]
fn a_shove_knocks_straight_away_from_the_shover() {
    let start = vec2(1.1, 0.5);
    let mut w = world_of(&[(Side::Blue, 1, Vec2::ZERO), (Side::Red, 1, start)]);
    w.fighters[0].facing = Vec2::X;
    let steps = u32::from(w.tuning.knockback_steps);
    let back = w.tuning.knockback_distance;
    let events = a_shoves(&mut w, LANDS + 1, |_| IDLE);
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    play(&mut w, steps, |_| (IDLE, IDLE));
    assert_eq!(w.fighters[0].facing, Vec2::X);
    let pos = w.fighters[1].pos;
    let expected = start + start.normalize() * back;
    assert!(pos.distance(expected) < 1e-3, "{pos}, not {expected}");
}

/// A longer step than a body's radius could jump past whoever stands behind.
#[test]
fn a_hurried_knock_takes_as_many_steps_as_it_needs() {
    let mut w = duel();
    w.tuning.knockback_distance = 5.0;
    w.tuning.knockback_steps = 1;
    let radius = w.tuning.body_radius;
    let events = a_shoves(&mut w, LANDS + 1, |_| IDLE);
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    for step in 0..60 {
        let before = w.fighters[1].pos;
        play(&mut w, 1, |_| (IDLE, IDLE));
        let moved = w.fighters[1].pos.distance(before);
        assert!(moved <= radius, "{moved} m on step {step}");
    }
    let pos = w.fighters[1].pos;
    assert!(pos.distance(vec2(6.2, 0.0)) < 1e-3, "{pos}");
}

#[test]
fn the_shover_can_strike_its_own_pin() {
    let mut w = duel();
    let mut events = Vec::new();
    for _ in 0..90 {
        // Shoves, then walks after them and clicks as soon as it is free and in reach.
        let (me, them) = (&w.fighters[0], &w.fighters[1]);
        let gap = them.pos - me.pos;
        let reach = w.tuning.quick.reach + w.tuning.body_radius - 0.1;
        let command = Command {
            mv: if gap.length() > reach {
                Vec2::X
            } else {
                Vec2::ZERO
            },
            attack_pressed: w.tick > LANDS && me.stance == Stance::Ready && gap.length() <= reach,
            shove_pressed: w.tick == 0,
            ..IDLE
        };
        let step = w.tick;
        let commands = orders([(A, command), (B, IDLE)]);
        let mut now = Vec::new();
        w.step(&commands, &mut now);
        events.extend(now.into_iter().map(|e| (step, e)));
    }
    assert_eq!(pins(&events), [(LANDS, B, A)]);
    let first = hurts(&events).first().map(|h| h.0);
    let pin_ends = LANDS + u32::from(w.tuning.pin_steps);
    assert!(
        first.is_some_and(|at| at < pin_ends),
        "{first:?}, {pin_ends}"
    );
}

#[test]
fn a_knocked_fighter_is_not_seen_as_moving() {
    let mut w = duel();
    a_shoves(&mut w, LANDS + 3, |_| IDLE);
    assert!(w.fighters[1].pos.x > 1.2, "{}", w.fighters[1].pos);
    assert_eq!(w.seen(B, 0).map(|s| s.vel), Some(Vec2::ZERO));
}

#[test]
fn a_knock_that_outlasts_its_pin_is_still_not_seen_as_moving() {
    let mut w = duel();
    w.tuning.pin_steps = 5;
    a_shoves(&mut w, LANDS + 8, |_| IDLE);
    let b = &w.fighters[1];
    assert!(b.pinned_left == 0 && b.knock_left > 0, "{b:?}");
    assert_eq!(w.seen(B, 0).map(|s| s.vel), Some(Vec2::ZERO));
    // Through the last step of the knock, which leaves none still to come.
    while w.fighters[1].knock_left > 0 {
        let before = w.fighters[1].pos;
        play(&mut w, 1, |_| (IDLE, IDLE));
        let b = &w.fighters[1];
        assert_ne!(b.pos, before, "{b:?}");
        assert_eq!(w.seen(B, 0).map(|s| s.vel), Some(Vec2::ZERO), "{b:?}");
    }
}

#[test]
fn a_fall_stops_the_knock() {
    let mut w = duel();
    a_shoves(&mut w, LANDS + 3, |_| IDLE);
    let pos = w.fighters[1].pos;
    w.fighters[1].stance = Stance::Down;
    play(&mut w, 5, |_| (IDLE, IDLE));
    assert_eq!(w.fighters[1].pos, pos);
}

// M5 ground rules: breath. The tuning here switches the three rules on
// explicitly, so these tests mean the same before and after the shipped
// tuning turns them on.
fn breath_tuning() -> Tuning {
    Tuning {
        blocked_quick_stamina: 5.0,
        blocked_heavy_stamina: 12.0,
        backward_speed_share: 0.5,
        recovery_max_speed_share: 0.7,
        ..Tuning::default()
    }
}

fn breath_duel(distance: f32) -> World {
    let mut w = duel_of(1, 1, distance);
    w.tuning = breath_tuning();
    w
}

#[test]
fn a_blocked_blow_costs_breath_by_its_kind() {
    // Quick: 5 stamina, whoever threw it and whoever stopped it.
    let mut w = breath_duel(1.2);
    let events = a_clicks(&mut w, 15, |_| GUARD);
    assert_eq!(w.fighters[1].stamina, 95.0, "blocked quick");
    assert!(
        events.iter().any(|(_, e)| matches!(
            e,
            Event::Blocked { stamina_lost, .. } if (*stamina_lost - 5.0).abs() < 1e-4
        )),
        "the block event does not say what it cost: {events:?}"
    );
    // Heavy: 12.
    let mut w = breath_duel(1.2);
    play(&mut w, 60, |s| {
        (
            Command {
                attack_pressed: s == 0,
                attack_held: s < 45,
                ..IDLE
            },
            GUARD,
        )
    });
    assert_eq!(w.fighters[1].stamina, 88.0, "blocked heavy");
}

#[test]
fn a_block_the_blocker_cannot_pay_for_breaks_the_guard() {
    let mut w = breath_duel(1.2);
    w.fighters[1].stamina = 4.0;
    w.fighters[1].since_stamina_use = 0;
    let events = a_clicks(&mut w, 15, |_| GUARD);
    assert_eq!(w.fighters[1].stamina, 0.0);
    assert!(
        matches!(w.fighters[1].stance, Stance::Broken { .. }),
        "guard points remained but breath ran out: {:?}",
        w.fighters[1].stance
    );
    assert!(
        events
            .iter()
            .any(|(_, e)| matches!(e, Event::GuardBroke { who: B, .. })),
        "{events:?}"
    );
}

#[test]
fn walking_backwards_is_half_speed_and_sideways_is_not() {
    let moved = |mv: Vec2| {
        let mut w = breath_duel(10.0);
        let walk = Command {
            mv,
            face: Vec2::X,
            ..IDLE
        };
        play(&mut w, 60, |_| (walk, IDLE));
        w.fighters[0].pos
    };
    // Facing +x for a second at warrior pace 4.0 (was 3.0): forward
    // 4 m, back 2 m, sideways 4 m. The back diagonal is slower
    // overall but stays on its line: scaling only the backward part
    // bent it sideways, so pressing straight up drifted up-left
    // whenever the facing was diagonal (Mitchell, Jan 2).
    assert!((moved(Vec2::X).x - 4.0).abs() < 0.01);
    assert!((moved(Vec2::NEG_X).x + 2.0).abs() < 0.01);
    assert!((moved(Vec2::Y).y - 4.0).abs() < 0.01);
    let diagonal = moved(vec2(-1.0, 1.0).normalize());
    assert!(
        (diagonal.x + diagonal.y).abs() < 0.01 && diagonal.length() < 4.0,
        "back diagonal stays on its line, slower: {diagonal:?}"
    );
    // Straight up while facing down-left: up, not up-left.
    let mut w = breath_duel(10.0);
    let walk = Command {
        mv: Vec2::Y,
        face: vec2(-1.0, -1.0),
        ..IDLE
    };
    play(&mut w, 60, |_| (walk, IDLE));
    assert!(
        w.fighters[0].pos.x.abs() < 0.01 && w.fighters[0].pos.y > 2.0,
        "straight up went {:?}",
        w.fighters[0].pos
    );
    // With the guard up too: guard pace backwards is half of guard
    // pace (1.5 scaled by warrior pace 4.0 over the 3.0 baseline is
    // 2.0, half of that is 1.0).
    let mut w = breath_duel(10.0);
    let walk = Command {
        mv: Vec2::NEG_X,
        face: Vec2::X,
        guard: true,
        ..IDLE
    };
    play(&mut w, 60, |_| (walk, IDLE));
    assert!(
        (w.fighters[0].pos.x + 1.0).abs() < 0.01,
        "guarding backwards {}",
        w.fighters[0].pos.x
    );
}

#[test]
fn no_breath_comes_back_while_moving_fast() {
    // Walking at full pace (4 m/s, over 70% of own walk speed): neither
    // stamina nor guard returns, however long since they were spent.
    let mut w = breath_duel(30.0);
    w.fighters[0].stamina = 10.0;
    w.fighters[0].guard = 10.0;
    let walk = Command {
        mv: Vec2::X,
        face: Vec2::X,
        ..IDLE
    };
    play(&mut w, 120, |_| (walk, IDLE));
    assert_eq!(w.fighters[0].stamina, 10.0, "stamina returned at a walk");
    assert_eq!(w.fighters[0].guard, 10.0, "guard returned at a walk");
    // Stepping straight backwards is slow enough: both return.
    let back = Command {
        mv: Vec2::NEG_X,
        face: Vec2::X,
        ..IDLE
    };
    play(&mut w, 60, |_| (back, IDLE));
    assert!(w.fighters[0].stamina > 10.0, "no breath backing off");
    assert!(w.fighters[0].guard > 10.0, "no guard backing off");
    // Standing still returns both, as before.
    let (stamina, guard) = (w.fighters[0].stamina, w.fighters[0].guard);
    play(&mut w, 60, |_| (IDLE, IDLE));
    assert!(w.fighters[0].stamina > stamina && w.fighters[0].guard > guard);
}

#[test]
fn kiting_with_a_bow_spends_breath_and_winds_down() {
    // Mitchell, Jan 2: kiting helps a little, it is not forever.
    // A bow carrier backing away facing the enemy pays stamina for
    // the retreat and gets none back while doing it, so the arc and
    // dodge budget runs down; winded, the retreat itself slows and
    // a pursuer closes. Melee backing off to breathe is untouched.
    let back = Command {
        mv: Vec2::NEG_X,
        face: Vec2::X,
        ..IDLE
    };
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Archer, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(30.0, 0.0)),
    ]);
    let fresh = w.fighters[0].stamina;
    play(&mut w, 60, |_| (back, IDLE));
    assert!(
        w.fighters[0].stamina < fresh - 4.0,
        "a second of kiting cost no breath: {} of {fresh}",
        w.fighters[0].stamina
    );
    let fresh_distance = -w.fighters[0].pos.x;
    assert!(fresh_distance > 0.5, "kiting still buys ground");

    // Winded: same retreat, about half the ground.
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Archer, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(30.0, 0.0)),
    ]);
    w.fighters[0].stamina = 0.0;
    play(&mut w, 60, |_| (back, IDLE));
    assert!(
        -w.fighters[0].pos.x < fresh_distance * 0.65,
        "winded retreat {} vs fresh {fresh_distance}",
        -w.fighters[0].pos.x
    );
    assert_eq!(w.fighters[0].stamina, 0.0, "no breath back while kiting");

    // A warrior backing off still breathes: the melee loop stands.
    let mut w = breath_duel(30.0);
    w.fighters[0].stamina = 50.0;
    play(&mut w, 60, |_| (back, IDLE));
    assert!(w.fighters[0].stamina > 50.0, "melee breath loop broke");
}

// ---- M6 part 3: player verbs -------------------------------------------
// Verbs are shared primitives gated by kit properties (a heavy blade, an
// arrow-stopping guard, a bow), never by class name, and priced in
// stamina and cooldown from `VerbTuning` data. `apply_verb` is what a
// command carrying a `Verb` resolves to; `advance_verbs` runs once a
// step before new verbs are applied, as the world wiring will.

fn verb_world(fighters: &[(Side, TroopKind, Vec2)]) -> World {
    let spawns = fighters
        .iter()
        .map(|&(side, troop, pos)| Spawn {
            side,
            level: 1,
            ai_skill: 0.5,
            pos,
            stands: false,
            troop,
            order: None,
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
        })
        .collect();
    let scenario = Scenario {
        name: "verbs".to_owned(),
        spawns,
        player: None,
        stalemate_draw: true,
        line_fight: false,
        objective: Default::default(),
        battlefield: None,
    };
    World::new(&scenario, Tuning::default(), 1)
}

fn states(w: &World) -> Vec<VerbState> {
    vec![VerbState::default(); w.fighters.len()]
}

fn fire(
    w: &mut World,
    st: &mut [VerbState],
    who: FighterId,
    verb: Verb,
    verbs: &VerbTuning,
    events: &mut Vec<Event>,
) -> Result<(), VerbRefusal> {
    let tuning = Tuning::default();
    apply_verb(&mut w.fighters, st, who, verb, &tuning, verbs, events)
}

fn advance(w: &mut World, st: &mut [VerbState], verbs: &VerbTuning, events: &mut Vec<Event>) {
    let tuning = Tuning::default();
    advance_verbs(&mut w.fighters, st, &tuning, verbs, None, events);
}

#[test]
fn dash_strike_closes_and_strikes_for_exactly_its_stamina_row() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Warrior, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(4.0, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert_eq!(w.fighters[0].stamina, 100.0 - verbs.dash_stamina);
    for _ in 0..verbs.dash_steps {
        advance(&mut w, &mut st, &verbs, &mut events);
    }
    // It stopped on arrival in reach instead of dashing through the target.
    assert!(
        w.fighters[0].pos.x > 1.9 && w.fighters[0].pos.x < 2.3,
        "{}",
        w.fighters[0].pos
    );
    assert_eq!(w.fighters[1].health, 75.0, "derived quick damage, whole");
    assert!(events.iter().any(
        |e| matches!(e, Event::Hurt { who: B, amount, .. } if (*amount - 25.0).abs() < 0.001)
    ));
}

#[test]
fn dash_with_no_one_to_strike_travels_its_row_distance_scaled_by_walk() {
    // A shield has a heavy blade too, so the primitive is hers as well;
    // her slower walk shortens it by the stat ratio, not by class code.
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Shield, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(30.0, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike {
            dir: vec2(2.0, 0.0),
        },
        &verbs,
        &mut events,
    )
    .unwrap();
    for _ in 0..verbs.dash_steps {
        advance(&mut w, &mut st, &verbs, &mut events);
    }
    let want = verbs.dash_distance * Tuning::default().classes.shield.walk_speed / 3.0;
    assert!(
        (w.fighters[0].pos.x - want).abs() < 0.001,
        "{} vs {want}",
        w.fighters[0].pos.x
    );
    assert_eq!(w.fighters[1].health, 100.0);
}

#[test]
fn dash_short_of_stamina_fails_cleanly_with_no_partial_move() {
    let mut w = duel_of(1, 1, 6.0);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    w.fighters[0].stamina = verbs.dash_stamina - 0.1;
    let mut events = Vec::new();
    let refused = fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    );
    assert_eq!(refused, Err(VerbRefusal::Tired));
    assert_eq!(w.fighters[0].pos, Vec2::ZERO);
    assert_eq!(w.fighters[0].stamina, verbs.dash_stamina - 0.1);
    assert_eq!(w.fighters[0].stance, Stance::Ready);
    // No cooldown was spent on the refusal: with breath back it fires.
    w.fighters[0].stamina = 100.0;
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
}

#[test]
fn dash_cannot_fire_during_its_cooldown_and_can_on_the_first_tick_after() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Warrior, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(30.0, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning {
        dash_cooldown_steps: 30,
        ..VerbTuning::default()
    };
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    for _ in 0..29 {
        advance(&mut w, &mut st, &verbs, &mut events);
        w.step(&[IDLE, IDLE], &mut events);
    }
    let refused = fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    );
    assert_eq!(refused, Err(VerbRefusal::OnCooldown { left: 1 }));
    advance(&mut w, &mut st, &verbs, &mut events);
    w.step(&[IDLE, IDLE], &mut events);
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
}

#[test]
fn a_stagger_interrupts_the_dash_before_it_strikes() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Warrior, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(3.0, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning {
        dash_cooldown_steps: 0,
        ..VerbTuning::default()
    };
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    advance(&mut w, &mut st, &verbs, &mut events);
    let stopped_at = w.fighters[0].pos;
    w.fighters[0].stance = Stance::Staggered { left: 12 };
    for _ in 0..verbs.dash_steps {
        advance(&mut w, &mut st, &verbs, &mut events);
    }
    assert_eq!(w.fighters[0].pos, stopped_at);
    assert_eq!(w.fighters[1].health, 100.0);
}

#[test]
fn brace_pulse_retimes_a_held_guard_for_exactly_its_row() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Shield, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(6.0, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    w.fighters[0].stance = Stance::Guarding;
    w.fighters[0].guard_age = 100;
    let mut events = Vec::new();
    fire(&mut w, &mut st, A, Verb::BracePulse, &verbs, &mut events).unwrap();
    assert_eq!(w.fighters[0].stamina, 100.0 - verbs.brace_stamina);
    assert_eq!(w.fighters[0].stance, Stance::Guarding);
    assert_eq!(w.fighters[0].guard_age, 0, "the pulse is the timing");
    let refused = fire(&mut w, &mut st, A, Verb::BracePulse, &verbs, &mut events);
    assert_eq!(
        refused,
        Err(VerbRefusal::OnCooldown {
            left: verbs.brace_cooldown_steps
        })
    );
}

#[test]
fn brace_inside_its_window_resists_a_lane_shove_and_outside_it_does_not() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Shield, Vec2::ZERO),
        (Side::Red, TroopKind::Shield, vec2(1.2, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning {
        lane_cooldown_steps: 0,
        ..VerbTuning::default()
    };
    w.fighters[1].facing = Vec2::NEG_X;
    let mut events = Vec::new();
    fire(&mut w, &mut st, B, Verb::BracePulse, &verbs, &mut events).unwrap();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::LaneShove { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert_eq!(
        w.fighters[1].pos,
        vec2(1.2, 0.0),
        "braced: the lane does not move"
    );
    assert_eq!(w.fighters[1].pinned_left, 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ShoveResisted { who: B, by: A }))
    );
    for _ in 0..verbs.brace_window_steps {
        advance(&mut w, &mut st, &verbs, &mut events);
    }
    w.fighters[0].stance = Stance::Ready;
    w.fighters[0].stamina = 100.0;
    events.clear();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::LaneShove { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert!(
        w.fighters[1].pinned_left > 0,
        "window over: the shove takes"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Pinned { who: B, by: A }))
    );
}

#[test]
fn lane_shove_displaces_by_its_row_distance_for_exactly_its_row() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Shield, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(1.2, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::LaneShove { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert_eq!(w.fighters[0].stamina, 100.0 - verbs.lane_stamina);
    assert_eq!(w.fighters[1].pinned_left, Tuning::default().pin_steps);
    for _ in 0..20 {
        w.step(&[IDLE, IDLE], &mut events);
    }
    let want = 1.2 + verbs.lane_distance;
    assert!(
        (w.fighters[1].pos.x - want).abs() < 0.001,
        "{} vs {want}",
        w.fighters[1].pos.x
    );
}

#[test]
fn lane_shove_respects_pin_immunity_and_caps_its_targets() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Shield, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(1.0, 0.8)),
        (Side::Red, TroopKind::Warrior, vec2(1.0, -0.8)),
        (Side::Red, TroopKind::Warrior, vec2(1.3, 0.0)),
        (Side::Red, TroopKind::Warrior, vec2(1.2, 0.45)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::LaneShove { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    let pinned = events
        .iter()
        .filter(|e| matches!(e, Event::Pinned { .. }))
        .count();
    assert_eq!(pinned, usize::from(verbs.lane_max_targets));

    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Shield, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(1.2, 0.0)),
    ]);
    let mut st = states(&w);
    w.fighters[1].pin_immune_left = 10;
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::LaneShove { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert_eq!(w.fighters[1].pos, vec2(1.2, 0.0));
    assert_eq!(w.fighters[1].pinned_left, 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ShoveResisted { who: B, by: A }))
    );
    // The whiff into immunity still cost the row: commitment, not a probe.
    assert_eq!(w.fighters[0].stamina, 100.0 - verbs.lane_stamina);
}

#[test]
fn verbs_refuse_the_wrong_kit_without_cost() {
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Archer, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(6.0, 0.0)),
    ]);
    let mut st = states(&w);
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    for (who, verb) in [
        (A, Verb::DashStrike { dir: Vec2::X }),
        (A, Verb::BracePulse),
        (A, Verb::LaneShove { dir: Vec2::X }),
        (B, Verb::BracePulse),
        (B, Verb::LaneShove { dir: Vec2::X }),
        (
            B,
            Verb::PersonalShot {
                target: Some(A),
                arcing: false,
            },
        ),
    ] {
        assert_eq!(
            fire(&mut w, &mut st, who, verb, &verbs, &mut events),
            Err(VerbRefusal::WrongKit),
            "{verb:?}"
        );
    }
    assert_eq!(w.fighters[0].stamina, w.fighters[0].stats.max_stamina);
    assert_eq!(w.fighters[1].stamina, 100.0);
}

#[test]
fn verb_rows_are_data_a_tweak_moves_cost_and_distance() {
    let verbs = VerbTuning {
        dash_stamina: 5.0,
        dash_distance: 1.4,
        dash_steps: 7,
        ..VerbTuning::default()
    };
    let mut w = verb_world(&[
        (Side::Blue, TroopKind::Warrior, Vec2::ZERO),
        (Side::Red, TroopKind::Warrior, vec2(30.0, 0.0)),
    ]);
    let mut st = states(&w);
    let mut events = Vec::new();
    fire(
        &mut w,
        &mut st,
        A,
        Verb::DashStrike { dir: Vec2::X },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert_eq!(w.fighters[0].stamina, 95.0);
    for _ in 0..verbs.dash_steps {
        advance(&mut w, &mut st, &verbs, &mut events);
    }
    // The dash row is scaled by the dasher's walk speed over the
    // 3.0 baseline: a warrior at pace 4.0 travels 1.4 * 4/3.
    assert!(
        (w.fighters[0].pos.x - 1.4 * 4.0 / 3.0).abs() < 0.001,
        "{}",
        w.fighters[0].pos.x
    );
    // The rows round-trip as data and refuse nonsense by name.
    let text = ron::to_string(&verbs).unwrap();
    assert_eq!(ron::from_str::<VerbTuning>(&text).unwrap(), verbs);
    let bad = VerbTuning {
        dash_distance: -1.0,
        ..verbs
    };
    assert!(bad.validate().unwrap_err().contains("dash_distance"));
}

fn personal_world() -> (World, Vec<VerbState>) {
    // Archer, a shield in the lane, the named target behind her.
    let w = verb_world(&[
        (Side::Blue, TroopKind::Archer, Vec2::ZERO),
        (Side::Red, TroopKind::Shield, vec2(10.0, 0.0)),
        (Side::Red, TroopKind::Warrior, vec2(20.0, 0.0)),
    ]);
    let st = states(&w);
    (w, st)
}

fn loose_personal(w: &mut World, st: &mut [VerbState], hold: u32) -> Vec<Event> {
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    for step in 0..hold + 120 {
        advance(w, st, &verbs, &mut events);
        let archer = Command {
            face: Vec2::X,
            shoot_held: step < hold,
            ..IDLE
        };
        let shield = Command {
            face: Vec2::NEG_X,
            guard: true,
            ..IDLE
        };
        w.step(&[archer, shield, IDLE], &mut events);
    }
    events
}

#[test]
fn a_personal_flat_shot_is_stopped_by_the_shield_in_the_lane() {
    let (mut w, mut st) = personal_world();
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    let target = FighterId(2);
    fire(
        &mut w,
        &mut st,
        A,
        Verb::PersonalShot {
            target: Some(target),
            arcing: false,
        },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert!(matches!(
        w.fighters[0].stance,
        Stance::Drawing { arcing: false, .. }
    ));
    let events = loose_personal(&mut w, &mut st, 80);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Shot {
            who: A,
            arcing: false
        }
    )));
    assert_eq!(w.fighters[2].health, 100.0, "the named target is untouched");
    assert_eq!(
        w.fighters[1].health, 100.0,
        "the shield took it on the guard"
    );
    assert!(w.fighters[1].guard < 150.0);
    assert_eq!(
        w.fighters[0].arrows_left, 19,
        "same ammo rules as any archer"
    );
}

#[test]
fn a_personal_arcing_shot_clears_the_shield_and_lands_on_the_named_target() {
    let (mut w, mut st) = personal_world();
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    let target = FighterId(2);
    fire(
        &mut w,
        &mut st,
        A,
        Verb::PersonalShot {
            target: Some(target),
            arcing: true,
        },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert!(
        matches!(w.fighters[0].stance, Stance::Drawing { arcing: true, aim, .. } if aim == vec2(20.0, 0.0))
    );
    let events = loose_personal(&mut w, &mut st, 110);
    assert!(events.iter().any(|e| matches!(
        e,
        Event::Shot {
            who: A,
            arcing: true
        }
    )));
    assert_eq!(w.fighters[1].health, 100.0);
    assert_eq!(w.fighters[1].guard, 150.0, "the arc never asked the shield");
    assert!(
        w.fighters[2].health < 100.0,
        "landed on the named target: {}",
        w.fighters[2].health
    );
}

#[test]
fn a_personal_shot_tracks_its_target_and_can_be_reaimed_mid_draw() {
    let (mut w, mut st) = personal_world();
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    let target = FighterId(2);
    fire(
        &mut w,
        &mut st,
        A,
        Verb::PersonalShot {
            target: Some(target),
            arcing: true,
        },
        &verbs,
        &mut events,
    )
    .unwrap();
    w.fighters[2].pos = vec2(18.0, 6.0);
    advance(&mut w, &mut st, &verbs, &mut events);
    assert!(matches!(w.fighters[0].stance, Stance::Drawing { aim, .. } if aim == vec2(18.0, 6.0)));
    // Re-aim flat at the shield without restarting the draw.
    let drawn_before = match w.fighters[0].stance {
        Stance::Drawing { drawn, .. } => drawn,
        s => panic!("{s:?}"),
    };
    fire(
        &mut w,
        &mut st,
        A,
        Verb::PersonalShot {
            target: Some(B),
            arcing: false,
        },
        &verbs,
        &mut events,
    )
    .unwrap();
    assert!(
        matches!(w.fighters[0].stance, Stance::Drawing { arcing: false, drawn, .. } if drawn == drawn_before)
    );
    assert!(w.fighters[0].facing.x > 0.99);
}

#[test]
fn a_personal_shot_refuses_friends_the_fallen_and_an_empty_quiver() {
    let (mut w, mut st) = personal_world();
    let verbs = VerbTuning::default();
    let mut events = Vec::new();
    let friend = Verb::PersonalShot {
        target: Some(A),
        arcing: false,
    };
    assert_eq!(
        fire(&mut w, &mut st, A, friend, &verbs, &mut events),
        Err(VerbRefusal::BadTarget)
    );
    w.fighters[2].stance = Stance::Down;
    let fallen = Verb::PersonalShot {
        target: Some(FighterId(2)),
        arcing: true,
    };
    assert_eq!(
        fire(&mut w, &mut st, A, fallen, &verbs, &mut events),
        Err(VerbRefusal::BadTarget)
    );
    w.fighters[2].stance = Stance::Ready;
    w.fighters[0].arrows_left = 0;
    let empty = Verb::PersonalShot {
        target: Some(FighterId(2)),
        arcing: false,
    };
    assert_eq!(
        fire(&mut w, &mut st, A, empty, &verbs, &mut events),
        Err(VerbRefusal::NoShot)
    );
    w.fighters[0].arrows_left = 5;
    w.fighters[0].shot_left = 10;
    assert_eq!(
        fire(&mut w, &mut st, A, empty, &verbs, &mut events),
        Err(VerbRefusal::NoShot)
    );
    assert_eq!(
        w.fighters[0].stance,
        Stance::Ready,
        "no refusal started a draw"
    );
}
