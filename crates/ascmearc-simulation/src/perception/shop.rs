//! Shops as the player knows them: their signs, keepers, and prices, and the barter with a keeper.

use super::PerceptionView;
use crate::action::Deal;
use crate::content::{Content, Shops};
use crate::geom::Pos;
use crate::object::Stack;
use crate::time::GameTime;
use crate::world::{
    Actor, ActorId, LevelState, Place, Shop, Terms, count_of, favour, part_of, settle,
};
use std::collections::BTreeMap;

/// A shop as the player knows it: its sign, its keeper's name, and its prices
/// for them, in gold. Never the value, the markup, or how their Presence or skills move the
/// prices.
#[derive(Clone, Copy, Debug)]
pub struct ShopView<'a> {
    shop: &'a Shop,
    shops: &'a Shops,
    content: &'a Content,
    /// The player's favour (`world::favour`), hidden: only prices come of it.
    favour: i32,
    /// The moment it is: rotten food is worth nothing, which only the
    /// prices tell.
    now: GameTime,
}

impl<'a> ShopView<'a> {
    /// `shop` as it trades with `player` at `now`: the one place its prices for them come from.
    pub(crate) fn of(shop: &'a Shop, content: &'a Content, player: &Actor, now: GameTime) -> Self {
        let shops = content.shops();
        Self {
            shop,
            shops,
            content,
            favour: favour(content, shops, player),
            now,
        }
    }

    /// Whether `stack` is rotten food, which the shop neither sells nor takes.
    fn spoilt(&self, stack: &Stack) -> bool {
        crate::rot::stage(self.content, stack, self.now).is_some_and(|s| s.is_rotten())
    }

    /// Its sign, by its key: "Grimbold's General Store".
    pub fn sign(&self) -> crate::lang::Arg {
        self.shop.sign(self.content)
    }

    /// Its keeper's name.
    pub fn keeper(&self) -> &'a str {
        &self.shop.name
    }

    pub(crate) fn keeper_id(&self) -> ActorId {
        self.shop.keeper
    }

    pub(crate) fn post(&self) -> Pos {
        self.shop.post
    }

    /// Whether `p` is on its floor.
    pub fn contains(&self, p: Pos) -> bool {
        self.shop.contains(p)
    }

    /// Whether the keeper is in a mood to deal, as the player was told (`world/people/barter.rs`).
    pub fn dealing(&self) -> bool {
        self.shop.dealing == Some(true)
    }

    /// What it asks for `stack` of the goods on its floor, if it is for sale (the shop's own, worth
    /// something, not rotten food).
    pub fn price(&self, stack: &Stack) -> Option<u32> {
        if !stack.is_for_sale() || self.spoilt(stack) {
            return None;
        }
        let price = (self.shops).price(self.content, self.shop.kind, stack, self.favour);
        (price > 0).then_some(price)
    }

    /// Whether the shop deals in things like `stack`; its keeper takes others for less.
    pub fn deals_in(&self, stack: &Stack) -> bool {
        self.shops.buys(self.content, self.shop.kind, stack)
    }

    /// What the keeper gives for `stack` of the player's, if they take it (never rotten food).
    pub fn offer(&self, stack: &Stack) -> Option<u32> {
        if self.spoilt(stack) {
            return None;
        }
        let (kind, dealing) = (self.shop.kind, self.dealing());
        let offer = (self.shops).offer(self.content, kind, stack, self.favour, dealing);
        (offer > 0).then_some(offer)
    }
}

/// The barter with someone who trades with the player where they stand: what may change hands,
/// which a [`Deal`] names by its place in these lists. The window and the rules both read it.
#[derive(Clone, Debug)]
pub struct Barter<'a> {
    pub shop: ShopView<'a>,
    pub pack: &'a [Stack],
    /// The inventory positions the keeper takes: not a quest's object, nor a cursed thing worn.
    pub own: Vec<usize>,
    /// The goods for sale, wherever they lie ([`Shop::goods`](crate::world::Shop::goods)).
    pub goods: Vec<Place>,
    /// The gold the player carries.
    pub gold: u32,
    /// The gold in the keeper's purse.
    pub purse: u32,
    level: &'a LevelState,
    kept: &'a [Stack],
}

impl<'a> Barter<'a> {
    /// The stack of the `i`-th of the goods.
    pub fn good(&self, i: usize) -> Option<&'a Stack> {
        match *self.goods.get(i)? {
            Place::Lies(p, k) => self.level.objects_at(p).get(k),
            Place::Kept(k) => self.kept.get(k),
        }
    }

    /// What `deal` gives, what it takes and the price of that, and its terms; `None` when it names
    /// nothing, or anything that is not there to be traded in that number.
    pub(crate) fn settle(&self, deal: &Deal) -> Option<(Vec<Stack>, Vec<Stack>, u32, Terms)> {
        let side = |named: &BTreeMap<usize, u32>, stack: &dyn Fn(usize) -> Option<&'a Stack>| {
            (named.iter())
                .map(|(&i, &n)| {
                    let stack = stack(i).filter(|s| (1..=s.count).contains(&n))?;
                    Some(part_of(stack, n))
                })
                .collect::<Option<Vec<Stack>>>()
        };
        let own = |i: usize| self.pack.get(i).filter(|_| self.own.contains(&i));
        let give = side(&deal.give, &own)?;
        let take = side(&deal.take, &|i| self.good(i))?;
        if give.is_empty() && take.is_empty() {
            return None;
        }
        let gives = give.iter().map(|s| self.shop.offer(s).unwrap_or(0));
        let takes = take.iter().map(|s| self.shop.price(s).unwrap_or(0));
        let sum = |worth: &mut dyn Iterator<Item = u32>| worth.fold(0, u32::saturating_add);
        let (gives, takes) = (sum(&mut { gives }), sum(&mut { takes }));
        let terms = settle(gives, takes, self.gold, self.purse);
        Some((give, take, takes, terms))
    }
}

impl<'a> PerceptionView<'a> {
    /// The price of `stack` lying at `p`, a cell in sight, if it is for sale there (look mode:
    /// "a dagger (for sale, 45 gold)").
    pub fn price_tag(&self, p: Pos, stack: &Stack) -> Option<u32> {
        if !self.snapshot.sees_things_at(p) {
            return None;
        }
        self.shop_at(p)?.price(stack)
    }

    /// The barter the player may have where they stand, if someone trades with them there: a
    /// shop's keeper, for now.
    pub fn barter(&self) -> Option<Barter<'a>> {
        let here = self.viewer();
        let shop = (self.level.shops.iter()).find(|s| s.serves(here))?;
        let view = ShopView::of(shop, self.content, self.player, self.time);
        let pack: &[Stack] = &self.player.inventory;
        let own = (0..pack.len()).filter(|&i| {
            let bound = self.player.equipment().holds(i) && pack[i].is_cursed(self.content);
            !bound
                && !crate::world::untakeable_in(self.quests, &pack[i])
                && view.offer(&pack[i]).is_some()
        });
        let goods = (shop.goods(self.level, self.trader))
            .filter(|(_, s)| view.price(s).is_some())
            .map(|(place, _)| place);
        Some(Barter {
            shop: view,
            pack,
            own: own.collect(),
            goods: goods.collect(),
            gold: count_of(pack, self.content.shops().currency),
            purse: count_of(self.trader, self.content.shops().currency),
            level: self.level,
            kept: self.trader,
        })
    }
}
