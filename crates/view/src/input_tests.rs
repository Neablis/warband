use bevy::camera::RenderTargetInfo;
use bevy::ecs::system::RunSystemOnce;
use sim::combat::Event;
use sim::command::orders;
use sim::driver::Driver;
use sim::fighter::FighterId;
use sim::scenario::by_name;
use sim::tuning::Tuning;

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::window::PrimaryWindow;
use sim::world::World as Fight;

use super::gather::pad_aim;
use super::*;
use crate::SimState;
use crate::draw::{Zoom, to_pixels};
use crate::feel::Shake;

/// A world holding what `gather` reads, with a focused window.
fn screen() -> World {
    let mut world = World::new();
    world.init_resource::<ButtonInput<KeyCode>>();
    world.init_resource::<ButtonInput<MouseButton>>();
    world.init_resource::<PointerOverPanel>();
    world.init_resource::<InputLatch>();
    world.init_resource::<Shake>();
    world.spawn((Window::default(), PrimaryWindow));
    world.spawn((Camera::default(), GlobalTransform::default()));
    world
}

fn read(world: &mut World) -> Result<(), String> {
    world.run_system_once(gather).map_err(|e| e.to_string())
}

#[test]
fn a_tap_within_one_frame_is_gathered() -> Result<(), String> {
    let mut world = screen();
    let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
    mouse.press(MouseButton::Left);
    mouse.release(MouseButton::Left);
    let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::Space);
    keys.release(KeyCode::Space);
    read(&mut world)?;
    let command = world.resource_mut::<InputLatch>().take();
    assert!(command.attack_pressed, "a tapped click was lost");
    assert!(command.dodge_pressed, "a tapped dodge was lost");
    Ok(())
}

#[test]
fn an_unfocused_window_is_gathered_as_released() -> Result<(), String> {
    let mut world = screen();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::ShiftLeft);
    read(&mut world)?;
    assert!(world.resource_mut::<InputLatch>().take().guard);
    let mut window = world.query::<&mut Window>();
    window
        .single_mut(&mut world)
        .map_err(|e| e.to_string())?
        .focused = false;
    read(&mut world)?;
    let command = world.resource_mut::<InputLatch>().take();
    assert!(!command.guard, "the guard stuck without focus");
    Ok(())
}

/// Where the person aims with a still hand, the view jolted by `metres`.
fn aim_with_shake(metres: f32) -> Result<Vec2, String> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = Fight::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&fight, 7);
    driver.possessed = Some(FighterId(0));
    let mut shake = Shake::default();
    shake.jolt(metres);
    // The view as the last frame drew it: over the middle, jolted.
    let drawn = to_pixels(shake.offset()).extend(0.0);
    let mut world = screen();
    world.insert_resource(shake);
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    let mut window = world.query::<&mut Window>();
    window
        .single_mut(&mut world)
        .map_err(|e| e.to_string())?
        .set_cursor_position(Some(Vec2::new(700.0, 300.0)));
    let mut cameras = world.query::<(&mut Camera, &mut GlobalTransform)>();
    let (mut camera, mut transform) = cameras.single_mut(&mut world).map_err(|e| e.to_string())?;
    camera.computed.target_info = Some(RenderTargetInfo {
        physical_size: UVec2::new(1280, 720),
        scale_factor: 1.0,
    });
    // 320 by 180 art pixels in view, as at four screen pixels to one.
    camera.computed.clip_from_view = Mat4::from_scale(Vec3::new(1.0 / 160.0, 1.0 / 90.0, 0.001));
    *transform = GlobalTransform::from_translation(drawn);
    read(&mut world)?;
    Ok(world.resource_mut::<InputLatch>().take().face)
}

#[test]
fn camera_shake_does_not_move_the_aim() -> Result<(), String> {
    let still = aim_with_shake(0.0)?;
    let shaken = aim_with_shake(0.35)?;
    assert_ne!(still, Vec2::ZERO, "nothing was aimed at");
    assert!(
        still.distance(shaken) < 1e-3,
        "aim moved from {still} to {shaken}"
    );
    Ok(())
}

#[test]
fn a_button_down_on_return_does_nothing() {
    let mut latch = InputLatch::default();
    latch.frame(RawInput {
        focused: false,
        ..attacking()
    });
    let both = RawInput {
        guard_down: true,
        ..attacking()
    };
    latch.frame(both);
    latch.frame(both);
    let command = latch.take();
    assert!(!command.attack_pressed, "the returning click attacked");
    assert!(!command.attack_held && !command.guard);
    latch.frame(idle());
    latch.frame(attacking());
    assert!(latch.take().attack_pressed, "the next click was lost");
}

fn idle() -> RawInput {
    RawInput {
        focused: true,
        ..RawInput::default()
    }
}

fn attacking() -> RawInput {
    RawInput {
        primary_down: true,
        ..idle()
    }
}

#[test]
fn click_between_steps_is_kept() {
    let mut latch = InputLatch::default();
    latch.frame(attacking());
    latch.frame(idle());
    let command = latch.take();
    assert!(command.attack_pressed, "the click was lost");
    assert!(!command.attack_held);
}

#[test]
fn a_press_is_delivered_once() {
    let mut latch = InputLatch::default();
    latch.frame(RawInput {
        dodge_down: true,
        ..attacking()
    });
    let first = latch.take();
    let second = latch.take();
    assert!(first.attack_pressed && first.dodge_pressed);
    assert!(!second.attack_pressed, "the attack was pressed twice");
    assert!(!second.dodge_pressed, "the dodge was pressed twice");
}

#[test]
fn holding_reports_held_every_step() {
    let mut latch = InputLatch::default();
    let held = RawInput {
        guard_down: true,
        secondary_down: true,
        ..idle()
    };
    latch.frame(held);
    // A slow frame runs several steps, with no new frame between them.
    for step in 0..3 {
        let command = latch.take();
        assert!(command.attack_held, "attack not held on step {step}");
        assert!(command.guard, "guard not held on step {step}");
    }
}

#[test]
fn losing_focus_releases_everything() {
    let mut latch = InputLatch::default();
    let all = RawInput {
        mv: Vec2::X,
        guard_down: true,
        dodge_down: true,
        ..attacking()
    };
    latch.frame(all);
    latch.frame(RawInput {
        focused: false,
        ..all
    });
    let command = latch.take();
    assert!(!command.guard, "guard is stuck up");
    assert!(!command.attack_held, "attack is stuck down");
    assert_eq!(command, Command::default());
}

#[test]
fn clicks_on_the_panel_do_not_attack() {
    let mut latch = InputLatch::default();
    latch.frame(RawInput {
        over_panel: true,
        ..attacking()
    });
    // Dragged off the panel with the button still down.
    latch.frame(attacking());
    let command = latch.take();
    assert!(!command.attack_pressed, "a panel click attacked");
    assert!(!command.attack_held);
    latch.frame(idle());
    latch.frame(attacking());
    assert!(latch.take().attack_pressed, "the next click was lost");
}

fn trigger() -> RawInput {
    RawInput {
        pad: RawPad {
            secondary_down: true,
            ..RawPad::default()
        },
        ..idle()
    }
}

fn bumper() -> RawInput {
    RawInput {
        pad: RawPad {
            primary_down: true,
            ..RawPad::default()
        },
        ..idle()
    }
}

/// A duel with the person's fighter and an opponent who stands still.
struct Bout(Fight);

