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
    pub order: Option<Order>,
    pub fire_anyway: bool,
    pub commanding: bool,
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
        Some(Order::Reserve) => "in reserve",
        Some(Order::Commit) => "committed",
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
    lt: &'static str,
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
            lt: "LT",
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
            lt: "L2",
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
            lt: "ZL",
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
            lt: "Left trigger",
            menu: "Menu",
            view: "Select",
        },
    }
}

/// The whole tab, for the device and fighter in use.
pub fn groups(shown: &Shown) -> Vec<Group> {
    let archer = shown.fighter == Some(TroopKind::Archer);
    let watching = shown.fighter.is_none();
    let picked = kind_name(shown.picked);
    // Fire state is only written for archers: warriors and shields
    // have no fire to hold, and claiming one for them was noise.
    let orders_now = if shown.picked == TroopKind::Archer {
        format!(
            "{} are {} · {}",
            picked,
            order_name(shown.order),
            if shown.fire_anyway {
                "firing anyway"
            } else {
                "holding fire when a friend is at risk"
            }
        )
    } else {
        format!("{} are {}", picked, order_name(shown.order))
    };
    match shown.device {
        Device::Desk => desk_groups(archer, watching, &orders_now, shown.commanding),
        Device::Pad(kind) => pad_groups(kind, archer, watching, &orders_now, shown.commanding),
    }
}

fn desk_fight(archer: bool, watching: bool) -> Vec<(&'static str, &'static str)> {
    let mut fight = Vec::new();
    if watching {
        fight.push(("Tab", "take control of the next fighter"));
    } else if archer {
        fight.push((
            "Left click",
            "flat shot: fast, first body stops it; spent arrows can be scavenged",
        ));
        fight.push((
            "Right click",
            "arcing shot: hold, ring starts near and speeds up, circle grows, release",
        ));
        fight.push((
            "Shift",
            "guard: time the raise; holding costs pace; a blocked blow costs breath",
        ));
        fight.push(("Space", "dodge"));
        fight.push(("F", "shove: pins the feet, does no harm"));
    } else {
        fight.push(("Left click", "quick attack"));
        fight.push(("Right click", "heavy attack: breaks guards"));
        fight.push((
            "Shift",
            "guard: time the raise to intercept; holding costs pace; a blocked blow costs breath",
        ));
        fight.push(("Space", "dodge"));
        fight.push(("F", "shove: pins the feet, does no harm"));
    }
    fight
}

