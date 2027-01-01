//! Arrows: those in the air, where they will come down, and those on the ground.
//!
//! A volley is hundreds of arrows landing within a few metres, so landings near
//! each other share one glow, and only those close to the person's fighter get a
//! ring each: there, which side of it to stand is a choice. Those lying near each
//! other are drawn as one pile. Nothing out of view is drawn.

use std::collections::BTreeMap;

use bevy::prelude::*;
use sim::world::World;

use super::marks::{Mark, Marks, Seen};
use super::sprites::Picture;
use super::{AIM_HEIGHT, Fallen, Zoom, fighter, snapped, to_pixels};
use crate::SimState;
use crate::figure::{self, PATCH_SIZE, PIXELS_PER_METRE};

/// Metres each way of the squares whose landings share a glow, and whose arrows on
/// the ground share a pile.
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

/// The square that holds a place in metres. A field is far smaller than an i32
/// counts, so the casts keep it.
fn square_of(metres: Vec2) -> (i32, i32) {
    let square = (metres / SQUARE).floor();
    (square.x as i32, square.y as i32)
}

/// What the arrows to be picked up are drawn as, and where: the middle of each
/// square's. Those a faded body still carries are among them.
fn lying(world: &World, fallen: &Fallen) -> Vec<(Picture, Vec2)> {
    let ground = world.field_arrows.iter().map(|at| (*at, 1));
    let mut squares: BTreeMap<(i32, i32), (Vec2, u16)> = BTreeMap::new();
    for (at, arrows) in ground.chain(fallen.quivers(world)) {
        let (sum, count) = squares.entry(square_of(at)).or_default();
        *sum += at * f32::from(arrows);
        *count = count.saturating_add(arrows);
    }
    squares
        .into_values()
        .map(|(sum, count)| {
            let picture = match count {
                0..=1 => Picture::SpentArrow,
                2..=9 => Picture::ArrowPile { big: false },
                _ => Picture::ArrowPile { big: true },
            };
            (picture, sum / f32::from(count.max(1)))
        })
        .collect()
}

/// The marks of a fight's arrows that show in `view`, in art pixels.
fn shown(world: &World, fallen: &Fallen, you: Option<Vec2>, view: Seen, zoom: Zoom) -> Vec<Mark> {
    // Half the widest picture, so that none goes while an edge of it still shows.
    let margin = PATCH_SIZE as f32 / 2.0;
    let mark = |picture: Picture, metres: Vec2, z: f32| {
        Mark::picture(picture, snapped(to_pixels(metres), zoom), z)
    };
    let from = you.unwrap_or(view.0.center() / PIXELS_PER_METRE);
    let mut squares: BTreeMap<(i32, i32), u16> = BTreeMap::new();
    let mut all = Vec::new();
    for arrow in world.projectiles.iter().filter(|a| a.arcing) {
        if you.is_some_and(|you| you.distance(arrow.landing) < CLOSE) {
            all.push(mark(Picture::Landing, arrow.landing, LANDING_Z));
            continue;
        }
        let arrows = squares.entry(square_of(arrow.landing)).or_default();
        *arrows = arrows.saturating_add(1);
    }
    all.extend(squares.into_iter().map(|(square, arrows)| {
        let at = glow_at(square);
        Mark {
            colour: Color::WHITE.with_alpha(strength(at.distance(from))),
            ..mark(Picture::Patch(level(arrows)), at, PATCH_Z)
        }
    }));
    let spent = lying(world, fallen).into_iter();
    all.extend(spent.map(|(picture, at)| mark(picture, at, SPENT_Z)));
    all.retain(|mark| view.near(mark.at, margin));
    all
}

/// Marks where arrows will land and where they lie.
pub(crate) fn arrow_marks(
    (sim, fallen): (Res<SimState>, Res<Fallen>),
    (zoom, seen): (Res<Zoom>, Res<Seen>),
    mut marks: ResMut<Marks>,
) {
    let possessed = sim.driver.possessed;
    let you = possessed.and_then(|id| fighter(&sim.world, id));
    let arrows = shown(&sim.world, &fallen, you.map(|f| f.pos), *seen, *zoom);
    marks.0.extend(arrows);
}