impl Bout {
    fn new() -> Result<Bout, &'static str> {
        let scenario = by_name("duel").ok_or("no duel")?;
        Ok(Bout(Fight::new(&scenario, Tuning::default(), 7)))
    }

    /// One step as the sandbox takes it: the command, then the settling.
    fn step(&mut self, latch: &mut InputLatch) -> Vec<Event> {
        let commands = orders([(FighterId(0), latch.take())]);
        let mut events = Vec::new();
        self.0.step(&commands, &mut events);
        latch.settle(self.0.fighters.first());
        events
    }

    /// The kinds of attack the person's fighter swung in `steps` steps.
    fn swings(&mut self, latch: &mut InputLatch, steps: u32) -> Vec<AttackKind> {
        (0..steps)
            .flat_map(|_| self.step(latch))
            .filter_map(|e| match e {
                Event::Swung {
                    who: FighterId(0),
                    kind,
                } => Some(kind),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn a_brief_trigger_pull_is_a_heavy() -> Result<(), &'static str> {
    let mut bout = Bout::new()?;
    let mut latch = InputLatch::default();
    latch.frame(trigger());
    latch.frame(idle());
    assert_eq!(bout.swings(&mut latch, 60), [AttackKind::Heavy]);
    assert!(!latch.take().attack_held, "the attack is still held");
    Ok(())
}

#[test]
fn a_held_bumper_is_a_quick() -> Result<(), &'static str> {
    let mut bout = Bout::new()?;
    let mut latch = InputLatch::default();
    latch.frame(bumper());
    assert_eq!(bout.swings(&mut latch, 60), [AttackKind::Quick]);
    Ok(())
}

#[test]
fn a_bumper_after_a_lost_trigger_pull_is_a_quick() -> Result<(), &'static str> {
    let mut bout = Bout::new()?;
    let mut latch = InputLatch::default();
    // Too tired for any attack, so the pull comes to nothing.
    bout.0.fighters.first_mut().ok_or("no one")?.stamina = 0.0;
    latch.frame(trigger());
    latch.frame(idle());
    assert_eq!(bout.swings(&mut latch, 1), []);
    bout.0.fighters.first_mut().ok_or("no one")?.stamina = 100.0;
    // Not a press: a later attack that began without one must not be held.
    assert!(!latch.take().attack_held, "the lost pull is still held");
    Ok(())
}

#[test]
fn a_trigger_pulled_while_busy_is_still_a_heavy() -> Result<(), &'static str> {
    let mut bout = Bout::new()?;
    let mut latch = InputLatch::default();
    latch.frame(bumper());
    latch.frame(idle());
    // 33 steps of quick: the pull comes in its recovery and waits.
    assert_eq!(bout.swings(&mut latch, 26), [AttackKind::Quick]);
    latch.frame(trigger());
    latch.frame(idle());
    assert_eq!(bout.swings(&mut latch, 80), [AttackKind::Heavy]);
    Ok(())
}

#[test]
fn the_trigger_is_not_downgraded_before_a_step_has_seen_it() {
    for later in [bumper(), attacking()] {
        let mut latch = InputLatch::default();
        latch.frame(trigger());
        latch.frame(later);
        assert!(latch.take().attack_held, "{later:?} took the heavy back");
    }
    // Both in one frame.
    let mut latch = InputLatch::default();
    latch.frame(RawInput {
        pad: RawPad {
            primary_down: true,
            secondary_down: true,
            ..RawPad::default()
        },
        ..idle()
    });
    assert!(latch.take().attack_held, "the bumper won the tie");
}

#[test]
fn a_later_bumper_or_click_leaves_a_started_heavy_alone() -> Result<(), &'static str> {
    for later in [bumper(), attacking()] {
        let mut bout = Bout::new()?;
        let mut latch = InputLatch::default();
        latch.frame(trigger());
        latch.frame(idle());
        assert_eq!(bout.swings(&mut latch, 5), []);
        latch.frame(later);
        latch.frame(idle());
        assert_eq!(
            bout.swings(&mut latch, 100),
            [AttackKind::Heavy],
            "{later:?}"
        );
    }
    Ok(())
}

#[test]
fn a_bumper_kept_past_the_triggers_heavy_is_a_quick() -> Result<(), &'static str> {
    let mut bout = Bout::new()?;
    // A short heavy and a long memory, both of which the panel allows.
    let tuning = &mut bout.0.tuning;
    tuning.press_memory_steps = 60;
    tuning.heavy.windup = 20;
    tuning.heavy.active = 1;
    tuning.heavy.recovery = 1;
    tuning.validate().map_err(|_| "no such tuning")?;
    let mut latch = InputLatch::default();
    latch.frame(trigger());
    latch.frame(idle());
    assert_eq!(bout.swings(&mut latch, 5), []);
    latch.frame(bumper());
    latch.frame(idle());
    let swung = bout.swings(&mut latch, 200);
    assert_eq!(swung, [AttackKind::Heavy, AttackKind::Quick]);
    Ok(())
}

#[test]
fn a_bumper_late_in_a_heavy_is_the_next_attack_and_a_quick() -> Result<(), &'static str> {
    let mut bout = Bout::new()?;
    let mut latch = InputLatch::default();
    latch.frame(trigger());
    latch.frame(idle());
    for _ in 0..200 {
        bout.step(&mut latch);
        let stance = bout.0.fighters.first().map(|f| f.stance);
        if matches!(stance, Some(Stance::Recovery { left }) if left <= 5) {
            break;
        }
    }
    latch.frame(bumper());
    latch.frame(idle());
    assert_eq!(bout.swings(&mut latch, 80), [AttackKind::Quick]);
    Ok(())
}

#[test]
fn losing_focus_releases_the_controller() {
    let mut latch = InputLatch::default();
    let all = RawInput {
        pad: RawPad {
            primary_down: true,
            secondary_down: true,
            guard_down: true,
            dodge_down: true,
            shove_down: true,
            pick_prev_down: true,
            pick_next_down: true,
            order_down: true,
            fire_down: true,
        },
        ..idle()
    };
    latch.frame(all);
    latch.frame(RawInput {
        focused: false,
        ..all
    });
    assert_eq!(latch.take(), Command::default(), "something is stuck");
    // Still down on the way back.
    latch.frame(all);
    assert_eq!(latch.take(), Command::default(), "the return pressed it");
}

#[test]
fn a_controller_guards_while_the_cursor_rests_on_a_panel() {
    let mut latch = InputLatch::default();
    latch.frame(RawInput {
        over_panel: true,
        pad: RawPad {
            guard_down: true,
            primary_down: true,
            ..RawPad::default()
        },
        ..idle()
    });
    let command = latch.take();
    assert!(command.guard && command.attack_pressed);
}

fn walking(mv: Vec2) -> RawInput {
    RawInput { mv, ..idle() }
}

#[test]
fn losing_focus_does_not_revive_a_walk_let_go() {
    let mut latch = InputLatch::default();
    latch.frame(walking(Vec2::X));
    latch.let_go();
    latch.frame(RawInput {
        focused: false,
        ..walking(Vec2::X)
    });
    latch.frame(walking(Vec2::X));
    assert_eq!(latch.take().mv, Vec2::ZERO);
}

#[test]
fn a_held_stick_that_wavers_does_not_walk() {
    // From a little to one side, and from dead straight, to a little to the other.
    for held in [0.02, 0.0] {
        let mut latch = InputLatch::default();
        latch.frame(walking(Vec2::new(held, 1.0)));
        latch.let_go();
        latch.frame(walking(Vec2::new(held, 1.0)));
        latch.frame(walking(Vec2::new(-0.02, 1.0)));
        assert_eq!(latch.take().mv, Vec2::ZERO, "held at {held}");
    }
}

#[test]
fn a_stick_rolled_from_up_to_right_walks_right() {
    let mut latch = InputLatch::default();
    latch.frame(walking(Vec2::new(0.02, 1.0)));
    latch.let_go();
    latch.frame(walking(Vec2::new(1.0, 0.02)));
    assert_eq!(latch.take().mv, Vec2::X);
}

