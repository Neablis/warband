//! What is written over the fight itself: who won, why it waits,
//! which seat and squad are yours, and your own squad's order.
//! Split from `panel.rs` for the code-size cap; same read-only view.

use bevy_egui::egui;
use sim::fighter::Side;
use view::overlay::squad_label;

use super::PanelView;
use crate::PAD_LOST;

/// Popups over the fight keep a readable width: without a floor egui
/// can shrink an anchored Area to one character per line (the giant
/// vertical "Selected: ..." column of 2026-12-31).
fn popup_width(ui: &mut egui::Ui) {
    ui.set_min_width(320.0);
    ui.set_max_width(680.0);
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

/// Who won, over the middle of the fight.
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

/// Why the fight is waiting, when it is.
pub(crate) fn notice(context: &egui::Context, view: &PanelView<'_>) {
    let waiting = view.waiting;
    let notice = if waiting.waiting() && view.session.message.as_deref() == Some(PAD_LOST) {
        Some(PAD_LOST)
    } else if waiting.waiting() {
        Some(
            "Press a key, a click or a controller button to start. That press only starts the fight.",
        )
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
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -60.0])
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

/// Which seat you are in and which squad is selected, at the top:
/// the one thing Q and E change, always said in plain words. While
/// possessed it names your own squad only (your personal order);
/// in the command seat, the selected squad and the order keys.
pub(crate) fn banner(context: &egui::Context, view: &PanelView<'_>) {
    if battle_over(view) {
        return;
    }
    let sim = view.sim;
    let snapshot = sim.world.company_snapshot();
    if snapshot.squads.is_empty() {
        return;
    }
    let practice = view.session.scenario.name == "company-practice";
    let (headline, hint) = match sim.driver.possessed {
        Some(who) => {
            let me = sim.world.fighters.iter().find(|f| f.id == who);
            let kind = me.map_or("soldier", |f| sim::troops::troop(f.troop).name);
            let own = sim
                .world
                .squad_of(who)
                .and_then(|id| squad_label(&snapshot, &sim.world.fighters, id));
            let headline = match own {
                Some(label) => format!("You are a {kind} · your squad: {label}"),
                None => format!("You are a {kind}"),
            };
            let hint = if kind == "warrior" {
                "Q: command seat · E: pick squad · warriors lunge on their own when their squad charges (B in command seat) — no lunge key"
            } else {
                "Q: command seat · E: pick the squad you will command"
            };
            (headline, hint.to_owned())
        }
        None => {
            let selected = view
                .selected
                .and_then(|id| squad_label(&snapshot, &sim.world.fighters, id));
            let headline = match selected {
                Some(label) => format!("COMMAND · {label}"),
                None => "COMMAND SEAT · no squad selected — press E or click one".to_owned(),
            };
            (headline, "Orders: Z hold rank · X advance · C fall back · B charge · G fire toggle · H shield wall  |  E squad · click/drag place · Enter possess · Q soldier".to_owned())
        }
    };
    egui::Area::new(egui::Id::new("seat-banner"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 8.0])
        .interactable(false)
        .show(context, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                popup_width(ui);
                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new(headline).size(16.0).strong().color(egui::Color32::WHITE));
                    if sim.driver.possessed.is_none() { if let Some(id)=view.selected { let hf=sim.world.hold_fire(id); ui.label(egui::RichText::new(if hf {"Fire: HOLD FIRE  (G: fire at will)"} else {"Fire: FIRE AT WILL  (G: hold fire)"}).size(13.0).strong().color(egui::Color32::from_rgb(255,224,150))); } }
                    ui.label(egui::RichText::new(hint).size(12.0).color(egui::Color32::from_rgb(210, 220, 235)));
                    if practice {
                        ui.label(egui::RichText::new("Practice: 1) Q to command  2) E to change squad  3) drag a squad to place it  4) X advance / B charge toward the red dummies  5) Q back into a soldier, Enter to possess the selected squad").size(12.0).color(egui::Color32::from_rgb(255, 224, 150)));
                    }
                });
            });
        });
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
                    ui.weak(format!("Whole-type orders (1/2/3, Z/X/C): {picked}s"));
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

    #[test]
    fn the_bottom_strip_is_not_an_empty_black_bar_in_the_command_seat() {
        // Commanding: no whole-type pick, no quiver, no strip at all.
        assert!(!orders_strip_shown(false));
        // Possessed: the strip names the pick (and the quiver).
        assert!(orders_strip_shown(true));
    }

    #[test]
    fn outcome_says_victory_or_defeat() {
        assert_eq!(outcome_headline(Side::Blue, Side::Blue), "Victory");
        assert_eq!(outcome_headline(Side::Red, Side::Blue), "Defeat");
        assert_eq!(outcome_headline(Side::Red, Side::Red), "Victory");
    }
}
