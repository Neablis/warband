//! The panels: what is drawn over the fight, and what was asked for.
//! This module reads through `PanelView` and returns `Action`s; it holds no
//! `ResMut<SimState>`, no `&mut Stage`, and mutates no world. The editor's
//! draft is the one thing it edits, because the draft is panel state, not
//! the fight. `Stage::act` in `stage.rs` is where an ask becomes a change.

use bevy_egui::egui;
use sim::company::SquadId;
use sim::fighter::Side;
use sim::scenario_file::ScenarioFile;
use sim::tuning::{Field, Tuning};
use view::SimState;
use view::feel::FeelSettings;
use view::input::InputLatch;
use view::overlay::Overlays;

use crate::editor::{self, Asked, Draft};
use crate::many::{self, Many};
use crate::session::{Gate, SPEEDS, Session};
use crate::soundtrack::Soundtrack;
use crate::stage::Action;
use crate::{LEFT_WIDTH, TABS, Tab, controls, soundtrack};

mod cards;
mod layout;
mod notice;
mod scenarios;

use layout::panel_layout;
pub(crate) use layout::scenario_panel_shown;
use notice::{notice, orders, outcome};
use scenarios::{grouped, scenario_label};

/// Everything the panels may read, and nothing they may change.
pub(crate) struct PanelView<'a> {
    pub(crate) session: &'a Session,
    pub(crate) sim: &'a SimState,
    pub(crate) fallen: Option<&'a str>,
    pub(crate) latch: &'a InputLatch,
    pub(crate) waiting: &'a Gate,
    pub(crate) examine: bool,
    pub(crate) overlays: Overlays,
    pub(crate) selected: Option<SquadId>,
    pub(crate) feel: FeelSettings,
    pub(crate) draft_dirty: bool,
    pub(crate) unsaved: String,
    pub(crate) offered: &'a [ScenarioFile],
    pub(crate) watch_error: Option<&'a str>,
    pub(crate) many: &'a Many,
    pub(crate) music: &'a Soundtrack<'a>,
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
    // Run many lock overlay; the cards banner owns Start now.
    notice::run_many_lock(context, view, &mut actions);
    orders(context, view);
    examine_window(context, view);
    // Last, so the bottom strip (paused/running banner over the
    // squad cards) is the topmost thing along the bottom edge and
    // its cards take the click.
    cards::draw(context, view, &mut actions);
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
    // Collapsed to a slim strip on request, and by default on a
    // narrow (laptop) window: the fight gets the screen, the panel
    // is one click away. Compact width and smaller type otherwise.
    let rect = context.content_rect();
    let layout = panel_layout(rect.width(), rect.height());
    let collapsed_id = egui::Id::new("left-collapsed");
    let mut collapsed = context.data_mut(|d| *d.get_persisted_mut_or(collapsed_id, layout.small));
    if collapsed {
        egui::Window::new("left-collapsed")
            .title_bar(false)
            .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
            .resizable(false)
            .show(context, |ui| {
                if ui.button("»").on_hover_text("Show controls").clicked() {
                    collapsed = false;
                }
            });
        context.data_mut(|d| d.insert_persisted(collapsed_id, collapsed));
        return;
    }
    egui::Window::new("left")
        .title_bar(false)
        .anchor(egui::Align2::LEFT_TOP, [8.0, 8.0])
        .max_height(layout.max_height)
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(layout.left_width.min(LEFT_WIDTH));
            for style in ui.style_mut().text_styles.values_mut() {
                style.size = (style.size * 0.85).max(10.0);
            }
            ui.horizontal(|ui| {
                if ui.button("«").on_hover_text("Hide panel").clicked() {
                    collapsed = true;
                }
                ui.weak("Q command · E squad");
            });
            tabs(ui, tab);
            ui.separator();
            match *tab {
                Tab::Controls => {
                    let most = layout.scroll_height;
                    egui::ScrollArea::vertical()
                        .max_height(most.max(100.0))
                        .show(ui, |ui| controls(ui, view));
                }
                Tab::Editor => {
                    let most = layout.scroll_height;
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
                    let most = layout.scroll_height;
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
    context.data_mut(|d| d.insert_persisted(collapsed_id, collapsed));
}

/// The right window: frame times, messages, and the tools. While the
/// battle runs it collapses to a slim strip (one click brings it
/// back); paused or waiting at home it is shown in full.
fn right_window(
    context: &egui::Context,
    view: &PanelView<'_>,
    frames_told: &str,
    actions: &mut Vec<Action>,
) {
    let rect = context.content_rect();
    let layout = panel_layout(rect.width(), rect.height());
    let expanded_id = egui::Id::new("right-expanded-while-running");
    let mut expanded = context.data_mut(|d| *d.get_persisted_mut_or(expanded_id, false));
    // On a laptop the scenario panel starts as the slim strip even
    // at home; one click opens it, capped and scrolling.
    let open_id = egui::Id::new("right-open");
    let mut open = context.data_mut(|d| *d.get_persisted_mut_or(open_id, !layout.small));
    let shown = scenario_panel_shown(
        view.waiting.waiting(),
        view.session.paused,
        view.sim.world.winner().is_some(),
        expanded,
    );
    if !shown || !open {
        egui::Window::new("right-collapsed")
            .title_bar(false)
            .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
            .resizable(false)
            .show(context, |ui| {
                if ui
                    .button("« Scenarios")
                    .on_hover_text("Show scenarios and tools (hidden while the battle runs)")
                    .clicked()
                {
                    expanded = true;
                    open = true;
                }
                ui.weak(frames_told);
            });
        context.data_mut(|d| d.insert_persisted(expanded_id, expanded));
        context.data_mut(|d| d.insert_persisted(open_id, open));
        return;
    }
    if view.waiting.waiting() || view.session.paused || view.sim.world.winner().is_some() {
        // Home/paused again: forget the mid-fight override.
        expanded = false;
        context.data_mut(|d| d.insert_persisted(expanded_id, expanded));
    }
    egui::Window::new("Sandbox")
        .anchor(egui::Align2::RIGHT_TOP, [-8.0, 8.0])
        .max_height(layout.max_height)
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(layout.right_width);
            if layout.small {
                for style in ui.style_mut().text_styles.values_mut() {
                    style.size = (style.size * 0.85).max(10.0);
                }
            }
            ui.horizontal(|ui| {
                if ui.button("»").on_hover_text("Hide scenarios").clicked() {
                    open = false;
                }
                ui.label(frames_told);
            });
            if let Some(message) = &view.session.message {
                ui.colored_label(egui::Color32::RED, message);
            }
            if let Some(why) = view.watch_error {
                ui.colored_label(egui::Color32::RED, why);
            }
            let most = layout.scroll_height;
            egui::ScrollArea::vertical()
                .max_height(most.max(100.0))
                .show(ui, |ui| tools(ui, view, actions));
        });
    context.data_mut(|d| d.insert_persisted(open_id, open));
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
    let rect = context.content_rect();
    let layout = panel_layout(rect.width(), rect.height());
    egui::Window::new("Character")
        .anchor(egui::Align2::RIGHT_CENTER, [-8.0, 0.0])
        .max_height(layout.max_height)
        .resizable(false)
        .show(context, |ui| {
            ui.set_width(layout.examine_width);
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
            let most = layout.scroll_height - 160.0;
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
        commanding: sim.driver.possessed.is_none(),
    };
    ui.strong(controls::heading(&shown));
    if !panel_layout(
        ui.ctx().content_rect().width(),
        ui.ctx().content_rect().height(),
    )
    .small
    {
        ui.label("Touch the other device and this page follows it.");
    }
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

/// The grouped scenario list: practice and command open, the rest
/// collapsed. Nothing is deleted; measures live under Measures.
fn scenario_picker(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    // Grouped and mostly collapsed: practice and command open, the
    // rest one click away. Nothing is deleted; measure/baseline
    // scenarios live under Measures so the list a player reads is
    // short. Unknown (saved) scenarios land in Yours, open.
    for (group, files, open) in grouped(view.offered) {
        egui::CollapsingHeader::new(format!("{group} ({})", files.len()))
            .default_open(open)
            .show(ui, |ui| {
                for file in files {
                    let chosen = file.name == view.session.scenario.name;
                    let label = egui::Button::new(scenario_label(&file.name))
                        .selected(chosen)
                        .frame(false);
                    if ui.add_enabled(!view.many.running(), label).clicked() {
                        actions.push(Action::Scenario(file.clone()));
                    }
                }
            });
    }
}

/// The declutter toggles: debug helpers, all bars, ground arrows.
fn declutter_toggles(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    let mut debug = view.overlays.debug;
    if ui
        .checkbox(&mut debug, "Debug helpers (O)")
        .on_hover_text("Every arc, label, aura and bar, for everyone")
        .changed()
    {
        actions.push(Action::Overlays);
    }
    let mut bars = view.overlays.all_bars;
    if ui.checkbox(&mut bars, "All health bars").changed() {
        actions.push(Action::AllBars);
    }
    let mut arrows = view.overlays.ground_arrows;
    if ui
        .checkbox(&mut arrows, "Squad arrows + summary pips")
        .on_hover_text("Faint squad arrows and each squad's aggregated pips; the selected squad's pips always show")
        .changed()
    {
        actions.push(Action::GroundArrows);
    }
    ui.weak("Squad pips, top to bottom: HP (red) · morale (purple, red = routed) · obeying (gold; dim = order still landing). A hold-ground ring's arcs are each side's banked time, blue inside, red outside.");
}

/// The tools panel. It only says what was asked for; `Stage::act` does it.
fn tools(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    let session = view.session;
    ui.strong("Scenario");
    if view.many.running() {
        ui.colored_label(
            egui::Color32::from_rgb(0xff, 0xc8, 0x5a),
            "Run many is simulating: battle paused, picks off. Cancel it to play.",
        );
    }
    if view.draft_dirty {
        ui.colored_label(
            egui::Color32::from_rgb(0xff, 0xc8, 0x5a),
            view.unsaved.clone(),
        );
    }
    scenario_picker(ui, view, actions);
    ui.horizontal_wrapped(|ui| {
        ui.label("Seed");
        let mut seed = session.seed;
        if ui
            .add_enabled(!view.many.running(), egui::DragValue::new(&mut seed))
            .changed()
        {
            actions.push(Action::Seed(seed));
        }
        if ui
            .add_enabled(!view.many.running(), egui::Button::new("Restart"))
            .clicked()
        {
            actions.push(Action::Restart);
        }
        if ui
            .add_enabled(!view.many.running(), egui::Button::new("New seed"))
            .clicked()
        {
            actions.push(Action::NewSeed);
        }
    });
    ui.horizontal(|ui| {
        let pause = if session.paused { "Go on" } else { "Pause" };
        if ui
            .add_enabled(
                !view.many.running() || !session.paused,
                egui::Button::new(pause),
            )
            .clicked()
        {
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
    ui.horizontal_wrapped(|ui| {
        if ui.button("Next fighter").clicked() {
            actions.push(Action::NextFighter);
        }
        if ui.button("Watch").clicked() {
            actions.push(Action::Watch);
        }
    });
    // Toggles stack, never one wide row: that row once stretched
    // this window across half a laptop screen.
    declutter_toggles(ui, view, actions);
    let mut examine = view.examine;
    if ui
        .checkbox(&mut examine, "Character when paused (C while paused)")
        .changed()
    {
        actions.push(Action::Examine);
    }
    let mut wake = session.wake_as_ally;
    if ui
        .checkbox(&mut wake, "Wake as an ally when you fall")
        .changed()
    {
        actions.push(Action::WakeAsAlly(wake));
    }
    let mut feel = view.feel;
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut feel.shake, "Shake");
        ui.checkbox(&mut feel.pause, "Hit pause");
        ui.add(egui::Slider::new(&mut feel.volume, 0.0..=1.0).text("volume"));
    });
    soundtrack::controls(ui, view, &mut feel.music, actions);
    if feel != view.feel {
        actions.push(Action::Feel(feel));
    }
    ui.separator();
    tuning_tools(ui, view, actions);
}

fn tuning_tools(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    let session = view.session;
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

#[cfg(test)]
mod tests {
    use super::scenario_panel_shown;

    #[test]
    fn scenario_panel_hides_only_while_the_battle_runs() {
        // Running: hidden unless the person expanded it.
        assert!(!scenario_panel_shown(false, false, false, false));
        assert!(scenario_panel_shown(false, false, false, true));
        // Home (waiting), paused planning, and fight over: shown.
        assert!(scenario_panel_shown(true, false, false, false));
        assert!(scenario_panel_shown(false, true, false, false));
        assert!(scenario_panel_shown(false, false, true, false));
    }
}