/// Arrows in the air: a dark shadow on the ground and the shaft above it,
/// higher the higher the arrow flies, so height can be read at a glance.
pub(crate) fn flying(sim: Res<SimState>, seen: Res<Seen>, mut gizmos: Gizmos) {
    // Longer than an arrow.
    let margin = 16.0;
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
        if !seen.near(ground, margin) && !seen.near(at, margin) {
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
    use sim::fighter::{FighterId, Side, Stance};
    use sim::scenario::by_name;
    use sim::tuning::Tuning;

    use super::*;
    use crate::draw::fallen::tests::crowd;
    use crate::draw::marks::{Drawn, Lent, lend_sprites};
    use crate::draw::sprites::Art;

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

    fn count(marks: &[Mark], picture: Picture) -> usize {
        let drawn = Drawn::Picture(picture);
        marks.iter().filter(|m| m.drawn == drawn).count()
    }

    #[test]
    fn landings_close_together_share_a_glow_but_not_close_to_you() -> Result<(), String> {
        let (here, there) = (Vec2::new(0.5, 0.5), Vec2::new(20.5, 0.5));
        let world = volley(&[here, here, here, there, there, there])?;
        let fallen = Fallen::default();
        let (you, zoom) = (Some(Vec2::ZERO), Zoom::default());
        let marks = shown(&world, &fallen, you, Seen::default(), zoom);
        assert_eq!(count(&marks, Picture::Landing), 3, "rings close to you");
        assert_eq!(count(&marks, Picture::Patch(level(3))), 1, "glows far off");
        assert_eq!(marks.len(), 4);
        Ok(())
    }

    #[test]
    fn arrows_lying_close_together_are_one_pile() -> Result<(), String> {
        let mut world = volley(&[])?;
        let heap = |x: f32, arrows: usize| vec![Vec2::new(x, 0.5); arrows];
        world.field_arrows = [heap(0.5, 1), heap(4.5, 2), heap(8.5, 9), heap(12.5, 10)].concat();
        let few = Picture::ArrowPile { big: false };
        let big = Picture::ArrowPile { big: true };
        let piles: Vec<(Picture, f32)> = lying(&world, &Fallen::default())
            .into_iter()
            .map(|(picture, at)| (picture, at.x))
            .collect();
        let want = [
            (Picture::SpentArrow, 0.5),
            (few, 4.5),
            (few, 8.5),
            (big, 12.5),
        ];
        assert_eq!(piles, want);
        // A pile is where its arrows are, not in the middle of their square.
        world.field_arrows = vec![Vec2::new(0.0, 0.5), Vec2::new(0.5, 0.0)];
        let (_, at) = lying(&world, &Fallen::default())[0];
        assert_eq!(at, Vec2::new(0.25, 0.25));
        Ok(())
    }

    #[test]
    fn the_arrows_of_a_body_that_fades_are_left_to_see() -> Result<(), String> {
        let mut world = crowd(1)?;
        world.field_arrows.clear();
        for f in &mut world.fighters {
            (f.stance, f.arrows_left) = (Stance::Down, 12);
        }
        let mut fallen = Fallen::default();
        fallen.note(&world);
        let first = world.fighters[0].pos;
        let big = Picture::ArrowPile { big: true };
        assert_eq!(
            lying(&world, &fallen),
            [(big, first)],
            "only the faded one's"
        );
        // Somebody has had them.
        world.fighters[0].arrows_left = 0;
        assert_eq!(lying(&world, &fallen), []);
        Ok(())
    }

    #[test]
    fn a_mark_shows_until_all_of_it_is_out_of_view() -> Result<(), String> {
        let mut world = volley(&[Vec2::new(20.5, 0.5)])?;
        world.field_arrows = vec![Vec2::new(-20.5, 0.5)];
        let edge = to_pixels(glow_at((10, 0))).x;
        let to = |x: f32| {
            let view = Seen(Rect::new(0.0, -100.0, x, 100.0));
            shown(&world, &Fallen::default(), None, view, Zoom::default()).len()
        };
        assert_eq!(to(edge - 20.0), 1, "half in view");
        assert_eq!(to(edge - 30.0), 0, "out of view");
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
        world.init_resource::<Fallen>();
        world.init_resource::<Seen>();
        world.init_resource::<Marks>();
        let on_screen = |world: &mut bevy::prelude::World| {
            world
                .run_system_once(arrow_marks)
                .and_then(|()| world.run_system_once(lend_sprites))
                .map_err(|e| e.to_string())?;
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
