//! Reading the devices a person is holding into the latch: keyboard, mouse,
//! controllers, and the zoom they ask for.

use bevy::input::gamepad::{ButtonSettings, GamepadSettings};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::fighter::{Fighter, FighterId, Stance};
use sim::troops::{Order, TroopKind};
use sim::world::World as Fight;

use super::{
    AIM_DEADZONE, DESK_KEYS, InputLatch, MOVE_DEADZONE, PointerOverPanel, RawInput, RawPad,
    SCROLL_NOTCH, Seen, TRIGGER_DOWN, TRIGGER_UP, pad_kind,
};
use crate::SimState;
use crate::draw::{AIM_HEIGHT, Pan, Zoom, to_pixels};
use crate::feel::Shake;
use crate::overlay::CommandUi;

mod command;
mod pick;

use command::command_seat;
pub use command::queue_panel_order;

/// Lets a controller's right trigger count from a light pull.
pub(crate) fn light_trigger(mut pads: Query<&mut GamepadSettings, Added<GamepadSettings>>) {
    // Refused only for numbers out of order, and then Bevy's own stay.
    let Ok(light) = ButtonSettings::new(TRIGGER_DOWN, TRIGGER_UP) else {
        return;
    };
    for mut settings in &mut pads {
        settings
            .button_settings
            .insert(GamepadButton::LeftTrigger2, light.clone());
    }
}

/// A stick past its dead zone, growing from nothing at the zone's edge.
fn lean(stick: Vec2, dead_zone: f32) -> Vec2 {
    let length = stick.length();
    if length <= dead_zone {
        return Vec2::ZERO;
    }
    stick / length * ((length - dead_zone) / (1.0 - dead_zone)).min(1.0)
}

/// From `me` to the nearest enemy still standing, or zero with none.
fn nearest_enemy(fight: &Fight, me: &Fighter) -> Vec2 {
    fight
        .fighters
        .iter()
        .filter(|f| f.side != me.side && f.stance != Stance::Down)
        .map(|f| f.pos - me.pos)
        .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
        .unwrap_or_default()
}

/// Down now, or pressed and let go since the last frame.
fn down<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    input: &ButtonInput<T>,
    button: T,
) -> bool {
    input.pressed(button) || input.just_pressed(button)
}

/// Zooms on the mouse wheel and the controller's d-pad, up being closer.
pub(crate) fn zoom(
    scroll: Res<AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    over_panel: Res<PointerOverPanel>,
    mut zoom: ResMut<Zoom>,
    // The part of a notch scrolled so far.
    mut built: Local<f32>,
) {
    // Over a panel, the wheel scrolls the panel.
    if !over_panel.0 {
        let turned = match scroll.unit {
            // macOS scales a wheel's click by how fast it turns, down to about
            // a tenth of a line, so any part of a line is a whole click.
            MouseScrollUnit::Line if scroll.delta.y != 0.0 && scroll.delta.y.abs() < 1.0 => {
                scroll.delta.y.signum()
            }
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / SCROLL_NOTCH,
        };
        // Part of a notch one way is not to be undone before turning back counts.
        if turned * *built < 0.0 {
            *built = 0.0;
        }
        *built += turned;
    }
    let whole = built.trunc();
    *built -= whole;
    let pressed = |button| i8::from(pads.iter().any(|p| p.just_pressed(button)));
    // A float-to-integer `as` stops at the ends of the integer's range.
    let notches = (whole as i8)
        .saturating_add(pressed(GamepadButton::DPadUp) - pressed(GamepadButton::DPadDown));
    let wanted = zoom.stepped(notches);
    // Only a real change, so that the camera is left alone otherwise.
    zoom.set_if_neq(wanted);
}

/// Arrow keys pan the viewport away from the followed fighter, for
/// looking over the field; a new fight or body recentres it.
pub(crate) fn pan(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    window: Single<&Window, With<PrimaryWindow>>,
    zoom: Res<Zoom>,
    mut pan: ResMut<Pan>,
) {
    let axis = |plus: KeyCode, minus: KeyCode| {
        f32::from(i8::from(keys.pressed(plus)) - i8::from(keys.pressed(minus)))
    };
    let dir = Vec2::new(
        axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
        axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
    );
    if dir != Vec2::ZERO {
        *pan = pan.moved(dir, time.delta_secs(), window.size(), *zoom);
    }
}

