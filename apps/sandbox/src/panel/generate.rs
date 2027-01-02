//! Generate a battle from the same inputs the real game will one
//! day supply: a `BattlefieldSpec` (the overworld tile's shape, M11)
//! plus the two companies that meet on it. The selector edits these
//! inputs and asks for the fight; nothing here is a second,
//! sandbox-only map format.

use bevy::prelude::Vec2;
use bevy_egui::egui;
use sim::battlefield::{
    BLOCKS, BattlefieldSpec, Biome, BlockTag, Locale, RiverCourse, RiverSpec, generate,
};
use sim::fighter::Side;
use sim::scenario::Objective;
use sim::scenario_file::{Class, Group, ScenarioFile, Shape, Slot};
use sim::troops::Order;
use sim::tuning::TerrainTuning;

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

    fn spec(self, width_metres: f32, bridges: u8, course: RiverCourse) -> Option<RiverSpec> {
        let (bridge, ford) = match self {
            River::None => return None,
            River::Bridge => (true, false),
            River::Ford => (false, true),
            River::Both => (true, true),
        };
        Some(RiverSpec {
            bridge,
            ford,
            width_metres,
            bridges,
            course,
        })
    }
}

/// Every course the picker offers, in the order a player reads
/// them: the seed's choice first, then the pinned courses. The
/// labels name where the river runs, not which bank a company
/// takes — the generator's deploy zones settle that.
const COURSES: [(RiverCourse, &str); 6] = [
    (RiverCourse::Seed, "seed decides"),
    (RiverCourse::NorthSouth, "north–south"),
    (RiverCourse::EastWest, "east–west"),
    (RiverCourse::Bend, "bend"),
    (RiverCourse::ToForest, "to forest"),
    (RiverCourse::ToLake, "to lake"),
];

