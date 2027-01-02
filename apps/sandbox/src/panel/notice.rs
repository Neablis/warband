//! What is written over the fight itself: who won, why it waits,
//! which seat and squad are yours, and your own squad's order.
//! Split from `panel.rs` for the code-size cap; same read-only view.

use bevy_egui::egui;
use sim::casualties::{Decision, Tally};
use sim::company::{Anchor, CompanySnapshot, Formation, SquadId, SquadOrder};
use sim::fighter::Side;
use sim::world::World;
use view::input::queue_panel_order;

use super::PanelView;
use crate::PAD_LOST;
use crate::stage::Action;

/// Popups over the fight keep a readable width: without a floor egui
/// can shrink an anchored Area to one character per line (the giant
/// vertical "Selected: ..." column of 2026-12-31).
fn popup_width(ui: &mut egui::Ui) {
    let rect = ui.ctx().content_rect();
    let layout = super::layout::panel_layout(rect.width(), rect.height());
    ui.set_min_width(layout.popup_min_width);
    ui.set_max_width(layout.popup_max_width);
}

/// The battle is over: banner, orders and overlays stop, only the
/// outcome speaks.
fn battle_over(view: &PanelView<'_>) -> bool {
    view.fallen.is_some() || view.sim.world.winner().is_some()
}

/// Victory or defeat in plain words, from the person's side (the
/// possessed fighter's, or Blue in the command seat).
fn outcome_headline(winner: Side, ours: Side) -> &'static str {
    if winner == ours { "Victory" } else { "Defeat" }
}

/// Why, in one line, from the person's side.
fn outcome_reason(decision: Decision, won: bool) -> &'static str {
    match (decision, won) {
        (Decision::HeldGround, true) => "Your army held the ring",
        (Decision::HeldGround, false) => "The enemy held the ring",
        (Decision::Broke, true) => "The enemy broke and ran",
        (Decision::Broke, false) => "Your army broke and ran",
        (Decision::LastStanding, true) => "The enemy has no one left on the field",
        (Decision::LastStanding, false) => "You have no one left on the field",
    }
}

/// What became of one army: killed, wounded, and run.
fn army_line(name: &str, t: Tally) -> String {
    let away = if t.escaped > 0 {
        format!(" ({} got away)", t.escaped)
    } else {
        String::new()
    };
    format!(
        "{name}: {} of {} standing · {} killed · {} wounded · {} ran{away}",
        t.fighting, t.total, t.killed, t.wounded, t.ran,
    )
}

/// Whose nerve went while it was still a fight. `None` when nobody's did.
fn nerve_line(mine: Tally, enemy: Tally) -> Option<String> {
    (mine.broke + enemy.broke > 0).then(|| {
        format!(
            "Broke in the fight: yours {} ({} rallied) · enemy {} ({} rallied)",
            mine.broke, mine.rallied, enemy.broke, enemy.rallied
        )
    })
}

/// Who won, over the middle of the fight, with how each army did.
pub(crate) fn outcome(context: &egui::Context, view: &PanelView<'_>) {
    let sim = view.sim;
    let winner = sim.world.winner().filter(|_| view.fallen.is_none());
    let ours = view.session.side(&sim.world, &sim.driver);
    let won = winner.map(|side| outcome_headline(side, ours));
    let headline = view.fallen.or(won);
    if let Some(headline) = headline {
        egui::Area::new(egui::Id::new("outcome"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 60.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    popup_width(ui);
                    ui.vertical_centered(|ui| {
                        let white = egui::Color32::WHITE;
                        ui.label(egui::RichText::new(headline).size(24.0).color(white));
                        let theirs = match ours {
                            Side::Blue => Side::Red,
                            Side::Red => Side::Blue,
                        };
                        if let (Some(side), Some(decision)) = (winner, sim.world.decided_by()) {
                            let why = outcome_reason(decision, side == ours);
                            ui.label(egui::RichText::new(why).size(16.0).color(white));
                        }
                        let records = sim.world.soldier_records();
                        let mine = Tally::of(&records, ours);
                        let enemy = Tally::of(&records, theirs);
                        ui.label(egui::RichText::new(army_line("Your army", mine)).color(white));
                        ui.label(egui::RichText::new(army_line("Enemy", enemy)).color(white));
                        if let Some(line) = nerve_line(mine, enemy) {
                            ui.label(egui::RichText::new(line).color(white));
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "Kills {} · losses {} · battle {:.0}s",
                                enemy.killed,
                                mine.killed,
                                sim.world.tick as f32 / 60.0
                            ))
                            .color(white),
                        );
                        if !view.session.decision_log.is_empty() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "AI commander orders: {}",
                                    view.session.decision_log.len()
                                ))
                                .color(white),
                            );
                        }
                        if !sim.world.friendly_hits.is_empty() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Friendly hits: {}",
                                    sim.world.friendly_hits.len()
                                ))
                                .color(white),
                            );
                        }
                        let again = if view.latch.on_pad() {
                            "Menu: fight again"
                        } else {
                            "R: fight again"
                        };
                        ui.label(egui::RichText::new(again).color(white));
                    });
                });
            });
    }
}