#[test]
fn a_gentle_walk_let_go_stays_stopped() {
    // Past the dead zone, though neither part is as much as a stick strays by.
    let held = walking(Vec2::new(0.15, 0.18));
    let mut latch = InputLatch::default();
    latch.frame(held);
    latch.let_go();
    latch.frame(held);
    assert_eq!(latch.take().mv, Vec2::ZERO);
}

#[test]
fn a_sliver_held_over_stays_stopped_as_it_grows() {
    // A waver across what a stick strays by, and a gentle walk pushed harder.
    for (held, then) in [([0.19, 0.98], [0.21, 0.98]), ([0.15, 0.18], [0.64, 0.77])] {
        let mut latch = InputLatch::default();
        latch.frame(walking(held.into()));
        latch.let_go();
        latch.frame(walking(then.into()));
        assert_eq!(latch.take().mv, Vec2::ZERO, "held at {held:?}");
    }
}

#[test]
fn a_small_waver_about_the_diagonal_does_not_restart_a_walk() {
    for path in [
        [[0.19, 0.21], [0.21, 0.19], [0.19, 0.21]],
        [[0.17, 0.18], [0.18, 0.17], [0.64, 0.77]],
        [[0.15, 0.18], [0.15, 0.18], [0.78, 0.62]],
    ] {
        let mut latch = InputLatch::default();
        latch.frame(walking(path[0].into()));
        latch.let_go();
        for mv in path {
            latch.frame(walking(mv.into()));
            assert_eq!(latch.take().mv, Vec2::ZERO, "at {mv:?} of {path:?}");
        }
    }
}

/// Only beside a part that is more than a sliver is a sliver a stick straying.
#[test]
fn a_stick_eased_off_and_pushed_again_stays_stopped() {
    let mut latch = InputLatch::default();
    latch.frame(walking(Vec2::new(0.7, 0.7)));
    latch.let_go();
    latch.frame(walking(Vec2::new(0.1, 0.15)));
    latch.frame(walking(Vec2::new(0.9, 0.1)));
    assert_eq!(latch.take().mv, Vec2::ZERO);
}

#[test]
fn a_part_that_sinks_to_a_sliver_does_not_come_back_alive() {
    let mut latch = InputLatch::default();
    latch.frame(walking(Vec2::new(0.21, 0.98)));
    latch.let_go();
    latch.frame(walking(Vec2::new(0.19, 0.98)));
    latch.frame(walking(Vec2::new(0.21, 0.98)));
    assert_eq!(latch.take().mv, Vec2::ZERO);
}

#[test]
fn a_stick_rolled_away_and_back_walks_the_old_way_again() {
    let held = Vec2::new(0.1, 1.0);
    let mut latch = InputLatch::default();
    latch.frame(walking(held));
    latch.let_go();
    latch.frame(walking(Vec2::new(1.0, 0.1)));
    latch.frame(walking(held));
    assert_eq!(latch.take().mv, held);
}

#[test]
fn a_direction_pressed_afresh_counts_while_another_is_still_stale() {
    let mut latch = InputLatch::default();
    latch.frame(walking(Vec2::Y));
    latch.let_go();
    latch.frame(walking(Vec2::Y));
    assert_eq!(latch.take().mv, Vec2::ZERO, "the old walk carried over");
    latch.frame(walking(Vec2::ONE));
    assert_eq!(latch.take().mv, Vec2::X, "the new key was ignored");
    // The old key let go, with no frame of nothing held, and pressed again.
    latch.frame(walking(Vec2::X));
    latch.frame(walking(Vec2::ONE));
    assert_eq!(latch.take().mv, Vec2::ONE, "pressed again, it was ignored");
}

/// `screen`, with a duel the person is in and a controller plugged in.
fn with_pad() -> Result<(World, Entity), &'static str> {
    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = Fight::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&fight, 7);
    driver.possessed = Some(FighterId(0));
    let mut world = screen();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    let pad = world.spawn(Gamepad::default()).id();
    Ok((world, pad))
}

fn tilt(world: &mut World, pad: Entity, axis: GamepadAxis, value: f32) {
    if let Some(mut pad) = world.get_mut::<Gamepad>(pad) {
        pad.analog_mut().set(axis, value);
    }
}

fn gathered(world: &mut World) -> Result<Command, String> {
    read(world)?;
    Ok(world.resource_mut::<InputLatch>().take())
}

#[test]
fn f_shoves() -> Result<(), String> {
    let mut world = screen();
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyF);
    let command = gathered(&mut world)?;
    assert!(command.shove_pressed, "F did not shove");
    assert!(!command.attack_pressed, "F attacked");
    Ok(())
}

#[test]
fn x_on_the_pad_shoves() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    if let Some(mut pad) = world.get_mut::<Gamepad>(pad) {
        pad.digital_mut().press(GamepadButton::West);
    }
    let command = gathered(&mut world)?;
    assert!(command.shove_pressed, "X did not shove");
    assert!(!command.attack_pressed, "X attacked");
    assert!(world.resource::<InputLatch>().on_pad(), "X is not the pad");
    Ok(())
}

#[test]
fn a_short_press_still_shoves() {
    let key = RawInput {
        shove_down: true,
        ..idle()
    };
    let pad = RawInput {
        pad: RawPad {
            shove_down: true,
            ..RawPad::default()
        },
        ..idle()
    };
    for press in [key, pad] {
        let mut latch = InputLatch::default();
        latch.frame(press);
        latch.frame(idle());
        assert!(latch.take().shove_pressed, "the press was lost: {press:?}");
        assert!(!latch.take().shove_pressed, "it shoved twice: {press:?}");
    }
}

/// As after a pause or a change of fighter.
#[test]
fn a_swallowed_press_does_not_shove() {
    let key = RawInput {
        shove_down: true,
        ..idle()
    };
    let pad = RawInput {
        pad: RawPad {
            shove_down: true,
            ..RawPad::default()
        },
        ..idle()
    };
    for press in [key, pad] {
        let mut latch = InputLatch::default();
        latch.frame(press);
        latch.swallow();
        assert!(!latch.take().shove_pressed, "it shoved: {press:?}");
    }
}

#[test]
fn the_shove_key_says_the_hands_are_at_the_desk() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    set_down(&mut world, pad, GamepadButton::South, true);
    gathered(&mut world)?;
    assert!(world.resource::<InputLatch>().on_pad(), "not on the pad");
    set_down(&mut world, pad, GamepadButton::South, false);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyF);
    gathered(&mut world)?;
    assert!(!world.resource::<InputLatch>().on_pad(), "F was not heard");
    Ok(())
}

#[test]
fn the_controller_buttons_are_gathered() -> Result<(), String> {
    for (button, expect) in [
        (GamepadButton::LeftTrigger, (true, false, false, false)),
        (GamepadButton::RightTrigger, (true, true, false, false)),
        (GamepadButton::LeftTrigger2, (false, false, true, false)),
        (GamepadButton::South, (false, false, false, true)),
    ] {
        let (mut world, pad) = with_pad()?;
        if let Some(mut pad) = world.get_mut::<Gamepad>(pad) {
            pad.digital_mut().press(button);
        }
        let c = gathered(&mut world)?;
        let got = (c.attack_pressed, c.attack_held, c.guard, c.dodge_pressed);
        assert_eq!(got, expect, "{button:?}");
    }
    Ok(())
}

#[test]
fn a_pad_is_named_by_its_maker() {
    assert_eq!(pad_kind("Xbox Wireless Controller", None), PadKind::Xbox);
    assert_eq!(
        pad_kind("DualSense Wireless Controller", None),
        PadKind::PlayStation
    );
    assert_eq!(
        pad_kind("Wireless Controller", Some(0x054c)),
        PadKind::PlayStation
    );
    assert_eq!(
        pad_kind("Nintendo Switch Pro Controller", None),
        PadKind::Nintendo
    );
    assert_eq!(pad_kind("8BitDo Pro 2", Some(0x2dc8)), PadKind::Generic);
}

