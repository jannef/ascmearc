//! Bartering with a keeper: the player's things and gold on one side, the shop's goods and its
//! keeper's purse on the other.
//!
//! **Opening** it takes no time ([`World::barter`]; [`Event::Barter`] opens the window): the
//! player walks into the keeper, chats with them, asks about it, or goes to pick up goods for
//! sale. What may change hands, and for how much, is [`crate::perception::Barter`], which the
//! window and the rules both read. The keeper takes what the shop does not deal in too, for
//! clearly less (`data/shops.toml`'s `[outside]`): how much less is settled by one Negotiation
//! check, rolled as the player first opens the barter and kept until the next restock
//! ([`Shop::dealing`](super::shop::Shop)), so opening it again changes nothing.
//!
//! **The deal** ([`Action::Deal`](crate::Action::Deal)) is one action: [`settle`] says what gold
//! makes the sides even, and nothing changes hands unless everything does. The player may give
//! more than they get. What the keeper takes is laid out as any new good is, on display at their
//! feet (`goods.rs`); what the player gets goes into the pack. It takes the time of `drop` for
//! giving anything (and of taking off what was worn), and of `pick_up` for taking anything.
//!
//! **What a deal counts for** (the deed of buying, and Negotiation's training) goes by the gold's
//! worth the player gets, up to a full deal's (`data/shops.toml`'s `full_deal`): [`Counted`]. The
//! shop keeps what has not come to a full deal yet ([`Shop::dealt`](super::shop::Shop)), so many
//! small deals count as one. It keeps purchases apart, so that a sale adds nothing to the deed.

use crate::action::{Deal, Event, Positions};
use crate::check;
use crate::content::ActionKind;
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::skills::Effect;
use crate::stats::Stat;
use crate::world::items::stacks_arg;
use crate::world::{ActorId, Deed, Spent, World, part_of};
use std::num::NonZeroU32;

/// What gold makes a deal's sides even.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terms {
    /// The player lacks this much gold: no deal.
    Short(u32),
    /// The player pays this much (0 for an even deal).
    Pays(u32),
    /// The keeper pays `gold`, and the player gives away `lost` more than the purse holds.
    Gets { gold: u32, lost: u32 },
}

/// The terms of giving what is worth `give` to the keeper for goods that cost `take`, when the
/// player carries `own` gold and the keeper `purse`.
pub fn settle(give: u32, take: u32, own: u32, purse: u32) -> Terms {
    match take.checked_sub(give) {
        Some(owed) if owed > own => Terms::Short(owed - own),
        Some(owed) => Terms::Pays(owed),
        None => {
            let gold = (give - take).min(purse);
            let lost = give - take - gold;
            Terms::Gets { gold, lost }
        }
    }
}

/// What a deal adds to a full one, in gold's worth: from `before`, what the shop kept of the
/// deals before it (less than `full`), to `after`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Counted {
    before: u32,
    after: u32,
    full: NonZeroU32,
}

impl Counted {
    pub(super) fn new(before: u32, worth: u32, full: NonZeroU32) -> Self {
        let after = before + worth.min(full.get());
        Self {
            before,
            after,
            full,
        }
    }

    /// The share of `worth`, a full deal's points: the whole points passed by this one.
    pub(super) fn share(self, worth: i32) -> i32 {
        let full = i64::from(self.full.get());
        let at = |gold: u32| i64::from(worth) * i64::from(gold) / full;
        i32::try_from(at(self.after) - at(self.before)).expect("no more than `worth`")
    }

    /// Whether it makes a full deal, and what is left toward the next.
    pub(super) fn left(self) -> (bool, u32) {
        (self.after >= self.full.get(), self.after % self.full)
    }
}

impl World {
    /// Whether creature `id` keeps a shop that trades with the player where they stand.
    pub(in crate::world) fn trades_with(&self, id: ActorId) -> bool {
        let (level, here) = (self.state.current(), self.player_pos());
        (level.shops.iter()).any(|s| s.keeper == id && s.serves(here))
    }

    /// The pack of the keeper who trades with the player where they stand (empty with none).
    pub(in crate::world) fn trader_pack(&self) -> &[Stack] {
        let (level, here) = (self.state.current(), self.player_pos());
        (level.shops.iter().find(|s| s.serves(here)))
            .and_then(|s| self.state.actors.get(&s.keeper))
            .map_or(&[], |k| k.inventory.stacks())
    }

    /// Opens the barter with the keeper who trades where the player stands (the module docs);
    /// with the goods lying on `marked` marked.
    pub(in crate::world) fn barter(
        &mut self,
        marked: Option<Pos>,
        events: &mut Vec<Event>,
    ) -> Spent {
        let at = self.player_pos();
        let Some(i) = (self.state.current().shops.iter()).position(|s| s.serves(at)) else {
            return self.refuse(msg::people::NOBODY_TO_TRADE_WITH);
        };
        let shop = &self.state.current().shops[i];
        if shop.dealing.is_none() {
            let (keeper, me) = (Phrase::literal(&shop.name), self.state.player());
            let modifier = me.check_modifier(&self.content, Stat::Presence)
                + me.skill_effect(&self.content, Effect::Bargain);
            let difficulty = self.content.shops().outside.difficulty;
            let key = self.state.actors.key(shop.keeper);
            let made = check::check(&mut draw!(self, "barter/{}", key), modifier, difficulty);
            self.state.current_mut().shops[i].dealing = Some(made);
            let line = match made {
                true => msg::people::MOOD_TO_DEAL,
                false => msg::people::NO_MOOD_TO_DEAL,
            };
            self.say(Msg::new(line).role("who", keeper));
        }
        events.push(Event::Barter { marked });
        Spent::NoTime
    }

