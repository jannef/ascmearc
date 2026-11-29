//! Sacrifice (`docs/dev/prayer.md` "Sacrifice"; the design `docs/design/sacrifice.md` §2.1 step
//! 1, §2.2): what a prayer at an altar is while something the player's god takes lies on it.
//!
//! - **Where**: a hearer that takes worship ([`Hearer::worships`]) at an altar: a living altar of
//!   the player's side, any living altar for a faith of no side (the Big Ones). Communion with the
//!   dark has no stone to lay things on, and the other side's altar (heresy) and an old one (the
//!   gamble) touch nothing that lies there.
//! - **When**: before the prayer and the worship, at any standing, whatever ails the player, while
//!   anything on the altar's cell is **wanted**: matched by a row of their god's offerings
//!   (`piety.toml`'s side base with the faith's own over it, [`crate::content::Offerings`]), and
//!   neither a unique nor a thing a quest asks for (no softlocking the win). Nothing wanted: the
//!   prayer or the worship goes ahead and nothing on the altar is touched.
//! - **What**: a cast's time; everything wanted is consumed, everything else left lying. The
//!   offering's worth is its things' worth in gold (`[sacrifice]`, [`SacrificeRules::worth`]: a
//!   stack's value, magic not counted, a coin of `coins` at its rate), each times its row's
//!   percent; it buys a point of piety per `gold` (never past the normal range) and eases the
//!   strain by `ease` percent of that. The `sacrifice` line (`sacrifice_great` from `great`
//!   piety), then `spurned` if anything was left; a band crossed says its note. No price, no
//!   strain added, no wrath, no draw.
//!
//! [`SacrificeRules::worth`]: crate::content::SacrificeRules::worth

use super::pray::Hearer;
use crate::content::{ActionKind, Content, FaithId, ObjectId};
use crate::geom::Pos;
use crate::object::Stack;
use crate::world::{Quests, Spent, World};
use std::collections::BTreeSet;

/// The percent of its worth `stack` counts for as an offering to `faith`, if its god takes it:
/// a row of its offerings matches, and it is neither a unique nor one of `quest`'s objects.
fn wanted(
    content: &Content,
    faith: FaithId,
    quest: &BTreeSet<ObjectId>,
    stack: &Stack,
) -> Option<u16> {
    if stack.is_unique() || quest.contains(&stack.object) {
        return None;
    }
    let table = content.piety()?.table(faith)?;
    table.offerings.worth(content, stack).filter(|&w| w > 0)
}

/// Whether anything in `pile` is wanted by `faith`'s god while the quests stand as `quests`:
/// Pray's clause beside an altar (the perception reads the pile as the player knows it).
pub(crate) fn offerings_lie(
    content: &Content,
    quests: &Quests,
    faith: FaithId,
    pile: &[Stack],
) -> bool {
    if content.piety().is_none_or(|p| p.sacrifice.is_none()) {
        return false;
    }
    let quest = crate::world::combat::item_damage::quest_objects(content, quests);
    (pile.iter()).any(|s| wanted(content, faith, &quest, s).is_some())
}

impl World {
    /// The player's prayer at the altar on `at` to `hearer` as a sacrifice, if something its god
    /// takes lies there (module docs); `None`: nothing wanted, nothing touched.
    pub(super) fn sacrifice(&mut self, at: Pos, hearer: &Hearer) -> Option<Spent> {
        let content = self.content.clone();
        let piety = content.piety()?;
        let rules = piety.sacrifice.as_ref()?;
        let faith = hearer.asks.filter(|_| hearer.worships)?;
        let quest = self.quest_objects();
        let pile = self.state.current().objects_at(at).to_vec();
        let mut worth: u64 = 0;
        let mut left = Vec::new();
        for stack in pile {
            match wanted(&content, faith, &quest, &stack) {
                Some(percent) => worth += rules.worth(&content, &stack) * u64::from(percent),
                None => left.push(stack),
            }
        }
        let taken = self.state.current().objects_at(at).len() > left.len();
        if !taken {
            return None;
        }
        let spurned = !left.is_empty();
        self.state.current_mut().set_pile(at, left);
        let spent = Spent::Turn(self.price_of(self.state.player, ActionKind::Cast));
        let gained = rules.piety(worth, piety.normal);
        let Hearer { words, face, .. } = *hearer;
        let line = match gained >= rules.great {
            true => "sacrifice_great",
            false => "sacrifice",
        };
        self.say(self.prayer_line(words, face, line));
        if spurned {
            self.say(self.prayer_line(words, face, "spurned"));
        }
        self.please_god(faith, |_| gained);
        let eased = rules.eased(gained);
        if eased > 0 {
            self.ease_strain(Some(eased));
        }
        Some(spent)
    }
}