/// While Run many simulates: battle paused and locked, progress
/// and Cancel in plain sight. True when it drew (and start is off).
pub(crate) fn run_many_lock(
    context: &egui::Context,
    view: &PanelView<'_>,
    actions: &mut Vec<Action>,
) -> bool {
    if !view.many.running() {
        return false;
    }
    let (done, count) = view.many.progress().unwrap_or((0, 0));
    egui::Area::new(egui::Id::new("run-many-lock"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -110.0])
        .show(context, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.strong(format!(
                        "Simulating run many: {done} of {count} — battle paused"
                    ));
                    ui.weak("Starting and scenario picks are off until it finishes.");
                    if ui
                        .add_sized([240.0, 36.0], egui::Button::new("Cancel run and play"))
                        .clicked()
                    {
                        actions.push(Action::CancelRun);
                    }
                });
            });
        });
    true
}

/// Why the fight is waiting, when it is.
pub(crate) fn notice(context: &egui::Context, view: &PanelView<'_>) {
    let waiting = view.waiting;
    // No generic waiting notice: the Start battle button at the
    // top says it, and this popup used to sit behind the cards.
    let notice = if battle_over(view) {
        None
    } else if waiting.waiting() && view.session.message.as_deref() == Some(PAD_LOST) {
        Some(PAD_LOST)
    } else if waiting.waiting() {
        None
    } else if waiting.paused() {
        Some("Paused while the window is not in front")
    } else if view.session.paused && view.latch.on_pad() {
        Some("Paused")
    } else if view.session.paused {
        Some("Paused. N: one step. P: go on. C: character")
    } else {
        None
    };
    if let Some(notice) = notice {
        egui::Area::new(egui::Id::new("notice"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 58.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    popup_width(ui);
                    let white = egui::Color32::WHITE;
                    ui.label(egui::RichText::new(notice).size(20.0).color(white));
                });
            });
    }
}

/// One squad's order state as the banner shows it: the order in
/// force, the last one issued (still landing when they differ), the
/// standing toggles, and which toggles this squad can use at all.
/// Plain data, so the buttons can be tested without a window.
#[derive(Clone, Copy, Debug)]
struct OrdersShown {
    executing: SquadOrder,
    ordered: SquadOrder,
    hold_fire: bool,
    shield_wall: bool,
    can_fire: bool,
    can_wall: bool,
    anchor: Anchor,
}

/// Whether a button is the state in force, ordered and still
/// landing, or simply available.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ButtonState {
    Active,
    Landing,
    Idle,
}

/// One clickable order: its words, its key hint (empty when the
/// button is the way, or a cycle key covers the row), the order a
/// click queues, and its state.
#[derive(Clone, Copy, Debug, PartialEq)]
struct OrderButton {
    label: &'static str,
    key: &'static str,
    order: SquadOrder,
    state: ButtonState,
}

/// A captioned row of order buttons.
struct ButtonRow {
    caption: &'static str,
    buttons: Vec<OrderButton>,
}

fn state(active: bool, landing: bool) -> ButtonState {
    if active {
        ButtonState::Active
    } else if landing {
        ButtonState::Landing
    } else {
        ButtonState::Idle
    }
}