    /// [`crate::action::Action::Deal`]: makes `deal` with the keeper who trades where the player
    /// stands (the module docs). Refused, and nothing changes, if any of it may not change hands
    /// or the player cannot pay.
    pub(in crate::world) fn deal(&mut self, deal: &Deal) -> Spent {
        let Some(barter) = self.perception().barter() else {
            return self.refuse(msg::people::NOBODY_TO_TRADE_WITH);
        };
        let Some((give, take, price, terms)) = barter.settle(deal) else {
            return self.refuse(msg::people::NO_SUCH_DEAL);
        };
        let (post, keeper) = (barter.shop.post(), barter.shop.keeper_id());
        let name = Phrase::literal(barter.shop.keeper());
        let goods = deal.take.iter().map(|(&i, &n)| (barter.goods[i], n));
        let goods = goods.collect();
        let (paid, got) = match terms {
            Terms::Short(gold) => {
                let short = Msg::new(msg::people::SHORT_OF_GOLD).role("gold", i64::from(gold));
                return self.refuse(short);
            }
            Terms::Pays(gold) => (gold, 0),
            Terms::Gets { gold, .. } => (0, gold),
        };
        let pack = self.state.player().inventory.clone();
        let left = |i: usize| pack[i].count - deal.give.get(&i).copied().unwrap_or(0);
        let gone = Positions::of((0..pack.len()).filter(|&i| left(i) == 0));
        if self.refuse_bound(gone.iter()) {
            return Spent::Nothing;
        }
        // Their own goods, stolen, are known at once (`shoplift.rs`).
        let shops = &self.state.current().shops;
        if let Some(i) = shops.iter().position(|s| s.keeper == keeper)
            && give.iter().any(|s| self.stolen_from(s, &shops[i]))
        {
            let spent = self.price_for(&[ActionKind::Drop]);
            self.caught_in_shop(i, msg::people::SEES_STOLEN);
            return spent;
        }
        let mut kinds = self.take_off_before_dropping(gone.iter());
        kinds.extend((!give.is_empty()).then_some(ActionKind::Drop));
        kinds.extend((!take.is_empty()).then_some(ActionKind::PickUp));
        // Priced at the load the player has as they begin.
        let spent = self.price_for(&kinds);
        let content = self.content.clone();
        let kept = (0..pack.len()).filter(|&i| left(i) > 0);
        let kept: Vec<Stack> = kept.map(|i| part_of(&pack[i], left(i))).collect();
        self.edit_player().inventory.keep(kept, &gone, &content);
        let id = self.state.current().id().to_string();
        let shops = &self.state.current().shops;
        let i = shops.iter().position(|s| s.keeper == keeper);
        let shop = (id.as_str(), i.expect("the keeper's shop"));
        self.take_goods(shop, &goods);
        for stack in &give {
            self.lay_good(shop, stack.clone(), post);
        }
        self.hand_over(self.state.player, keeper, paid);
        self.hand_over(keeper, self.state.player, got);
        let mut player = self.edit_player();
        let places: Vec<usize> = (take.iter().cloned())
            .map(|mut s| {
                s.set_for_sale(false);
                player.inventory.add(s, &content)
            })
            .collect();
        drop(player);
        let line = match (give.is_empty(), take.is_empty(), paid, got) {
            (_, true, _, 0) => msg::people::GIVE_AWAY,
            (_, true, ..) => msg::people::SELL,
            (true, ..) => msg::people::BUY,
            (_, _, 0, 0) => msg::people::SWAP,
            (_, _, _, 0) => msg::people::SWAP_AND_PAY,
            _ => msg::people::SWAP_AND_GET,
        };
        let line = Msg::new(line)
            .role("who", name)
            .role("give", stacks_arg(&give, self.lore()))
            .role("take", stacks_arg(&take, self.lore()))
            .role("gold", i64::from(paid.max(got)));
        self.say(line);
        // Ammunition goes into an empty quiver by itself (`quiver.rs`).
        self.quiver_picked_up(&places);
        self.train_haul(&take);
        // Something given away is no bargain: the player gets nothing.
        let worth = price.saturating_add(got);
        let full = content.shops().full_deal;
        let shops = &mut self.state.current_mut().shops;
        let shop = (shops.iter_mut().find(|s| s.keeper == keeper)).expect("the keeper's shop");
        let whole;
        (whole, shop.dealt) = Counted::new(shop.dealt, worth, full).left();
        if paid > 0 {
            let counted = Counted::new(shop.bought, worth, full);
            shop.bought = counted.left().1;
            self.player_did_by(Deed::Bought, |points| counted.share(points));
        }
        if whole {
            self.train_deal();
        }
        spent
    }
}