#[test]
fn the_device_follows_the_hands() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    assert_eq!(world.resource::<InputLatch>().device(), Device::Desk);
    set_down(&mut world, pad, GamepadButton::South, true);
    read(&mut world)?;
    assert_eq!(
        world.resource::<InputLatch>().device(),
        Device::Pad(PadKind::Xbox),
        "pad press not heard"
    );
    set_down(&mut world, pad, GamepadButton::South, false);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    read(&mut world)?;
    assert_eq!(
        world.resource::<InputLatch>().device(),
        Device::Desk,
        "key press not heard"
    );
    Ok(())
}

#[test]
fn the_pad_picks_orders_and_fire() {
    let press = |latch: &mut InputLatch, pad: RawPad| {
        latch.frame(RawInput { pad, ..idle() });
        latch.frame(idle());
        latch.take()
    };
    let mut latch = InputLatch::default();
    // D-pad right cycles the picked type: warrior, archer, shield.
    let command = press(
        &mut latch,
        RawPad {
            pick_next_down: true,
            ..RawPad::default()
        },
    );
    assert_eq!(latch.picked(), TroopKind::Archer);
    assert_eq!(command.order, None);
    // B cycles the picked type's order: hold, advance, fall back, hold.
    for want in [
        Order::Hold,
        Order::Advance,
        Order::FallBack,
        Order::Reserve,
        Order::Commit,
        Order::Hold,
    ] {
        let command = press(
            &mut latch,
            RawPad {
                order_down: true,
                ..RawPad::default()
            },
        );
        assert_eq!(command.order, Some((TroopKind::Archer, want)));
    }
    // View flips fire-anyway for the picked type.
    let command = press(
        &mut latch,
        RawPad {
            fire_down: true,
            ..RawPad::default()
        },
    );
    assert_eq!(command.fire_anyway, Some((TroopKind::Archer, true)));
    assert!(latch.on_pad(), "orders are not the pad");
}

#[test]
fn the_bumpers_choose_the_shot_kind() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    // Left bumper: flat. Right bumper: arcing. No toggle anywhere.
    set_down(&mut world, pad, GamepadButton::LeftTrigger, true);
    let flat = gathered(&mut world)?;
    assert!(flat.shoot_pressed && !flat.arcing, "LB did not shoot flat");
    set_down(&mut world, pad, GamepadButton::LeftTrigger, false);
    gathered(&mut world)?;
    set_down(&mut world, pad, GamepadButton::RightTrigger, true);
    let arcing = gathered(&mut world)?;
    assert!(arcing.shoot_pressed && arcing.arcing, "RB did not arc");
    // Y does nothing to the shot kind now.
    set_down(&mut world, pad, GamepadButton::RightTrigger, false);
    gathered(&mut world)?;
    set_down(&mut world, pad, GamepadButton::North, true);
    let after_y = gathered(&mut world)?;
    assert!(!after_y.shoot_pressed, "Y shot");
    Ok(())
}

#[test]
fn a_stick_lean_chooses_where_an_arcing_shot_lands() {
    // Aim is carried in pixels; metres are pixels over PIXELS_PER_METRE.
    let near = pad_aim(Vec2::new(0.25, 0.0)).length() / crate::figure::PIXELS_PER_METRE;
    let far = pad_aim(Vec2::X).length() / crate::figure::PIXELS_PER_METRE;
    assert!(
        far > near + 10.0,
        "lean does not choose range: {near} to {far}"
    );
    assert!(
        far <= 40.0 && near >= 12.0,
        "range {near}..{far} outside the bow"
    );
}

#[test]
fn sticks_move_and_aim_past_their_dead_zones() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    // Drift: inside both dead zones.
    tilt(&mut world, pad, GamepadAxis::LeftStickX, 0.15);
    tilt(&mut world, pad, GamepadAxis::RightStickY, 0.25);
    let resting = gathered(&mut world)?;
    assert_eq!(resting.mv, Vec2::ZERO, "drift walked");
    assert_eq!(resting.face, Vec2::ZERO, "drift turned");
    tilt(&mut world, pad, GamepadAxis::LeftStickX, -1.0);
    tilt(&mut world, pad, GamepadAxis::RightStickY, -1.0);
    let pushed = gathered(&mut world)?;
    assert_eq!(pushed.mv, Vec2::NEG_X);
    assert_eq!(pushed.face.normalize(), Vec2::NEG_Y);
    Ok(())
}

#[test]
fn a_released_right_stick_faces_the_nearest_enemy() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    {
        let mut sim = world.resource_mut::<SimState>();
        let fighters = &mut sim.world.fighters;
        // A second enemy, further off and listed first among them.
        let mut far = fighters.get(1).ok_or("no enemy")?.clone();
        far.id = FighterId(2);
        far.pos = Vec2::new(-9.0, 0.0);
        fighters.insert(1, far);
        fighters.get_mut(0).ok_or("no one")?.pos = Vec2::ZERO;
        fighters.get_mut(2).ok_or("no enemy")?.pos = Vec2::new(0.0, 3.0);
    }
    tilt(&mut world, pad, GamepadAxis::LeftStickX, 1.0);
    assert_eq!(gathered(&mut world)?.face.normalize(), Vec2::Y);
    Ok(())
}

#[test]
fn a_resting_mouse_leaves_the_aim_to_the_controller() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    let mut window = world.query::<&mut Window>();
    let mut cursor = |world: &mut World, x: f32| -> Result<(), String> {
        window
            .single_mut(world)
            .map_err(|e| e.to_string())?
            .set_cursor_position(Some(Vec2::new(x, 300.0)));
        Ok(())
    };
    cursor(&mut world, 700.0)?;
    read(&mut world)?;
    tilt(&mut world, pad, GamepadAxis::RightStickX, 1.0);
    assert_eq!(
        gathered(&mut world)?.face.normalize(),
        Vec2::X,
        "the stick did not aim"
    );
    tilt(&mut world, pad, GamepadAxis::RightStickX, 0.0);
    let auto = gathered(&mut world)?.face;
    assert_ne!(auto, Vec2::ZERO, "the resting cursor took the aim back");
    // Moved, the mouse has it again. This camera cannot place a cursor, so
    // its aim is none.
    cursor(&mut world, 100.0)?;
    assert_eq!(
        gathered(&mut world)?.face,
        Vec2::ZERO,
        "the mouse was ignored"
    );
    Ok(())
}

fn point_at(world: &mut World, x: f32) -> Result<(), String> {
    let mut window = world.query::<&mut Window>();
    window
        .single_mut(world)
        .map_err(|e| e.to_string())?
        .set_cursor_position(Some(Vec2::new(x, 300.0)));
    Ok(())
}

fn set_down(world: &mut World, pad: Entity, button: GamepadButton, down: bool) {
    if let Some(mut pad) = world.get_mut::<Gamepad>(pad) {
        pad.digital_mut().clear();
        if down {
            pad.digital_mut().press(button);
        } else {
            pad.digital_mut().release(button);
        }
    }
}

// This camera cannot place a cursor, so a zero face is the mouse aiming.

#[test]
fn walking_on_the_stick_leaves_a_resting_mouse_its_aim() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    point_at(&mut world, 700.0)?;
    read(&mut world)?;
    tilt(&mut world, pad, GamepadAxis::LeftStickX, 1.0);
    point_at(&mut world, 100.0)?;
    read(&mut world)?;
    assert_eq!(gathered(&mut world)?.face, Vec2::ZERO, "the stick took it");
    Ok(())
}

