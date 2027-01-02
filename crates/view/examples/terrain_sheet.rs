//! A contact sheet of the M8 ground (part 6): a hand-painted field
//! holding every terrain kind — river, bridge and ford, road,
//! forest, town, walls, rock pass, cavern mouth — with troops of
//! both sides standing on the grounds they must read against.
//! Writes a binary PPM (no image crate in the tree) at 3x.
//!
//! `cargo run --profile ci -p view --example terrain_sheet -- sheet.ppm`
//!
//! With an archetype name it renders that generated battlefield
//! whole (seed 7, the shipped terrain scenarios' field): tiles,
//! props, the objective ring, and both companies deployed.
//!
//! `cargo run --profile ci -p view --example terrain_sheet -- river_bridge river_bridge.ppm`
//!
//! Locale archetypes render the same way by name (`beach`,
//! `dwarf_city`, `elf_forest`, `demon_volcanic`, ...) once they
//! exist in `ARCHETYPES`; `locales` renders every locale field
//! that exists as one contact grid, and `locale-field` /
//! `demon_volcanic` fall back to hand-painted locale fields
//! (every new kind, troops on each) where no archetype of that
//! name has landed yet.
//!
//! `cargo run --profile ci -p view --example terrain_sheet -- locales locales.ppm`
//!
//! `asymmetry` renders the same river spec at four seeds plus a
//! parallel river-and-ridge and a biome transition, the sheet
//! the seed-placed layout is judged by.
//!
//! `river-courses` renders the pinned courses — east–west, the
//! bend in from the top and out the right, to forest, to lake —
//! beside a seed-chosen north–south and the pinned north–south,
//! companies in their deploy zones and the objective ringed, the
//! sheet the course layouts are judged by.
//!
//! `landscape-blocks` renders every catalogue block dropped on
//! a plain field, then the combinations: plain against walled
//! town, walled town with a wizard tower, the lumberjack camp
//! in forest, the walled village gate, the castle courtyard,
//! and one village block across biomes and seeds so rotation,
//! mirroring and house-sprite variants can be judged. Its last
//! panel is a night-palette preview of the walled-town combo —
//! a colour shift of the same pixels, labelled as such in the
//! printed panel order; nighttime is metadata for later
//! lighting work and no lighting rule stands behind it.
//!
//! The sandbox `--shot` camera sits on the player's squad, so
//! this sheet is the whole-field picture Mitchell judges the
//! archetypes by; the sandbox shot is the in-game view.

use std::io::Write;

use sim::battlefield::{
    ARCHETYPES, BLOCKS, BattlefieldSpec, Biome, RiverCourse, RiverSpec, generate,
};
use sim::fighter::Side;
use sim::terrain::TerrainKind as Kind;
use sim::troops::TroopKind;
use sim::tuning::TerrainTuning;
use view::figure::{self, Look, Pose};
use view::terrain_art::{self, TileLook};

const W: usize = 24;
const H: usize = 16;
const PX: usize = 32;
const SCALE: usize = 3;

/// The locale archetypes (terrain locales), looked up by name so
/// this sheet renders each field as soon as Part A lands it and
/// quietly skips the ones that do not exist yet.
const LOCALE_ARCHETYPES: [&str; 11] = [
    "beach",
    "cliff_race",
    "dwarf_city",
    "elf_forest",
    "marsh_crossing",
    "snow_pass",
    "desert_ruins",
    "volcanic_field",
    "harbor_town",
    "canyon",
    "demon_volcanic",
];

fn field() -> (Vec<Kind>, Vec<i8>) {
    let mut tiles = vec![Kind::Grass; W * H];
    let mut heights = vec![0i8; W * H];
    let set = |tiles: &mut Vec<Kind>, x: usize, y: usize, kind: Kind| {
        if x < W && y < H {
            tiles[y * W + x] = kind;
        }
    };
    // Forest north-west and a copse north-east of the road.
    for y in 10..H {
        for x in 0..6 {
            if (x + y) % 7 != 0 {
                set(&mut tiles, x, y, Kind::Forest);
            }
        }
    }
    for y in 12..H {
        for x in 14..17 {
            set(&mut tiles, x, y, Kind::Forest);
        }
    }
    // Rock ridge with a pass, standing two levels up.
    for y in 11..H {
        for x in 19..W {
            if y != 13 {
                set(&mut tiles, x, y, Kind::Rock);
                heights[y * W + x] = 2;
            } else {
                heights[y * W + x] = 1;
            }
        }
    }
    // The river, its shallow banks, a bridge and a ford.
    for y in 0..H {
        set(&mut tiles, 9, y, Kind::Shallow);
        set(&mut tiles, 10, y, Kind::Deep);
        set(&mut tiles, 11, y, Kind::Deep);
        set(&mut tiles, 12, y, Kind::Shallow);
    }
    for x in 9..13 {
        set(&mut tiles, x, 8, Kind::Bridge);
        set(&mut tiles, x, 3, Kind::Shallow);
    }
    // The road: in from the west, over the bridge, then south to town.
    for x in 0..W {
        if tiles[8 * W + x] != Kind::Bridge {
            set(&mut tiles, x, 8, Kind::Road);
        }
    }
    for y in 4..8 {
        set(&mut tiles, 16, y, Kind::Road);
    }
    // Mud west of the ford.
    for y in 4..7 {
        for x in 4..7 {
            set(&mut tiles, x, y, Kind::Mud);
        }
    }
    // A walled field east of the river, gap at its south end.
    for y in 10..14 {
        set(&mut tiles, 14, y, Kind::LowWall);
    }
    // Town south-east: streets, houses, a high wall with a gate.
    for y in 0..6 {
        for x in 18..W {
            set(&mut tiles, x, y, Kind::Town);
        }
    }
    // One big hall, 3x2 tiles, and two lone houses.
    for y in 3..5 {
        for x in 19..22 {
            set(&mut tiles, x, y, Kind::Building);
        }
    }
    for (x, y) in [(23, 4), (19, 1), (22, 1)] {
        set(&mut tiles, x, y, Kind::Building);
    }
    for x in 18..W {
        if x != 20 {
            set(&mut tiles, x, 6, Kind::HighWall);
        }
    }
    // Cavern south-west: floor inside, wall round it, a mouth east.
    for y in 0..5 {
        for x in 0..6 {
            let border = x == 0 || y == 0 || y == 4 || (x == 5 && y != 2);
            set(
                &mut tiles,
                x,
                y,
                if border {
                    Kind::CavernWall
                } else {
                    Kind::CavernFloor
                },
            );
        }
    }
    (tiles, heights)
}

