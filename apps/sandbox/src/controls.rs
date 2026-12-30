//! The Controls tab, written for the hands and the fighter in use now.
//!
//! Only the last-used device is shown: a person on a controller does not
//! need the keyboard, and an archer does not need melee. The groups are
//! plain data so what is shown can be tested without a window.

use sim::troops::{Order, TroopKind};
use view::input::{Device, PadKind};

/// One titled set of rows: what to press, and what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub title: String,
    pub rows: Vec<(String, String)>,
}

/// What the tab is written for: the device last used, the fighter in hand
/// (`None` while watching), and the orders state to reflect.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    pub device: Device,
    pub fighter: Option<TroopKind>,
    pub picked: TroopKind,
    pub arcing: bool,
    pub order: Option<Order>,
    pub fire_anyway: bool,
}

fn group(title: &str, rows: Vec<(&str, &str)>) -> Group {
    Group {
        title: title.to_owned(),
        rows: rows
            .into_iter()
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
            .collect(),
    }
}

fn kind_name(kind: TroopKind) -> &'static str {
    match kind {
        TroopKind::Shield => "shield",
        TroopKind::Warrior => "warrior",
        TroopKind::Archer => "archer",
    }
}

fn order_name(order: Option<Order>) -> &'static str {
    match order {
        Some(Order::Hold) => "holding",
        Some(Order::Advance) => "advancing",
        Some(Order::FallBack) => "falling back",
        None => "no order yet",
    }
}

/// The heading over the tab: whose controls these are.
pub fn heading(shown: &Shown) -> String {
    let device = match shown.device {
        Device::Desk => "Keyboard and mouse".to_owned(),
        Device::Pad(PadKind::Xbox) => "Xbox controller".to_owned(),
        Device::Pad(PadKind::PlayStation) => "PlayStation controller".to_owned(),
        Device::Pad(PadKind::Nintendo) => "Nintendo controller".to_owned(),
        Device::Pad(PadKind::Generic) => "Controller".to_owned(),
    };
    match shown.fighter {
        Some(kind) => format!("{device} · you are the {}", kind_name(kind)),
        None => format!("{device} · watching"),
    }
}

/// Button names for a pad, by place: bottom, right, left and top face
/// buttons, the bumpers and triggers, and the middle buttons.
struct Buttons {
    bottom: &'static str,
    right: &'static str,
    left: &'static str,
    top: &'static str,
    lb: &'static str,
    rb: &'static str,
    rt: &'static str,
    menu: &'static str,
    view: &'static str,
}

fn buttons(kind: PadKind) -> Buttons {
    match kind {
        PadKind::Xbox => Buttons {
            bottom: "A",
            right: "B",
            left: "X",
            top: "Y",
            lb: "LB",
            rb: "RB",
            rt: "RT",
            menu: "Menu",
            view: "View",
        },
        PadKind::PlayStation => Buttons {
            bottom: "Cross",
            right: "Circle",
            left: "Square",
            top: "Triangle",
            lb: "L1",
            rb: "R1",
            rt: "R2",
            menu: "Options",
            view: "Create",
        },
        // Nintendo swaps the face letters against Xbox places.
        PadKind::Nintendo => Buttons {
            bottom: "B",
            right: "A",
            left: "Y",
            top: "X",
            lb: "L",
            rb: "R",
            rt: "ZR",
            menu: "+",
            view: "−",
        },
        PadKind::Generic => Buttons {
            bottom: "Bottom button",
            right: "Right button",
            left: "Left button",
            top: "Top button",
            lb: "Left bumper",
            rb: "Right bumper",
            rt: "Right trigger",
            menu: "Menu",
            view: "Select",
        },
    }
}

