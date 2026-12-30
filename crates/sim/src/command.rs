//! What a fighter is told to do for one step, by a player or by the AI.

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::fighter::FighterId;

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
}

/// One step's commands, each at its fighter's id, from those given to a few of them.
/// Everyone not named does nothing.
pub fn orders(given: impl IntoIterator<Item = (FighterId, Command)>) -> Vec<Command> {
    let mut commands = Vec::new();
    for (id, command) in given {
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