#[derive(Clone)]
struct Sheet {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>,
}

impl Sheet {
    fn blit(&mut self, data: &[u8], w: usize, h: usize, at_x: i32, at_y: i32) {
        self.blit_alpha(data, w, h, at_x, at_y, 1.0);
    }

    fn blit_alpha(&mut self, data: &[u8], w: usize, h: usize, at_x: i32, at_y: i32, fade: f32) {
        for y in 0..h {
            for x in 0..w {
                let Some(pixel) = data.get((y * w + x) * 4..(y * w + x) * 4 + 4) else {
                    continue;
                };
                if pixel[3] == 0 {
                    continue;
                }
                let (sx, sy) = (at_x + x as i32, at_y + y as i32);
                if sx < 0 || sy < 0 {
                    continue;
                }
                let (sx, sy) = (sx as usize, sy as usize);
                if sx >= self.width || sy >= self.height {
                    continue;
                }
                let under = self.pixels[sy * self.width + sx];
                let a = (f32::from(pixel[3]) * fade) as u32;
                self.pixels[sy * self.width + sx] = [0, 1, 2].map(|c| {
                    ((u32::from(pixel[c]) * a + u32::from(under[c]) * (255 - a)) / 255) as u8
                });
            }
        }
    }
}

/// The same-kind neighbour mask with diagonals, as the game
/// computes it.
fn same_mask(at: &impl Fn(i32, i32) -> Option<Kind>, kind: Kind, x: usize, y: usize) -> u8 {
    [
        (terrain_art::NORTH, at(x as i32, y as i32 + 1)),
        (terrain_art::EAST, at(x as i32 + 1, y as i32)),
        (terrain_art::SOUTH, at(x as i32, y as i32 - 1)),
        (terrain_art::WEST, at(x as i32 - 1, y as i32)),
        (terrain_art::NORTH_EAST, at(x as i32 + 1, y as i32 + 1)),
        (terrain_art::SOUTH_EAST, at(x as i32 + 1, y as i32 - 1)),
        (terrain_art::SOUTH_WEST, at(x as i32 - 1, y as i32 - 1)),
        (terrain_art::NORTH_WEST, at(x as i32 - 1, y as i32 + 1)),
    ]
    .iter()
    .filter(|(_, n)| *n == Some(kind))
    .fold(0u8, |mask, (bit, _)| mask | bit)
}

/// One generated archetype whole: the shipped scenario's field,
/// companies deployed in the generator's zones, objective ringed.
fn archetype_sheet(name: &str, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let sheet = archetype_to_sheet(name)?;
    write_sheet(&sheet, path, 1)
}

fn write_sheet(sheet: &Sheet, path: &str, scale: usize) -> Result<(), Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    out.extend(
        format!(
            "P6\n{} {}\n255\n",
            sheet.width * scale,
            sheet.height * scale
        )
        .bytes(),
    );
    for y in 0..sheet.height * scale {
        for x in 0..sheet.width * scale {
            out.extend(sheet.pixels[(y / scale) * sheet.width + x / scale]);
        }
    }
    std::fs::File::create(path)?.write_all(&out)?;
    println!("wrote {path}");
    Ok(())
}

fn archetype_to_sheet(name: &str) -> Result<Sheet, Box<dyn std::error::Error>> {
    let archetype = ARCHETYPES
        .iter()
        .find(|a| a.name == name)
        .ok_or_else(|| format!("no archetype {name}"))?;
    spec_to_sheet(&archetype.spec(7))
}

/// One generated field whole, from any spec: the asymmetry sheet
/// renders seed variants and transition specs this way.
fn spec_to_sheet(spec: &BattlefieldSpec) -> Result<Sheet, Box<dyn std::error::Error>> {
    let field = generate(spec, &TerrainTuning::default())
        .map_err(|e| format!("spec does not generate: {e:?}"))?;
    field_to_sheet(&field)
}

/// One generated field whole, already rolled: the river-courses
/// sheet renders the exact roll it inspected for its course.
fn field_to_sheet(
    field: &sim::battlefield::GeneratedBattlefield,
) -> Result<Sheet, Box<dyn std::error::Error>> {
    let terrain = &field.terrain;
    let (w, h) = terrain.dims();
    let mut sheet = Sheet {
        width: w * PX,
        height: h * PX,
        pixels: vec![[24, 20, 28]; w * PX * h * PX],
    };
    let at = |x: i32, y: i32| -> Option<Kind> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        terrain.at_tile(x, y)
    };
    let building_variants =
        terrain_art::building_variants(w, h, |x, y| terrain.at_tile(x, y) == Some(Kind::Building));
    let hall_variants =
        terrain_art::building_variants(w, h, |x, y| terrain.at_tile(x, y) == Some(Kind::StoneHall));
    for pass in 0..2 {
        // Props north first, as the game's depths stack them.
        for y in if pass == 0 {
            (0..h).collect::<Vec<_>>()
        } else {
            (0..h).rev().collect()
        } {
            for x in 0..w {
                let Some(kind) = terrain.at_tile(x, y) else {
                    continue;
                };
                let top = (h - 1 - y) * PX;
                if pass == 0 {
                    let level = terrain.height_at_tile(x, y).unwrap_or(0);
                    let south = if y > 0 {
                        terrain.height_at_tile(x, y - 1).unwrap_or(0)
                    } else {
                        level
                    };
                    let look = TileLook {
                        kind,
                        edges: [
                            at(x as i32, y as i32 + 1),
                            at(x as i32 + 1, y as i32),
                            at(x as i32, y as i32 - 1),
                            at(x as i32 - 1, y as i32),
                        ],
                        variant: terrain_art::variant(x, y),
                        level,
                        south_drop: level.saturating_sub(south),
                    };
                    sheet.blit(
                        &terrain_art::tile(look, PX as u32),
                        PX,
                        PX,
                        (x * PX) as i32,
                        top as i32,
                    );
                } else if pass == 1 && terrain_art::prop_present(kind, x, y) {
                    let same = same_mask(&at, kind, x, y);
                    let variant = match kind {
                        Kind::Building => building_variants[y * w + x],
                        Kind::StoneHall => hall_variants[y * w + x],
                        _ => u16::from(terrain_art::variant(x, y)),
                    };
                    let (pw, ph, data) = terrain_art::prop(kind, variant, same, PX as u32);
                    let prop_top = top as i32 + PX as i32 - ph as i32;
                    sheet.blit(&data, pw as usize, ph as usize, (x * PX) as i32, prop_top);
                }
            }
        }
    }
    // World metres to sheet pixels: origin is the south-west
    // corner, image row 0 is north.
    let sheet_height = sheet.height as i32;
    let px_of = |pos: glam::Vec2| -> (i32, i32) {
        let scale = PX as f32 / terrain.tile_metres();
        (
            ((pos.x - terrain.origin().x) * scale) as i32,
            sheet_height - ((pos.y - terrain.origin().y) * scale) as i32,
        )
    };
    // The objective ring, gold, as the game draws it.
    let (ox, oy) = px_of(field.objective);
    let radius = 6.0 * PX as f32 / terrain.tile_metres();
    for step in 0..720 {
        let angle = step as f32 / 720.0 * std::f32::consts::TAU;
        for thick in -1..=1 {
            let r = radius + thick as f32;
            let x = ox + (angle.cos() * r) as i32;
            let y = oy + (angle.sin() * r) as i32;
            if x >= 0 && y >= 0 && (x as usize) < sheet.width && (y as usize) < sheet.height {
                sheet.pixels[y as usize * sheet.width + x as usize] = [240, 200, 80];
            }
        }
    }
    draw_companies(&mut sheet, field);
    archetype_canopy(&mut sheet, field);
    Ok(sheet)
}

