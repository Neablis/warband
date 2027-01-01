//! What a fighter is told to do for one step, by a player or by the AI.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::company::{SquadId, SquadOrder, TargetPolicy, Verb};
use crate::fighter::FighterId;
use crate::troops::{Order, TroopKind};

/// The default does nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Command {
    /// Which way to walk. Longer than 1 counts as 1.
    pub mv: Vec2,
    /// Which way to turn toward, of any length. Zero keeps the facing.
    pub face: Vec2,
    pub attack_pressed: bool,
    pub attack_held: bool,
    pub guard: bool,
    pub dodge_pressed: bool,
    pub shove_pressed: bool,
    /// Start drawing a bow, if this fighter carries one.
    pub shoot_pressed: bool,
    /// Keep drawing/holding; releasing looses at the current draw fraction.
    pub shoot_held: bool,
    /// The shot being drawn arcs to `aim` instead of flying flat along `face`.
    pub arcing: bool,
    /// Where an arcing shot is aimed, as an offset from the shooter in metres.
    /// Zero aims ahead at bow range.
    pub aim: Vec2,
    /// An order to every soldier of one type on this fighter's side, this step.
    pub order: Option<(TroopKind, Order)>,
    /// Set whether one type on this fighter's side may fire with a friend at risk.
    pub fire_anyway: Option<(TroopKind, bool)>,
    /// An order to one squad, in the only command language (M6). Player,
    /// squad AI and army AI all give orders this way; the order is adopted
    /// wholesale and executes at its commitment tick.
    pub squad_order: Option<(SquadId, SquadOrder)>,
    /// A new target policy for one squad.
    pub squad_policy: Option<(SquadId, TargetPolicy)>,
    /// Split every member of one type out of a squad into its own squad:
    /// splitting the warriors out is a command decision, not a menu.
    pub split_squad: Option<(SquadId, TroopKind)>,
    /// Merge the second squad into the first.
    pub merge_squads: Option<(SquadId, SquadId)>,
    /// A timed individual action (M6 part 3 resolves them; a personal
    /// shot's target is adopted as fact by part 2's accounting).
    pub verb: Option<Verb>,
    /// This fighter's chosen target, reported as a fact for the squad to
    /// account for, not an order for the squad to copy.
    pub adopt_target: Option<FighterId>,
}

/// Far more than any fight holds, and a list this long is still cheap.
const MOST_FIGHTERS: u32 = 1 << 16;

/// One step's commands, each at its fighter's id, from those given to a few of them.
/// Everyone not named does nothing.
///
/// # Panics
///
/// On an id of `MOST_FIGHTERS` (65,536) or more. The list is as long as the largest id,
/// so such a slip would otherwise ask for gigabytes.
pub fn orders(given: impl IntoIterator<Item = (FighterId, Command)>) -> Vec<Command> {
    let mut commands = Vec::new();
    for (id, command) in given {
        assert!(id.0 < MOST_FIGHTERS, "{id:?} is no fighter's id");
        put(&mut commands, id, command);
    }
    commands
}

/// Sets `id`'s command, making the list long enough to hold it.
pub(crate) fn put(commands: &mut Vec<Command>, id: FighterId, command: Command) {
    // An id is its fighter's place in the list, so it always fits.
    let Ok(at) = usize::try_from(id.0) else {
        return;
    };
    if at >= commands.len() {
        commands.resize(at + 1, Command::default());
    }
    if let Some(slot) = commands.get_mut(at) {
        *slot = command;
    }
}

/// `id`'s command in a list by id. Past the end is doing nothing.
pub(crate) fn of(commands: &[Command], id: FighterId) -> Command {
    let at = usize::try_from(id.0).ok();
    at.and_then(|at| commands.get(at))
        .copied()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "is no fighter's id")]
    fn an_id_far_past_any_fight_is_refused_before_room_is_made_for_it() {
        orders([(FighterId(MOST_FIGHTERS), Command::default())]);
    }
}
