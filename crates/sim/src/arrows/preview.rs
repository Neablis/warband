//! Arc geometry and shot preview, split from `arrows.rs` for the
//! code-size cap. Move-only.

use super::*;

/// Steps of holding before the arc ring reaches `distance`, where
/// `arc_max_range` is the bow's maximum as height stretches or
/// shortens it for this shot (M8 part 4); on flat ground it is
/// the bow's own.
pub fn arc_sweep_steps_to(
    bow: &crate::troops::Bow,
    sweep_steps: u16,
    distance: f32,
    arc_max_range: f32,
) -> u16 {
    let span = arc_max_range - bow.arc_min_range;
    if span <= 0.0 {
        return sweep_steps;
    }
    let share = ((distance - bow.arc_min_range) / span).clamp(0.0, 1.0);
    // Inverse of the ease-in sweep below.
    (share.sqrt() * f32::from(sweep_steps)).ceil() as u16
}

/// The centre an arcing shot is scattered around, and how far away it was aimed.
/// Holding sweeps the ring toward the aim; release looses at it.
pub(super) fn arc_centre(
    pos: Vec2,
    facing: Vec2,
    aim: Vec2,
    bow: &crate::troops::Bow,
    sweep_steps: u16,
    drawn: u16,
    terrain: Option<&crate::terrain::Terrain>,
) -> (Vec2, f32) {
    let wanted = if aim == Vec2::ZERO {
        pos + facing * 20.0
    } else {
        pos + aim
    };
    let to = wanted - pos;
    // Height above the aimed ground stretches the arc's reach,
    // below it shortens it; no terrain is the bow's own maximum.
    let arc_max_range =
        bow.arc_max_range * terrain.map_or(1.0, |terrain| terrain.range_mult(pos, wanted));
    let cap = to
        .length()
        .clamp(bow.arc_min_range.min(arc_max_range), arc_max_range);
    // Ease-in: near shots are easy to place, far ones a commitment.
    let hold = (f32::from(drawn) / f32::from(sweep_steps.max(1))).clamp(0.0, 1.0);
    let swept = bow.arc_min_range + (arc_max_range - bow.arc_min_range) * hold * hold;
    let distance = cap.min(swept);
    let dir = to.try_normalize().unwrap_or(facing);
    (pos + dir * distance, cap)
}

/// Preview the shot `who` is drawing, if they are drawing one.
pub fn preview_shot(world: &World, who: FighterId) -> Option<ShotPreview> {
    let i = world.fighters.iter().position(|f| f.id == who)?;
    let f = &world.fighters[i];
    let bow = world.tuning.bow(f.troop)?;
    let Stance::Drawing {
        arcing, aim, drawn, ..
    } = f.stance
    else {
        return None;
    };
    let fraction =
        (f32::from(drawn.min(f.stats.draw_steps)) / f32::from(f.stats.draw_steps)).clamp(0.0, 1.0);
    // The loose counts this step's draw first.
    let next = drawn.saturating_add(1);
    if arcing {
        let (landing, aimed) = arc_centre(
            f.pos,
            f.facing,
            aim,
            &bow,
            f.stats.arc_sweep_steps,
            next,
            world.terrain.as_ref(),
        );
        let scatter = aim::circle(world, f, &bow, next, aimed);
        Some(ShotPreview {
            arcing: true,
            start: f.pos,
            landing,
            scatter,
            cone: 0.0,
            flight_steps: bow.arc_flight_steps,
            fraction,
        })
    } else {
        // A flat shot flies by height above the aimed ground, as
        // the loose flies it: the one `flat_range` rule targeting,
        // flight and this preview all read.
        let range = flat_range(
            world.terrain.as_ref(),
            f.pos,
            f.facing,
            aim,
            f.stats.arrow_range,
        );
        Some(ShotPreview {
            arcing: false,
            start: f.pos,
            landing: f.pos + f.facing * range,
            scatter: 0.0,
            cone: aim::cone(world, f, next),
            flight_steps: (range / f.stats.arrow_speed * f32::from(STEPS_PER_SECOND)) as u16,
            fraction,
        })
    }
}
