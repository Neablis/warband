//! The scenario editor: the fight being written, the tab that shows it, and the
//! watch kept on the file in play.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy_egui::egui;
use sim::fighter::Side;
use sim::scenario_file::{Class, Exception, Group, ScenarioFile, Shape, Slot};
use sim::troops::TroopKind;

/// The egui id of the field the scenario's name is typed in.
pub const NAME_FIELD: &str = "scenario name";
/// The spacing a new formation is given, in metres.
const SPACING: f32 = 1.2;
/// The most fighters a group can be dragged to.
const MOST: u16 = 1000;
/// How far back a new group is stepped to find room, and how many times.
const STEPS_BACK: u16 = 100;

/// Said for as long as a Save would replace a change made elsewhere.
pub const CHANGED_UNDER: &str = "The file changed on disk. Your unsaved edits are kept: \
     Save replaces it; Discard changes takes it.";

/// The scenario in the editor, saved or not.
#[derive(Resource)]
pub struct Draft {
    /// Named by the Name field.
    pub file: ScenarioFile,
    /// The file as last loaded or saved.
    disk: ScenarioFile,
    /// Where that file is: the only one a Save may replace.
    source: PathBuf,
    /// The file changed on disk under these edits.
    under: bool,
    /// The name typed into "Save as...", while it is asked for.
    pub save_as: Option<String>,
    /// Why the last Play or Save was refused.
    pub error: Option<String>,
}

impl Draft {
    pub fn of(file: ScenarioFile, source: PathBuf) -> Draft {
        Draft {
            disk: file.clone(),
            file,
            source,
            under: false,
            save_as: None,
            error: None,
        }
    }

    /// Differs from the file it came from, or was last saved to.
    pub fn dirty(&self) -> bool {
        self.file != self.disk
    }

    /// Whether `file` says what the draft's own file was last seen to say.
    pub fn is_on_disk(&self, file: &ScenarioFile) -> bool {
        self.disk == *file
    }

    /// The draft's file has changed on disk, and there are no edits to keep.
    pub fn reload(&mut self, file: ScenarioFile) {
        let source = std::mem::take(&mut self.source);
        *self = Draft::of(file, source);
    }

    /// Throws away the unsaved edits.
    pub fn discard(&mut self) {
        self.reload(self.disk.clone());
    }

    /// The draft as it is fought or written: without those who differ and are
    /// past the end of their group. The draft keeps them, so that a group dragged
    /// smaller and back again has them still.
    pub fn pruned(&self) -> ScenarioFile {
        let mut file = self.file.clone();
        for group in &mut file.groups {
            let count = group.count;
            group.except.retain(|e| e.slot < count);
        }
        file
    }

    /// The file changed underneath unsaved edits, which stay.
    pub fn disk_changed(&mut self, file: ScenarioFile) {
        self.under = self.file != file;
        self.disk = file;
    }

    /// Whether a Save would now replace a change made to the file since these
    /// edits were begun. Only a Save or a Discard settles it.
    pub fn replaces_a_change(&self) -> bool {
        self.under && self.dirty()
    }

    /// Writes the draft into `folder` as `name`. The only file it will replace is
    /// the one the draft came from, and only while that one loads: a file half
    /// way through being edited by hand is left alone.
    pub fn save(&mut self, folder: &Path, name: &str) -> Result<PathBuf, String> {
        let target = folder.join(format!("{name}.ron"));
        if target.exists() {
            if target.canonicalize().ok() != self.source.canonicalize().ok() {
                return Err(format!(
                    "there is already a `{name}`: give this one another name"
                ));
            }
            if let Err(why) = ScenarioFile::load(&target) {
                return Err(format!(
                    "not saved over a file that does not load. Mend it, or Save as... {why}"
                ));
            }
        }
        let mut file = self.pruned();
        name.clone_into(&mut file.name);
        let path = file.save(folder)?;
        self.disk = file.clone();
        self.file = file;
        self.under = false;
        self.source.clone_from(&path);
        Ok(path)
    }

