//! Sprites for the ground and the fighters, blended between steps, and the camera.

use std::time::Duration;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::fighter::{AttackKind, Fighter, FighterId, Side, Stance};
use sim::world::World;

use crate::SimState;
use crate::feel::Shake;
use crate::figure::{self, Pose};

/// The least and most screen pixels to one pixel of art.
const ZOOM_LEAST: u8 = 1;
const ZOOM_MOST: u8 = 4;
/// What one fighter is drawn over the next by. More than the parts of one picture
/// are apart, and more than rounding can lose.
pub(super) const RANK_DEPTH: f32 = 1e-3;
/// Art pixels above the feet that weapons, shields and aim are centred on.
pub(crate) const AIM_HEIGHT: f32 = 6.0;
/// Side of one square of grass.
const TILE: f32 = 128.0;
/// Squares of grass each way from the middle one: enough for a big window zoomed out.
const TILES: i8 = 12;
/// A fighter of this level or higher is drawn as a champion.
pub(super) const CHAMPION: u8 = 9;
/// How far the camera leans towards the cursor, and no further than `LEAN_MOST` pixels.
const LEAN: f32 = 0.2;
const LEAN_MOST: f32 = 32.0;
/// How long the view takes to slide to another body: 20 steps at full speed.
/// It is real time, so that Tab in a held fight still gets there.
const SLIDE: Duration = Duration::from_nanos(20 * (1_000_000_000 / 60));
/// Art pixels from the feet to the middle of the arrow.
pub(super) const ARROW_HEIGHT_OVER: f32 = 23.0;
pub(super) const SWOOSH_DOTS: u8 = 7;
/// Sparks thrown off a shield that blocks, and clods in the dust behind one who is
/// shoved.
pub(super) const SPARKS: u8 = 8;
/// Steps after a shove lands that its burst, and its dust, are on screen.
pub(super) const BURST_STEPS: u16 = 18;
pub(super) const DUST_STEPS: u16 = 30;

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

/// How far the arrow keys have panned the view from the followed
/// fighter, in art pixels. A new fight or a new body recentres it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Pan(pub Vec2);

/// Furthest a pan may stray from the followed fighter, art pixels.
const PAN_MOST: f32 = 4096.0;

impl Pan {
    /// Panned `dir` (screen way: up is +y) for `seconds`, at most of
    /// a window a second whatever the zoom, and no further than
    /// `PAN_MOST` from the fighter.
    pub(crate) fn moved(self, dir: Vec2, seconds: f32, window: Vec2, zoom: Zoom) -> Pan {
        let speed = window.max_element() / zoom.scale() * 0.8;
        Pan((self.0 + dir.normalize_or_zero() * speed * seconds).clamp_length_max(PAN_MOST))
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
fn layers_of(world: &World, alpha: f32, zoom: Zoom) -> Vec<f32> {
    layers(
        world
            .fighters
            .iter()
            .map(|f| snapped(feet(f, alpha), zoom).y),
    )
}

/// `layers_of` this frame, for whatever is drawn in the order of the bodies.
#[derive(Resource, Default)]
pub(crate) struct Layers(pub(super) Vec<f32>);

impl Layers {
    pub(crate) fn of(&self, who: FighterId) -> f32 {
        let place = usize::try_from(who.0).ok();
        let depth = place.and_then(|i| self.0.get(i));
        depth.copied().unwrap_or_default()
    }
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

mod arrows;
pub mod canopy;
mod fallen;
mod marks;
mod place;
mod sprites;
pub(crate) mod terrain;

pub(crate) use place::fighters;

pub(crate) use arrows::{arrow_marks, flying};
#[cfg(test)]
pub(crate) use fallen::tests::crowd;
pub(crate) use fallen::{Fallen, note_fallen};
#[cfg(test)]
pub(crate) use marks::Drawn;
pub(crate) use marks::{Mark, Marks, Seen, lend_sprites};
pub(crate) use sprites::{Art, Ground, setup, spawn};
#[cfg(test)]
pub(crate) use sprites::{Part, Picture, Piece};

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
pub(super) fn facing(f: &Fighter) -> (f32, f32) {
    let side = if f.facing.x >= 0.0 { 1.0 } else { -1.0 };
    (f.facing.y.atan2(f.facing.x), side)
}

/// The direction of the weapon's picture nearest to `angle`, and its number.
pub(super) fn turn_of(angle: f32) -> (u8, Vec2) {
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
pub(super) fn show(sprite: &mut Mut<Sprite>, image: Handle<Image>) {
    sprite
        .reborrow()
        .map_unchanged(|s| &mut s.image)
        .set_if_neq(image);
}

/// Where the shield is from the hand, in pixels.
pub(super) fn shield_from_hand(f: &Fighter, shield_out: f32) -> Vec2 {
    // Seen from a little above, what is out in front is less far up the screen.
    let out = f.facing * shield_out * figure::PIXELS_PER_METRE;
    let sag = if matches!(f.stance, Stance::Staggered { .. } | Stance::Broken { .. }) {
        5.0
    } else {
        2.0
    };
    Vec2::new(out.x, out.y * 0.6 - sag)
}

pub(super) fn pose(
    stance: Stance,
    pinned: bool,
    moving: bool,
    tick: u32,
    quick_windup: u16,
) -> Pose {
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

/// End-of-battle celebration: standing victors hop in place,
/// staggered by id so the army does not bounce as one. Art pixels
/// above the feet; 0 for losers, the down, and undecided battles.
/// Losers need no view trick: the sim routs them and they run.
pub(super) fn cheer_hop(winner: Option<Side>, f: &Fighter, tick: u32) -> f32 {
    if winner != Some(f.side) || f.stance == Stance::Down || f.routed {
        return 0.0;
    }
    // One hop every 24 steps (0.4s), triangle wave, phase by id.
    let phase = (tick.wrapping_add(f.id.0.wrapping_mul(7)) % 24) as f32 / 24.0;
    let triangle = 1.0 - (2.0 * phase - 1.0).abs();
    triangle * 3.0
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
    (shake, mut view, mut pan): (Res<Shake>, ResMut<Seen>, ResMut<Pan>),
    mut seen: Local<Watched>,
) {
    // A new fight is cut to, not slid to, and the pan recentres.
    if sim.world.tick < seen.tick {
        *pan = Pan::default();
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
        *pan = Pan::default();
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
    let at = snapped(
        middle + pan.0 + seen.leaning + to_pixels(shake.offset()),
        zoom,
    );
    camera.translation = at.extend(camera.translation.z);
    view.0 = Rect::from_center_size(at, window.size() / zoom.scale());
    let under = (at / TILE).round() * TILE;
    for (Ground(offset), mut transform) in &mut grass {
        transform.translation = (under + *offset).extend(transform.translation.z);
    }
}

#[cfg(test)]
#[path = "../draw_tests.rs"]
mod tests;
