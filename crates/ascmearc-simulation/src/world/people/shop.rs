//! Shops in play (the kinds and prices are `content/shop.rs`).
//!
//! A level keeps its shops ([`Shop`]): the shop floor, the keeper and where it stands, and how the
//! keeper stands toward the player. The goods lying on the floor carry a mark of their own
//! ([`Stack::is_for_sale`]), given when the level is made, by each restock (`restock.rs`), and to
//! what the keeper takes in a deal; what the player drops there has none and stays theirs. While
//! the keeper trades ([`ShopStatus::Open`]), what is marked and worth something is for sale
//! ([`ShopView::price`]): it changes hands in a deal alone (`barter.rs`), and is not picked up,
//! eaten, or drunk where it lies. Rotten food is worth nothing, so it is not for sale.
//!
//! - **Entering** the shop floor the keeper greets the player with the shop's sign.
//! - **An outrage**: a keeper the player attacks, or who catches them stealing, joins the outraged
//!   faction (hostile to the player) and trades no more ([`ShopStatus::Outraged`]). A keeper's
//!   death leaves its goods free to take ([`ShopStatus::Abandoned`]).
//!
//! Prices follow the player's favour ([`favour`]): their Presence and their Negotiation skill,
//! never shown but as gold. A deal made may train Negotiation ([`Use::Deal`]).

use crate::action::Positions;
use crate::content::StatUse;
use crate::content::{Content, MAX_FAVOUR, ShopId, ShopPlan, Shops};
use crate::geom::Pos;
use crate::inventory::Inventory;
use crate::lang::{Arg, Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::perception::ShopView;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::{ActorId, Deed, LevelState, World};
use serde::{Deserialize, Serialize};

/// How a shop's keeper stands toward the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShopStatus {
    /// It trades: everything worth something lying in the shop is for sale.
    #[default]
    Open,
    /// It was robbed or attacked: hostile to the player, it trades no more.
    Outraged,
    /// It is dead: what lies in the shop is free to take.
    Abandoned,
}

impl ShopStatus {
    fn is_open(&self) -> bool {
        *self == ShopStatus::Open
    }
}

/// A shop on a level, kept in the level's state (saved, hashed).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shop {
    pub kind: ShopId,
    pub keeper: ActorId,
    /// The keeper's name.
    pub name: String,
    /// The shop floor's corners, inclusive.
    pub min: Pos,
    pub max: Pos,
    /// Where the keeper stands.
    pub post: Pos,
    pub status: ShopStatus,
    /// The player level its goods are restocked up to (`restock.rs`); 0 until the first.
    pub stocked: u8,
    /// How the player's haggling over goods outside the trade went, once tried (`barter.rs`):
    /// `Some(true)` with a keeper in a mood to deal. Forgotten at each restock.
    pub dealing: Option<bool>,
    /// The gold's worth of deals here that has not come to a full one yet (`barter.rs`).
    pub dealt: u32,
    /// The same of the purchases alone, for the deed of buying.
    pub bought: u32,
}

impl Shop {
    /// The shop `plan` lays out, kept by actor `keeper`.
    pub(crate) fn from_plan(plan: &ShopPlan, keeper: ActorId) -> Self {
        Self {
            kind: plan.kind,
            keeper,
            name: plan.keeper.clone(),
            min: plan.min,
            max: plan.max,
            post: plan.post,
            status: ShopStatus::Open,
            stocked: 0,
            dealing: None,
            dealt: 0,
            bought: 0,
        }
    }

    /// Whether `p` is on the shop floor.
    pub fn contains(&self, p: Pos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }

    /// Whether its keeper trades with someone on `p`: on the shop floor, or beside the keeper's
    /// post (in the door).
    pub fn serves(&self, p: Pos) -> bool {
        self.is_open() && (self.contains(p) || self.post.chebyshev(p) <= 1)
    }

    /// Marks everything lying on its floor on `level` as its goods.
    pub(crate) fn mark_goods(&self, level: &mut LevelState) {
        let floor = (level.objects.iter_mut()).filter(|(p, _)| self.contains(**p));
        for stack in floor.flat_map(|(_, pile)| pile) {
            stack.set_for_sale(true);
        }
    }

