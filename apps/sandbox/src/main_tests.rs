use bevy_egui::egui;
use sim::tuning::Tuning;
use view::feel::{FeelSettings, Flashes};
use view::overlay::Overlays;

use super::cli::{Args, arguments, editing, load};
use super::editor::{Draft, Watch};
use super::panel::pointer_is_the_panels;
use bevy::ecs::schedule::ScheduleLabel;
use view::input::{RawInput, RawPad};

use super::*;

/// The sandbox's fight systems, with no window on screen.
fn sandbox() -> Result<App, String> {
    let mut session = load(None)?;
    let scenarios = Scenarios::of(Path::new(SCENARIOS));
    let (draft, watch) = editing(&session, &scenarios, None);
    let (world, driver) = session.restart();
    let mut app = App::new();
    app.insert_resource(SimState {
        world,
        driver,
        events: Vec::new(),
    })
    .insert_resource(Game(session))
    .insert_resource(Logs(LogBook::new(None)))
    .insert_resource(scenarios)
    .insert_resource(draft)
    .insert_resource(watch)
    .add_message::<AppExit>()
    .init_resource::<Time<Real>>()
    .init_resource::<FallLine>()
    .init_resource::<InputLatch>()
    .init_resource::<PointerOverPanel>()
    .init_resource::<Flashes>()
    .init_resource::<Impact>()
    .init_resource::<FeelSettings>()
    .init_resource::<view::music::Playlist>()
    .init_resource::<view::music::Setting>()
    .init_resource::<Overlays>()
    .init_resource::<Blend>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<ButtonInput<MouseButton>>()
    .init_resource::<Time<Virtual>>()
    .add_plugins(fight);
    app.world_mut().spawn((Window::default(), PrimaryWindow));
    Ok(app)
}

/// One drawn frame, in the order Bevy runs its parts, with one step due.
fn frame(app: &mut App) -> u32 {
    let world = app.world_mut();
    for schedule in [
        PreUpdate.intern(),
        RunFixedMainLoop.intern(),
        FixedUpdate.intern(),
        Update.intern(),
    ] {
        world.run_schedule(schedule);
    }
    world.resource_mut::<ButtonInput<KeyCode>>().clear();
    world.resource_mut::<ButtonInput<MouseButton>>().clear();
    let mut pads = world.query::<&mut Gamepad>();
    for mut pad in pads.iter_mut(world) {
        pad.digital_mut().clear();
    }
    world.resource::<SimState>().world.tick
}

fn press(app: &mut App, key: KeyCode) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(key);
    keys.press(key);
}

fn focus(app: &mut App, focused: bool) -> Result<(), String> {
    let world = app.world_mut();
    let mut window = world.query::<&mut Window>();
    window.single_mut(world).map_err(|e| e.to_string())?.focused = focused;
    Ok(())
}

#[test]
fn the_readout_tells_the_mean_and_the_worst_of_late() {
    let mut frames = FrameTimes::default();
    // One long ago, which is forgotten.
    frames.add(Duration::from_millis(500));
    for _ in 1..FRAMES_TOLD {
        frames.add(Duration::from_millis(10));
    }
    frames.add(Duration::from_millis(130));
    assert_eq!(
        frames.told(),
        "Frame: 11.0 ms (91 a second), worst 130.0 ms"
    );
}

#[test]
fn the_fight_waits_for_a_press() -> Result<(), String> {
    let mut app = sandbox()?;
    for _ in 0..5 {
        assert_eq!(frame(&mut app), 0, "the fight stepped before any press");
    }
    press(&mut app, KeyCode::KeyW);
    frame(&mut app);
    assert!(frame(&mut app) > 0, "a press did not start the fight");
    Ok(())
}

#[test]
fn a_terrain_battle_opens_for_pre_battle_commands() -> Result<(), String> {
    let mut app = sandbox()?;
    let terrain = ScenarioFile::find(Path::new(SCENARIOS), "terrain-river-bridge")?;
    act(&mut app, Action::Scenario(terrain))?;
    frame(&mut app);
    assert!(
        app.world().resource::<Game>().0.paused,
        "not paused to plan"
    );
    assert_eq!(
        app.world().resource::<SimState>().driver.possessed,
        None,
        "not in the command seat"
    );
    // Selecting/placing with the mouse and issuing an order key are
    // planning, not the press that starts the battle.
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    assert_eq!(frame(&mut app), 0, "a planning click started it");
    press(&mut app, KeyCode::KeyX);
    assert_eq!(frame(&mut app), 0, "a planning order started it");
    press(&mut app, KeyCode::KeyF);
    assert_eq!(frame(&mut app), 0, "a formation change started it");
    press(&mut app, KeyCode::KeyP);
    frame(&mut app);
    assert!(frame(&mut app) > 0, "P did not start the planned battle");
    Ok(())
}

fn pad_press(app: &mut App, button: GamepadButton) {
    let world = app.world_mut();
    let mut pads = world.query::<&mut Gamepad>();
    for mut pad in pads.iter_mut(world) {
        pad.digital_mut().release(button);
        pad.digital_mut().press(button);
    }
}

#[test]
fn a_controller_button_starts_the_fight_and_menu_restarts_it() -> Result<(), String> {
    let mut app = sandbox()?;
    app.world_mut().spawn(Gamepad::default());
    frame(&mut app);
    pad_press(&mut app, GamepadButton::Mode);
    frame(&mut app);
    assert_eq!(frame(&mut app), 0, "the Xbox button started the fight");
    pad_press(&mut app, GamepadButton::DPadUp);
    frame(&mut app);
    pad_press(&mut app, GamepadButton::DPadDown);
    frame(&mut app);
    assert_eq!(frame(&mut app), 0, "zooming started the fight");
    pad_press(&mut app, GamepadButton::RightTrigger2);
    frame(&mut app);
    assert!(frame(&mut app) > 0, "the trigger did not start the fight");
    let world = &app.world().resource::<SimState>().world;
    assert!(
        world
            .fighters
            .first()
            .is_some_and(|f| f.stance == sim::fighter::Stance::Ready),
        "the starting pull attacked"
    );
    focus(&mut app, false)?;
    frame(&mut app);
    let before = frame(&mut app);
    pad_press(&mut app, GamepadButton::Start);
    assert_eq!(
        frame(&mut app),
        before,
        "Menu was heard with the window away"
    );
    focus(&mut app, true)?;
    frame(&mut app);
    pad_press(&mut app, GamepadButton::Start);
    frame(&mut app);
    assert_eq!(frame(&mut app), 0, "Menu did not fight again");
    Ok(())
}

#[test]
fn a_pulled_trigger_becomes_a_heavy_in_the_running_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    let mut latch = app.world_mut().resource_mut::<InputLatch>();
    for secondary_down in [true, false] {
        latch.frame(RawInput {
            focused: true,
            pad: RawPad {
                secondary_down,
                ..RawPad::default()
            },
            ..RawInput::default()
        });
    }
    for _ in 0..20 {
        frame(&mut app);
    }
    let world = &app.world().resource::<SimState>().world;
    let stance = world.fighters.first().map(|f| f.stance);
    assert!(
        matches!(
            stance,
            Some(sim::fighter::Stance::WindUp {
                kind: sim::fighter::AttackKind::Heavy,
                ..
            })
        ),
        "{stance:?}"
    );
    assert!(
        !app.world_mut()
            .resource_mut::<InputLatch>()
            .take()
            .attack_held,
        "the step did not let the trigger go"
    );
    Ok(())
}

