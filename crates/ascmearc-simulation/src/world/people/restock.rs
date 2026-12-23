//! Shops restocking as the player gains levels (the numbers are
//! `data/rules/restock.toml`, `content/restock.rs`; a town's bonuses its `[town.restock]`,
//! `content/town.rs`).
//!
//! - **When** ([`World::restock_shops`], one line in `experience.rs::rise_from` and one after each
//!   level is first made in `travel.rs`): every shop on every level made so far catches up to the
//!   player's level, one restock for each level from the one after its `stocked` (or 2) to the
//!   player's, then `stocked` is the player's level. Every level made is kept in the world state,
//!   so a level-up restocks the shops of levels the player is away from at once, with the
//!   bonuses of that moment; a level made later catches up as it is made. A level lost and gained
//!   again restocks nothing: each level counts once. Only a shop whose keeper trades restocks.
//! - **A restock** ([`World::restock`]): from its own stream, `restock/<level>/<shop>/<player
//!   level>`, so what comes does not depend on when or whether the player looks: `gone` stacks
//!   of goods lying on the shop floor (what the shop trades, never its kind's `always`) leave,
//!   chosen evenly, first from what the shop has outgrown (goods of a class it stocks that it
//!   no longer draws at this item level); then the kind's `always` objects missing from
//!   the floor come back, and `come` stacks more are drawn from what the kind stocks
//!   (`Shops::goods`: a base item only once the restock's item level reaches its own, as
//!   loot's; any other good within the `reach` above it and not below its class's floor, a
//!   staple at any level), each on a free cell of the
//!   shop floor (plain ground, nothing lying there, no trap or fire, not the keeper's
//!   post; who stands where does not count, so goods may come to lie under a creature), made at
//!   the restock's item level (`Shops::lay_out`).
//! - **The keeper's purse** is filled up to what its kind of shop has for the player's level
//!   (`ShopPurse::at`); what it holds above that stays.
//! - **The item level** ([`crate::content::RestockRules::item_level`]): the player's level, the
//!   level's own item level for a shop in no town (its record's: a floor's danger), and the
//!   town's bonus ([`World::restock_bonus`]).
//! - **The talk** ([`World::economy_lines`], from `talk.rs::one_liner`): in a town, a speaker's
//!   `[dialogue.economy]` `better` lines while its bonus is above 0, else its `hard` ones.

use crate::content::{Content, Dialogue, DialogueLine, TownDef};
use crate::geom::Pos;
use crate::magic::loot::pick_weighted;
use crate::object::Stack;
use crate::rng::Rng;
use crate::world::{World, count_of};

impl World {
    /// What town `town` adds to its shops' restocking now, in hundredths of an item level: each
    /// quest its `[town.restock]` names that is done, and its share of the player's stake's bonus
    /// once its `after` quest is done.
    pub(crate) fn restock_bonus(&self, town: &TownDef) -> u32 {
        let done = |quest: &str| (self.state.quests.record(quest)).is_some_and(|r| r.completed > 0);
        let stake = (self.content.restock()).invest_bonus(self.state.fund.gold());
        (town.restock.as_ref()).map_or(0, |restock| restock.bonus(stake, done))
    }

    /// Every shop's goods catch up to the player's level (the module docs). A shop out of focus
    /// on a world (frozen, or stored with its chunk) waits, and catches up as its chunk comes
    /// into focus (`anchor.rs`).
    pub(in crate::world) fn restock_shops(&mut self) {
        let content = self.content.clone();
        let rules = content.restock();
        let player = self.player_level();
        if player <= 1 {
            return;
        }
        let ids: Vec<String> = self.state.levels.keys().cloned().collect();
        for id in ids {
            for i in 0..self.state.levels[&id].shops.len() {
                let level = &self.state.levels[&id];
                let shop = &level.shops[i];
                // Frozen too while its level's focus is left (the level left, `travel.rs`).
                if !level.in_focus(shop.min) || level.record_at(shop.min).frozen_at.is_some() {
                    continue;
                }
                // The town of the place it stands in: its level's, or a stamped level's chunk's.
                let town = content.town_at(&level.record_at(shop.min).id);
                let bonus = town.map_or(0, |t| self.restock_bonus(t));
                // A shop's goods are of the place it stands in (`LevelState::record_at`).
                let danger = match town {
                    Some(_) => 0,
                    None => level.record_at(shop.min).item_level,
                };
                let from = shop.stocked.max(1);
                if from >= player {
                    continue;
                }
                if shop.is_open() {
                    for level in from + 1..=player {
                        let made_at = rules.item_level(level, danger, bonus);
                        self.restock(&content, (&id, i), level, made_at);
                    }
                    self.fill_purse(&content, (&id, i), player);
                }
                if let Some(shop) =
                    (self.state.levels.get_mut(&id)).and_then(|l| l.shops.get_mut(i))
                {
                    shop.stocked = player;
                    shop.dealing = None;
                }
            }
        }
    }

