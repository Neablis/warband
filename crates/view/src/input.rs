//! What the person is holding, kept until the next simulation step reads it.
//!
//! Frames are drawn more or less often than the fight steps, so a press is
//! remembered until a step takes it.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::command::Command;
use sim::fighter::{AttackKind, Fighter, Press, Stance};
use sim::world::World as Fight;

use crate::SimState;
use crate::draw::{AIM_HEIGHT, to_pixels};
use crate::feel::Shake;

/// How far a stick has to lean before it counts: a resting stick is not still.
const MOVE_DEADZONE: f32 = 0.2;
const AIM_DEADZONE: f32 = 0.3;

/// The keys whose press says the person is at the keyboard.
const DESK_KEYS: [KeyCode; 5] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::Space,
];

/// A controller's fighting buttons, each down now or pressed and let go since
/// the last frame. Its sticks arrive in `RawInput`'s `mv` and `aim`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawPad {
    /// Right bumper.
    pub quick_down: bool,
    /// Right trigger.
    pub heavy_down: bool,
    /// Left bumper.
    pub guard_down: bool,
    /// The bottom face button (A).
    pub dodge_down: bool,
}

/// The controls as one drawn frame saw them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawInput {
    pub mv: Vec2,
    /// Which way to face, of any length: from the fighter to the cursor, or
    /// where the controller says.
    pub aim: Vec2,
    /// Down now, or pressed and let go since the last frame.
    pub attack_down: bool,
    pub guard_down: bool,
    pub dodge_down: bool,
    pub focused: bool,
    /// The cursor is over a panel, so a click belongs to the panel.
    pub over_panel: bool,
    pub pad: RawPad,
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
    /// True when this frame brought a new press for the fight.
    fn frame(&mut self, down: bool, over_panel: bool) -> bool {
        let new = down && !self.down;
        if new {
            self.ignored = over_panel;
            self.pressed |= !over_panel;
        }
        self.down = down;
        new && !over_panel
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

/// Which of the two the person last used, which decides where the aim is from.
#[derive(Clone, Copy, Debug, Default)]
struct Hands {
    on_pad: bool,
    /// Where the cursor was last seen.
    cursor: Option<Vec2>,
}

impl Hands {
    /// Once per drawn frame. A resting cursor says nothing, and the mouse may
    /// aim while the left stick walks.
    fn frame(&mut self, cursor: Option<Vec2>, desk: bool, pad: bool, walking: bool, aiming: bool) {
        let moved = cursor.is_some() && cursor != self.cursor;
        if (moved || desk) && !pad && !aiming {
            self.on_pad = false;
        } else if pad || walking || aiming {
            self.on_pad = true;
        }
        self.cursor = cursor.or(self.cursor);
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
    pad_quick: Button,
    pad_heavy: Button,
    pad_guard: Button,
    pad_dodge: Button,
    /// The trigger was pulled and its heavy has not yet been settled, so the
    /// attack is held for it, however briefly the finger was there.
    heavy: bool,
    hands: Hands,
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
                hands: self.hands,
                ..InputLatch::default()
            };
            return;
        }
        // Whatever is down on the way back, such as the click that brought the
        // window forward, was not meant for the fight.
        let returning = std::mem::take(&mut self.away);
        self.mv = raw.mv;
        self.aim = raw.aim;
        let clicked = self
            .attack
            .frame(raw.attack_down, raw.over_panel || returning);
        // Where the cursor is has nothing to do with a controller's buttons.
        let bumped = self.pad_quick.frame(raw.pad.quick_down, returning);
        let pulled = self.pad_heavy.frame(raw.pad.heavy_down, returning);
        self.pad_guard.frame(raw.pad.guard_down, returning);
        self.pad_dodge.frame(raw.pad.dodge_down, returning);
        // The latest attack asked for wins, and the trigger wins a tie.
        if clicked || bumped {
            self.heavy = false;
        }
        self.heavy |= pulled;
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
        self.pad_quick.swallow();
        self.pad_heavy.swallow();
        self.pad_guard.swallow();
        self.pad_dodge.swallow();
        self.heavy = false;
    }

    /// Once per simulation step.
    pub fn take(&mut self) -> Command {
        // A guard tapped between two steps is still up for one, so that it can feint.
        let guard_tapped = self.guard.take_press() | self.pad_guard.take_press();
        Command {
            mv: self.mv,
            face: self.aim,
            attack_pressed: self.attack.take_press()
                | self.pad_quick.take_press()
                | self.pad_heavy.take_press(),
            // The right bumper is never held: it is the quick button, however
            // long the finger stays on it.
            attack_held: self.attack.held() || self.heavy,
            guard: self.guard.held() || self.pad_guard.held() || guard_tapped,
            dodge_pressed: self.dodge.take_press() | self.pad_dodge.take_press(),
        }
    }

    /// After a step, with the person's fighter as it left them. Lets go of a
    /// pulled trigger once it can no longer make a heavy: the heavy has begun,
    /// or the attack was lost.
    pub fn settle(&mut self, fighter: Option<&Fighter>) {
        self.heavy &= fighter.is_some_and(|f| {
            // Kept to be started later, or in the wind-up that can still turn.
            f.remembered.is_some_and(|r| r.press == Press::Attack)
                || matches!(
                    f.stance,
                    Stance::WindUp {
                        kind: AttackKind::Quick,
                        ..
                    }
                )
        });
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

/// Reads the keyboard, mouse, controllers and window into the latch.
pub(crate) fn gather(
    (keys, mouse, pads): (
        Res<ButtonInput<KeyCode>>,
        Res<ButtonInput<MouseButton>>,
        Query<&Gamepad>,
    ),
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
    // With more than one controller, the stick pushed furthest is the one in use.
    let furthest = |stick: fn(&Gamepad) -> Vec2| {
        pads.iter()
            .map(stick)
            .max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .unwrap_or_default()
    };
    let walk = lean(furthest(Gamepad::left_stick), MOVE_DEADZONE);
    let point = lean(furthest(Gamepad::right_stick), AIM_DEADZONE);
    let pad = |button| pads.iter().any(|p| down(p.digital(), button));
    let pad_pressed = pads.iter().any(|p| p.get_just_pressed().next().is_some());
    let desk_pressed = mouse.get_just_pressed().next().is_some()
        || DESK_KEYS.iter().any(|&key| keys.just_pressed(key));
    latch.hands.frame(
        window.cursor_position(),
        desk_pressed,
        pad_pressed,
        walk != Vec2::ZERO,
        point != Vec2::ZERO,
    );

    let (camera, camera_transform) = *camera;
    let aim = sim
        .and_then(|sim| {
            let player = sim.driver.possessed?;
            let fighter = sim.world.fighters.iter().find(|f| f.id == player)?;
            if latch.hands.on_pad {
                return Some(if point == Vec2::ZERO {
                    nearest_enemy(&sim.world, fighter)
                } else {
                    point
                });
            }
            let cursor = window.cursor_position()?;
            let cursor = camera.viewport_to_world_2d(camera_transform, cursor).ok()?;
            // The view was drawn jolted, and a hand that has not moved must not
            // turn the fighter. Nothing changes the shake between then and now.
            let cursor = cursor - to_pixels(shake.offset());
            // Pointing at a body, not at the ground under its feet, faces it.
            Some(cursor - to_pixels(fighter.pos) - Vec2::new(0.0, AIM_HEIGHT))
        })
        .unwrap_or_default();
    let keyed = Vec2::new(
        axis(KeyCode::KeyD, KeyCode::KeyA),
        axis(KeyCode::KeyW, KeyCode::KeyS),
    );
    latch.frame(RawInput {
        mv: if walk == Vec2::ZERO { keyed } else { walk },
        aim,
        attack_down: down(&mouse, MouseButton::Left),
        guard_down: down(&mouse, MouseButton::Right),
        dodge_down: down(&keys, KeyCode::Space),
        focused: window.focused,
        over_panel: over_panel.0,
        pad: RawPad {
            quick_down: pad(GamepadButton::RightTrigger),
            heavy_down: pad(GamepadButton::RightTrigger2),
            guard_down: pad(GamepadButton::LeftTrigger),
            dodge_down: pad(GamepadButton::South),
        },
    });
}

#[cfg(test)]
mod tests {
    use bevy::camera::RenderTargetInfo;
    use bevy::ecs::system::RunSystemOnce;
    use sim::combat::Event;
    use sim::driver::Driver;
    use sim::fighter::FighterId;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;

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

    fn trigger() -> RawInput {
        RawInput {
            pad: RawPad {
                heavy_down: true,
                ..RawPad::default()
            },
            ..idle()
        }
    }

    fn bumper() -> RawInput {
        RawInput {
            pad: RawPad {
                quick_down: true,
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
            let commands = [(FighterId(0), latch.take())].into();
            let events = self.0.step(&commands);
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
    fn a_bumper_after_the_trigger_takes_its_place() {
        let mut latch = InputLatch::default();
        latch.frame(trigger());
        latch.frame(bumper());
        let command = latch.take();
        assert!(command.attack_pressed);
        assert!(!command.attack_held, "the quick would become a heavy");
    }

    #[test]
    fn losing_focus_releases_the_controller() {
        let mut latch = InputLatch::default();
        let all = RawInput {
            pad: RawPad {
                quick_down: true,
                heavy_down: true,
                guard_down: true,
                dodge_down: true,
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
                quick_down: true,
                ..RawPad::default()
            },
            ..idle()
        });
        let command = latch.take();
        assert!(command.guard && command.attack_pressed);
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
    fn the_controller_buttons_are_gathered() -> Result<(), String> {
        for (button, expect) in [
            (GamepadButton::RightTrigger, (true, false, false, false)),
            (GamepadButton::RightTrigger2, (true, true, false, false)),
            (GamepadButton::LeftTrigger, (false, false, true, false)),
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
        assert_eq!(pushed.face, Vec2::NEG_Y);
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
        assert_eq!(gathered(&mut world)?.face, Vec2::new(0.0, 3.0));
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
        assert_eq!(gathered(&mut world)?.face, Vec2::X, "the stick did not aim");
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
}
