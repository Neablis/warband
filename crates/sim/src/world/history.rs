//! What the last few steps looked like, for those who read others late.
//! Split from `world.rs` for the code-size cap.

use super::*;

impl World {
    /// `who` as they were `steps_ago` steps ago, 0 being now. The oldest kept if
    /// that is further back than the fight or the memory goes.
    pub fn seen(&self, who: FighterId, steps_ago: u16) -> Option<&Seen> {
        let index = usize::try_from(who.0).ok()?;
        self.seen_all(steps_ago).get(index)
    }

    /// Everyone as they were `steps_ago` steps ago, in list order: what `seen` reads
    /// one at a time. Empty where nothing is remembered.
    pub(crate) fn seen_all(&self, steps_ago: u16) -> &[Seen] {
        let back = usize::from(steps_ago).min(self.history.len().saturating_sub(1));
        self.history.get(back).map_or(&[], Vec::as_slice)
    }

    /// `knocked` are those a knock carried on this step, in list order.
    pub(super) fn remember(&mut self, knocked: &[FighterId]) {
        // The oldest list is filled again, so a long fight allocates nothing.
        let mut now = if self.history.len() >= HISTORY {
            self.history.pop_back().unwrap_or_default()
        } else {
            Vec::new()
        };
        now.clear();
        now.extend(self.fighters.iter().map(|f| Seen {
            pos: f.pos,
            // The pinned go nowhere of their own, and a knock soon stops: leading
            // either would put them metres from where they will be.
            // A knock can outlast its pin, and its last part leaves none still to come.
            vel: if f.pinned_left > 0 || knocked.binary_search(&f.id).is_ok() {
                Vec2::ZERO
            } else {
                (f.pos - f.prev_pos) * f32::from(STEPS_PER_SECOND)
            },
            facing: f.facing,
            stance: f.stance,
            stamina: f.stamina,
            health: f.health,
            pinned: f.pinned_left > 0,
            pinnable: f.pinned_left == 0 && f.pin_immune_left == 0,
        }));
        self.history.push_front(now);
    }
}
