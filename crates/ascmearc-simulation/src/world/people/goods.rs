//! Where a shop's goods lie: on display on its floor, in glass cases, or in the keeper's pack,
//! the dearer the safer ([`crate::content::Places`], `data/shops.toml`'s `[places]`). All three
//! are one stock ([`Shop::goods`]): the trade window sells it whole (`barter.rs`), and a restock
//! takes from it and adds to it (`restock.rs`).
//!
//! - **A glass case** is terrain (its `case` field) one cannot step onto but sees into: what it
//!   holds is the pile on its cell, one stack. Walking into it opens the trade window with that
//!   marked. Its lock is picked only to steal (`shoplift.rs`). A kick breaks it, as
//!   digging and an explosion do, with the noise of a kick, and that robs the shop
//!   ([`World::broke_case`]).
//! - **The keeper's pack** holds its goods beside its own kit and purse. A dead keeper drops them
//!   with the rest.
//!
//! A good is laid by how many of the shop's others are worth as much or more. As a shop is first
//! stocked, what lies on its floor, laid there by a level file or the generator, is put where it
//! belongs, the dearest first ([`World::arrange_goods`]).

use super::shop::Shop;
use crate::action::Positions;
use crate::content::{Content, Shelf};
use crate::geom::Pos;
use crate::msg;
use crate::object::{Stack, add_to_pile};
use crate::world::{Deed, LevelState, World};
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// Where one of a shop's goods lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    /// On a cell, on the floor or in a case: its place in the pile there.
    Lies(Pos, usize),
    /// In the keeper's pack, at this position.
    Kept(usize),
}

impl Shop {
    /// The shop's goods: what lies on its cells of `level`, by cell, then those in its keeper's
    /// pack, `pack`.
    pub fn goods<'a>(
        &self,
        level: &'a LevelState,
        pack: &'a [Stack],
    ) -> impl Iterator<Item = (Place, &'a Stack)> + use<'a> {
        let (min, max) = (self.min, self.max);
        let inside = move |p: Pos| p.x >= min.x && p.x <= max.x && p.y >= min.y && p.y <= max.y;
        let lie = (level.objects.iter())
            .filter(move |(p, _)| inside(**p))
            .flat_map(|(&p, pile)| {
                (pile.iter().enumerate()).map(move |(k, s)| (Place::Lies(p, k), s))
            });
        let kept = pack.iter().enumerate().map(|(k, s)| (Place::Kept(k), s));
        lie.chain(kept).filter(|(_, s)| s.is_for_sale())
    }

    /// Its first case with nothing in it.
    fn free_case(&self, level: &LevelState, content: &Content) -> Option<Pos> {
        self.cells().find(|p| {
            (level.terrain.get(*p)).is_some_and(|&t| content.terrain(t).case)
                && !level.objects.contains_key(p)
        })
    }

    /// The cells of its floor, row by row.
    pub(super) fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        let (min, max) = (self.min, self.max);
        (min.y..=max.y).flat_map(move |y| (min.x..=max.x).map(move |x| Pos::new(x, y)))
    }
}

impl World {
    /// The goods of shop `i` of level `id`.
    pub(super) fn goods_of(&self, id: &str, i: usize) -> Vec<(Place, &Stack)> {
        let level = &self.state.levels[id];
        let shop = &level.shops[i];
        let keeper = self.state.actors.get(&shop.keeper);
        let pack = keeper.map_or(&[][..], |k| k.inventory.stacks());
        shop.goods(level, pack).collect()
    }

