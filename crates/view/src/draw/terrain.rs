//! The ground under the fight (M8 part 6): one sprite per terrain
//! tile and one per prop, painted by `terrain_art` from the sim's
//! own grid. The view never invents ground the sim does not have —
//! a tile is drawn because `World::terrain` holds it, with the
//! neighbours the grid gives it, so transitions and wall lines land
//! where the rules put them. The sparse dynamic overlay — blood,
//! churned ground, placed bridge decks — is keyed by (tile,
//! kind) and diffed on its own revision, so a hurt spawns,
//! despawns or repaints only the tiles that changed, not the
//! whole layer. Flat
//! fights (no terrain) keep the grass they have always had, spawn
//! none of this, and carry no blood state at all.

use std::collections::BTreeMap;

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
/// deck, keyed by the (tile, kind) it draws and carrying the
/// picture bucket it was painted at, so an overlay revision
/// diffs against what is on screen instead of respawning the
/// whole layer for one hurt.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) struct OverlayPiece {
    tile: u32,
    kind: OverlayKind,
    bucket: u8,
    /// Blood pool joins: which edges reach an equally heavy
    /// neighbour, so a killing ground reads as one pool. Part
    /// of the diff key, since a neighbour crossing the join
    /// bucket repaints this tile even if its own bucket held.
    joins: u8,
}

/// Which battlefield is on screen: the painted grid by
/// fingerprint, and the sparse overlay by (fingerprint,
/// revision), so tiles respawn only when the ground itself
/// changes — a new scenario, not a new step — and the overlay
/// is diffed only when the deforming state moves.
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
/// props when the battlefield changes, diffs overlay pieces
/// when the deforming state moves, clears both for a flat
/// fight, and darkens the surround where the fight is
/// underground.
pub(crate) fn sync(
    sim: Res<SimState>,
    (zoom, mut shown): (Res<Zoom>, ResMut<ShownTerrain>),
    mut commands: Commands,
    (mut art, mut images): (ResMut<Art>, ResMut<Assets<Image>>),
    pieces: Query<Entity, With<TerrainPiece>>,
    mut overlay_pieces: Query<(Entity, &mut OverlayPiece, &mut Sprite), Without<Ground>>,
    mut surround: Query<&mut Sprite, (With<Ground>, Without<OverlayPiece>)>,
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
    let base_changed = wanted != shown.base;
    if base_changed {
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
        sync_overlay(
            sim.world.terrain.as_ref(),
            base_changed,
            *zoom,
            &mut commands,
            &mut art,
            &mut images,
            &mut overlay_pieces,
        );
    }
}

/// Diffs the sparse deforming state against the sprites on
/// screen, keyed by (tile, kind): added entries spawn, cleared
/// entries despawn, an entry whose picture bucket moved is
/// repainted in place, and every other sprite is left alone —
/// a hurt redraws its own tiles, not the layer. Only a new
/// battlefield (`base_changed`, where tile geometry and painted
/// size may differ under the same key) respawns the layer
/// whole, as does clearing to a flat fight. Entries are sorted
/// in the sim, so spawn order — and therefore draw order at
/// equal depth — is stable.
fn sync_overlay(
    terrain: Option<&Terrain>,
    base_changed: bool,
    zoom: Zoom,
    commands: &mut Commands,
    art: &mut Art,
    images: &mut Assets<Image>,
    pieces: &mut Query<(Entity, &mut OverlayPiece, &mut Sprite), Without<Ground>>,
) {
    let existing: Vec<(Entity, OverlayPiece)> = pieces
        .iter()
        .map(|(entity, piece, _)| (entity, *piece))
        .collect();
    let Some(terrain) = terrain.filter(|terrain| terrain.dims().0 > 0) else {
        for (entity, _) in existing {
            commands.entity(entity).despawn();
        }
        return;
    };
    let (width, _) = terrain.dims();
    let wanted: Vec<OverlayPiece> = terrain
        .overlays()
        .iter()
        .map(|entry| {
            let bucket = if entry.kind == OverlayKind::Bridge {
                0
            } else {
                terrain_art::overlay_bucket(entry.strength)
            };
            // Blood pools join heavy neighbours across the edge.
            let mut joins = 0u8;
            if entry.kind == OverlayKind::Blood && bucket >= terrain_art::POOL_JOIN_BUCKET {
                let (x, y) = ((entry.tile as usize) % width, (entry.tile as usize) / width);
                for (bit, dx, dy) in [(1u8, 0i32, 1i32), (2, 1, 0), (4, 0, -1), (8, -1, 0)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if let (Ok(nx), Ok(ny)) = (usize::try_from(nx), usize::try_from(ny)) {
                        let near = terrain.overlay_at_tile(nx, ny, OverlayKind::Blood);
                        if terrain_art::overlay_bucket(near) >= terrain_art::POOL_JOIN_BUCKET {
                            joins |= bit;
                        }
                    }
                }
            }
            OverlayPiece {
                tile: entry.tile,
                kind: entry.kind,
                bucket,
                joins,
            }
        })
        .collect();
    if base_changed {
        for (entity, _) in existing {
            commands.entity(entity).despawn();
        }
        for piece in &wanted {
            spawn_overlay_piece(terrain, *piece, zoom, commands, art, images);
        }
        return;
    }
    let mut shown: BTreeMap<(u32, OverlayKind), (Entity, OverlayPiece)> = BTreeMap::new();
    for (entity, piece) in existing {
        // One sprite per key by construction; a duplicate is a
        // leftover, not a second drawing of the same tile.
        if let Some((stale, _)) = shown.insert((piece.tile, piece.kind), (entity, piece)) {
            commands.entity(stale).despawn();
        }
    }
    let wanted_keys: BTreeMap<(u32, OverlayKind), OverlayPiece> = wanted
        .iter()
        .map(|piece| ((piece.tile, piece.kind), *piece))
        .collect();
    for (key, (entity, _)) in &shown {
        if !wanted_keys.contains_key(key) {
            commands.entity(*entity).despawn();
        }
    }
    for piece in &wanted {
        match shown.get(&(piece.tile, piece.kind)) {
            None => spawn_overlay_piece(terrain, *piece, zoom, commands, art, images),
            Some((entity, old)) if old.bucket != piece.bucket || old.joins != piece.joins => {
                // Same tile, same place: repaint the sprite it
                // already has rather than respawning it.
                if let Ok((_, mut shown_piece, mut sprite)) = pieces.get_mut(*entity) {
                    *shown_piece = *piece;
                    *sprite = overlay_sprite(terrain, *piece, art, images);
                }
            }
            Some(_) => {}
        }
    }
}

