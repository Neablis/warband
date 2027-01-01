//! Arc geometry and shot preview, split from `arrows.rs` for the
//! code-size cap. Move-only.

use super::*;

pub(super) fn spread_of(world: &World, i: usize, fraction: f32) -> f32 {
    let f = &world.fighters[i];
    let pressure = world
        .fighters
        .iter()
        .any(|e| e.side != f.side && e.stance != Stance::Down && e.pos.distance(f.pos) < 7.0);
    f.stats.flat_spread_mult
        * (0.012 + if pressure { 0.035 } else { 0.0 } + if f.stamina <= 1.0 { 0.05 } else { 0.0 })
        * (1.15 - fraction * 0.5)
}

/// The scatter circle's radius at `distance`: near arcs land tight, far
/// arcs land in a big circle. `spread` is the moment's shake.
pub fn arc_scatter(bow: &crate::troops::Bow, distance: f32, scatter_mult: f32, spread: f32) -> f32 {
    (bow.scatter_at_30
        * crate::maths::powf(distance / 30.0, 2.0)
        * scatter_mult
        * (0.85 + spread * 8.0))
        .max(0.3 * scatter_mult)
}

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

/// The centre an arcing shot is scattered around, and how wide.
/// Holding sweeps the ring toward the aim; release looses at it.
#[allow(clippy::too_many_arguments)]
pub(super) fn arc_centre(
    pos: Vec2,
    facing: Vec2,
    aim: Vec2,
    bow: &crate::troops::Bow,
    spread: f32,
    scatter_mult: f32,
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
    let scatter = arc_scatter(bow, distance, scatter_mult, spread);
    (pos + dir * distance, scatter)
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
    if arcing {
        let spread = spread_of(world, i, fraction);
        let (landing, scatter) = arc_centre(
            f.pos,
            f.facing,
            aim,
            &bow,
            spread,
            f.stats.arc_scatter_mult
                * if f.order_buff {
                    world.tuning.orders.archer_volley_scatter_mult
                } else {
                    world.tuning.archery.arc_scatter_mult
                },
            f.stats.arc_sweep_steps,
            // The loose counts this step's draw first.
            drawn.saturating_add(1),
            world.terrain.as_ref(),
        );
        Some(ShotPreview {
            arcing: true,
            start: f.pos,
            landing,
            scatter,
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
            flight_steps: (range / f.stats.arrow_speed * f32::from(STEPS_PER_SECOND)) as u16,
            fraction,
        })
    }
}
