//! Sprites for the ground and the fighters, blended between steps, and the camera.

use std::collections::HashMap;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::camera::ScalingMode;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::PrimaryWindow;
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use sim::troops::TroopKind;
use sim::world::World;

use crate::SimState;
use crate::feel::{Flash, Flashes, Shake};
use crate::figure::{self, BowState, Look, Pose, Rgb};

/// The least and most screen pixels to one pixel of art.
const ZOOM_LEAST: u8 = 2;
const ZOOM_MOST: u8 = 4;
/// What one fighter is drawn over the next by. More than the parts of one picture
/// are apart, and more than rounding can lose.
const RANK_DEPTH: f32 = 1e-3;
/// Art pixels above the feet that weapons, shields and aim are centred on.
pub(crate) const AIM_HEIGHT: f32 = 6.0;
/// Side of one square of grass.
const TILE: f32 = 128.0;
/// Squares of grass each way from the middle one: enough for a big window zoomed out.
const TILES: i8 = 7;
/// A fighter of this level or higher is drawn as a champion.
const CHAMPION: u8 = 9;
/// How far the camera leans towards the cursor, and no further than `LEAN_MOST` pixels.
const LEAN: f32 = 0.2;
const LEAN_MOST: f32 = 32.0;
/// How long the view takes to slide to another body: 20 steps at full speed.
/// It is real time, so that Tab in a held fight still gets there.
const SLIDE: Duration = Duration::from_nanos(20 * (1_000_000_000 / 60));
/// Art pixels from the feet to the middle of the arrow.
const ARROW_HEIGHT_OVER: f32 = 23.0;
const SWOOSH_DOTS: u8 = 7;
/// Sparks thrown off a shield that blocks. The same sprites are the dust behind
/// one who is shoved.
const SPARKS: u8 = 8;
/// Steps after a shove lands that its burst, and its dust, are on screen.
const BURST_STEPS: u16 = 18;
const DUST_STEPS: u16 = 30;

/// World metres as art pixels, the unit everything is drawn in.
pub(crate) fn to_pixels(metres: Vec2) -> Vec2 {
    metres * figure::PIXELS_PER_METRE
}

/// How many screen pixels each pixel of art is drawn as, always a whole number so
/// that they stay square.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Zoom(u8);

impl Default for Zoom {
    fn default() -> Self {
        Zoom(ZOOM_MOST)
    }
}

impl Zoom {
    pub fn scale(self) -> f32 {
        f32::from(self.0)
    }

    /// `notches` closer, or further if negative, as far as the limits.
    pub(crate) fn stepped(self, notches: i8) -> Zoom {
        Zoom(
            self.0
                .saturating_add_signed(notches)
                .clamp(ZOOM_LEAST, ZOOM_MOST),
        )
    }
}

/// Where to draw something: on a screen pixel, so that no art pixel is smeared.
pub(crate) fn snapped(pixels: Vec2, zoom: Zoom) -> Vec2 {
    (pixels * zoom.scale()).round() / zoom.scale()
}

/// The depth of each fighter's picture, given how high up the screen each one's
/// feet are, in the order of the list. Lower is in front; of two level, the later
/// one is. No two share a depth.
pub(crate) fn layers(feet: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut back_to_front: Vec<(f32, usize)> = feet.zip(0..).collect();
    back_to_front.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut depths = vec![0.0; back_to_front.len()];
    for (rank, (_, index)) in (0u16..).zip(back_to_front) {
        if let Some(depth) = depths.get_mut(index) {
            *depth = f32::from(rank) * RANK_DEPTH;
        }
    }
    depths
}

/// `layers` of everyone in the fight as they are drawn.
pub(crate) fn layers_of(world: &World, alpha: f32, zoom: Zoom) -> Vec<f32> {
    layers(
        world
            .fighters
            .iter()
            .map(|f| snapped(feet(f, alpha), zoom).y),
    )
}

/// The fighter with this id, which is also its place in the list.
pub(crate) fn fighter(world: &World, id: FighterId) -> Option<&Fighter> {
    let index = usize::try_from(id.0).ok()?;
    world.fighters.get(index).filter(|f| f.id == id)
}

