//! The ground under the fight (M8 part 6): one sprite per terrain
//! tile and one per prop, painted by `terrain_art` from the sim's
//! own grid. The view never invents ground the sim does not have —
//! a tile is drawn because `World::terrain` holds it, with the
//! neighbours the grid gives it, so transitions and wall lines land
//! where the rules put them. The sparse dynamic overlay — blood,
//! churned ground, placed bridge decks — respawns on its own
//! revision, so a hurt redraws a few tiles, not the field. Flat
//! fights (no terrain) keep the grass they have always had, spawn
//! none of this, and carry no blood state at all.

use bevy::prelude::*;
use sim::terrain::{OverlayKind, Terrain, TerrainKind};

use super::sprites::{Art, Ground, Picture};
use super::{Zoom, snapped, to_pixels};
use crate::SimState;
use crate::figure::PIXELS_PER_METRE;
use crate::terrain_art::{self, TileLook};

/// A ground or prop sprite of the current battlefield.
#[derive(Component)]
pub(crate) struct TerrainPiece;

/// A dynamic overlay sprite: blood, churned ground, a placed
/// deck. Respawned on the overlay revision alone, so a hurt
/// never respawns the whole field.
#[derive(Component)]
pub(crate) struct OverlayPiece;

/// Which battlefield is on screen: the painted grid by
/// fingerprint, and the sparse overlay by (fingerprint,
/// revision), so tiles respawn only when the ground itself
/// changes — a new scenario, not a new step — and overlay
/// pieces only when the deforming state moves.
#[derive(Resource, Default)]
pub(crate) struct ShownTerrain {
    base: Option<u64>,
    overlay: Option<(u64, u64)>,
}

/// Depths: tiles over the surround grass (-900) and under every
/// shadow (-500); overlay just over the tiles (churned, then a
/// placed deck, then blood over both); props over the tiles and
/// the ring (-450), under every body, so a tree or a house
/// never hides a fighter.
const TILE_Z: f32 = -880.0;
const CHURNED_Z: f32 = -870.0;
const DECK_Z: f32 = -865.0;
const BLOOD_Z: f32 = -860.0;
const PROP_Z: f32 = -400.0;

fn fingerprint(terrain: &Terrain) -> u64 {
    // FNV over everything the picture depends on.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |byte: u8| {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    let (width, height) = terrain.dims();
    for value in [
        terrain.tile_metres().to_bits(),
        width as u32,
        height as u32,
        terrain.origin().x.to_bits(),
        terrain.origin().y.to_bits(),
    ] {
        for byte in value.to_le_bytes() {
            mix(byte);
        }
    }
    for kind in terrain.tiles() {
        mix(TerrainKind::ALL.iter().position(|k| k == kind).unwrap_or(0) as u8);
    }
    for level in terrain.heights() {
        mix(level.cast_unsigned());
    }
    hash
}

/// Keeps the drawn ground the sim's ground: respawns tiles and
/// props when the battlefield changes, overlay pieces when the
/// deforming state moves, clears both for a flat fight, and
/// darkens the surround where the fight is underground.
pub(crate) fn sync(
    sim: Res<SimState>,
    (zoom, mut shown): (Res<Zoom>, ResMut<ShownTerrain>),
    mut commands: Commands,
    (mut art, mut images): (ResMut<Art>, ResMut<Assets<Image>>),
    pieces: Query<Entity, With<TerrainPiece>>,
    overlay_pieces: Query<Entity, With<OverlayPiece>>,
    mut surround: Query<&mut Sprite, With<Ground>>,
) {
    let wanted = sim.world.terrain.as_ref().map(fingerprint);
    let wanted_overlay = sim
        .world
        .terrain
        .as_ref()
        .map(|terrain| (fingerprint(terrain), terrain.overlay_revision()));
    if wanted == shown.base && wanted_overlay == shown.overlay {
        return;
    }
    if wanted != shown.base {
        shown.base = wanted;
        for entity in &pieces {
            commands.entity(entity).despawn();
        }
        match &sim.world.terrain {
            None => {
                for mut sprite in &mut surround {
                    sprite.color = Color::WHITE;
                }
            }
            Some(terrain) => {
                // Underground, the grass beyond the cavern is not grass.
                let underground = terrain
                    .tiles()
                    .iter()
                    .any(|kind| matches!(kind, TerrainKind::CavernFloor | TerrainKind::CavernWall));
                for mut sprite in &mut surround {
                    sprite.color = if underground {
                        Color::srgb(0.13, 0.12, 0.18)
                    } else {
                        Color::WHITE
                    };
                }
                spawn_tiles(terrain, *zoom, &mut commands, &mut art, &mut images);
            }
        }
    }
    if wanted_overlay != shown.overlay {
        shown.overlay = wanted_overlay;
        for entity in &overlay_pieces {
            commands.entity(entity).despawn();
        }
        if let Some(terrain) = &sim.world.terrain {
            spawn_overlay(terrain, *zoom, &mut commands, &mut art, &mut images);
        }
    }
}

