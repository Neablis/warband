//! The panels: what is drawn over the fight, and what was asked for.
//! This module reads through `PanelView` and returns `Action`s; it holds no
//! `ResMut<SimState>`, no `&mut Stage`, and mutates no world. The editor's
//! draft is the one thing it edits, because the draft is panel state, not
//! the fight. `Stage::act` in `stage.rs` is where an ask becomes a change.

use bevy_egui::egui;
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::tuning::{Field, Tuning};
use view::SimState;
use view::feel::FeelSettings;
use view::input::InputLatch;

use crate::editor::{self, Asked, Draft};
use crate::many::{self, Many};
use crate::session::{Gate, SPEEDS, Session};
use crate::stage::Action;
use crate::{LEFT_WIDTH, PAD_LOST, TABS, Tab, controls};

/// Everything the panels may read, and nothing they may change.
pub(crate) struct PanelView<'a> {
    pub(crate) session: &'a Session,
    pub(crate) sim: &'a SimState,
    pub(crate) fallen: Option<&'a str>,
    pub(crate) latch: &'a InputLatch,
    pub(crate) waiting: &'a Gate,
    pub(crate) examine: bool,
    pub(crate) overlays: bool,
    pub(crate) feel: FeelSettings,
    pub(crate) draft_dirty: bool,
    pub(crate) unsaved: String,
    pub(crate) offered: &'a [ScenarioFile],
    pub(crate) watch_error: Option<&'a str>,
    pub(crate) many: &'a Many,
}

/// Draws both windows and the notices, returning what was asked for.
pub(crate) fn draw(
    context: &egui::Context,
    view: &PanelView<'_>,
    draft: &mut Draft,
    tab: &mut Tab,
    frames_told: &str,
) -> Vec<Action> {
    let mut actions = Vec::new();
    left_window(context, view, draft, tab, &mut actions);
    right_window(context, view, frames_told, &mut actions);
    outcome(context, view);
    notice(context, view);
    orders(context, view);
    examine_window(context, view);
    actions
}

/// The left window: controls, the editor, or running many.
fn left_window(
    context: &egui::Context,
    view: &PanelView<'_>,
    draft: &mut Draft,
    tab: &mut Tab,
    actions: &mut Vec<Action>,
) {
    egui::Window::new("left")
        .title_bar(false)
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        // Without this a window stops at egui's default height, and scrolls.
        .default_height(context.content_rect().height())
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(LEFT_WIDTH);
            tabs(ui, tab);
            ui.separator();
            match *tab {
                Tab::Controls => controls(ui, view),
                Tab::Editor => {
                    let most = ui.ctx().content_rect().height() - 70.0;
                    let area = egui::ScrollArea::vertical().max_height(most.max(100.0));
                    area.show(ui, |ui| {
                        let why = view.watch_error;
                        match editor::show(ui, draft, why) {
                            Some(Asked::Play) => actions.push(Action::PlayDraft),
                            Some(Asked::Save(name)) => actions.push(Action::SaveDraft(name)),
                            Some(Asked::Discard) => actions.push(Action::DiscardDraft),
                            None => {}
                        }
                    });
                }
                Tab::RunMany => {
                    let most = ui.ctx().content_rect().height() - 70.0;
                    let area = egui::ScrollArea::vertical().max_height(most.max(100.0));
                    area.show(ui, |ui| {
                        let file = draft.pruned();
                        match many::show(ui, view.many, &file, &view.session.tuning) {
                            Some(many::Asked::Run(count)) => actions.push(Action::Run(count)),
                            Some(many::Asked::Cancel) => actions.push(Action::CancelRun),
                            Some(many::Asked::Load { seed, watch }) => {
                                actions.push(Action::Load { seed, watch });
                            }
                            None => {}
                        }
                    });
                }
            }
        });
}

/// The right window: frame times, messages, and the tools.
fn right_window(
    context: &egui::Context,
    view: &PanelView<'_>,
    frames_told: &str,
    actions: &mut Vec<Action>,
) {
    egui::Window::new("Sandbox")
        .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
        .resizable(false)
        .show(context, |ui| {
            ui.label(frames_told);
            if let Some(message) = &view.session.message {
                ui.colored_label(egui::Color32::RED, message);
            }
            if let Some(why) = view.watch_error {
                ui.colored_label(egui::Color32::RED, why);
            }
            let most = ui.ctx().content_rect().height() - 60.0 - ui.min_rect().height();
            egui::ScrollArea::vertical()
                .max_height(most.max(100.0))
                .show(ui, |ui| tools(ui, view, actions));
        });
}