/// The whole tab, for the device and fighter in use.
pub fn groups(shown: &Shown) -> Vec<Group> {
    let archer = shown.fighter == Some(TroopKind::Archer);
    let watching = shown.fighter.is_none();
    let shot = if shown.arcing { "arcing" } else { "flat" };
    let picked = kind_name(shown.picked);
    let orders_now = format!(
        "{} are {} · {}",
        picked,
        order_name(shown.order),
        if shown.fire_anyway {
            "firing anyway"
        } else {
            "holding fire when a friend is at risk"
        }
    );
    match shown.device {
        Device::Desk => {
            let mut fight = Vec::new();
            if watching {
                fight.push(("Tab", "take control of the next fighter"));
            } else if archer {
                fight.push(("Hold left click", "draw the bow, let go to loose"));
                fight.push((
                    "Q",
                    if shown.arcing {
                        "shots are arcing (gold, raised bow): switch to flat"
                    } else {
                        "shots are flat: switch to arcing (gold, raised bow)"
                    },
                ));
                fight.push(("Right click", "guard"));
                fight.push(("Space", "dodge"));
                fight.push(("F", "shove: pins the feet, does no harm"));
            } else {
                fight.push(("Left click", "quick attack"));
                fight.push(("Hold left click", "heavy attack: breaks guards"));
                fight.push(("Right click", "guard; during your wind-up, feint"));
                fight.push(("Space", "dodge"));
                fight.push(("F", "shove: pins the feet, does no harm"));
            }
            vec![
                group("Move", vec![("W A S D", "move"), ("Mouse", "aim and face")]),
                group("Fight", fight),
                group(
                    &format!("Orders · {orders_now}"),
                    vec![
                        ("1 / 2 / 3", "pick shield, warrior or archer"),
                        ("Z", "the picked type holds here"),
                        ("X", "the picked type advances"),
                        ("C", "the picked type falls back"),
                        ("G", "the picked type fires anyway, or holds fire again"),
                    ],
                ),
                group(
                    "Sandbox",
                    vec![
                        ("Mouse wheel", "zoom"),
                        ("R", "fight again"),
                        ("T", "fight again with a new seed"),
                        ("P", "pause"),
                        ("N", "one step while paused"),
                        ("- / =", "slower / faster"),
                        ("Tab", "control the next fighter"),
                        ("V", "watch only"),
                        ("O", "overlays"),
                    ],
                ),
            ]
        }
        Device::Pad(kind) => {
            let b = buttons(kind);
            let mut fight: Vec<(String, String)> = Vec::new();
            let mut row = |input: &str, does: &str| {
                fight.push((input.to_owned(), does.to_owned()));
            };
            if watching {
                row(b.menu, "fight again");
            } else if archer {
                row(b.rb, "hold to draw the bow, let go to loose");
                row(
                    b.top,
                    if shown.arcing {
                        "shots are arcing (gold, raised bow): switch to flat"
                    } else {
                        "shots are flat: switch to arcing (gold, raised bow)"
                    },
                );
                row(b.lb, "guard");
                row(b.bottom, "dodge");
                row(b.left, "shove: pins the feet, does no harm");
            } else {
                row(b.rb, "quick attack");
                row(b.rt, "heavy attack: breaks guards");
                row(b.lb, "guard; during your wind-up, feint");
                row(b.bottom, "dodge");
                row(b.left, "shove: pins the feet, does no harm");
            }
            let _ = shot;
            vec![
                group(
                    "Move",
                    vec![
                        ("Left stick", "move"),
                        ("Right stick", "aim; let go to face the enemy"),
                    ],
                ),
                Group {
                    title: "Fight".to_owned(),
                    rows: fight,
                },
                group(
                    &format!("Orders · {orders_now}"),
                    vec![
                        ("D-pad left / right", "pick shield, warrior or archer"),
                        (b.right, "next order: hold, advance, fall back"),
                        (b.view, "the picked type fires anyway, or holds fire again"),
                    ],
                ),
                group(
                    "Sandbox",
                    vec![("D-pad up / down", "zoom"), (b.menu, "fight again")],
                ),
            ]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(device: Device, fighter: Option<TroopKind>) -> Shown {
        Shown {
            device,
            fighter,
            picked: TroopKind::Archer,
            arcing: true,
            order: Some(Order::Advance),
            fire_anyway: false,
        }
    }

    fn text(groups: &[Group]) -> String {
        groups
            .iter()
            .flat_map(|g| {
                std::iter::once(g.title.clone())
                    .chain(g.rows.iter().map(|(a, b)| format!("{a} {b}")))
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_pad_shows_no_keyboard_and_a_desk_shows_no_pad() {
        let pad = text(&groups(&shown(
            Device::Pad(PadKind::Xbox),
            Some(TroopKind::Warrior),
        )));
        assert!(!pad.contains("W A S D"), "keyboard on a pad:\n{pad}");
        assert!(!pad.contains("Left click"), "mouse on a pad:\n{pad}");
        assert!(pad.contains("Left stick"), "no stick:\n{pad}");
        let desk = text(&groups(&shown(Device::Desk, Some(TroopKind::Warrior))));
        assert!(!desk.contains("stick"), "pad at a desk:\n{desk}");
        assert!(!desk.contains("RB"), "pad at a desk:\n{desk}");
        assert!(desk.contains("W A S D"), "no keys:\n{desk}");
    }

    #[test]
    fn an_archer_sees_no_melee_and_a_warrior_sees_no_bow() {
        for device in [Device::Desk, Device::Pad(PadKind::Xbox)] {
            let archer = text(&groups(&shown(device, Some(TroopKind::Archer))));
            assert!(archer.contains("draw"), "archer cannot draw:\n{archer}");
            assert!(archer.contains("arcing"), "no shot mode:\n{archer}");
            assert!(!archer.contains("quick attack"), "melee shown:\n{archer}");
            assert!(!archer.contains("heavy attack"), "melee shown:\n{archer}");
            let warrior = text(&groups(&shown(device, Some(TroopKind::Warrior))));
            assert!(warrior.contains("quick attack"), "no quick:\n{warrior}");
            assert!(warrior.contains("heavy attack"), "no heavy:\n{warrior}");
            assert!(!warrior.contains("draw the bow"), "bow shown:\n{warrior}");
            assert!(!warrior.contains("shots are"), "shots shown:\n{warrior}");
        }
    }

    #[test]
    fn orders_name_the_picked_type_and_what_it_is_doing() {
        let all = text(&groups(&shown(Device::Desk, Some(TroopKind::Shield))));
        assert!(all.contains("archer are advancing"), "no state:\n{all}");
        assert!(
            all.contains("holding fire when a friend is at risk"),
            "no fire state:\n{all}"
        );
    }

    #[test]
    fn pad_names_follow_the_controller() {
        let ps = text(&groups(&shown(
            Device::Pad(PadKind::PlayStation),
            Some(TroopKind::Archer),
        )));
        assert!(ps.contains("Triangle"), "no Triangle:\n{ps}");
        assert!(ps.contains("R1"), "no R1:\n{ps}");
        assert!(!ps.contains("RB"), "Xbox names on a PlayStation pad:\n{ps}");
        let nintendo = text(&groups(&shown(
            Device::Pad(PadKind::Nintendo),
            Some(TroopKind::Warrior),
        )));
        // Dodge is the bottom button: B on Nintendo, A on Xbox.
        assert!(nintendo.contains("B dodge"), "wrong dodge:\n{nintendo}");
        assert_eq!(
            heading(&shown(Device::Pad(PadKind::PlayStation), None)),
            "PlayStation controller · watching"
        );
    }
}
