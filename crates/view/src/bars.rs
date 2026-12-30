//! Health, guard and stamina, always under each fighter.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use sim::fighter::FighterId;
use sim::power::stat_mult;

use crate::SimState;
use crate::draw::{Zoom, feet, fighter, layers_of, snapped};
use crate::feel::{Flash, Flashes};

/// Pixels a full bar is long.
const LENGTH: f32 = 18.0;

#[derive(Clone, Copy)]
enum Bar {
    Back,
    Health,
    Guard,
    Stamina,
}

#[derive(Component)]
pub(crate) struct BarSprite {
    pub(crate) who: FighterId,
    bar: Bar,
}

pub(crate) fn spawn(commands: &mut Commands, who: FighterId) {
    for bar in [Bar::Back, Bar::Health, Bar::Guard, Bar::Stamina] {
        commands.spawn((
            BarSprite { who, bar },
            Sprite::default(),
            Anchor::CENTER_LEFT,
            Transform::default(),
        ));
    }
}

/// Above every body, in the order of the bodies: `depth` is the body's. One
/// fighter's bars are wholly over or under another's.
pub(crate) fn bar_z(depth: f32, back: bool) -> f32 {
    let fill = if back { 0.0 } else { 1e-4 };
    50.0 + depth + fill
}

/// Whole pixels of a bar to fill. Anything left at all shows one.
fn filled(value: f32, max: f32) -> f32 {
    if value <= 0.0 || max <= 0.0 {
        return 0.0;
    }
    (value / max * LENGTH).round().clamp(1.0, LENGTH)
}

pub(crate) fn draw(
    sim: Res<SimState>,
    time: Res<Time<Fixed>>,
    (flashes, zoom): (Res<Flashes>, Res<Zoom>),
    mut bars: Query<(&BarSprite, &mut Sprite, &mut Transform)>,
) {
    let tuning = &sim.world.tuning;
    let zoom = *zoom;
    let depths = layers_of(&sim.world, time.overstep_fraction(), zoom);
    for (bar, mut sprite, mut transform) in &mut bars {
        let Some(f) = fighter(&sim.world, bar.who) else {
            continue;
        };
        let mult = stat_mult(f.level);
        let at = snapped(feet(f, time.overstep_fraction()), zoom);
        let (colour, width, height, below) = match bar.bar {
            Bar::Back => (Color::srgb_u8(24, 16, 28), LENGTH + 2.0, 7.0, 5.0),
            Bar::Health => (
                Color::srgb_u8(216, 72, 64),
                filled(f.health, tuning.max_health * mult),
                1.0,
                3.0,
            ),
            Bar::Guard => (
                Color::srgb_u8(232, 192, 80),
                filled(f.guard, tuning.max_guard * mult),
                1.0,
                5.0,
            ),
            Bar::Stamina => {
                let tired = flashes.shows(Flash::Stamina(f.id));
                let (colour, width) = if tired {
                    // Lit end to end, so that it shows even with nothing left.
                    (Color::WHITE, LENGTH)
                } else {
                    (
                        Color::srgb_u8(96, 184, 80),
                        filled(f.stamina, tuning.max_stamina),
                    )
                };
                (colour, width, 1.0, 7.0)
            }
        };
        *sprite = Sprite::from_color(colour, Vec2::new(width, height));
        let left = match bar.bar {
            Bar::Back => -(LENGTH + 2.0) / 2.0,
            Bar::Health | Bar::Guard | Bar::Stamina => -LENGTH / 2.0,
        };
        let depth = usize::try_from(f.id.0).ok().and_then(|i| depths.get(i));
        let depth = depth.copied().unwrap_or_default();
        let z = bar_z(depth, matches!(bar.bar, Bar::Back));
        transform.translation = snapped(at + Vec2::new(left, -below), zoom).extend(z);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::layers;

    #[test]
    fn overlapping_bars_do_not_interleave() {
        // Level with each other, at the back of five hundred and at the front.
        let depths = layers(std::iter::repeat_n(0.0, 500));
        for pair in depths.windows(2) {
            let &[a, b] = pair else { continue };
            assert!(
                bar_z(a, false) < bar_z(b, true),
                "one fighter's fill shows through the other's bar at {a}"
            );
            assert!(bar_z(a, true) < bar_z(a, false));
        }
    }
}