/// Every locale archetype that exists, as one contact grid
/// (two fields across, dark gutters between). Where none has
/// landed yet, the hand-painted locale field stands in, so the
/// new kinds can still be judged as places.
fn locales_sheet(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let present: Vec<&str> = LOCALE_ARCHETYPES
        .into_iter()
        .filter(|name| ARCHETYPES.iter().any(|a| a.name == *name))
        .collect();
    if present.is_empty() {
        println!("no locale archetypes yet; hand-painted locale field");
        return hand_sheet(&locale_field(), path);
    }
    let sheets: Vec<Sheet> = present
        .iter()
        .map(|name| archetype_to_sheet(name))
        .collect::<Result<_, _>>()?;
    println!("locale fields: {}", present.join(", "));
    grid_sheet(sheets, path)
}

/// Sheets in a two-column contact grid with dark gutters.
fn grid_sheet(sheets: Vec<Sheet>, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    grid_sheet_cols(sheets, path, 2)
}

/// Sheets in a contact grid of `cols` columns with dark
/// gutters; the landscape catalogue needs more columns than
/// the archetype sheets or it runs off the page.
fn grid_sheet_cols(
    sheets: Vec<Sheet>,
    path: &str,
    cols: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    let gutter = PX / 2;
    let cell_w = sheets.iter().map(|s| s.width).max().unwrap_or(0);
    let rows = sheets.len().div_ceil(cols);
    let mut heights = vec![0usize; rows];
    for (i, sheet) in sheets.iter().enumerate() {
        heights[i / cols] = heights[i / cols].max(sheet.height);
    }
    let width = cols * cell_w + (cols + 1) * gutter;
    let height = heights.iter().sum::<usize>() + (rows + 1) * gutter;
    let mut grid = Sheet {
        width,
        height,
        pixels: vec![[24, 20, 28]; width * height],
    };
    let mut row_top = gutter;
    for (row, row_height) in heights.iter().enumerate() {
        for col in 0..cols {
            let Some(sheet) = sheets.get(row * cols + col) else {
                continue;
            };
            let at_x = gutter + col * (cell_w + gutter);
            for y in 0..sheet.height {
                for x in 0..sheet.width {
                    grid.pixels[(row_top + y) * width + at_x + x] =
                        sheet.pixels[y * sheet.width + x];
                }
            }
        }
        row_top += row_height + gutter;
    }
    write_sheet(&grid, path, 1)
}

/// The asymmetry sheet: the same river spec at four seeds (the
/// river west or east, bridges top, bottom or both), a river
/// running parallel beside a ridge with forest against it, and
/// a snow transition taking one flank.
fn asymmetry_sheet(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let river = |seed: u64| BattlefieldSpec {
        seed,
        river: Some(RiverSpec::default()),
        forest_density: 0.12,
        road: true,
        ..BattlefieldSpec::default()
    };
    let specs = [
        river(7),
        river(42),
        river(1234),
        river(98765),
        BattlefieldSpec {
            seed: 7,
            river: Some(RiverSpec {
                ford: true,
                ..RiverSpec::default()
            }),
            mountain: 0.8,
            forest_density: 0.3,
            road: true,
            ..BattlefieldSpec::default()
        },
        BattlefieldSpec {
            seed: 42,
            biome: Biome::Grassland,
            transition_biome: Some(Biome::Snowfield),
            forest_density: 0.2,
            ..BattlefieldSpec::default()
        },
    ];
    let sheets: Vec<Sheet> = specs.iter().map(spec_to_sheet).collect::<Result<_, _>>()?;
    grid_sheet(sheets, path)
}

