//! Generate a battle from the same inputs the real game will one
//! day supply: a `BattlefieldSpec` (the overworld tile's shape, M11)
//! plus the two companies that meet on it. The selector edits these
//! inputs and asks for the fight; nothing here is a second,
//! sandbox-only map format.

use bevy::prelude::Vec2;
use bevy_egui::egui;
use sim::battlefield::{BattlefieldSpec, Biome, Locale, RiverSpec};
use sim::fighter::Side;
use sim::scenario::Objective;
use sim::scenario_file::{Class, Group, ScenarioFile, Shape, Slot};
use sim::troops::Order;

use crate::stage::Action;

/// How the river, if any, may be crossed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum River {
    None,
    #[default]
    Bridge,
    Ford,
    Both,
}

impl River {
    const ALL: [(River, &'static str); 4] = [
        (River::None, "no river"),
        (River::Bridge, "bridge"),
        (River::Ford, "ford"),
        (River::Both, "bridge + ford"),
    ];

    fn spec(self, width_metres: f32, bridges: u8) -> Option<RiverSpec> {
        match self {
            River::None => None,
            River::Bridge => Some(RiverSpec {
                bridge: true,
                ford: false,
                width_metres,
                bridges,
            }),
            River::Ford => Some(RiverSpec {
                bridge: false,
                ford: true,
                width_metres,
                bridges,
            }),
            River::Both => Some(RiverSpec {
                bridge: true,
                ford: true,
                width_metres,
                bridges,
            }),
        }
    }
}

/// Every locale the picker offers, in the order a player reads
/// them: no place asked for first, then the places. Labels live
/// here, beside the picker, as the river's do.
const LOCALES: [(Option<Locale>, &str); 12] = [
    (None, "none — biome only"),
    (Some(Locale::Beach), "beach"),
    (Some(Locale::CliffRace), "cliff race"),
    (Some(Locale::DwarfCity), "dwarf city"),
    (Some(Locale::ElfForest), "elf forest"),
    (Some(Locale::MarshCrossing), "marsh crossing"),
    (Some(Locale::SnowPass), "snow pass"),
    (Some(Locale::DesertRuins), "desert ruins"),
    (Some(Locale::VolcanicField), "volcanic field"),
    (Some(Locale::HarborTown), "harbor town"),
    (Some(Locale::Canyon), "canyon"),
    (Some(Locale::DemonVolcanic), "demon volcanic"),
];

/// The generate inputs, kept between frames by the panel. Defaults
/// are the river-bridge archetype's company on its field, so the
/// first Generate is a known-good battle, not a blank form.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Generate {
    seed: u64,
    size: f32,
    locale: Option<Locale>,
    biome: Biome,
    river: River,
    river_width: f32,
    bridges: u8,
    transition: Option<Biome>,
    mountain: f32,
    forest: f32,
    town: f32,
    road: bool,
    walls: bool,
    interior: bool,
    objective: bool,
    shields: u16,
    warriors: u16,
    archers: u16,
    level: u8,
}

impl Default for Generate {
    fn default() -> Generate {
        Generate {
            seed: 7,
            size: 80.0,
            locale: None,
            biome: Biome::Grassland,
            river: River::Bridge,
            river_width: 6.0,
            bridges: 0,
            transition: None,
            mountain: 0.0,
            forest: 0.12,
            town: 0.0,
            road: true,
            walls: false,
            interior: false,
            objective: true,
            shields: 4,
            warriors: 8,
            archers: 6,
            level: 3,
        }
    }
}

impl Generate {
    /// The battlefield asked for, in the real game's own shape.
    fn spec(&self) -> BattlefieldSpec {
        BattlefieldSpec {
            seed: self.seed,
            size: (self.size, self.size),
            locale: self.locale,
            biome: self.biome,
            transition_biome: self.transition,
            river: self.river.spec(self.river_width, self.bridges),
            mountain: self.mountain,
            forest_density: self.forest,
            town: self.town,
            road: self.road,
            walls: self.walls,
            interior: self.interior,
            hand: None,
        }
    }

    fn a_side(&self) -> u16 {
        self.shields + self.warriors + self.archers
    }

