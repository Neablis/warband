//! What the rules see, drawn over the fight: how far and how wide each attack
//! reaches, what a guard covers, and what each AI means to do.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use sim::ai::Intent;
use sim::fighter::{AttackKind, Fighter, FighterId, Stance};

use crate::SimState;
use crate::draw::{AIM_HEIGHT, feet, to_pixels};

/// Art pixels above the feet that an intent is written.
const INTENT_HEIGHT: f32 = 24.0;

/// Whether the overlays are drawn.
#[derive(Resource, Default)]
pub struct Overlays(pub bool);

/// The words over one fighter's head.
#[derive(Component)]
pub(crate) struct IntentText(FighterId);

/// The rotation that centres an arc of `arc` radians on `facing`. Bevy starts an
/// arc straight up and runs it anticlockwise.
fn arc_start(facing: Vec2, arc: f32) -> f32 {
    facing.to_angle() - FRAC_PI_2 - arc / 2.0
}

fn words(intent: Intent) -> &'static str {
    match intent {
        Intent::Approach => "approach",
        Intent::Circle => "circle",
        Intent::BackOff => "back off",
        Intent::Block => "block",
        Intent::Dodge => "dodge",
        Intent::Strike => "strike",
        Intent::Punish => "punish",
        Intent::Feint => "feint",
        Intent::HangBack => "hang back",
    }
}

/// Which attack's arc to show: the one under way, or else the quick.
fn shown(f: &Fighter) -> AttackKind {
    match f.stance {
        Stance::WindUp { kind, .. } | Stance::Active { kind, .. } => kind,
        Stance::Ready
        | Stance::Guarding
        | Stance::Recovery { .. }
        | Stance::Staggered { .. }
        | Stance::Dodging { .. }
        | Stance::Broken { .. }
        | Stance::Down => AttackKind::Quick,
    }
}

fn arc(gizmos: &mut Gizmos, centre: Vec2, facing: Vec2, degrees: f32, radius: f32, colour: Color) {
    let angle = degrees.to_radians();
    let start = arc_start(facing, angle);
    gizmos.arc_2d(
        Isometry2d::new(centre, Rot2::radians(start)),
        angle,
        radius,
        colour,
    );
    // The sides, unless it goes all the way round.
    if degrees < 360.0 {
        for turn in [-0.5, 0.5] {
            let edge = Vec2::from_angle(facing.to_angle() + turn * angle);
            gizmos.line_2d(centre, centre + edge * radius, colour);
        }
    }
}

pub(crate) fn arcs(
    on: Res<Overlays>,
    sim: Res<SimState>,
    time: Res<Time<Fixed>>,
    mut gizmos: Gizmos,
) {
    if !on.0 {
        return;
    }
    let tuning = &sim.world.tuning;
    for f in &sim.world.fighters {
        if f.stance == Stance::Down {
            continue;
        }
        // Around the body's middle on screen, where aim is taken from.
        let centre = feet(f, time.overstep_fraction()) + Vec2::new(0.0, AIM_HEIGHT);
        let numbers = match shown(f) {
            AttackKind::Quick => &tuning.quick,
            AttackKind::Heavy => &tuning.heavy,
        };
        // A blow lands on a body whose edge is inside this.
        let reach = to_pixels(Vec2::new(numbers.reach, 0.0)).x;
        let red = Color::srgb(1.0, 0.35, 0.25);
        arc(&mut gizmos, centre, f.facing, numbers.arc_deg, reach, red);
        let near = to_pixels(Vec2::new(tuning.body_radius * 2.0, 0.0)).x;
        let yellow = if f.stance == Stance::Guarding {
            Color::srgb(1.0, 0.9, 0.2)
        } else {
            Color::srgba(1.0, 0.9, 0.2, 0.25)
        };
        arc(
            &mut gizmos,
            centre,
            f.facing,
            tuning.guard_arc_deg,
            near,
            yellow,
        );
    }
}

pub(crate) fn intents(
    mut commands: Commands,
    on: Res<Overlays>,
    sim: Res<SimState>,
    time: Res<Time<Fixed>>,
    camera: Single<&Projection, With<Camera2d>>,
    mut texts: Query<(&IntentText, &mut Text2d, &mut Transform, &mut Visibility)>,
    mut written: Local<usize>,
) {
    for f in sim.world.fighters.iter().skip(*written) {
        commands.spawn((
            IntentText(f.id),
            Text2d::default(),
            TextFont::from_font_size(14.0),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    *written = (*written).max(sim.world.fighters.len());
    // Letters are drawn at screen size, not at the size of the art.
    let scale = match *camera {
        Projection::Orthographic(projection) => projection.scale,
        Projection::Perspective(_) | Projection::Custom(_) => 1.0,
    };
    for (IntentText(who), mut text, mut transform, mut visibility) in &mut texts {
        let index = usize::try_from(who.0).ok();
        let f = index.and_then(|i| sim.world.fighters.get(i));
        let mind = index.and_then(|i| sim.driver.minds.get(i));
        // The person's own fighter has no intent of the AI's.
        let (Some(f), Some(mind)) = (f, mind) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        if !on.0 || f.stance == Stance::Down || sim.driver.possessed == Some(*who) {
            *visibility = Visibility::Hidden;
            continue;
        }
        *visibility = Visibility::Inherited;
        text.0 = words(mind.intent).to_owned();
        let at = feet(f, time.overstep_fraction()) + Vec2::new(0.0, INTENT_HEIGHT);
        transform.translation = at.extend(600.0);
        transform.scale = Vec3::splat(scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_is_centred_on_the_facing() {
        for facing in [Vec2::X, Vec2::NEG_X, Vec2::new(0.6, -0.8)] {
            let arc = 2.0;
            // Where Bevy puts the middle of an arc started at this rotation.
            let middle = Vec2::from_angle(arc_start(facing, arc) + arc / 2.0).rotate(Vec2::Y);
            assert!(
                middle.distance(facing) < 1e-5,
                "the arc for {facing} is centred on {middle}"
            );
        }
    }
}