/// The sparse deforming state as sprites: one per overlay entry,
/// sized to its tile. Entries are sorted in the sim, so spawn
/// order — and therefore draw order at equal depth — is stable.
fn spawn_overlay(
    terrain: &Terrain,
    zoom: Zoom,
    commands: &mut Commands,
    art: &mut Art,
    images: &mut Assets<Image>,
) {
    let (width, _) = terrain.dims();
    if width == 0 {
        return;
    }
    let side_px = terrain.tile_metres() * PIXELS_PER_METRE;
    let painted = side_px.round().clamp(8.0, 160.0) as u16;
    for entry in terrain.overlays() {
        let (x, y) = ((entry.tile as usize) % width, (entry.tile as usize) / width);
        let bucket = if entry.kind == OverlayKind::Bridge {
            0
        } else {
            terrain_art::overlay_bucket(entry.strength)
        };
        let picture = Picture::Overlay(entry.kind, bucket, terrain_art::variant(x, y), painted);
        let mut sprite = Sprite::from_image(art.get(picture, images));
        sprite.custom_size = Some(Vec2::splat(side_px));
        let centre = snapped(to_pixels(terrain.tile_center(x, y)), zoom);
        let depth = match entry.kind {
            OverlayKind::Churned => CHURNED_Z,
            OverlayKind::Bridge => DECK_Z,
            OverlayKind::Blood => BLOOD_Z,
        };
        commands.spawn((
            OverlayPiece,
            sprite,
            Transform::from_translation(centre.extend(depth + y as f32 * 0.001)),
        ));
    }
}

