use sim::driver::Driver;
use sim::fighter::{AttackKind, Side};
use sim::scenario::by_name;
use sim::scenario_file::ScenarioFile;

use super::narrate::{blow, ended};
use super::replay::{Change, Step, drops, nothing_because, owner, replay};
use super::*;
use crate::session::Session;

/// An empty folder of this test's own.
fn folder(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("warband-log-{test}-{}", std::process::id()));
    if path.exists() {
        std::fs::remove_dir_all(&path).unwrap();
    }
    path
}

#[test]
fn a_name_no_file_can_bear_still_gets_a_log() {
    let folder = folder("odd-name");
    let long = "x".repeat(300);
    for name in ["a/b", long.as_str()] {
        let made = create(&folder, name, 1);
        assert!(made.is_ok(), "{made:?}");
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

/// Records `steps` steps of a duel against its opponent. `change` may alter
/// the numbers before a step, and `play` says what the person does in it.
fn record(
    book: &mut LogBook,
    steps: u32,
    change: impl Fn(u32, &mut Tuning),
    play: impl Fn(u32) -> Command,
) -> World {
    let scenario = by_name("duel").unwrap();
    let mut world = World::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&world, 7);
    driver.possessed = Some(FighterId(0));
    book.begin(&scenario, 7, &world.tuning);
    for step in 0..steps {
        change(step, &mut world.tuning);
        let command = play(step);
        let possessed = driver.possessed;
        let mut events = Vec::new();
        driver.step(&mut world, command, &mut events);
        book.step(&world, possessed, command, &events);
    }
    world
}

/// A recruit of `champion-v-ten` who walks at the champion until they
/// fall, and then stands. Returns the world, and who woke.
fn fall_and_wake(book: &mut LogBook, seed: u64) -> (World, Option<FighterId>) {
    let scenario = by_name("champion-v-ten").unwrap();
    let mut session = Session::new(scenario, Tuning::default(), seed);
    let (mut world, mut driver) = session.restart();
    session.possess_next(&world, &mut driver);
    book.begin(&session.scenario, seed, &world.tuning);
    let mut woke = None;
    while !world.is_over() && world.tick < 6_000 {
        let possessed = driver.possessed;
        let mut command = Command::default();
        if let (None, Some(FighterId(1))) = (woke, possessed) {
            let to = world.fighters[0].pos - world.fighters[1].pos;
            (command.mv, command.face) = (to.normalize_or_zero(), to);
        }
        let mut events = Vec::new();
        driver.step(&mut world, command, &mut events);
        book.step(&world, possessed, command, &events);
        if session.after_step(&world, &mut driver) {
            woke = driver.possessed;
        }
    }
    (world, woke)
}

#[test]
fn a_fight_with_a_wake_replays_to_the_same_state() {
    // Ten recruits, not twenty, since the win-rate retune: the
    // champion wins some seeds outright and, left facing only the
    // standing person, stalls others. Scout for a fight the
    // recruits win after a wake, as the pin test below scouts.
    let seed = (1..=40)
        .find(|&seed| {
            let mut scout = LogBook::new(None);
            let (world, woke) = fall_and_wake(&mut scout, seed);
            woke.is_some() && world.winner() == Some(Side::Red)
        })
        .expect("no seed the recruits win after a wake");
    let folder = folder("wake");
    let mut book = LogBook::new(Some(folder.clone()));
    let (world, woke) = fall_and_wake(&mut book, seed);
    let woke = woke.expect("nobody woke");
    let text = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
    let replayed = replay(&parse(&text).unwrap()).unwrap();
    assert_eq!(replayed.world.state_hash(), world.state_hash());
    assert!(replayed.same, "an event or the end came out differently");
    let account = read(&latest(&folder).unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    let said = format!("you control #{}", woke.0);
    assert!(account.contains(&said), "no `{said}` in {account}");
    assert!(account.contains("Ended: you won"), "{account}");
}

#[test]
fn falling_and_then_tabbing_to_the_enemy_is_not_winning() {
    let world = World::new(&by_name("duel").unwrap(), Tuning::default(), 7);
    let red = world.fighters.get(1);
    for (fell, told) in [
        (None, "you won"),
        // Woke as an ally, or never changed sides.
        (Some(Side::Red), "you won"),
        (Some(Side::Blue), "you fell"),
    ] {
        let said = ended(Some(Why::Over), red, Some(Side::Red), None, fell);
        assert_eq!(said, told, "fell: {fell:?}");
    }
}

/// A click down at step `from` and let go at step `to`.
fn click(step: u32, from: u32, to: u32) -> Command {
    Command {
        attack_pressed: step == from,
        attack_held: step >= from && step < to,
        ..Command::default()
    }
}

/// As `record`, with the attack button reported as the computer would, at
/// each `(step, ms, down)`. Returns the account.
fn account_of(
    test: &str,
    buttons: &[(u32, u64, bool)],
    change: impl Fn(u32, &mut Tuning),
    play: impl Fn(u32) -> Command,
) -> String {
    let folder = folder(test);
    let mut book = LogBook::new(Some(folder.clone()));
    let scenario = by_name("duel").unwrap();
    let mut world = World::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&world, 7);
    driver.possessed = Some(FighterId(0));
    book.begin(&scenario, 7, &world.tuning);
    for step in 0..90 {
        for &(_, ms, down) in buttons.iter().filter(|b| b.0 == step) {
            book.button(ms, step, Button::Attack, Device::Desk, down, false);
        }
        change(step, &mut world.tuning);
        let command = play(step);
        let mut events = Vec::new();
        driver.step(&mut world, command, &mut events);
        book.step(&world, Some(FighterId(0)), command, &events);
    }
    let account = read(&latest(&folder).unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    account
}

/// A quick at step 0, and a second click at step 25 that has to wait until
/// step 33, let go at step `to`.
fn click_while_busy(step: u32, to: u32) -> Command {
    Command {
        attack_pressed: step == 0 || step == 25,
        attack_held: step < 2 || (25..to).contains(&step),
        ..Command::default()
    }
}

#[test]
fn a_remembered_press_says_how_long_the_wind_up_saw_it() {
    let account = account_of(
        "remembered",
        &[(25, 1000, true), (40, 1250, false)],
        |_, _| {},
        |step| click_while_busy(step, 40),
    );
    assert!(
        account.contains(
            "button held 250 ms (15 steps), pressed 8 steps before the wind-up could start \
             and down for 7 steps from its start -> quick, swung"
        ),
        "{account}"
    );
}

#[test]
fn real_time_beyond_the_steps_is_pointed_out() {
    let account = account_of(
        "slowed",
        &[(0, 1000, true), (12, 1400, false)],
        |_, _| {},
        |step| click(step, 0, 12),
    );
    assert!(
        account.contains("400 ms (12 steps; more ms than the steps cover"),
        "{account}"
    );
    assert!(account.contains("The ms are real time"), "{account}");
    assert!(
        account.contains("quick wind-up tell (14 steps)"),
        "{account}"
    );
}

#[test]
fn a_remembered_press_that_could_not_pay_is_told_as_tiredness() {
    let account = account_of(
        "tired",
        &[],
        |_, tuning| tuning.quick.stamina = 60.0,
        |step| click_while_busy(step, 27),
    );
    assert!(
        account.contains("started nothing, you were too tired"),
        "{account}"
    );
}

#[test]
fn a_wind_up_changed_before_the_first_step_is_the_one_told() {
    let account = account_of(
        "retuned",
        &[],
        |_, tuning| tuning.quick.windup = 20,
        |_| Command::default(),
    );
    assert!(
        account.contains("quick wind-up tell (20 steps)"),
        "{account}"
    );
    assert!(account.contains("quick wind-up: 20 steps"), "{account}");
}

#[test]
fn a_fight_that_ends_while_you_watch_is_not_one_you_won() {
    let folder = folder("watched");
    let mut book = LogBook::new(Some(folder.clone()));
    let scenario = by_name("duel").unwrap();
    let mut world = World::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&world, 7);
    driver.possessed = Some(FighterId(0));
    book.begin(&scenario, 7, &world.tuning);
    world.tuning.quick.health_damage = 1000.0;
    world.tuning.heavy.health_damage = 1000.0;
    for _ in 0..6000 {
        let possessed = driver.possessed;
        let mut events = Vec::new();
        driver.step(&mut world, Command::default(), &mut events);
        book.step(&world, possessed, Command::default(), &events);
        driver.possessed = None;
        if world.is_over() {
            break;
        }
    }
    assert!(world.is_over(), "no one fell");
    let account = read(&latest(&folder).unwrap()).unwrap();
    assert!(account.contains("replays exactly"), "{account}");
    assert!(
        account.contains("Ended: one side had no one left"),
        "{account}"
    );
    std::fs::remove_dir_all(folder).unwrap();
}

/// The number the header gives is the one the fight goes by.
#[test]
fn a_click_down_more_than_the_wind_ups_steps_is_the_first_heavy() {
    for (to, told) in [
        (14, "held 14 steps (no release recorded) -> quick"),
        (15, "held 15 steps (no release recorded) -> HEAVY"),
    ] {
        let account = account_of("edge", &[], |_, _| {}, |step| click(step, 0, to));
        assert!(
            account.contains("quick wind-up tell (14 steps)"),
            "{account}"
        );
        assert!(account.contains(told), "{account}");
    }
}

#[test]
fn a_click_on_the_same_step_as_a_dodge_is_not_told_as_busy() {
    let account = account_of(
        "dodged",
        &[],
        |_, _| {},
        |step| Command {
            dodge_pressed: step == 0,
            ..click(step, 0, 2)
        },
    );
    assert!(
        account.contains("started nothing, the dodge pressed on the same step"),
        "{account}"
    );
}

#[test]
fn a_recorded_fight_replays_to_the_same_state() {
    let folder = folder("replay");
    let mut book = LogBook::new(Some(folder.clone()));
    let world = record(
        &mut book,
        600,
        |step, tuning| {
            if step == 200 {
                tuning.walk_speed = 4.5;
                tuning.quick.windup = 20;
            }
        },
        |step| Command {
            mv: [0.3, if step % 100 < 50 { 1.0 } else { -1.0 }].into(),
            face: [1.0, 0.1].into(),
            ..click(step % 90, 5, 9)
        },
    );
    book.end(&world, Why::Quit);
    let text = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
    let lines = parse(&text).unwrap();
    let replayed = replay(&lines).unwrap();
    assert_eq!(
        replayed.world.state_hash(),
        world.state_hash(),
        "the log does not replay to the recorded fight"
    );
    assert!(replayed.same, "an event came out differently");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_click_held_too_long_is_told_as_a_heavy_with_its_time() {
    let folder = folder("heavy");
    let mut book = LogBook::new(Some(folder.clone()));
    let scenario_tuning = Tuning::default();
    let scenario = by_name("duel").unwrap();
    book.begin(&scenario, 7, &scenario_tuning);
    book.button(1000, 0, Button::Attack, Device::Desk, true, false);
    let held = |step| click(step, 0, 20);
    // `record` begins afresh, so the button lines go in around it.
    let world = {
        let mut world = World::new(&scenario, scenario_tuning, 7);
        let mut driver = Driver::new(&world, 7);
        driver.possessed = Some(FighterId(0));
        for step in 0..90 {
            if step == 20 {
                book.button(1333, 20, Button::Attack, Device::Desk, false, false);
            }
            let mut events = Vec::new();
            driver.step(&mut world, held(step), &mut events);
            book.step(&world, Some(FighterId(0)), held(step), &events);
        }
        world
    };
    book.end(&world, Why::Restarted);
    let account = read(&latest(&folder).unwrap()).unwrap();
    let line = "attack: button held 333 ms (20 steps) -> HEAVY, swung: \
                still down when the quick wind-up ended";
    assert!(account.contains(line), "{account}");
    assert!(account.contains("0 quick, 1 heavy"), "{account}");
    assert!(account.contains("replays exactly"), "{account}");
    assert!(account.contains("Ended: restarted"), "{account}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_second_click_that_makes_a_heavy_is_named() {
    let folder = folder("double");
    let mut book = LogBook::new(Some(folder.clone()));
    record(
        &mut book,
        90,
        |_, _| {},
        |step| Command {
            attack_pressed: step == 0 || step == 10,
            attack_held: step < 3 || (10..20).contains(&step),
            ..Command::default()
        },
    );
    let account = read(&latest(&folder).unwrap()).unwrap();
    assert!(account.contains("a later click was down"), "{account}");
    assert!(!account.contains("started nothing"), "{account}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_quick_click_is_told_as_a_quick_and_a_cut_off_log_still_reads() {
    let folder = folder("quick");
    let mut book = LogBook::new(Some(folder.clone()));
    record(&mut book, 90, |_, _| {}, |step| click(step, 0, 4));
    let path = latest(&folder).unwrap();
    // The program stopped in the middle of writing a line.
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    file.write_all(b"Step(step:90,poss").unwrap();
    let account = read(&path).unwrap();
    assert!(
        account.contains("attack: button held 4 steps (no release recorded) -> quick, swung\n"),
        "{account}"
    );
    assert!(account.contains("the log stops here"), "{account}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_log_that_cannot_be_written_says_so_once() {
    // A file where the folder should be.
    let folder = folder("blocked");
    std::fs::write(&folder, "").unwrap();
    let mut book = LogBook::new(Some(folder.clone()));
    record(&mut book, 3, |_, _| {}, |_| Command::default());
    let first = book.take_complaint();
    assert!(first.is_some_and(|c| c.contains("fight log")));
    record(&mut book, 3, |_, _| {}, |_| Command::default());
    assert_eq!(book.take_complaint(), None, "it complained twice");
    std::fs::remove_file(folder).unwrap();
}

/// A duel with the right trigger or bumper pulled at step 0 and let go 40 ms on.
fn pad_account(test: &str, button: Button, stamina: f32) -> String {
    let folder = folder(test);
    let mut book = LogBook::new(Some(folder.clone()));
    let scenario = by_name("duel").unwrap();
    let tuning = Tuning {
        max_stamina: stamina,
        ..Tuning::default()
    };
    let mut world = World::new(&scenario, tuning, 7);
    let mut driver = Driver::new(&world, 7);
    driver.possessed = Some(FighterId(0));
    book.begin(&scenario, 7, &world.tuning);
    book.button(1000, 0, button, Device::Pad, true, false);
    book.button(1040, 2, button, Device::Pad, false, false);
    for step in 0..60 {
        // The input holds the attack for the trigger, and never for the bumper.
        let command = Command {
            attack_pressed: step == 0,
            attack_held: button == Button::Heavy && step <= 14,
            ..Command::default()
        };
        let mut events = Vec::new();
        driver.step(&mut world, command, &mut events);
        book.step(&world, Some(FighterId(0)), command, &events);
    }
    let account = read(&latest(&folder).unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    account
}

#[test]
fn pins_and_resisted_shoves_are_told() {
    let (you, them) = (FighterId(0), FighterId(1));
    let said = |event| blow(&event, you);
    for (who, by, pinned, resisted) in [
        (
            them,
            you,
            "you pinned #1 with a shove",
            "#1 could not be pinned again yet by a shove from you",
        ),
        (
            you,
            them,
            "#1 pinned you with a shove",
            "you could not be pinned again yet by a shove from #1",
        ),
    ] {
        assert_eq!(said(Event::Pinned { who, by }).as_deref(), Some(pinned));
        assert_eq!(
            said(Event::ShoveResisted { who, by }).as_deref(),
            Some(resisted)
        );
    }
    let began = Event::WindUpStarted {
        who: you,
        kind: AttackKind::Shove,
    };
    assert_eq!(said(began).as_deref(), Some("you began a shove"));
}

#[test]
fn a_shove_uses_up_a_remembered_press() {
    let you = FighterId(0);
    let began = Event::WindUpStarted {
        who: you,
        kind: AttackKind::Shove,
    };
    assert!(drops(&began, Some(you)), "the press was still kept");
}

#[test]
fn a_shortage_after_a_shove_press_is_not_the_clicks() {
    let you = Some(FighterId(0));
    let tired = [Event::TooTired { who: FighterId(0) }];
    let step = |step, command, events| Step {
        step,
        possessed: you,
        command,
        events,
        windup: 14,
        memory: 10,
        pinned: false,
    };
    let click = Command {
        attack_pressed: true,
        ..Command::default()
    };
    let shove = Command {
        shove_pressed: true,
        ..Command::default()
    };
    let steps = [
        step(0, click, &[]),
        step(1, shove, &[]),
        step(2, Command::default(), &tired),
    ];
    assert_eq!(nothing_because(&steps, 0), "you were busy");
}

/// Steps as `nothing_because` and `owner` read them, with no events.
fn pressed(commands: &[(Command, bool)]) -> Vec<Step<'static>> {
    (0..)
        .zip(commands)
        .map(|(step, &(command, pinned))| Step {
            step,
            possessed: Some(FighterId(0)),
            command,
            events: &[],
            windup: 14,
            memory: 10,
            pinned,
        })
        .collect()
}

/// One press each.
fn attacking() -> Command {
    Command {
        attack_pressed: true,
        ..Command::default()
    }
}

fn shoving() -> Command {
    Command {
        shove_pressed: true,
        ..Command::default()
    }
}

fn dodging() -> Command {
    Command {
        dodge_pressed: true,
        ..Command::default()
    }
}

/// The trigger on step 0, and the bumper on every later attack.
fn trigger_then_bumper(steps: &[Step]) -> Vec<Change> {
    steps
        .iter()
        .filter(|s| s.command.attack_pressed)
        .map(|s| Change {
            ms: 0,
            step: s.step,
            button: if s.step == 0 {
                Button::Heavy
            } else {
                Button::Attack
            },
            device: Device::Pad,
            down: true,
            over_panel: false,
        })
        .collect()
}

#[test]
fn only_a_press_the_fight_takes_replaces_a_kept_trigger() {
    let both = Command {
        shove_pressed: true,
        ..attacking()
    };
    let cases = [
        ("a shove", (shoving(), false), 2),
        ("a shove with an attack", (both, false), 0),
        ("a dodge", (dodging(), false), 2),
        ("a dodge while pinned", (dodging(), true), 0),
    ];
    for (what, between, owned_by) in cases {
        let steps = pressed(&[(attacking(), false), between, (attacking(), false)]);
        let changes = trigger_then_bumper(&steps);
        assert_eq!(owner(&steps, &changes, 2), owned_by, "{what}");
    }
}

#[test]
fn a_dodge_pressed_while_pinned_does_not_end_a_kept_click() {
    let tired = [Event::TooTired { who: FighterId(0) }];
    for (pinned, why) in [(true, "you were too tired"), (false, "you were busy")] {
        let mut steps = pressed(&[
            (attacking(), false),
            (dodging(), pinned),
            (Command::default(), false),
        ]);
        steps[2].events = &tired;
        assert_eq!(nothing_because(&steps, 0), why, "pinned: {pinned}");
    }
}

/// Records `steps` steps of one against three, the person doing what `play`
/// says. From step `dear` an attack costs more than anyone has.
fn outnumbered(
    folder: &Path,
    seed: u64,
    steps: u32,
    dear: u32,
    play: impl Fn(u32) -> Command,
) -> Vec<(u32, Event)> {
    let mut book = LogBook::new(Some(folder.to_path_buf()));
    let mut scenario = by_name("one-v-three").unwrap();
    // The shipped one is level 5 now, and three ordinary soldiers
    // keep clear of someone that feared: nobody closes to shove.
    // This test needs the shove, so its one is ordinary again.
    scenario.spawns[0].level = 1;
    let mut world = World::new(&scenario, Tuning::default(), seed);
    let mut driver = Driver::new(&world, seed);
    driver.possessed = Some(FighterId(0));
    book.begin(&scenario, seed, &world.tuning);
    let mut seen = Vec::new();
    for step in 0..steps {
        if step == dear {
            world.tuning.quick.stamina = 2.0 * world.tuning.max_stamina;
        }
        let command = play(step);
        let mut events = Vec::new();
        driver.step(&mut world, command, &mut events);
        book.step(&world, Some(FighterId(0)), command, &events);
        seen.extend(events.into_iter().map(|e| (step, e)));
    }
    seen
}

#[test]
fn space_pressed_while_pinned_is_not_told_as_the_dodge_taking_the_click() {
    let guarding = || Command {
        guard: true,
        ..Command::default()
    };
    // The first fight in which someone shoves a person who only guards.
    let (seed, pinned, scouted) = (1..300)
        .find_map(|seed| {
            let scouted = folder("pin-scout");
            let events = outnumbered(&scouted, seed, 900, u32::MAX, |_| guarding());
            let pinned = events.iter().find_map(|&(step, e)| {
                matches!(e, Event::Pinned { who, .. } if who == FighterId(0)).then_some(step)
            });
            pinned.map(|step| (seed, step, scouted))
        })
        .unwrap();
    let told = folder("pin-space");
    outnumbered(&told, seed, pinned + 30, pinned + 1, |step| Command {
        attack_pressed: step == pinned + 1,
        dodge_pressed: step == pinned + 1,
        ..guarding()
    });
    let account = read(&latest(&told).unwrap()).unwrap();
    std::fs::remove_dir_all(scouted).unwrap();
    std::fs::remove_dir_all(told).unwrap();
    assert!(!account.contains("the dodge pressed"), "{account}");
    assert!(account.contains("you were too tired"), "{account}");
}

#[test]
fn a_trigger_heavy_is_told_as_the_heavy_button() {
    let account = pad_account("trigger", Button::Heavy, 100.0);
    assert!(
        account.contains("attack: heavy button (right trigger) held 40 ms -> HEAVY, swung\n"),
        "{account}"
    );
    assert!(account.contains("On the controller"), "{account}");
}

#[test]
fn a_trigger_with_no_stamina_for_a_heavy_says_so() {
    let account = pad_account("weak-trigger", Button::Heavy, 20.0);
    assert!(
        account.contains(
            "attack: heavy button (right trigger) held 40 ms -> quick, swung: too little \
             stamina for a heavy"
        ),
        "{account}"
    );
}

#[test]
fn a_bumper_attack_is_told_as_the_quick_button() {
    let account = pad_account("bumper", Button::Attack, 100.0);
    assert!(
        account.contains("attack: quick button (right bumper) held 40 ms -> quick, swung\n"),
        "{account}"
    );
}

#[test]
fn a_bumper_is_not_told_as_making_a_held_click_heavy() {
    let folder = folder("held-and-bumped");
    let mut book = LogBook::new(Some(folder.clone()));
    let scenario = by_name("duel").unwrap();
    let mut world = World::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&world, 7);
    driver.possessed = Some(FighterId(0));
    book.begin(&scenario, 7, &world.tuning);
    book.button(1000, 0, Button::Attack, Device::Desk, true, false);
    for step in 0..90 {
        if step == 5 {
            book.button(1083, 5, Button::Attack, Device::Pad, true, false);
        }
        let command = Command {
            attack_pressed: step == 0 || step == 5,
            attack_held: step < 20,
            ..Command::default()
        };
        let mut events = Vec::new();
        driver.step(&mut world, command, &mut events);
        book.step(&world, Some(FighterId(0)), command, &events);
    }
    let account = read(&latest(&folder).unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    assert!(
        account.contains("HEAVY, swung: still down when the quick wind-up ended"),
        "{account}"
    );
    assert!(
        account.contains("press: quick button (right bumper)"),
        "{account}"
    );
}

#[test]
fn a_line_from_before_controllers_still_reads() {
    let old = "Button(ms:5,step:0,button:Attack,down:true,over_panel:false)\n";
    let lines = parse(old).unwrap();
    assert!(matches!(
        lines.first(),
        Some(Line::Button {
            device: Device::Desk,
            ..
        })
    ));
}
/// A file of one's own called `duel`, fought and logged, then edited.
#[test]
fn an_edited_file_does_not_change_an_old_logs_replay() {
    let folder = folder("edited");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("duel.ron");
    let text = |x: &str| {
        format!(
            "(version: 1, groups: [\
             (id: \"a\", side: Blue, count: 1, at: (-{x}, 0.0)),\
             (id: \"b\", side: Red, count: 1, at: ({x}, 0.0))])"
        )
    };
    std::fs::write(&path, text("1.0")).unwrap();
    let file = ScenarioFile::load(&path).unwrap();
    let mut session = Session::from_file(file, Tuning::default(), 7);
    let (mut world, mut driver) = session.restart();
    let mut book = LogBook::new(Some(folder.clone()));
    book.begin(&session.scenario, 7, &world.tuning);
    for _ in 0..120 {
        let mut events = Vec::new();
        driver.step(&mut world, Command::default(), &mut events);
        book.step(&world, None, Command::default(), &events);
    }
    book.end(&world, Why::Quit);
    std::fs::write(&path, text("5.0")).unwrap();
    let logged = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    let replayed = replay(&parse(&logged).unwrap()).unwrap();
    assert!(replayed.same, "the log replayed another fight");
    assert_eq!(replayed.world.state_hash(), world.state_hash());
}

/// Editing `content/scenarios/duel.ron` changes nothing here: the expected fight
/// is written out, not read from the file.
#[test]
fn a_log_with_no_saved_lineup_replays_the_one_it_was_fought_with() {
    let then: Scenario = ron::from_str(
        "(name: \"duel\", spawns: [\
         (side: Blue, level: 1, ai_skill: 0.5, pos: (-3.0, 0.0), stands: false),\
         (side: Red, level: 1, ai_skill: 0.2, pos: (3.0, 0.0), stands: false)],\
         player: Some(0))",
    )
    .unwrap();
    let folder = folder("frozen");
    let mut book = LogBook::new(Some(folder.clone()));
    let mut world = World::new(&then, Tuning::default(), 7);
    let mut driver = Driver::new(&world, 7);
    book.begin(&then, 7, &world.tuning);
    for _ in 0..240 {
        let mut events = Vec::new();
        driver.step(&mut world, Command::default(), &mut events);
        book.step(&world, None, Command::default(), &events);
    }
    book.end(&world, Why::Quit);
    let logged = std::fs::read_to_string(latest(&folder).unwrap()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
    let (_, rest) = logged.split_once('\n').unwrap();
    let tuning = ron::to_string(&Tuning::default()).unwrap();
    let old = format!("Start(scenario:\"duel\",seed:7,tuning:{tuning})\n{rest}");
    let replayed = replay(&parse(&old).unwrap()).unwrap();
    assert!(replayed.same, "the old log replayed another fight");
    assert_eq!(replayed.world.state_hash(), world.state_hash());
}

#[test]
fn a_checkout_with_no_fights_says_so() {
    let why = latest(&folder("never-made")).unwrap_err();
    assert!(why.ends_with("no fight logs yet"), "{why}");
}

/// An army battle is fought by orders that ride on no command: placements
/// before it, the command seat's, and the AI commander's. Without them in the
/// log, nobody in a replay ever leaves their line.
#[test]
fn an_army_battle_replays_with_its_orders() {
    use sim::company::{Anchor, Formation, SquadOrder};
    let folder = folder("army");
    let mut book = LogBook::new(Some(folder.clone()));
    let text = include_str!("../../../../content/scenarios/terrain-forest.ron");
    let mut scenario = sim::scenario_file::ScenarioFile::from_ron(text)
        .unwrap()
        .expand(1);
    // The commander is given to fights by name.
    scenario.name = "terrain-forest".to_owned();
    let mut session = Session::new(scenario, Tuning::default(), 1);
    let (mut world, mut driver) = session.restart();
    book.begin(&session.scenario, 1, &world.tuning);
    let squads: Vec<_> = world
        .squads()
        .iter()
        .filter(|s| s.side == Side::Blue)
        .map(|s| s.id)
        .collect();
    assert!(world.place_squad_before_battle(
        squads[0],
        Anchor {
            pos: [-12.0, 4.0].into(),
            facing: [1.0, 0.0].into(),
            width: 4.0,
            shape: Formation::default(),
        }
    ));
    while !world.is_over() && world.tick < 2400 {
        if world.tick == 120 {
            assert!(world.issue_squad_order(squads[1], SquadOrder::Advance));
        }
        let possessed = driver.possessed;
        session.commanders_decide(&mut world, possessed, false);
        let mut events = Vec::new();
        driver.step(&mut world, Command::default(), &mut events);
        book.step(&world, possessed, Command::default(), &events);
    }
    book.end(&world, Why::Quit);
    let hurt = world.soldier_records().iter().any(|r| r.hits_taken > 0);
    assert!(hurt, "the armies never met, so this proves nothing");
    let path = latest(&folder).unwrap();
    let lines = parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let replayed = replay(&lines).unwrap();
    assert!(replayed.same, "the army's log does not replay");
    assert_eq!(replayed.world.state_hash(), world.state_hash());
    assert_eq!(
        replayed.world.soldier_records(),
        world.soldier_records(),
        "the replay lost track of a soldier"
    );
    let account = read(&path).unwrap();
    for said in [
        "blue squad 0 placed at (-12.0, 4.0)",
        "ordered to advance",
        "red squad",
        "Soldiers, as the steps stopped:",
    ] {
        assert!(account.contains(said), "no `{said}` in {account}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_line_from_before_soldiers_and_causes_still_reads() {
    let lines = parse(
        "Step(step:3,possessed:None,command:(mv:(0.0,0.0),face:(0.0,0.0),attack_pressed:false,\
         attack_held:false,guard:false,dodge_pressed:false,shove_pressed:false,\
         shoot_pressed:false,shoot_held:false,arcing:false,aim:(0.0,0.0)),events:[Routed(who:(4))])\n\
         End(why:Over,hash:7)\n",
    )
    .unwrap();
    assert!(matches!(&lines[1], Line::End { soldiers, .. } if soldiers.is_empty()));
}
