//! Where one roll's features sit, decided before any painting:
//! the seed-placed anchors every painter reads.

use super::super::locale::Layout;
use super::{Ask, CentreLine, below, between};
use crate::dice::Dice;
use crate::tuning::TerrainTuning;

/// Where one roll's features sit, decided before any painting, in a
/// fixed dice order: crossings, pass, town, deployments, objective.
pub(in crate::battlefield) struct Anchors {
    pub(in crate::battlefield) river_line: CentreLine,
    pub(in crate::battlefield) ridge_line: CentreLine,
    /// Every bridge row the roll paints; the objective stands
    /// on one of them, the road makes for that one.
    pub(in crate::battlefield) bridge_ys: Vec<f32>,
    pub(in crate::battlefield) ford_y: f32,
    pub(in crate::battlefield) pass_y: f32,
    pub(in crate::battlefield) town_center: (f32, f32),
    pub(in crate::battlefield) town_radius: f32,
    pub(in crate::battlefield) river_half: f32,
    pub(in crate::battlefield) deploy_a: (i32, i32),
    pub(in crate::battlefield) deploy_b: (i32, i32),
    pub(in crate::battlefield) objective: (i32, i32),
    /// Coast layout: which flank the water holds, and the nominal
    /// shoreline column the beach band follows.
    pub(in crate::battlefield) water_west: bool,
    pub(in crate::battlefield) shore_x: f32,
    /// Ledge layout: the row the shelf wall stands on.
    pub(in crate::battlefield) wall_y: i32,
    /// Which flank cover and a transition biome gather toward:
    /// the forest thins away from it, the neighbour biome fades
    /// in from it. Against a ridge, it is the ridge's flank, so
    /// the forest runs up against the mountain.
    pub(in crate::battlefield) gradient_west: bool,
    /// Mean columns of river and ridge, for features that stand
    /// offset from them (wall lines).
    pub(in crate::battlefield) river_centre: f32,
    pub(in crate::battlefield) ridge_centre: f32,
}

/// Where the features sit, decided before painting, in a fixed
/// dice order. The seed places them asymmetrically: the river
/// holds the west or the east and drifts as it runs, bridges
/// stand toward the top, the bottom, or both, a ridge runs
/// parallel beside the river rather than through it, deployments
/// stand at different heights, and cover gathers toward one
/// flank. Symmetry was a habit of centre defaults, not a rule —
/// the validity checks, not mirrored anchors, are what keep a
/// field fair enough to fight on, and the attribution tool is
/// what tells a lopsided field from a lopsided troop.
/// Crossing rows for one roll: every bridge, the one the
/// objective stands on, and the ford clear of them all.
fn crossings(dice: &mut Dice, ask: &Ask, h: f32) -> (Vec<f32>, f32, f32) {
    // Crossings: one bridge anywhere along the river, or two —
    // one toward the top, one toward the bottom. The spec may
    // pin the count; the seed always places them.
    let bridge_count = match ask.river {
        Some(river) if river.bridge && river.bridges > 0 => river.bridges as usize,
        Some(river) if river.bridge => {
            if dice.chance(0.45) {
                2
            } else {
                1
            }
        }
        _ => 0,
    };
    let bridge_ys: Vec<f32> = match bridge_count {
        0 => Vec::new(),
        1 => vec![between(dice, h * 0.16, h * 0.84)],
        2 => vec![
            between(dice, h * 0.14, h * 0.38),
            between(dice, h * 0.62, h * 0.86),
        ],
        _ => vec![
            between(dice, h * 0.12, h * 0.30),
            between(dice, h * 0.42, h * 0.58),
            between(dice, h * 0.70, h * 0.88),
        ],
    };
    let bridge_y = if bridge_ys.is_empty() {
        h / 2.0
    } else {
        bridge_ys[below(dice, bridge_ys.len())]
    };
    // The ford stands clear of every bridge, so the crossings are
    // separate decisions, not one wide one.
    let mut ford_y = between(dice, h * 0.14, h * 0.86);
    for &bridge in &bridge_ys {
        if (ford_y - bridge).abs() < h * 0.18 {
            ford_y = if bridge < h / 2.0 {
                between(dice, h * 0.62, h * 0.86)
            } else {
                between(dice, h * 0.14, h * 0.38)
            };
        }
    }
    (bridge_ys, bridge_y, ford_y)
}