fn spawn_overlay_piece(
    terrain: &Terrain,
    piece: OverlayPiece,
    zoom: Zoom,
    commands: &mut Commands,
    art: &mut Art,
    images: &mut Assets<Image>,
) {
    let (width, _) = terrain.dims();
    let (x, y) = ((piece.tile as usize) % width, (piece.tile as usize) / width);
    let centre = snapped(to_pixels(terrain.tile_center(x, y)), zoom);
    let depth = match piece.kind {
        OverlayKind::Churned => CHURNED_Z,
        OverlayKind::Bridge => DECK_Z,
        OverlayKind::Blood => BLOOD_Z,
    };
    commands.spawn((
        piece,
        overlay_sprite(terrain, piece, art, images),
        Transform::from_translation(centre.extend(depth + y as f32 * 0.001)),
    ));
}

fn overlay_sprite(
    terrain: &Terrain,
    piece: OverlayPiece,
    art: &mut Art,
    images: &mut Assets<Image>,
) -> Sprite {
    let (width, _) = terrain.dims();
    let (x, y) = ((piece.tile as usize) % width, (piece.tile as usize) / width);
    let side_px = terrain.tile_metres() * PIXELS_PER_METRE;
    let painted = side_px.round().clamp(8.0, 160.0) as u16;
    let picture = Picture::Overlay(
        piece.kind,
        piece.bucket,
        terrain_art::variant(x, y),
        piece.joins,
        painted,
    );
    let mut sprite = Sprite::from_image(art.get(picture, images));
    sprite.custom_size = Some(Vec2::splat(side_px));
    sprite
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

    #[test]
    fn overlay_revision_updates_only_the_tiles_that_changed() {
        let mut world = bevy::prelude::World::new();
        world.init_resource::<ArtResource>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<ShownTerrain>();
        world.insert_resource(Zoom::default());

        let mut terrain = Terrain::new(2.0, 4, 2, TerrainKind::Grass);
        assert!(terrain.set_overlay_tile(0, 0, OverlayKind::Blood, 40));
        assert!(terrain.set_overlay_tile(1, 0, OverlayKind::Blood, 40));
        assert!(terrain.set_overlay_tile(2, 0, OverlayKind::Churned, 40));
        // One tile deepens past a picture bucket, one clears, one
        // is new; the churned tile is untouched.
        let mut next = terrain.clone();
        assert!(next.set_overlay_tile(0, 0, OverlayKind::Blood, 200));
        assert!(next.set_overlay_tile(1, 0, OverlayKind::Blood, 0));
        assert!(next.set_overlay_tile(3, 0, OverlayKind::Blood, 40));

        world.insert_resource(sim_with(Some(terrain)));
        world.run_system_once(sync).expect("sync overlay");
        let before: Vec<Entity> = world
            .query_filtered::<Entity, With<OverlayPiece>>()
            .iter(&world)
            .collect();
        assert_eq!(before.len(), 3);

        world.insert_resource(sim_with(Some(next)));
        world.run_system_once(sync).expect("sync overlay again");
        let after: Vec<Entity> = world
            .query_filtered::<Entity, With<OverlayPiece>>()
            .iter(&world)
            .collect();
        assert_eq!(after.len(), 3);
        // The deepened and the untouched sprite are the same
        // entities (updated in place / left alone); only the
        // cleared tile's sprite is gone and the new tile's is new.
        let kept = after
            .iter()
            .filter(|entity| before.contains(entity))
            .count();
        assert_eq!(kept, 2, "overlay revision respawned unchanged tiles");
    }
}
