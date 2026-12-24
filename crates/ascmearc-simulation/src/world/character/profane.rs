//! The profane gifts in the world (`docs/dev/character.md`): giving one
//! ([`World::bestow_gift`], its relations applied) and
//! taking one away ([`World::rescind`]), with the dev actions `gift:ID` and `rescind:ID`; and
//! the meal that gives them ([`World::profane_meal`], §4): a profane corpse's signature, its
//! draws on the table (§7.2, [`World::draw_gift`]), and the pull toward evil.
//!
//! A gift held is a talent in [`Actor::talents`](crate::world::Actor) and [`Actor::boons`](crate::world::Actor),
//! so a save holds it and the state hash covers it. Its `stat`
//! effects are handed out as it takes and taken back as it goes; every other effect is read at its
//! hook and is simply there or not, but for what is worn in a slot it bars or opened, which falls
//! as it takes or goes (`body_slots.rs`).

use super::alignment::Deed;
use crate::content::{GiftDef, GiftTier, OnEat, TalentEffect, TalentId, data_line};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::rng::draw;
use crate::stats::DRAIN_FLOOR;
use crate::talent::{Taken, VigourEffect};
use crate::world::{ActorId, Spent, World};

impl World {
    /// Whether the player has ever taken gift `gift`, held now or lost since: such a gift
    /// is never given again, whatever gives it.
    pub(crate) fn had_gift(&self, gift: TalentId) -> bool {
        let id = &self.content.talents().get(gift).id;
        self.state.gifts_received.contains(id) || self.state.player().rare().talents.has(id)
    }

    /// Whether a draw may give the player `gift` (§7.2's pool): never had ([`World::had_gift`]),
    /// not excluded by a gift held, not barred to their race.
    pub(crate) fn may_take_gift(&self, gift: &GiftDef) -> bool {
        let me = self.state.player();
        let book = self.content.talents();
        let holds = |t: TalentId| me.rare().talents.has(&book.get(t).id);
        let race = self.player_race().map(|r| r.id.as_str());
        !self.had_gift(gift.talent)
            && !gift.excludes.iter().any(|&t| holds(t))
            && !race.is_some_and(|r| gift.not_for.iter().any(|n| n == r))
    }

    /// The gifts of `tier` a draw may give the player now, and how many the tier holds (its
    /// drawn gifts: a signature is never drawn).
    pub(crate) fn gift_pool(&self, tier: GiftTier) -> (usize, usize) {
        let gifts = (self.content.profane().iter()).filter(|g| g.tier == tier && g.drawn());
        let (all, open) = gifts.fold((0, 0), |(all, open), g| {
            (all + 1, open + usize::from(self.may_take_gift(g)))
        });
        (open, all)
    }

    /// A profane corpse's own steps (§4, after its message and the gifts every corpse gives,
    /// before it feeds): its signature (`gives`), sure; then each of its `profane` rolls, a gift
    /// drawn ([`World::draw_gift`]) and given, each complete before the next draw; then the
    /// deed, [`Deed::EatProfane`], its notes said. Nothing for a corpse that is not profane.
    pub(in crate::world) fn profane_meal(&mut self, on_eat: &OnEat) {
        let (Some(gives), Some(rolls)) = (&on_eat.gives, &on_eat.profane) else {
            return;
        };
        let content = self.content.clone();
        if let Some(signature) = content.talents().id(gives) {
            self.bestow_gift(signature);
        }
        for _ in 0..rolls.rolls {
            match self.draw_gift(rolls) {
                Some(gift) => {
                    self.bestow_gift(gift);
                }
                None => self.say(msg::character::NOTHING_MORE_TAKES),
            }
        }
        self.player_did(Deed::EatProfane);
        // The band crossed, said now, before the hunger news: the meal
        // ends after the last turn's perception.
        self.say_news();
    }