/// The order buttons for a squad, filtered to what it can use: a
/// warrior squad is offered no hold fire and no shield wall, a
/// mixed squad keeps every order any standing member can use (the
/// sim's own `order_applies` decides, read into `can_fire` and
/// `can_wall` by the caller).
fn order_buttons(shown: &OrdersShown) -> Vec<ButtonRow> {
    let movement = [
        ("Hold", "", SquadOrder::HoldRank),
        ("Advance", "X", SquadOrder::Advance),
        ("Fall back", "C", SquadOrder::FallBack),
        ("Charge", "B", SquadOrder::Charge),
    ]
    .into_iter()
    .map(|(label, key, order)| OrderButton {
        label,
        key,
        order,
        state: state(
            shown.executing == order,
            shown.ordered == order && shown.executing != order,
        ),
    })
    .collect();
    let formation = [Formation::Line, Formation::Wedge, Formation::Column]
        .into_iter()
        .map(|shape| OrderButton {
            label: match shape {
                Formation::Line => "Line",
                Formation::Wedge => "Wedge",
                Formation::Column => "Column",
            },
            key: "",
            order: SquadOrder::MoveTo(Anchor {
                shape,
                ..shown.anchor
            }),
            state: state(
                shown.anchor.shape == shape,
                matches!(shown.ordered, SquadOrder::MoveTo(a) if a.shape == shape)
                    && shown.anchor.shape != shape,
            ),
        })
        .collect();
    let mut rows = vec![
        ButtonRow {
            caption: "Order",
            buttons: movement,
        },
        ButtonRow {
            caption: "Formation (F cycles)",
            buttons: formation,
        },
    ];
    if shown.can_fire {
        rows.push(ButtonRow {
            caption: "Fire (archers)",
            buttons: vec![
                OrderButton {
                    label: "Fire at will",
                    key: "G",
                    order: SquadOrder::FireAtWill,
                    state: state(
                        !shown.hold_fire,
                        shown.ordered == SquadOrder::FireAtWill && shown.hold_fire,
                    ),
                },
                OrderButton {
                    label: "Hold fire",
                    key: "G",
                    order: SquadOrder::HoldFire,
                    state: state(
                        shown.hold_fire,
                        shown.ordered == SquadOrder::HoldFire && !shown.hold_fire,
                    ),
                },
            ],
        });
    }
    if shown.can_wall {
        rows.push(ButtonRow {
            caption: "Shields",
            buttons: vec![
                OrderButton {
                    label: "Shield wall",
                    key: "H",
                    order: SquadOrder::ShieldWall(true),
                    state: state(
                        shown.shield_wall,
                        shown.ordered == SquadOrder::ShieldWall(true) && !shown.shield_wall,
                    ),
                },
                OrderButton {
                    label: "Wall loose",
                    key: "H",
                    order: SquadOrder::ShieldWall(false),
                    state: state(
                        !shown.shield_wall,
                        shown.ordered == SquadOrder::ShieldWall(false) && shown.shield_wall,
                    ),
                },
            ],
        });
    }
    rows
}

/// Whether clicking this button queues anything. Clicking the
/// movement order in force toggles back to hold rank (the keys'
/// behaviour); clicking a toggle or formation already in force is
/// a no-op, not a re-issued order the squad must adopt again.
fn click_queues(button: &OrderButton) -> bool {
    button.state != ButtonState::Active
        || matches!(
            button.order,
            SquadOrder::Advance | SquadOrder::FallBack | SquadOrder::Charge
        )
}

/// Reads one squad's order state for the banner, or `None` when it
/// is gone from the snapshot.
fn orders_shown(world: &World, snapshot: &CompanySnapshot, id: SquadId) -> Option<OrdersShown> {
    let squad = snapshot.squads.iter().find(|s| s.id == id)?;
    Some(OrdersShown {
        executing: world.executed_order(id)?,
        ordered: squad.order,
        hold_fire: world.ordered_hold_fire(id),
        shield_wall: world.ordered_shield_wall(id),
        can_fire: world.order_applies(id, SquadOrder::HoldFire),
        can_wall: world.order_applies(id, SquadOrder::ShieldWall(true)),
        anchor: squad.anchor,
    })
}

