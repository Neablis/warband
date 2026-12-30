//! The scenario editor: the fight being written, the tab that shows it, and the
//! watch kept on the file in play.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy_egui::egui;
use sim::fighter::Side;
use sim::scenario_file::{Group, ScenarioFile, Shape, Slot};

/// The egui id of the field the scenario's name is typed in.
pub const NAME_FIELD: &str = "scenario name";
/// The spacing a new formation is given, in metres.
const SPACING: f32 = 1.2;
/// The most fighters a group can be dragged to.
const MOST: u16 = 1000;
/// How far back a new group is stepped to find room, and how many times.
const STEPS_BACK: u16 = 100;

/// The scenario in the editor, saved or not.
#[derive(Resource)]
pub struct Draft {
    /// Named by the Name field.
    pub file: ScenarioFile,
    /// The file as last loaded or saved.
    disk: ScenarioFile,
    /// The name typed into "Save as...", while it is asked for.
    pub save_as: Option<String>,
    /// Why the last Play or Save was refused.
    pub error: Option<String>,
}

impl Draft {
    pub fn of(file: ScenarioFile) -> Draft {
        Draft {
            disk: file.clone(),
            file,
            save_as: None,
            error: None,
        }
    }

    /// Differs from the file it came from, or was last saved to.
    pub fn dirty(&self) -> bool {
        self.file != self.disk
    }

    /// The file changed underneath unsaved edits, which stay.
    pub fn disk_changed(&mut self, file: ScenarioFile) {
        self.disk = file;
        self.error = Some("The file changed on disk. Your unsaved edits are kept.".to_owned());
    }

    /// Writes the draft into `folder` as `name`. A name that is another
    /// scenario's is refused, so nothing is replaced but the draft's own file.
    pub fn save(&mut self, folder: &Path, name: &str) -> Result<PathBuf, String> {
        if name != self.disk.name && folder.join(format!("{name}.ron")).exists() {
            return Err(format!(
                "there is already a `{name}`: give this one another name"
            ));
        }
        let mut file = self.file.clone();
        name.clone_into(&mut file.name);
        let path = file.save(folder)?;
        self.disk = file.clone();
        self.file = file;
        Ok(path)
    }

    /// Ten fighters of `side`, stepped back until there is room.
    pub fn add_group(&mut self, side: Side) {
        let colour = if side == Side::Blue { "blue" } else { "red" };
        let facing = if side == Side::Blue { -1.0 } else { 1.0 };
        let group = Group {
            id: self.free_id(colour),
            side,
            count: 10,
            class: Default::default(),
            levels: vec![1],
            skill: (0.2, 0.2),
            at: Vec2::new(3.0 * facing, 0.0),
            shape: Shape::Line {
                ranks: 2,
                spacing: SPACING,
            },
            stands: false,
            except: Vec::new(),
            gear: Vec::new(),
            skills: Vec::new(),
        };
        self.place(group);
    }

    /// Another like the group at `at`, stepped back until there is room.
    pub fn copy_group(&mut self, at: usize) {
        let Some(mut group) = self.file.groups.get(at).cloned() else {
            return;
        };
        group.id = self.free_id(&group.id);
        self.place(group);
    }

    pub fn remove_group(&mut self, at: usize) {
        if at >= self.file.groups.len() {
            return;
        }
        let gone = self.file.groups.remove(at);
        if self
            .file
            .player
            .as_ref()
            .is_some_and(|p| p.group == gone.id)
        {
            self.file.player = None;
        }
    }

    fn free_id(&self, from: &str) -> String {
        let taken = |id: &str| self.file.groups.iter().any(|g| g.id == id);
        if !taken(from) {
            return from.to_owned();
        }
        let mut n = 2u32;
        while taken(&format!("{from}-{n}")) {
            n += 1;
        }
        format!("{from}-{n}")
    }

    /// Adds the group, stepped back from the enemy until nothing overlaps.
    fn place(&mut self, group: Group) {
        let back = if group.side == Side::Blue { -1.0 } else { 1.0 };
        self.file.groups.push(group);
        for _ in 0..STEPS_BACK {
            let overlaps = self
                .file
                .validate()
                .is_err_and(|why| why.contains("bodies overlap"));
            if !overlaps {
                break;
            }
            if let Some(group) = self.file.groups.last_mut() {
                group.at.x += back * SPACING;
            }
        }
    }
}

/// The file the fight in play came from, looked at now and then for a change.
#[derive(Resource, Default)]
pub struct Watch {
    path: Option<PathBuf>,
    /// The text last seen there, or why it could not be read.
    seen: Option<Result<String, String>>,
    /// Why the file as it is now will not load.
    pub error: Option<String>,
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|why| format!("{}: {why}", path.display()))
}

impl Watch {
    /// Watches `path`, whose present contents are what is in play.
    pub fn follow(&mut self, path: PathBuf) {
        self.seen = Some(read(&path));
        self.path = Some(path);
        self.error = None;
    }