    /// One roll (§7.2): a tier by `rolls`' odds (one gameplay draw), then one of that tier's
    /// gifts the player may take by weight (another); an empty tier gives way to the next up,
    /// then down (lesser → greater → dire; dire → greater → lesser). `None` when all three are
    /// empty.
    pub(in crate::world) fn draw_gift(
        &mut self,
        rolls: &crate::content::ProfaneRolls,
    ) -> Option<TalentId> {
        let mut rng = draw!(self, "profane/gift/player");
        let tier = *rng.weighted(&GiftTier::ALL, |&t| u32::from(rolls.weight(t)))?;
        let order = match tier {
            GiftTier::Lesser => [GiftTier::Lesser, GiftTier::Greater, GiftTier::Dire],
            GiftTier::Greater => [GiftTier::Greater, GiftTier::Dire, GiftTier::Lesser],
            GiftTier::Dire => [GiftTier::Dire, GiftTier::Greater, GiftTier::Lesser],
        };
        let content = self.content.clone();
        for tier in order {
            let pool: Vec<&GiftDef> = (content.profane().iter())
                .filter(|g| g.tier == tier && g.drawn() && self.may_take_gift(g))
                .collect();
            if let Some(gift) = rng.weighted(&pool, |g| u32::from(g.weight)) {
                return Some(gift.talent);
            }
        }
        None
    }

    /// Gives the player `gift` (§7.3): an `undoes` with a gift it names held takes that away and
    /// is not taken (that gift's `undone` line, then this one's `instead`); else every gift its
    /// `replaces` names is taken away (each one's `undone` line), and it is taken with its `stat`
    /// handed out (its `line`, then "You are `<name>`."), and recorded for good. Whether it was
    /// taken. A gift ever had ([`World::had_gift`]) is refused, silently; excludes and races are
    /// the pool's business ([`World::may_take_gift`]), not this. The thirteenth ever had
    /// dooms (`profane_taken.rs`).
    pub(in crate::world) fn bestow_gift(&mut self, gift: TalentId) -> bool {
        let content = self.content.clone();
        let Some(def) = content.profane().gift(gift) else {
            return false;
        };
        let book = content.talents();
        let holds = |w: &Self, t: TalentId| w.state.player().rare().talents.has(&book.get(t).id);
        // Ever had, or taken for good by the ratfolk craving (`craving.rs`).
        if self.had_gift(gift) || self.state.progress.stripped.contains(&book.get(gift).id) {
            return false;
        }
        let undone: Vec<TalentId> = (def.undoes.iter().copied())
            .filter(|&t| holds(self, t))
            .collect();
        if !undone.is_empty() {
            for t in undone {
                self.rescind(self.state.player, t);
            }
            if def.instead.is_some() {
                self.say(data_line::said(data_line::profane(&def.id, "instead")));
            }
            return false;
        }
        let replaced: Vec<TalentId> = (def.replaces.iter().copied())
            .filter(|&t| holds(self, t))
            .collect();
        for t in replaced {
            self.rescind(self.state.player, t);
        }
        let id = book.get(gift).id.clone();
        self.state.gifts_received.insert(id.clone());
        self.player_mut().rare_mut().boons.push(Taken {
            id: id.clone(),
            choice: None,
        });
        self.regrant();
        self.shift_stats(self.state.player, &book.get(gift).effects, 1);
        self.say(data_line::said(data_line::profane(&def.id, "line")));
        let name = content.talent_phrase(gift);
        self.say(Msg::new(msg::character::YOU_ARE).role("gift", name));
        // What it bars falls (Horned's helm, `body_slots.rs`).
        self.shed_unworn();
        // The thirteenth ever received dooms them (`profane_taken.rs`).
        self.call_back_flesh();
        true
    }

    /// Takes layer `layer` (a profane gift or a template) away from
    /// `actor` (§7.4), saying its `undone` line to the player: out of its talents and boons, its
    /// `stat` effects given back in the negative (never below [`DRAIN_FLOOR`]), hit points and
    /// mana kept within their maxima; what the player wore in a slot no longer theirs falls.
    /// Whether it was held.
    pub(in crate::world) fn rescind(&mut self, actor: ActorId, layer: TalentId) -> bool {
        let content = self.content.clone();
        let undone = match (
            content.profane().gift(layer),
            content.templates().template(layer),
        ) {
            (Some(gift), _) => {
                (gift.undone.is_some()).then(|| data_line::profane(&gift.id, "undone"))
            }
            (None, Some(template)) => {
                (template.undone.is_some()).then(|| data_line::template(&template.id, "undone"))
            }
            (None, None) => return false,
        };
        let talent = content.talents().get(layer);
        let player = actor == self.state.player;
        let Some(me) = self.state.actors.get_mut(&actor) else {
            return false;
        };
        let before = me.rare().boons.len();
        me.rare_mut().boons.retain(|b| b.id != talent.id);
        if me.rare().boons.len() == before {
            return false;
        }
        if player {
            self.regrant();
        } else {
            me.forget_talent(&content, &talent.id);
        }
        self.shift_stats(actor, &talent.effects, -1);
        if !player {
            return true;
        }
        if let Some(line) = undone {
            self.say(data_line::said(line));
        }
        // A slot it opened is gone, and what was worn there falls (`body_slots.rs`).
        self.shed_unworn();
        true
    }

