//! The pictures themselves: painting them, caching them, and putting a
//! sprite for every part of every fighter on screen.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use sim::fighter::{FighterId, Side};
use sim::terrain::{OverlayKind, TerrainKind};
use sim::troops::TroopKind;

use super::{SPARKS, SWOOSH_DOTS, TILE, TILES, Zoom};
use crate::SimState;
use crate::figure::{self, BowState, Look, Pose, Rgb};
use crate::terrain_art::{self, TileLook};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Picture {
    Body(Look, Pose, Option<Rgb>),
    Weapon(Look, u8, bool),
    Bow(Look, u8, BowState),
    Shield(Look, Option<Rgb>),
    Grass,
    /// One terrain tile: its look, and the pixel size painted at.
    Tile(TileLook, u16),
    /// One prop: kind, variant, same-kind neighbour mask, pixel size.
    Prop(TerrainKind, u8, u8, u16),
    /// One dynamic overlay tile: kind, strength bucket, variant,
    /// pixel size (blood, churned ground, a placed deck).
    Overlay(OverlayKind, u8, u8, u8, u16),
    /// A fighter's ground mark, rimmed in the team colour.
    Shadow(Side),
    Ring,
    Puff,
    Arrow,
    Burst(u8),
    /// The glow where arrows are about to land, by how many.
    Patch(u8),
    /// The ring where one arrow is about to land.
    Landing,
    /// An arrow lying on the ground.
    SpentArrow,
}

/// Every picture painted so far.
#[derive(Resource, Default)]
pub(crate) struct Art(HashMap<Picture, Handle<Image>>);

impl Picture {
    /// A prop picture's painted size, for sizing its sprite.
    pub(super) fn prop_size(self) -> (u32, u32) {
        match self {
            Picture::Prop(kind, _, _, px) => terrain_art::prop_size(kind, u32::from(px)),
            _ => (0, 0),
        }
    }
}

impl Art {
    pub(super) fn get(&mut self, picture: Picture, images: &mut Assets<Image>) -> Handle<Image> {
        self.0
            .entry(picture)
            .or_insert_with(|| images.add(paint(picture)))
            .clone()
    }
}

fn paint(picture: Picture) -> Image {
    let (width, height, data) = match picture {
        Picture::Body(look, pose, flash) => {
            let mut data = figure::body(look, pose);
            if let Some(colour) = flash {
                figure::tint(&mut data, colour);
            }
            (figure::BODY_SIZE, figure::BODY_SIZE, data)
        }
        Picture::Weapon(look, turn, flash) => (
            figure::WEAPON_SIZE,
            figure::WEAPON_SIZE,
            figure::weapon(look, turn, flash),
        ),
        Picture::Bow(look, turn, state) => (
            figure::BOW_SIZE,
            figure::BOW_SIZE,
            figure::bow(look, turn, state),
        ),
        Picture::Shield(look, flash) => {
            let mut data = figure::shield(look);
            if let Some(colour) = flash {
                figure::tint(&mut data, colour);
            }
            if look.troop == TroopKind::Shield {
                (
                    figure::TOWER_SHIELD_WIDTH,
                    figure::TOWER_SHIELD_HEIGHT,
                    data,
                )
            } else {
                (figure::SHIELD_WIDTH, figure::SHIELD_HEIGHT, data)
            }
        }
        Picture::Grass => (TILE as u32, TILE as u32, grass()),
        Picture::Tile(look, px) => {
            let px = u32::from(px);
            (px, px, terrain_art::tile(look, px))
        }
        Picture::Prop(kind, variant, same, px) => {
            terrain_art::prop(kind, variant, same, u32::from(px))
        }
        Picture::Overlay(kind, bucket, variant, joins, px) => {
            let px = u32::from(px);
            (
                px,
                px,
                terrain_art::overlay(kind, bucket, variant, joins, px),
            )
        }
        Picture::Shadow(side) => (
            figure::SHADOW_WIDTH,
            figure::SHADOW_HEIGHT,
            figure::shadow(side),
        ),
        Picture::Ring => (figure::RING_WIDTH, figure::RING_HEIGHT, figure::ring()),
        Picture::Puff => (figure::PUFF_WIDTH, figure::PUFF_HEIGHT, figure::puff()),
        Picture::Arrow => (figure::ARROW_WIDTH, figure::ARROW_HEIGHT, figure::arrow()),
        Picture::Burst(frame) => (figure::BURST_SIZE, figure::BURST_SIZE, figure::burst(frame)),
        Picture::Patch(level) => (figure::PATCH_SIZE, figure::PATCH_SIZE, figure::patch(level)),
        Picture::Landing => (
            figure::LANDING_SIZE,
            figure::LANDING_SIZE,
            figure::landing(),
        ),
        Picture::SpentArrow => (
            figure::SPENT_WIDTH,
            figure::SPENT_HEIGHT,
            figure::spent_arrow(),
        ),
    };
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// Flat grass with tufts, the same every time.
fn grass() -> Vec<u8> {
    let side = TILE as usize;
    let mut data = [88, 136, 56, 255].repeat(side * side);
    let mut state: usize = 42;
    let mut roll = |below: usize| {
        state = (state * 16807) % 2_147_483_647;
        state % below
    };
    for _ in 0..90 {
        let (x, y) = (roll(side - 2), roll(side - 1) + 1);
        // Two blades and the pixel above one of them.
        for index in [y * side + x, y * side + x + 1, (y - 1) * side + x] {
            if let Some(pixel) = data.as_chunks_mut::<4>().0.get_mut(index) {
                *pixel = [120, 168, 72, 255];
            }
        }
    }
    data
}

/// A square of grass, by its place from the one under the camera.
#[derive(Component)]
pub(crate) struct Ground(pub(super) Vec2);

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Shadow,
    Body,
    Weapon,
    Shield,
    Swoosh(u8),
    Spark(u8),
    /// The yellow ring at the feet of one who is pinned.
    Ring,
    Puff,
    /// Over the head of the fighter a person controls.
    Arrow,
    /// The star where a shove has just landed.
    Burst,
}

