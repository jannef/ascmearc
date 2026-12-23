//! Stealing in a shop that trades: goods off its floor, out of a glass case, or out of its
//! keeper's pack, and getting them out.
//!
//! - **One check** ([`World::notices_theft`]): a keeper who sees the player rolls as a watcher
//!   does to notice a hider (`combat/notice.rs`: the player's Dexterity and Stealth, the
//!   distance, the light), made harder by what the player is doing
//!   ([`ShopTheft`](crate::content::ShopTheft), `data/rules/steal.toml`). A keeper who does not
//!   see them notices nothing, and nothing is rolled.
//! - **Taking** a good ([`World::steal_good`]) is Steal, or Pick lock, aimed at its cell: the first good of the pile
//!   there, all of it. A case's lock is picked too, by a check of Open lock, quietly and whole:
//!   the case stands, locked again. The keeper's own pack is Steal aimed at them (`steal.rs`).
//! - **A stolen good** is marked with its keeper ([`Stack::stolen`]) for as long as it is itself,
//!   wherever it goes; sold to another, it is theirs. Coins are never marked.
//! - **Every step** in the shop, into it, or out of it with such goods in the pack is one more
//!   check ([`World::carry_past`]), on the way out and whenever the player comes back. A move
//!   that is no step makes none. Offered to their keeper, they are known at once
//!   (`barter.rs`).
//! - **Caught** ([`World::caught_in_shop`]): the keeper is outraged and the town turns
//!   (`town_outrage.rs`); where there is no town, so do those of the keeper's faction who see the
//!   player. Breaking a case comes to the same (`goods.rs`).

use crate::ability::Ability;
use crate::check;
use crate::content::{ActionKind, StatDeed, Theft};
use crate::geom::Pos;
use crate::lang::{MessageId, Msg, Phrase};
use crate::msg;
use crate::object::{Stack, Stolen};
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::combat::notice;
use crate::world::{ActorId, Shop, Spent, World};

impl World {
    /// The open shop of the current level that `keeper` keeps.
    pub(in crate::world) fn shop_of(&self, keeper: ActorId) -> Option<usize> {
        let shops = &self.state.current().shops;
        shops.iter().position(|s| s.is_open() && s.keeper == keeper)
    }

    /// The open shop with a good for sale on `p`.
    pub(in crate::world) fn shop_selling_at(&self, p: Pos) -> Option<usize> {
        let level = self.state.current();
        (level.objects_at(p).iter().any(Stack::is_for_sale)).then(|| {
            level
                .shops
                .iter()
                .position(|s| s.is_open() && s.contains(p))
        })?
    }

    /// Whether `p` is a glass case with something in it.
    pub(in crate::world) fn filled_case(&self, p: Pos) -> bool {
        let level = self.state.current();
        (level.terrain.get(p)).is_some_and(|&t| self.content.terrain(t).case)
            && !level.objects_at(p).is_empty()
    }

    /// Whether the keeper of shop `i` notices the player at `theft` (the module docs).
    pub(in crate::world) fn notices_theft(&mut self, i: usize, theft: Theft) -> bool {
        let Some((modifier, needed)) = self.theft_check(i, theft) else {
            return false;
        };
        let keeper = self.state.actors.key(self.state.current().shops[i].keeper);
        check::check(&mut draw!(self, "shoplift/{}", keeper), modifier, needed)
    }

    /// The modifier of the keeper of shop `i` and what their roll must reach to notice `theft`;
    /// nothing if they do not see the player.
    pub(in crate::world) fn theft_check(&mut self, i: usize, theft: Theft) -> Option<(i32, i32)> {
        let (player, content) = (self.state.player, self.content.clone());
        let keeper = self.state.current().shops[i].keeper;
        if !self.state.actors.contains_key(&keeper) || self.unaware(keeper, player) {
            return None;
        }
        let rules = notice::rules(&content)?;
        let (me, them) = (self.state.player(), &self.state.actors[&keeper]);
        let hand = me.skill_effect(&content, Effect::Steal);
        let modifier = them.effective_stats().modifier(Stat::Willpower) + them.notice(&content);
        let vision = content.creature(them.creature).vision;
        let eye = them.eyes(&content, &content.vision_profiles()[vision]);
        let at = me.pos;
        let watcher = (keeper, &*eye);
        let hidden = rules.base
            + notice::passive(
                &self.state,
                &content,
                &mut self.lights,
                &rules,
                watcher,
                player,
                at,
            );
        Some((modifier, content.steal().shop.needed(theft, hidden, hand)))
    }

