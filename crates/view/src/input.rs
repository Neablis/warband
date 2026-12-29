//! What the person is holding, kept until the next simulation step reads it.
//!
//! Frames are drawn more or less often than the fight steps, so a press is
//! remembered until a step takes it.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::command::Command;

use crate::SimState;
use crate::draw::{AIM_HEIGHT, to_pixels};

/// The controls as one drawn frame saw them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawInput {
    pub mv: Vec2,
    /// From the fighter to the cursor, of any length.
    pub aim: Vec2,
    /// Down now, or pressed and let go since the last frame.
    pub attack_down: bool,
    pub guard_down: bool,
    pub dodge_down: bool,
    pub focused: bool,
    /// The cursor is over a panel, so a click belongs to the panel.
    pub over_panel: bool,
}

/// Set by the program that draws panels over the fight.
#[derive(Resource, Default)]
pub struct PointerOverPanel(pub bool);

/// One button, followed from frame to frame.
#[derive(Clone, Copy, Debug, Default)]
struct Button {
    down: bool,
    /// This press began on a panel, and stays the panel's until it is let go.
    ignored: bool,
    /// A press no step has taken yet.
    pressed: bool,
}

impl Button {
    fn frame(&mut self, down: bool, over_panel: bool) {
        if down && !self.down {
            self.ignored = over_panel;
            self.pressed |= !over_panel;
        }
        self.down = down;
    }

    fn held(self) -> bool {
        self.down && !self.ignored
    }

    fn take_press(&mut self) -> bool {
        std::mem::take(&mut self.pressed)
    }
}

/// Turns frames of input into one `Command` per step.
#[derive(Resource, Default)]
pub struct InputLatch {
    mv: Vec2,
    aim: Vec2,
    attack: Button,
    guard: Button,
    dodge: Button,
}

impl InputLatch {
    /// Once per drawn frame.
    pub fn frame(&mut self, raw: RawInput) {
        // A window that has lost focus is never told that a button was let go.
        if !raw.focused {
            *self = InputLatch::default();
            return;
        }
        self.mv = raw.mv;
        self.aim = raw.aim;
        self.attack.frame(raw.attack_down, raw.over_panel);
        self.guard.frame(raw.guard_down, raw.over_panel);
        self.dodge.frame(raw.dodge_down, false);
    }

    /// Once per simulation step.
    pub fn take(&mut self) -> Command {
        // A guard tapped between two steps is still up for one, so that it can feint.
        let guard_tapped = self.guard.take_press();
        Command {
            mv: self.mv,
            face: self.aim,
            attack_pressed: self.attack.take_press(),
            attack_held: self.attack.held(),
            guard: self.guard.held() || guard_tapped,
            dodge_pressed: self.dodge.take_press(),
        }
    }
}

/// Reads the keyboard, mouse and window into the latch.
pub(crate) fn gather(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    sim: Option<Res<SimState>>,
    over_panel: Res<PointerOverPanel>,
    mut latch: ResMut<InputLatch>,
) {
    let axis = |plus: KeyCode, minus: KeyCode| {
        f32::from(i8::from(keys.pressed(plus)) - i8::from(keys.pressed(minus)))
    };
    let (camera, camera_transform) = *camera;
    let aim = sim
        .and_then(|sim| {
            let player = sim.driver.possessed?;
            let fighter = sim.world.fighters.iter().find(|f| f.id == player)?;
            let cursor = window.cursor_position()?;
            let cursor = camera.viewport_to_world_2d(camera_transform, cursor).ok()?;
            // Pointing at a body, not at the ground under its feet, faces it.
            Some(cursor - to_pixels(fighter.pos) - Vec2::new(0.0, AIM_HEIGHT))
        })
        .unwrap_or_default();
    let down = |b| mouse.pressed(b) || mouse.just_pressed(b);
    latch.frame(RawInput {
        mv: Vec2::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            axis(KeyCode::KeyW, KeyCode::KeyS),
        ),
        aim,
        attack_down: down(MouseButton::Left),
        guard_down: down(MouseButton::Right),
        dodge_down: keys.pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Space),
        focused: window.focused,
        over_panel: over_panel.0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle() -> RawInput {
        RawInput {
            focused: true,
            ..RawInput::default()
        }
    }

    fn attacking() -> RawInput {
        RawInput {
            attack_down: true,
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
            ..attacking()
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
}