/// Who won, over the middle of the fight.
fn outcome(context: &egui::Context, view: &PanelView<'_>) {
    let sim = view.sim;
    let winner = sim.world.winner().filter(|_| view.fallen.is_none());
    let won = winner.map(|side| {
        let ours = sim
            .world
            .fighters
            .iter()
            .any(|f| Some(f.id) == sim.driver.possessed && f.side == side);
        match side {
            _ if ours => "You won",
            Side::Blue => "Blue won",
            Side::Red => "Red won",
        }
    });
    let headline = view.fallen.or(won);
    if let Some(headline) = headline {
        egui::Area::new(egui::Id::new("outcome"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 60.0])
            .interactable(false)
            .show(context, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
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
fn notice(context: &egui::Context, view: &PanelView<'_>) {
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
                    let white = egui::Color32::WHITE;
                    ui.label(egui::RichText::new(notice).size(20.0).color(white));
                });
            });
    }
}

/// The picked order type and the quiver, at the bottom.
fn orders(context: &egui::Context, view: &PanelView<'_>) {
    let sim = view.sim;
    // The picked type for orders, always on screen. Shot kind is chosen
    // per shot by the bumper or click, so there is no mode to show.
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
                    ui.label(
                        egui::RichText::new(format!("Orders: {picked}"))
                            .color(egui::Color32::WHITE),
                    );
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

/// The paused character examine panel: who you are holding, proxies with
/// bars, and the derived numbers grouped with what they mean in play.
/// Shown only while paused and toggled on; the words come from
/// `sim::stats::examine`, this only draws them.
fn examine_window(context: &egui::Context, view: &PanelView<'_>) {
    if !view.session.paused || !view.examine {
        return;
    }
    let sim = view.sim;
    let Some(me) = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id))
    else {
        return;
    };
    let panel = sim::stats::examine(me, &sim.world.tuning);
    egui::Window::new("Character")
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(440.0);
            ui.strong(&panel.title);
            ui.label(format!("Skills: {}", panel.skills));
            ui.label(&panel.current);
            ui.separator();
            for proxy in &panel.proxies {
                ui.horizontal(|ui| {
                    ui.label(format!("{} {:>2}", proxy.name, proxy.score));
                    ui.add(
                        egui::ProgressBar::new(proxy.fill)
                            .desired_width(120.0)
                            .show_percentage(),
                    );
                    ui.weak(proxy.moves);
                });
            }
            let most = ui.ctx().content_rect().height() - 320.0;
            egui::ScrollArea::vertical()
                .max_height(most.max(140.0))
                .show(ui, |ui| {
                    for (group, lines) in &panel.groups {
                        ui.separator();
                        ui.strong(*group);
                        for line in lines {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}: {}", line.label, line.value));
                            });
                            ui.weak(format!("    {}", line.plain));
                        }
                    }
                    ui.separator();
                    ui.strong("Gear");
                    if panel.modifiers.is_empty() {
                        ui.weak("no modifiers: the class sheet as written");
                    }
                    for modifier in &panel.modifiers {
                        ui.label(modifier);
                    }
                });
            ui.separator();
            // Hints for the device in hand.
            if view.latch.on_pad() {
                ui.weak("Paused. Keyboard: P go on · N one step · Tab next fighter · C hide");
            } else {
                ui.weak("P go on · N one step · Tab next fighter · C hide");
            }
        });
}

/// Whether the keys pressed now are being typed into a panel.
pub(crate) fn is_typing(context: &egui::Context) -> bool {
    context.text_edit_focused()
}

/// The row of tabs at the head of the left window.
fn tabs(ui: &mut egui::Ui, tab: &mut Tab) {
    ui.columns(TABS.len(), |columns| {
        for (column, (this, _, label)) in columns.iter_mut().zip(TABS) {
            let button = egui::Button::selectable(*tab == this, label);
            let size = egui::vec2(column.available_width(), 24.0);
            if column.add_sized(size, button).clicked() {
                *tab = this;
            }
        }
    });
}

/// The Controls tab: only the device last used, only the fighter in hand.
fn controls(ui: &mut egui::Ui, view: &PanelView<'_>) {
    let sim = view.sim;
    let me = sim
        .driver
        .possessed
        .and_then(|id| sim.world.fighters.iter().find(|f| f.id == id));
    let picked = view.latch.picked();
    let shown = controls::Shown {
        device: view.latch.device(),
        fighter: me.map(|f| f.troop),
        picked,
        // Orders are read for the side in hand; watching, the blue side's.
        order: sim.world.order(me.map_or(Side::Blue, |f| f.side), picked),
        fire_anyway: sim
            .world
            .fire_anyway(me.map_or(Side::Blue, |f| f.side), picked),
    };
    ui.strong(controls::heading(&shown));
    ui.label("Touch the other device and this page follows it.");
    for group in controls::groups(&shown) {
        ui.separator();
        ui.strong(&group.title);
        egui::Grid::new(&group.title)
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (input, does) in &group.rows {
                    ui.strong(input);
                    ui.label(does);
                    ui.end_row();
                }
            });
    }
}