    /// The player takes the first good on `p`, a cell of an open shop or a glass case (the
    /// module docs).
    pub(in crate::world) fn steal_good(&mut self, p: Pos) -> Spent {
        let (content, player) = (self.content.clone(), self.state.player);
        let (case, shop) = (self.filled_case(p), self.shop_selling_at(p));
        if case && !Ability::PickLock.had_by(self.state.player(), &content) {
            return self.refuse(msg::skills::PICK_UNTRAINED);
        }
        let (theft, kind) = match case {
            true => (Theft::Case, ActionKind::PickLock),
            false => (Theft::Display, ActionKind::Steal),
        };
        let spent = Spent::Turn(self.price_of(player, kind));
        if shop.is_some() && self.trains(Use::Steal) {
            self.train(Use::Steal);
        }
        if let Some(i) = shop.filter(|&i| self.notices_theft(i, theft)) {
            self.caught_in_shop(i, msg::people::CATCHES_STEALING);
            return spent;
        }
        if case {
            let me = self.state.player();
            let modifier = me.check_modifier(&content, Stat::Dexterity)
                + me.skill_effect(&content, Effect::Pick);
            let lock = content.steal().shop.lock;
            let picked = check::check(&mut draw!(self, "lockpick/player"), modifier, lock);
            if self.trains(Use::Pick) {
                self.train(Use::Pick);
            }
            if !picked {
                self.say(msg::skills::PICK_FAILED);
                return spent;
            }
        }
        let mut pile = self.state.current().objects_at(p).to_vec();
        let first = shop.and_then(|_| pile.iter().position(Stack::is_for_sale));
        let mut good = pile.remove(first.unwrap_or(0));
        self.state.current_mut().set_pile(p, pile);
        good.set_for_sale(false);
        match shop.map(|i| self.state.current().shops[i].keeper) {
            Some(keeper) => {
                self.got_away_with(keeper, &good);
                self.mark_stolen(&mut good, keeper);
            }
            // No one's: its keeper is dead, or trades no more.
            None => {
                let what = self.lore().phrase(&good);
                self.say(Msg::new(msg::items::PICK_UP).role("what", what));
            }
        }
        let place = self.edit_player().inventory.add(good, &content);
        self.quiver_picked_up(&[place]);
        spent
    }

    /// Marks `stack` as stolen from `keeper`.
    pub(in crate::world) fn mark_stolen(&self, stack: &mut Stack, keeper: ActorId) {
        let shops = &self.state.current().shops;
        let shop = shops.iter().find(|s| s.keeper == keeper);
        let key = self.state.actors.get(&keeper).map(|k| k.key);
        stack.set_stolen(shop.zip(key).map(|(s, keeper)| Stolen {
            keeper,
            name: s.name.clone(),
        }));
    }

    /// Whether `stack` was stolen from the keeper of `shop`.
    pub(super) fn stolen_from(&self, stack: &Stack, shop: &Shop) -> bool {
        let keeper = self.state.actors.get(&shop.keeper).map(|k| k.key);
        (stack.stolen()).is_some_and(|s| Some(s.keeper) == keeper)
    }

    /// The player went from `from` to `to`: a step in a shop with its stolen goods may be
    /// noticed (the module docs).
    pub(super) fn carry_past(&mut self, from: Pos, to: Pos) {
        if from.chebyshev(to) != 1 {
            return;
        }
        let pack = &self.state.player().inventory;
        if pack.iter().all(|s| s.stolen().is_none()) {
            return;
        }
        let shop = self.state.current().shops.iter().position(|s| {
            s.is_open()
                && (s.contains(from) || s.contains(to))
                && pack.iter().any(|stack| self.stolen_from(stack, s))
        });
        if let Some(i) = shop.filter(|&i| self.notices_theft(i, Theft::Step)) {
            self.caught_in_shop(i, msg::people::SEES_STOLEN);
        }
    }

    /// The keeper of shop `i` caught the player stealing, and says `line` (`who`) after what the
    /// player did (the module docs).
    pub(in crate::world) fn caught_in_shop(&mut self, i: usize, line: MessageId) {
        self.stat_deed(StatDeed::Caught);
        self.turn_shop(i, line);
    }

    /// Shop `i` turns on the player with all of its side (the module docs), and its keeper says
    /// `line` (`who`) after what the player did.
    pub(super) fn turn_shop(&mut self, i: usize, line: MessageId) {
        let content = self.content.clone();
        let level = self.state.current();
        let shop = &level.shops[i];
        let keeper = shop.keeper;
        let said = Msg::new(line).role("who", Phrase::literal(&shop.name));
        let town = content.town_at(&level.record_at(shop.min).id);
        let side = self
            .state
            .actors
            .get(&keeper)
            .and_then(|k| k.faction(&content));
        self.outrage(i);
        self.action.news.push(said);
        if let Some(town) = town {
            if let Some(said) = self.outrage_town(town) {
                self.action.news.push(said);
            }
            return;
        }
        let (player, near) = (
            self.state.player,
            self.state.in_focus(self.state.current().id()),
        );
        let others: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| side.is_some() && a.faction(&content) == side)
            .map(|a| a.id)
            .collect();
        for id in others {
            if self.unaware(id, player) {
                continue;
            }
            if let Some(theirs) = self.shop_of(id) {
                self.outrage(theirs);
            } else if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.turn_on_player(&content, content.steal().caught.id());
            }
        }
    }
}