/// Every controller connected, with the name the system gave it.
type Pads<'w, 's> = Query<'w, 's, (&'static Gamepad, Option<&'static Name>)>;

/// A right stick's aim, in the pixels the latch carries: direction from the
/// stick, distance from how far it leans. For an arcing shot the lean caps
/// where the held ring's sweep stops; holding sweeps it from near to that
/// cap, so range is chosen by when the button is released.
pub(super) fn pad_aim(point: Vec2) -> Vec2 {
    // The stick's lean spans the bow's arc ranges. The shipped tuning's
    // ranges: a swept bow range moves the sim's ring, and the lean follows
    // on the next tuning reload through the preview, not here.
    let bow = sim::tuning::Tuning::default().classes.archer.bow;
    let (min, max) = (bow.arc_min_range, bow.arc_max_range);
    let lean = point.length().clamp(0.0, 1.0);
    let metres = min + (max - min) * lean;
    point.normalize_or_zero() * metres * crate::figure::PIXELS_PER_METRE
}

/// The command seat's frame state, bundled as one system parameter.
type CommandFrame<'w, 's> = (
    Option<ResMut<'w, SimState>>,
    Option<ResMut<'w, CommandUi>>,
    Commands<'w, 's>,
    Local<'s, Option<FighterId>>,
);

/// The cursor on the ground, in metres, for the command seat.
fn ground_cursor(
    window: &Window,
    camera: &Camera,
    transform: &GlobalTransform,
    shake: Vec2,
) -> Option<Vec2> {
    window.cursor_position().and_then(|cursor| {
        camera
            .viewport_to_world_2d(transform, cursor)
            .ok()
            .map(|pixels| (pixels - to_pixels(shake)) / crate::figure::PIXELS_PER_METRE)
    })
}

/// Which way the possessed fighter faces: the right stick, or the
/// cursor. The view was drawn jolted, and a hand that has not moved
/// must not turn the fighter.
#[allow(clippy::too_many_arguments)]
fn possessed_aim(
    sim: Option<&SimState>,
    on_pad: bool,
    point: Vec2,
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
    shake: Vec2,
) -> Vec2 {
    let Some(sim) = sim else {
        return Vec2::ZERO;
    };
    let aimed = (|| {
        let player = sim.driver.possessed?;
        let fighter = sim.world.fighters.iter().find(|f| f.id == player)?;
        if on_pad {
            return Some(if point == Vec2::ZERO {
                nearest_enemy(&sim.world, fighter) * crate::figure::PIXELS_PER_METRE
            } else {
                pad_aim(point)
            });
        }
        let cursor = window.cursor_position()?;
        let cursor = camera.viewport_to_world_2d(camera_transform, cursor).ok()?;
        // The view was drawn jolted, and a hand that has not moved must not
        // turn the fighter. Nothing changes the shake between then and now.
        let cursor = cursor - to_pixels(shake);
        // Pointing at a body, not at the ground under its feet, faces it.
        Some(cursor - to_pixels(fighter.pos) - Vec2::new(0.0, AIM_HEIGHT))
    })();
    aimed.unwrap_or_default()
}

/// The command seat's pad buttons this frame, from whichever pad.
fn pad_command(pads: &Pads, stick: Vec2) -> command::PadCommand {
    let pressed = |button| pads.iter().any(|(p, _)| p.just_pressed(button));
    command::PadCommand {
        north: pressed(GamepadButton::North),
        prev: pressed(GamepadButton::DPadLeft),
        next: pressed(GamepadButton::DPadRight),
        stick,
        place: pressed(GamepadButton::South),
        cycle_order: pressed(GamepadButton::East),
        fire: pressed(GamepadButton::Select),
    }
}