#[test]
fn held_buttons_do_not_carry_to_the_new_body() -> Result<(), String> {
    let mut app = sandbox()?;
    let recruits = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-ten")?;
    act(&mut app, Action::Scenario(recruits))?;
    start(&mut app);
    act(&mut app, Action::NextFighter)?;
    let held = RawInput {
        focused: true,
        mv: Vec2::X,
        primary_down: true,
        guard_down: true,
        ..RawInput::default()
    };
    let hold = |app: &mut App, raw| app.world_mut().resource_mut::<InputLatch>().frame(raw);
    hold(&mut app, held);
    frame(&mut app);
    let mut sim = app.world_mut().resource_mut::<SimState>();
    let body = sim.driver.possessed.ok_or("nobody to fall")?;
    let at = usize::try_from(body.0).map_err(|e| e.to_string())?;
    sim.world.fighters.get_mut(at).ok_or("no body")?.stance = sim::fighter::Stance::Down;
    // No blow felled it, so the line a blow would have left is put there.
    app.world_mut().resource_mut::<FallLine>().0 = Some("Felled".to_owned());
    for _ in 0..61 {
        hold(&mut app, held);
        frame(&mut app);
    }
    let woke = app.world().resource::<SimState>().driver.possessed;
    assert!(
        woke.is_some_and(|who| who != body),
        "did not wake: {woke:?}"
    );
    assert_eq!(app.world().resource::<FallLine>().0, None, "still fallen");
    hold(&mut app, held);
    let command = app.world_mut().resource_mut::<InputLatch>().take();
    assert_eq!(command.mv, Vec2::ZERO, "the walk carried over");
    assert!(!command.guard && !command.attack_held && !command.attack_pressed);
    // Let go and pressed again, they count.
    hold(
        &mut app,
        RawInput {
            focused: true,
            ..RawInput::default()
        },
    );
    hold(&mut app, held);
    let command = app.world_mut().resource_mut::<InputLatch>().take();
    assert_eq!(command.mv, Vec2::X, "the walk never came back");
    assert!(command.guard && command.attack_pressed);
    Ok(())
}

#[test]
fn what_is_pressed_while_waiting_to_wake_counts() -> Result<(), String> {
    let mut app = sandbox()?;
    let recruits = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-ten")?;
    act(&mut app, Action::Scenario(recruits))?;
    start(&mut app);
    act(&mut app, Action::NextFighter)?;
    let hold = |app: &mut App, mv| {
        app.world_mut()
            .resource_mut::<InputLatch>()
            .frame(RawInput {
                focused: true,
                mv,
                ..RawInput::default()
            });
    };
    frame(&mut app);
    let mut sim = app.world_mut().resource_mut::<SimState>();
    let body = sim.driver.possessed.ok_or("nobody to fall")?;
    let at = usize::try_from(body.0).map_err(|e| e.to_string())?;
    sim.world.fighters.get_mut(at).ok_or("no body")?.stance = sim::fighter::Stance::Down;
    // Nothing held as the body falls; the walk is pressed half a second on.
    for step in 0..61 {
        hold(&mut app, if step < 30 { Vec2::ZERO } else { Vec2::Y });
        frame(&mut app);
    }
    let woke = app.world().resource::<SimState>().driver.possessed;
    assert!(woke.is_some(), "did not wake");
    hold(&mut app, Vec2::Y);
    let command = app.world_mut().resource_mut::<InputLatch>().take();
    assert_eq!(command.mv, Vec2::Y, "the walk was ignored");
    Ok(())
}

#[test]
fn a_new_file_is_played_by_name_and_offered() -> Result<(), String> {
    let folder = std::env::temp_dir().join(format!("warband-offer-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let group = |id: &str, side: &str, x: f32| {
        format!("(id: \"{id}\", side: {side}, count: 10, at: ({x}, 0.0))")
    };
    let groups = [group("a", "Blue", -4.0), group("b", "Red", 4.0)].join(", ");
    let write = |name: &str, player: &str| {
        let text = format!("(version: 1, groups: [{groups}], player: {player})");
        std::fs::write(folder.join(name), text).map_err(|e| e.to_string())
    };
    write("ten-v-ten.ron", "Some((group: \"a\", slot: 4))")?;
    write("watched.ron", "None")?;
    let names: Vec<String> = offered(&folder).into_iter().map(|f| f.name).collect();
    let found = load(Some(folder.join("ten-v-ten.ron").display().to_string()));
    std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    assert_eq!(names, ["ten-v-ten"]);
    let mut session = found?;
    let (world, driver) = session.restart();
    assert_eq!(world.fighters.len(), 20);
    assert_eq!(driver.possessed.map(|id| id.0), Some(4));
    Ok(())
}

#[test]
fn restart_waits_for_a_press_again() -> Result<(), String> {
    let mut app = sandbox()?;
    frame(&mut app);
    press(&mut app, KeyCode::KeyW);
    frame(&mut app);
    press(&mut app, KeyCode::KeyR);
    frame(&mut app);
    assert_eq!(frame(&mut app), 0, "R did not leave the fight waiting");
    Ok(())
}

#[test]
fn the_starting_press_does_not_attack() -> Result<(), String> {
    let mut app = sandbox()?;
    frame(&mut app);
    app.world_mut()
        .resource_mut::<InputLatch>()
        .frame(RawInput {
            primary_down: true,
            focused: true,
            ..RawInput::default()
        });
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.world_mut().run_schedule(RunFixedMainLoop);
    let command = app.world_mut().resource_mut::<InputLatch>().take();
    assert!(
        !command.attack_held,
        "the starting click is still an attack"
    );
    assert!(!command.attack_pressed);
    Ok(())
}

#[test]
fn the_fight_pauses_without_focus() -> Result<(), String> {
    let mut app = sandbox()?;
    frame(&mut app);
    press(&mut app, KeyCode::KeyW);
    frame(&mut app);
    let before = frame(&mut app);
    focus(&mut app, false)?;
    assert_eq!(frame(&mut app), before, "the fight stepped unfocused");
    focus(&mut app, true)?;
    assert!(frame(&mut app) > before, "the fight stayed paused");
    Ok(())
}

fn start(app: &mut App) {
    frame(app);
    press(app, KeyCode::KeyW);
    frame(app);
}

#[test]
fn pause_holds_the_fight_and_step_moves_it_once() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    press(&mut app, KeyCode::KeyP);
    let held = frame(&mut app);
    assert_eq!(frame(&mut app), held, "P did not stop the fight");
    press(&mut app, KeyCode::KeyN);
    // The key is read after this frame's step, and the step comes in the next.
    frame(&mut app);
    assert_eq!(frame(&mut app), held + 1, "N did not step once");
    assert_eq!(frame(&mut app), held + 1, "N stepped again");
    Ok(())
}

#[test]
fn c_toggles_the_character_panel_without_starting_the_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    frame(&mut app);
    assert!(
        !app.world().resource::<ExamineShown>().0,
        "hidden by default"
    );
    press(&mut app, KeyCode::KeyC);
    frame(&mut app);
    assert_eq!(frame(&mut app), 0, "C started the fight");
    assert!(
        app.world().resource::<ExamineShown>().0,
        "C did not show it"
    );
    press(&mut app, KeyCode::KeyC);
    frame(&mut app);
    assert!(
        !app.world().resource::<ExamineShown>().0,
        "C did not hide it"
    );
    press(&mut app, KeyCode::KeyC);
    frame(&mut app);
    // Paused with the panel on, the panels draw without complaint.
    start(&mut app);
    press(&mut app, KeyCode::KeyP);
    frame(&mut app);
    app.insert_resource(Tab::Controls)
        .init_resource::<bevy_egui::EguiUserTextures>();
    let entity = app.world_mut().spawn(bevy_egui::PrimaryEguiContext).id();
    let mut context = app
        .world_mut()
        .get_mut::<bevy_egui::EguiContext>(entity)
        .ok_or("no context")?
        .get_mut()
        .clone();
    draw_panel(&mut app, &mut context)?;
    Ok(())
}

