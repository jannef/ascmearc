//! Shops as the player knows them: their signs, keepers, and prices.

use super::{CellView, PerceptionView};
use crate::ability::Ability;
use crate::action::{Action, Meal};
use crate::content::{ClassActive, Content, Draught, Shops, StairsDir};
use crate::geom::Pos;
use crate::object::Stack;
use crate::time::GameTime;
use crate::world::{Shop, map_above, explore_step, stairs_toward, way_to};

/// A shop as the player knows it: its sign, its keeper's name, and its prices
/// for them, in gold. Never the value, the markup, or how their Presence or skills move the
/// prices.
#[derive(Clone, Copy, Debug)]
pub struct ShopView<'a> {
    pub(super) shop: &'a Shop,
    pub(super) shops: &'a Shops,
    pub(super) content: &'a Content,
    /// The player's favour (`world::favour`), hidden: only prices come of it.
    pub(super) favour: i32,
    /// The moment it is: rotten food is worth nothing, which only the
    /// prices tell.
    pub(super) now: GameTime,
}

impl<'a> ShopView<'a> {
    /// Whether `stack` is rotten food, which the shop neither sells nor buys.
    fn spoilt(&self, stack: &Stack) -> bool {
        crate::rot::stage(self.content, stack, self.now).is_some_and(|s| s.is_rotten())
    }

    /// What `stack` costs on the bill (what the player took is priced as it was).
    pub(super) fn bill(&self, stack: &Stack) -> u32 {
        (self.shops).price(self.content, self.shop.kind, stack, self.favour)
    }

    /// Its sign, by its key: "Grimbold's General Store".
    pub fn sign(&self) -> crate::lang::Arg {
        self.shop.sign(self.content)
    }

    /// Its keeper's name.
    pub fn keeper(&self) -> &'a str {
        &self.shop.name
    }

    /// Whether `p` is on its floor.
    pub fn contains(&self, p: Pos) -> bool {
        self.shop.contains(p)
    }

    /// Whether `p` is one of its ways out (its door, in plain sight): a step out there owing
    /// anything is turned back, any other way out is theft.
    pub fn is_exit(&self, p: Pos) -> bool {
        self.shop.is_exit(p)
    }

    /// Whether its keeper has warned the player, owing more than they carry, that walking out
    /// is theft: the next step out of the door, still short, is (`World::turned_back`).
    pub fn warned(&self) -> bool {
        self.shop.warned
    }

    /// What it asks for `stack` lying on its floor, if it is for sale (worth something, not the
    /// currency, not rotten food).
    pub fn price(&self, stack: &Stack) -> Option<u32> {
        let price = if self.spoilt(stack) {
            0
        } else {
            self.bill(stack)
        };
        (price > 0).then_some(price)
    }

    /// What it offers for `stack`, if it buys it (never rotten food).
    pub fn offer(&self, stack: &Stack) -> Option<u32> {
        if self.spoilt(stack) {
            return None;
        }
        let offer = (self.shops).offer(self.content, self.shop.kind, stack, self.favour);
        (offer > 0).then_some(offer)
    }

    /// What the player owes it.
    pub fn owed(&self) -> u32 {
        self.shop.owed(self.shops, self.content, self.favour)
    }
}

/// What a shop would pay for the player's own things among the stacks they chose to drop there: the
/// offer and what it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sale {
    pub offer: u32,
    pub stacks: Vec<Stack>,
}