/// Reads the keyboard, mouse, controllers and window into the latch.
pub(crate) fn gather(
    (keys, mouse, pads): (
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Pads,
    ),
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    (mut sim, mut ui, mut commands, mut was_possessed): CommandFrame,
    // What was last drawn over the fight and to the view of it.
    (over_panel, shake): (Res<PointerOverPanel>, Res<Shake>),
    mut latch: ResMut<InputLatch>,
) {
    let axis = |plus: KeyCode, minus: KeyCode| {
        f32::from(i8::from(keys.pressed(plus)) - i8::from(keys.pressed(minus)))
    };
    // With more than one controller, the stick pushed furthest is the one in use.
    let furthest = |stick: fn(&Gamepad) -> Vec2| {
        pads.iter()
            .map(|(pad, _)| stick(pad))
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap_or_default()
    };
    let walk = lean(furthest(Gamepad::left_stick), MOVE_DEADZONE);
    let point = lean(furthest(Gamepad::right_stick), AIM_DEADZONE);
    let pad = |button| pads.iter().any(|(p, _)| down(p.digital(), button));
    let pad_pressed = pads
        .iter()
        .any(|(p, _)| p.get_just_pressed().next().is_some());
    // The pad in use names the buttons: the one pressed, or leaning furthest.
    if let Some((used, name)) = pads
        .iter()
        .filter(|(p, _)| {
            p.get_just_pressed().next().is_some()
                || lean(p.left_stick(), MOVE_DEADZONE) != Vec2::ZERO
                || lean(p.right_stick(), AIM_DEADZONE) != Vec2::ZERO
        })
        .max_by(|(a, _), (b, _)| {
            let lean_of =
                |p: &Gamepad| p.left_stick().length_squared() + p.right_stick().length_squared();
            lean_of(a).total_cmp(&lean_of(b))
        })
    {
        latch.hands.pad = pad_kind(name.map_or("", |name| name.as_str()), used.vendor_id());
    }
    let desk_pressed = mouse.get_just_pressed().next().is_some()
        || DESK_KEYS.iter().any(|&key| keys.just_pressed(key));
    latch.hands.frame(Seen {
        cursor: window.cursor_position(),
        desk: desk_pressed,
        pressed: pad_pressed,
        holding: pads.iter().any(|(p, _)| p.get_pressed().next().is_some()),
        walking: walk != Vec2::ZERO,
        aiming: point != Vec2::ZERO,
    });

    let (camera, camera_transform) = *camera;
    if ui.is_none() {
        // The view plugin's resource list is another part's; the
        // command UI arrives with its first frame of input.
        commands.insert_resource(CommandUi::default());
    }
    let cursor = ground_cursor(&window, camera, camera_transform, shake.offset());
    let commanding = match (&mut sim, &mut ui) {
        (Some(sim), Some(ui)) => command_seat(
            pad_command(&pads, walk),
            &keys,
            &mouse,
            cursor,
            over_panel.0,
            sim,
            ui,
            &mut was_possessed,
        ),
        _ => false,
    };
    let aim = possessed_aim(
        sim.as_deref(),
        latch.hands.on_pad,
        point,
        &window,
        camera,
        camera_transform,
        shake.offset(),
    );
    let keyed = Vec2::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    );
    latch.frame(RawInput {
        mv: if walk == Vec2::ZERO { keyed } else { walk },
        aim,
        primary_down: !commanding && down(&mouse, MouseButton::Left),
        secondary_down: !commanding && down(&mouse, MouseButton::Right),
        guard_down: down(&keys, KeyCode::ShiftLeft) || down(&keys, KeyCode::ShiftRight),
        dodge_down: down(&keys, KeyCode::Space),
        shove_down: down(&keys, KeyCode::KeyF),
        pick: if commanding {
            None
        } else if keys.just_pressed(KeyCode::Digit1) {
            Some(TroopKind::Shield)
        } else if keys.just_pressed(KeyCode::Digit2) {
            Some(TroopKind::Warrior)
        } else if keys.just_pressed(KeyCode::Digit3) {
            Some(TroopKind::Archer)
        } else {
            None
        },
        order: if commanding {
            None
        } else if keys.just_pressed(KeyCode::KeyZ) {
            Some(Order::Hold)
        } else if keys.just_pressed(KeyCode::KeyX) {
            Some(Order::Advance)
        } else if keys.just_pressed(KeyCode::KeyC) {
            Some(Order::FallBack)
        } else {
            None
        },
        fire_toggle: !commanding && keys.just_pressed(KeyCode::KeyG),
        focused: window.focused,
        over_panel: over_panel.0,
        pad: RawPad {
            primary_down: pad(GamepadButton::LeftTrigger),
            secondary_down: pad(GamepadButton::RightTrigger),
            guard_down: pad(GamepadButton::LeftTrigger2),
            dodge_down: pad(GamepadButton::South),
            shove_down: pad(GamepadButton::West),
            pick_prev_down: pad(GamepadButton::DPadLeft),
            pick_next_down: pad(GamepadButton::DPadRight),
            order_down: pad(GamepadButton::East),
            fire_down: pad(GamepadButton::Select),
        },
    });
}
