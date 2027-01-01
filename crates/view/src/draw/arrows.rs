//! Arrows: those in the air, where they will come down, and those on the ground.
//!
//! A volley is hundreds of arrows landing within a few metres, so landings near
//! each other share one glow, and only those close to the person's fighter get a
//! ring each: there, which side of it to stand is a choice. Nothing out of view
//! is drawn.

use std::collections::BTreeMap;

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use sim::world::World;

use super::sprites::{Art, Picture};
use super::{AIM_HEIGHT, Zoom, fighter, show, snapped, to_pixels};
use crate::SimState;
use crate::figure::{self, PATCH_SIZE, PIXELS_PER_METRE};

/// Metres each way of the squares whose landings share a glow.
const SQUARE: f32 = 2.0;
/// Within this many metres of the person's fighter, each landing has its own ring.
const CLOSE: f32 = 3.0;
/// A glow is at full strength to here, and fades over the metres after it, to no
/// less than `FAINTEST`: a far volley may still be falling on your own side.
const CLEAR: f32 = 12.0;
const FADES_OVER: f32 = 20.0;
const FAINTEST: f32 = 0.45;

/// Under the shadows at -500, and over blood at -860.
const PATCH_Z: f32 = -600.0;
/// Over trees and houses at -400, so that it can be found, and under every body.
const SPENT_Z: f32 = -390.0;
/// Over the crowd and its bars.
const LANDING_Z: f32 = 900.0;

/// One picture to show in a frame.
#[derive(Clone, Copy, PartialEq)]
struct Shown {
    picture: Picture,
    /// Its middle, in art pixels.
    at: Vec2,
    z: f32,
    alpha: f32,
}

/// The strength of glow for this many arrows, from 0.
fn level(arrows: u16) -> u8 {
    match arrows {
        0..=1 => 0,
        2..=4 => 1,
        5..=8 => 2,
        _ => 3,
    }
}

/// How much of a glow is left this many metres away.
fn strength(metres: f32) -> f32 {
    (1.0 - (metres - CLEAR) / FADES_OVER).clamp(FAINTEST, 1.0)
}

/// The middle of a square's glow, in metres. Each is a little off its square's
/// middle, always the same way, so that they do not stand in rows.
fn glow_at((x, y): (i32, i32)) -> Vec2 {
    // From -5 to 5 art pixels.
    let nudge = |a: i32, b: i32| {
        let mixed = x.wrapping_mul(a).wrapping_add(y.wrapping_mul(b));
        (mixed.rem_euclid(11) - 5) as f32 / PIXELS_PER_METRE
    };
    (Vec2::new(x as f32, y as f32) + 0.5) * SQUARE + Vec2::new(nudge(7, 3), nudge(5, 8))
}

/// The marks of a fight's arrows that show in `view`, in art pixels.
fn shown(world: &World, you: Option<Vec2>, view: Rect) -> Vec<Shown> {
    // Half the widest picture, so that none goes while an edge of it still shows.
    let view = view.inflate(PATCH_SIZE as f32 / 2.0);
    let from = you.unwrap_or(view.center() / PIXELS_PER_METRE);
    let mut squares: BTreeMap<(i32, i32), u16> = BTreeMap::new();
    let mut all = Vec::new();
    for arrow in world.projectiles.iter().filter(|a| a.arcing) {
        if you.is_some_and(|you| you.distance(arrow.landing) < CLOSE) {
            all.push(Shown {
                picture: Picture::Landing,
                at: to_pixels(arrow.landing),
                z: LANDING_Z,
                alpha: 1.0,
            });
            continue;
        }
        // A field is far smaller than an i32 counts, so the casts keep it.
        let square = (arrow.landing / SQUARE).floor();
        let arrows = squares
            .entry((square.x as i32, square.y as i32))
            .or_default();
        *arrows = arrows.saturating_add(1);
    }
    all.extend(squares.into_iter().map(|(square, arrows)| {
        let at = glow_at(square);
        Shown {
            picture: Picture::Patch(level(arrows)),
            at: to_pixels(at),
            z: PATCH_Z,
            alpha: strength(at.distance(from)),
        }
    }));
    all.extend(world.field_arrows.iter().map(|at| Shown {
        picture: Picture::SpentArrow,
        at: to_pixels(*at),
        z: SPENT_Z,
        alpha: 1.0,
    }));
    all.retain(|mark| view.contains(mark.at));
    all
}

/// What the camera sees, in art pixels.
fn view_of(camera: &Transform, window: &Window, zoom: Zoom) -> Rect {
    Rect::from_center_size(camera.translation.truncate(), window.size() / zoom.scale())
}

/// A sprite lent to whichever mark needs one this frame.
#[derive(Component)]
pub(crate) struct Lent;