/// The river courses: pinned east–west, bend, to-forest and
/// to-lake fields, then a seed-chosen north–south (the first
/// seed whose roll the generator reports as north–south, so
/// the panel is the seed's choice and not a pin in disguise)
/// and the pinned north–south the shipped scenarios keep.
/// Companies stand in the deploy zones facing each other and
/// the objective is ringed, as on every generated sheet; the
/// panel order and each roll's reported course print, since
/// the sheet itself carries no labels.
fn river_courses_sheet(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let pinned = |course: RiverCourse, forest_density: f32| BattlefieldSpec {
        seed: 7,
        river: Some(RiverSpec {
            course,
            ..RiverSpec::default()
        }),
        forest_density,
        road: true,
        ..BattlefieldSpec::default()
    };
    let mut panels: Vec<(&str, BattlefieldSpec)> = vec![
        ("east-west (pinned)", pinned(RiverCourse::EastWest, 0.12)),
        ("bend (pinned)", pinned(RiverCourse::Bend, 0.12)),
        ("to forest (pinned)", pinned(RiverCourse::ToForest, 0.35)),
        ("to lake (pinned)", pinned(RiverCourse::ToLake, 0.12)),
    ];
    // The seed panel: search seeds for a north–south roll
    // rather than assuming a seed's course, which is the
    // generator's to change.
    let seed_spec = (0..512u64)
        .map(|seed| BattlefieldSpec {
            seed,
            river: Some(RiverSpec {
                course: RiverCourse::Seed,
                ..RiverSpec::default()
            }),
            forest_density: 0.12,
            road: true,
            ..BattlefieldSpec::default()
        })
        .find(|spec| {
            generate(spec, &TerrainTuning::default())
                .is_ok_and(|field| field.river_course == Some(RiverCourse::NorthSouth))
        })
        .ok_or("no seed in 0..512 rolled a north-south river")?;
    println!("seed panel: seed {} rolled north-south", seed_spec.seed);
    panels.push(("north-south (seed-chosen)", seed_spec));
    panels.push((
        "north-south (pinned)",
        pinned(RiverCourse::NorthSouth, 0.12),
    ));
    let mut sheets = Vec::new();
    for (label, spec) in &panels {
        let field = generate(spec, &TerrainTuning::default())
            .map_err(|e| format!("{label} does not generate: {e:?}"))?;
        println!(
            "{label}: course {:?}, deploy {:?} to {:?}, objective {:?}",
            field.river_course, field.deploy_a.center, field.deploy_b.center, field.objective
        );
        sheets.push(field_to_sheet(&field)?);
    }
    grid_sheet(sheets, path)
}

/// The catalogue name of the first block whose name carries
/// `needle`, so the combo panels ask for the lumberjack camp
/// or the wizard tower by what they are, not by a spelling
/// this sheet would have to keep in step with the catalogue.
fn block_named(needle: &str) -> Option<String> {
    BLOCKS
        .iter()
        .find(|block| block.name.to_lowercase().contains(needle))
        .map(|block| block.name.to_owned())
}

/// The landscape blocks: every catalogue piece on plain
/// ground, then the combinations a player would meet — plain
/// against walled town, the walled town with a wizard tower
/// dropped in, the original combos in their country, and one
/// village block across biomes and seeds for the rotated,
/// mirrored and re-roofed variants. Panel order and each
/// roll's placed blocks print, since the sheet carries no
/// labels. The last panel is the walled-town combo under a
/// night palette: the same pixels colour-shifted, a preview
/// of a mood and nothing more — no lighting rule, no vision
/// change, until the lighting milestone says so.
fn landscape_blocks_sheet(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let base = |seed: u64, biome: Biome| BattlefieldSpec {
        seed,
        size: (64.0, 64.0),
        biome,
        road: true,
        ..BattlefieldSpec::default()
    };
    let with_block = |mut spec: BattlefieldSpec, block: &Option<String>| {
        if let Some(name) = block {
            spec.landscape_blocks = vec![name.clone()];
        }
        spec
    };
    let mut panels: Vec<(String, BattlefieldSpec)> = Vec::new();
    // The catalogue, piece by piece on plain ground.
    for block in BLOCKS {
        let mut spec = base(7, Biome::Grassland);
        spec.road = false;
        spec.landscape_blocks = vec![block.name.to_owned()];
        panels.push((format!("catalogue: {}", block.name), spec));
    }
    let wizard = block_named("wizard");
    let lumberjack = block_named("lumberjack");
    let village = block_named("village");
    let castle = block_named("castle");
    for (what, found) in [
        ("wizard tower", &wizard),
        ("lumberjack camp", &lumberjack),
        ("walled village gate", &village),
        ("castle courtyard", &castle),
    ] {
        if found.is_none() {
            println!("landscape-blocks: no catalogue block for {what}; panel skipped");
        }
    }
    // Plain against combo: the same seed, the town and walls
    // asked for, then the tower dropped into it.
    panels.push(("plain grassland".into(), base(7, Biome::Grassland)));
    let mut walled_town = base(7, Biome::Grassland);
    walled_town.town = 0.6;
    walled_town.walls = true;
    panels.push(("walled town, no block".into(), walled_town.clone()));
    panels.push((
        "walled town + wizard tower".into(),
        with_block(walled_town, &wizard),
    ));
    // The original combos in their country.
    let mut camp = base(7, Biome::Forest);
    camp.forest_density = 0.35;
    panels.push((
        "lumberjack camp in forest".into(),
        with_block(camp, &lumberjack),
    ));
    let mut gate = base(7, Biome::Grassland);
    gate.town = 0.35;
    gate.walls = true;
    panels.push(("walled village gate".into(), with_block(gate, &village)));
    let mut courtyard = base(7, Biome::Grassland);
    courtyard.mountain = 0.3;
    panels.push(("castle courtyard".into(), with_block(courtyard, &castle)));
    // One village block across biomes and seeds: rotation,
    // mirroring and the house variants (roof, material,
    // facade, door and windows by biome, block and seed) are
    // judged here, houses against each country's ground.
    for (seed, biome) in [
        (11, Biome::Grassland),
        (23, Biome::Desert),
        (37, Biome::Snowfield),
        (53, Biome::Coast),
        (71, Biome::Marshland),
        (97, Biome::Volcanic),
    ] {
        panels.push((
            format!("village block, {} seed {seed}", biome.name()),
            with_block(base(seed, biome), &village),
        ));
    }
    // The tower at other seeds: the same piece turned and
    // mirrored by the roll.
    for seed in [11, 23, 37] {
        panels.push((
            format!("wizard tower, seed {seed}"),
            with_block(base(seed, Biome::Grassland), &wizard),
        ));
    }
    let mut sheets = Vec::new();
    let mut night = None;
    for (label, spec) in &panels {
        let field = generate(spec, &TerrainTuning::default())
            .map_err(|e| format!("{label} does not generate: {e:?}"))?;
        println!("{label}: placed {:?}", field.placed_blocks);
        let sheet = field_to_sheet(&field)?;
        if label == "walled town + wizard tower" {
            night = Some(night_palette(&sheet));
        }
        sheets.push(sheet);
    }
    if let Some(sheet) = night {
        println!(
            "night palette preview of walled town + wizard tower \
             (palette only, no lighting rules)"
        );
        sheets.push(sheet);
    }
    grid_sheet_cols(sheets, path, 4)
}