    /// The battle these inputs ask for: symmetric companies deployed
    /// either side of the middle, blue yours to command. Named
    /// `terrain-generated` so the red commander reads the ground
    /// and the fight opens paused for planning, like the terrain
    /// scenarios it sits beside.
    pub(crate) fn scenario(&self) -> ScenarioFile {
        let front = (self.size * 0.26).max(12.0);
        let mut groups = Vec::new();
        for (side, sign, colour) in [(Side::Blue, -1.0, "blue"), (Side::Red, 1.0, "red")] {
            for (kind, class, count, back) in [
                ("shields", Class::Shield, self.shields, 0.0),
                ("warriors", Class::Warrior, self.warriors, 3.0),
                ("archers", Class::Archer, self.archers, 6.5),
            ] {
                if count == 0 {
                    continue;
                }
                groups.push(Group {
                    id: format!("{colour}-{kind}"),
                    side,
                    count,
                    class,
                    levels: vec![self.level],
                    skill: (0.2, 0.2),
                    at: Vec2::new(sign * (front + back), 0.0),
                    shape: Shape::Line {
                        // About ten files wide however many there are,
                        // so a big company deepens instead of
                        // stretching past the field's edge.
                        ranks: count.div_ceil(10).max(1),
                        spacing: 1.2,
                    },
                    stands: false,
                    order: Some(Order::Hold),
                    fire_anyway: false,
                    arrows: None,
                    except: Vec::new(),
                    gear: Vec::new(),
                    skills: Vec::new(),
                    abilities: None,
                    modifiers: Vec::new(),
                });
            }
        }
        let player = ["blue-warriors", "blue-shields", "blue-archers"]
            .into_iter()
            .find(|id| groups.iter().any(|g| g.id == *id))
            .map(|group| Slot {
                group: group.to_owned(),
                slot: 0,
            });
        ScenarioFile {
            name: "terrain-generated".to_owned(),
            version: 1,
            terrain: Default::default(),
            groups,
            player,
            stalemate_draw: true,
            line_fight: true,
            objective: if self.objective {
                Objective::HoldGround {
                    center: Vec2::ZERO,
                    radius: 6.0,
                    hold_steps: 1800,
                }
            } else {
                Objective::None
            },
            battlefield: Some(self.spec()),
            player_policy: Default::default(),
        }
    }
}

