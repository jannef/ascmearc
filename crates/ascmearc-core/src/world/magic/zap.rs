//! Using a wand (the magic design §9): a wand in the missile
//! weapon slot is used as a missile weapon is (`t`, `fire:X,Y`), and casts the spell it holds
//! through the one cast path ([`World::wand_cast`]):
//!
//! - **Rung**: the wand's own on its spell's damage ladder, drawn evenly in its kind's
//!   `[object.wand] rungs` as the stack was made (`Stack::wand_rung`; 0 for a wand of an older
//!   save, which has none), plus the user's `wand_rungs` (Wand
//!   mastery, of Wands, unidentified too); never the user's stats, so a warrior fires a wand as
//!   well as a wizard does. The user's other hooks apply (a reroll, a die more), as to any cast
//!   of theirs (the spell scaling design §7.1).
//! - **Resolution**: the spell's own: an `attack` spell rolls to hit (the user's Dexterity, as
//!   every spell's attack roll), `auto` and `area` ones do not. Reach is the user's (Willpower
//!   counted), as a scroll read is.
//! - **Charges**: each cast that goes off uses one, instead of mana; one refused (out of reach,
//!   nobody to touch) uses none and takes no time. An empty wand does nothing ("Nothing
//!   happens.", no time) and stays an item; the player then knows it is empty. Wands are never
//!   recharged.
//! - **Identification**: a wand type is unknown ("an oak wand", [`crate::scroll_label`]) until
//!   one is used or identified; its charges stay unknown until it is identified (the scroll of
//!   identify, Connoisseur's carrying).
//! - **Time**: the `cast` action's, as many times as the spell's `casts`.
//!
//! Determinism: nothing here draws; the cast draws what the spell's rolls need.

use crate::action::Event;
use crate::content::{ActionKind, Content};
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::world::{Actor, Spent, World};

impl Actor {
    /// Where in its inventory the wand it has ready is: the first stack in a `ready` slot (the
    /// missile weapon slot) that is a wand.
    pub fn wand_item(&self, content: &Content) -> Option<usize> {
        content.slot_ids().find_map(|(slot, def)| {
            if def.action != ActionKind::Ready {
                return None;
            }
            let item = self.equipment().get(slot)?;
            let stack = self.inventory.get(item)?;
            content.object(stack.object).wand.map(|_| item)
        })
    }
}

impl World {
    /// The player uses the wand in inventory stack `item` at cell `at` (module docs).
    pub(in crate::world) fn zap(&mut self, item: usize, at: Pos, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let me = self.state.player();
        let Some(stack) = me.inventory.get(item) else {
            self.say(msg::magic::CARRY_NO_SUCH_THING);
            return Spent::Nothing;
        };
        let Some(wand) = content.object(stack.object).wand else {
            return Spent::Nothing;
        };
        if stack.charges_left(&content) == Some(0) {
            self.say(msg::magic::NOTHING_HAPPENS);
            // Now the player knows it is empty.
            (self.player_mut().edit(&content).inventory)
                .change(item, &content, |s| s.identify_charges(&content));
            return Spent::Nothing;
        }
        let casts = i64::from(content.spell(wand.spell).casts);
        let price = self.price_of(self.state.player, ActionKind::Cast) * casts;
        let rung = stack.wand_rung(&content).unwrap_or(0);
        if self.wand_cast(item, (wand.spell, rung), at, events) {
            Spent::Turn(price)
        } else {
            Spent::Nothing
        }
    }

    /// Uses up a charge of the wand in inventory stack `item` as its spell goes off, and says
    /// so: "You zap the oak wand." A wand type used for the first time is identified: "It is a
    /// wand of fireball."
    pub(super) fn use_charge(&mut self, item: usize) {
        if item >= self.state.player().inventory.len() {
            return;
        }
        let content = self.content.clone();
        let wand = (self.player_mut().edit(&content).inventory).change(item, &content, |stack| {
            stack.use_charge();
            stack.clone()
        });
        let title = self.lore().title_phrase(&wand);
        self.say(Msg::new(msg::magic::ZAP).role("what", title));
        if self.learn_scroll(wand.object) {
            let what = Phrase::id(format!("object:{}", self.content.object(wand.object).id));
            self.say(Msg::new(msg::magic::IT_IS).role("what", what.count(1)));
        }
    }
}
