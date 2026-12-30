//! The scrolls that work on an item the player carries ([`Rework`]; what each does and which items
//! it fits are `magic/rework.rs`'s): reading one, and the pick of what it makes.
//!
//! - **An unknown one** makes itself known and is kept, whatever cell or stack it was read at:
//!   the reading takes its time and its check, and the item is asked for next
//!   ([`Event::AsksItem`]). A known one is refused, taking no time, with no item it fits, on
//!   one it would not change, or on one kept for a quest.
//! - **Tempering** and **heightening** are done as they are read, on one of a stack and on the
//!   whole stack.
//! - **What rolls magic** (kindling, recasting, ennobling, quickening) shows results, `[read]
//!   reworks_shown` of `data/rules/tuning.toml` at most and no two alike, all rolled as the scroll
//!   is spent at the greater of the item's own level and the item level of the place
//!   ([`level_of`]). The player keeps one ([`Action::Keep`](crate::Action::Keep)) before anything
//!   else that takes time, and the reading's time passes then. What is offered is saved with the
//!   run ([`Offered`]), so nothing gives another roll or the scroll back.
//!
//! The results are drawn from one stream (`read/rework`), each as its work draws it.

use crate::action::{Event, ReadTarget};
use crate::content::Content;
use crate::item_list::ItemList;
use crate::lang::Msg;
use crate::magic::rework::{self, MagicWork, Rework, Within, heightened, level_of};
use crate::magic::worked::aspects;
use crate::magic::{Rolled, Worked, describe};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::world::{ActorId, Identified, Quests, Spent, World, untakeable_in};
use serde::{Deserialize, Serialize};

/// The rolls made for one result before the rest are left unmade: an item with little left to
/// roll may have fewer results than are shown.
const TRIES: usize = 8;

/// What a scroll made of an item, for the player to keep one of (saved and hashed;
/// `WorldState::offered`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    /// The inventory stack worked on.
    pub item: usize,
    /// What it may become, at least one, no two alike.
    pub made: Vec<Stack>,
}

/// Whether `work` fits `stack`, carried by a player of `level` in place `place` with `quests`:
/// the rules' answer and perception's (`item_list.rs`).
pub(crate) fn fits(
    content: &Content,
    quests: &Quests,
    (place, level): (&str, u8),
    stack: &Stack,
    work: Rework,
) -> bool {
    let level = level_of(stack, content.item_level(place, level));
    !untakeable_in(quests, stack) && rework::takes(content, stack, work, level)
}

impl World {
    /// Where the player's reading of `item`, a scroll of `work`, goes with `target` named, or why
    /// it is refused (module docs).
    pub(super) fn may_read_work(
        &self,
        item: usize,
        work: Rework,
        target: Option<ReadTarget>,
    ) -> Result<ReadTarget, Msg> {
        let me = self.state.player();
        if self.lore().label(me.inventory[item].object).is_some() {
            return Ok(ReadTarget::Cell(me.pos));
        }
        if self
            .perception()
            .item_choices(ItemList::Rework(work))
            .is_empty()
        {
            return Err(msg::magic::NOTHING_TO_REWORK.into());
        }
        let Some(ReadTarget::Item(on)) = target else {
            return Err(msg::magic::READ_IT_ON_WHAT.into());
        };
        let stack = (me.inventory.get(on)).ok_or(msg::magic::CARRY_NO_SUCH_THING)?;
        self.may_use_up(on)?;
        let place = (self.state.current_level.as_str(), me.own_level);
        if !fits(&self.content, &self.state.quests, place, stack, work) {
            let what = self.lore().phrase(&stack.single());
            return Err(Msg::new(msg::magic::WOULD_NOT_CHANGE).role("what", what));
        }
        Ok(ReadTarget::Item(on))
    }

    /// Actor `by` read `scroll`, stack `item` of its pack, unknown: it makes itself known, and
    /// asks for what it fits (module docs).
    pub(super) fn learn_work(
        &mut self,
        by: ActorId,
        item: usize,
        scroll: &Stack,
        events: &mut Vec<Event>,
    ) {
        self.learn_by_use(by, scroll, (msg::magic::READ_THE, msg::magic::READS));
        let work = (self.content.object(scroll.object).read.as_ref()).and_then(|r| r.rework());
        let Some(work) = work.filter(|_| by == self.state.player) else {
            return;
        };
        match self
            .perception()
            .item_choices(ItemList::Rework(work))
            .is_empty()
        {
            true => self.say(msg::magic::NOTHING_TO_REWORK),
            false => events.push(Event::AsksItem { item }),
        }
    }