/// The tags the block picker offers: every tag the catalogue
/// carries, once, in catalogue order. Derived from `BLOCKS`
/// rather than listed here, so a new block's tag is pickable
/// the day it lands and the picker cannot offer a tag no
/// block answers to.
fn block_tag_options() -> Vec<BlockTag> {
    let mut tags: Vec<BlockTag> = Vec::new();
    for block in BLOCKS {
        for tag in block.tags {
            if !tags.contains(tag) {
                tags.push(*tag);
            }
        }
    }
    tags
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

/// Where the companies stand and the ring sits, from the field
/// the spec actually makes: blue in `deploy_a`, red in
/// `deploy_b`, the ring on the generated objective. A spec the
/// generator refuses at the default tuning falls back to the
/// old authored west/east ground, so Generate still hands
/// startup a scenario and startup names the refusal itself
/// under the tuning in force, instead of the panel swallowing it.
fn deployment(spec: &BattlefieldSpec, size: f32) -> (Vec2, Vec2, Vec2) {
    match generate(spec, &TerrainTuning::default()) {
        Ok(field) => (
            field.deploy_a.center,
            field.deploy_b.center,
            field.objective,
        ),
        Err(_) => {
            // Zone centres two metres behind where the shields'
            // front rank stood in the authored layout, so the
            // echelon offsets below reproduce it exactly.
            let front = (size * 0.26).max(12.0) - 2.0;
            (Vec2::new(-front, 0.0), Vec2::new(front, 0.0), Vec2::ZERO)
        }
    }
}

/// One company's place in its zone: the group's `at` and shape
/// for `count` fighters whose front rank centres on `front`,
/// facing `facing` (a unit vector toward the enemy zone).
///
/// A shape's grid is fixed to the compass in `sim` — ranks run
/// back along x (west for blue, east for red), files across y —
/// so facing north or south transposes it: a `Column` whose
/// files are the old ranks puts the width along x and the depth
/// along y. Either way `at` is shifted so the formation's
/// centre lands where the rotated echelon wants it, which also
/// covers a company deployed on the far bank from its colour's
/// usual side, where its ranks would otherwise extend toward
/// the enemy past the front rank. A diagonal facing keeps the
/// nearer compass footprint; the echelon itself still rotates.
fn formation(side: Side, count: u16, front: Vec2, facing: Vec2) -> (Vec2, Shape) {
    // About ten files wide however many there are, so a big
    // company deepens instead of stretching past the field's edge.
    let spacing = 1.2;
    let ranks = count.div_ceil(10).max(1);
    let depth = spacing * f32::from(ranks - 1);
    let centre = front - facing * (depth / 2.0);
    let (shape, grid_ranks) = if facing.x.abs() >= facing.y.abs() {
        (Shape::Line { ranks, spacing }, ranks)
    } else {
        // Transposed: the grid's ranks along x are the width.
        (
            Shape::Column {
                files: ranks,
                spacing,
            },
            count.div_ceil(ranks),
        )
    };
    // The grid's centre sits half its x-extent behind `at`, on
    // the side's own compass back.
    let back = match side {
        Side::Blue => -1.0,
        Side::Red => 1.0,
    };
    let at = centre - Vec2::new(back * spacing * f32::from(grid_ranks - 1) / 2.0, 0.0);
    (at, shape)
}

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
    course: RiverCourse,
    river_width: f32,
    bridges: u8,
    transition: Option<Biome>,
    mountain: f32,
    forest: f32,
    town: f32,
    road: bool,
    walls: bool,
    interior: bool,
    block: Option<String>,
    block_tag: Option<BlockTag>,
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
            course: RiverCourse::Seed,
            river_width: 6.0,
            bridges: 0,
            transition: None,
            mountain: 0.0,
            forest: 0.12,
            town: 0.0,
            road: true,
            walls: false,
            interior: false,
            block: None,
            block_tag: None,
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
            river: self.river.spec(self.river_width, self.bridges, self.course),
            mountain: self.mountain,
            forest_density: self.forest,
            town: self.town,
            road: self.road,
            walls: self.walls,
            interior: self.interior,
            landscape_blocks: self.block.iter().cloned().collect(),
            block_tags: self.block_tag.into_iter().collect(),
            hand: None,
        }
    }

    fn a_side(&self) -> u16 {
        self.shields + self.warriors + self.archers
    }

    /// The battle these inputs ask for: symmetric companies in
    /// the generated field's deploy zones, echeloned shields,
    /// warriors, archers along the axis between the zones so
    /// they face each other whatever course the river took —
    /// an east–west river puts them north and south, a bend
    /// wherever its banks leave room. Blue is yours to command.
    /// Named `terrain-generated` so the red commander reads the
    /// ground and the fight opens paused for planning, like the
    /// terrain scenarios it sits beside.
    pub(crate) fn scenario(&self) -> ScenarioFile {
        let spec = self.spec();
        let (blue_zone, red_zone, objective) = deployment(&spec, self.size);
        let mut groups = Vec::new();
        for (side, zone, enemy, colour) in [
            (Side::Blue, blue_zone, red_zone, "blue"),
            (Side::Red, red_zone, blue_zone, "red"),
        ] {
            let facing = (enemy - zone).normalize_or_zero();
            let facing = if facing == Vec2::ZERO {
                // Zones on top of each other cannot be faced
                // across; keep the authored west/east facing.
                match side {
                    Side::Blue => Vec2::X,
                    Side::Red => Vec2::NEG_X,
                }
            } else {
                facing
            };
            for (kind, class, count, ahead) in [
                ("shields", Class::Shield, self.shields, 2.0),
                ("warriors", Class::Warrior, self.warriors, -1.0),
                ("archers", Class::Archer, self.archers, -4.5),
            ] {
                if count == 0 {
                    continue;
                }
                let (at, shape) = formation(side, count, zone + facing * ahead, facing);
                groups.push(Group {
                    id: format!("{colour}-{kind}"),
                    side,
                    count,
                    class,
                    levels: vec![self.level],
                    skill: (0.2, 0.2),
                    at,
                    shape,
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
                    center: objective,
                    radius: 6.0,
                    hold_steps: 1800,
                }
            } else {
                Objective::None
            },
            battlefield: Some(spec),
            player_policy: Default::default(),
        }
    }
}