/// Whether a click made now belongs to a panel. `egui_wants_pointer_input` will
/// not do: it is false over a panel while the fight holds another button.
pub(crate) fn pointer_is_the_panels(context: &egui::Context) -> bool {
    context.is_pointer_over_egui() || context.egui_is_using_pointer()
}

/// The tools panel. It only says what was asked for; `Stage::act` does it.
fn tools(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    let session = view.session;
    ui.strong("Scenario");
    if view.draft_dirty {
        ui.colored_label(
            egui::Color32::from_rgb(0xff, 0xc8, 0x5a),
            view.unsaved.clone(),
        );
    }
    for file in view.offered {
        let chosen = file.name == session.scenario.name;
        if ui.selectable_label(chosen, &file.name).clicked() {
            actions.push(Action::Scenario(file.clone()));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Seed");
        let mut seed = session.seed;
        if ui.add(egui::DragValue::new(&mut seed)).changed() {
            actions.push(Action::Seed(seed));
        }
        if ui.button("Restart").clicked() {
            actions.push(Action::Restart);
        }
        if ui.button("New seed").clicked() {
            actions.push(Action::NewSeed);
        }
    });
    ui.horizontal(|ui| {
        let pause = if session.paused { "Go on" } else { "Pause" };
        if ui.button(pause).clicked() {
            actions.push(Action::Pause);
        }
        if ui.button("Step").clicked() {
            actions.push(Action::Step);
        }
        for speed in SPEEDS {
            let chosen = (speed - session.speed).abs() < f32::EPSILON;
            if ui.selectable_label(chosen, format!("{speed}x")).clicked() {
                actions.push(Action::Speed(speed));
            }
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Next fighter").clicked() {
            actions.push(Action::NextFighter);
        }
        if ui.button("Watch").clicked() {
            actions.push(Action::Watch);
        }
        let mut shown = view.overlays;
        if ui.checkbox(&mut shown, "Overlays").changed() {
            actions.push(Action::Overlays);
        }
        let mut examine = view.examine;
        if ui
            .checkbox(&mut examine, "Character when paused (C)")
            .changed()
        {
            actions.push(Action::Examine);
        }
    });
    let mut wake = session.wake_as_ally;
    if ui
        .checkbox(&mut wake, "Wake as an ally when you fall")
        .changed()
    {
        actions.push(Action::WakeAsAlly(wake));
    }
    let mut feel = view.feel;
    ui.horizontal(|ui| {
        ui.checkbox(&mut feel.shake, "Shake");
        ui.checkbox(&mut feel.pause, "Hit pause");
        ui.add(egui::Slider::new(&mut feel.volume, 0.0..=1.0).text("volume"));
    });
    if feel != view.feel {
        actions.push(Action::Feel(feel));
    }
    ui.separator();
    ui.horizontal(|ui| {
        ui.strong("Tuning");
        if ui.button("Save").clicked() {
            actions.push(Action::Save);
        }
        if ui.button("Reload").clicked() {
            actions.push(Action::Reload);
        }
        if ui.button("Reset").clicked() {
            actions.push(Action::Reset);
        }
    });
    let mut tuning = session.tuning.clone();
    let mut changed = false;
    for (prefix, fields) in groups() {
        egui::CollapsingHeader::new(prefix)
            .default_open(prefix == "quick")
            .show(ui, |ui| {
                for field in fields {
                    let mut value = (field.get)(&tuning);
                    let slider = egui::Slider::new(&mut value, field.min..=field.max);
                    let name = field
                        .name
                        .strip_prefix(prefix)
                        .and_then(|rest| rest.strip_prefix('.'))
                        .unwrap_or(field.name);
                    if ui.add(slider.text(name)).changed() {
                        (field.set)(&mut tuning, value);
                        changed = true;
                    }
                }
                if prefix == "general" {
                    ui.label("max_health applies on restart");
                }
            });
    }
    if changed {
        actions.push(Action::Tune(Box::new(tuning)));
    }
}

/// Every tuning number, under the part of its name before the dot; class
/// numbers group per class (`classes.shield`), or one group would hold
/// three sliders called health.
fn groups() -> Vec<(&'static str, Vec<&'static Field>)> {
    let mut groups: Vec<(&str, Vec<&Field>)> = Vec::new();
    for field in Tuning::fields() {
        let prefix = if field.name.starts_with("classes.") {
            let mut parts = field.name.splitn(3, '.');
            match (parts.next(), parts.next()) {
                (Some(head), Some(class)) => &field.name[..head.len() + 1 + class.len()],
                _ => "classes",
            }
        } else {
            field
                .name
                .split_once('.')
                .map_or("general", |(head, _)| head)
        };
        match groups.iter_mut().find(|(name, _)| *name == prefix) {
            Some((_, fields)) => fields.push(field),
            None => groups.push((prefix, vec![field])),
        }
    }
    groups
}
