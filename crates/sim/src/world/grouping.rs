//! Squad grouping at spawn (M6 part 2), split from `company.rs` for
//! the code-size cap. Same ownership.

use std::sync::LazyLock;

use serde::Deserialize;

use super::*;

const SHIPPED_NAMES: &str = include_str!("../../../../content/squad-names.ron");

/// `content/squad-names.ron`: what each side calls a squad the scenario
/// does not name.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Names {
    blue: Vec<String>,
    red: Vec<String>,
}

#[expect(
    clippy::expect_used,
    reason = "the text is compiled in, and every test of a fight reads it"
)]
static NAMES: LazyLock<Names> =
    LazyLock::new(|| ron::from_str(SHIPPED_NAMES).expect("shipped squad names"));

/// Names each squad the scenario did not, by its place among those of its
/// side, passing over any name the scenario gave to either side. No dice.
fn name_squads(squads: &mut [Squad]) {
    let given: Vec<String> = squads
        .iter()
        .filter(|squad| !squad.name.is_empty())
        .map(|squad| squad.name.clone())
        .collect();
    for side in [Side::Blue, Side::Red] {
        let list = match side {
            Side::Blue => &NAMES.blue,
            Side::Red => &NAMES.red,
        };
        let mut free = list.iter().filter(|name| !given.contains(name));
        let of_side = squads.iter_mut().filter(|squad| squad.side == side);
        for (place, squad) in of_side.enumerate() {
            if squad.name.is_empty() {
                squad.name = free
                    .next()
                    .cloned()
                    .unwrap_or_else(|| format!("Squad {}", place + 1));
            }
        }
    }
}

/// The way a side looks before anyone moves: across the field.
pub(super) fn facing_at_start(side: Side) -> Vec2 {
    match side {
        Side::Blue => Vec2::X,
        Side::Red => Vec2::NEG_X,
    }
}

/// Squads at spawn, in spawn order: a spawn with a squad name joins that
/// squad of its side whatever it holds, and one without joins the unnamed
/// grouping of its side and type. With scripted spawn orders translated into the squad
/// language and anchors dressed where the squad actually stands.
pub(super) fn group_squads(
    fighters: &[Fighter],
    spawns: &[crate::scenario::Spawn],
) -> (Vec<Squad>, Vec<SquadExtra>) {
    // An unnamed file gives the grouping the old per-type orders
    // addressed; a squad name, split and merge make mixed squads.
    // Scripted enemy orders are scenario data on the spawn,
    // translated into the squad order language, never counterpicked.
    let mut squads: Vec<Squad> = Vec::new();
    let mut squad_extra: Vec<SquadExtra> = Vec::new();
    for (fighter, spawn) in fighters.iter().zip(spawns) {
        let named = &spawn.identity.squad;
        let at = squads.iter().position(|squad: &Squad| {
            squad.side == spawn.side
                && squad.name == *named
                && (!named.is_empty()
                    || squad
                        .members
                        .first()
                        .and_then(|id| fighters.get(usize::try_from(id.0).unwrap_or(usize::MAX)))
                        .is_some_and(|first| first.troop == spawn.troop))
        });
        let at = match at {
            Some(at) => at,
            None => {
                let id = SquadId(u16::try_from(squads.len()).unwrap_or(u16::MAX));
                let anchor = Anchor {
                    pos: spawn.pos,
                    facing: facing_at_start(spawn.side),
                    width: 0.0,
                    shape: Default::default(),
                };
                let mut squad = Squad::new(id, spawn.side, Vec::new(), anchor);
                squad.name.clone_from(named);
                squads.push(squad);
                squad_extra.push(SquadExtra {
                    executing: SquadOrder::HoldRank,
                    legacy: Some(None),
                    ..SquadExtra::default()
                });
                squads.len() - 1
            }
        };
        squads[at].members.push(fighter.id);
        if let Some(order) = spawn.order {
            let squad_order = squad_order_of(order);
            squads[at].order = squad_order;
            squad_extra[at].executing = squad_order;
            squad_extra[at].legacy = Some(Some(order));
        }
        if spawn.fire_anyway {
            squad_extra[at].fire_anyway = true;
        }
    }
    name_squads(&mut squads);
    // Anchors dress where the squad actually stands: side facing and
    // the span across it, with the front rank placed so the dressed
    // slots' centre is the spawn centroid — a squad spawned four
    // ranks deep keeps those ranks instead of shuffling back to a
    // line through its middle.
    for squad in &mut squads {
        let mut centre = Vec2::ZERO;
        let mut count = 0.0f32;
        for id in &squad.members {
            if let Some(f) = fighters.get(usize::try_from(id.0).unwrap_or(usize::MAX)) {
                centre += f.pos;
                count += 1.0;
            }
        }
        if count > 0.0 {
            centre /= count;
        }
        let across = squad.anchor.facing.normalize_or_zero().perp();
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for id in &squad.members {
            if let Some(f) = fighters.get(usize::try_from(id.0).unwrap_or(usize::MAX)) {
                let at = (f.pos - centre).dot(across);
                lo = lo.min(at);
                hi = hi.max(at);
            }
        }
        squad.anchor.pos = centre;
        squad.anchor.width = if hi >= lo { hi - lo } else { 0.0 };
        let slots = squad.anchor.dressed_slots(squad.members.len());
        if !slots.is_empty() {
            let dressed_centre = slots.iter().sum::<Vec2>() / slots.len() as f32;
            squad.anchor.pos += centre - dressed_centre;
        }
    }
    (squads, squad_extra)
}
