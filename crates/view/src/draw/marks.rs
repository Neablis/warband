//! Sprites for what comes and goes: sparks, rings, swings, bars, and the marks of
//! arrows. At any moment almost nobody needs one, so they share a pool that grows
//! to the most ever shown at once, instead of everyone keeping their own hidden.

use bevy::prelude::*;

use super::show;
use super::sprites::{Art, Picture};

/// What the camera sees, in art pixels. Everything, until there is a camera.
#[derive(Resource, Clone, Copy)]
pub(crate) struct Seen(pub(crate) Rect);

impl Default for Seen {
    fn default() -> Self {
        Seen(Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(1e6)))
    }
}

impl Seen {
    /// Whether something at `at` that reaches no more than `margin` from there can
    /// show.
    pub(crate) fn near(self, at: Vec2, margin: f32) -> bool {
        self.0.inflate(margin).contains(at)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Drawn {
    Picture(Picture),
    /// A plain block of this size.
    Block(Vec2),
}

/// One thing to show this frame.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Mark {
    pub(crate) drawn: Drawn,
    pub(crate) colour: Color,
    /// Its middle, in art pixels, already `snapped`.
    pub(crate) at: Vec2,
    pub(crate) z: f32,
}

impl Mark {
    pub(super) fn picture(picture: Picture, at: Vec2, z: f32) -> Mark {
        Mark {
            drawn: Drawn::Picture(picture),
            colour: Color::WHITE,
            at,
            z,
        }
    }

    pub(crate) fn block(colour: Color, size: Vec2, at: Vec2, z: f32) -> Mark {
        Mark {
            drawn: Drawn::Block(size),
            colour,
            at,
            z,
        }
    }
}

/// All there is to show this frame. `lend_sprites` empties it.
#[derive(Resource, Default)]
pub(crate) struct Marks(pub(crate) Vec<Mark>);

/// A sprite lent to whichever mark needs one this frame.
#[derive(Component)]
pub(crate) struct Lent;

/// Puts the frame's marks on screen, and hides the sprites left over.
pub(crate) fn lend_sprites(
    mut commands: Commands,
    mut marks: ResMut<Marks>,
    (mut art, mut images): (ResMut<Art>, ResMut<Assets<Image>>),
    mut lent: Query<(&mut Sprite, &mut Transform, &mut Visibility), With<Lent>>,
) {
    let mut wanted = marks.0.drain(..);
    let mut look = |mark: &Mark| match mark.drawn {
        Drawn::Picture(picture) => (art.get(picture, &mut images), None),
        Drawn::Block(size) => (Handle::default(), Some(size)),
    };
    for (mut sprite, mut transform, mut visibility) in &mut lent {
        let Some(mark) = wanted.next() else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (image, size) = look(&mark);
        show(&mut sprite, image);
        if sprite.color != mark.colour || sprite.custom_size != size {
            sprite.color = mark.colour;
            sprite.custom_size = size;
        }
        transform
            .reborrow()
            .map_unchanged(|t| &mut t.translation)
            .set_if_neq(mark.at.extend(mark.z));
        visibility.set_if_neq(Visibility::Inherited);
    }
    for mark in wanted {
        let (image, custom_size) = look(&mark);
        let sprite = Sprite {
            image,
            custom_size,
            color: mark.colour,
            ..default()
        };
        let at = Transform::from_translation(mark.at.extend(mark.z));
        commands.spawn((Lent, sprite, at));
    }
}
