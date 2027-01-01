//! What is written over the fight itself: who won, why it waits,
//! which seat and squad are yours, and your own squad's order.
//! Split from `panel.rs` for the code-size cap; same read-only view.

use bevy_egui::egui;
use sim::company::{Anchor, CompanySnapshot, Formation, SquadId, SquadOrder};
use sim::fighter::Side;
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

/// One army's end-of-battle tally, read off the final world:
/// who stands, who fell, who ran, and how much health the
/// standing have left. Kills are the other side's fallen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ArmyStats {
    total: usize,
    standing: usize,
    fallen: usize,
    fled: usize,
    health_left: f32,
}

impl ArmyStats {
    fn of(world: &sim::world::World, side: Side) -> ArmyStats {
        let mut stats = ArmyStats::default();
        let mut health = 0.0;
        let mut most = 0.0;
        for f in world.fighters.iter().filter(|f| f.side == side) {
            stats.total += 1;
            if f.escaped {
                stats.fled += 1;
            } else if f.stance == sim::fighter::Stance::Down {
                stats.fallen += 1;
            } else {
                stats.standing += 1;
                if f.routed {
                    stats.fled += 1;
                }
                health += f.health.max(0.0);
                most += f.stats.max_health;
            }
        }
        stats.health_left = if most > 0.0 { health / most } else { 0.0 };
        stats
    }

    fn line(self, name: &str) -> String {
        format!(
            "{name}: {}/{} standing · {} fallen · {} fled · health {:.0}%",
            self.standing,
            self.total,
            self.fallen,
            self.fled,
            self.health_left * 100.0
        )
    }
}

/// Who won, over the middle of the fight, with how each army did.
pub(crate) fn outcome(context: &egui::Context, view: &PanelView<'_>) {
    let sim = view.sim;
    let winner = sim.world.winner().filter(|_| view.fallen.is_none());
    let ours = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
        .map_or(Side::Blue, |f| f.side);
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
                        let mine = ArmyStats::of(&sim.world, ours);
                        let enemy = ArmyStats::of(&sim.world, theirs);
                        ui.label(egui::RichText::new(mine.line("Your army")).color(white));
                        ui.label(egui::RichText::new(enemy.line("Enemy")).color(white));
                        ui.label(
                            egui::RichText::new(format!(
                                "Kills {} · losses {} · battle {:.0}s",
                                enemy.fallen,
                                mine.fallen,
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
fn orders_shown(
    view: &PanelView<'_>,
    snapshot: &CompanySnapshot,
    id: SquadId,
) -> Option<OrdersShown> {
    let squad = snapshot.squads.iter().find(|s| s.id == id)?;
    let world = &view.sim.world;
    Some(OrdersShown {
        executing: world.executed_order(id)?,
        ordered: squad.order,
        hold_fire: world.hold_fire(id),
        shield_wall: world.shield_wall(id),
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
    let snapshot = view.sim.world.company_snapshot();
    let Some(id) = view.selected else { return };
    let Some(shown) = orders_shown(view, &snapshot, id) else {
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

/// Whether the bottom orders strip has anything to say: only while
/// possessed, when it names the whole-type pick and the quiver. In
/// the command seat both lines are absent, and drawing the popup
/// frame anyway left an empty black bar across the bottom of the
/// fight with nothing in it to read.
fn orders_strip_shown(possessed: bool) -> bool {
    possessed
}

/// The picked order type and the quiver, at the bottom. Possessed
/// only; the command seat's orders live in the top banner.
pub(crate) fn orders(context: &egui::Context, view: &PanelView<'_>) {
    if battle_over(view) || !orders_strip_shown(view.sim.driver.possessed.is_some()) {
        return;
    }
    let sim = view.sim;
    // The legacy whole-type pick (1/2/3 while possessed) is named as
    // what it is; the selected/own squad is named once, in the top
    // banner, and repeating it here was the clutter.
    {
        let latch = view.latch;
        let picked = match latch.picked() {
            sim::troops::TroopKind::Shield => "shield",
            sim::troops::TroopKind::Warrior => "warrior",
            sim::troops::TroopKind::Archer => "archer",
        };
        egui::Area::new(egui::Id::new("orders-picked"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    popup_width(ui);
                    ui.weak(format!("Whole-type orders (1/2/3, X/C toggles): {picked}s"));
                    // Quiver count for the archer in hand: a number, not
                    // just a bar, with low and empty called out in colour.
                    if let Some(me) = sim
                        .driver
                        .possessed
                        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
                        .filter(|f| sim::troops::troop(f.troop).has_bow)
                    {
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
                        ui.label(
                            egui::RichText::new(format!(
                                "Arrows: {} / {max}{note}",
                                me.arrows_left
                            ))
                            .size(18.0)
                            .strong()
                            .color(colour),
                        );
                    }
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::company::{Anchor, Formation, SquadOrder};

    #[test]
    fn the_bottom_strip_is_not_an_empty_black_bar_in_the_command_seat() {
        // Commanding: no whole-type pick, no quiver, no strip at all.
        assert!(!orders_strip_shown(false));
        // Possessed: the strip names the pick (and the quiver).
        assert!(orders_strip_shown(true));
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
            hold_fire: false,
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
        // Fire at will is in force; hold fire is ordered, still landing.
        assert_eq!(find("Fire at will").state, ButtonState::Active);
        assert_eq!(find("Hold fire").state, ButtonState::Landing);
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
    fn army_stats_tally_standing_fallen_and_fled() {
        use bevy::prelude::Vec2;
        use sim::fighter::Stance;
        use sim::scenario::{Objective, Scenario, Spawn};
        use sim::troops::TroopKind;
        let spawn = |x: f32| Spawn {
            side: Side::Blue,
            level: 1,
            ai_skill: 0.5,
            pos: Vec2::new(x, 0.0),
            stands: false,
            troop: TroopKind::Warrior,
            order: None,
            fire_anyway: false,
            arrows: None,
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
        };
        let scenario = Scenario {
            name: "stats".into(),
            spawns: vec![spawn(0.0), spawn(1.0), spawn(2.0)],
            player: None,
            stalemate_draw: true,
            line_fight: true,
            objective: Objective::None,
        };
        let mut world = sim::world::World::new(&scenario, sim::tuning::Tuning::default(), 7);
        world.fighters[1].stance = Stance::Down;
        world.fighters[2].stance = Stance::Down;
        world.fighters[2].escaped = true;
        let stats = ArmyStats::of(&world, Side::Blue);
        assert_eq!(
            (stats.total, stats.standing, stats.fallen, stats.fled),
            (3, 1, 1, 1)
        );
        assert!(stats.line("Your army").contains("1/3 standing"));
    }

    #[test]
    fn outcome_says_victory_or_defeat() {
        assert_eq!(outcome_headline(Side::Blue, Side::Blue), "Victory");
        assert_eq!(outcome_headline(Side::Red, Side::Blue), "Defeat");
        assert_eq!(outcome_headline(Side::Red, Side::Red), "Victory");
    }
}