/// Shows where arrows will land and where they lie.
pub(crate) fn marks(
    mut commands: Commands,
    (sim, zoom): (Res<SimState>, Res<Zoom>),
    (mut art, mut images): (ResMut<Art>, ResMut<Assets<Image>>),
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<&Transform, (With<Camera2d>, Without<Lent>)>,
    mut lent: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<Lent>>,
) {
    let possessed = sim.driver.possessed;
    let you = possessed.and_then(|id| fighter(&sim.world, id));
    let view = view_of(&camera, &window, *zoom);
    let mut wanted = shown(&sim.world, you.map(|f| f.pos), view).into_iter();
    for (mut sprite, mut transform, mut visibility) in &mut lent {
        let Some(mark) = wanted.next() else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        show(&mut sprite, art.get(mark.picture, &mut images));
        sprite
            .reborrow()
            .map_unchanged(|s| &mut s.color)
            .set_if_neq(Color::WHITE.with_alpha(mark.alpha));
        transform
            .reborrow()
            .map_unchanged(|t| &mut t.translation)
            .set_if_neq(snapped(mark.at, *zoom).extend(mark.z));
        visibility.set_if_neq(Visibility::Inherited);
    }
    for mark in wanted {
        let mut sprite = Sprite::from_image(art.get(mark.picture, &mut images));
        sprite.color = Color::WHITE.with_alpha(mark.alpha);
        let at = snapped(mark.at, *zoom).extend(mark.z);
        commands.spawn((Lent, sprite, Transform::from_translation(at)));
    }
}

/// Arrows in the air: a dark shadow on the ground and the shaft above it,
/// higher the higher the arrow flies, so height can be read at a glance.
pub(crate) fn flying(
    (sim, zoom): (Res<SimState>, Res<Zoom>),
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<&Transform, With<Camera2d>>,
    mut gizmos: Gizmos,
) {
    // Longer than an arrow.
    let view = view_of(&camera, &window, *zoom).inflate(16.0);
    for arrow in &sim.world.projectiles {
        let ground = to_pixels(arrow.pos);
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
        if !view.contains(ground) && !view.contains(at) {
            continue;
        }
        // The shadow: small and tight for a flat shot, wide under an arc.
        let shadow = if arrow.arcing { 6.0 } else { 3.0 };
        gizmos.line_2d(
            ground + Vec2::new(-shadow, 0.0),
            ground + Vec2::new(shadow, 0.0),
            Color::srgba(0.0, 0.0, 0.0, 0.45),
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
    use sim::arrows::Projectile;
    use sim::driver::Driver;
    use sim::fighter::{FighterId, Side};
    use sim::scenario::by_name;
    use sim::tuning::Tuning;

    use super::*;

    /// A fight with arrows about to land at `landings`, in metres.
    fn volley(landings: &[Vec2]) -> Result<World, String> {
        let duel = by_name("duel").ok_or("no duel")?;
        let mut world = World::new(&duel, Tuning::default(), 7);
        world.projectiles = landings
            .iter()
            .map(|&landing| Projectile {
                by: FighterId(0),
                side: Side::Blue,
                pos: landing,
                height: 5.0,
                vel: Vec2::ZERO,
                arcing: true,
                landing,
                start: Vec2::ZERO,
                left: 30,
                flight: 72,
                level: 1,
                damage_mult: 1.0,
                damage: 1.0,
                guard_damage: 1.0,
                pierce_share: 0.0,
                stamina_refund: 0.0,
            })
            .collect();
        Ok(world)
    }

    /// Wide enough for every landing in these tests.
    fn wide() -> Rect {
        Rect::from_center_size(Vec2::ZERO, Vec2::splat(2_000.0))
    }

    fn count(marks: &[Shown], picture: Picture) -> usize {
        marks.iter().filter(|m| m.picture == picture).count()
    }

    #[test]
    fn landings_close_together_share_a_glow_but_not_close_to_you() -> Result<(), String> {
        let (here, there) = (Vec2::new(0.5, 0.5), Vec2::new(20.5, 0.5));
        let world = volley(&[here, here, here, there, there, there])?;
        let marks = shown(&world, Some(Vec2::ZERO), wide());
        assert_eq!(count(&marks, Picture::Landing), 3, "rings close to you");
        assert_eq!(count(&marks, Picture::Patch(level(3))), 1, "glows far off");
        assert_eq!(marks.len(), 4);
        Ok(())
    }

    #[test]
    fn a_mark_shows_until_all_of_it_is_out_of_view() -> Result<(), String> {
        let mut world = volley(&[Vec2::new(20.5, 0.5)])?;
        world.field_arrows = vec![Vec2::new(-20.5, 0.5)];
        let edge = to_pixels(glow_at((10, 0))).x;
        let to = |x: f32| Rect::new(0.0, -100.0, x, 100.0);
        assert_eq!(
            shown(&world, None, to(edge - 20.0)).len(),
            1,
            "half in view"
        );
        assert_eq!(shown(&world, None, to(edge - 30.0)).len(), 0, "out of view");
        Ok(())
    }

    #[test]
    fn a_volley_that_has_landed_leaves_no_mark() -> Result<(), String> {
        let fight = volley(&[Vec2::new(5.0, 0.0), Vec2::new(-5.0, 0.0)])?;
        let mut world = bevy::prelude::World::new();
        world.init_resource::<Art>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Zoom>();
        let driver = Driver::new(&fight, 7);
        world.insert_resource(SimState {
            world: fight,
            driver,
            events: Vec::new(),
        });
        world.spawn((Window::default(), PrimaryWindow));
        world.spawn((Camera2d, Transform::default()));
        let on_screen = |world: &mut bevy::prelude::World| {
            world.run_system_once(marks).map_err(|e| e.to_string())?;
            let mut lent = world.query_filtered::<&Visibility, With<Lent>>();
            let seen = lent.iter(world).filter(|v| **v != Visibility::Hidden);
            Ok::<_, String>(seen.count())
        };
        assert_eq!(on_screen(&mut world)?, 2);
        world.resource_mut::<SimState>().world.projectiles.pop();
        assert_eq!(on_screen(&mut world)?, 1, "one has landed");
        Ok(())
    }
}