#[test]
fn a_tool_key_does_not_start_the_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    frame(&mut app);
    for key in [KeyCode::KeyO, KeyCode::Tab] {
        press(&mut app, key);
        frame(&mut app);
        assert_eq!(frame(&mut app), 0, "{key:?} started the fight");
    }
    Ok(())
}

#[test]
fn typing_in_a_panel_does_not_reach_the_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    app.world_mut().resource_mut::<Typing>().0 = true;
    frame(&mut app);
    press(&mut app, KeyCode::KeyW);
    frame(&mut app);
    assert_eq!(frame(&mut app), 0, "a typed key started the fight");
    press(&mut app, KeyCode::KeyP);
    frame(&mut app);
    assert!(
        !app.world().resource::<Game>().0.paused,
        "a typed P paused the fight"
    );
    Ok(())
}

#[test]
fn tab_never_reaches_the_panel() -> Result<(), String> {
    use bevy::ecs::system::RunSystemOnce;
    let mut world = World::new();
    let key = |key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let input = EguiInput(egui::RawInput {
        events: vec![key(egui::Key::Tab), key(egui::Key::Enter)],
        ..egui::RawInput::default()
    });
    let panel = world.spawn(input).id();
    world
        .run_system_once(no_tab_focus)
        .map_err(|e| e.to_string())?;
    let left = world.get::<EguiInput>(panel).ok_or("no input")?;
    assert_eq!(left.events, [key(egui::Key::Enter)], "Tab got through");
    Ok(())
}

/// One pass of the panels, run as bevy_egui runs `panel`: a window, and a
/// notice that passes clicks through. Says whose a click would be.
fn pass(context: &egui::Context, events: Vec<egui::Event>) -> bool {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 720.0),
        )),
        events,
        ..egui::RawInput::default()
    };
    let mut panels = false;
    let mut output = context.run_ui(input, |ui| {
        egui::Window::new("panel")
            .fixed_pos([900.0, 100.0])
            .show(ui.ctx(), |ui| {
                ui.label("Restart");
            });
        egui::Area::new(egui::Id::new("notice"))
            .fixed_pos([100.0, 600.0])
            .interactable(false)
            .show(ui.ctx(), |ui| {
                ui.label("Paused");
            });
        panels = pointer_is_the_panels(ui.ctx());
    });
    // There is no renderer here to take the textures.
    output.textures_delta.clear();
    panels
}

fn right_button(pos: egui::Pos2) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Secondary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_panel_click_with_a_button_held_does_not_reach_the_fight() {
    let context = egui::Context::default();
    let field = egui::pos2(400.0, 300.0);
    let panel = egui::pos2(915.0, 115.0);
    let notice = egui::pos2(105.0, 605.0);
    pass(&context, vec![]);
    // Guard held from the fight, then the cursor, which aims, goes to the panel.
    let held = vec![egui::Event::PointerMoved(field), right_button(field)];
    assert!(!pass(&context, held), "the field is a panel");
    let over_notice = pass(&context, vec![egui::Event::PointerMoved(notice)]);
    assert!(!over_notice, "a notice took the click");
    let over_panel = pass(&context, vec![egui::Event::PointerMoved(panel)]);
    let mut latch = InputLatch::default();
    let guarding = RawInput {
        guard_down: true,
        focused: true,
        ..RawInput::default()
    };
    latch.frame(guarding);
    latch.frame(RawInput {
        primary_down: true,
        over_panel,
        ..guarding
    });
    let command = latch.take();
    assert!(!command.attack_pressed, "a panel click attacked");
    assert!(command.guard, "the guard from the fight was dropped");
}

fn act(app: &mut App, action: Action) -> Result<(), String> {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once_with(
            |In(action): In<Action>, mut stage: Stage| stage.act(action),
            action,
        )
        .map_err(|e| e.to_string())
}

/// Frames until the run has been taken up.
fn finish_the_run(app: &mut App) -> Result<(), String> {
    for _ in 0..60_000 {
        frame(app);
        if !app.world().resource::<Many>().running() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    Err("the run never ended".to_owned())
}

#[test]
fn the_fight_waits_during_a_run_and_cancel_ends_it() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    act(&mut app, Action::Run(20_000))?;
    let before = frame(&mut app);
    for _ in 0..30 {
        frame(&mut app);
    }
    assert!(
        app.world().resource::<Many>().running(),
        "the run was over before the frames had passed"
    );
    assert_eq!(frame(&mut app), before, "the fight ran against the batch");
    // Starting, unpausing and restarting are refused while it runs.
    act(&mut app, Action::Start)?;
    act(&mut app, Action::Pause)?;
    act(&mut app, Action::Restart)?;
    for _ in 0..30 {
        frame(&mut app);
    }
    assert_eq!(frame(&mut app), before, "a refused start let the fight go");
    act(&mut app, Action::CancelRun)?;
    finish_the_run(&mut app)?;
    let many = app.world().resource::<Many>();
    let (_, report) = many.result().ok_or("no report")?;
    assert_eq!(report.stopped, Some(sim::fight::Stopped::Cancelled));
    Ok(())
}

#[test]
fn a_run_is_of_the_draft_and_the_sliders_as_they_are() -> Result<(), String> {
    let mut app = sandbox()?;
    let tuning = Tuning {
        walk_speed: 2.0,
        ..app.world().resource::<Game>().0.tuning.clone()
    };
    act(&mut app, Action::Tune(Box::new(tuning.clone())))?;
    let mut draft = app.world_mut().resource_mut::<Draft>();
    let group = draft.file.groups.get_mut(1).ok_or("no second group")?;
    group.count = 2;
    let file = draft.pruned();
    act(&mut app, Action::Run(30))?;
    finish_the_run(&mut app)?;
    let many = app.world().resource::<Many>();
    let (_, report) = many.result().ok_or("no report")?;
    let same = sim::battle::run(&file, &tuning, 1, 30, &sim::fight::Control::default());
    assert_eq!(report, &same, "not a run of what is on screen");
    Ok(())
}

