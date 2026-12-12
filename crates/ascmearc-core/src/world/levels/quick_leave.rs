//! The quick leave: the ascend command on an outdoor level
//! with an edge exit, off any stairs up, leaves it back to the overworld cell as walking off its
//! edge would (on the surface of a run whose surface is the walk, to the map at the square under
//! the player, `walk_map.rs`), unless a hostile creature is about: one the player sees, or one they do not see
//! within the `[quick_leave]` reach of `data/rules/tuning.toml`. The check reads ground truth (it
//! is a rule, like a creature noticing the player); the refusal says neither which kind of creature
//! blocked it nor where, and takes no time.

use crate::action::Event;
use crate::content::{LevelKind, Stance};
use crate::msg;
use crate::world::{Spent, World};

impl World {
    /// `<` off any stairs up: on an outdoor level with an edge exit, or the walk's surface, the
    /// quick leave (whether it was done: refused, no time passes); `None` on any other level (the
    /// usual "no way up").
    /// Done, it is priced as taking stairs, like walking off the edge.
    pub(super) fn quick_leave(&mut self, events: &mut Vec<Event>) -> Option<bool> {
        let level = self.state.current();
        if level.record.kind != LevelKind::Outdoor {
            return None;
        }
        let exit = level.exit.clone();
        let exit = exit.or_else(|| self.walk_exit())?;
        if self.enemies_about() {
            self.say(msg::levels::ENEMIES_ABOUT);
            return Some(false);
        }
        if !self.can_move() {
            return Some(false);
        }
        Some(!matches!(
            self.leave_by_edge(exit, None, events),
            Spent::Nothing
        ))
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
