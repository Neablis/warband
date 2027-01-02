//! What the person is holding, kept until the next simulation step reads it.
//!
//! Frames are drawn more or less often than the fight steps, so a press is
//! remembered until a step takes it.

use bevy::prelude::*;
use sim::command::Command;
use sim::fighter::{AttackKind, Fighter, Press, Stance};
use sim::troops::{Order, TroopKind};

/// How far a stick has to lean before it counts: a resting stick is not still.
pub(super) const MOVE_DEADZONE: f32 = 0.2;
pub(super) const AIM_DEADZONE: f32 = 0.3;
/// How far a trigger is pulled to count, and how far back to be let go. Bevy
/// asks for three quarters, and a lighter pull would do nothing, unrecorded.
pub(super) const TRIGGER_DOWN: f32 = 0.25;
pub(super) const TRIGGER_UP: f32 = 0.15;
/// Pixels scrolled on a trackpad that count as one notch of a wheel.
pub(super) const SCROLL_NOTCH: f32 = 40.0;

/// The keys whose press says the person is at the keyboard.
pub(super) const DESK_KEYS: [KeyCode; 8] = [
    KeyCode::KeyW,
    KeyCode::KeyA,
    KeyCode::KeyS,
    KeyCode::KeyD,
    KeyCode::Space,
    KeyCode::KeyF,
    KeyCode::KeyQ,
    KeyCode::KeyE,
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
pub(super) struct Seen {
    pub(super) cursor: Option<Vec2>,
    /// A key or mouse button was pressed.
    pub(super) desk: bool,
    /// A pad button was pressed.
    pub(super) pressed: bool,
    /// A pad button is down.
    pub(super) holding: bool,
    /// The left stick is leaning.
    pub(super) walking: bool,
    /// The right stick is leaning.
    pub(super) aiming: bool,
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
            // Squad orders are issued by the command seat (M6 part 6),
            // not latched here.
            ..Command::default()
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

mod gather;

pub use gather::queue_panel_order;
pub(crate) use gather::{gather, light_trigger, pan, zoom};

#[cfg(test)]
#[path = "../input_tests.rs"]
mod tests;