/// The selected squad's order buttons, drawn inside the bottom
/// card strip (Mitchell, 2026-12-31): no top banner, no headline,
/// no following line, no hint row. The cards say who and how they
/// are; these buttons say what they can be told. Lit is in force,
/// `…` is ordered and still landing, only usable toggles offered.
/// Possessed: nothing — your squad's card names its order.
pub(crate) fn order_strip(ui: &mut egui::Ui, view: &PanelView<'_>) {
    if battle_over(view) || view.sim.driver.possessed.is_some() {
        return;
    }
    let snapshot = view.sim.world.squads_snapshot();
    let Some(id) = view.selected else { return };
    let Some(shown) = orders_shown(&view.sim.world, &snapshot, id) else {
        return;
    };
    for row in order_buttons(&shown) {
        ui.horizontal_wrapped(|ui| {
            ui.weak(row.caption);
            for button in row.buttons {
                let mut text = button.label.to_owned();
                if !button.key.is_empty() {
                    text.push_str(&format!(" ({})", button.key));
                }
                if button.state == ButtonState::Landing {
                    text.push_str(" …");
                }
                if ui
                    .add(egui::Button::selectable(
                        button.state == ButtonState::Active,
                        text,
                    ))
                    .clicked()
                    && click_queues(&button)
                {
                    queue_panel_order(id, button.order);
                }
            }
        });
    }
    if view.session.scenario.name == "company-practice" {
        ui.label(
            egui::RichText::new(
                "Practice: E change squad · drag to place · Advance or Charge · Q back into a soldier",
            )
            .size(12.0)
            .color(egui::Color32::from_rgb(255, 224, 150)),
        );
    }
}

/// Whether the quiver readout has anything to say: only for a
/// possessed archer. The whole-type orders box that used to sit
/// here anchored over the squad cards (Mitchell, 2026-12-31:
/// "still a box behind the card") and is gone; the cards and the
/// order buttons already say it.
fn quiver_shown(possessed_archer: bool) -> bool {
    possessed_archer
}

