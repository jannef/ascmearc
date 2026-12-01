//! The dev action `wish:ITEM[:N]` ([`crate::action::Action::Wish`]): items put in the player's
//! pack at once, as a level file places them (`dagger`, `dagger:bronze`, `piece:iron` (an
//! ingot), `gem:ruby`, `unique:widowmaker`), or a creature's corpse (`corpse:kobold`), dying now.
//! A replay or a test sets up what it needs without a scratch mod (#2274). As found: what
//! is magic stays unidentified (`identify` names it). No time passes.

use crate::lang::{Arg, Msg};
use crate::msg;
use crate::object::{self, Stack};
use crate::world::items::stacks_arg;
use crate::world::{Spent, World};

/// The most of one item a `wish:` gives.
pub const MAX_DEV_WISH: u32 = 10_000;

/// What `wish:corpse:CREATURE` names: a creature type's corpse.
const CORPSE: &str = "corpse:";

impl World {
    /// Puts `count` of `item` in the player's pack. Takes no time; refused for what no level
    /// file could place, and for a creature that leaves no corpse.
    pub(in crate::world) fn wish_dev(&mut self, item: &str, count: u32) -> Spent {
        let stacks = match item.strip_prefix(CORPSE) {
            Some(creature) => match self.wished_corpses(creature, count) {
                Some(stacks) => stacks,
                None => return Spent::Nothing,
            },
            None => match self.content.placed_stacks(item, count) {
                Ok(mut stacks) => {
                    crate::rot::made_at(&mut stacks, &self.content, self.state.time);
                    stacks
                }
                Err(e) => {
                    self.say(
                        Msg::new(msg::items::CANNOT_WISH_DEV)
                            .role("item", Arg::id(item))
                            .role("error", Arg::text(e)), /* lang: error */
                    );
                    return Spent::Nothing;
                }
            },
        };
        self.say(Msg::new(msg::items::WISHED_DEV).role("what", stacks_arg(&stacks, self.lore())));
        let content = self.content.clone();
        for stack in stacks {
            object::add_to_inventory(self.state.inventory_mut(), stack, &content);
        }
        Spent::NoTime
    }

    /// `count` corpses of creature type `creature`, dead now; `None`, said why, for an unknown
    /// type or one that leaves none.
    fn wished_corpses(&mut self, creature: &str, count: u32) -> Option<Vec<Stack>> {
        let Some(kind) = self.content.creature_id(creature) else {
            self.say(Msg::new(msg::allies::NO_SUCH_CREATURE).role("creature", Arg::id(creature)));
            return None;
        };
        let Some(corpse) = self.content.corpse_of(kind) else {
            let who = crate::world::combat::fight::creature(self.content.creature(kind));
            self.say(Msg::new(msg::items::NO_CORPSE_DEV).role("who", who));
            return None;
        };
        let one = Stack::corpse(corpse, self.state.time);
        let mut stacks = Vec::new();
        for _ in 0..count {
            object::add_to_pile(&mut stacks, std::slice::from_ref(&one), &self.content);
        }
        Some(stacks)
    }
}