/// A sprite belonging to a fighter.
#[derive(Component)]
pub(crate) struct Piece {
    pub(super) who: FighterId,
    pub(super) part: Part,
}

pub(crate) fn setup(
    mut commands: Commands,
    mut art: ResMut<Art>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut projection = OrthographicProjection::default_2d();
    projection.scaling_mode = ScalingMode::WindowSize;
    projection.scale = 1.0 / Zoom::default().scale();
    commands.spawn((Camera2d, Projection::Orthographic(projection)));
    let grass = art.get(Picture::Grass, &mut images);
    for x in -TILES..=TILES {
        for y in -TILES..=TILES {
            commands.spawn((
                Ground(Vec2::new(f32::from(x), f32::from(y)) * TILE),
                Sprite::from_image(grass.clone()),
                Transform::from_xyz(0.0, 0.0, -900.0),
            ));
        }
    }
}

/// Gives sprites to any fighter without them, and takes away those of a fighter
/// the fight no longer has. `drawn` counts those that have them.
pub(crate) fn spawn(
    mut commands: Commands,
    sim: Res<SimState>,
    mut drawn: Local<usize>,
    pieces: Query<(Entity, &Piece)>,
    bars: Query<(Entity, &crate::bars::BarSprite)>,
) {
    let fighters = sim.world.fighters.len();
    // A fight with fewer in it has replaced the last one. An id is a place in
    // the list, so the sprites up to there serve whoever has it now.
    if fighters < *drawn {
        let owned = pieces.iter().map(|(entity, p)| (entity, p.who));
        for (entity, who) in owned.chain(bars.iter().map(|(entity, b)| (entity, b.who))) {
            if usize::try_from(who.0).is_ok_and(|place| place >= fighters) {
                commands.entity(entity).despawn();
            }
        }
    }
    for f in sim.world.fighters.iter().skip(*drawn) {
        let parts = [Part::Shadow, Part::Body, Part::Weapon, Part::Shield]
            .into_iter()
            .chain((0..SWOOSH_DOTS).map(Part::Swoosh))
            .chain((0..SPARKS).map(Part::Spark))
            .chain([Part::Ring, Part::Puff, Part::Arrow, Part::Burst]);
        for part in parts {
            // Plain shapes never change; the pictures are chosen every frame.
            let sprite = match part {
                Part::Swoosh(_) => {
                    Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.6), Vec2::splat(2.0))
                }
                Part::Spark(_) => {
                    Sprite::from_color(Color::srgb_u8(255, 240, 150), Vec2::splat(2.0))
                }
                Part::Shadow
                | Part::Body
                | Part::Weapon
                | Part::Shield
                | Part::Ring
                | Part::Puff
                | Part::Arrow
                | Part::Burst => Sprite::default(),
            };
            commands.spawn((
                Piece { who: f.id, part },
                sprite,
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        crate::bars::spawn(&mut commands, f.id);
    }
    *drawn = fighters;
}