/// The river and ridge lines for one roll, with their mean
/// columns: both off centre and drifting, the ridge beside the
/// river when both are asked for.
fn lines(
    dice: &mut Dice,
    ask: &Ask,
    width: usize,
    height: usize,
    river_half: f32,
) -> (CentreLine, CentreLine, f32, f32) {
    let w = width as f32;
    // The river's mean column: off centre by the seed, but never
    // so far that a bank has no room to deploy on. It drifts
    // across the field as it runs, entering on one side of its
    // mean and leaving on the other.
    let bank_room = river_half + 8.0;
    let river_centre = between(dice, w * 0.36, w * 0.64).clamp(bank_room, w - bank_room);
    let drift = between(dice, -w * 0.10, w * 0.10);
    let river_line = CentreLine::drifting(
        dice,
        height,
        (river_centre - drift).clamp(bank_room - 2.0, w - bank_room + 2.0),
        (river_centre + drift).clamp(bank_room - 2.0, w - bank_room + 2.0),
        w * 0.05,
    );
    // The ridge: beside the river when both are asked for, so the
    // river runs parallel to the mountain with ground between
    // them; otherwise its own off-centre line.
    let ridge_centre = if ask.river.is_some() && ask.mountain > 0.05 {
        let side = if river_centre <= w / 2.0 { 1.0 } else { -1.0 };
        (river_centre + side * between(dice, w * 0.20, w * 0.30)).clamp(w * 0.16, w * 0.84)
    } else {
        between(dice, w * 0.34, w * 0.66)
    };
    let ridge_drift = between(dice, -w * 0.06, w * 0.06);
    let ridge_line = CentreLine::drifting(
        dice,
        height,
        (ridge_centre - ridge_drift).clamp(3.0, w - 4.0),
        (ridge_centre + ridge_drift).clamp(3.0, w - 4.0),
        w * 0.04,
    );
    (river_line, ridge_line, river_centre, ridge_centre)
}

/// The river's outermost banks over its whole run.
fn banks(line: &CentreLine, height: usize, w: f32, half: f32) -> (f32, f32) {
    let west = (0..height).map(|y| line.at(y as f32)).fold(w, f32::min) - half;
    let east = (0..height).map(|y| line.at(y as f32)).fold(0.0, f32::max) + half;
    (west, east)
}