fn desk_groups(archer: bool, watching: bool, orders_now: &str, commanding: bool) -> Vec<Group> {
    let fight = desk_fight(archer, watching);
    let all = vec![
        group(
            "Command squads · start here",
            vec![
                (
                    "Click the order buttons",
                    "under the banner: Hold / Advance / Fall back / Charge, the formation, and the toggles this squad can use. The lit button is the order it is following; … means ordered, still landing. No keys to memorise — the keys below are shortcuts, named on the buttons",
                ),
                (
                    "Q",
                    "leave your soldier and command squads; Q again goes back into him. Orders stand while you are away",
                ),
                (
                    "E",
                    "select the next squad (Shift+E: previous). The banner names the selected squad and what it is following",
                ),
                ("Click a squad", "select it only, without moving it"),
                (
                    "Right-click ground",
                    "selected squad goes to that place; right-clicking another squad selects it instead",
                ),
                (
                    "Left-drag anywhere",
                    "draw the formation line: press and release are its ends (place, width, facing). With the shield wall on, the thick bar is where nobody gets through",
                ),
                (
                    "X / C / B",
                    "shortcut for the Advance / Fall back / Charge buttons; press again to hold rank",
                ),
                (
                    "F",
                    "cycle formation, or click Line / Wedge / Column under the banner",
                ),
                (
                    "G",
                    "fire at will / hold fire. The button only appears for squads it applies to: those with a bow still standing",
                ),
                (
                    "H",
                    "shield wall on or off; shields holding in a line are one already, and stay one when you draw them a new line",
                ),
                (
                    "P + click/drag",
                    "pause-plan with ghost lines; drawn line auto-faces, Z anchors",
                ),
                (
                    "1 / 2 / 3",
                    "select a squad that is mostly shields / swords / bows (the weapon most still standing hold); press again for the next",
                ),
                ("7 / 8 / 9", "presets: mixed, shield-archer, archers hold"),
                ("Enter", "possess the selected squad's next soldier"),
                ("Alt+click", "possess the soldier clicked, either side"),
            ],
        ),
        group(
            "Move",
            vec![
                (
                    "W A S D",
                    "move: backwards is half speed; moving fast gives no breath back",
                ),
                ("Mouse", "aim and face"),
                (
                    "Tab",
                    "control the next fighter (not squad selection: that is E)",
                ),
            ],
        ),
        group("Fight", fight),
        group(
            &format!("Whole-type orders while possessed · {orders_now}"),
            vec![
                (
                    "1 / 2 / 3",
                    "pick every shield, warrior or archer on your side",
                ),
                ("Z", "the picked type holds here"),
                ("X", "the picked type advances"),
                ("C", "the picked type falls back"),
                ("G", "archers only: fire anyway, or hold fire again"),
                (
                    "Note",
                    "for one squad only, use the command seat (Q) instead",
                ),
            ],
        ),
        group(
            "Sandbox & declutter",
            vec![
                (
                    "O",
                    "debug helpers: every arc, label and bar (off by default)",
                ),
                ("Mouse wheel", "zoom"),
                ("R", "fight again"),
                ("T", "fight again with a new seed"),
                ("P", "pause (C while paused: character panel)"),
                ("N", "one step while paused"),
                ("- / =", "slower / faster"),
                ("V", "watch only (Q then possesses a blue soldier)"),
            ],
        ),
    ];
    if commanding {
        all.into_iter()
            .filter(|g| g.title.starts_with("Command") || g.title.starts_with("Sandbox"))
            .collect()
    } else {
        all.into_iter()
            .filter(|g| !g.title.starts_with("Command"))
            .collect()
    }
}