impl<'a> PerceptionView<'a> {
    /// The open shop the player stands in.
    pub fn shop_here(&self) -> Option<ShopView<'a>> {
        self.shop_at(self.snapshot.viewer)
    }

    /// The price of `stack` lying at `p`, a cell in sight, if it is for sale there (look mode:
    /// "a dagger (for sale, 45 gold)").
    pub fn price_tag(&self, p: Pos, stack: &Stack) -> Option<u32> {
        if !self.snapshot.sees_actors_at(p) {
            return None;
        }
        self.shop_at(p)?.price(stack)
    }

    /// What the player owes, and to whom, if a step onto `to` leaves the open shop they stand in
    /// (onto ground they know is walkable): by a way out ([`ShopView::is_exit`]) the keeper turns
    /// them back, any other way is theft, so presentation asks first.
    pub fn owed_on_leaving(&self, to: Pos) -> Option<(ShopView<'a>, u32)> {
        let view = self.shop_here()?;
        let walkable = match self.cell(to) {
            CellView::Visible(t) | CellView::Remembered(t) => self.content.terrain(t).walkable,
            CellView::Unknown => false,
        };
        let owed = view.owed();
        (!view.contains(to) && walkable && owed > 0).then_some((view, owed))
    }

    /// Whether a step onto `to` leaves the shop owing by no way out of it, where no keeper turns
    /// the player back: theft.
    pub(crate) fn steals_by_step(&self, to: Pos) -> bool {
        (self.owed_on_leaving(to)).is_some_and(|(shop, _)| !shop.is_exit(to))
    }

    /// What the player owes, and to whom, if `action`, as far as they know, could carry them out
    /// of the open shop they stand in and so make a thief of them: presentation asks first. A
    /// step, and a run's first, is asked about by its cell ([`Self::owed_on_leaving`]). What an
    /// unknown scroll or potion does is a gamble, asked about by nobody.
    pub fn owed_if_done(&self, action: &Action) -> Option<(ShopView<'a>, u32)> {
        let shop = self.shop_here()?;
        let owed = shop.owed();
        (owed > 0 && self.may_carry_out(&shop, action)).then_some((shop, owed))
    }

    /// Whether `action` could carry the player off `shop`'s floor past its keeper.
    fn may_carry_out(&self, shop: &ShopView<'_>, action: &Action) -> bool {
        let (content, here) = (self.content, self.viewer());
        let stairs = |way| (self.level.stairs_at(here)).is_some_and(|s| s.dir == way);
        let blinks = |spell| content.spell(spell).effect.blink.is_some();
        let known = |stack: &&Stack| self.lore.is_identified(stack.object);
        let usable = |ability| {
            (self.abilities().iter()).any(|a| a.ability == ability && a.unavailable.is_none())
        };
        match action {
            Action::Ascend => {
                let level = self.level.id();
                stairs(StairsDir::Up) || map_above(content, self.campaign, level, here).is_some()
            }
            Action::Descend => stairs(StairsDir::Down),
            Action::RunToStairs(way) => (stairs_toward(self, *way))
                .is_some_and(|to| self.may_carry_out(shop, &Action::RunTo(to))),
            Action::RunTo(to) => way_to(self, *to).is_some_and(|way| {
                way.first()
                    .is_some_and(|d| self.steals_by_step(here.step(*d)))
            }),
            Action::Explore => {
                explore_step(self).is_ok_and(|d| self.steals_by_step(here.step(d)))
            }
            Action::Cast(id, _) => (content.spell_id(id))
                .is_some_and(|spell| blinks(spell) && usable(Ability::Spell(spell))),
            Action::Read { item, .. } => (self.inventory().get(*item).filter(known))
                .and_then(|s| content.object(s.object).read.as_ref()?.spell())
                .is_some_and(blinks),
            Action::Eat(meal) => {
                let stack = match *meal {
                    Meal::Pack(i) => self.inventory().get(i),
                    Meal::Floor(i) => self.objects(here).get(i),
                };
                (stack.filter(known))
                    .and_then(|s| content.object(s.object).drink.as_ref())
                    .is_some_and(|drink| drink.does == Draught::Blink)
            }
            // The keeper steps into the way of a charge out of the door (`charge.rs`).
            Action::UseAt(ClassActive::Charge, at) => {
                (here.line_between(*at).find(|&p| !shop.contains(p)))
                    .is_some_and(|p| self.steals_by_step(p))
                    && usable(Ability::Class(ClassActive::Charge))
            }
            _ => false,
        }
    }
}