    /// The player's granted talents put back from their character and boons, in grant order
    /// (`stars::grant`), as a gift, a boon, or a race comes or goes.
    pub(in crate::world) fn regrant(&mut self) {
        let content = self.content.clone();
        let character = self.state.character.clone();
        let stripped = std::mem::take(&mut self.state.progress.stripped);
        let me = self.player_mut();
        let boons = std::mem::take(&mut me.rare_mut().boons);
        let slotted = me.slotted(&content);
        super::stars::grant(
            &content,
            character.as_ref(),
            &boons,
            &stripped,
            (slotted, &mut me.edit(&content).rare().talents),
        );
        me.rare_mut().boons = boons;
        self.state.progress.stripped = stripped;
    }

    /// Hands out `effects`' `stat` effects to `actor` times `sign`: a rise raises score and
    /// potential (a Toughness rise brings its hit points), a fall lowers both, never below
    /// [`DRAIN_FLOOR`], with stat damage, hit points, and mana kept within what is left.
    fn shift_stats(&mut self, actor: ActorId, effects: &[TalentEffect], sign: i32) {
        let content = self.content.clone();
        for effect in effects {
            let &TalentEffect::Vigour(VigourEffect::Stat { stat, value }) = effect else {
                continue;
            };
            let by = value * sign;
            let Some(me) = self.state.actors.get_mut(&actor) else {
                return;
            };
            if by > 0 {
                let before = me.max_hp();
                me.edit(&content).stats.gift(stat, by);
                me.hp += (me.max_hp() - before).max(0);
            } else if by < 0 {
                let points = u8::try_from(-by).unwrap_or(u8::MAX);
                me.edit(&content).stats.lessen(stat, points, DRAIN_FLOOR);
                let score = me.stats.score(stat);
                me.edit(&content).rare().damage.take(stat, 0, score);
            }
        }
        self.keep_hp_within_max(actor);
        let Some(me) = self.state.actors.get_mut(&actor) else {
            return;
        };
        let max_mana = me.max_mana();
        me.hp = me.hp.max(1);
        me.mana = me.mana.min(max_mana).max(0);
    }

    /// The dev action `gift:ID`: the player is given gift `id` as a draw would give it, or strikes
    /// the old altars' bargain `id`; refused (no time) for neither, one ever had, or one a
    /// draw would not offer them. Takes no time.
    pub(in crate::world) fn gift_dev(&mut self, id: &str) -> Spent {
        let content = self.content.clone();
        let book = content.talents();
        let bargain = (book.id(id)).filter(|&t| book.tree(book.get(t).tree).id == "bargain");
        if let Some(bargain) = bargain.filter(|_| !self.state.player().rare().talents.has(id)) {
            self.strike_bargain(bargain, &mut Vec::new());
            return Spent::NoTime;
        }
        let gift = (content.talents().id(id)).and_then(|t| content.profane().gift(t));
        let Some(gift) = gift else {
            return self.refuse(Msg::new(msg::character::NO_PROFANE_GIFT).role("id", Arg::id(id)));
        };
        if !self.may_take_gift(gift) {
            return self.refuse(Msg::new(msg::character::WOULD_NOT_TAKE).role("id", Arg::id(id)));
        }
        self.bestow_gift(gift.talent);
        Spent::NoTime
    }

    /// The dev action `rescind:ID`: gift `id` is taken from the player, refused (no time) for one
    /// not held. Takes no time.
    pub(in crate::world) fn rescind_dev(&mut self, id: &str) -> Spent {
        let content = self.content.clone();
        let gift = (content.talents().id(id)).filter(|&t| content.profane().gift(t).is_some());
        match gift {
            Some(t) if self.rescind(self.state.player, t) => Spent::NoTime,
            _ => {
                self.refuse(Msg::new(msg::character::HOLD_NO_PROFANE_GIFT).role("id", Arg::id(id)))
            }
        }
    }
}

#[cfg(test)]
#[path = "profane_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "signature_tests.rs"]
mod signature_tests;

#[cfg(test)]
#[path = "gift_table_tests.rs"]
mod gift_table_tests;

#[cfg(test)]
#[path = "profane_breath_tests.rs"]
mod profane_breath_tests;