fn pad_groups(
    kind: PadKind,
    archer: bool,
    watching: bool,
    orders_now: &str,
    commanding: bool,
) -> Vec<Group> {
    let b = buttons(kind);
    let mut fight: Vec<(String, String)> = Vec::new();
    let mut row = |input: &str, does: &str| {
        fight.push((input.to_owned(), does.to_owned()));
    };
    if watching {
        row(b.menu, "fight again");
    } else if archer {
        row(
            b.lb,
            "flat shot: fast, first body stops it; spent arrows can be scavenged",
        );
        row(
            b.rb,
            "arcing shot: hold, ring starts near and speeds up, circle grows, release",
        );
        row(
            b.lt,
            "guard: time the raise; holding costs pace; a blocked blow costs breath",
        );
        row(b.bottom, "dodge");
        row(b.left, "shove: pins the feet, does no harm");
    } else {
        row(b.lb, "quick attack");
        row(b.rb, "heavy attack: breaks guards");
        row(
            b.lt,
            "guard: time the raise to intercept; holding costs pace; a blocked blow costs breath",
        );
        row(b.bottom, "dodge");
        row(b.left, "shove: pins the feet, does no harm");
    }
    let all = vec![
        group(
            "Move",
            vec![
                (
                    "Left stick",
                    "move: backwards is half speed; moving fast gives no breath back; a light push is slow enough to breathe",
                ),
                ("Right stick", "aim; lean further to cap the ring further"),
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
            "Command squads (relative)",
            vec![
                (b.top, "command seat / back to soldier"),
                ("D-pad left / right", "select previous / next squad"),
                (
                    "Left stick",
                    "move the placement ghost relative to the squad",
                ),
                (b.bottom, "place squad at ghost"),
                (b.right, "cycle order: hold, advance, fall back, charge"),
                (b.view, "fire at will / hold fire (squads with a bow only)"),
                (
                    "Banner",
                    "the lit order button is what the selected squad is following; … is still landing. Formation buttons are clicked with the mouse",
                ),
            ],
        ),
        group(
            "Sandbox",
            vec![("D-pad up / down", "zoom"), (b.menu, "fight again")],
        ),
    ];
    if commanding {
        all.into_iter()
            .filter(|g| g.title.starts_with("Command") || g.title == "Sandbox")
            .collect()
    } else {
        all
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
            order: Some(Order::Advance),
            fire_anyway: false,
            commanding: false,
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
            assert!(
                archer.contains("flat shot"),
                "archer cannot shoot:\n{archer}"
            );
            assert!(archer.contains("arcing shot"), "no arcing shot:\n{archer}");
            assert!(!archer.contains("quick attack"), "melee shown:\n{archer}");
            assert!(!archer.contains("heavy attack"), "melee shown:\n{archer}");
            let warrior = text(&groups(&shown(device, Some(TroopKind::Warrior))));
            assert!(warrior.contains("quick attack"), "no quick:\n{warrior}");
            assert!(warrior.contains("heavy attack"), "no heavy:\n{warrior}");
            assert!(!warrior.contains("arcing shot"), "bow shown:\n{warrior}");
            assert!(!warrior.contains("flat shot"), "shots shown:\n{warrior}");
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
    fn the_command_seat_is_written_down() {
        let mut s = shown(Device::Desk, None);
        s.commanding = true;
        let all = text(&groups(&s));
        for said in [
            "Command squads",
            "E select the next squad",
            "Left-drag anywhere",
            "draw the formation line",
            "Right-click",
            "goes to that place",
            "presets: mixed, shield-archer, archers hold",
            "possess the soldier clicked",
            "Orders stand while you are away",
            "debug helpers",
        ] {
            assert!(all.contains(said), "missing {said:?}:\n{all}");
        }
    }

    #[test]
    fn squads_are_not_spoken_of_as_one_weapon_each() {
        let mut s = shown(Device::Desk, None);
        s.commanding = true;
        let desk = text(&groups(&s));
        assert!(
            desk.contains("1 / 2 / 3 select a squad that is mostly shields / swords / bows"),
            "{desk}"
        );
        s.device = Device::Pad(PadKind::Xbox);
        let pad = text(&groups(&s));
        for all in [desk, pad] {
            assert!(!all.contains("archer squad"), "{all}");
            assert!(!all.contains("warriors are never offered"), "{all}");
        }
    }

    #[test]
    fn fire_state_is_only_written_for_archers() {
        // Picked warriors have no fire to hold: the orders heading
        // must not claim a fire state for them.
        let mut s = shown(Device::Desk, Some(TroopKind::Warrior));
        s.picked = TroopKind::Warrior;
        let all = text(&groups(&s));
        assert!(all.contains("warrior are advancing"), "no state:\n{all}");
        assert!(
            !all.contains("holding fire when a friend is at risk"),
            "fire state for warriors:\n{all}"
        );
    }

    #[test]
    fn the_command_seat_leads_with_clickable_buttons() {
        let mut s = shown(Device::Desk, None);
        s.commanding = true;
        let all = text(&groups(&s));
        for said in [
            "Click the order buttons",
            "lit button is the order it is following",
            "click Line / Wedge / Column",
            "only appears for squads it applies to",
        ] {
            assert!(all.contains(said), "missing {said:?}:\n{all}");
        }
    }

    #[test]
    fn lunge_is_not_a_control_row() {
        let warrior = text(&groups(&shown(Device::Desk, Some(TroopKind::Warrior))));
        assert!(
            !warrior.to_lowercase().contains("lunge"),
            "lunge row:\n{warrior}"
        );
        let archer = text(&groups(&shown(Device::Desk, Some(TroopKind::Archer))));
        assert!(
            !archer.to_lowercase().contains("lunge"),
            "lunge row:\n{archer}"
        );
    }

    #[test]
    fn pad_names_follow_the_controller() {
        let ps = text(&groups(&shown(
            Device::Pad(PadKind::PlayStation),
            Some(TroopKind::Archer),
        )));
        assert!(ps.contains("L2"), "no L2 guard:\n{ps}");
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
