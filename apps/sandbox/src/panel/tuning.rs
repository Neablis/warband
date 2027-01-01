//! Fine tuning: every number, as sliders. Debug only (`--debug`):
//! gameplay tuning is the selector's seed, speed and companies;
//! this is the workshop underneath, on its own tab so the battle
//! panel a player reads stays short.

use bevy_egui::egui;
use sim::tuning::{Field, Tuning};

use super::PanelView;
use crate::stage::Action;

pub(crate) fn show(ui: &mut egui::Ui, view: &PanelView<'_>, actions: &mut Vec<Action>) {
    let session = view.session;
    // The left window is narrower than the selector tuning used
    // to live in; sliders shrink to it instead of spilling.
    ui.spacing_mut().slider_width = (ui.available_width() - 110.0).max(70.0);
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