    /// As many of each of the goods of shop `i` of level `id` as `taken` says are gone from where
    /// they lay.
    pub(super) fn take_goods(&mut self, (id, i): (&str, usize), taken: &BTreeMap<Place, u32>) {
        let content = self.content.clone();
        let level = self.state.levels.get_mut(id).expect("the shop's level");
        let mut kept = Vec::new();
        for (&place, &n) in taken {
            match place {
                Place::Lies(p, k) => {
                    level.objects.get_mut(&p).expect("goods lie there")[k].count -= n;
                }
                Place::Kept(k) => kept.push((k, n)),
            }
        }
        level.objects.retain(|_, pile| {
            pile.retain(|s| s.count > 0);
            !pile.is_empty()
        });
        let keeper = level.shops[i].keeper;
        let Some(keeper) = self
            .state
            .actors
            .get_mut(&keeper)
            .filter(|_| !kept.is_empty())
        else {
            return;
        };
        let mut keeper = keeper.edit(&content);
        for &(k, n) in &kept {
            keeper.inventory.change(k, &content, |s| s.count -= n);
        }
        let gone = kept.iter().map(|&(k, _)| k);
        let gone = Positions::of(gone.filter(|&k| keeper.inventory[k].count == 0));
        keeper.inventory.remove(&gone, &content);
    }

    /// Lays `stack`, new to shop `i` of level `id`, where its worth among the shop's goods says
    /// (the module docs), or on `floor`.
    pub(super) fn lay_good(&mut self, (id, i): (&str, usize), stack: Stack, floor: Pos) {
        let content = self.content.clone();
        let goods = self.goods_of(id, i);
        let worth = stack.worth(&content);
        let dearer = goods.iter().filter(|(_, s)| s.worth(&content) >= worth);
        let laid = (content.shops().places).of(dearer.count(), goods.len() + 1);
        self.put_good((id, i), stack, laid, floor);
    }

    /// Puts `stack` for sale where `laid` says; on `floor` when no case is free.
    fn put_good(&mut self, (id, i): (&str, usize), mut stack: Stack, laid: Shelf, floor: Pos) {
        let content = self.content.clone();
        stack.set_for_sale(true);
        // Sold on, it is this keeper's.
        stack.set_stolen(None);
        let level = self.state.levels.get_mut(id).expect("the shop's level");
        let shop = &level.shops[i];
        if laid == Shelf::Keeper
            && let Some(keeper) = self.state.actors.get_mut(&shop.keeper)
        {
            keeper.edit(&content).inventory.add(stack, &content);
            return;
        }
        let case = (laid == Shelf::Case).then(|| shop.free_case(level, &content));
        let at = case.flatten().unwrap_or(floor);
        add_to_pile(level.objects.entry(at).or_default(), &[stack], &content);
    }

    /// Puts the goods lying in shop `i` of level `id` where they belong, the dearest first.
    pub(super) fn arrange_goods(&mut self, (id, i): (&str, usize)) {
        let content = self.content.clone();
        let mut goods: Vec<(Place, Stack)> = (self.goods_of(id, i).into_iter())
            .map(|(place, s)| (place, s.clone()))
            .collect();
        goods.sort_by_key(|(_, s)| Reverse(s.worth(&content)));
        let (places, all) = (content.shops().places, goods.len());
        let moved = goods.into_iter().enumerate().filter_map(|(k, (place, s))| {
            match (places.of(k, all), place) {
                (Shelf::Floor, _) | (_, Place::Kept(_)) => None,
                (laid, Place::Lies(p, _)) => Some((place, p, s, laid)),
            }
        });
        let moved: Vec<_> = moved.collect();
        let taken = moved.iter().map(|(place, _, s, _)| (*place, s.count));
        self.take_goods((id, i), &taken.collect());
        for (_, p, stack, laid) in moved {
            self.put_good((id, i), stack, laid, p);
        }
    }

    /// Whether a glass case broken lies at `p` of the current level.
    pub(in crate::world) fn is_broken_case(&self, p: Pos) -> bool {
        let case = (self.content.case_terrain()).and_then(|c| self.content.terrain(c).breaks);
        case.is_some_and(|b| self.state.current().terrain.get(p) == Some(&b.becomes))
    }

    /// The player broke what stood at `p` of the current level: a glass case of an open shop is a
    /// robbery.
    pub(in crate::world) fn broke_case(&mut self, p: Pos) {
        if !self.is_broken_case(p) {
            return;
        }
        let shops = &self.state.current().shops;
        if let Some(i) = shops.iter().position(|s| s.is_open() && s.contains(p)) {
            self.turn_shop(i, msg::people::PAY_FOR_THAT);
            self.player_did(Deed::Theft);
        }
    }
}