/// A sheet under a night palette: the same pixels darkened
/// and blued. A preview for later lighting work, which is
/// note and metadata for now; nothing in the fight reads it.
fn night_palette(sheet: &Sheet) -> Sheet {
    let mut night = sheet.clone();
    for pixel in &mut night.pixels {
        *pixel = [
            (u32::from(pixel[0]) * 35 / 100) as u8,
            (u32::from(pixel[1]) * 42 / 100) as u8,
            ((u32::from(pixel[2]) * 68 / 100) + 18).min(255) as u8,
        ];
    }
    night
}

/// Canopy over a generated field's companies, faded where they
/// stand, as the game draws it.
fn archetype_canopy(sheet: &mut Sheet, field: &sim::battlefield::GeneratedBattlefield) {
    let terrain = &field.terrain;
    let (w, h) = terrain.dims();
    let at = |x: i32, y: i32| -> Option<Kind> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        terrain.at_tile(x, y)
    };
    for y in 0..h {
        for x in 0..w {
            let Some(kind) = terrain.at_tile(x, y) else {
                continue;
            };
            if !matches!(kind, Kind::Forest | Kind::AncientForest)
                || !terrain_art::prop_present(kind, x, y)
            {
                continue;
            }
            let same = same_mask(&at, kind, x, y);
            let (pw, ph, data) =
                terrain_art::canopy_for(kind, terrain_art::variant(x, y), same, PX as u32);
            let top = (h - 1 - y) * PX;
            let prop_top = top as i32 + PX as i32 - ph as i32;
            let centre = terrain.tile_center(x, y);
            let nearest = [field.deploy_a.center, field.deploy_b.center]
                .iter()
                .map(|c| c.distance(centre))
                .fold(f32::INFINITY, f32::min);
            sheet.blit_alpha(
                &data,
                pw as usize,
                ph as usize,
                (x * PX) as i32,
                prop_top,
                terrain_art::canopy_alpha(nearest),
            );
        }
    }
}

/// Both companies as the shipped scenarios deploy them, in the
/// generator's zones.
fn draw_companies(sheet: &mut Sheet, field: &sim::battlefield::GeneratedBattlefield) {
    let terrain = &field.terrain;
    let sheet_height = sheet.height as i32;
    let px_of = |pos: glam::Vec2| -> (i32, i32) {
        let scale = PX as f32 / terrain.tile_metres();
        (
            ((pos.x - terrain.origin().x) * scale) as i32,
            sheet_height - ((pos.y - terrain.origin().y) * scale) as i32,
        )
    };
    for (side, zone, enemy) in [
        (Side::Blue, field.deploy_a, field.deploy_b),
        (Side::Red, field.deploy_b, field.deploy_a),
    ] {
        // The echelon rotates with the deploy axis: shields
        // toward the enemy zone, files across it, whatever
        // course the river took between them.
        let facing = (enemy.center - zone.center).normalize_or_zero();
        let facing = if facing == glam::Vec2::ZERO {
            glam::Vec2::X
        } else {
            facing
        };
        let across = glam::Vec2::new(-facing.y, facing.x);
        for (troop, count, ahead) in [
            (TroopKind::Shield, 4, 2.0),
            (TroopKind::Warrior, 8, -1.0),
            (TroopKind::Archer, 6, -4.5),
        ] {
            for i in 0..count {
                let pos = zone.center
                    + facing * ahead
                    + across * ((i as f32 - (count - 1) as f32 / 2.0) * 1.2);
                let (feet_x, feet_y) = px_of(pos);
                sheet.blit(
                    &figure::shadow(side),
                    figure::SHADOW_WIDTH as usize,
                    figure::SHADOW_HEIGHT as usize,
                    feet_x - figure::SHADOW_WIDTH as i32 / 2,
                    feet_y - figure::SHADOW_HEIGHT as i32 / 2,
                );
                sheet.blit(
                    &figure::body(Look::new(side, false, troop), Pose::Stand),
                    figure::BODY_SIZE as usize,
                    figure::BODY_SIZE as usize,
                    feet_x - figure::BODY_SIZE as i32 / 2,
                    feet_y - figure::BODY_SIZE as i32 + figure::FEET_BELOW_CENTRE as i32,
                );
            }
        }
    }
}

/// A killing ground west of the ford: joined pools of growing
/// depth, one pile where the fighting was heaviest.
fn blood_pile(sheet: &mut Sheet) {
    let blood: [((usize, usize), u8); 9] = [
        ((5, 9), 2),
        ((6, 9), 4),
        ((7, 9), 3),
        ((5, 8), 3),
        ((6, 8), 7),
        ((7, 8), 5),
        ((5, 7), 1),
        ((6, 7), 4),
        ((7, 7), 2),
    ];
    for ((x, y), bucket) in blood {
        let mut joins = [0u8; 8];
        for (slot, (dx, dy)) in joins.iter_mut().zip(terrain_art::JOIN_DIRS) {
            let near = blood
                .iter()
                .find(|((nx, ny), _)| *nx as i32 == x as i32 + dx && *ny as i32 == y as i32 + dy);
            if let Some((_, near_bucket)) = near
                && bucket.max(*near_bucket) >= terrain_art::POOL_JOIN_BUCKET
                && bucket.min(*near_bucket) >= 1
            {
                *slot = near_bucket + 1;
            }
        }
        for (diag, a, b) in [(4usize, 0usize, 1usize), (5, 1, 2), (6, 2, 3), (7, 3, 0)] {
            if joins[a] > 0 && joins[b] > 0 {
                joins[diag] = 0;
            }
        }
        let data = terrain_art::overlay(
            sim::terrain::OverlayKind::Blood,
            bucket,
            terrain_art::variant(x, y),
            joins,
            PX as u32,
        );
        sheet.blit(&data, PX, PX, (x * PX) as i32, ((H - 1 - y) * PX) as i32);
    }
}