    /// Whether its keeper trades.
    pub fn is_open(&self) -> bool {
        self.status.is_open()
    }

    /// Its sign, by its key: "Grimbold's General Store".
    pub fn sign(&self, content: &Content) -> Arg {
        content.shops().get(self.kind).sign(&self.name)
    }

    /// Whether everything is well formed for `content` (a guard for loaded saves).
    pub(crate) fn is_valid_for(&self, content: &Content, width: i32, height: i32) -> bool {
        let inside = |p: Pos| (0..width).contains(&p.x) && (0..height).contains(&p.y);
        usize::from(self.kind.0) < content.shops().defs().len()
            && inside(self.min)
            && inside(self.max)
    }
}

/// `count` of `stack`: the same object, with the same magic.
pub fn part_of(stack: &Stack, count: u32) -> Stack {
    let mut part = stack.clone();
    part.count = count;
    part
}

/// How far prices move in `actor`'s favour, in percent: the shops' `presence`
/// for each point of their Presence modifier, plus what their skills give (Negotiation's
/// bargaining), plus what a good keeper makes of their alignment, at most
/// [`MAX_FAVOUR`] either way. Talents (the merchant's Haggler) add
/// theirs before the cap. Never shown.
pub fn favour(content: &Content, shops: &Shops, actor: &crate::world::Actor) -> i32 {
    let alignment = crate::world::character::alignment::keeper_favour(content, shops, actor);
    (haggling(content, shops, actor) + alignment).clamp(-MAX_FAVOUR, MAX_FAVOUR)
}

/// What `actor`'s own gifts for haggling give, in percent, before the cap: their Presence (as
/// the rules read it: raised by what they wear and wield, moved by status effects,
/// lowered by stat damage), their skills, and their talents, without a keeper's view of their
/// alignment. A service's price moves by it (`service.rs`: a healer's and a sage's).
pub fn haggling(content: &Content, shops: &Shops, actor: &crate::world::Actor) -> i32 {
    let presence = actor.effective_stats().modifier(Stat::Presence);
    let presence = presence * i32::from(shops.presence);
    let bargain = actor.skill_effect(content, Effect::Bargain);
    presence + bargain + actor.talent_mods(content).fortune.favour_percent
}

/// How many of `object` `stacks` hold.
pub fn count_of(stacks: &[Stack], object: crate::content::ObjectId) -> u32 {
    (stacks.iter())
        .filter(|s| s.object == object)
        .map(|s| s.count)
        .sum()
}

/// Takes `amount` of `object` out of `inventory`, from the last stack back; the stacks that
/// empty are gone. Returns their positions.
pub(in crate::world) fn take(
    inventory: &mut Inventory,
    object: crate::content::ObjectId,
    amount: u32,
    content: &Content,
) -> Positions {
    let mut left = amount;
    for at in (0..inventory.len()).rev() {
        if inventory[at].object == object && left > 0 {
            let taken = inventory[at].count.min(left);
            inventory.change(at, content, |s| s.count -= taken);
            left -= taken;
        }
    }
    let gone = Positions::of((0..inventory.len()).filter(|&i| inventory[i].count == 0));
    inventory.remove(&gone, content);
    gone
}

impl World {
    /// The shops of the content, which a level with shops always has.
    fn shop_kinds(&self) -> &Shops {
        self.content.shops()
    }

    /// A deal was made (goods paid for, or sold): Negotiation's mark, Presence's for the trade,
    /// and another of Presence's when Negotiation bettered the price.
    pub(in crate::world) fn train_deal(&mut self) {
        self.train(Use::Deal);
        self.train_stat(StatUse::Trade);
        if self
            .state
            .player()
            .skill_effect(&self.content, Effect::Bargain)
            > 0
        {
            self.train_stat(StatUse::Bargained);
        }
    }

    /// What `stack` lying at `p` costs, if it is for sale there.
    pub(in crate::world) fn asking_price(&self, p: Pos, stack: &Stack) -> Option<u32> {
        let shop = (self.state.current().shops.iter()).find(|s| s.is_open() && s.contains(p))?;
        ShopView::of(shop, &self.content, self.state.player(), self.state.time).price(stack)
    }