#[test]
fn a_brushed_trackpad_does_not_turn_a_held_guard() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    point_at(&mut world, 700.0)?;
    read(&mut world)?;
    set_down(&mut world, pad, GamepadButton::LeftTrigger, true);
    read(&mut world)?;
    if let Some(mut pad) = world.get_mut::<Gamepad>(pad) {
        pad.digital_mut().clear();
    }
    point_at(&mut world, 100.0)?;
    assert_ne!(gathered(&mut world)?.face, Vec2::ZERO, "the mouse took it");
    Ok(())
}

#[test]
fn a_desk_key_takes_the_aim_back_from_the_controller() -> Result<(), String> {
    let (mut world, pad) = with_pad()?;
    set_down(&mut world, pad, GamepadButton::South, true);
    assert_ne!(gathered(&mut world)?.face, Vec2::ZERO, "not on the pad");
    set_down(&mut world, pad, GamepadButton::South, false);
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyW);
    assert_eq!(
        gathered(&mut world)?.face,
        Vec2::ZERO,
        "the key was ignored"
    );
    Ok(())
}

#[test]
fn whichever_controller_is_pushed_is_the_one_heard() -> Result<(), String> {
    let (mut world, first) = with_pad()?;
    let second = world.spawn(Gamepad::default()).id();
    for (pushed, resting) in [(first, second), (second, first)] {
        tilt(&mut world, resting, GamepadAxis::LeftStickX, 0.0);
        tilt(&mut world, pushed, GamepadAxis::LeftStickX, 1.0);
        assert_eq!(gathered(&mut world)?.mv, Vec2::X, "{pushed} was not heard");
    }
    Ok(())
}

#[test]
fn zoom_stays_between_two_and_four() -> Result<(), String> {
    let mut world = World::new();
    world.init_resource::<AccumulatedMouseScroll>();
    world.init_resource::<PointerOverPanel>();
    world.init_resource::<Zoom>();
    let pad = world.spawn(Gamepad::default()).id();
    let mut frames = Schedule::default();
    frames.add_systems(zoom);
    let mut wheel = |world: &mut World, unit, y: f32| {
        let mut scroll = world.resource_mut::<AccumulatedMouseScroll>();
        (scroll.unit, scroll.delta) = (unit, Vec2::new(0.0, y));
        frames.run(world);
        world.resource::<Zoom>().scale()
    };
    let line = MouseScrollUnit::Line;
    assert_eq!(wheel(&mut world, line, 0.0), 4.0, "not as it was");
    assert_eq!(wheel(&mut world, line, 1.0), 4.0, "closer than four");
    assert_eq!(wheel(&mut world, line, -1.0), 3.0);
    assert_eq!(wheel(&mut world, line, -5.0), 2.0, "further than two");
    assert_eq!(wheel(&mut world, line, 1.0), 3.0);
    // A trackpad sends a notch in pieces.
    let pixel = MouseScrollUnit::Pixel;
    assert_eq!(wheel(&mut world, pixel, SCROLL_NOTCH / 2.0), 3.0);
    assert_eq!(wheel(&mut world, pixel, SCROLL_NOTCH / 2.0), 4.0);
    world.resource_mut::<PointerOverPanel>().0 = true;
    assert_eq!(wheel(&mut world, line, -1.0), 4.0, "scrolled a panel");
    for (button, levels) in [
        (GamepadButton::DPadDown, [3.0, 2.0, 2.0]),
        (GamepadButton::DPadUp, [3.0, 4.0, 4.0]),
    ] {
        for level in levels {
            set_down(&mut world, pad, button, false);
            set_down(&mut world, pad, button, true);
            assert_eq!(wheel(&mut world, line, 0.0), level, "{button:?}");
        }
    }
    Ok(())
}

#[test]
fn a_slow_click_of_a_wheel_is_a_notch_and_turning_back_is_heard() {
    let mut world = World::new();
    world.init_resource::<AccumulatedMouseScroll>();
    world.init_resource::<PointerOverPanel>();
    world.init_resource::<Zoom>();
    let mut frames = Schedule::default();
    frames.add_systems(zoom);
    let mut wheel = |world: &mut World, unit, y: f32| {
        let mut scroll = world.resource_mut::<AccumulatedMouseScroll>();
        (scroll.unit, scroll.delta) = (unit, Vec2::new(0.0, y));
        frames.run(world);
        world.resource::<Zoom>().scale()
    };
    // macOS sends about a tenth of a line for one slow click of a mouse wheel.
    let line = MouseScrollUnit::Line;
    assert_eq!(
        wheel(&mut world, line, -0.1),
        3.0,
        "a slow click did nothing"
    );
    assert_eq!(wheel(&mut world, line, 0.1), 4.0, "nor one back");
    assert_eq!(wheel(&mut world, line, -1.0), 3.0);
    // Half a notch one way on a trackpad does not count against the other.
    let pixel = MouseScrollUnit::Pixel;
    assert_eq!(wheel(&mut world, pixel, SCROLL_NOTCH / 2.0), 3.0);
    assert_eq!(
        wheel(&mut world, pixel, -SCROLL_NOTCH),
        2.0,
        "turning back was lost"
    );
}

#[test]
fn a_light_pull_of_the_trigger_counts() -> Result<(), String> {
    let mut world = World::new();
    let pad = world.spawn(GamepadSettings::default()).id();
    world
        .run_system_once(light_trigger)
        .map_err(|e| e.to_string())?;
    let settings = world.get::<GamepadSettings>(pad).ok_or("no settings")?;
    let trigger = settings.get_button_settings(GamepadButton::LeftTrigger2);
    assert!(trigger.is_pressed(0.3), "a third of a pull did nothing");
    assert!(!trigger.is_pressed(0.1), "a resting finger pulled it");
    Ok(())
}

// --- M6 part 6: command UI prototype (red first) ---

use sim::company::{Anchor, SquadId, SquadOrder};
use sim::troops::TroopKind;

use crate::overlay::{
    CommandTuning, Drag, DragMode, MarkKind, OrderKey, OverlayMark, Preset, company_marks,
    preset_anchors, preset_slots, toggled_order,
};

fn members(kinds: &[(TroopKind, u32)]) -> Vec<(FighterId, TroopKind)> {
    let mut out = Vec::new();
    let mut id = 0;
    for &(kind, count) in kinds {
        for _ in 0..count {
            out.push((FighterId(id), kind));
            id += 1;
        }
    }
    out
}

