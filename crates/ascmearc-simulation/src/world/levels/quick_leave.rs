//! The quick leave: the ascend command on the surface, the walk, off any stairs up, goes up to
//! the campaign's map at the square under the player (`walk_map.rs`; on a hand-made level placed
//! on the surface but a level of its own in the run, at its square), unless a hostile creature
//! is about: one the player sees, or one they do not see
//! within the `[quick_leave]` reach of `data/rules/tuning.toml`. The check reads ground truth (it
//! is a rule, like a creature noticing the player); the refusal says neither which kind of creature
//! blocked it nor where, and takes no time.

use crate::action::Event;
use crate::content::Stance;
use crate::msg;
use crate::world::{Spent, World};

impl World {
    /// `<` off any stairs up: on the walk's surface (or a placed level of its own), the quick leave (whether it was done:
    /// refused, no time passes); `None` on any other level (the usual "no way up").
    /// Done, it is priced as taking stairs.
    pub(super) fn quick_leave(&mut self, events: &mut Vec<Event>) -> Option<bool> {
        let exit = self.walk_exit()?;
        if self.enemies_about() {
            self.say(msg::levels::ENEMIES_ABOUT);
            return Some(false);
        }
        if self.refused_overloaded() {
            return Some(false);
        }
        Some(!matches!(self.leave_to_map(exit, events), Spent::Nothing))
    }

    /// Whether a creature hostile to the player is on their level where they see it, or unseen
    /// within the `[quick_leave]` reach of them.
    fn enemies_about(&self) -> bool {
        let player = self.state.player;
        let here = self.player_pos();
        let level = &self.state.current_level;
        let reach = self.content.tuning().quick_leave.reach;
        let near = self.state.in_focus(level);
        (self.state.actors.of(&near))
            .filter(|a| a.id != player)
            .filter(|a| self.stance(player, a.id) == Stance::Hostile)
            .any(|a| self.perception.sees_actors_at(a.pos) || a.pos.chebyshev(here) <= reach)
    }
}
