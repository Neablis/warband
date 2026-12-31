//! Sprites for the ground and the fighters, blended between steps, and the camera.

use std::time::Duration;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use sim::troops::TroopKind;
use sim::world::World;

use crate::SimState;
use crate::feel::{Flash, Flashes, Shake};
use crate::figure::{self, BowState, Look, Pose};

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

mod sprites;

use sprites::Picture;
pub(crate) use sprites::{Art, Ground, Part, Piece, projectiles, setup, spawn};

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
    let zoom = *zoom;
    let depths = layers_of(&sim.world, alpha, zoom);
    let frame = PieceFrame {
        sim: &sim,
        flashes: &flashes,
        zoom,
        alpha,
        depths: &depths,
    };
    for (piece, mut sprite, mut transform, mut visibility) in &mut pieces {
        frame.place(
            piece,
            &mut sprite,
            &mut transform,
            &mut visibility,
            &mut art,
            &mut images,
        );
    }
}

/// One drawn frame, shared by every piece placed in it.
struct PieceFrame<'a> {
    sim: &'a SimState,
    flashes: &'a Flashes,
    zoom: Zoom,
    alpha: f32,
    depths: &'a [f32],
}

impl PieceFrame<'_> {
    /// Places one sprite part of one fighter for this frame.
    fn place(
        &self,
        piece: &Piece,
        sprite: &mut Mut<Sprite>,
        transform: &mut Mut<Transform>,
        visibility: &mut Mut<Visibility>,
        art: &mut Art,
        images: &mut Assets<Image>,
    ) {
        let (sim, flashes, zoom, alpha, depths) =
            (self.sim, self.flashes, self.zoom, self.alpha, self.depths);
        let tuning = &sim.world.tuning;
        let Some(f) = fighter(&sim.world, piece.who) else {
            visibility.set_if_neq(Visibility::Hidden);
            return;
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
            return;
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
                show(sprite, art.get(Picture::Ring, images));
                (at, -450.0)
            }
            Part::Puff => {
                let age = flashes.age(Flash::Puff(f.id));
                show(sprite, art.get(Picture::Puff, images));
                // It lifts off the ground, in front of the bodies and under the bars.
                let rise = f32::from(age.unwrap_or(0) / 3);
                (at + Vec2::new(0.0, 3.0 + rise), 40.0)
            }
            // Over its owner's bars, and in their order with everyone else's.
            Part::Arrow => {
                shown = !down && sim.driver.possessed == Some(f.id);
                show(sprite, art.get(Picture::Arrow, images));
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
                show(sprite, art.get(Picture::Body(look, pose, flash), images));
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
                    show(sprite, art.get(Picture::Bow(look, turn, state), images));
                    let out = 0.55 * figure::PIXELS_PER_METRE;
                    let at = snapped(hand + direction * out, zoom);
                    (at, depth + 0.0002 * behind)
                } else {
                    show(
                        sprite,
                        art.get(Picture::Weapon(look, turn, hold.tip_flash), images),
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
                show(sprite, art.get(Picture::Shield(look, flash), images));
                (
                    snapped(hand + shield_from_hand(f, hold.shield_out), zoom),
                    depth + 0.0001 * behind,
                )
            }
            Part::Burst => {
                let age = shoved.unwrap_or(0);
                let frame = u8::try_from(age * u16::from(figure::BURST_FRAMES) / BURST_STEPS);
                show(sprite, art.get(Picture::Burst(frame.unwrap_or(0)), images));
                // Left where the blow was, on the shover's side of the body.
                let back = f.knock.normalize_or_zero() * tuning.body_radius;
                let from = flashes.shoved_at(f.id).unwrap_or(f.pos) - back;
                let at = to_pixels(from) + Vec2::new(0.0, AIM_HEIGHT);
                (snapped(at, zoom), 401.0)
            }
            Part::Spark(n) if flashes.shows(Flash::Shield(f.id)) => {
                // Flying out from the shield for as long as it is lit.
                speck(sprite, Color::srgb_u8(255, 240, 150), 2.0);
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
                speck(sprite, Color::srgb_u8(214, 188, 130), size);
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
                    sprite,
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

#[cfg(test)]
#[path = "../draw_tests.rs"]
mod tests;
