//! The dawn: 06:00 of every game day, a moment the player lives through (`World::live`), at
//! `WorldState::next_dawn`. It brings the daily stat check
//! (`world/character/stat_training.rs`), then the deed of greeting it (`world/faith/piety.rs`).

use crate::time::{DAWN, GameTime};
use crate::world::{ActorId, World};

impl World {
    /// Seconds from `now` until the next dawn (0 when it is due), for the player alone.
    pub(in crate::world) fn until_dawn(&self, id: ActorId, now: GameTime) -> Option<u64> {
        let next = self.state.next_dawn.seconds();
        (id == self.state.player).then(|| next.saturating_sub(now.seconds()))
    }

    /// The dawn, if actor `id` is the player and it is due at `when`.
    pub(in crate::world) fn dawn(&mut self, id: ActorId, when: GameTime) {
        if id != self.state.player || self.state.next_dawn > when {
            return;
        }
        self.state.next_dawn = when.next_at(DAWN);
        self.daily_stat_check();
        self.greet_dawn();
    }

    /// The dev skip to `to` passes no moment ([`World::skip_time_dev`]): a dawn it jumps over
    /// or lands on is not lived, and the next is the first after `to`.
    pub(in crate::world) fn skip_dawn(&mut self, to: GameTime) {
        if self.state.next_dawn <= to {
            self.state.next_dawn = to.next_at(DAWN);
        }
    }
}