/// Where `f` stands, `alpha` of the way from the last step to this one. Art is
/// drawn there once `snapped`.
pub(crate) fn feet(f: &Fighter, alpha: f32) -> Vec2 {
    to_pixels(f.prev_pos.lerp(f.pos, alpha))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Picture {
    Body(Look, Pose, Option<Rgb>),
    Weapon(Look, u8, bool),
    Bow(Look, u8, BowState),
    Shield(Look, Option<Rgb>),
    Grass,
    Ring,
    Puff,
    Arrow,
    Burst(u8),
}

/// Every picture painted so far.
#[derive(Resource, Default)]
pub(crate) struct Art(HashMap<Picture, Handle<Image>>);

impl Art {
    fn get(&mut self, picture: Picture, images: &mut Assets<Image>) -> Handle<Image> {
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
pub(crate) struct Ground(Vec2);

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
    who: FighterId,
    part: Part,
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
                Part::Shadow => {
                    Sprite::from_color(Color::srgba(0.06, 0.05, 0.11, 0.3), Vec2::new(12.0, 3.0))
                }
                Part::Swoosh(_) => {
                    Sprite::from_color(Color::srgba(1.0, 1.0, 1.0, 0.6), Vec2::splat(2.0))
                }
                Part::Spark(_) => {
                    Sprite::from_color(Color::srgb_u8(255, 240, 150), Vec2::splat(2.0))
                }
                Part::Body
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

/// Brings the camera to a zoom just asked for.
pub(crate) fn lens(zoom: Res<Zoom>, mut camera: Single<&mut Projection, With<Camera2d>>) {
    if !zoom.is_changed() {
        return;
    }
    if let Projection::Orthographic(projection) = &mut **camera {
        projection.scale = 1.0 / zoom.scale();
    }
}

/// The angle of the facing, and which way up the figure holds things.
fn facing(f: &Fighter) -> (f32, f32) {
    let side = if f.facing.x >= 0.0 { 1.0 } else { -1.0 };
    (f.facing.y.atan2(f.facing.x), side)
}

/// The direction of the weapon's picture nearest to `angle`, and its number.
fn turn_of(angle: f32) -> (u8, Vec2) {
    let turns = f32::from(figure::WEAPON_TURNS);
    let turn = (angle / std::f32::consts::TAU * turns)
        .round()
        .rem_euclid(turns);
    // Between 0 and 31, so the cast keeps it.
    let index = turn as u8;
    (
        index,
        Vec2::from_angle(turn / turns * std::f32::consts::TAU),
    )
}

/// Gives a sprite its picture. Written only if it differs: Bevy works again
/// through whatever is written to, and most sprites are as they were.
fn show(sprite: &mut Mut<Sprite>, image: Handle<Image>) {
    sprite
        .reborrow()
        .map_unchanged(|s| &mut s.image)
        .set_if_neq(image);
}

/// Colours and sizes a spark or a clod, likewise.
fn speck(sprite: &mut Mut<Sprite>, colour: Color, size: f32) {
    let size = Some(Vec2::splat(size));
    if sprite.color != colour || sprite.custom_size != size {
        sprite.color = colour;
        sprite.custom_size = size;
    }
}

pub(crate) fn fighters(
    sim: Res<SimState>,
    time: Res<Time<Fixed>>,
    (flashes, zoom): (Res<Flashes>, Res<Zoom>),
    mut art: ResMut<Art>,
    mut images: ResMut<Assets<Image>>,
    mut pieces: Query<(&Piece, &mut Sprite, &mut Transform, &mut Visibility)>,
) {
    let alpha = time.overstep_fraction();
    let tuning = &sim.world.tuning;
    let zoom = *zoom;
    let depths = layers_of(&sim.world, alpha, zoom);
    for (piece, mut sprite, mut transform, mut visibility) in &mut pieces {
        let Some(f) = fighter(&sim.world, piece.who) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let depth = usize::try_from(f.id.0).ok().and_then(|i| depths.get(i));
        let depth = depth.copied().unwrap_or_default();
        let down = f.stance == Stance::Down;
        // Steps since the shove that is pinning it landed.
        let shoved =
            (!down && f.pinned_left > 0).then(|| tuning.pin_steps.saturating_sub(f.pinned_left));
        let dust = shoved.is_some_and(|age| age < DUST_STEPS) && f.knock != Vec2::ZERO;
        // Almost every spark, ring and puff is out of sight, so none of one is
        // worked out.
        let unseen = match piece.part {
            Part::Spark(_) => down || !(flashes.shows(Flash::Shield(f.id)) || dust),
            Part::Burst => shoved.is_none_or(|age| age >= BURST_STEPS),
            Part::Ring => down || f.pinned_left == 0,
            Part::Puff => flashes.age(Flash::Puff(f.id)).is_none(),
            Part::Shadow
            | Part::Body
            | Part::Weapon
            | Part::Shield
            | Part::Swoosh(_)
            | Part::Arrow => false,
        };
        if unseen {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        let look = Look {
            side: f.side,
            champion: f.level >= CHAMPION,
            troop: f.troop,
        };
        let at = snapped(feet(f, alpha), zoom);
        let hand = at + Vec2::new(0.0, AIM_HEIGHT);
        let hold = figure::hold(&f.stance, tuning);
        let (angle, up) = facing(f);
        // Held things go behind a body that faces away.
        let behind = if f.facing.y > 0.5 { -1.0 } else { 1.0 };
        let mut shown = true;
        let (position, z) = match piece.part {
            Part::Shadow => (at, -500.0),
            // On the ground, over the shadow and under every body.
            Part::Ring => {
                show(&mut sprite, art.get(Picture::Ring, &mut images));
                (at, -450.0)
            }
            Part::Puff => {
                let age = flashes.age(Flash::Puff(f.id));
                show(&mut sprite, art.get(Picture::Puff, &mut images));
                // It lifts off the ground, in front of the bodies and under the bars.
                let rise = f32::from(age.unwrap_or(0) / 3);
                (at + Vec2::new(0.0, 3.0 + rise), 40.0)
            }
            // Over its owner's bars, and in their order with everyone else's.
            Part::Arrow => {
                shown = !down && sim.driver.possessed == Some(f.id);
                show(&mut sprite, art.get(Picture::Arrow, &mut images));
                let z = crate::bars::bar_z(depth, false) + RANK_DEPTH / 4.0;
                (at + Vec2::new(0.0, ARROW_HEIGHT_OVER), z)
            }
            Part::Body => {
                let moving = f.prev_pos.distance_squared(f.pos) > 1e-6;
                let pose = pose(
                    f.stance,
                    f.pinned_left > 0,
                    moving,
                    sim.world.tick,
                    tuning.quick.windup,
                );
                let flash = if flashes.shows(Flash::Broke(f.id)) {
                    Some([232, 72, 56])
                } else if flashes.shows(Flash::Hurt(f.id)) {
                    Some([255, 255, 255])
                } else {
                    None
                };
                show(
                    &mut sprite,
                    art.get(Picture::Body(look, pose, flash), &mut images),
                );
                sprite
                    .reborrow()
                    .map_unchanged(|s| &mut s.flip_x)
                    .set_if_neq(up < 0.0);
                (at + Vec2::new(0.0, figure::FEET_BELOW_CENTRE), depth)
            }
            Part::Weapon => {
                shown = !down;
                let (turn, direction) = turn_of(angle + up * hold.weapon_angle);
                if f.troop == TroopKind::Archer {
                    // The bow is always in hand, so an archer reads as one
                    // before they draw; the draw state says which shot.
                    let state = match f.stance {
                        Stance::Drawing { arcing: true, .. } => BowState::DrawingArcing,
                        Stance::Drawing { .. } => BowState::DrawingFlat,
                        _ => BowState::Resting,
                    };
                    show(
                        &mut sprite,
                        art.get(Picture::Bow(look, turn, state), &mut images),
                    );
                    let out = 0.55 * figure::PIXELS_PER_METRE;
                    let at = snapped(hand + direction * out, zoom);
                    (at, depth + 0.0002 * behind)
                } else {
                    show(
                        &mut sprite,
                        art.get(Picture::Weapon(look, turn, hold.tip_flash), &mut images),
                    );
                    // Placed so that the painted tip is exactly the reach away.
                    let out = hold.weapon_reach * figure::PIXELS_PER_METRE - figure::WEAPON_TIP;
                    // Raised over the shoulder, it must not cover the face.
                    let back = if hold.weapon_angle.abs() > 1.2 {
                        -1.0
                    } else {
                        behind
                    };
                    (snapped(hand + direction * out, zoom), depth + 0.0002 * back)
                }
            }
            Part::Shield => {
                // At a glance: a shield troop's shield is half again as big,
                // and an archer carries none.
                shown = !down && f.troop != TroopKind::Archer;
                // The tower shield picture is painted big; no scaling, so
                // its pixels stay square like everyone else's.
                if sprite.custom_size.is_some() {
                    sprite.custom_size = None;
                }
                let flash = flashes.shows(Flash::Shield(f.id)).then_some([255, 224, 96]);
                show(
                    &mut sprite,
                    art.get(Picture::Shield(look, flash), &mut images),
                );
                (
                    snapped(hand + shield_from_hand(f, hold.shield_out), zoom),
                    depth + 0.0001 * behind,
                )
            }
            Part::Burst => {
                let age = shoved.unwrap_or(0);
                let frame = u8::try_from(age * u16::from(figure::BURST_FRAMES) / BURST_STEPS);
                show(
                    &mut sprite,
                    art.get(Picture::Burst(frame.unwrap_or(0)), &mut images),
                );
                // Left where the blow was, on the shover's side of the body.
                let back = f.knock.normalize_or_zero() * tuning.body_radius;
                let from = flashes.shoved_at(f.id).unwrap_or(f.pos) - back;
                let at = to_pixels(from) + Vec2::new(0.0, AIM_HEIGHT);
                (snapped(at, zoom), 401.0)
            }
            Part::Spark(n) if flashes.shows(Flash::Shield(f.id)) => {
                // Flying out from the shield for as long as it is lit.
                speck(&mut sprite, Color::srgb_u8(255, 240, 150), 2.0);
                let age = flashes.age(Flash::Shield(f.id));
                let out = 4.0 + f32::from(age.unwrap_or(0));
                let way =
                    Vec2::from_angle(f32::from(n) / f32::from(SPARKS) * std::f32::consts::TAU);
                let shield = hand + shield_from_hand(f, hold.shield_out);
                (snapped(shield + way * out, zoom), 400.0)
            }
            Part::Spark(n) => {
                // Clods strung out along the ground it has been driven over.
                let age = shoved.unwrap_or(0);
                let size = if age < DUST_STEPS / 2 { 4.0 } else { 2.0 };
                speck(&mut sprite, Color::srgb_u8(214, 188, 130), size);
                let from = to_pixels(flashes.shoved_at(f.id).unwrap_or(f.pos));
                let path = to_pixels(f.pos) - from;
                let along = (f32::from(n) + 0.5) / f32::from(SPARKS);
                let side = if n % 2 == 0 { 3.0 } else { -3.0 };
                let aside = path.normalize_or_zero().perp() * side;
                (snapped(from + path * along + aside, zoom), -440.0)
            }
            Part::Swoosh(dot) => {
                // A shove cuts no air.
                shown = matches!(
                    f.stance,
                    Stance::Active {
                        kind: AttackKind::Quick | AttackKind::Heavy,
                        ..
                    }
                );
                let across = dot as f32 / f32::from(SWOOSH_DOTS - 1) - 0.5;
                let arc = match f.stance {
                    Stance::Active {
                        kind: AttackKind::Heavy,
                        ..
                    } => tuning.heavy.arc_deg,
                    _ => tuning.quick.arc_deg,
                };
                let direction = Vec2::from_angle(angle + across * arc.to_radians());
                let out = hold.weapon_reach * figure::PIXELS_PER_METRE;
                // A heavy's sweep is gold and fat; a quick's is thin white.
                let heavy = matches!(
                    f.stance,
                    Stance::Active {
                        kind: AttackKind::Heavy,
                        ..
                    }
                );
                speck(
                    &mut sprite,
                    if heavy {
                        Color::srgb_u8(255, 190, 60)
                    } else {
                        Color::srgba(1.0, 1.0, 1.0, 0.6)
                    },
                    if heavy { 4.0 } else { 2.0 },
                );
                (snapped(hand + direction * out, zoom), 400.0)
            }
        };
        transform
            .reborrow()
            .map_unchanged(|t| &mut t.translation)
            .set_if_neq(position.extend(z));
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Where the shield is from the hand, in pixels.
fn shield_from_hand(f: &Fighter, shield_out: f32) -> Vec2 {
    // Seen from a little above, what is out in front is less far up the screen.
    let out = f.facing * shield_out * figure::PIXELS_PER_METRE;
    let sag = if matches!(f.stance, Stance::Staggered { .. } | Stance::Broken { .. }) {
        5.0
    } else {
        2.0
    };
    Vec2::new(out.x, out.y * 0.6 - sag)
}

fn pose(stance: Stance, pinned: bool, moving: bool, tick: u32, quick_windup: u16) -> Pose {
    match stance {
        Stance::WindUp {
            kind: AttackKind::Shove,
            ..
        }
        | Stance::Active {
            kind: AttackKind::Shove,
            ..
        } => Pose::Shove,
        // Past the tell, a heavy crouches under the raised weapon; before
        // it, it still reads as a quick, which is the feint.
        Stance::WindUp {
            kind: AttackKind::Heavy,
            elapsed,
        } if elapsed > quick_windup => Pose::HeavyWindup,
        // Guarding and striking are still drawn as such; the ring says the rest.
        Stance::Ready | Stance::Recovery { .. } if pinned => Pose::Pinned,
        // Every eighth of a second or so, the other foot.
        Stance::Ready | Stance::WindUp { .. } if moving && (tick / 8).is_multiple_of(2) => {
            Pose::Walk
        }
        Stance::Ready | Stance::WindUp { .. } | Stance::Recovery { .. } => Pose::Stand,
        Stance::Active { .. } => Pose::Lunge,
        Stance::Drawing { arcing: true, .. } => Pose::DrawArc,
        Stance::Drawing { .. } => Pose::DrawFlat,
        Stance::Guarding => Pose::Guard,
        Stance::Dodging { .. } => Pose::Dodge,
        Stance::Staggered { .. } => Pose::Staggered,
        Stance::Broken { .. } => Pose::Broken,
        Stance::Down => Pose::Down,
    }
}

/// How far the view leans from the fighter. With the cursor outside the window
/// it stays where it was.
fn lean(cursor: Option<Vec2>, window: Vec2, last: Vec2, zoom: Zoom) -> Vec2 {
    cursor.map_or(last, |cursor| {
        let from_middle = cursor - window / 2.0;
        // The window counts downwards and the world upwards.
        (Vec2::new(from_middle.x, -from_middle.y) / zoom.scale() * LEAN).clamp_length_max(LEAN_MOST)
    })
}

/// What the camera remembers from one frame to the next.
#[derive(Default)]
pub(crate) struct Watched {
    focus: Option<FighterId>,
    leaning: Vec2,
    /// What was in the middle of the last frame, before lean and shake.
    middle: Option<Vec2>,
    /// Where a slide to another body began, and how long it has run.
    slide: Option<(Vec2, Duration)>,
    tick: u32,
}

/// Follows the person's fighter, leaning a little towards the cursor, and keeps
/// the grass under the view.
pub(crate) fn camera(
    sim: Res<SimState>,
    (time, real, zoom): (Res<Time<Fixed>>, Res<Time<Real>>, Res<Zoom>),
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<&mut Transform, (With<Camera2d>, Without<Ground>)>,
    mut grass: Query<(&Ground, &mut Transform)>,
    shake: Res<Shake>,
    mut seen: Local<Watched>,
) {
    // A new fight is cut to, not slid to.
    if sim.world.tick < seen.tick {
        *seen = Watched {
            leaning: seen.leaning,
            ..Watched::default()
        };
    }
    seen.tick = sim.world.tick;
    // A fallen player is still looked at, and one who never had control sees Blue.
    let focus = sim.driver.possessed.or(seen.focus);
    let followed = sim
        .world
        .fighters
        .iter()
        .find(|f| Some(f.id) == focus)
        .or_else(|| sim.world.fighters.iter().find(|f| f.side == Side::Blue));
    let Some(f) = followed else {
        return;
    };
    let zoom = *zoom;
    seen.leaning = lean(window.cursor_position(), window.size(), seen.leaning, zoom);
    let over = snapped(feet(f, time.overstep_fraction()), zoom) + Vec2::new(0.0, AIM_HEIGHT);
    if seen.focus.is_some() && seen.focus != focus {
        seen.slide = seen.middle.map(|from| (from, Duration::ZERO));
    } else if let Some((_, run)) = &mut seen.slide {
        *run += real.delta();
    }
    seen.focus = focus;
    seen.slide = seen.slide.filter(|&(_, run)| run < SLIDE);
    let middle = seen.slide.map_or(over, |(from, run)| {
        from.lerp(over, run.div_duration_f32(SLIDE))
    });
    seen.middle = Some(middle);
    let at = snapped(middle + seen.leaning + to_pixels(shake.offset()), zoom);
    camera.translation = at.extend(camera.translation.z);
    let under = (at / TILE).round() * TILE;
    for (Ground(offset), mut transform) in &mut grass {
        transform.translation = (under + *offset).extend(transform.translation.z);
    }
}

/// Arrows in the air: a dark shadow on the ground and the shaft above it,
/// higher the higher the arrow flies, so height can be read at a glance.
pub(crate) fn projectiles(sim: Res<SimState>, mut gizmos: Gizmos) {
    // Spent arrows on the ground are pickups, so they must read at a
    // glance: a dark outline, a bright shaft with fletching, and a gentle
    // pulsing glint ring. All field arrows are reusable by construction
    // (broken ones never land here), so one bright treatment is honest.
    let pulse = 0.5 + 0.5 * ((sim.world.tick % 60) as f32 / 60.0 * std::f32::consts::TAU).sin();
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
        gizmos.circle_2d(
            at,
            5.0 + pulse * 2.5,
            Color::srgba(1.0, 0.85, 0.35, 0.25 + pulse * 0.35),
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
            // Dotted trail back along the arc it has flown.
            let flown = 1.0 - f32::from(arrow.left) / f32::from(arrow.flight.max(1));
            for dot in 1..=5 {
                let part = flown - dot as f32 * 0.06;
                if part <= 0.0 {
                    break;
                }
                let at = to_pixels(arrow.start.lerp(arrow.landing, part));
                let height = (part * (1.0 - part) * 4.0) * arrow.height.max(1.0);
                gizmos.circle_2d(
                    at + Vec2::new(0.0, AIM_HEIGHT + height * figure::PIXELS_PER_METRE * 0.6),
                    1.5,
                    Color::srgba(1.0, 0.8, 0.35, 0.7),
                );
            }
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

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;
    use sim::combat::Event;
    use sim::driver::Driver;
    use sim::scenario::by_name;
    use sim::tuning::Tuning;

    use super::*;
    use crate::feel::{FeelSettings, Impact, react};
    use crate::sound::Wanted;

    /// How many fighters have sprites or bars, and how many of those there are.
    fn held(world: &mut bevy::prelude::World) -> (usize, usize) {
        let mut pieces = world.query::<&Piece>();
        let mut bars = world.query::<&crate::bars::BarSprite>();
        let owners: std::collections::HashSet<FighterId> = pieces
            .iter(world)
            .map(|p| p.who)
            .chain(bars.iter(world).map(|b| b.who))
            .collect();
        let sprites = pieces.iter(world).count() + bars.iter(world).count();
        (owners.len(), sprites)
    }

    #[test]
    fn nothing_of_the_old_fight_is_left_on_screen() -> Result<(), String> {
        let fight = |name: &str| -> Result<SimState, String> {
            let scenario = by_name(name).ok_or(format!("no {name}"))?;
            let world = World::new(&scenario, Tuning::default(), 7);
            let driver = Driver::new(&world, 7);
            Ok(SimState {
                world,
                driver,
                events: Vec::new(),
            })
        };
        let mut world = bevy::prelude::World::new();
        let mut schedule = Schedule::default();
        schedule.add_systems(spawn);
        let mut show = |world: &mut bevy::prelude::World, name: &str| {
            let sim = fight(name)?;
            let fighters = sim.world.fighters.len();
            world.insert_resource(sim);
            schedule.run(world);
            Ok::<_, String>((fighters, held(world)))
        };

        let (two, (owners, duel)) = show(&mut world, "duel")?;
        assert_eq!(owners, two);
        let (many, (owners, crowd)) = show(&mut world, "crowd-500")?;
        assert_eq!(owners, many, "the crowd was not all drawn");
        let (_, after) = show(&mut world, "duel")?;
        assert_eq!(after, (two, duel), "the crowd is still there in the duel");
        let (_, again) = show(&mut world, "crowd-500")?;
        assert_eq!(again, (many, crowd), "the crowd did not come back");
        Ok(())
    }

    /// Which of `who`'s ring and puff are on screen.
    fn marks(world: &mut bevy::prelude::World, who: FighterId) -> Result<(bool, bool), String> {
        world.run_system_once(fighters).map_err(|e| e.to_string())?;
        let mut pieces = world.query::<(&Piece, &Visibility)>();
        let shown = |part: Part,
                     world: &bevy::prelude::World,
                     pieces: &mut QueryState<(&Piece, &Visibility)>| {
            pieces
                .iter(world)
                .any(|(p, v)| p.who == who && p.part == part && *v != Visibility::Hidden)
        };
        Ok((
            shown(Part::Ring, world, &mut pieces),
            shown(Part::Puff, world, &mut pieces),
        ))
    }

    /// Where one piece of `who` was put, on the ground plane.
    fn placed(world: &mut bevy::prelude::World, who: FighterId, part: Part) -> Option<Vec2> {
        let mut pieces = world.query::<(&Piece, &Transform)>();
        pieces
            .iter(world)
            .find(|(p, _)| p.who == who && p.part == part)
            .map(|(_, t)| t.translation.truncate())
    }

    /// The picture of one of `who`'s pieces, and whether it is on screen.
    fn piece_of(
        world: &mut bevy::prelude::World,
        who: FighterId,
        part: Part,
    ) -> Option<(Handle<Image>, bool)> {
        let mut pieces = world.query::<(&Piece, &Sprite, &Visibility)>();
        pieces
            .iter(world)
            .find(|(p, ..)| p.who == who && p.part == part)
            .map(|(_, s, v)| (s.image.clone(), *v != Visibility::Hidden))
    }

    #[test]
    fn a_ring_while_pinned_and_a_puff_while_resisting() -> Result<(), String> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let fight = World::new(&scenario, Tuning::default(), 7);
        let driver = Driver::new(&fight, 7);
        let mut world = bevy::prelude::World::new();
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.init_resource::<Time<Fixed>>();
        world.init_resource::<Flashes>();
        world.init_resource::<Zoom>();
        world.init_resource::<Art>();
        world.init_resource::<Assets<Image>>();
        world.run_system_once(spawn).map_err(|e| e.to_string())?;
        let who = FighterId(1);
        assert_eq!(marks(&mut world, who)?, (false, false), "marked already");
        let (standing, _) = piece_of(&mut world, who, Part::Body).ok_or("no body")?;
        let mut sim = world.resource_mut::<SimState>();
        sim.world.fighters.get_mut(1).ok_or("no enemy")?.pinned_left = 1;
        assert_eq!(marks(&mut world, who)?, (true, false), "pinned");
        let (held, _) = piece_of(&mut world, who, Part::Body).ok_or("no body")?;
        assert_ne!(held, standing, "pinned, and drawn as before");
        let (ring, _) = piece_of(&mut world, who, Part::Ring).ok_or("no ring")?;
        assert_ne!(ring, Handle::default(), "the ring has no picture");
        let mut sim = world.resource_mut::<SimState>();
        sim.world.fighters.get_mut(1).ok_or("no enemy")?.pinned_left = 0;
        world.resource_mut::<Flashes>().start(Flash::Puff(who));
        assert_eq!(marks(&mut world, who)?, (false, true), "resisting");
        Ok(())
    }

    #[test]
    fn a_landed_shove_bursts_and_raises_dust_for_a_moment() -> Result<(), String> {
        let mut world = drawn()?;
        let pin = world.resource::<SimState>().world.tuning.pin_steps;
        let who = FighterId(1);
        // Burst and dust, this many steps after the shove.
        for (age, shown) in [
            (0, (true, true)),
            (BURST_STEPS, (false, true)),
            (DUST_STEPS, (false, false)),
        ] {
            let mut sim = world.resource_mut::<SimState>();
            let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
            f.pinned_left = pin - age;
            f.knock = Vec2::new(0.15, 0.0);
            world.run_system_once(fighters).map_err(|e| e.to_string())?;
            let (_, burst) = piece_of(&mut world, who, Part::Burst).ok_or("no burst")?;
            let (_, dust) = piece_of(&mut world, who, Part::Spark(0)).ok_or("no dust")?;
            assert_eq!((burst, dust), shown, "{age} steps after");
        }
        // Pinned by a shove that knocks nowhere, there is no ground to raise dust from.
        let mut sim = world.resource_mut::<SimState>();
        let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
        f.pinned_left = pin;
        f.knock = Vec2::ZERO;
        world.run_system_once(fighters).map_err(|e| e.to_string())?;
        let (_, dust) = piece_of(&mut world, who, Part::Spark(0)).ok_or("no dust")?;
        assert!(!dust, "dust with no knock");
        Ok(())
    }

    /// Those behind hold the target back, so it travels less than the whole knock.
    #[test]
    fn the_burst_and_dust_start_where_the_shove_landed() -> Result<(), String> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let fight = World::new(&scenario, Tuning::default(), 7);
        let driver = Driver::new(&fight, 7);
        let (pin, radius) = (fight.tuning.pin_steps, fight.tuning.body_radius);
        let mut world = bevy::prelude::World::new();
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.init_resource::<Time<Fixed>>();
        world.init_resource::<Flashes>();
        world.init_resource::<FeelSettings>();
        world.init_resource::<Impact>();
        world.init_resource::<Shake>();
        world.init_resource::<Wanted>();
        world.init_resource::<Zoom>();
        world.init_resource::<Art>();
        world.init_resource::<Assets<Image>>();
        world.run_system_once(spawn).map_err(|e| e.to_string())?;
        let (who, by) = (FighterId(1), FighterId(0));
        let mut sim = world.resource_mut::<SimState>();
        sim.events = vec![Event::Pinned { who, by }];
        let hit = sim.world.fighters.get(1).ok_or("no enemy")?.pos;
        world.run_system_once(react).map_err(|e| e.to_string())?;
        let mut frames = Vec::new();
        // It has been driven half a metre of the knock's metre and a half.
        for age in [5, BURST_STEPS - 1] {
            let mut sim = world.resource_mut::<SimState>();
            let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
            f.pos = hit + Vec2::new(0.5, 0.0);
            f.prev_pos = f.pos;
            f.pinned_left = pin - age;
            f.knock = Vec2::new(0.15, 0.0);
            world.run_system_once(fighters).map_err(|e| e.to_string())?;
            let burst = placed(&mut world, who, Part::Burst).ok_or("no burst")?;
            let behind = to_pixels(hit - Vec2::new(radius, 0.0));
            let expected = snapped(behind + Vec2::new(0.0, AIM_HEIGHT), Zoom::default());
            assert_eq!(burst, expected, "{age} steps after");
            let clod = placed(&mut world, who, Part::Spark(0)).ok_or("no dust")?;
            let (from, to) = (
                to_pixels(hit).x,
                to_pixels(hit).x + to_pixels(Vec2::X).x * 0.5,
            );
            assert!(
                (from..to).contains(&clod.x),
                "{clod} not from {from} to {to}"
            );
            let (image, _) = piece_of(&mut world, who, Part::Burst).ok_or("no burst")?;
            frames.push(image);
        }
        assert_ne!(frames.first(), frames.last(), "the burst never spreads");
        Ok(())
    }

    /// Whatever is written counts as changed, and Bevy then does it all again.
    #[test]
    fn a_still_picture_is_not_written_again() -> Result<(), String> {
        type Rewritten = (
            With<Piece>,
            Or<(Changed<Sprite>, Changed<Transform>, Changed<Visibility>)>,
        );
        let mut world = drawn()?;
        let run = |world: &mut bevy::prelude::World| -> Result<usize, String> {
            world.clear_trackers();
            world.run_system_once(fighters).map_err(|e| e.to_string())?;
            let mut rewritten = world.query_filtered::<Entity, Rewritten>();
            Ok(rewritten.iter(world).count())
        };
        assert!(run(&mut world)? > 0, "nothing was drawn");
        assert_eq!(run(&mut world)?, 0, "pieces written again as they were");
        let mut sim = world.resource_mut::<SimState>();
        let f = sim.world.fighters.get_mut(1).ok_or("no enemy")?;
        f.pos += Vec2::X;
        f.prev_pos = f.pos;
        assert!(run(&mut world)? > 0, "one who moved was not drawn again");
        Ok(())
    }

    #[test]
    fn a_shove_cuts_no_air() -> Result<(), String> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let fight = World::new(&scenario, Tuning::default(), 7);
        let driver = Driver::new(&fight, 7);
        let mut world = bevy::prelude::World::new();
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.init_resource::<Time<Fixed>>();
        world.init_resource::<Flashes>();
        world.init_resource::<Zoom>();
        world.init_resource::<Art>();
        world.init_resource::<Assets<Image>>();
        world.run_system_once(spawn).map_err(|e| e.to_string())?;
        let who = FighterId(1);
        for (kind, cuts) in [(AttackKind::Quick, true), (AttackKind::Shove, false)] {
            let mut sim = world.resource_mut::<SimState>();
            sim.world.fighters.get_mut(1).ok_or("no enemy")?.stance =
                Stance::Active { kind, left: 1 };
            world.run_system_once(fighters).map_err(|e| e.to_string())?;
            let (_, shown) = piece_of(&mut world, who, Part::Swoosh(0)).ok_or("no swoosh")?;
            assert_eq!(shown, cuts, "{kind:?}");
        }
        Ok(())
    }

    #[test]
    fn shoving_and_being_pinned_are_posed() {
        let shoving = [
            Stance::WindUp {
                kind: AttackKind::Shove,
                elapsed: 3,
            },
            Stance::Active {
                kind: AttackKind::Shove,
                left: 1,
            },
        ];
        for stance in shoving {
            assert_eq!(pose(stance, false, true, 0, 14), Pose::Shove, "{stance:?}");
        }
        for stance in [Stance::Ready, Stance::Recovery { left: 3 }] {
            assert_eq!(pose(stance, true, false, 0, 14), Pose::Pinned, "{stance:?}");
        }
        // Pinned, a fighter can still guard and strike, and is drawn doing so.
        assert_eq!(pose(Stance::Guarding, true, false, 0, 14), Pose::Guard);
    }

    /// The duel drawn: #0 the person's, #1 six metres off.
    fn drawn() -> Result<bevy::prelude::World, String> {
        let scenario = by_name("duel").ok_or("no duel")?;
        let fight = World::new(&scenario, Tuning::default(), 7);
        let mut driver = Driver::new(&fight, 7);
        driver.possessed = Some(FighterId(0));
        let mut world = bevy::prelude::World::new();
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.init_resource::<Time<Fixed>>();
        world.init_resource::<Time<Real>>();
        world.init_resource::<Flashes>();
        world.init_resource::<Zoom>();
        world.init_resource::<Shake>();
        world.init_resource::<Art>();
        world.init_resource::<Assets<Image>>();
        world.run_system_once(spawn).map_err(|e| e.to_string())?;
        Ok(world)
    }

    /// Who has an arrow over them.
    fn arrows(world: &mut bevy::prelude::World) -> Result<Vec<u32>, String> {
        world.run_system_once(fighters).map_err(|e| e.to_string())?;
        let mut pieces = world.query::<(&Piece, &Visibility, &Transform)>();
        let mut over = Vec::new();
        for (piece, visibility, transform) in pieces.iter(world) {
            if piece.part != Part::Arrow || *visibility == Visibility::Hidden {
                continue;
            }
            let sim = world.resource::<SimState>();
            let f = fighter(&sim.world, piece.who).ok_or("no one")?;
            let above = transform.translation.truncate() - feet(f, 0.0);
            assert!(
                above.x.abs() < 0.5 && above.y > 18.0,
                "the arrow is at {above}"
            );
            over.push(piece.who.0);
        }
        Ok(over)
    }

    #[test]
    fn arrow_is_over_the_controlled_soldier_only() -> Result<(), String> {
        let mut world = drawn()?;
        assert_eq!(arrows(&mut world)?, [0]);
        world.resource_mut::<SimState>().driver.possessed = Some(FighterId(1));
        assert_eq!(arrows(&mut world)?, [1]);
        world.resource_mut::<SimState>().driver.possessed = None;
        assert_eq!(arrows(&mut world)?, [0_u32; 0], "an arrow while watching");
        Ok(())
    }

    #[test]
    fn the_body_higher_up_is_drawn_behind() -> Result<(), String> {
        let mut world = drawn()?;
        // The later id, which would be drawn over if level, higher and to the left.
        let mut sim = world.resource_mut::<SimState>();
        for (index, at) in [(0, Vec2::new(1.0, 0.0)), (1, Vec2::new(-1.0, 1.0))] {
            let f = sim.world.fighters.get_mut(index).ok_or("no one")?;
            (f.pos, f.prev_pos) = (at, at);
        }
        world.run_system_once(fighters).map_err(|e| e.to_string())?;
        let mut pieces = world.query::<(&Piece, &Transform)>();
        let mut body = |who| {
            pieces
                .iter(&world)
                .find(|(p, _)| p.who == FighterId(who) && p.part == Part::Body)
                .map(|(_, t)| t.translation.z)
                .ok_or("no body")
        };
        let (lower, higher) = (body(0)?, body(1)?);
        assert!(
            higher < lower,
            "higher up at {higher}, lower down at {lower}"
        );
        Ok(())
    }

    #[test]
    fn the_camera_is_brought_to_the_zoom() -> Result<(), String> {
        let mut world = bevy::prelude::World::new();
        world.init_resource::<Zoom>();
        let view = world
            .spawn((
                Camera2d,
                Projection::Orthographic(OrthographicProjection::default_2d()),
            ))
            .id();
        *world.resource_mut::<Zoom>() = Zoom::default().stepped(-1);
        world.run_system_once(lens).map_err(|e| e.to_string())?;
        match world.get::<Projection>(view) {
            Some(Projection::Orthographic(seen)) => {
                assert!(
                    (seen.scale - 1.0 / 3.0).abs() < 1e-6,
                    "scale {}",
                    seen.scale
                );
                Ok(())
            }
            _ => Err("no camera".to_string()),
        }
    }

    #[test]
    fn the_grass_covers_a_big_window_zoomed_out() -> Result<(), String> {
        let mut world = bevy::prelude::World::new();
        world.init_resource::<Art>();
        world.init_resource::<Assets<Image>>();
        world.run_system_once(setup).map_err(|e| e.to_string())?;
        let mut ground = world.query::<&Ground>();
        let furthest = ground.iter(&world).map(|g| g.0.x).fold(0.0, f32::max);
        // The camera can be half a square from the middle one, and a square
        // reaches half a square past its middle.
        let covered = furthest * 2.0 * Zoom(ZOOM_LEAST).scale();
        assert!(
            covered >= 3008.0,
            "grass across only {covered} of the window"
        );
        Ok(())
    }

    #[test]
    fn view_slides_to_a_new_body() -> Result<(), String> {
        let mut world = drawn()?;
        world.spawn((Window::default(), PrimaryWindow));
        let view = world.spawn((Camera2d, Transform::default())).id();
        // A schedule keeps the camera's memory between runs, as the program does.
        let mut frames = Schedule::default();
        frames.add_systems(camera);
        let step = Duration::from_nanos(1_000_000_000 / 60);
        let across = |world: &mut bevy::prelude::World, frames: &mut Schedule, steps: u32| {
            for _ in 0..steps {
                world.resource_mut::<Time<Real>>().advance_by(step);
                frames.run(world);
            }
            world.get::<Transform>(view).map(|t| t.translation.x)
        };
        let old = across(&mut world, &mut frames, 1).ok_or("no camera")?;
        world.resource_mut::<SimState>().driver.possessed = Some(FighterId(1));
        let began = across(&mut world, &mut frames, 1).ok_or("no camera")?;
        assert!((began - old).abs() < 1.0, "it jumped from {old} to {began}");
        let new = old + 6.0 * figure::PIXELS_PER_METRE;
        let half = across(&mut world, &mut frames, 10).ok_or("no camera")?;
        assert!(
            (half - (old + new) / 2.0).abs() < 2.0,
            "{half} after 10 steps, from {old} to {new}"
        );
        let there = across(&mut world, &mut frames, 10).ok_or("no camera")?;
        assert!(
            (there - new).abs() < 1.0,
            "{there} after 20 steps, not {new}"
        );
        // A fight started over is cut to.
        world.resource_mut::<SimState>().world.tick = 50;
        across(&mut world, &mut frames, 1);
        let mut sim = world.resource_mut::<SimState>();
        sim.world.tick = 0;
        sim.driver.possessed = Some(FighterId(0));
        let cut = across(&mut world, &mut frames, 1).ok_or("no camera")?;
        assert!((cut - old).abs() < 1.0, "slid into a new fight: {cut}");
        Ok(())
    }

    #[test]
    fn the_view_holds_when_the_cursor_leaves() {
        let window = Vec2::new(1280.0, 720.0);
        let leaning = lean(
            Some(Vec2::new(1280.0, 360.0)),
            window,
            Vec2::ZERO,
            Zoom::default(),
        );
        assert!(leaning.x > 0.0, "no lean towards the cursor");
        let held = lean(None, window, leaning, Zoom::default());
        assert_eq!(held, leaning, "the view jumped");
    }

    #[test]
    fn lower_is_in_front_for_any_ids() {
        // Five hundred, all level but the first, who is lowest, and the last, highest.
        let mut feet = vec![0.5; 500];
        if let [first, .., last] = &mut feet[..] {
            (*first, *last) = (0.0, 1.0);
        }
        let depths = layers(feet.into_iter());
        assert!(
            depths[0] > depths[499],
            "one higher up is drawn over one lower down"
        );
        assert!(depths[0] > depths[1], "nor over one a little higher");
    }

    #[test]
    fn level_fighters_have_their_own_depth() {
        let depths = layers([12.25, 12.25].into_iter());
        assert!(depths[0] < depths[1], "two bodies share a depth");
    }
}
