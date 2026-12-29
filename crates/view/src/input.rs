//! What the person is holding, kept until the next simulation step reads it.
//!
//! Frames are drawn more or less often than the fight steps, so a press is
//! remembered until a step takes it.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::command::Command;

use crate::SimState;
use crate::draw::{AIM_HEIGHT, to_pixels};
use crate::feel::Shake;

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

    /// Gives the present press to nobody, until the button is let go.
    fn swallow(&mut self) {
        self.pressed = false;
        self.ignored = self.down;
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
    /// The last frame's window was not in front.
    away: bool,
}

impl InputLatch {
    /// Once per drawn frame.
    pub fn frame(&mut self, raw: RawInput) {
        // A window that has lost focus is never told that a button was let go.
        if !raw.focused {
            *self = InputLatch {
                away: true,
                ..InputLatch::default()
            };
            return;
        }
        // Whatever is down on the way back, such as the click that brought the
        // window forward, was not meant for the fight.
        let returning = std::mem::take(&mut self.away);
        self.mv = raw.mv;
        self.aim = raw.aim;
        self.attack
            .frame(raw.attack_down, raw.over_panel || returning);
        self.guard
            .frame(raw.guard_down, raw.over_panel || returning);
        self.dodge.frame(raw.dodge_down, returning);
    }

    /// Whatever is pressed now does nothing until it is pressed again. Movement
    /// is not a press, and carries on.
    pub fn swallow(&mut self) {
        self.attack.swallow();
        self.guard.swallow();
        self.dodge.swallow();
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

/// Down now, or pressed and let go since the last frame.
fn down<T: Copy + Eq + std::hash::Hash + Send + Sync + 'static>(
    input: &ButtonInput<T>,
    button: T,
) -> bool {
    input.pressed(button) || input.just_pressed(button)
}

/// Reads the keyboard, mouse and window into the latch.
pub(crate) fn gather(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    sim: Option<Res<SimState>>,
    // What was last drawn over the fight and to the view of it.
    (over_panel, shake): (Res<PointerOverPanel>, Res<Shake>),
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
            // The view was drawn jolted, and a hand that has not moved must not
            // turn the fighter. Nothing changes the shake between then and now.
            let cursor = cursor - to_pixels(shake.offset());
            // Pointing at a body, not at the ground under its feet, faces it.
            Some(cursor - to_pixels(fighter.pos) - Vec2::new(0.0, AIM_HEIGHT))
        })
        .unwrap_or_default();
    latch.frame(RawInput {
        mv: Vec2::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            axis(KeyCode::KeyW, KeyCode::KeyS),
        ),
        aim,
        attack_down: down(&mouse, MouseButton::Left),
        guard_down: down(&mouse, MouseButton::Right),
        dodge_down: down(&keys, KeyCode::Space),
        focused: window.focused,
        over_panel: over_panel.0,
    });
}

#[cfg(test)]
mod tests {
    use bevy::camera::RenderTargetInfo;
    use bevy::ecs::system::RunSystemOnce;
    use sim::driver::Driver;
    use sim::fighter::FighterId;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;
    use sim::world::World as Fight;

    use super::*;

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
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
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
        let (mut camera, mut transform) =
            cameras.single_mut(&mut world).map_err(|e| e.to_string())?;
        camera.computed.target_info = Some(RenderTargetInfo {
            physical_size: UVec2::new(1280, 720),
            scale_factor: 1.0,
        });
        // 320 by 180 art pixels in view, as at four screen pixels to one.
        camera.computed.clip_from_view =
            Mat4::from_scale(Vec3::new(1.0 / 160.0, 1.0 / 90.0, 0.001));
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
