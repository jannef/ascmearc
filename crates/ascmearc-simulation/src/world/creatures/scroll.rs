//! A creature reads what it carries ([`World::scroll_for`], asked in `technique.rs::fight` once no
//! potion is wanted): a scroll it was made with, stole, or was given. What a reading does is
//! `magic/read.rs`, the same as for the player.
//!
//! **Which**: a scroll is a spell it may cast without mana, so its spell is chosen as its own are
//! (`creature_cast.rs`): by its tags, for the same moments, the most pressing first, in reach, and
//! with no friend in its area. Of those for one moment, the first in its pack: no draw. It knows
//! what it carries, and reads it before it casts a spell of its own. A scroll of a spell that is
//! `player_only`, or of no spell (restoration), it never reads.
//!
//! **Who**: a creature whose body and statuses let it read (no beast's body does), and that would
//! make the scroll out more often than not (`magic/decipher.rs`): one it cannot read costs it its
//! turn. In the hands of a hole in the world a scroll is dead.

use crate::action::ReadTarget;
use crate::check;
use crate::content::{ActionKind, Reading};
use crate::geom::Pos;
use crate::world::health::form::body_refuses;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, World};

/// The middle of a check's natural roll (2d12): what makes it with this makes it more often than
/// not.
const MIDDLING: i32 = 13;

impl World {
    /// The reading creature `id` does now, fighting `target` on `at` (module docs).
    pub(super) fn scroll_for(&self, id: ActorId, target: ActorId, at: Pos) -> Option<Plan> {
        let (me, content) = (&self.state.actors[&id], &self.content);
        let (_, item, on) = (me.inventory.iter().enumerate())
            .filter_map(|(item, stack)| {
                let reading = content.object(stack.object).read.as_ref()?;
                let spell = reading.spell()?;
                let reads = self.takes_scrolls(me)
                    && self.considers(me, spell)
                    && self.likely_makes_out(me, reading);
                let (moment, on) = (reads.then(|| self.suits_now(id, spell, (target, at))))??;
                Some((moment, item, on))
            })
            .min_by_key(|&(moment, ..)| moment)?;
        let at = ReadTarget::Cell(self.state.actors[&on].pos);
        Some(Plan::Read { item, at })
    }

    /// Whether `me` reads scrolls at all, where it stands (module docs, "Who").
    fn takes_scrolls(&self, me: &Actor) -> bool {
        let content = &self.content;
        !me.is_hole()
            && !body_refuses(content, me, ActionKind::Read)
            && (me.effects.blocking(content, ActionKind::Read)).is_none()
            && self.spells_go(me.id)
    }

    /// Whether `me` would make out a scroll of `reading` more often than not.
    fn likely_makes_out(&self, me: &Actor, reading: &Reading) -> bool {
        (self.makes_out_by(me, reading))
            .is_none_or(|(bonus, difficulty)| check::makes(MIDDLING, bonus, difficulty))
    }
}

#[cfg(test)]
#[path = "scroll_tests.rs"]
mod tests;
