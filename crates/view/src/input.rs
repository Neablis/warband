//! What the person is holding, kept until the next simulation step reads it.
//!
//! Frames are drawn more or less often than the fight steps, so a press is
//! remembered until a step takes it.

use bevy::input::gamepad::{ButtonSettings, GamepadSettings};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::command::Command;
use sim::fighter::{AttackKind, Fighter, Press, Stance};
use sim::troops::{Order, TroopKind};
use sim::world::World as Fight;

use crate::SimState;
use crate::draw::{AIM_HEIGHT, Zoom, to_pixels};
use crate::feel::Shake;

/// How far a stick has to lean before it counts: a resting stick is not still.
const MOVE_DEADZONE: f32 = 0.2;
const AIM_DEADZONE: f32 = 0.3;
/// How far a trigger is pulled to count, and how far back to be let go. Bevy
/// asks for three quarters, and a lighter pull would do nothing, unrecorded.
const TRIGGER_DOWN: f32 = 0.25;
const TRIGGER_UP: f32 = 0.15;
/// Pixels scrolled on a trackpad that count as one notch of a wheel.
const SCROLL_NOTCH: f32 = 40.0;

/// The keys whose press says the person is at the keyboard.
const DESK_KEYS: [KeyCode; 6] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::Space,
    KeyCode::KeyF,
];

/// Which controller is in hand, by the names on its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PadKind {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
    Generic,
}

/// The device last used, for writing controls for the hands in use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    Desk,
    Pad(PadKind),
}

/// Whose pad this is, from its name and USB vendor. Unknown pads keep
/// plain place names rather than borrowed letters.
pub fn pad_kind(name: &str, vendor_id: Option<u16>) -> PadKind {
    let name = name.to_ascii_lowercase();
    if vendor_id == Some(0x045e) || name.contains("xbox") || name.contains("xinput") {
        PadKind::Xbox
    } else if vendor_id == Some(0x054c)
        || name.contains("dualsense")
        || name.contains("dualshock")
        || name.contains("playstation")
        || name.contains("wireless controller")
    {
        PadKind::PlayStation
    } else if vendor_id == Some(0x057e)
        || name.contains("nintendo")
        || name.contains("pro controller")
    {
        PadKind::Nintendo
    } else if name.is_empty() && vendor_id.is_none() {
        // Bevy's unnamed pad, and the pads in tests: the letters the
        // sandbox has always shown.
        PadKind::Xbox
    } else {
        PadKind::Generic
    }
}

/// A controller's fighting buttons, each down now or pressed and let go since
/// the last frame. Its sticks arrive in `RawInput`'s `mv` and `aim`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawPad {
    /// Left bumper: the primary verb (quick, or a flat shot).
    pub primary_down: bool,
    /// Right bumper: the secondary verb (heavy, or an arcing shot).
    pub secondary_down: bool,
    /// Left trigger: guard.
    pub guard_down: bool,
    /// The bottom face button (A).
    pub dodge_down: bool,
    /// The left face button (X).
    pub shove_down: bool,
    /// D-pad left and right: pick the type orders go to, as 1/2/3.
    pub pick_prev_down: bool,
    pub pick_next_down: bool,
    /// The right face button (B): the picked type's next order.
    pub order_down: bool,
    /// View/Select: fire anyway or hold fire, as G.
    pub fire_down: bool,
}

/// The controls as one drawn frame saw them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawInput {
    pub mv: Vec2,
    /// Which way to face, of any length: from the fighter to the cursor, or
    /// where the controller says.
    pub aim: Vec2,
    /// Down now, or pressed and let go since the last frame.
    /// Left click: the primary verb (quick, or a flat shot).
    pub primary_down: bool,
    /// Right click: the secondary verb (heavy, or an arcing shot).
    pub secondary_down: bool,
    /// Shift: guard.
    pub guard_down: bool,
    pub dodge_down: bool,
    /// F.
    pub shove_down: bool,
    /// 1, 2 or 3: which type orders go to.
    pub pick: Option<TroopKind>,
    /// Z hold, X advance, C fall back, for the picked type.
    pub order: Option<Order>,
    /// G: fire anyway, or hold fire again, for the picked type.
    pub fire_toggle: bool,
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
    /// Whose pad was last used.
    pad: PadKind,
    /// The mouse or keyboard has been used since the last pad button or right
    /// stick, so walking on the left stick leaves the aim where it is.
    at_desk: bool,
    /// Where the cursor was last seen.
    cursor: Option<Vec2>,
}

/// What one drawn frame showed of the person's hands.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    cursor: Option<Vec2>,
    /// A key or mouse button was pressed.
    desk: bool,
    /// A pad button was pressed.
    pressed: bool,
    /// A pad button is down.
    holding: bool,
    /// The left stick is leaning.
    walking: bool,
    /// The right stick is leaning.
    aiming: bool,
}