/// Canopy over the hand-painted field's troops, faded where
/// they stand.
fn field_canopy(sheet: &mut Sheet, tiles: &[Kind], troops: &[(Side, TroopKind, usize, usize)]) {
    let at = |x: i32, y: i32| -> Option<Kind> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < W && y < H).then(|| tiles[y * W + x])
    };
    for y in 0..H {
        for x in 0..W {
            let kind = tiles[y * W + x];
            if !matches!(kind, Kind::Forest | Kind::AncientForest)
                || !terrain_art::prop_present(kind, x, y)
            {
                continue;
            }
            let same = same_mask(&at, kind, x, y);
            let (w, h, data) =
                terrain_art::canopy_for(kind, terrain_art::variant(x, y), same, PX as u32);
            let top = (H - 1 - y) * PX;
            let prop_top = top as i32 + PX as i32 - h as i32;
            // Tiles are 2 m: the fade measures metres.
            let nearest = troops
                .iter()
                .map(|(_, _, tx, ty)| {
                    let (dx, dy) = (*tx as f32 - x as f32, *ty as f32 - y as f32);
                    (dx * dx + dy * dy).sqrt() * 2.0
                })
                .fold(f32::INFINITY, f32::min);
            sheet.blit_alpha(
                &data,
                w as usize,
                h as usize,
                (x * PX) as i32,
                prop_top,
                terrain_art::canopy_alpha(nearest),
            );
        }
    }
}

/// Troops on the grounds that used to swallow them.
const TROOPS: [(Side, TroopKind, usize, usize); 14] = [
    (Side::Blue, TroopKind::Shield, 8, 8),
    (Side::Red, TroopKind::Shield, 13, 8),
    (Side::Blue, TroopKind::Archer, 3, 12),
    (Side::Red, TroopKind::Archer, 15, 13),
    (Side::Blue, TroopKind::Warrior, 5, 5),
    (Side::Red, TroopKind::Warrior, 10, 3),
    (Side::Blue, TroopKind::Warrior, 20, 3),
    (Side::Red, TroopKind::Warrior, 2, 2),
    (Side::Blue, TroopKind::Archer, 7, 10),
    (Side::Red, TroopKind::Shield, 17, 10),
    // A fight inside the north-west wood, under the canopy.
    (Side::Blue, TroopKind::Warrior, 2, 12),
    (Side::Blue, TroopKind::Shield, 3, 13),
    (Side::Red, TroopKind::Warrior, 4, 12),
    (Side::Red, TroopKind::Archer, 3, 11),
];

/// The sheet's troops at their feet, shadows first.
fn draw_troops(sheet: &mut Sheet) {
    for (side, troop, x, y) in TROOPS {
        let feet_x = (x * PX + PX / 2) as i32;
        let feet_y = ((H - 1 - y) * PX + PX - 6) as i32;
        sheet.blit(
            &figure::shadow(side),
            figure::SHADOW_WIDTH as usize,
            figure::SHADOW_HEIGHT as usize,
            feet_x - figure::SHADOW_WIDTH as i32 / 2,
            feet_y - figure::SHADOW_HEIGHT as i32 / 2,
        );
        sheet.blit(
            &figure::body(Look::new(side, false, troop), Pose::Stand),
            figure::BODY_SIZE as usize,
            figure::BODY_SIZE as usize,
            feet_x - figure::BODY_SIZE as i32 / 2,
            feet_y - figure::BODY_SIZE as i32 + figure::FEET_BELOW_CENTRE as i32,
        );
    }
}

/// A hand-painted field for the sheet: tiles, size, heights and
/// the troops standing on it to be read against.
struct HandField {
    tiles: Vec<Kind>,
    w: usize,
    h: usize,
    heights: Vec<i8>,
    troops: Vec<(Side, TroopKind, usize, usize)>,
}

impl HandField {
    fn new(w: usize, h: usize, base: Kind) -> HandField {
        HandField {
            tiles: vec![base; w * h],
            w,
            h,
            heights: vec![0; w * h],
            troops: Vec::new(),
        }
    }

    fn set(&mut self, x: usize, y: usize, kind: Kind) {
        if x < self.w && y < self.h {
            self.tiles[y * self.w + x] = kind;
        }
    }

    fn rect(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, kind: Kind) {
        for y in y0..y1.min(self.h) {
            for x in x0..x1.min(self.w) {
                self.set(x, y, kind);
            }
        }
    }

    fn height(&mut self, x: usize, y: usize, level: i8) {
        if x < self.w && y < self.h {
            self.heights[y * self.w + x] = level;
        }
    }
}