/// The landscape-block and river-course pickers, split from
/// `show` for the line cap.
fn block_and_river_pickers(ui: &mut egui::Ui, generate: &mut Generate) {
    // Landscape blocks, compact: one named piece dropped
    // procedurally, and/or one tag the seed picks a piece by.
    // Both may be asked for at once; neither is the plain field.
    ui.horizontal_wrapped(|ui| {
        ui.label("Block");
        egui::ComboBox::from_id_salt("landscape-block")
            .selected_text(generate.block.as_deref().unwrap_or("none"))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut generate.block, None, "none");
                for block in BLOCKS {
                    ui.selectable_value(
                        &mut generate.block,
                        Some(block.name.to_owned()),
                        block.name,
                    );
                }
            });
        ui.label("Block tag");
        egui::ComboBox::from_id_salt("block-tag")
            .selected_text(
                generate
                    .block_tag
                    .map_or_else(|| "none".to_owned(), |tag| format!("{tag:?}")),
            )
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut generate.block_tag, None, "none");
                for tag in block_tag_options() {
                    ui.selectable_value(&mut generate.block_tag, Some(tag), format!("{tag:?}"));
                }
            })
            .response
            .on_hover_text("the seed picks a block carrying this tag");
    });
    if generate.river != River::None {
        ui.horizontal_wrapped(|ui| {
            ui.label("Course");
            egui::ComboBox::from_id_salt("river-course")
                .selected_text(
                    COURSES
                        .iter()
                        .find(|(course, _)| *course == generate.course)
                        .map_or("", |(_, name)| name),
                )
                .show_ui(ui, |ui| {
                    for (course, name) in COURSES {
                        ui.selectable_value(&mut generate.course, course, name);
                    }
                });
        });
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
    block_and_river_pickers(ui, generate);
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

    #[test]
    fn the_course_picker_pins_the_course_and_defaults_to_seed() {
        let spec = Generate::default()
            .scenario()
            .battlefield
            .expect("a battlefield is asked for");
        assert_eq!(
            spec.river.expect("a river by default").course,
            RiverCourse::Seed,
            "the seed chooses until the picker pins a course"
        );
        for (course, _) in COURSES {
            let generate = Generate {
                course,
                ..Generate::default()
            };
            let spec = generate
                .scenario()
                .battlefield
                .expect("a battlefield is asked for");
            assert_eq!(spec.river.expect("a river").course, course);
        }
        // The picker offers every course once, the seed first.
        assert_eq!(COURSES[0].0, RiverCourse::Seed);
        let mut offered: Vec<RiverCourse> = COURSES.iter().map(|(course, _)| *course).collect();
        offered.sort_by_key(|course| format!("{course:?}"));
        offered.dedup();
        assert_eq!(offered.len(), COURSES.len(), "a course is offered twice");
        // No river, no course: the pin does not invent water.
        let dry = Generate {
            river: River::None,
            course: RiverCourse::Bend,
            ..Generate::default()
        };
        assert_eq!(
            dry.scenario().battlefield.expect("a battlefield").river,
            None
        );
    }

    #[test]
    fn a_north_facing_company_transposes_its_formation() {
        // Eight warriors in one rank facing east: a line across
        // y, front rank centred where asked.
        let front = Vec2::new(-20.0, 3.0);
        let (at, shape) = formation(Side::Blue, 8, front, Vec2::X);
        assert_eq!(
            shape,
            Shape::Line {
                ranks: 1,
                spacing: 1.2
            }
        );
        assert_eq!(at, front);
        // The same company facing north (an east–west river's
        // south bank): transposed, so the width runs along x
        // and `at` shifts to centre it on the front point.
        let front = Vec2::new(3.0, -20.0);
        let (at, shape) = formation(Side::Blue, 8, front, Vec2::Y);
        assert_eq!(
            shape,
            Shape::Column {
                files: 1,
                spacing: 1.2
            }
        );
        assert!(
            (at.x - (front.x + 4.2)).abs() < 1e-4,
            "at {at} centres the width"
        );
        assert_eq!(at.y, front.y);
        // Red on the south bank facing north centres the other
        // way, because red's grid ranks run east.
        let (at, _) = formation(Side::Red, 8, front, Vec2::Y);
        assert!(
            (at.x - (front.x - 4.2)).abs() < 1e-4,
            "at {at} centres the width"
        );
        // Blue deployed east, facing west: ranks extend west in
        // the grid, so `at` stands east of the front point and
        // the company still centres behind its front rank.
        let front = Vec2::new(20.0, 0.0);
        let (at, shape) = formation(Side::Blue, 20, front, Vec2::NEG_X);
        assert_eq!(
            shape,
            Shape::Line {
                ranks: 2,
                spacing: 1.2
            }
        );
        assert!((at.x - (front.x + 1.2)).abs() < 1e-4, "at {at}");
    }

    #[test]
    fn companies_deploy_in_the_generated_zones_facing_each_other() {
        for course in [RiverCourse::Seed, RiverCourse::EastWest, RiverCourse::Bend] {
            let generate = Generate {
                course,
                ..Generate::default()
            };
            let file = generate.scenario();
            file.validate().expect("the generated battle validates");
            let spec = file
                .battlefield
                .clone()
                .expect("a battlefield is asked for");
            let field = generate_battlefield(&spec);
            let (a, b) = (field.deploy_a.center, field.deploy_b.center);
            let group = |id: &str| {
                file.groups
                    .iter()
                    .find(|g| g.id == id)
                    .unwrap_or_else(|| panic!("no group {id}"))
            };
            for id in ["blue-shields", "blue-warriors", "blue-archers"] {
                let at = group(id).at;
                assert!(
                    at.distance(a) < at.distance(b),
                    "{course:?}: {id} at {at} is not on blue's ground {a}"
                );
            }
            for id in ["red-shields", "red-warriors", "red-archers"] {
                let at = group(id).at;
                assert!(
                    at.distance(b) < at.distance(a),
                    "{course:?}: {id} at {at} is not on red's ground {b}"
                );
            }
            // Shields stand nearer the enemy than archers: the
            // echelon faces across, whatever the course.
            assert!(
                group("blue-shields").at.distance(b) < group("blue-archers").at.distance(b),
                "{course:?}: blue shields are not in front"
            );
            assert!(
                group("red-shields").at.distance(a) < group("red-archers").at.distance(a),
                "{course:?}: red shields are not in front"
            );
            // The ring sits on the generated objective.
            assert_eq!(
                file.objective,
                Objective::HoldGround {
                    center: field.objective,
                    radius: 6.0,
                    hold_steps: 1800,
                }
            );
            if course == RiverCourse::EastWest {
                assert!(
                    (b - a).y.abs() > (b - a).x.abs(),
                    "an east–west river deploys north and south: {a} to {b}"
                );
                assert!(
                    matches!(group("blue-warriors").shape, Shape::Column { .. }),
                    "a north/south company transposes its formation"
                );
            }
        }
    }

    /// The field a spec makes at the default tuning, as the
    /// panel itself generates it.
    fn generate_battlefield(spec: &BattlefieldSpec) -> sim::battlefield::GeneratedBattlefield {
        generate(spec, &TerrainTuning::default()).expect("the spec generates")
    }

    #[test]
    fn the_block_picker_asks_for_a_named_piece_or_a_tag() {
        let spec = Generate::default()
            .scenario()
            .battlefield
            .expect("a battlefield is asked for");
        assert!(spec.landscape_blocks.is_empty(), "no block by default");
        assert!(spec.block_tags.is_empty(), "no tag by default");
        let first = BLOCKS.first().expect("the catalogue is not empty");
        let generate = Generate {
            block: Some(first.name.to_owned()),
            ..Generate::default()
        };
        let spec = generate
            .scenario()
            .battlefield
            .expect("a battlefield is asked for");
        assert_eq!(spec.landscape_blocks, vec![first.name.to_owned()]);
        // Every offered tag is carried by some block, once.
        let options = block_tag_options();
        assert!(!options.is_empty(), "the catalogue carries tags");
        let mut deduped = options.clone();
        deduped.sort_by_key(|tag| format!("{tag:?}"));
        deduped.dedup();
        assert_eq!(deduped.len(), options.len(), "a tag is offered twice");
        let generate = Generate {
            block_tag: Some(options[0]),
            ..Generate::default()
        };
        let spec = generate
            .scenario()
            .battlefield
            .expect("a battlefield is asked for");
        assert_eq!(spec.block_tags, vec![options[0]]);
        assert!(spec.landscape_blocks.is_empty());
    }
}