#[test]
fn a_seed_of_the_run_plays_the_runs_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    act(&mut app, Action::Run(40))?;
    finish_the_run(&mut app)?;
    let many = app.world().resource::<Many>();
    let (run, report) = many.result().ok_or("no report")?;
    let (file, tuning) = (run.file.clone(), run.tuning.clone());
    let pick = report.picks.longest.ok_or("nothing to play")?;
    assert_ne!(pick.seed, SEED, "the seed already in play proves nothing");
    let same = sim::fight::run(&file, &tuning, pick.seed, sim::fight::MAX_STEPS, None);

    // Playing it, the slot is the person's.
    let (seed, watch) = (pick.seed, false);
    act(&mut app, Action::Load { seed, watch })?;
    assert_eq!(app.world().resource::<Game>().0.seed, pick.seed);
    let possessed = app.world().resource::<SimState>().driver.possessed;
    assert_eq!(possessed, app.world().resource::<Game>().0.player());
    assert!(possessed.is_some(), "nobody is in control");

    // Watched, its own AI has the slot, as in the run.
    act(&mut app, Action::Load { seed, watch: true })?;
    start(&mut app);
    for _ in 0..2 * same.steps {
        if app.world().resource::<SimState>().world.tick >= same.steps {
            break;
        }
        frame(&mut app);
    }
    let world = &app.world().resource::<SimState>().world;
    assert_eq!(world.tick, same.steps);
    assert_eq!(world.state_hash(), same.state_hash, "not the run's fight");

    // A changed slider means the seed no longer gives that fight.
    let changed = Tuning {
        walk_speed: 2.0,
        ..tuning.clone()
    };
    act(&mut app, Action::Tune(Box::new(changed)))?;
    let seed = pick.seed.wrapping_add(1);
    act(&mut app, Action::Load { seed, watch: false })?;
    assert_eq!(app.world().resource::<Game>().0.seed, pick.seed, "loaded");

    // Nor does an edited draft, with the run's own numbers back.
    act(&mut app, Action::Tune(Box::new(tuning)))?;
    set_level(&mut app, 5)?;
    act(&mut app, Action::Load { seed, watch: false })?;
    let now = app.world().resource::<Game>().0.seed;
    assert_eq!(now, pick.seed, "loaded over an edited draft");
    Ok(())
}

fn walk_speed(app: &App) -> f32 {
    app.world().resource::<SimState>().world.tuning.walk_speed
}

#[test]
fn panel_tuning_reaches_the_running_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    let shipped = app.world().resource::<Game>().0.tuning.clone();
    let tuned = Tuning {
        walk_speed: 5.5,
        ..shipped.clone()
    };
    act(&mut app, Action::Tune(Box::new(tuned.clone())))?;
    assert_eq!(walk_speed(&app), 5.5, "a slider did not reach the fight");
    act(&mut app, Action::Reload)?;
    assert_eq!(
        walk_speed(&app),
        shipped.walk_speed,
        "Reload did not reach the fight"
    );
    act(&mut app, Action::Tune(Box::new(tuned)))?;
    act(&mut app, Action::Reset)?;
    assert_eq!(
        walk_speed(&app),
        Tuning::default().walk_speed,
        "Reset did not reach the fight"
    );
    Ok(())
}

#[test]
fn maximum_health_waits_for_a_restart() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    let shipped = app.world().resource::<Game>().0.tuning.clone();
    let tuned = Tuning {
        max_health: shipped.max_health + 200.0,
        ..shipped.clone()
    };
    let health = |app: &App| app.world().resource::<SimState>().world.tuning.max_health;
    act(&mut app, Action::Tune(Box::new(tuned.clone())))?;
    assert_eq!(
        health(&app),
        shipped.max_health,
        "the fight under way lost part of its health bars"
    );
    act(&mut app, Action::Restart)?;
    assert_eq!(health(&app), tuned.max_health, "the new fight ignored it");
    Ok(())
}

/// As a hard blow in the last step would.
fn blow_lands(app: &mut App, frames: u8) {
    app.world_mut().resource_mut::<Impact>().pause_frames = frames;
}

#[test]
fn a_hard_blow_holds_the_fight_and_keeps_the_press() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    let before = frame(&mut app);
    blow_lands(&mut app, 3);
    let mut latch = app.world_mut().resource_mut::<InputLatch>();
    latch.frame(RawInput {
        focused: true,
        ..RawInput::default()
    });
    for down in [true, false] {
        latch.frame(RawInput {
            dodge_down: down,
            focused: true,
            ..RawInput::default()
        });
    }
    for held in 0..3 {
        assert_eq!(frame(&mut app), before, "stepped on held frame {held}");
    }
    assert_eq!(frame(&mut app), before + 1, "the fight did not go on");
    let world = &app.world().resource::<SimState>().world;
    let dodged = world
        .fighters
        .first()
        .is_some_and(|f| matches!(f.stance, sim::fighter::Stance::Dodging { .. }));
    assert!(dodged, "a press made during the hold was lost");
    Ok(())
}

#[test]
fn a_held_picture_stays_on_the_blow() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    act(&mut app, Action::Speed(0.25))?;
    for _ in 0..4 {
        frame(&mut app);
    }
    blow_lands(&mut app, 2);
    let on_the_blow = Blend {
        since: 1.0,
        per_tick: 0.0,
    };
    let held = frame(&mut app);
    // Held, and then slow motion has no step yet: neither goes back.
    for tick in 0..3 {
        assert_eq!(*app.world().resource::<Blend>(), on_the_blow, "tick {tick}");
        frame(&mut app);
    }
    for _ in 0..4 {
        frame(&mut app);
    }
    assert!(frame(&mut app) > held, "slow motion never went on");
    assert_ne!(*app.world().resource::<Blend>(), on_the_blow);
    Ok(())
}

#[test]
fn a_hold_does_not_stop_a_step_asked_for() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    blow_lands(&mut app, 5);
    frame(&mut app);
    press(&mut app, KeyCode::KeyP);
    let held = frame(&mut app);
    press(&mut app, KeyCode::KeyN);
    frame(&mut app);
    assert_eq!(frame(&mut app), held + 1, "the hold ate the step");
    // A step by hand can land a blow, and the next N must not wait for it.
    blow_lands(&mut app, 5);
    press(&mut app, KeyCode::KeyN);
    frame(&mut app);
    assert_eq!(frame(&mut app), held + 2, "a paused fight was held");
    press(&mut app, KeyCode::KeyP);
    frame(&mut app);
    assert_eq!(frame(&mut app), held + 3, "the old hold came back");
    Ok(())
}

#[test]
fn the_fall_that_takes_control_is_still_the_players() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    let mut sim = app.world_mut().resource_mut::<SimState>();
    let me = sim.world.fighters.first_mut().ok_or("no fighters")?;
    me.stance = sim::fighter::Stance::Down;
    let id = me.id;
    frame(&mut app);
    assert_eq!(app.world().resource::<SimState>().driver.possessed, None);
    assert_eq!(
        app.world().resource::<Impact>().player,
        Some(id),
        "the player's own fall would not be felt"
    );
    Ok(())
}

#[test]
fn a_press_made_while_paused_or_as_another_is_not_a_blow() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    let click = |app: &mut App| {
        let mut latch = app.world_mut().resource_mut::<InputLatch>();
        latch.frame(RawInput {
            focused: true,
            ..RawInput::default()
        });
        latch.frame(RawInput {
            primary_down: true,
            focused: true,
            ..RawInput::default()
        });
    };
    let blow = |app: &mut App| app.world_mut().resource_mut::<InputLatch>().take();
    act(&mut app, Action::Pause)?;
    click(&mut app);
    act(&mut app, Action::Pause)?;
    assert!(!blow(&mut app).attack_pressed, "a paused click attacked");
    click(&mut app);
    act(&mut app, Action::NextFighter)?;
    assert!(
        !blow(&mut app).attack_pressed,
        "the last fighter's click attacked"
    );
    Ok(())
}

