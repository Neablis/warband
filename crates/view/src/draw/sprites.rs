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

use super::{AIM_HEIGHT, SPARKS, SWOOSH_DOTS, TILE, TILES, Zoom, to_pixels};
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

/// Arrows in the air: a dark shadow on the ground and the shaft above it,
/// higher the higher the arrow flies, so height can be read at a glance.
pub(crate) fn projectiles(sim: Res<SimState>, mut gizmos: Gizmos) {
    // Spent arrows on the ground are pickups, so they must read at a
    // glance: a dark outline and a bright shaft with fletching. No
    // pulsing glint circle around each one — a field of rings was
    // clutter, and the bright shaft already says "pick me up". All
    // field arrows are reusable by construction (broken ones never
    // land here), so one bright treatment is honest.
    for at in &sim.world.field_arrows {
        let at = to_pixels(*at);
        let tail = at + Vec2::new(-6.0, -2.0);
        let head = at + Vec2::new(6.0, 2.0);
        gizmos.line_2d(tail, head, Color::srgba(0.08, 0.06, 0.04, 0.9));
        gizmos.line_2d(
            tail + Vec2::new(0.0, 1.0),
            head + Vec2::new(0.0, 1.0),
            Color::srgb_u8(255, 214, 90),
        );
        // Fletching: two bright ticks at the tail.
        gizmos.line_2d(
            tail,
            tail + Vec2::new(-2.0, 3.0),
            Color::srgb_u8(255, 120, 80),
        );
        gizmos.line_2d(
            tail,
            tail + Vec2::new(-3.0, -1.0),
            Color::srgb_u8(255, 120, 80),
        );
    }
    for arrow in &sim.world.projectiles {
        let ground = to_pixels(arrow.pos);
        if arrow.arcing {
            // An arcing shot is gold, high, and its landing is marked: a
            // ring where it will come down, so standing there is a choice.
            gizmos.circle_2d(
                to_pixels(arrow.landing),
                7.0,
                Color::srgba(1.0, 0.72, 0.2, 0.85),
            );
            gizmos.circle_2d(
                to_pixels(arrow.landing),
                2.0,
                Color::srgba(1.0, 0.72, 0.2, 0.85),
            );
        }
        // The shadow: small and tight for a flat shot, wide under an arc.
        let shadow = if arrow.arcing { 6.0 } else { 3.0 };
        gizmos.line_2d(
            ground + Vec2::new(-shadow, 0.0),
            ground + Vec2::new(shadow, 0.0),
            Color::srgba(0.0, 0.0, 0.0, 0.45),
        );
        let way = if arrow.arcing {
            (arrow.landing - arrow.start).normalize_or_zero()
        } else {
            arrow.vel.normalize_or_zero()
        };
        let at = ground
            + Vec2::new(
                0.0,
                AIM_HEIGHT + arrow.height * figure::PIXELS_PER_METRE * 0.6,
            );
        // Flat shafts are pale and level; arcing shafts are gold and tilted
        // along their climb or fall.
        let tilt = if arrow.arcing {
            let part = 1.0 - f32::from(arrow.left) / f32::from(arrow.flight.max(1));
            Vec2::new(0.0, (0.5 - part) * 8.0)
        } else {
            Vec2::ZERO
        };
        let colour = if arrow.arcing {
            Color::srgb_u8(255, 196, 64)
        } else {
            Color::srgb_u8(240, 230, 200)
        };
        gizmos.line_2d(at - way * 5.0 - tilt, at + way * 5.0 + tilt, colour);
        // Fletching, so the tail reads at speed.
        gizmos.line_2d(
            at - way * 5.0 - tilt,
            at - way * 7.0 - tilt + Vec2::new(0.0, 2.0),
            colour,
        );
        gizmos.line_2d(
            at - way * 5.0 - tilt,
            at - way * 7.0 - tilt - Vec2::new(0.0, 2.0),
            colour,
        );
    }
}