pub(super) fn anchors(
    rows: &TerrainTuning,
    ask: &Ask,
    width: usize,
    height: usize,
    dice: &mut Dice,
) -> Anchors {
    let (w, h) = (width as f32, height as f32);
    let river_half = ask
        .river
        .map_or(0.0, |r| (r.width_metres / rows.tile_metres) / 2.0);
    let (river_line, ridge_line, river_centre, ridge_centre) =
        lines(dice, ask, width, height, river_half);
    let (bridge_ys, bridge_y, ford_y) = crossings(dice, ask, h);
    let pass_y = between(dice, h * 0.16, h * 0.84);
    let town_radius = (0.16 + 0.22 * ask.town) * w.min(h);
    let town_side = if dice.chance(0.5) { 1.0 } else { -1.0 };
    let town_cx = if ask.river.is_some() {
        (river_centre + town_side * (river_half + town_radius * 0.75 + 2.0)).clamp(3.0, w - 4.0)
    } else {
        between(dice, w * 0.30, w * 0.70).clamp(3.0, w - 4.0)
    };
    let mut town_center = (
        town_cx,
        between(dice, h * 0.26, h * 0.74).clamp(3.0, h - 4.0),
    );
    // Deployments a quarter in from each side, at heights the
    // seed picks independently — the armies need not face each
    // other across a mirror line. A wide or offset river pushes
    // its bank's deployment out of the water's reach.
    let mut deploy_a = ((w * 0.22) as i32, between(dice, h * 0.34, h * 0.66) as i32);
    let mut deploy_b = ((w * 0.78) as i32, between(dice, h * 0.34, h * 0.66) as i32);
    if ask.river.is_some() {
        let (west_bank, east_bank) = banks(&river_line, height, w, river_half);
        deploy_a.0 = deploy_a.0.min(west_bank as i32 - 4).max(2);
        deploy_b.0 = deploy_b.0.max(east_bank as i32 + 4).min(width as i32 - 3);
    }
    let mut objective = match ask.river {
        Some(river) if river.bridge => (river_line.at(bridge_y) as i32, bridge_y as i32),
        Some(river) if river.ford => (river_line.at(ford_y) as i32, ford_y as i32),
        _ if ask.town > 0.03 => (town_center.0 as i32, town_center.1 as i32),
        _ if ask.mountain > 0.05 => (ridge_line.at(pass_y) as i32, pass_y as i32),
        _ => (
            between(dice, w * 0.38, w * 0.62) as i32,
            between(dice, h * 0.30, h * 0.70) as i32,
        ),
    };
    // Cover and a transition biome gather toward one flank. With
    // a ridge, that flank is the ridge's, so forest runs up
    // against the mountain and thins away from it.
    let gradient_west = if ask.mountain > 0.05 {
        ridge_centre < w / 2.0
    } else {
        dice.chance(0.5)
    };
    // Layouts place deployments and the objective by their ground,
    // at seed-rolled depths and heights rather than fixed shares.
    let mut water_west = true;
    let shore_x = between(dice, w * 0.14, w * 0.30);
    let wall_y = between(dice, h * 0.54, h * 0.72).round() as i32;
    match ask.layout {
        Layout::Centre => {}
        Layout::Coast => {
            water_west = dice.chance(0.5);
            let inland = |from_shore: f32| {
                if water_west {
                    shore_x + from_shore
                } else {
                    w - 1.0 - shore_x - from_shore
                }
            };
            deploy_a = (inland(5.0) as i32, between(dice, h * 0.34, h * 0.66) as i32);
            deploy_b = (
                if water_west { w * 0.82 } else { w * 0.18 } as i32,
                between(dice, h * 0.34, h * 0.66) as i32,
            );
            if ask.town > 0.03 {
                town_center.0 = inland(town_radius * 0.75).clamp(3.0, w - 4.0);
                objective = (town_center.0 as i32, town_center.1 as i32);
            } else {
                objective = (
                    inland(w * 0.20) as i32,
                    between(dice, h * 0.32, h * 0.68) as i32,
                );
            }
        }
        Layout::Ledge => {
            deploy_a = (
                (w * 0.22) as i32,
                (wall_y as f32 - h * between(dice, 0.24, 0.38)) as i32,
            );
            deploy_b = (
                (w * 0.78) as i32,
                (wall_y as f32 - h * between(dice, 0.24, 0.38)) as i32,
            );
            objective = (
                between(dice, w * 0.36, w * 0.64) as i32,
                (wall_y as f32 + h * between(dice, 0.10, 0.20)).min(h - 3.0) as i32,
            );
            if ask.town > 0.03 {
                town_center = (objective.0 as f32, objective.1 as f32);
            }
        }
        Layout::Canyon => {
            deploy_a = ((w * 0.14) as i32, between(dice, h * 0.36, h * 0.64) as i32);
            deploy_b = ((w * 0.86) as i32, between(dice, h * 0.36, h * 0.64) as i32);
            objective = (
                between(dice, w * 0.40, w * 0.60) as i32,
                between(dice, h * 0.38, h * 0.62) as i32,
            );
            if ask.town > 0.03 {
                town_center = (objective.0 as f32, objective.1 as f32);
            }
        }
    }
    Anchors {
        river_line,
        ridge_line,
        bridge_ys,
        ford_y,
        pass_y,
        town_center,
        town_radius,
        river_half,
        deploy_a,
        deploy_b,
        objective,
        water_west,
        shore_x,
        wall_y,
        gradient_west,
        river_centre,
        ridge_centre,
    }
}