/// The generate section of the selector: the battlefield inputs,
/// the companies, and the button that fights them. Compact rows
/// only — this panel shares a laptop screen with the fight.
pub(crate) fn show(
    ui: &mut egui::Ui,
    generate: &mut Generate,
    running: bool,
    actions: &mut Vec<Action>,
) {
    ui.strong("Generate a battle");
    ui.weak("Same battlefield inputs the overworld will supply.");
    egui::Grid::new("generate")
        .num_columns(2)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            ui.label("Locale");
            egui::ComboBox::from_id_salt("locale")
                .selected_text(
                    LOCALES
                        .iter()
                        .find(|(locale, _)| *locale == generate.locale)
                        .map_or("", |(_, name)| name),
                )
                .show_ui(ui, |ui| {
                    for (locale, name) in LOCALES {
                        ui.selectable_value(&mut generate.locale, locale, name);
                    }
                });
            ui.end_row();
            ui.label("Biome");
            egui::ComboBox::from_id_salt("biome")
                .selected_text(generate.biome.name())
                .show_ui(ui, |ui| {
                    for biome in Biome::ALL {
                        ui.selectable_value(&mut generate.biome, biome, biome.name());
                    }
                });
            ui.end_row();
            ui.label("River");
            egui::ComboBox::from_id_salt("river")
                .selected_text(
                    River::ALL
                        .iter()
                        .find(|(river, _)| *river == generate.river)
                        .map_or("", |(_, name)| name),
                )
                .show_ui(ui, |ui| {
                    for (river, name) in River::ALL {
                        ui.selectable_value(&mut generate.river, river, name);
                    }
                });
            ui.end_row();
            ui.label("Edge of");
            egui::ComboBox::from_id_salt("transition")
                .selected_text(
                    generate
                        .transition
                        .map_or("nothing — one biome", |b| b.name()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut generate.transition, None, "nothing — one biome");
                    for biome in Biome::ALL {
                        ui.selectable_value(&mut generate.transition, Some(biome), biome.name());
                    }
                });
            ui.end_row();
        });
    if generate.river != River::None {
        ui.add(egui::Slider::new(&mut generate.river_width, 3.0..=12.0).text("river width m"));
        ui.horizontal_wrapped(|ui| {
            ui.label("Bridges");
            ui.add(egui::DragValue::new(&mut generate.bridges).range(0..=3))
                .on_hover_text("0 lets the seed decide: one, or two — top and bottom");
            if generate.bridges == 0 {
                ui.weak("seed decides");
            }
        });
    }
    ui.add(egui::Slider::new(&mut generate.size, 56.0..=176.0).text("field size m"));
    ui.add(egui::Slider::new(&mut generate.forest, 0.0..=0.6).text("forest"));
    ui.add(egui::Slider::new(&mut generate.mountain, 0.0..=1.0).text("mountain"));
    ui.add(egui::Slider::new(&mut generate.town, 0.0..=1.0).text("town"));
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut generate.road, "road");
        ui.checkbox(&mut generate.walls, "walls");
        ui.checkbox(&mut generate.interior, "cavern");
        ui.checkbox(&mut generate.objective, "hold the middle");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Each side");
        ui.add(egui::DragValue::new(&mut generate.shields).range(0..=60))
            .on_hover_text("shields");
        ui.label("shields");
        ui.add(egui::DragValue::new(&mut generate.warriors).range(0..=60))
            .on_hover_text("warriors");
        ui.label("warriors");
        ui.add(egui::DragValue::new(&mut generate.archers).range(0..=60))
            .on_hover_text("archers");
        ui.label("archers");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Level");
        ui.add(egui::DragValue::new(&mut generate.level).range(1..=9));
        ui.label("Map seed");
        ui.add(egui::DragValue::new(&mut generate.seed));
    });
    let can = !running && generate.a_side() > 0;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(can, egui::Button::new("Generate & play"))
            .clicked()
        {
            actions.push(Action::Generated(generate.scenario()));
        }
        if ui
            .add_enabled(can, egui::Button::new("Reroll map"))
            .on_hover_text("Next map seed, same inputs")
            .clicked()
        {
            generate.seed = generate.seed.wrapping_add(1);
            actions.push(Action::Generated(generate.scenario()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_inputs_make_a_valid_terrain_battle() {
        let file = Generate::default().scenario();
        assert_eq!(file.name, "terrain-generated");
        file.validate().expect("the defaults validate");
        let spec = file.battlefield.expect("a battlefield is asked for");
        assert_eq!(spec.seed, 7);
        assert!(spec.river.is_some_and(|river| river.bridge));
        assert_eq!(file.groups.len(), 6);
        assert_eq!(
            file.player.map(|slot| slot.group).as_deref(),
            Some("blue-warriors")
        );
    }

    #[test]
    fn the_locale_picker_asks_for_the_place_and_defaults_to_none() {
        let file = Generate::default().scenario();
        assert_eq!(
            file.battlefield.expect("a battlefield").locale,
            None,
            "no locale is asked for until the picker chooses one"
        );
        let generate = Generate {
            locale: Some(Locale::DwarfCity),
            ..Generate::default()
        };
        let spec = generate
            .scenario()
            .battlefield
            .expect("a battlefield is asked for");
        assert_eq!(spec.locale, Some(Locale::DwarfCity));
        // The picker offers every locale once, none first.
        assert_eq!(LOCALES[0].0, None);
        let mut offered: Vec<Option<Locale>> = LOCALES.iter().map(|(locale, _)| *locale).collect();
        offered.sort_by_key(|locale| format!("{locale:?}"));
        offered.dedup();
        assert_eq!(offered.len(), LOCALES.len(), "a locale is offered twice");
    }

    #[test]
    fn the_inputs_are_the_spec_and_empty_types_are_left_out() {
        let generate = Generate {
            biome: Biome::Cavern,
            river: River::Ford,
            interior: true,
            objective: false,
            shields: 0,
            warriors: 0,
            archers: 5,
            ..Generate::default()
        };
        let file = generate.scenario();
        file.validate().expect("archers alone validate");
        let spec = file.battlefield.expect("a battlefield is asked for");
        assert_eq!(spec.biome, Biome::Cavern);
        assert!(spec.interior);
        assert!(spec.river.is_some_and(|river| river.ford && !river.bridge));
        assert_eq!(file.objective, Objective::None);
        assert_eq!(file.groups.len(), 2);
        assert_eq!(
            file.player.map(|slot| slot.group).as_deref(),
            Some("blue-archers")
        );
    }
}