#[test]
fn each_preset_places_its_composition_without_overlap() {
    let tuning = CommandTuning::default();
    let cases = [
        (
            Preset::Mixed,
            members(&[
                (TroopKind::Shield, 6),
                (TroopKind::Warrior, 6),
                (TroopKind::Archer, 6),
            ]),
        ),
        (
            Preset::ShieldArcher,
            members(&[(TroopKind::Shield, 8), (TroopKind::Archer, 6)]),
        ),
        (
            Preset::ArchersHold,
            members(&[(TroopKind::Shield, 4), (TroopKind::Archer, 12)]),
        ),
    ];
    for (preset, squad) in cases {
        let slots = preset_slots(preset, Vec2::new(-6.0, 0.0), Vec2::X, &squad, &tuning);
        assert_eq!(slots.len(), squad.len(), "{preset:?} lost a member");
        for (i, a) in slots.iter().enumerate() {
            for b in slots.iter().skip(i + 1) {
                assert!(
                    a.1.distance(b.1) >= tuning.slot_spacing * 0.9,
                    "{preset:?} slots overlap: {a:?} {b:?}"
                );
            }
        }
        let depth = |kind: TroopKind| {
            slots
                .iter()
                .zip(&squad)
                .filter(|(_, (_, k))| *k == kind)
                .map(|(s, _)| s.1.x)
                .collect::<Vec<_>>()
        };
        let shields = depth(TroopKind::Shield);
        let archers = depth(TroopKind::Archer);
        assert!(
            shields.iter().all(|x| archers.iter().all(|a| x > a)),
            "{preset:?}: shields are not in front of archers"
        );
        if preset == Preset::Mixed {
            let shield_half = 3.0;
            for (slot, (_, kind)) in slots.iter().zip(&squad) {
                if *kind == TroopKind::Warrior {
                    assert!(
                        slot.1.y.abs() > shield_half,
                        "warrior not at an end: {slot:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn preset_anchors_are_the_recorded_ones() {
    let tuning = CommandTuning::default();
    let squads = [
        (SquadId(0), TroopKind::Shield, 6),
        (SquadId(1), TroopKind::Warrior, 6),
        (SquadId(2), TroopKind::Archer, 6),
    ];
    let anchors = preset_anchors(Preset::Mixed, Vec2::ZERO, Vec2::X, &squads, &tuning);
    assert_eq!(anchors.len(), 3);
    // Shields front, archers behind, warriors wide at the ends: depths and
    // widths are the tuning rows, facing is the asked facing.
    assert_eq!(anchors[0].1.pos, Vec2::new(2.2, 0.0));
    assert_eq!(anchors[0].1.width, 6.0);
    assert_eq!(anchors[2].1.pos, Vec2::new(-2.2, 0.0));
    assert!(anchors[1].1.width > anchors[0].1.width, "warriors not wide");
    assert!(anchors.iter().all(|(_, a)| a.facing == Vec2::X));
}

#[test]
fn a_drag_emits_exactly_one_move_to_on_release() {
    let tuning = CommandTuning::default();
    let start = Anchor {
        pos: Vec2::new(-6.0, 0.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    let mut drag = Drag::begin(SquadId(0), start, Vec2::new(-6.0, 0.0), DragMode::Move);
    for step in 1..=10 {
        drag.update(
            Vec2::new(-6.0 + step as f32 * 0.5, step as f32 * 0.2),
            &tuning,
        );
        assert_eq!(drag.current().facing, Vec2::X, "move turned the squad");
        assert_eq!(drag.current().width, 6.0, "move widened the squad");
    }
    let (squad, order) = drag.finish();
    assert_eq!(squad, SquadId(0));
    assert_eq!(
        order,
        SquadOrder::MoveTo(Anchor {
            pos: Vec2::new(-1.0, 2.0),
            facing: Vec2::X,
            width: 6.0,
            shape: Default::default(),
        })
    );
}

#[test]
fn a_face_width_drag_sets_facing_and_width_together() {
    let tuning = CommandTuning::default();
    let start = Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    let mut drag = Drag::begin(SquadId(1), start, Vec2::ZERO, DragMode::FaceWidth);
    // Drag up and out: face up, width twice the drag length.
    drag.update(Vec2::new(0.0, 4.0), &tuning);
    assert_eq!(drag.current().pos, Vec2::ZERO);
    assert!(drag.current().facing.distance(Vec2::Y) < 1e-5);
    assert_eq!(drag.current().width, 8.0);
    // A drag too short to read keeps the facing and clamps the width.
    drag.update(Vec2::new(0.01, 0.0), &tuning);
    assert!(drag.current().facing.distance(Vec2::Y) < 1e-5);
    assert_eq!(drag.current().width, tuning.min_width);
    let (_, order) = drag.finish();
    assert!(matches!(order, SquadOrder::MoveTo(_)));
}

#[test]
fn a_line_drag_anywhere_draws_the_combat_line() {
    let tuning = CommandTuning::default();
    let start = Anchor {
        pos: Vec2::new(-6.0, 0.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    // Press on open ground, drag north: ends are press/release,
    // centre is the midpoint, width the span, facing across it
    // toward the side already faced (east).
    let mut drag = Drag::begin(SquadId(0), start, Vec2::new(2.0, -4.0), DragMode::Line);
    drag.update(Vec2::new(2.0, 4.0), &tuning);
    assert!(drag.moved());
    let (_, order) = drag.finish();
    assert_eq!(
        order,
        SquadOrder::MoveTo(Anchor {
            pos: Vec2::new(2.0, 0.0),
            facing: Vec2::X,
            width: 8.0,
            shape: Default::default(),
        })
    );
    // A set formation is the formation sent: dragging a wedge
    // places a wedge, never silently a line.
    let wedge = Anchor {
        shape: sim::company::Formation::Wedge,
        ..start
    };
    let mut drag = Drag::begin(SquadId(0), wedge, Vec2::new(2.0, -4.0), DragMode::Line);
    drag.update(Vec2::new(2.0, 4.0), &tuning);
    assert_eq!(drag.current().shape, sim::company::Formation::Wedge);
    // Release without dragging centres the squad on the click.
    let click = Drag::begin(SquadId(0), start, Vec2::new(3.0, 3.0), DragMode::Line);
    assert!(click.moved());
    let (_, order) = click.finish();
    assert_eq!(
        order,
        SquadOrder::MoveTo(Anchor {
            pos: Vec2::new(3.0, 3.0),
            facing: Vec2::X,
            width: 6.0,
            shape: Default::default(),
        })
    );
}

#[test]
fn the_drag_preview_wraps_into_ranks_the_sim_will_dress() {
    // Twelve troops on a 2.4 m line: three abreast, four ranks deep
    // behind the facing. The ghost circles are the sim's dressed
    // slots, so releasing the drag puts troops where the preview
    // showed them instead of squeezing them onto one line.
    let narrow = Anchor {
        pos: Vec2::ZERO,
        facing: Vec2::X,
        width: 2.4,
        shape: Default::default(),
    };
    let slots = crate::overlay::slot_positions(narrow, 12);
    assert_eq!(slots, narrow.dressed_slots(12));
    for (i, slot) in slots.iter().enumerate() {
        let (rank, file) = (i / 3, i % 3);
        assert_eq!(
            *slot,
            Vec2::new(-1.2 * rank as f32, (file as f32 - 1.0) * 1.2),
            "preview slot {i}"
        );
    }
    // The same twelve on a wide line preview one shallow rank.
    let wide = Anchor {
        width: 13.2,
        shape: Default::default(),
        ..narrow
    };
    let slots = crate::overlay::slot_positions(wide, 12);
    assert!(slots.iter().all(|slot| slot.x == 0.0), "wide line is deep");
    assert!((slots[0].y + 6.6).abs() < 1e-5);
    assert!((slots[11].y - 6.6).abs() < 1e-5);
}

#[test]
fn a_selecting_click_never_moves_a_squad() {
    use crate::overlay::{ClickPress, click_press};
    // No squad selected, click a squad: select it only.
    assert_eq!(
        click_press(None, Some(SquadId(1))),
        ClickPress::Select(SquadId(1))
    );
    // A squad selected, click a different squad: select that one only.
    assert_eq!(
        click_press(Some(SquadId(0)), Some(SquadId(1))),
        ClickPress::Select(SquadId(1))
    );
    // A squad selected, click open ground: place it there.
    assert_eq!(
        click_press(Some(SquadId(0)), None),
        ClickPress::Place(SquadId(0))
    );
    // A squad selected, press on itself: a drag may follow, but the
    // click alone is not a move order.
    assert_eq!(
        click_press(Some(SquadId(0)), Some(SquadId(0))),
        ClickPress::Place(SquadId(0))
    );
    assert_eq!(click_press(None, None), ClickPress::Nothing);
    let tuning = CommandTuning::default();
    let start = Anchor {
        pos: Vec2::new(-6.0, 0.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    // Pressing on the selected squad off-centre and releasing there
    // moves nothing; dragging from it draws the formation line.
    let mut drag = Drag::begin_line(SquadId(0), start, Vec2::new(-4.0, 1.0), false);
    assert_eq!(drag.current(), start, "selecting press displaced the ghost");
    drag.update(Vec2::new(-4.1, 1.0), &tuning);
    assert!(!drag.moved(), "a click on the selected squad moved it");
    drag.update(Vec2::new(-4.0, 5.0), &tuning);
    assert!(
        drag.moved(),
        "dragging from the selected squad did not draw"
    );
}

#[test]
fn order_toggles_emit_the_named_order_and_nothing_else() {
    assert_eq!(
        toggled_order(OrderKey::Hold, false, false),
        SquadOrder::HoldRank
    );
    assert_eq!(
        toggled_order(OrderKey::Advance, false, false),
        SquadOrder::Advance
    );
    assert_eq!(
        toggled_order(OrderKey::FallBack, false, false),
        SquadOrder::FallBack
    );
    assert_eq!(
        toggled_order(OrderKey::Charge, false, false),
        SquadOrder::Charge
    );
    assert_eq!(
        toggled_order(OrderKey::Fire, false, false),
        SquadOrder::HoldFire
    );
    assert_eq!(
        toggled_order(OrderKey::Fire, true, false),
        SquadOrder::FireAtWill
    );
    assert_eq!(
        toggled_order(OrderKey::ShieldWall, false, false),
        SquadOrder::ShieldWall(true)
    );
    assert_eq!(
        toggled_order(OrderKey::ShieldWall, false, true),
        SquadOrder::ShieldWall(false)
    );
}

#[test]
fn the_company_overlay_marks_slots_anchor_targets_aura_and_order() {
    use sim::company::{
        AdoptionEvent, AdoptionKind, AuraChannels, AuraField, AuraSnapshot, AuraSourceId,
        AuraSourceKind, CompanySnapshot, Squad,
    };
    use sim::fighter::Side;

    let tuning = CommandTuning::default();
    let mut squad = Squad::new(
        SquadId(0),
        Side::Blue,
        vec![FighterId(0), FighterId(1)],
        Anchor {
            pos: Vec2::ZERO,
            facing: Vec2::X,
            width: 2.4,
            shape: Default::default(),
        },
    );
    squad.order = SquadOrder::Advance;
    squad.commitment_until = 90;
    let snapshot = CompanySnapshot {
        squads: vec![squad],
        adoptions: vec![AdoptionEvent {
            tick: 95,
            squad: SquadId(0),
            kind: AdoptionKind::OrderAdopted,
        }],
        auras: vec![AuraSnapshot {
            source: AuraSourceId(0),
            kind: AuraSourceKind::Level,
            pos: Vec2::new(0.0, 1.0),
            radius: 16.0,
            side: Side::Blue,
        }],
        affected: vec![AuraField {
            fighter: FighterId(0),
            channels: AuraChannels::NEUTRAL,
            sources: vec![AuraSourceId(0)],
        }],
    };
    let scenario = by_name("duel").expect("duel");
    let fight = Fight::new(&scenario, Tuning::default(), 7);
    let marks = company_marks(
        &snapshot,
        &fight.fighters,
        100,
        Some(SquadId(0)),
        None,
        &tuning,
        crate::overlay::MarkView {
            focus: Some(SquadId(0)),
            debug: true,
            ground_arrows: true,
        },
    );
    let has = |kind: MarkKind| {
        marks.iter().any(|m| match m {
            OverlayMark::Line { kind: k, .. } | OverlayMark::Circle { kind: k, .. } => *k == kind,
            OverlayMark::Label { .. } => false,
        })
    };
    assert!(has(MarkKind::Anchor), "no anchor line: {marks:?}");
    assert!(has(MarkKind::Slot), "no slot ticks: {marks:?}");
    assert!(has(MarkKind::Aura), "no aura circle: {marks:?}");
    assert!(has(MarkKind::Adoption), "no adoption mark: {marks:?}");
    let label = marks.iter().find_map(|m| match m {
        OverlayMark::Label { text, .. } => Some(text.clone()),
        _ => None,
    });
    let label = label.expect("no strategem-order label");
    assert!(label.contains("advance"), "label: {label}");
    assert!(label.contains("90"), "no commitment tick: {label}");
}

#[test]
fn q_swaps_seats_and_order_keys_reach_the_selected_squad() -> Result<(), String> {
    use crate::overlay::CommandUi;

    let scenario = by_name("duel").ok_or("no duel")?;
    let fight = Fight::new(&scenario, Tuning::default(), 7);
    let mut driver = Driver::new(&fight, 7);
    driver.possessed = Some(FighterId(0));
    let mut world = screen();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.init_resource::<CommandUi>();
    let press = |world: &mut World, key: KeyCode| -> Result<(), String> {
        {
            let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
            keys.release(key);
            keys.press(key);
        }
        read(world)?;
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        Ok(())
    };
    // Q: out of the soldier, into the command seat.
    press(&mut world, KeyCode::KeyQ)?;
    assert_eq!(
        world.resource::<SimState>().driver.possessed,
        None,
        "Q did not reach the command seat"
    );
    // X: the duel's Blue squad already advances, so the toggle
    // holds it; X again, before that lands, flips back to advance.
    press(&mut world, KeyCode::KeyX)?;
    press(&mut world, KeyCode::KeyX)?;
    let sim = world.resource::<SimState>();
    let blue = sim
        .world
        .company_snapshot()
        .squads
        .into_iter()
        .find(|s| s.side == sim::fighter::Side::Blue)
        .ok_or("no blue squad")?;
    assert_eq!(blue.order, SquadOrder::Advance);
    assert_eq!(
        world.resource::<CommandUi>().issued,
        vec![
            (blue.id, SquadOrder::HoldRank),
            (blue.id, SquadOrder::Advance)
        ],
        "the command seat issued something else"
    );
    // Q again: back into the same soldier, order standing.
    press(&mut world, KeyCode::KeyQ)?;
    let sim = world.resource::<SimState>();
    assert_eq!(sim.driver.possessed, Some(FighterId(0)));
    assert_eq!(
        sim.world.squad(blue.id).map(|s| s.order),
        Some(SquadOrder::Advance),
        "coming back countermanded the squad"
    );
    Ok(())
}

#[test]
fn e_cycles_squads_and_a_click_is_not_a_drag() -> Result<(), String> {
    use crate::overlay::CommandUi;
    let tuning = CommandTuning::default();
    let start = Anchor {
        pos: Vec2::new(-6.0, 0.0),
        facing: Vec2::X,
        width: 6.0,
        shape: Default::default(),
    };
    let mut click = Drag::begin(SquadId(0), start, Vec2::new(-6.0, 0.0), DragMode::Move);
    click.update(Vec2::new(-5.9, 0.05), &tuning);
    assert!(!click.moved(), "a click counted as a drag");
    click.update(Vec2::new(-4.0, 0.0), &tuning);
    assert!(click.moved(), "a real drag did not count");
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/scenarios/company-practice.ron"
    ));
    let file = sim::scenario_file::ScenarioFile::load(path)?;
    let fight = Fight::new(&file.expand(7), Tuning::default(), 7);
    let mut driver = Driver::new(&fight, 7);
    driver.possessed = Some(FighterId(0));
    let blue: Vec<SquadId> = fight
        .company_snapshot()
        .squads
        .iter()
        .filter(|s| s.side == sim::fighter::Side::Blue)
        .map(|s| s.id)
        .collect();
    assert_eq!(blue.len(), 3, "practice company squads: {blue:?}");
    let mut world = screen();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.init_resource::<CommandUi>();
    let press = |world: &mut World, key: KeyCode| -> Result<(), String> {
        {
            let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
            keys.release(key);
            keys.press(key);
        }
        read(world)?;
        world.resource_mut::<ButtonInput<KeyCode>>().clear();
        Ok(())
    };
    press(&mut world, KeyCode::KeyQ)?;
    assert_eq!(world.resource::<SimState>().driver.possessed, None);
    assert_eq!(world.resource::<CommandUi>().selected, Some(blue[0]));
    press(&mut world, KeyCode::KeyE)?;
    assert_eq!(world.resource::<CommandUi>().selected, Some(blue[1]));
    press(&mut world, KeyCode::KeyE)?;
    assert_eq!(world.resource::<CommandUi>().selected, Some(blue[2]));
    press(&mut world, KeyCode::KeyE)?;
    assert_eq!(
        world.resource::<CommandUi>().selected,
        Some(blue[0]),
        "E did not wrap"
    );
    press(&mut world, KeyCode::Digit2)?;
    assert_eq!(world.resource::<CommandUi>().selected, Some(blue[1]));
    press(&mut world, KeyCode::KeyB)?;
    assert_eq!(
        world.resource::<CommandUi>().issued.last(),
        Some(&(blue[1], SquadOrder::Charge)),
        "charge did not reach the selected squad"
    );
    Ok(())
}

#[test]
fn quiet_marks_draw_only_the_focus_squad_in_full() {
    use crate::overlay::MarkView;
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/scenarios/company-practice.ron"
    ));
    let file = sim::scenario_file::ScenarioFile::load(path).expect("practice loads");
    let fight = Fight::new(&file.expand(7), Tuning::default(), 7);
    let snapshot = fight.company_snapshot();
    let focus = snapshot.squads[0].id;
    let marks = company_marks(
        &snapshot,
        &fight.fighters,
        0,
        Some(focus),
        None,
        &CommandTuning::default(),
        MarkView {
            focus: Some(focus),
            debug: false,
            ground_arrows: true,
        },
    );
    let labels: Vec<&String> = marks
        .iter()
        .filter_map(|m| match m {
            OverlayMark::Label { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    // The selected squad is named once, in the top banner; the ground
    // label is debug-only, so quiet mode has none.
    assert_eq!(labels.len(), 0, "quiet labels: {labels:?}");
    // No anchor lines in play at all, faint or otherwise: the
    // declutter left them to debug, and non-focus squads draw no
    // ground lines; their cards carry their state.
    assert!(
        !marks.iter().any(|m| matches!(
            m,
            OverlayMark::Line {
                kind: MarkKind::Anchor,
                ..
            }
        )),
        "anchor lines in the quiet picture: {marks:?}"
    );
    // What the focus squad does draw: one faint slot circle per
    // living member, and no other squad's slots.
    let slot_circles = marks
        .iter()
        .filter(|m| {
            matches!(
                m,
                OverlayMark::Circle {
                    kind: MarkKind::Slot,
                    faint: true,
                    ..
                }
            )
        })
        .count();
    assert_eq!(slot_circles, snapshot.squads[0].members.len());
    assert!(
        !marks.iter().any(|m| matches!(
            m,
            OverlayMark::Circle {
                kind: MarkKind::Aura,
                ..
            }
        )),
        "aura circles in the quiet picture"
    );
}

#[test]
fn ghost_slots_are_one_per_living_member() {
    use crate::overlay::{CommandUi, planned_marks};
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/scenarios/company-archers-hold.ron"
    ));
    let file = sim::scenario_file::ScenarioFile::load(path).expect("archers hold loads");
    let mut fight = Fight::new(&file.expand(7), Tuning::default(), 7);
    let snapshot = fight.company_snapshot();
    // The 4-shield squad Mitchell dragged: 4 ghost circles, not 8.
    let shields = snapshot
        .squads
        .iter()
        .find(|s| s.members.len() == 4)
        .expect("shield squad");
    let anchor = Anchor {
        pos: Vec2::new(-2.0, 3.0),
        facing: Vec2::X,
        width: 3.6,
        shape: Default::default(),
    };
    let circles = |fight: &Fight| {
        planned_marks(
            &[(shields.id, anchor)],
            &fight.company_snapshot(),
            &fight.fighters,
        )
        .iter()
        .filter(|m| matches!(m, OverlayMark::Circle { .. }))
        .count()
    };
    assert_eq!(circles(&fight), 4, "ghost slots for 4 living shields");
    let fallen = shields.members[0];
    fight
        .fighters
        .iter_mut()
        .find(|f| f.id == fallen)
        .expect("shield")
        .stance = sim::fighter::Stance::Down;
    assert_eq!(circles(&fight), 3, "a fallen member kept a ghost slot");

    // Clearing for a new fight drops selection, drag, ghosts and record.
    let mut ui = CommandUi {
        selected: Some(shields.id),
        planned: vec![(shields.id, anchor)],
        ..CommandUi::default()
    };
    ui.record(shields.id, SquadOrder::HoldRank);
    ui.clear_for_new_fight();
    assert_eq!(ui.selected, None);
    assert!(ui.drag.is_none() && ui.planned.is_empty() && ui.issued.is_empty());
}

#[test]
fn pre_battle_placement_teleports_the_living_to_their_slots() {
    use crate::overlay::place_pre_battle;
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/scenarios/company-archers-hold.ron"
    ));
    let file = sim::scenario_file::ScenarioFile::load(path).expect("archers hold loads");
    let mut fight = Fight::new(&file.expand(7), Tuning::default(), 7);
    let snapshot = fight.company_snapshot();
    let shields = snapshot
        .squads
        .iter()
        .find(|s| s.members.len() == 4)
        .expect("shield squad")
        .clone();
    let anchor = Anchor {
        pos: Vec2::new(1.0, 5.0),
        facing: Vec2::Y,
        width: 3.6,
        shape: Default::default(),
    };
    let moved = place_pre_battle(&mut fight.fighters, &snapshot, shields.id, anchor);
    assert_eq!(moved, 4);
    let slots = crate::overlay::slot_positions(anchor, 4);
    for (member, slot) in shields.members.iter().zip(&slots) {
        let f = fight
            .fighters
            .iter()
            .find(|f| f.id == *member)
            .expect("shield");
        assert_eq!(f.pos, *slot, "troop not instantly at its slot");
        assert_eq!(f.prev_pos, *slot, "troop would slide from its old spot");
        assert_eq!(f.facing, Vec2::Y);
    }
}

#[test]
fn e_skips_a_dead_squad() -> Result<(), String> {
    use crate::overlay::CommandUi;
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../content/scenarios/company-practice.ron"
    ));
    let file = sim::scenario_file::ScenarioFile::load(path)?;
    let mut fight = Fight::new(&file.expand(7), Tuning::default(), 7);
    let blue: Vec<SquadId> = fight
        .company_snapshot()
        .squads
        .iter()
        .filter(|s| s.side == sim::fighter::Side::Blue)
        .map(|s| s.id)
        .collect();
    // Kill the middle blue squad outright.
    let dead: Vec<FighterId> = fight
        .company_snapshot()
        .squads
        .iter()
        .find(|s| s.id == blue[1])
        .map(|s| s.members.clone())
        .unwrap_or_default();
    for f in &mut fight.fighters {
        if dead.contains(&f.id) {
            f.stance = sim::fighter::Stance::Down;
        }
    }
    let mut driver = Driver::new(&fight, 7);
    driver.possessed = None;
    let mut world = screen();
    world.insert_resource(SimState {
        world: fight,
        driver,
        events: Vec::new(),
    });
    world.insert_resource(CommandUi {
        selected: Some(blue[0]),
        ..CommandUi::default()
    });
    world
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyE);
    read(&mut world)?;
    assert_eq!(
        world.resource::<CommandUi>().selected,
        Some(blue[2]),
        "E landed on the dead squad"
    );
    Ok(())
}