    /// `work` done on inventory stack `on` of the player's, which takes it (module docs).
    pub(super) fn rework(&mut self, work: Rework, on: usize) {
        let content = self.content.clone();
        match work {
            Rework::Temper => {
                let at = self.set_apart(on);
                let worked = self.state.player().inventory[at].worked().cloned();
                let worked = worked.unwrap_or_default();
                self.say(match worked.damaged {
                    true => msg::magic::WORDS_MEND,
                    false => msg::magic::WORDS_SINK_IN,
                });
                self.better(at, worked);
                self.say_reworked(at);
            }
            Rework::Heighten => {
                let stack = self.state.player().inventory[on].clone();
                let title = self.lore().title_phrase(&stack);
                let mut rng = draw!(self, "read/rework");
                let Some((made, at)) = heightened(&mut rng, &content, &stack) else {
                    return;
                };
                let affix = &rework::affixes(&made)[at];
                let def = content.affixes().get(&affix.id).expect("a known affix");
                let line = Msg::new(msg::magic::HEIGHTENED)
                    .role("what", title)
                    .role("affix", describe::affix_name(&Rolled::of(def, affix)));
                self.put_in_place(on, made);
                self.say(line);
            }
            Rework::Magic(work) => {
                let made = self.results(work, on);
                self.state.offered = Some(Offered { item: on, made });
            }
        }
    }

    /// What `work` may make of inventory stack `on`, the results shown (module docs).
    fn results(&mut self, work: MagicWork, on: usize) -> Vec<Stack> {
        let content = self.content.clone();
        let me = self.state.player();
        let place = content.item_level(&self.state.current_level, me.own_level);
        let stack = me.inventory[on].clone();
        let within = Within::level(level_of(&stack, place));
        let mut rng = draw!(self, "read/rework");
        let mut made: Vec<Stack> = Vec::new();
        for _ in 0..content.tuning().read.reworks_shown {
            let other = (0..TRIES)
                .map(|_| rework::rolled(&mut rng, &content, work, stack.clone(), within))
                .find(|s| !made.contains(s));
            made.extend(other);
        }
        made
    }

    /// `keep:N`: result `n`, from 1, of what a scroll offers takes its item's place, and the
    /// reading's time passes. Refused (no time) with nothing offered or no such result.
    pub(in crate::world) fn keep_result(&mut self, n: u8) -> Spent {
        let Some(offered) = &self.state.offered else {
            return self.refuse(msg::magic::NOTHING_TO_KEEP);
        };
        let made = (usize::from(n).checked_sub(1)).and_then(|i| offered.made.get(i));
        let (Some(made), item) = (made.cloned(), offered.item) else {
            return self.refuse(msg::magic::NO_SUCH_RESULT);
        };
        self.state.offered = None;
        self.put_in_place(item, made);
        self.say_reworked(item);
        Spent::Turn(self.read_price(self.state.player))
    }

    /// Inventory stack `at` of the player's becomes `made`.
    fn put_in_place(&mut self, at: usize, made: Stack) {
        let content = self.content.clone();
        (self.player_mut().edit(&content).inventory).change(at, &content, |s| *s = made);
    }

    /// The stack at `at`, one item with `worked` its state so far, made better: a damaged one is
    /// repaired; any other is improved in an [`Aspect`](crate::magic::Aspect) drawn evenly among
    /// those its base item has.
    pub(in crate::world) fn better(&mut self, at: usize, mut worked: Worked) {
        let content = self.content.clone();
        if worked.damaged {
            worked.repair();
        } else {
            let among = aspects(content.object(self.state.player().inventory[at].object));
            let i = draw!(self, "temper/aspect/player").index(among.len());
            worked.improve(among[i]);
        }
        (self.player_mut().edit(&content).inventory).change(at, &content, |s| s.set_worked(worked));
    }

    /// Says what the worked item at `at` is now, and identifies it.
    pub(in crate::world) fn say_reworked(&mut self, at: usize) {
        match self.identify(at) {
            // Learning what it is said its name; else its name is what is new.
            Identified::Now(_) | Identified::NoSuchItem => {}
            Identified::Known => {
                let name = self.lore().phrase(&self.state.player().inventory[at]);
                self.say(Msg::new(msg::crafting::MADE_MARVELLOUS).role("what", name));
            }
        }
    }

    /// The stack at `item`, one of it set apart at the end of the pack when there are several:
    /// the position of the one to work.
    pub(in crate::world) fn set_apart(&mut self, item: usize) -> usize {
        let content = self.content.clone();
        let mut player = self.player_mut().edit(&content);
        let pack = &mut player.inventory;
        match pack.get(item) {
            Some(stack) if stack.count > 1 => {
                let one = stack.single();
                pack.change(item, &content, |s| s.count -= 1);
                pack.push(one, &content)
            }
            _ => item,
        }
    }
}