fn spawn_tiles(
    terrain: &Terrain,
    zoom: Zoom,
    commands: &mut Commands,
    art: &mut Art,
    images: &mut Assets<Image>,
) {
    let (width, height) = terrain.dims();
    let metres = terrain.tile_metres();
    let side_px = metres * PIXELS_PER_METRE;
    // Painted at the tile's own pixel size where that is sane, so
    // art pixels stay square; the sprite is sized in metres either
    // way, so the ground is exact even if the texture is not.
    let painted = side_px.round().clamp(8.0, 160.0) as u16;
    for y in 0..height {
        for x in 0..width {
            let Some(kind) = terrain.at_tile(x, y) else {
                continue;
            };
            let at = |dx: i32, dy: i32| {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                let (nx, ny) = (usize::try_from(nx).ok()?, usize::try_from(ny).ok()?);
                terrain.at_tile(nx, ny)
            };
            let edges = [at(0, 1), at(1, 0), at(0, -1), at(-1, 0)];
            let level = terrain.height_at_tile(x, y).unwrap_or(0);
            let south = if y > 0 {
                terrain.height_at_tile(x, y - 1).unwrap_or(0)
            } else {
                level
            };
            let look = TileLook {
                kind,
                edges,
                variant: terrain_art::variant(x, y),
                level,
                south_drop: level.saturating_sub(south),
            };
            let centre = snapped(to_pixels(terrain.tile_center(x, y)), zoom);
            let mut tile_sprite = Sprite::from_image(art.get(Picture::Tile(look, painted), images));
            tile_sprite.custom_size = Some(Vec2::splat(side_px));
            commands.spawn((
                TerrainPiece,
                tile_sprite,
                Transform::from_translation(centre.extend(TILE_Z + y as f32 * 0.001)),
            ));
            if !terrain_art::prop_present(kind, x, y) {
                continue;
            }
            let same = [
                (terrain_art::NORTH, edges[0]),
                (terrain_art::EAST, edges[1]),
                (terrain_art::SOUTH, edges[2]),
                (terrain_art::WEST, edges[3]),
            ]
            .iter()
            .filter(|(_, neighbour)| *neighbour == Some(kind))
            .fold(0u8, |mask, (bit, _)| mask | bit);
            let picture = Picture::Prop(kind, look.variant, same, painted);
            let (prop_w, prop_h) = picture.prop_size();
            let mut prop_sprite = Sprite::from_image(art.get(picture, images));
            prop_sprite.custom_size = Some(Vec2::new(
                side_px * prop_w as f32 / f32::from(painted),
                side_px * prop_h as f32 / f32::from(painted),
            ));
            // Anchored at the tile's foot: a tall prop grows north
            // over its own tile, never south over the next.
            let foot = centre.y - side_px / 2.0;
            let prop_centre = Vec2::new(
                centre.x,
                foot + side_px * prop_h as f32 / f32::from(painted) / 2.0,
            );
            commands.spawn((
                TerrainPiece,
                prop_sprite,
                Transform::from_translation(
                    prop_centre.extend(PROP_Z + (height - y) as f32 * 0.001),
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use sim::driver::Driver;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;
    use sim::world::World;

    use super::*;
    use crate::draw::Art as ArtResource;

    fn sim_with(terrain: Option<Terrain>) -> SimState {
        let scenario = by_name("duel").expect("duel");
        let mut world = World::new(&scenario, Tuning::default(), 7);
        let driver = Driver::new(&world, 7);
        world.terrain = terrain;
        SimState {
            world,
            driver,
            events: Vec::new(),
        }
    }

    fn pieces(world: &mut bevy::prelude::World) -> usize {
        world.query::<&TerrainPiece>().iter(world).count()
    }

    fn overlay_pieces(world: &mut bevy::prelude::World) -> usize {
        world.query::<&OverlayPiece>().iter(world).count()
    }

    #[test]
    fn tiles_and_props_follow_the_sim_grid_and_clear_for_flat() {
        let mut world = bevy::prelude::World::new();
        world.init_resource::<ArtResource>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<ShownTerrain>();
        world.insert_resource(Zoom::default());

        // Flat: no terrain sprites, as before M8.
        world.insert_resource(sim_with(None));
        world.run_system_once(sync).expect("sync flat");
        assert_eq!(pieces(&mut world), 0);

        // A small painted field: river, bridge, forest, wall, house.
        let kinds = vec![
            TerrainKind::Grass,
            TerrainKind::Deep,
            TerrainKind::Bridge,
            TerrainKind::Forest,
            TerrainKind::LowWall,
            TerrainKind::LowWall,
            TerrainKind::Building,
            TerrainKind::CavernFloor,
        ];
        let terrain = Terrain::from_tiles(2.0, 4, 2, kinds, vec![0; 8]).expect("terrain");
        world.insert_resource(sim_with(Some(terrain)));
        world.run_system_once(sync).expect("sync terrain");
        // Eight tiles, and props on at least the bridge, walls and
        // house, which always stand.
        let drawn = pieces(&mut world);
        assert!(drawn >= 8 + 4, "only {drawn} terrain sprites");
        // Syncing the same ground again respawns nothing.
        world.run_system_once(sync).expect("sync again");
        assert_eq!(pieces(&mut world), drawn);

        assert_eq!(overlay_pieces(&mut world), 0, "no deforming yet");

        // Blood and a placed deck appear as overlay sprites, and
        // the painted ground is not respawned for them.
        let base_entities: Vec<Entity> = world
            .query_filtered::<Entity, With<TerrainPiece>>()
            .iter(&world)
            .collect();
        let mut deformed = Terrain::from_tiles(
            2.0,
            4,
            2,
            vec![
                TerrainKind::Grass,
                TerrainKind::Deep,
                TerrainKind::Bridge,
                TerrainKind::Forest,
                TerrainKind::LowWall,
                TerrainKind::LowWall,
                TerrainKind::Building,
                TerrainKind::CavernFloor,
            ],
            vec![0; 8],
        )
        .expect("terrain");
        deformed.splat_blood(deformed.tile_center(0, 0), 160);
        assert!(deformed.place_bridge(
            deformed.tile_center(1, 0),
            &sim::tuning::TerrainTuning::default()
        ));
        let entries = deformed.overlays().len();
        assert!(entries >= 2);
        world.insert_resource(sim_with(Some(deformed)));
        world.run_system_once(sync).expect("sync overlay");
        assert_eq!(overlay_pieces(&mut world), entries);
        let after: Vec<Entity> = world
            .query_filtered::<Entity, With<TerrainPiece>>()
            .iter(&world)
            .collect();
        assert_eq!(after, base_entities, "overlay change respawned the field");

        // Back to flat: ground and overlay both clear.
        world.insert_resource(sim_with(None));
        world.run_system_once(sync).expect("sync flat again");
        assert_eq!(pieces(&mut world), 0);
        assert_eq!(overlay_pieces(&mut world), 0);
    }
}