    /// Ten fighters of `kind` on `side`, stepped back until there is
    /// room. The type is chosen by the button that was pressed, never
    /// a silent default: a new group is the type it says it is.
    pub fn add_group(&mut self, side: Side, kind: TroopKind) {
        let colour = if side == Side::Blue { "blue" } else { "red" };
        let facing = if side == Side::Blue { -1.0 } else { 1.0 };
        let group = Group {
            id: self.free_id(&format!("{colour}-{}s", kind.name())),
            side,
            count: 10,
            class: match kind {
                TroopKind::Shield => Class::Shield,
                TroopKind::Warrior => Class::Warrior,
                TroopKind::Archer => Class::Archer,
            },
            levels: vec![1],
            skill: (0.2, 0.2),
            at: Vec2::new(3.0 * facing, 0.0),
            shape: Shape::Line {
                ranks: 2,
                spacing: SPACING,
            },
            stands: false,
            order: None,
            fire_anyway: false,
            arrows: None,
            except: Vec::new(),
            gear: Vec::new(),
            skills: Vec::new(),
            abilities: None,
            modifiers: Vec::new(),
            squad: None,
            race: None,
            names: Vec::new(),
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

    /// Adds the group, stepped back from the enemy until it overlaps no other.
    fn place(&mut self, group: Group) {
        let back = if group.side == Side::Blue { -1.0 } else { 1.0 };
        let at = self.file.groups.len();
        self.file.groups.push(group);
        for _ in 0..STEPS_BACK {
            // Only the new one is moved, whatever else is wrong with the draft.
            if !self.file.crowds(at) {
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
    Discard,
}

/// How many of each type a side has in the draft, for the summary line
/// and the add buttons' counts.
pub fn counts(draft: &Draft, side: Side) -> [(TroopKind, u32); 3] {
    TroopKind::ALL.map(|kind| {
        (
            kind,
            draft
                .file
                .groups
                .iter()
                .filter(|g| g.side == side && g.class.troop() == kind)
                .map(|g| u32::from(g.count))
                .sum(),
        )
    })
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
    // The whole draft in one line, so what is missing is obvious.
    for side in [Side::Blue, Side::Red] {
        let name = if side == Side::Blue { "Blue" } else { "Red" };
        let told: Vec<String> = counts(draft, side)
            .iter()
            .map(|(kind, n)| format!("{n} {}s", kind.name()))
            .collect();
        ui.weak(format!("{name}: {}", told.join(" · ")));
    }
    ui.label("Add a group of ten, then set its count in its box:");
    for side in [Side::Blue, Side::Red] {
        let name = if side == Side::Blue { "Blue" } else { "Red" };
        ui.horizontal_wrapped(|ui| {
            for (kind, n) in counts(draft, side) {
                if ui
                    .button(format!("+ {name} {}s ({n})", kind.name()))
                    .clicked()
                {
                    draft.add_group(side, kind);
                }
            }
        });
    }
    ui.separator();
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
    ui.weak("Play it fights the draft as written; Save keeps it as a scenario.");
    ui.separator();
    ui.horizontal_wrapped(|ui| {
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
            if ui.button("Discard changes").clicked() {
                asked = Some(Asked::Discard);
            }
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
    let under = draft.replaces_a_change().then_some(CHANGED_UNDER);
    for why in under
        .into_iter()
        .chain(draft.error.as_deref())
        .chain(watch_error)
    {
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
        ui.label("type");
        for kind in TroopKind::ALL {
            let chosen = group.class.troop() == kind;
            if ui
                .add(egui::Button::selectable(
                    chosen,
                    format!("{}s", kind.name()),
                ))
                .clicked()
            {
                group.class = match kind {
                    TroopKind::Shield => Class::Shield,
                    TroopKind::Warrior => Class::Warrior,
                    TroopKind::Archer => Class::Archer,
                };
            }
        }
        ui.weak(match group.class.troop() {
            TroopKind::Shield => "front line, holds ground",
            TroopKind::Warrior => "closes and fights",
            TroopKind::Archer => "shoots from behind",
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
    });
    ui.horizontal(|ui| {
        let metres = |value, axis| {
            egui::DragValue::new(value)
                .range(-1000.0..=1000.0)
                .speed(0.1)
                .max_decimals(2)
                .prefix(axis)
                .suffix(" m")
        };
        ui.label("at");
        ui.add(metres(&mut group.at.x, "x "));
        ui.add(metres(&mut group.at.y, "y "));
    });
    if let Some(told) = differing(group) {
        ui.label(told);
    }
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

/// What to say of those in a group who are not like the rest. Counted from 1.
fn differing(group: &Group) -> Option<String> {
    let (here, past): (Vec<&Exception>, Vec<&Exception>) =
        group.except.iter().partition(|e| e.slot < group.count);
    let mut told = Vec::new();
    if !here.is_empty() {
        let each: Vec<String> = here
            .iter()
            .map(|e| {
                let (low, high) = e.skill;
                let skill = if low < high {
                    format!("{low} to {high}")
                } else {
                    format!("{low}")
                };
                let nth = u32::from(e.slot) + 1;
                format!("fighter {nth} (level {}, skill {skill})", e.level)
            })
            .collect();
        let verb = if here.len() == 1 { "differs" } else { "differ" };
        told.push(format!("{} {verb}: {}", here.len(), each.join(", ")));
    }
    if !past.is_empty() {
        let gone = past.len();
        told.push(format!(
            "{gone} who differ are past the end, and go at Play or Save"
        ));
    }
    (!told.is_empty()).then(|| told.join(". "))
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

    fn shipped(name: &str) -> Draft {
        let path = scenarios().join(format!("{name}.ron"));
        Draft::of(ScenarioFile::load(&path).unwrap(), path)
    }

    pub(crate) fn temporary(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("warband-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn an_edited_scenario_saved_and_loaded_is_the_same_fight() {
        let folder = temporary("edit");
        let mut draft = shipped("duel");
        draft.add_group(Side::Red, TroopKind::Warrior);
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
    fn added_groups_are_the_type_the_button_said() {
        let mut draft = shipped("duel");
        draft.add_group(Side::Blue, TroopKind::Archer);
        draft.add_group(Side::Red, TroopKind::Shield);
        let added = &draft.file.groups[draft.file.groups.len() - 2..];
        assert_eq!(added[0].class.troop(), TroopKind::Archer);
        assert_eq!(added[1].class.troop(), TroopKind::Shield);
        assert!(added[0].id.contains("archers"), "id: {}", added[0].id);
        assert_eq!(counts(&draft, Side::Blue)[2], (TroopKind::Archer, 10));
        assert_eq!(draft.file.validate(), Ok(()));
    }

    #[test]
    fn saving_never_replaces_another_scenario() {
        let folder = temporary("other");
        let duel = ScenarioFile::find(scenarios(), "duel").unwrap();
        duel.save(&folder).unwrap();
        let mut draft = Draft::of(duel, folder.join("duel.ron"));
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
        let mut draft = shipped("recruit-in-forty");
        draft.copy_group(0);
        draft.add_group(Side::Blue, TroopKind::Shield);
        draft.add_group(Side::Red, TroopKind::Warrior);
        assert_eq!(draft.file.validate(), Ok(()));
        draft.remove_group(0);
        assert_eq!(draft.file.player, None, "you stayed in a group that went");
    }

    #[test]
    fn a_file_from_elsewhere_does_not_replace_its_namesake() {
        let folder = temporary("namesake");
        let elsewhere = temporary("elsewhere");
        let duel = ScenarioFile::find(scenarios(), "duel").unwrap();
        duel.save(&folder).unwrap();
        let mut theirs = duel.clone();
        theirs.groups[0].levels = vec![7];
        let mut draft = Draft::of(theirs.clone(), theirs.save(&elsewhere).unwrap());
        let refused = draft.save(&folder, "duel");
        let kept = ScenarioFile::load(&folder.join("duel.ron")).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::remove_dir_all(&elsewhere).unwrap();
        assert_eq!(kept.groups[0].levels, [1], "the namesake was replaced");
        assert!(refused.unwrap_err().contains("already a `duel`"));
    }

    #[test]
    fn a_file_half_edited_by_hand_is_not_saved_over() {
        let folder = temporary("half");
        let duel = ScenarioFile::find(scenarios(), "duel").unwrap();
        let path = duel.save(&folder).unwrap();
        let mut draft = Draft::of(duel, path.clone());
        std::fs::write(&path, "(version: 1, groups: [").unwrap();
        let refused = draft.save(&folder, "duel");
        let left = std::fs::read_to_string(&path).unwrap();
        let elsewhere = draft.save(&folder, "duel-2");
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(left, "(version: 1, groups: [", "the hand edit was lost");
        assert!(refused.unwrap_err().contains("does not load"));
        assert!(elsewhere.is_ok(), "{elsewhere:?}");
    }

    #[test]
    fn a_group_added_to_a_side_left_empty_disturbs_no_other() {
        let mut draft = shipped("duel");
        draft.remove_group(1);
        draft.add_group(Side::Blue, TroopKind::Shield);
        draft.add_group(Side::Red, TroopKind::Warrior);
        assert_eq!(draft.file.validate(), Ok(()));
        let red = draft.file.groups[2].at;
        assert_eq!(red, Vec2::new(3.0, 0.0), "the red group was stepped back");
    }

    #[test]
    fn those_who_differ_are_told_and_outlast_a_smaller_group() {
        let folder = temporary("differ");
        let mut draft = shipped("crowd-500");
        let told = differing(&draft.file.groups[0]).unwrap();
        assert_eq!(told, "1 differs: fighter 26 (level 9, skill 0.8)");
        // The window would keep you inside the group.
        draft.file.player = None;
        draft.file.groups[0].count = 10;
        assert_eq!(draft.pruned().validate(), Ok(()));
        draft.file.groups[0].count = 250;
        assert_eq!(draft.pruned().groups[0].except.len(), 1, "he is gone");
        draft.file.groups[0].count = 10;
        let saved = draft.save(&folder, "small");
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(saved.is_ok(), "{saved:?}");
    }
}