impl Hands {
    /// Once per drawn frame. A resting cursor says nothing, and a cursor that
    /// moves under a held pad button is a brushed trackpad.
    fn frame(&mut self, seen: Seen) {
        let moved = matches!((self.cursor, seen.cursor), (Some(a), Some(b)) if a != b);
        if seen.pressed || seen.aiming {
            self.took_pad();
        } else if seen.desk || (moved && !seen.holding) {
            self.on_pad = false;
            self.at_desk = true;
        } else if seen.walking && !self.at_desk {
            self.on_pad = true;
        }
        self.cursor = seen.cursor.or(self.cursor);
    }

    fn took_pad(&mut self) {
        self.on_pad = true;
        self.at_desk = false;
    }
}

/// What a pulled trigger still asks to be a heavy. While it asks, the attack is
/// held for it, however briefly the finger was there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pull {
    #[default]
    Spent,
    /// Pulled, and no wind-up has begun for it.
    Waiting,
    /// A quick is winding up that is to turn into the heavy.
    WindingUp,
}

/// Turns frames of input into one `Command` per step.
#[derive(Resource, Default)]
pub struct InputLatch {
    mv: Vec2,
    aim: Vec2,
    primary: Button,
    secondary: Button,
    guard: Button,
    dodge: Button,
    shove: Button,
    pad_primary: Button,
    pad_secondary: Button,
    pad_guard: Button,
    pad_dodge: Button,
    pad_shove: Button,
    pad_pick_prev: Button,
    pad_pick_next: Button,
    pad_order: Button,
    pad_fire: Button,
    /// The last order sent to each type, so the pad can cycle it.
    sent_order: [Option<Order>; 3],
    pull: Pull,
    /// The type orders go to.
    picked: TroopKind,
    /// The next shot arcs, chosen by the button that asked for it.
    next_arcing: bool,
    /// Fire-anyway as last sent, by type, so G can flip it.
    fire: [bool; 3],
    pending_order: Option<(TroopKind, Order)>,
    pending_fire: Option<(TroopKind, bool)>,
    hands: Hands,
    /// The last frame's window was not in front.
    away: bool,
    /// The signs of a walk held over from another body. Each part of the walk
    /// does nothing until it is let go or turned the other way.
    stale: Vec2,
    /// The held-over parts that are no more than a stick straying beside the
    /// other. Such a part also counts again once it is clearly the larger one.
    strayed: BVec2,
}

impl InputLatch {
    /// Once per drawn frame.
    pub fn frame(&mut self, raw: RawInput) {
        // A window that has lost focus is never told that a button was let go.
        if !raw.focused {
            *self = InputLatch {
                away: true,
                hands: self.hands,
                stale: self.stale,
                strayed: self.strayed,
                ..InputLatch::default()
            };
            return;
        }
        // Whatever is down on the way back, such as the click that brought the
        // window forward, was not meant for the fight.
        let returning = std::mem::take(&mut self.away);
        self.mv = raw.mv;
        let Vec2 { x, y } = raw.mv;
        outlive(&mut self.stale.x, &mut self.strayed.x, x, y);
        outlive(&mut self.stale.y, &mut self.strayed.y, y, x);
        self.aim = raw.aim;
        let primary_new = self
            .primary
            .frame(raw.primary_down, raw.over_panel || returning);
        let secondary_new = self
            .secondary
            .frame(raw.secondary_down, raw.over_panel || returning);
        if secondary_new {
            self.pull = Pull::Waiting;
            self.next_arcing = true;
        } else if primary_new {
            self.next_arcing = false;
        }
        // Where the cursor is has nothing to do with a controller's buttons.
        let bumped = self.pad_primary.frame(raw.pad.primary_down, returning);
        let pulled = self.pad_secondary.frame(raw.pad.secondary_down, returning);
        let guarded = self.pad_guard.frame(raw.pad.guard_down, returning);
        let dodged = self.pad_dodge.frame(raw.pad.dodge_down, returning);
        // A later bumper or click does not take a trigger's heavy back.
        if pulled {
            self.pull = Pull::Waiting;
            self.next_arcing = true;
        } else if bumped {
            self.next_arcing = false;
        }
        let shoved = self.pad_shove.frame(raw.pad.shove_down, returning);
        let picked_prev = self.pad_pick_prev.frame(raw.pad.pick_prev_down, returning);
        let picked_next = self.pad_pick_next.frame(raw.pad.pick_next_down, returning);
        let ordered = self.pad_order.frame(raw.pad.order_down, returning);
        let fired = self.pad_fire.frame(raw.pad.fire_down, returning);
        if bumped || pulled || guarded || dodged || shoved {
            self.hands.took_pad();
        }
        if !returning && (picked_prev || picked_next || ordered || fired) {
            self.hands.took_pad();
            let step = i32::from(picked_next) - i32::from(picked_prev);
            if step != 0 {
                let at = (self.picked.index() as i32 + step).rem_euclid(3) as usize;
                self.picked = TroopKind::ALL[at];
            }
            if ordered {
                let at = self.picked.index();
                let next = match self.sent_order[at] {
                    None => Order::Hold,
                    Some(Order::Hold) => Order::Advance,
                    Some(Order::Advance) => Order::FallBack,
                    Some(Order::FallBack) => Order::Reserve,
                    Some(Order::Reserve) => Order::Commit,
                    Some(Order::Commit) => Order::Hold,
                };
                self.sent_order[at] = Some(next);
                self.pending_order = Some((self.picked, next));
            }
            if fired {
                let at = self.picked.index();
                self.fire[at] = !self.fire[at];
                self.pending_fire = Some((self.picked, self.fire[at]));
            }
        }
        if !returning && !raw.over_panel {
            if let Some(pick) = raw.pick {
                self.picked = pick;
            }
            if let Some(order) = raw.order {
                self.sent_order[self.picked.index()] = Some(order);
                self.pending_order = Some((self.picked, order));
            }
            if raw.fire_toggle {
                let at = self.picked.index();
                self.fire[at] = !self.fire[at];
                self.pending_fire = Some((self.picked, self.fire[at]));
            }
        }
        self.guard
            .frame(raw.guard_down, raw.over_panel || returning);
        self.dodge.frame(raw.dodge_down, returning);
        self.shove.frame(raw.shove_down, returning);
    }