/// A sandbox that writes its fights into an empty folder of the test's own.
fn logged(test: &str) -> Result<(App, PathBuf), String> {
    let folder = std::env::temp_dir().join(format!("warband-log-{test}-{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    }
    let mut app = sandbox()?;
    let mut logs = LogBook::new(Some(folder.clone()));
    let session = &app.world().resource::<Game>().0;
    logs.begin(&session.scenario, session.seed, &session.tuning);
    app.insert_resource(Logs(logs));
    Ok((app, folder))
}

fn account_in(folder: &Path) -> Result<String, String> {
    let account = log::read(&log::latest(folder)?)?;
    std::fs::remove_dir_all(folder).map_err(|e| e.to_string())?;
    Ok(account)
}

/// Lets the watch come due, and runs the frame it is looked at in.
fn look_again(app: &mut App) -> u32 {
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(LOOK_EVERY);
    frame(app)
}

#[test]
fn a_changed_file_reloads_and_a_bad_one_keeps_the_fight_going() -> Result<(), String> {
    let folder = std::env::temp_dir().join(format!("warband-watch-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join("mine.ron");
    let shipped = std::fs::read_to_string(Path::new(SCENARIOS).join("duel.ron"))
        .map_err(|e| e.to_string())?;
    let write = |text: &str| std::fs::write(&path, text).map_err(|e| e.to_string());
    write(&shipped)?;
    let mut app = sandbox()?;
    app.insert_resource(Scenarios::of(&folder));
    let mine = ScenarioFile::load(&path)?;
    act(&mut app, Action::Scenario(mine))?;
    start(&mut app);
    let level = |app: &App| {
        let world = &app.world().resource::<SimState>().world;
        world.fighters.first().map(|f| f.level)
    };

    let before = look_again(&mut app);
    assert!(before > 0, "an unchanged file started the fight again");
    write(&shipped.replace("levels: [1]", "levels: [4]"))?;
    look_again(&mut app);
    assert_eq!(level(&app), Some(4), "the change was not taken up");
    assert_eq!(app.world().resource::<Draft>().file.groups[0].levels, [4]);

    start(&mut app);
    write("(version: 1, groups: [")?;
    let held = look_again(&mut app);
    assert!(frame(&mut app) > held, "a bad file stopped the fight");
    assert_eq!(level(&app), Some(4));
    let why = app.world().resource::<Watch>().error.clone();
    assert!(why.is_some_and(|why| why.contains("mine.ron")), "no error");

    write(&shipped.replace("levels: [1]", "levels: [6]"))?;
    look_again(&mut app);
    assert_eq!(level(&app), Some(6), "a mended file was not taken up");
    assert_eq!(app.world().resource::<Watch>().error, None);
    std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())
}

/// The panels drawn once, as bevy_egui would run them.
fn draw_panel(app: &mut App, context: &mut egui::Context) -> Result<(), String> {
    use bevy::ecs::system::RunSystemOnce;
    context.begin_pass(egui::RawInput::default());
    let drawn: Result = app
        .world_mut()
        .run_system_once(panel_system)
        .map_err(|e| e.to_string())?;
    drawn.map_err(|e| e.to_string())?;
    // Nothing draws them here, and egui panics if they are just dropped.
    context.end_pass().textures_delta.clear();
    Ok(())
}

#[test]
fn keys_typed_in_the_name_field_do_not_move_the_fighter() -> Result<(), String> {
    let mut app = sandbox()?;
    start(&mut app);
    app.insert_resource(Tab::Editor)
        .insert_resource(DebugMode(true))
        .init_resource::<bevy_egui::EguiUserTextures>();
    let entity = app.world_mut().spawn(bevy_egui::PrimaryEguiContext).id();
    let mut context = app
        .world_mut()
        .get_mut::<bevy_egui::EguiContext>(entity)
        .ok_or("no context")?
        .get_mut()
        .clone();
    draw_panel(&mut app, &mut context)?;
    context.memory_mut(|m| m.request_focus(egui::Id::new(editor::NAME_FIELD)));
    draw_panel(&mut app, &mut context)?;
    press(&mut app, KeyCode::KeyW);
    frame(&mut app);
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(!keys.pressed(KeyCode::KeyW), "a typed W walks");
    Ok(())
}

/// The sandbox playing its own copy of the duel, kept in a folder of the test's.
fn in_a_folder(test: &str) -> Result<(App, PathBuf), String> {
    let folder = std::env::temp_dir().join(format!("warband-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let duel = ScenarioFile::find(Path::new(SCENARIOS), "duel")?;
    duel.save(&folder)?;
    let mut app = sandbox()?;
    app.insert_resource(Scenarios::of(&folder));
    act(&mut app, Action::Scenario(duel))?;
    Ok((app, folder))
}

fn set_level(app: &mut App, level: u8) -> Result<(), String> {
    let mut draft = app.world_mut().resource_mut::<Draft>();
    draft.file.groups.first_mut().ok_or("no group")?.levels = vec![level];
    Ok(())
}

/// The level of the first fighter of the fight in play.
fn level(app: &App) -> Option<u8> {
    let fighters = &app.world().resource::<SimState>().world.fighters;
    fighters.first().map(|f| f.level)
}

/// The watch looks, and what it finds is taken in.
fn look(app: &mut App) -> Result<(), String> {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(|mut stage: Stage| {
            if let Some(Ok(file)) = stage.watch.poll() {
                stage.take_in(file);
            }
        })
        .map_err(|e| e.to_string())
}

#[test]
fn play_it_fights_the_draft_unsaved() -> Result<(), String> {
    let mut app = sandbox()?;
    set_level(&mut app, 5)?;
    act(&mut app, Action::PlayDraft)?;
    assert_eq!(level(&app), Some(5), "the edit is not in the fight");
    assert!(app.world().resource::<Draft>().dirty());
    Ok(())
}

#[test]
fn what_is_saved_is_played_and_listed() -> Result<(), String> {
    let (mut app, folder) = in_a_folder("saved")?;
    set_level(&mut app, 5)?;
    act(&mut app, Action::SaveDraft("mine".to_owned()))?;
    let played = level(&app);
    let listed = app.world().resource::<Scenarios>().offered.len();
    std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    assert_eq!(played, Some(5), "the saved file is not played");
    assert_eq!(listed, 2, "the saved file is not listed");
    Ok(())
}

#[test]
fn a_save_that_will_not_be_listed_says_so() -> Result<(), String> {
    let (mut app, folder) = in_a_folder("unlisted")?;
    app.world_mut().resource_mut::<Draft>().file.player = None;
    act(&mut app, Action::SaveDraft("x".to_owned()))?;
    let said = app.world().resource::<Draft>().error.clone();
    std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    let said = said.unwrap_or_default();
    assert!(said.contains("not in the Scenario list"), "`{said}`");
    Ok(())
}

#[test]
fn picking_a_scenario_does_not_drop_unsaved_edits() -> Result<(), String> {
    let mut app = sandbox()?;
    set_level(&mut app, 5)?;
    let other = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-ten")?;
    act(&mut app, Action::Scenario(other.clone()))?;
    let draft = app.world().resource::<Draft>();
    assert_eq!(draft.file.name, "duel", "the edits were thrown away");
    assert!(draft.dirty() && draft.error.is_some());
    act(&mut app, Action::PlayDraft)?;
    assert_eq!(level(&app), Some(5));
    act(&mut app, Action::DiscardDraft)?;
    assert!(!app.world().resource::<Draft>().dirty(), "not discarded");
    assert_eq!(level(&app), Some(1), "the discarded fight runs on");
    act(&mut app, Action::Scenario(other))?;
    assert_eq!(app.world().resource::<Draft>().file.name, "champion-v-ten");
    Ok(())
}

#[test]
fn a_change_on_disk_keeps_the_edits_and_says_save_replaces_it() -> Result<(), String> {
    let (mut app, folder) = in_a_folder("under")?;
    set_level(&mut app, 5)?;
    let path = folder.join("duel.ron");
    let mut theirs = ScenarioFile::load(&path)?;
    theirs.groups.first_mut().ok_or("no group")?.levels = vec![4];
    theirs.save(&folder)?;
    look(&mut app)?;
    let draft = app.world().resource::<Draft>();
    let kept = draft.file.groups.first().map(|g| g.levels.clone());
    assert_eq!(kept, Some(vec![5]), "the edits were thrown away");
    assert!(draft.replaces_a_change(), "nothing says Save replaces it");
    // Neither Play it nor another click on a scenario drops the warning.
    act(&mut app, Action::PlayDraft)?;
    let other = ScenarioFile::find(Path::new(SCENARIOS), "champion-v-ten")?;
    act(&mut app, Action::Scenario(other))?;
    let draft = app.world().resource::<Draft>();
    assert!(draft.replaces_a_change(), "the warning is gone");
    assert!(
        draft
            .error
            .as_deref()
            .is_some_and(|e| e.contains("Save replaces"))
    );
    act(&mut app, Action::DiscardDraft)?;
    std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    assert!(!app.world().resource::<Draft>().replaces_a_change());
    assert_eq!(level(&app), Some(4), "Discard did not take the file");
    Ok(())
}

#[test]
fn play_it_leaves_out_those_past_the_end_of_a_group() -> Result<(), String> {
    let mut app = sandbox()?;
    let crowd = ScenarioFile::find(Path::new(SCENARIOS), "crowd-500")?;
    act(&mut app, Action::Scenario(crowd))?;
    {
        let mut draft = app.world_mut().resource_mut::<Draft>();
        draft.file.player = None;
        draft.file.groups.first_mut().ok_or("no group")?.count = 10;
    }
    act(&mut app, Action::PlayDraft)?;
    let error = app.world().resource::<Draft>().error.clone();
    assert_eq!(error, None, "Play it refused");
    let fighters = app.world().resource::<SimState>().world.fighters.len();
    assert_eq!(fighters, 260);
    Ok(())
}

#[test]
fn a_comment_saved_to_the_file_leaves_the_drafts_fight() -> Result<(), String> {
    let (mut app, folder) = in_a_folder("comment")?;
    set_level(&mut app, 5)?;
    act(&mut app, Action::PlayDraft)?;
    let path = folder.join("duel.ron");
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    std::fs::write(&path, format!("// a note\n{text}")).map_err(|e| e.to_string())?;
    look(&mut app)?;
    std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    assert_eq!(level(&app), Some(5), "the fight went back to the file's");
    Ok(())
}

#[test]
fn a_shot_stops_at_its_step_and_writes_the_picture() -> Result<(), String> {
    use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
    let path = std::env::temp_dir().join(format!("warband-shot-{}.png", std::process::id()));
    let shot = Shot {
        path: path.clone(),
        step: 5,
        every: 12,
        count: 1,
        taken: 0,
        waiting: false,
    };
    shot::clear(&shot)?;
    let mut app = sandbox()?;
    let mut gate = Gate::default();
    gate.frame(true, false);
    gate.frame(true, true);
    app.insert_resource(shot).insert_resource(Waiting(gate));
    let you = |app: &App| {
        let sim = app.world().resource::<SimState>();
        sim.world.fighters.first().map(|f| f.pos)
    };
    let stood = you(&app);
    for _ in 0..60 {
        // Somebody leans on W while the picture is being made.
        app.world_mut()
            .resource_mut::<InputLatch>()
            .frame(RawInput {
                focused: true,
                mv: Vec2::Y,
                ..RawInput::default()
            });
        frame(&mut app);
    }
    // The held key is ignored; the AI stand-in walks at the enemy
    // instead, so the fighter moves east, not north with the W key.
    let (stood, now) = (stood.expect("fighter"), you(&app).expect("fighter"));
    assert_eq!(now.y, stood.y, "the held key moved the fighter");
    assert!(
        now.x > stood.x,
        "the stand-in stood still: {stood} to {now}"
    );
    assert_eq!(frame(&mut app), 5, "not held at the asked step");
    let world = app.world_mut();
    let mut asked = world.query_filtered::<Entity, With<Screenshot>>();
    let asked: Vec<Entity> = asked.iter(world).collect();
    let [entity] = asked[..] else {
        return Err(format!("{} pictures asked for", asked.len()));
    };
    world.trigger(ScreenshotCaptured {
        entity,
        image: Image::default(),
    });
    let written = path.is_file();
    std::fs::remove_file(&path).map_err(|e| format!("no picture: {e}"))?;
    assert!(written);
    let exits = world.resource::<Messages<AppExit>>();
    let mut left = exits.iter_current_update_messages();
    assert_eq!(left.next(), Some(&AppExit::Success));
    Ok(())
}

#[test]
fn the_arguments_say_what_to_play_and_what_to_picture() {
    let read = |args: &str| arguments(args.split_whitespace().map(str::to_owned));
    assert_eq!(read(""), Ok(Args::default()));
    assert_eq!(
        read("--shot out.png --at-step 90 --panel run-many duel"),
        Ok(Args {
            scenario: Some("duel".to_owned()),
            shot: Some(Shot {
                path: "out.png".into(),
                step: 90,
                every: 12,
                count: 1,
                taken: 0,
                waiting: false,
            }),
            tab: Tab::RunMany,
            // A fine-tuned tab implies --debug.
            debug: true,
            canopy: view::draw::canopy::CanopyFade::Auto,
        })
    );
    assert_eq!(
        read("--debug duel").map(|args| args.debug),
        Ok(true),
        "--debug is the fine-tuned controls"
    );
    assert_eq!(read("duel").map(|args| args.debug), Ok(false));
    assert_eq!(
        read("--canopy-fade off duel").map(|args| args.canopy),
        Ok(view::draw::canopy::CanopyFade::Off),
        "--canopy-fade off is the big-battle switch"
    );
    assert!(read("--canopy-fade sometimes duel").is_err());
    let sequence = read("--shot frame.png --at-step 600 --shot-every 12 --shot-count 24 duel")
        .ok()
        .and_then(|args| args.shot);
    assert_eq!(
        sequence
            .as_ref()
            .map(|shot| (shot.due(), shot.frame_path(3))),
        Some((Some(600), "frame-003.png".into())),
        "a sequence numbers its frames from the asked step"
    );
    for wrong in [
        "--shot",
        "--at-step 3",
        "--shot a.png --at-step soon",
        "--shot-count 24 duel",
        "--shot a.png --shot-count 0 duel",
        "--panel tools",
        "duel crowd-500",
        "--sho a.png",
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
}

/// A frame, a sixtieth of a second after the last.
fn timed_frame(app: &mut App) {
    app.world_mut()
        .resource_mut::<Time<Real>>()
        .advance_by(std::time::Duration::from_millis(16));
    frame(app);
}

/// The left button, as the computer reports it and as the fight gathers it.
fn left_button(app: &mut App, down: bool) {
    let world = app.world_mut();
    let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
    if down {
        mouse.press(MouseButton::Left);
    } else {
        mouse.release(MouseButton::Left);
    }
    world.resource_mut::<InputLatch>().frame(RawInput {
        primary_down: down,
        focused: true,
        ..RawInput::default()
    });
}

#[test]
fn a_click_is_logged_with_its_time_and_steps() -> Result<(), String> {
    let (mut app, folder) = logged("click")?;
    start(&mut app);
    timed_frame(&mut app);
    left_button(&mut app, true);
    for _ in 0..8 {
        timed_frame(&mut app);
    }
    left_button(&mut app, false);
    for _ in 0..30 {
        timed_frame(&mut app);
    }
    let account = account_in(&folder)?;
    assert!(
        account.contains("attack: button held 128 ms (0 steps"),
        "{account}"
    );
    Ok(())
}

#[test]
fn closing_the_sandbox_ends_the_log() -> Result<(), String> {
    let (mut app, folder) = logged("quit")?;
    start(&mut app);
    frame(&mut app);
    app.world_mut().write_message(AppExit::Success);
    app.world_mut().run_schedule(Last);
    let account = account_in(&folder)?;
    assert!(
        account.contains("Ended: the sandbox was closed"),
        "{account}"
    );
    Ok(())
}

#[test]
fn a_played_fight_leaves_a_log_that_replays() -> Result<(), String> {
    let (mut app, folder) = logged("played")?;
    frame(&mut app);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    for i in 0..120 {
        frame(&mut app);
        if i == 40 {
            let tuned = Tuning {
                walk_speed: 5.5,
                ..app.world().resource::<Game>().0.tuning.clone()
            };
            act(&mut app, Action::Tune(Box::new(tuned)))?;
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .release(MouseButton::Left);
        }
    }
    act(&mut app, Action::Restart)?;
    let account = account_in(&folder)?;
    for said in [
        "replays exactly",
        "the tuning was changed",
        "Ended: restarted",
    ] {
        assert!(account.contains(said), "no `{said}` in:\n{account}");
    }
    Ok(())
}

/// The controller's fighting buttons as the computer reports them and as the
/// fight gathers them.
fn pad_holds(app: &mut App, pad: RawPad) {
    let world = app.world_mut();
    let mut pads = world.query::<&mut Gamepad>();
    for mut on in pads.iter_mut(world) {
        for (button, down) in [
            (GamepadButton::RightTrigger, pad.primary_down),
            (GamepadButton::RightTrigger2, pad.secondary_down),
            (GamepadButton::LeftTrigger, pad.guard_down),
            (GamepadButton::South, pad.dodge_down),
            (GamepadButton::West, pad.shove_down),
        ] {
            if down {
                on.digital_mut().press(button);
            } else {
                on.digital_mut().release(button);
            }
        }
    }
    world.resource_mut::<InputLatch>().frame(RawInput {
        focused: true,
        pad,
        ..RawInput::default()
    });
}

const RB: RawPad = RawPad {
    primary_down: true,
    secondary_down: false,
    guard_down: false,
    dodge_down: false,
    shove_down: false,
    pick_prev_down: false,
    pick_next_down: false,
    order_down: false,
    fire_down: false,
};
const RT: RawPad = RawPad {
    primary_down: false,
    secondary_down: true,
    ..RB
};

/// One frame with `pad` down, and then `after` frames with nothing.
fn pad_taps(app: &mut App, pad: RawPad, after: u32) {
    pad_holds(app, pad);
    timed_frame(app);
    pad_holds(app, RawPad::default());
    for _ in 0..after {
        timed_frame(app);
    }
}

fn with_a_pad(test: &str) -> Result<(App, PathBuf, Entity), String> {
    let (mut app, folder) = logged(test)?;
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    start(&mut app);
    Ok((app, folder, pad))
}

fn assert_says(account: &str, lines: &[&str]) {
    for line in lines {
        assert!(account.contains(line), "no `{line}` in:\n{account}");
    }
}

#[test]
fn the_controller_is_logged_as_it_was_pressed() -> Result<(), String> {
    let (mut app, folder, _) = with_a_pad("pad")?;
    pad_taps(&mut app, RT, 5);
    pad_taps(&mut app, RB, 100);
    let guard_and_dodge = RawPad {
        guard_down: true,
        dodge_down: true,
        ..RawPad::default()
    };
    pad_taps(&mut app, guard_and_dodge, 5);
    let path = log::latest(&folder)?;
    let written = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    for button in ["Heavy", "Attack", "Guard", "Dodge"] {
        let line = format!("button:{button},device:Pad,down:true");
        assert!(written.contains(&line), "no `{line}` in:\n{written}");
    }
    assert_says(
        &account_in(&folder)?,
        &[
            "attack: heavy button (right trigger) held 16 ms -> HEAVY, swung\n",
            "press: quick button (right bumper) held 16 ms -> started nothing, you were busy",
        ],
    );
    Ok(())
}

#[test]
fn the_shove_buttons_are_logged() -> Result<(), String> {
    let (mut app, folder, _) = with_a_pad("shove")?;
    let x = RawPad {
        shove_down: true,
        ..RawPad::default()
    };
    pad_taps(&mut app, x, 5);
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyF);
    timed_frame(&mut app);
    let path = log::latest(&folder)?;
    let written = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    for device in ["Pad", "Desk"] {
        let line = format!("button:Shove,device:{device},down:true");
        assert!(written.contains(&line), "no `{line}` in:\n{written}");
    }
    Ok(())
}

#[test]
fn a_trigger_and_bumper_on_one_step_are_told_as_one_heavy() -> Result<(), String> {
    let (mut app, folder, _) = with_a_pad("together")?;
    pad_holds(&mut app, RT);
    // A drawn frame with no step in it, so the bumper is logged after.
    app.world_mut().run_schedule(PreUpdate);
    let world = app.world_mut();
    for mut pad in world.query::<&mut Gamepad>().iter_mut(world) {
        pad.digital_mut().clear();
    }
    let both = RawPad {
        primary_down: true,
        ..RT
    };
    pad_taps(&mut app, both, 100);
    assert_says(
        &account_in(&folder)?,
        &[
            "attack: heavy button (right trigger) held 32 ms -> HEAVY, swung\n",
            "press: quick button (right bumper) -> no attack of its own",
        ],
    );
    Ok(())
}

#[test]
fn a_bumper_after_a_waiting_trigger_is_told_as_folded_into_it() -> Result<(), String> {
    let (mut app, folder, _) = with_a_pad("waiting")?;
    // A quick, then both asked for late in its 33 steps.
    pad_taps(&mut app, RB, 26);
    pad_taps(&mut app, RT, 2);
    pad_taps(&mut app, RB, 100);
    assert_says(
        &account_in(&folder)?,
        &[
            "attack: heavy button (right trigger) held 16 ms, pressed",
            "-> HEAVY, swung\n",
            "press: quick button (right bumper) held 16 ms -> no attack of its own: the \
             heavy button's attack was already waiting",
        ],
    );
    Ok(())
}

#[test]
fn losing_the_controller_in_use_holds_the_fight_and_is_logged() -> Result<(), String> {
    let (mut app, folder, pad) = with_a_pad("lost")?;
    pad_taps(&mut app, RB, 3);
    app.world_mut().entity_mut(pad).remove::<Gamepad>();
    let held = frame(&mut app);
    assert_eq!(frame(&mut app), held, "the fight went on without the pad");
    let said = app.world().resource::<Game>().0.message.clone();
    assert_eq!(said.as_deref(), Some(PAD_LOST));
    press(&mut app, KeyCode::KeyW);
    frame(&mut app);
    assert!(frame(&mut app) > held, "a press did not go on");
    assert_eq!(app.world().resource::<Game>().0.message, None);
    assert_says(&account_in(&folder)?, &["the controller disconnected"]);
    Ok(())
}

#[test]
fn a_spare_controller_dropping_out_does_not_stop_a_mouse_fight() -> Result<(), String> {
    let mut app = sandbox()?;
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    start(&mut app);
    let before = frame(&mut app);
    app.world_mut().entity_mut(pad).remove::<Gamepad>();
    frame(&mut app);
    assert!(frame(&mut app) > before, "the fight was held");
    Ok(())
}

// --- M6 part 6: command UI scenarios and seats (red first) ---

#[test]
fn company_scenarios_are_one_enemy_squad_against_a_composition() -> Result<(), String> {
    use sim::company::SquadId;
    use sim::fighter::Side;
    use sim::troops::TroopKind;
    use sim::world::World as Fight;

    let cases: [(&str, &[(TroopKind, usize)]); 3] = [
        (
            "company-mixed",
            &[
                (TroopKind::Shield, 4),
                (TroopKind::Warrior, 4),
                (TroopKind::Archer, 6),
            ],
        ),
        (
            "company-shield-archer",
            &[(TroopKind::Shield, 5), (TroopKind::Archer, 6)],
        ),
        (
            "company-archers-hold",
            &[(TroopKind::Shield, 4), (TroopKind::Archer, 12)],
        ),
    ];
    for (name, blue) in cases {
        let path = Path::new(SCENARIOS).join(format!("{name}.ron"));
        let file = ScenarioFile::load(&path).map_err(|e| format!("{name}: {e}"))?;
        assert!(file.player.is_some(), "{name} is not offered in the panel");
        let scenario = file.expand(1);
        let world = Fight::new(&scenario, Tuning::default(), 1);
        let snapshot = world.company_snapshot();
        let red: Vec<_> = snapshot
            .squads
            .iter()
            .filter(|s| s.side == Side::Red)
            .collect();
        assert_eq!(red.len(), 1, "{name}: the enemy is not one squad");
        for &(kind, count) in blue {
            let got: usize = snapshot
                .squads
                .iter()
                .filter(|s| s.side == Side::Blue)
                .filter(|s| {
                    s.members.first().is_some_and(|id| {
                        world
                            .fighters
                            .iter()
                            .find(|f| f.id == *id)
                            .is_some_and(|f| f.troop == kind)
                    })
                })
                .map(|s| s.members.len())
                .sum();
            assert_eq!(got, count, "{name}: wrong {kind:?} count");
        }
        // Near contact: the two lines start within bow-and-charge reach,
        // not a walk apart.
        let blue_x = world
            .fighters
            .iter()
            .filter(|f| f.side == Side::Blue)
            .map(|f| f.pos.x)
            .fold(f32::MIN, f32::max);
        let red_x = world
            .fighters
            .iter()
            .filter(|f| f.side == Side::Red)
            .map(|f| f.pos.x)
            .fold(f32::MAX, f32::min);
        assert!(red_x - blue_x < 20.0, "{name} starts too far apart");
        let _ = SquadId(0);
    }
    Ok(())
}

#[test]
fn possess_then_release_leaves_the_squad_order_standing() -> Result<(), String> {
    use session::Seat;
    use sim::company::SquadOrder;

    let path = Path::new(SCENARIOS).join("company-mixed.ron");
    let file = ScenarioFile::load(&path)?;
    let mut session = Session::from_file(file, Tuning::default(), 1);
    let (mut world, mut driver) = session.restart();
    let squad = world.company_snapshot().squads[0].id;
    assert!(world.issue_squad_order(squad, SquadOrder::Advance));
    let before = world.squad(squad).ok_or("no squad")?.clone();
    // Possess a soldier of another squad, then come back to command.
    let archer = *world
        .company_snapshot()
        .squads
        .iter()
        .find(|s| s.id != squad && s.side == sim::fighter::Side::Blue)
        .and_then(|s| s.members.first())
        .ok_or("no second blue squad")?;
    session.possess(&world, &mut driver, archer);
    assert_eq!(session.seat(), Seat::Possessed(archer));
    assert_eq!(driver.possessed, Some(archer));
    let returned = session.return_to_command(&world, &mut driver);
    assert_eq!(session.seat(), Seat::Command);
    assert_eq!(driver.possessed, None);
    assert!(returned.is_empty(), "adoptions invented: {returned:?}");
    let after = world.squad(squad).ok_or("squad gone")?;
    assert_eq!(after.order, before.order, "the order was countermanded");
    assert_eq!(
        after.commitment_until, before.commitment_until,
        "the commitment tick moved"
    );
    Ok(())
}

#[test]
fn the_music_is_told_where_the_fight_is_and_when_it_is_held() -> Result<(), String> {
    let mut app = sandbox()?;
    act(&mut app, Action::Place(Some("jungle".to_owned())))?;
    app.world_mut().resource_mut::<Game>().0.paused = true;
    app.update();
    let told = app.world().resource::<view::music::Setting>();
    assert_eq!(told.places, ["jungle"]);
    assert!(!told.held, "planning is not a fight held");
    app.world_mut().resource_mut::<SimState>().world.tick = 1;
    app.update();
    assert!(app.world().resource::<view::music::Setting>().held);
    let mut sim = app.world_mut().resource_mut::<SimState>();
    let red = sim
        .world
        .fighters
        .iter()
        .find(|f| f.side == sim::fighter::Side::Red);
    sim.driver.possessed = Some(red.ok_or("no red")?.id);
    app.update();
    let told = app.world().resource::<view::music::Setting>();
    assert_eq!(told.side, Some(sim::fighter::Side::Red));
    Ok(())
}

#[test]
fn the_music_takes_its_place_from_the_ground() -> Result<(), String> {
    let mut app = sandbox()?;
    app.update();
    let told = |app: &App| {
        app.world()
            .resource::<view::music::Setting>()
            .places
            .clone()
    };
    assert!(told(&app).is_empty(), "a flat duel has a place");
    let woods = sim::terrain::Terrain::new(2.0, 10, 10, sim::terrain::TerrainKind::Forest);
    app.world_mut().resource_mut::<SimState>().world.terrain = Some(woods);
    app.update();
    assert_eq!(told(&app), ["forest", "grassland"]);
    Ok(())
}

#[test]
fn a_seat_swapped_while_paused_leaves_the_fallen_body_behind() -> Result<(), String> {
    let mut app = sandbox()?;
    app.world_mut().resource_mut::<Game>().0.paused = true;
    let side = |app: &App| app.world().resource::<view::music::Setting>().side;
    let mut sim = app.world_mut().resource_mut::<SimState>();
    let red = sim
        .world
        .fighters
        .iter_mut()
        .find(|f| f.side == sim::fighter::Side::Red);
    let red = red.ok_or("no red")?;
    red.stance = sim::fighter::Stance::Down;
    let red = red.id;
    let blue = sim
        .world
        .fighters
        .iter()
        .find(|f| f.side == sim::fighter::Side::Blue);
    let blue = blue.ok_or("no blue")?.id;
    sim.driver.possessed = Some(red);
    app.world_mut()
        .resource_scope(|world, mut game: Mut<Game>| {
            let sim = &mut *world.resource_mut::<SimState>();
            game.0.after_step(&sim.world, &mut sim.driver);
        });
    app.update();
    assert_eq!(side(&app), Some(sim::fighter::Side::Red));
    // Q, as the view does it: into a fighter, and out again.
    for seat in [Some(blue), None] {
        app.world_mut().resource_mut::<SimState>().driver.possessed = seat;
        app.update();
    }
    assert_eq!(side(&app), Some(sim::fighter::Side::Blue));
    Ok(())
}
