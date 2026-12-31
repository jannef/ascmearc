//! The quick leave: the ascend command on the surface, the walk, off any stairs up, goes up to
//! the campaign's map at the square under the player (`walk_map.rs`; on a hand-made level placed
//! on the surface but a level of its own in the run, at its square), unless a hostile creature
//! is about: one the player sees, or one they do not see within the `[quick_leave]` reach of
//! `data/rules/tuning.toml`, in steps by a way: what no eye passes but a door is none, except to
//! one who goes through walls. The check reads ground truth (it
//! is a rule, like a creature noticing the player); the refusal says neither which kind of creature
//! blocked it nor where, and takes no time.

use crate::action::Event;
use crate::content::{Stance, Trait};
use crate::geom::Pos;
use crate::light::Area;
use crate::msg;
use crate::world::{Spent, World};
use ascmearc_floors::search::walks;
use std::collections::BTreeSet;

impl World {
    /// `<` off any stairs up: on the walk's surface (or a placed level of its own), the quick leave
    /// (whether it was done: refused, no time passes); `None` on any other level (the usual "no
    /// way up").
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
    /// within the `[quick_leave]` reach of them (module docs).
    fn enemies_about(&self) -> bool {
        let player = self.state.player;
        let here = self.player_pos();
        let level = &self.state.current_level;
        let reach = self.content.tuning().quick_leave.reach;
        let near = self.state.in_focus(level);
        let steps = std::cell::OnceCell::new();
        let comes = |p: Pos| {
            steps
                .get_or_init(|| self.reached_within(reach))
                .contains(&p)
        };
        (self.state.actors.of(&near))
            .filter(|a| a.id != player)
            .filter(|a| self.stance(player, a.id) == Stance::Hostile)
            .any(|a| {
                let close = || a.pos.chebyshev(here) <= reach;
                let by_way = || a.is(Trait::Incorporeal) || comes(a.pos);
                self.perception.sees_actors_at(a.pos) || (close() && by_way())
            })
    }

    /// The cells at most `reach` steps by a way from the player (module docs).
    fn reached_within(&self, reach: i32) -> BTreeSet<Pos> {
        let (here, level) = (self.player_pos(), self.state.current());
        let Some(area) = Area::around([here], reach, level.width(), level.height()) else {
            return BTreeSet::new();
        };
        let at = |p: Pos| Pos::new(p.x + area.min.x, p.y + area.min.y);
        let from = Pos::new(here.x - area.min.x, here.y - area.min.y);
        let way = |p: Pos| {
            (level.terrain.get(at(p))).is_some_and(|t| {
                let def = self.content.terrain(*t);
                def.is_way() || def.transparent
            })
        };
        let steps = walks(area.width(), area.height(), [from], way);
        (steps.iter())
            .filter(|(_, n)| i32::try_from(**n).is_ok_and(|n| n <= reach))
            .map(|(p, _)| at(p))
            .collect()
    }
}