    /// The purse of the keeper of shop `i` of level `id` is filled for the player's level `level`
    /// (the module docs).
    fn fill_purse(&mut self, content: &Content, (id, i): (&str, usize), level: u8) {
        let (shops, shop) = (content.shops(), &self.state.levels[id].shops[i]);
        let full = shops.get(shop.kind).purse.at(level);
        let Some(keeper) = self.state.actors.get_mut(&shop.keeper) else {
            return;
        };
        let short = full.saturating_sub(count_of(&keeper.inventory, shops.currency));
        if short > 0 {
            let gold = Stack::new(shops.currency, short);
            keeper.edit(content).inventory.add(gold, content);
        }
    }

    /// Shop `i` of level `id` restocks for the player's level `level`, its new goods made at
    /// item level `made_at` (the module docs).
    fn restock(&mut self, content: &Content, (id, i): (&str, usize), level: u8, made_at: u8) {
        let (shops, rules) = (content.shops(), content.restock());
        let mut rng = Rng::stream(self.state.seed, &format!("restock/{id}/{i}/{level}"));
        let now = self.state.time;
        let Some(state) = self.state.levels.get_mut(id) else {
            return;
        };
        let shop = state.shops[i].clone();
        let def = shops.get(shop.kind);
        // What goes: goods lying on the floor, by cell and then top first.
        let lying: Vec<(Pos, usize)> = (state.objects.iter())
            .filter(|(p, _)| shop.contains(**p))
            .flat_map(|(&p, pile)| {
                (pile.iter().enumerate())
                    .filter(|(_, s)| s.is_for_sale() && !def.always.contains(&s.object))
                    .map(move |(k, _)| (p, k))
            })
            .collect();
        // Stock the shop has outgrown (a good of a class it stocks that it no longer draws at
        // this item level: below its class's floor) goes first.
        let goods = shops.goods(content, shop.kind, made_at);
        let outgrown = |(p, k): &(Pos, usize)| {
            let o = state.objects[p][*k].object;
            shops.stocks(content, shop.kind, o) && !goods.iter().any(|&(g, _)| g == o)
        };
        let (mut stale, mut lying): (Vec<_>, Vec<_>) = lying.into_iter().partition(outgrown);
        let gone = rng.range(i32::from(rules.gone.0), i32::from(rules.gone.1));
        let mut chosen: Vec<(Pos, usize)> = Vec::new();
        for _ in 0..usize::try_from(gone)
            .unwrap_or(0)
            .min(stale.len() + lying.len())
        {
            let from = if stale.is_empty() {
                &mut lying
            } else {
                &mut stale
            };
            chosen.push(from.remove(rng.index(from.len())));
        }
        for (p, _) in &chosen {
            if let Some(pile) = state.objects.get_mut(p) {
                let mut k = 0;
                pile.retain(|_| {
                    k += 1;
                    !chosen.contains(&(*p, k - 1))
                });
            }
        }
        state.objects.retain(|_, pile| !pile.is_empty());
        // What comes: what the kind always has and is missing, then goods drawn.
        let on_floor = |o| {
            (state.objects.iter()).any(|(p, pile)| {
                shop.contains(*p) && pile.iter().any(|s| s.is_for_sale() && s.object == o)
            })
        };
        let missing: Vec<_> = (def.always.iter().copied())
            .filter(|&o| !on_floor(o))
            .collect();
        let mut free: Vec<Pos> = (shop.min.y..=shop.max.y)
            .flat_map(|y| (shop.min.x..=shop.max.x).map(move |x| Pos::new(x, y)))
            .filter(|&p| {
                p != shop.post
                    && (state.terrain.get(p)).is_some_and(|&t| content.terrain(t).is_plain_ground())
                    && !state.objects.contains_key(&p)
                    && !state.traps.contains_key(&p)
                    && !state.fires.contains_key(&p)
            })
            .collect();
        rng.shuffle(&mut free);
        let come = rng.range(i32::from(rules.come.0), i32::from(rules.come.1));
        let mut cells = free.into_iter();
        let drawn = (0..usize::try_from(come).unwrap_or(0)).map(|_| None);
        for always in missing.into_iter().map(Some).chain(drawn) {
            let Some(p) = cells.next() else {
                break;
            };
            let object = match always {
                Some(object) => object,
                None => match pick_weighted(&mut rng, &goods) {
                    Some(&object) => object,
                    None => break,
                },
            };
            let mut stack = shops.lay_out(content, &mut rng, object, made_at);
            crate::rot::made_at([&mut stack], content, now);
            stack.set_for_sale(true);
            state.objects.insert(p, vec![stack]);
        }
    }

    /// The one-liners about the town's trade `d` adds in the town the player is in (the module
    /// docs; the record where they stand, so on the walk its chunk or its outskirts); none
    /// outside a town.
    pub(in crate::world) fn economy_lines<'d>(&self, d: &'d Dialogue) -> &'d [DialogueLine] {
        let here = self.state.current().record_at(self.player_pos()).id;
        let (Some(economy), Some(town)) = (&d.economy, self.content.town_at(&here)) else {
            return &[];
        };
        match self.restock_bonus(town) > 0 {
            true => &economy.better,
            false => &economy.hard,
        }
    }
}