/// Every locale kind as a place, panel by panel: beach, snow
/// pass, marsh, lava flow, ruin, ancient wood, stone hall, and
/// the old grass-and-town ground for scale. Troops on each.
fn locale_field() -> HandField {
    let mut f = HandField::new(32, 14, Kind::Grass);
    // Beach (north-west): deep, shallow, wet sand, dry sand.
    f.rect(0, 7, 2, 14, Kind::Deep);
    f.rect(2, 7, 3, 14, Kind::Shallow);
    f.rect(3, 7, 8, 14, Kind::Sand);
    // Snow pass: snowfield under a rock ridge.
    f.rect(8, 7, 16, 14, Kind::Snow);
    f.rect(8, 13, 16, 14, Kind::Rock);
    f.rect(15, 7, 16, 14, Kind::Rock);
    for x in 8..16 {
        f.height(x, 13, 2);
        f.height(x, 12, 1);
    }
    // Marsh crossing: pools and mud in the reeds.
    f.rect(16, 7, 24, 14, Kind::Marsh);
    f.rect(18, 9, 21, 11, Kind::Shallow);
    f.rect(16, 7, 19, 9, Kind::Mud);
    f.set(22, 12, Kind::Shallow);
    // Lava flow between rock banks.
    f.rect(24, 7, 32, 14, Kind::Lava);
    f.rect(24, 13, 32, 14, Kind::Rock);
    f.rect(28, 7, 32, 9, Kind::Rock);
    f.set(26, 10, Kind::Rock);
    // Ruin in the grass, a road through it.
    f.rect(0, 0, 8, 7, Kind::Ruin);
    f.rect(0, 0, 8, 1, Kind::Road);
    for (x, y) in [(1, 5), (6, 2), (3, 3)] {
        f.set(x, y, Kind::Grass);
    }
    // Ancient wood, common forest at its southern edge.
    f.rect(8, 0, 16, 7, Kind::AncientForest);
    f.rect(8, 0, 16, 2, Kind::Forest);
    f.set(12, 4, Kind::Grass);
    // Stone hall over its town ground.
    f.rect(16, 0, 24, 7, Kind::Town);
    f.rect(17, 3, 23, 7, Kind::StoneHall);
    f.rect(16, 0, 24, 1, Kind::Road);
    // The old ground, for scale.
    f.rect(24, 0, 32, 7, Kind::Grass);
    f.rect(24, 4, 28, 7, Kind::Forest);
    f.rect(29, 1, 32, 4, Kind::Town);
    f.set(30, 2, Kind::Building);
    f.troops = vec![
        (Side::Blue, TroopKind::Shield, 4, 10),
        (Side::Red, TroopKind::Warrior, 6, 8),
        (Side::Blue, TroopKind::Warrior, 11, 10),
        (Side::Red, TroopKind::Archer, 13, 8),
        (Side::Blue, TroopKind::Shield, 19, 12),
        (Side::Red, TroopKind::Warrior, 22, 9),
        (Side::Blue, TroopKind::Archer, 25, 8),
        (Side::Red, TroopKind::Shield, 30, 11),
        (Side::Blue, TroopKind::Warrior, 3, 4),
        (Side::Red, TroopKind::Shield, 6, 5),
        (Side::Blue, TroopKind::Warrior, 11, 4),
        (Side::Red, TroopKind::Archer, 14, 5),
        (Side::Blue, TroopKind::Shield, 19, 1),
        (Side::Red, TroopKind::Warrior, 21, 2),
        (Side::Blue, TroopKind::Warrior, 26, 2),
        (Side::Red, TroopKind::Shield, 30, 5),
    ];
    f
}

/// Demon-volcanic country: a black stone-hall fortress over a
/// lava flow, obsidian rock and broken ruin at its feet. The
/// dark end of the locale set, judged as one place.
fn demon_field() -> HandField {
    let mut f = HandField::new(28, 16, Kind::Rock);
    // Scorched ruin apron before the fortress.
    f.rect(0, 6, 28, 11, Kind::Ruin);
    // The fortress: a great hall between two lesser halls (each
    // within the packed-variant span), a high wall with a gate.
    f.rect(11, 12, 18, 16, Kind::StoneHall);
    f.rect(5, 12, 10, 15, Kind::StoneHall);
    f.rect(19, 12, 24, 15, Kind::StoneHall);
    for x in 7..22 {
        if x != 14 {
            f.set(x, 10, Kind::HighWall);
        } else {
            f.set(x, 10, Kind::StoneHall);
        }
        f.height(x, 11, 1);
    }
    for y in 12..16 {
        for x in 5..24 {
            f.height(x, y, 1);
        }
    }
    // Ruined wings and obsidian crags flanking it.
    f.rect(0, 11, 5, 16, Kind::Ruin);
    f.rect(24, 11, 28, 16, Kind::Ruin);
    f.set(2, 14, Kind::Lava);
    f.set(25, 13, Kind::Lava);
    f.rect(0, 0, 6, 6, Kind::Rock);
    f.rect(22, 0, 28, 6, Kind::Rock);
    for y in 0..6 {
        for x in [0, 1, 26, 27] {
            f.height(x, y, 2);
        }
    }
    // The lava flow across the south, a rock causeway over it.
    f.rect(4, 2, 24, 6, Kind::Lava);
    f.rect(6, 0, 22, 2, Kind::Lava);
    f.rect(13, 0, 16, 6, Kind::Rock);
    f.set(9, 4, Kind::Ruin);
    f.set(19, 3, Kind::Ruin);
    f.troops = vec![
        (Side::Blue, TroopKind::Shield, 14, 7),
        (Side::Blue, TroopKind::Warrior, 12, 8),
        (Side::Blue, TroopKind::Warrior, 16, 8),
        (Side::Blue, TroopKind::Archer, 14, 1),
        (Side::Red, TroopKind::Shield, 14, 9),
        (Side::Red, TroopKind::Warrior, 11, 9),
        (Side::Red, TroopKind::Warrior, 17, 9),
        (Side::Red, TroopKind::Archer, 20, 12),
    ];
    f
}