    /// Moves `amount` gold from actor `from`'s pack into actor `to`'s (paying a shop, a
    /// service's price).
    pub(super) fn hand_over(&mut self, from: ActorId, to: ActorId, amount: u32) {
        if amount == 0 {
            return;
        }
        let currency = self.shop_kinds().currency;
        let content = self.content.clone();
        if let Some(giver) = self.state.actors.get_mut(&from) {
            take(
                &mut giver.edit(&content).inventory,
                currency,
                amount,
                &content,
            );
        }
        if let Some(taker) = self.state.actors.get_mut(&to) {
            let gold = Stack::new(currency, amount);
            taker.edit(&content).inventory.add(gold, &content);
        }
    }

    /// The player came from `from` to `to` of the current level (`None`: another level), whatever
    /// moved them: entering an open shop the keeper greets them.
    pub(in crate::world) fn shop_step(&mut self, from: Option<Pos>, to: Pos) {
        let entered = (self.state.current().shops.iter())
            .find(|s| s.is_open() && s.contains(to) && !from.is_some_and(|p| s.contains(p)));
        if let Some(shop) = entered {
            let sign = shop.sign(&self.content);
            self.say(Msg::new(msg::people::WELCOME_SHOP).role("shop", sign));
        }
    }

    /// The keeper of shop `i` on the current level turns on the player: it joins the outraged
    /// faction and trades no more.
    fn outrage(&mut self, i: usize) {
        let outraged = self.shop_kinds().outraged;
        let shop = &mut self.state.current_mut().shops[i];
        shop.status = ShopStatus::Outraged;
        let keeper = shop.keeper;
        if let Some(actor) = self.state.actors.get_mut(&keeper) {
            actor.turn_on_player(&self.content, outraged);
        }
    }

    /// The player attacked actor `target` (`provoke.rs`): a keeper of an open shop on the
    /// current level is outraged (said after the attack's own messages).
    pub(super) fn shop_provoked(&mut self, target: ActorId) {
        let shops = &self.state.current().shops;
        let Some(i) = shops.iter().position(|s| s.is_open() && s.keeper == target) else {
            return;
        };
        self.robbed(i);
        self.player_did(Deed::AttackedShopkeeper);
    }

    /// Shop `i` on the current level is robbed or its keeper attacked: they are outraged, and say
    /// so after what the player did.
    pub(super) fn robbed(&mut self, i: usize) {
        let keeper = Phrase::literal(&self.state.current().shops[i].name);
        self.outrage(i);
        self.action
            .news
            .push(Msg::new(msg::people::PAY_FOR_THAT).role("who", keeper));
    }

    /// Actor `victim` caught the player stealing from it: a keeper of an
    /// open shop on the current level is outraged, as a robbed one is, and says so. Returns
    /// whether it was one.
    pub(in crate::world) fn caught_stealing(&mut self, victim: ActorId) -> bool {
        let shops = &self.state.current().shops;
        let Some(i) = shops.iter().position(|s| s.is_open() && s.keeper == victim) else {
            return false;
        };
        let keeper = Phrase::literal(&shops[i].name);
        self.outrage(i);
        self.say(Msg::new(msg::people::CATCHES_STEALING).role("who", keeper));
        true
    }

    /// Actor `id` on level `level` died: a shop it kept is abandoned, its goods free to take.
    pub(in crate::world) fn keeper_died(&mut self, id: ActorId, level: &str) {
        let Some(level) = self.state.levels.get_mut(level) else {
            return;
        };
        for shop in level.shops.iter_mut().filter(|s| s.keeper == id) {
            shop.status = ShopStatus::Abandoned;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_taken_comes_off_the_last_stacks_first() {
        let (a, b) = (crate::content::ObjectId(1), crate::content::ObjectId(2));
        let s = Stack::new;
        let content = crate::test_support::builtin();
        let inventory = vec![s(a, 1), s(b, 5), s(a, 1), s(b, 3)];
        let mut pack = Inventory::new(inventory, Default::default(), &content);
        let gone = take(&mut pack, b, 4, &content);
        assert_eq!(*pack, [s(a, 1), s(b, 4), s(a, 1)]);
        assert_eq!(gone, Positions::of([3]));
        assert_eq!(count_of(&pack, b), 4);
    }
}