/// The quiver count for the archer in hand, above the card strip
/// so it never sits behind a card.
pub(crate) fn orders(context: &egui::Context, view: &PanelView<'_>) {
    let sim = view.sim;
    let me = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
        .filter(|f| sim::troops::troop(f.troop).has_bow);
    if battle_over(view) || !quiver_shown(me.is_some()) {
        return;
    }
    let Some(me) = me else { return };
    let max = sim::skills::profile(&me.skills, me.level).arrows;
    let colour = if me.arrows_left == 0 {
        egui::Color32::from_rgb(255, 80, 64)
    } else if me.arrows_left <= 4 {
        egui::Color32::from_rgb(255, 176, 64)
    } else {
        egui::Color32::from_rgb(255, 224, 150)
    };
    let note = if me.arrows_left == 0 {
        "  EMPTY: scavenge or fall back"
    } else if me.arrows_left <= 4 {
        "  low"
    } else {
        ""
    };
    egui::Area::new(egui::Id::new("quiver"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -132.0])
        .interactable(false)
        .show(context, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!("Arrows: {} / {max}{note}", me.arrows_left))
                        .size(18.0)
                        .strong()
                        .color(colour),
                );
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::company::{Anchor, Formation, SquadOrder};

    #[test]
    fn no_box_sits_behind_the_cards() {
        // Only a possessed archer gets the quiver readout; the
        // whole-type box behind the cards is gone.
        assert!(!quiver_shown(false));
        assert!(quiver_shown(true));
    }

    fn labels(rows: &[ButtonRow]) -> Vec<&'static str> {
        rows.iter()
            .flat_map(|row| row.buttons.iter().map(|b| b.label))
            .collect()
    }

    #[test]
    fn warrior_buttons_offer_no_fire_or_wall() {
        // A warrior squad: orders and formations only. No hold-fire
        // button it cannot use, no shield wall it has no shields for.
        let rows = order_buttons(&OrdersShown {
            executing: SquadOrder::Advance,
            ordered: SquadOrder::Advance,
            hold_fire: false,
            shield_wall: false,
            can_fire: false,
            can_wall: false,
            anchor: Anchor::default(),
        });
        assert_eq!(
            labels(&rows),
            [
                "Hold",
                "Advance",
                "Fall back",
                "Charge",
                "Line",
                "Wedge",
                "Column"
            ]
        );
        let advance = &rows[0].buttons[1];
        assert_eq!(advance.state, ButtonState::Active);
        assert_eq!(advance.key, "X");
        assert_eq!(rows[0].buttons[0].state, ButtonState::Idle);
    }

    #[test]
    fn archer_and_shield_buttons_show_their_toggle_state() {
        let rows = order_buttons(&OrdersShown {
            executing: SquadOrder::HoldRank,
            ordered: SquadOrder::HoldFire,
            hold_fire: true,
            shield_wall: true,
            can_fire: true,
            can_wall: true,
            anchor: Anchor {
                shape: Formation::Wedge,
                ..Anchor::default()
            },
        });
        let all = labels(&rows);
        for want in ["Fire at will", "Hold fire", "Shield wall", "Wall loose"] {
            assert!(all.contains(&want), "missing {want}: {all:?}");
        }
        let find = |label: &str| {
            rows.iter()
                .flat_map(|row| &row.buttons)
                .find(|b| b.label == label)
                .unwrap_or_else(|| panic!("no {label} button"))
        };
        // The ordered toggle is lit even before it lands, so the
        // opposite button stays clickable to flip back.
        assert_eq!(find("Fire at will").state, ButtonState::Idle);
        assert_eq!(find("Hold fire").state, ButtonState::Active);
        assert_eq!(find("Shield wall").state, ButtonState::Active);
        assert_eq!(find("Wall loose").state, ButtonState::Idle);
        assert_eq!(find("Wedge").state, ButtonState::Active);
        assert_eq!(find("Line").state, ButtonState::Idle);
        assert_eq!(find("Hold").state, ButtonState::Active);
    }

    #[test]
    fn clicking_what_is_in_force_only_toggles_movement() {
        let button = |order, state| OrderButton {
            label: "",
            key: "",
            order,
            state,
        };
        assert!(click_queues(&button(
            SquadOrder::Advance,
            ButtonState::Active
        )));
        assert!(!click_queues(&button(
            SquadOrder::HoldRank,
            ButtonState::Active
        )));
        assert!(!click_queues(&button(
            SquadOrder::HoldFire,
            ButtonState::Active
        )));
        assert!(click_queues(&button(
            SquadOrder::HoldFire,
            ButtonState::Idle
        )));
    }

    #[test]
    fn the_outcome_tells_the_dead_from_those_who_ran() {
        let beaten = Tally {
            total: 18,
            ran: 17,
            escaped: 12,
            killed: 1,
            wounded: 3,
            ..Tally::default()
        };
        assert_eq!(
            army_line("Your army", beaten),
            "Your army: 0 of 18 standing · 1 killed · 3 wounded · 17 ran (12 got away)"
        );
        assert_eq!(nerve_line(beaten, Tally::default()), None);
        let shaken = Tally {
            broke: 4,
            rallied: 1,
            ..beaten
        };
        let line = nerve_line(shaken, Tally::default());
        assert!(line.is_some_and(|l| l.contains("yours 4 (1 rallied)")));
    }

    #[test]
    fn losing_the_ring_is_said_to_be_why() {
        let lost = outcome_reason(Decision::HeldGround, false);
        assert_eq!(lost, "The enemy held the ring");
    }

    #[test]
    fn outcome_says_victory_or_defeat() {
        assert_eq!(outcome_headline(Side::Blue, Side::Blue), "Victory");
        assert_eq!(outcome_headline(Side::Red, Side::Blue), "Defeat");
        assert_eq!(outcome_headline(Side::Red, Side::Red), "Victory");
    }

    #[test]
    fn a_shield_and_a_bow_in_one_squad_are_offered_both_toggles() {
        let file = sim::scenario_file::ScenarioFile::from_ron(
            r#"(version: 1, groups: [
                (id: "s", side: Blue, count: 2, class: Shield, at: (-5.0, 0.0), squad: Some("Ash Company")),
                (id: "b", side: Blue, count: 2, class: Archer, at: (-7.0, 0.0), squad: Some("Ash Company")),
                (id: "r", side: Red, count: 1, at: (5.0, 0.0)),
            ])"#,
        )
        .expect("loads");
        let world = World::new(&file.expand(1), sim::tuning::Tuning::default(), 1);
        let snapshot = world.squads_snapshot();
        let shown = orders_shown(&world, &snapshot, snapshot.squads[0].id).expect("shown");
        let offered = labels(&order_buttons(&shown));
        for toggle in ["Fire at will", "Hold fire", "Shield wall", "Wall loose"] {
            assert!(offered.contains(&toggle), "no {toggle}: {offered:?}");
        }
    }
}