    /// Whatever is pressed now does nothing until it is pressed again. Movement
    /// is not a press, and carries on.
    pub fn swallow(&mut self) {
        self.primary.swallow();
        self.secondary.swallow();
        self.guard.swallow();
        self.dodge.swallow();
        self.shove.swallow();
        self.pad_primary.swallow();
        self.pad_secondary.swallow();
        self.pad_guard.swallow();
        self.pad_dodge.swallow();
        self.pad_shove.swallow();
        self.pad_pick_prev.swallow();
        self.pad_pick_next.swallow();
        self.pad_order.swallow();
        self.pad_fire.swallow();
        self.pull = Pull::Spent;
    }

    /// As `swallow`, and a walk under way stops too, until the keys or the stick
    /// are let go. A direction pressed afresh counts.
    pub fn let_go(&mut self) {
        self.swallow();
        // A sliver beside the larger part is the stick straying, not a direction held.
        let strays = |part: f32, other: f32| part.abs() < STRAY && part.abs() < other.abs();
        let Vec2 { x, y } = self.mv;
        self.stale = Vec2::new(sign(x), sign(y));
        self.strayed = BVec2::new(strays(x, y), strays(y, x));
    }

    /// Whether the person last used a controller.
    pub fn on_pad(&self) -> bool {
        self.hands.on_pad
    }

    /// The device last used, for the controls written for it.
    pub fn device(&self) -> Device {
        if self.hands.on_pad {
            Device::Pad(self.hands.pad)
        } else {
            Device::Desk
        }
    }

    /// The type orders go to, for the hint that says so.
    pub fn picked(&self) -> TroopKind {
        self.picked
    }

    /// Once per simulation step.
    pub fn take(&mut self) -> Command {
        // A guard tapped between two steps is still up for one, so that it can feint.
        let guard_tapped = self.guard.take_press() | self.pad_guard.take_press();
        // While part of a walk is held over, a small other part is the stick
        // wavering, and a dodge would take it at full speed.
        let held_over = self.stale != Vec2::ZERO;
        let counted = |part: f32, stale: f32| {
            if stale != 0.0 || (held_over && part.abs() < STRAY) {
                0.0
            } else {
                part
            }
        };
        let attack_pressed = self.primary.take_press()
            | self.secondary.take_press()
            | self.pad_primary.take_press()
            | self.pad_secondary.take_press();
        Command {
            mv: Vec2::new(
                counted(self.mv.x, self.stale.x),
                counted(self.mv.y, self.stale.y),
            ),
            face: self.aim,
            attack_pressed,
            // The secondary button asks for a heavy (or an arcing shot);
            // the pull keeps asking through the wind-up tell.
            attack_held: self.pull != Pull::Spent,
            guard: self.guard.held() || self.pad_guard.held() || guard_tapped,
            dodge_pressed: self.dodge.take_press() | self.pad_dodge.take_press(),
            shove_pressed: self.shove.take_press() | self.pad_shove.take_press(),
            // The attack button draws a bow too; the sim ignores it for the rest.
            shoot_pressed: attack_pressed,
            shoot_held: self.primary.held()
                || self.secondary.held()
                || self.pad_primary.held()
                || self.pad_secondary.held(),
            arcing: self.next_arcing,
            aim: self.aim / crate::figure::PIXELS_PER_METRE,
            order: self.pending_order.take(),
            fire_anyway: self.pending_fire.take(),
        }
    }

