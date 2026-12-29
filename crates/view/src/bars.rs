//! Health, guard and stamina, always under each fighter.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use sim::fighter::FighterId;
use sim::power::stat_mult;

use crate::SimState;
use crate::draw::{feet, snapped};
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
    who: FighterId,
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
    flashes: Res<Flashes>,
    mut bars: Query<(&BarSprite, &mut Sprite, &mut Transform)>,
) {
    let tuning = &sim.world.tuning;
    for (bar, mut sprite, mut transform) in &mut bars {
        let Some(f) = sim.world.fighters.iter().find(|f| f.id == bar.who) else {
            continue;
        };
        let mult = stat_mult(f.level);
        let at = feet(f, time.overstep_fraction());
        let (colour, width, height, below, z) = match bar.bar {
            Bar::Back => (Color::srgb_u8(24, 16, 28), LENGTH + 2.0, 7.0, 5.0, 500.0),
            Bar::Health => (
                Color::srgb_u8(216, 72, 64),
                filled(f.health, tuning.max_health * mult),
                1.0,
                3.0,
                501.0,
            ),
            Bar::Guard => (
                Color::srgb_u8(232, 192, 80),
                filled(f.guard, tuning.max_guard * mult),
                1.0,
                5.0,
                501.0,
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
                (colour, width, 1.0, 7.0, 501.0)
            }
        };
        *sprite = Sprite::from_color(colour, Vec2::new(width, height));
        let left = match bar.bar {
            Bar::Back => -(LENGTH + 2.0) / 2.0,
            Bar::Health | Bar::Guard | Bar::Stamina => -LENGTH / 2.0,
        };
        transform.translation = snapped(at + Vec2::new(left, -below)).extend(z);
    }
}