    /// Watches `path`, whose contents have yet to be taken in.
    pub fn take_up(&mut self, path: PathBuf) {
        self.path = Some(path);
        self.seen = None;
    }

    /// The file, loaded or refused, if it has changed since last looked at.
    pub fn poll(&mut self) -> Option<Result<ScenarioFile, String>> {
        let path = self.path.as_ref()?;
        let now = read(path);
        if self.seen.as_ref() == Some(&now) {
            return None;
        }
        let loaded = now.clone().and_then(|_| ScenarioFile::load(path));
        self.seen = Some(now);
        self.error = loaded.as_ref().err().cloned();
        Some(loaded)
    }
}

/// What the Editor tab asks the program for.
pub enum Asked {
    Play,
    Save(String),
}

/// The Editor tab.
pub fn show(ui: &mut egui::Ui, draft: &mut Draft, watch_error: Option<&str>) -> Option<Asked> {
    let mut asked = None;
    // Number boxes only as wide as what is in them, so a row stays one row.
    ui.spacing_mut().interact_size.x = 24.0;
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.horizontal(|ui| {
        ui.strong("Name");
        // Filled like a button, so it is seen to be a field.
        ui.visuals_mut().extreme_bg_color = ui.visuals().widgets.inactive.weak_bg_fill;
        let field = egui::TextEdit::singleline(&mut draft.file.name)
            .id(egui::Id::new(NAME_FIELD))
            .desired_width(f32::INFINITY);
        ui.add(field);
    });
    let mut copy = None;
    let mut remove = None;
    for at in 0..draft.file.groups.len() {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            group(ui, draft, at, &mut copy, &mut remove);
        });
    }
    if let Some(at) = copy {
        draft.copy_group(at);
    }
    if let Some(at) = remove {
        draft.remove_group(at);
    }
    ui.horizontal(|ui| {
        if ui.button("+ Blue group").clicked() {
            draft.add_group(Side::Blue);
        }
        if ui.button("+ Red group").clicked() {
            draft.add_group(Side::Red);
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        if ui.add(egui::Button::selectable(true, "Play it")).clicked() {
            asked = Some(Asked::Play);
        }
        if ui.button("Save").clicked() {
            asked = Some(Asked::Save(draft.file.name.clone()));
        }
        if ui.button("Save as...").clicked() {
            draft.save_as = Some(format!("{}-2", draft.file.name));
        }
        if draft.dirty() {
            ui.colored_label(egui::Color32::from_rgb(0xff, 0xc8, 0x5a), "not saved");
        }
    });
    let mut close = false;
    if let Some(name) = &mut draft.save_as {
        ui.horizontal(|ui| {
            ui.label("Save as");
            ui.add(egui::TextEdit::singleline(name).desired_width(150.0));
            if ui.button("Save copy").clicked() {
                asked = Some(Asked::Save(name.clone()));
                close = true;
            }
            close |= ui.button("Cancel").clicked();
        });
    }
    if close {
        draft.save_as = None;
    }
    for why in draft.error.as_deref().into_iter().chain(watch_error) {
        ui.colored_label(egui::Color32::RED, why);
    }
    asked
}

