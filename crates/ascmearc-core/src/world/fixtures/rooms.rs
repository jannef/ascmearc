//! Special rooms in play (`docs/dev/special-rooms.md`): what the
//! player is told of them besides the first entry (`travel.rs::enter_room`): a room's `near`
//! line the first time a cell of it comes into view, and a whole level's `pervade` line on each
//! arrival. The rules' one question is [`World::effects_at`].

use crate::content::{Content, data_line};
use crate::lang::Msg;
use crate::world::{World, WorldState};

impl World {
    /// Phase 4, after perception: each special room of the current level of which the player
    /// sees a cell for the first time is glimpsed, and its `near` line said, unless they are
    /// inside it (its `enter` line says it).
    pub(in crate::world) fn glimpse_rooms(&mut self) {
        let here = self.state.player().pos;
        let perception = &self.perception;
        let content = &self.content;
        let level = self.state.current_mut();
        let mut lines = Vec::new();
        for room in level.rooms_mut().iter_mut().filter(|r| !r.glimpsed) {
            if !room.cells().into_iter().any(|p| perception.is_visible(p)) {
                continue;
            }
            room.glimpsed = true;
            if room.entered || room.contains(here) {
                continue;
            }
            let effect = content.room_effect(room.effect);
            if effect.near.is_some() {
                lines.push(data_line::said(data_line::room_effect(effect, "near")));
            }
        }
        for line in lines {
            self.say(line);
        }
    }
}

/// The line said as the player arrives on the current level when an effect covers it whole: its
/// `pervade` line.
pub(in crate::world) fn pervade_line(state: &WorldState, content: &Content) -> Option<Msg> {
    let effect = content.room_effect(state.current().record.pervading?);
    (effect.pervade.as_ref()).map(|_| data_line::said(data_line::room_effect(effect, "pervade")))
}