/// Paint a hand field in the game's own order: ground, props,
/// troops, canopy over them.
fn hand_sheet(field: &HandField, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = (field.w, field.h);
    let mut sheet = Sheet {
        width: w * PX,
        height: h * PX,
        pixels: vec![[24, 20, 28]; w * PX * h * PX],
    };
    let at = |x: i32, y: i32| -> Option<Kind> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < w && y < h).then(|| field.tiles[y * w + x])
    };
    let building_variants =
        terrain_art::building_variants(w, h, |x, y| field.tiles[y * w + x] == Kind::Building);
    let hall_variants =
        terrain_art::building_variants(w, h, |x, y| field.tiles[y * w + x] == Kind::StoneHall);
    for pass in 0..2 {
        for y in if pass == 0 {
            (0..h).collect::<Vec<_>>()
        } else {
            (0..h).rev().collect()
        } {
            for x in 0..w {
                let kind = field.tiles[y * w + x];
                let top = (h - 1 - y) * PX;
                if pass == 0 {
                    let look = TileLook {
                        kind,
                        edges: [
                            at(x as i32, y as i32 + 1),
                            at(x as i32 + 1, y as i32),
                            at(x as i32, y as i32 - 1),
                            at(x as i32 - 1, y as i32),
                        ],
                        variant: terrain_art::variant(x, y),
                        level: field.heights[y * w + x],
                        south_drop: field.heights[y * w + x]
                            - if y > 0 {
                                field.heights[(y - 1) * w + x]
                            } else {
                                field.heights[y * w + x]
                            },
                    };
                    sheet.blit(
                        &terrain_art::tile(look, PX as u32),
                        PX,
                        PX,
                        (x * PX) as i32,
                        top as i32,
                    );
                } else if terrain_art::prop_present(kind, x, y) {
                    let same = same_mask(&at, kind, x, y);
                    let variant = match kind {
                        Kind::Building => building_variants[y * w + x],
                        Kind::StoneHall => hall_variants[y * w + x],
                        _ => u16::from(terrain_art::variant(x, y)),
                    };
                    let (pw, ph, data) = terrain_art::prop(kind, variant, same, PX as u32);
                    let prop_top = top as i32 + PX as i32 - ph as i32;
                    sheet.blit(&data, pw as usize, ph as usize, (x * PX) as i32, prop_top);
                }
            }
        }
    }
    for &(side, troop, x, y) in &field.troops {
        let feet_x = (x * PX + PX / 2) as i32;
        let feet_y = ((h - 1 - y) * PX + PX - 6) as i32;
        sheet.blit(
            &figure::shadow(side),
            figure::SHADOW_WIDTH as usize,
            figure::SHADOW_HEIGHT as usize,
            feet_x - figure::SHADOW_WIDTH as i32 / 2,
            feet_y - figure::SHADOW_HEIGHT as i32 / 2,
        );
        sheet.blit(
            &figure::body(Look::new(side, false, troop), Pose::Stand),
            figure::BODY_SIZE as usize,
            figure::BODY_SIZE as usize,
            feet_x - figure::BODY_SIZE as i32 / 2,
            feet_y - figure::BODY_SIZE as i32 + figure::FEET_BELOW_CENTRE as i32,
        );
    }
    for y in 0..h {
        for x in 0..w {
            let kind = field.tiles[y * w + x];
            if !matches!(kind, Kind::Forest | Kind::AncientForest)
                || !terrain_art::prop_present(kind, x, y)
            {
                continue;
            }
            let same = same_mask(&at, kind, x, y);
            let (pw, ph, data) =
                terrain_art::canopy_for(kind, terrain_art::variant(x, y), same, PX as u32);
            let top = (h - 1 - y) * PX;
            let prop_top = top as i32 + PX as i32 - ph as i32;
            let nearest = field
                .troops
                .iter()
                .map(|(_, _, tx, ty)| {
                    let (dx, dy) = (*tx as f32 - x as f32, *ty as f32 - y as f32);
                    (dx * dx + dy * dy).sqrt() * 2.0
                })
                .fold(f32::INFINITY, f32::min);
            sheet.blit_alpha(
                &data,
                pw as usize,
                ph as usize,
                (x * PX) as i32,
                prop_top,
                terrain_art::canopy_alpha(nearest),
            );
        }
    }
    write_sheet(&sheet, path, SCALE)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if let Some(name) = &first
        && ARCHETYPES.iter().any(|a| a.name == name)
    {
        let path = args.next().unwrap_or_else(|| format!("{name}.ppm"));
        return archetype_sheet(name, &path);
    }
    // Locale sheets by name, guarded by the archetype lookup
    // above: a locale archetype renders its generated field the
    // moment it exists; until then the hand-painted field of
    // that place stands in.
    match first.as_deref() {
        Some("landscape-blocks") => {
            let path = args.next().unwrap_or_else(|| "landscape-blocks.ppm".into());
            return landscape_blocks_sheet(&path);
        }
        Some("river-courses") => {
            let path = args.next().unwrap_or_else(|| "river-courses.ppm".into());
            return river_courses_sheet(&path);
        }
        Some("asymmetry") => {
            let path = args.next().unwrap_or_else(|| "asymmetry.ppm".into());
            return asymmetry_sheet(&path);
        }
        Some("locales") => {
            let path = args.next().unwrap_or_else(|| "locales.ppm".into());
            return locales_sheet(&path);
        }
        Some("locale-field") => {
            let path = args.next().unwrap_or_else(|| "locale-field.ppm".into());
            return hand_sheet(&locale_field(), &path);
        }
        Some("demon_volcanic") => {
            let path = args.next().unwrap_or_else(|| "demon_volcanic.ppm".into());
            return hand_sheet(&demon_field(), &path);
        }
        _ => {}
    }
    let path = first.unwrap_or_else(|| "terrain-sheet.ppm".into());
    let (tiles, heights) = field();
    let mut sheet = Sheet {
        width: W * PX,
        height: H * PX,
        pixels: vec![[24, 20, 28]; W * PX * H * PX],
    };
    let at = |x: i32, y: i32| -> Option<Kind> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        (x < W && y < H).then(|| tiles[y * W + x])
    };
    let building_variants =
        terrain_art::building_variants(W, H, |x, y| tiles[y * W + x] == Kind::Building);
    // Ground first, then props, then blood, then troops, then
    // canopy over them: the game's own order.
    for pass in 0..2 {
        for y in if pass == 0 {
            (0..H).collect::<Vec<_>>()
        } else {
            (0..H).rev().collect()
        } {
            for x in 0..W {
                let kind = tiles[y * W + x];
                // Image row 0 is north; grid y grows north.
                let top = (H - 1 - y) * PX;
                if pass == 0 {
                    let look = TileLook {
                        kind,
                        edges: [
                            at(x as i32, y as i32 + 1),
                            at(x as i32 + 1, y as i32),
                            at(x as i32, y as i32 - 1),
                            at(x as i32 - 1, y as i32),
                        ],
                        variant: terrain_art::variant(x, y),
                        level: heights[y * W + x],
                        south_drop: heights[y * W + x]
                            - if y > 0 {
                                heights[(y - 1) * W + x]
                            } else {
                                heights[y * W + x]
                            },
                    };
                    sheet.blit(
                        &terrain_art::tile(look, PX as u32),
                        PX,
                        PX,
                        (x * PX) as i32,
                        top as i32,
                    );
                } else if terrain_art::prop_present(kind, x, y) {
                    let same = same_mask(&at, kind, x, y);
                    let variant = if kind == Kind::Building {
                        building_variants[y * W + x]
                    } else {
                        u16::from(terrain_art::variant(x, y))
                    };
                    let (w, h, data) = terrain_art::prop(kind, variant, same, PX as u32);
                    // Anchored at the tile's foot, growing north.
                    let prop_top = top as i32 + PX as i32 - h as i32;
                    sheet.blit(&data, w as usize, h as usize, (x * PX) as i32, prop_top);
                }
            }
        }
    }
    blood_pile(&mut sheet);
    draw_troops(&mut sheet);
    field_canopy(&mut sheet, &tiles, &TROOPS);
    write_sheet(&sheet, &path, SCALE)
}