/// One group's box.
fn group(
    ui: &mut egui::Ui,
    draft: &mut Draft,
    at: usize,
    copy: &mut Option<usize>,
    remove: &mut Option<usize>,
) {
    let Draft { file, .. } = draft;
    let Some(group) = file.groups.get_mut(at) else {
        return;
    };
    let player = &mut file.player;
    let yours = player.as_ref().is_some_and(|p| p.group == group.id);
    ui.horizontal(|ui| {
        let (side, colour) = match group.side {
            Side::Blue => ("Blue", egui::Color32::from_rgb(0x7a, 0xb4, 0xf0)),
            Side::Red => ("Red", egui::Color32::from_rgb(0xff, 0x92, 0x80)),
        };
        ui.colored_label(colour, side);
        ui.label(&group.id);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button("x").clicked() {
                *remove = Some(at);
            }
            if ui.button("copy").clicked() {
                *copy = Some(at);
            }
            if !yours && ui.button("be here").clicked() {
                *player = Some(Slot {
                    group: group.id.clone(),
                    slot: 0,
                });
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        let before = group.count;
        ui.add(egui::DragValue::new(&mut group.count).range(1..=MOST.max(before)));
        let noun = if group.count == 1 {
            "fighter, level"
        } else {
            "fighters, level"
        };
        ui.label(noun);
        // More than one level is dealt across the formation; each is kept.
        for level in &mut group.levels {
            ui.add(egui::DragValue::new(level).range(1..=20));
        }
        ui.label("skill");
        let (mut low, mut high) = group.skill;
        let drag = |value| {
            egui::DragValue::new(value)
                .range(0.0..=1.0)
                .speed(0.01)
                .max_decimals(2)
        };
        let low_moved = ui.add(drag(&mut low)).changed();
        ui.label("to");
        let high_moved = ui.add(drag(&mut high)).changed();
        if low_moved {
            group.skill = (low, high.max(low));
        } else if high_moved {
            group.skill = (low.min(high), high);
        }
        // A smaller group has no place for the fighters past its end.
        if group.count < before {
            let count = group.count;
            group.except.retain(|e| e.slot < count);
        }
    });
    if group.count > 1 {
        shape(ui, &mut group.shape);
    }
    if let Some(you) = player.as_mut().filter(|p| p.group == group.id) {
        you.slot = you.slot.min(group.count.saturating_sub(1));
        let mut leave = false;
        ui.horizontal(|ui| {
            leave = ui
                .add(egui::Button::selectable(true, "You are here"))
                .clicked();
            ui.label("fighter");
            // Counted from 1 here, from 0 in the file.
            let mut nth = you.slot + 1;
            ui.add(egui::DragValue::new(&mut nth).range(1..=group.count));
            you.slot = nth.saturating_sub(1);
        });
        if leave {
            *player = None;
        }
    }
}

/// The buttons that pick a formation, and its numbers.
fn shape(ui: &mut egui::Ui, shape: &mut Shape) {
    let spacing = match *shape {
        Shape::Line { spacing, .. }
        | Shape::Column { spacing, .. }
        | Shape::Wedge { spacing }
        | Shape::Scatter { spacing } => spacing,
        Shape::Ring { .. } => SPACING,
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("shape");
        let offered = [
            ("Line", Shape::Line { ranks: 2, spacing }),
            ("Column", Shape::Column { files: 2, spacing }),
            ("Wedge", Shape::Wedge { spacing }),
            ("Ring", Shape::Ring { radius: 3.0 }),
            ("Scatter", Shape::Scatter { spacing }),
        ];
        for (name, new) in offered {
            let chosen = std::mem::discriminant(shape) == std::mem::discriminant(&new);
            if ui.add(egui::Button::selectable(chosen, name)).clicked() && !chosen {
                *shape = new;
            }
        }
    });
    ui.horizontal(|ui| {
        let metres = |value| {
            egui::DragValue::new(value)
                .speed(0.05)
                .max_decimals(2)
                .suffix(" m")
        };
        match shape {
            Shape::Line { ranks, spacing } => {
                ui.label("ranks");
                ui.add(egui::DragValue::new(ranks).range(1..=MOST));
                ui.label("spacing");
                ui.add(metres(spacing));
            }
            Shape::Column { files, spacing } => {
                ui.label("files");
                ui.add(egui::DragValue::new(files).range(1..=MOST));
                ui.label("spacing");
                ui.add(metres(spacing));
            }
            Shape::Wedge { spacing } | Shape::Scatter { spacing } => {
                ui.label("spacing");
                ui.add(metres(spacing));
            }
            Shape::Ring { radius } => {
                ui.label("radius");
                ui.add(metres(radius));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scenarios() -> &'static Path {
        Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../content/scenarios"
        ))
    }

    pub(crate) fn temporary(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("warband-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn an_edited_scenario_saved_and_loaded_is_the_same_fight() {
        let folder = temporary("edit");
        let mut draft = Draft::of(ScenarioFile::find(scenarios(), "duel").unwrap());
        draft.add_group(Side::Red);
        draft.copy_group(0);
        draft.file.groups[2].skill = (0.1, 0.9);
        draft.file.groups[2].shape = Shape::Wedge { spacing: 1.5 };
        assert!(draft.dirty());
        let edited = draft.file.clone();
        draft.save(&folder, "mine").unwrap();
        assert!(!draft.dirty());
        let loaded = ScenarioFile::load(&folder.join("mine.ron")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let mut wanted = edited.expand(7);
        "mine".clone_into(&mut wanted.name);
        assert_eq!(wanted.spawns.len(), 13);
        assert_eq!(loaded.expand(7), wanted);
    }

    #[test]
    fn saving_never_replaces_another_scenario() {
        let folder = temporary("other");
        let duel = ScenarioFile::find(scenarios(), "duel").unwrap();
        duel.save(&folder).unwrap();
        let mut draft = Draft::of(duel);
        draft.file.groups[0].levels = vec![3];
        draft.save(&folder, "mine").unwrap();
        let why = draft.save(&folder, "duel").unwrap_err();
        assert!(why.contains("already a `duel`"), "{why}");
        let kept = ScenarioFile::load(&folder.join("duel.ron")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(kept.groups[0].levels, [1]);
    }

    #[test]
    fn added_and_copied_groups_find_room() {
        let mut draft = Draft::of(ScenarioFile::find(scenarios(), "recruit-in-forty").unwrap());
        draft.copy_group(0);
        draft.add_group(Side::Blue);
        draft.add_group(Side::Red);
        assert_eq!(draft.file.validate(), Ok(()));
        draft.remove_group(0);
        assert_eq!(draft.file.player, None, "you stayed in a group that went");
    }
}
