//! The paused character examine panel, split out of `panel.rs`
//! when the ground readout pushed it over the size cap.

use bevy::prelude::Vec2;
use bevy_egui::egui;
use sim::terrain::Terrain;
use sim::tuning::TerrainTuning;

use super::PanelView;
use super::layout::panel_layout;

/// The ground under a soldier, as the examine panel names it:
/// kind, effective pace and cover (overlay included, so churned
/// ground and a placed deck read as they walk), and height
/// level. Flat ground says so rather than inventing a tile.
fn ground_line(terrain: Option<&Terrain>, rows: &TerrainTuning, pos: Vec2) -> String {
    let Some(terrain) = terrain else {
        return "Ground: flat (no terrain)".to_string();
    };
    format!(
        "Ground: {} · pace ×{:.2} · cover {:.0}% · height level {:+} ({:+.1} m)",
        terrain.at(pos).name(),
        terrain.move_mult(pos, rows),
        terrain.cover(pos, rows) * 100.0,
        terrain.height(pos),
        terrain.ground_metres(pos),
    )
}

/// The paused character examine panel: who you are holding, the
/// ground under him, proxies with bars, and the derived numbers
/// grouped with what they mean in play. Shown only while paused
/// and toggled on; the words come from `sim::stats::examine`
/// and the sim's terrain, this only draws them.
pub(super) fn examine_window(context: &egui::Context, view: &PanelView<'_>) {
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
            ui.label(ground_line(
                sim.world.terrain.as_ref(),
                &sim.world.tuning.terrain,
                me.pos,
            ));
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

#[cfg(test)]
mod tests {
    use sim::terrain::TerrainKind;
    use sim::tuning::Tuning;

    use super::*;

    #[test]
    fn examine_ground_line_names_kind_pace_cover_and_height() {
        let rows = Tuning::default().terrain;
        let mut terrain = Terrain::new(2.0, 4, 2, TerrainKind::Forest);
        assert!(terrain.set_height(1, 0, 1));
        let line = ground_line(Some(&terrain), &rows, terrain.tile_center(1, 0));
        assert_eq!(
            line,
            "Ground: forest · pace ×0.75 · cover 40% · height level +1 (+1.5 m)"
        );
        assert_eq!(
            ground_line(None, &rows, Vec2::ZERO),
            "Ground: flat (no terrain)"
        );
    }
}