    /// After a step, with the person's fighter as it left them. Lets go of a
    /// pulled trigger once it can no longer make a heavy: its wind-up is over,
    /// or the attack was lost.
    pub fn settle(&mut self, fighter: Option<&Fighter>) {
        self.pull = match (self.pull, fighter) {
            (Pull::Spent, _) | (_, None) => Pull::Spent,
            // In the wind-up that can still turn.
            (
                _,
                Some(Fighter {
                    stance:
                        Stance::WindUp {
                            kind: AttackKind::Quick,
                            ..
                        },
                    ..
                }),
            ) => Pull::WindingUp,
            // Kept to be started later. A press kept during the trigger's own
            // wind-up is a next attack, which `WindingUp` leaves alone.
            (Pull::Waiting, Some(f)) if f.remembered.is_some_and(|r| r.press == Press::Attack) => {
                Pull::Waiting
            }
            (Pull::Waiting | Pull::WindingUp, Some(_)) => Pull::Spent,
        };
    }
}

/// The most of a walk that a stick held another way strays by.
const STRAY: f32 = 0.2;

/// What a new frame's walk leaves of one held-over part, `other` being the
/// other part. A part that sinks to a sliver beside it is straying from then on,
/// until the stick has clearly turned its way.
fn outlive(stale: &mut f32, strayed: &mut bool, part: f32, other: f32) {
    if sign(part).total_cmp(stale).is_ne() || (*strayed && part.abs() > other.abs() + STRAY) {
        *stale = 0.0;
        *strayed = false;
    } else if part.abs() < STRAY && other.abs() >= STRAY {
        *strayed = true;
    }
}

/// 1, -1, or 0 for none.
fn sign(part: f32) -> f32 {
    if part == 0.0 { 0.0 } else { part.signum() }
}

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

/// Every controller connected, with the name the system gave it.
type Pads<'w, 's> = Query<'w, 's, (&'static Gamepad, Option<&'static Name>)>;

/// A right stick's aim, in the pixels the latch carries: direction from the
/// stick, distance from how far it leans, spanning an arcing shot's range
/// so a person on a controller can choose where the arrow lands. A bare
/// unit vector here clamped every arcing shot to minimum range.
fn pad_aim(point: Vec2) -> Vec2 {
    let bow = sim::troops::troop(sim::troops::TroopKind::Archer).bow;
    let (min, max) = bow.map_or((12.0, 40.0), |b| (b.arc_min_range, b.arc_max_range));
    let lean = point.length().clamp(0.0, 1.0);
    let metres = min + (max - min) * lean;
    point.normalize_or_zero() * metres * crate::figure::PIXELS_PER_METRE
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
    let aim = sim
        .and_then(|sim| {
            let player = sim.driver.possessed?;
            let fighter = sim.world.fighters.iter().find(|f| f.id == player)?;
            if latch.hands.on_pad {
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
        primary_down: down(&mouse, MouseButton::Left),
        secondary_down: down(&mouse, MouseButton::Right),
        guard_down: down(&keys, KeyCode::ShiftLeft) || down(&keys, KeyCode::ShiftRight),
        dodge_down: down(&keys, KeyCode::Space),
        shove_down: down(&keys, KeyCode::KeyF),
        pick: if keys.just_pressed(KeyCode::Digit1) {
            Some(TroopKind::Shield)
        } else if keys.just_pressed(KeyCode::Digit2) {
            Some(TroopKind::Warrior)
        } else if keys.just_pressed(KeyCode::Digit3) {
            Some(TroopKind::Archer)
        } else {
            None
        },
        order: if keys.just_pressed(KeyCode::KeyZ) {
            Some(Order::Hold)
        } else if keys.just_pressed(KeyCode::KeyX) {
            Some(Order::Advance)
        } else if keys.just_pressed(KeyCode::KeyC) {
            Some(Order::FallBack)
        } else {
            None
        },
        fire_toggle: keys.just_pressed(KeyCode::KeyG),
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

#[cfg(test)]
mod tests {
    use bevy::camera::RenderTargetInfo;
    use bevy::ecs::system::RunSystemOnce;
    use sim::combat::Event;
    use sim::command::orders;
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
}
