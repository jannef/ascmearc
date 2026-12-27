//! Using a wand or a rod ([`World::zaps`]), whoever uses it ([`Plan::Zap`]): the player the one in
//! their missile weapon slot, as a missile weapon is used (`t`, `fire:X,Y`); a creature, by its own
//! choice, one it carries (`world/creatures/carried.rs`), which it need not ready first. The player
//! who sees it is told that it zaps, and learns the thing's type. What a rod does is `rod.rs`.
//!
//! A wand (the magic design §9) casts the spell it holds through the one cast path:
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

use super::cast::Cast;
use crate::action::{Event, ReadTarget};
use crate::content::{ActionKind, Content};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::world::turn::plan::Plan;
use crate::world::{Actor, ActorId, Spent, World};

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
    /// The player uses the wand or the rod in inventory stack `item` at cell `at`, once what only
    /// they are refused in words is settled: it is carried out as anyone's is ([`World::zaps`]).
    pub(in crate::world) fn zap(&mut self, item: usize, at: Pos, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let Some(stack) = self.state.player().inventory.get(item) else {
            return self.refuse(msg::magic::CARRY_NO_SUCH_THING);
        };
        if let Some(dead) = self.dead_in_hand(item) {
            return self.refuse(dead);
        }
        if stack.charges_left(&content) == Some(0) {
            self.say(msg::magic::NOTHING_HAPPENS);
            // Now the player knows it is empty.
            (self.player_mut().edit(&content).inventory)
                .change(item, &content, |s| s.identify_charges(&content));
            return Spent::Nothing;
        }
        match self.may_zap(stack, at) {
            Err(why) => self.refuse(why),
            Ok(()) => {
                let plan = Plan::Zap { item, at };
                Spent::Turn(self.carry_out(self.state.player, plan, events))
            }
        }
    }

    /// Whether the player may use the wand or the rod `stack` at cell `at`, or what they are told
    /// of why not.
    fn may_zap(&self, stack: &Stack, at: Pos) -> Result<(), Msg> {
        let (content, me) = (&self.content, self.state.player());
        let def = content.object(stack.object);
        if let Some(wand) = def.wand {
            let rung = stack.wand_rung(content).unwrap_or(0);
            let cast = Cast::of_wand(me, content, wand, rung);
            return self.may_go_off(&cast, ReadTarget::Cell(at));
        }
        match &def.rod {
            Some(rod) => self.may_use_rod(rod, at),
            None => Err(msg::combat::NOTHING_READY.into()),
        }
    }

    /// Actor `by` uses the wand or the rod in stack `item` of its pack at cell `at`
    /// (`Plan::Zap`): a charge of a wand, whose spell goes off, or the mana of a rod, whose effect
    /// does (`rod.rs`). Returns the price: the `cast` action's, as many times as a wand's spell
    /// `casts`.
    pub(in crate::world) fn zaps(
        &mut self,
        by: ActorId,
        item: usize,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let price = self.price_of(by, ActionKind::Cast);
        let me = &self.state.actors[&by];
        let Some(stack) = me.inventory.get(item).cloned() else {
            return price;
        };
        let def = content.object(stack.object);
        let on = (self.state.actor_at(&self.state.current_level, at)).map(|a| a.id);
        let zapped = (msg::magic::ZAP, msg::magic::ZAPS);
        if let Some(wand) = def.wand {
            let rung = stack.wand_rung(&content).unwrap_or(0);
            let cast = Cast::of_wand(me, &content, wand, rung);
            self.aside_if_far([Some(by), on], |w| {
                let used = w.use_charge(by, item).unwrap_or(stack);
                w.learn_by_use(by, &used, zapped);
                w.goes_off(&cast, ReadTarget::Cell(at), events);
            });
            return price * i64::from(content.spell(wand.spell).casts);
        }
        if let Some(rod) = &def.rod {
            let mana = me.rod_base(&content, rod);
            self.aside_if_far([Some(by), on], |w| {
                if w.spend_mana(by, mana) {
                    w.learn_by_use(by, &stack, zapped);
                    w.rod_works(by, content.rod_effect(rod.effect.id()), at, events);
                }
            });
        }
        price
    }

    /// Uses up a charge of the wand in stack `item` of actor `by`'s pack; returns what is left.
    fn use_charge(&mut self, by: ActorId, item: usize) -> Option<Stack> {
        let mut edit = self.state.actors.get_mut(&by)?.edit(&self.content);
        Some((edit.inventory).change(item, &self.content, |stack| {
            stack.use_charge();
            stack.clone()
        }))
    }
}
