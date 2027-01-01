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
//! The sandbox `--shot` camera sits on the player's squad, so
//! this sheet is the whole-field picture Mitchell judges the
//! archetypes by; the sandbox shot is the in-game view.

use std::io::Write;

use sim::battlefield::{ARCHETYPES, generate};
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
    for (x, y) in [(19, 4), (21, 4), (23, 4), (19, 1), (22, 1), (20, 2)] {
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

struct Sheet {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>,
}

impl Sheet {
    fn blit(&mut self, data: &[u8], w: usize, h: usize, at_x: i32, at_y: i32) {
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
                let a = u32::from(pixel[3]);
                self.pixels[sy * self.width + sx] = [0, 1, 2].map(|c| {
                    ((u32::from(pixel[c]) * a + u32::from(under[c]) * (255 - a)) / 255) as u8
                });
            }
        }
    }
}

/// One generated archetype whole: the shipped scenario's field,
/// companies deployed in the generator's zones, objective ringed.
fn archetype_sheet(name: &str, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let archetype = ARCHETYPES
        .iter()
        .find(|a| a.name == name)
        .ok_or_else(|| format!("no archetype {name}"))?;
    let field = generate(&archetype.spec(7), &TerrainTuning::default())
        .map_err(|e| format!("{name} does not generate: {e:?}"))?;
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
    for pass in 0..2 {
        for y in 0..h {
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
                } else if terrain_art::prop_present(kind, x, y) {
                    let same = [
                        (terrain_art::NORTH, at(x as i32, y as i32 + 1)),
                        (terrain_art::EAST, at(x as i32 + 1, y as i32)),
                        (terrain_art::SOUTH, at(x as i32, y as i32 - 1)),
                        (terrain_art::WEST, at(x as i32 - 1, y as i32)),
                    ]
                    .iter()
                    .filter(|(_, n)| *n == Some(kind))
                    .fold(0u8, |mask, (bit, _)| mask | bit);
                    let (pw, ph, data) =
                        terrain_art::prop(kind, terrain_art::variant(x, y), same, PX as u32);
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
    draw_companies(&mut sheet, &field);
    let mut out = Vec::new();
    out.extend(format!("P6\n{} {}\n255\n", sheet.width, sheet.height).bytes());
    for pixel in &sheet.pixels {
        out.extend(pixel);
    }
    std::fs::File::create(path)?.write_all(&out)?;
    println!("wrote {path}");
    Ok(())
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
    for (side, zone) in [(Side::Blue, field.deploy_a), (Side::Red, field.deploy_b)] {
        let front = if zone.center.x <= 0.0 { 1.0 } else { -1.0 };
        for (troop, count, ahead) in [
            (TroopKind::Shield, 4, 2.0),
            (TroopKind::Warrior, 8, -1.0),
            (TroopKind::Archer, 6, -4.5),
        ] {
            for i in 0..count {
                let pos = zone.center
                    + glam::Vec2::new(front * ahead, (i as f32 - (count - 1) as f32 / 2.0) * 1.2);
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if let Some(name) = &first
        && ARCHETYPES.iter().any(|a| a.name == name)
    {
        let path = args.next().unwrap_or_else(|| format!("{name}.ppm"));
        return archetype_sheet(name, &path);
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
    // Ground first, then props, then troops: the game's own order.
    for pass in 0..2 {
        for y in 0..H {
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
                    let same = [
                        (terrain_art::NORTH, at(x as i32, y as i32 + 1)),
                        (terrain_art::EAST, at(x as i32 + 1, y as i32)),
                        (terrain_art::SOUTH, at(x as i32, y as i32 - 1)),
                        (terrain_art::WEST, at(x as i32 - 1, y as i32)),
                    ]
                    .iter()
                    .filter(|(_, n)| *n == Some(kind))
                    .fold(0u8, |mask, (bit, _)| mask | bit);
                    let (w, h, data) =
                        terrain_art::prop(kind, terrain_art::variant(x, y), same, PX as u32);
                    // Anchored at the tile's foot, growing north.
                    let prop_top = top as i32 + PX as i32 - h as i32;
                    sheet.blit(&data, w as usize, h as usize, (x * PX) as i32, prop_top);
                }
            }
        }
    }
    // Troops on the grounds that used to swallow them.
    let troops = [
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
    ];
    for (side, troop, x, y) in troops {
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
    let mut out = Vec::new();
    out.extend(
        format!(
            "P6\n{} {}\n255\n",
            sheet.width * SCALE,
            sheet.height * SCALE
        )
        .bytes(),
    );
    for y in 0..sheet.height * SCALE {
        for x in 0..sheet.width * SCALE {
            out.extend(sheet.pixels[(y / SCALE) * sheet.width + x / SCALE]);
        }
    }
    std::fs::File::create(&path)?.write_all(&out)?;
    println!("wrote {path}");
    Ok(())
}
