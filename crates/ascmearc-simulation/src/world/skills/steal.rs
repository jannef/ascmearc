//! Stealing: the Steal skill's use, [`crate::Action::Steal`]
//! (`steal:DIR`), chosen from the abilities menu ([`crate::ability::Ability::Steal`]).
//!
//! The player, trained in a skill with the `steal` benefit (`data/skills/`: Steal), tries to
//! lift something from a creature next to them that they see and that is not hostile to them.
//! It is a **contest** ([`check::contest`]): their Dexterity modifier plus what
//! the Steal skill gives against the victim's Willpower modifier (both of the effective scores),
//! four draws of the gameplay stream. It takes the `steal` action's time whatever comes of it and
//! may earn the skill a training mark ([`Use::Steal`]).
//!
//! - **Unnoticed**: the player takes one stack of what the victim carries and neither wears nor
//!   wields, all of it: its coins when it has any, else one picked
//!   uniformly (one more gameplay draw when there are two or more to pick from;
//!   [`World::pockets`]); with nothing like that on it, they come away empty-handed. The player never
//!   sees a creature's pack ([`crate::perception::PerceptionView::gear`] is what it wears and
//!   wields), so there is nothing to choose from: the rules pick. [`World::got_away_with`] is
//!   the one place a theft that took something has its consequences beyond the goods.
//! - **Caught**: the victim turns on the player: it joins the faction `data/rules/steal.toml`
//!   names (its `faction_override`, as a robbed keeper's), hostile to the player, so the AI and
//!   every stance follow with nothing new.
//! - **In a shop that trades** the keeper's notice stands in place of the contest, for their own
//!   pack and for the goods Steal may be aimed at with no one standing there (`shoplift.rs`).
//!
//! Refused, taking no time: untrained ("You do not know how to steal."), with no one seen there,
//! or at someone hostile. Nothing limits trying again: a victim that caught
//! the player stays angry.

use crate::check;
use crate::content::{ActionKind, Stance, Theft};
use crate::geom::Dir;
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::rng::{Rng, draw};
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::character::alignment::Deed;
use crate::world::{ActorId, Spent, World};

impl World {
    /// [`crate::Action::Steal`]: the player tries to steal from the creature in `dir` (see the
    /// module docs).
    pub(in crate::world) fn steal(&mut self, dir: Dir) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let trained = crate::ability::Ability::Steal.had_by(self.state.player(), &content);
        if !trained {
            return self.refuse(msg::skills::STEAL_UNTRAINED);
        }
        let rules = *content.steal();
        let at = self.player_pos().step(dir);
        let Some(victim) = self.seen_creature_at(at) else {
            if self.shop_selling_at(at).is_some() || self.filled_case(at) {
                return self.steal_good(at);
            }
            return self.refuse(msg::skills::NO_ONE_TO_STEAL_FROM);
        };
        let who = self.called_phrase(&self.state.actors[&victim]);
        // An animated thing: what it carries is what it is.
        if (content
            .creature(self.state.actors[&victim].creature)
            .animated)
            .is_some()
        {
            return self.refuse(msg::skills::ALL_OF_A_PIECE);
        }
        // A mimic: what it carries is inside it.
        if content.is_mimic(self.state.actors[&victim].creature) {
            return self.refuse(msg::skills::NO_POCKETS);
        }
        if self.stance(player, victim) == Stance::Hostile {
            return self.refuse(Msg::new(msg::skills::HOSTILE_TO_THIEF).role("who", who));
        }
        // Priced before anything changes hands.
        let price = self.price_of(player, ActionKind::Steal);
        // A Parley's truce is broken by the try (`parley.rs`).
        self.break_truce(player, victim);
        // A keeper watches for thieves (`shoplift.rs`).
        if let Some(shop) = self.shop_of(victim) {
            match self.notices_theft(shop, Theft::Keeper) {
                true => self.caught_in_shop(shop, msg::people::CATCHES_STEALING),
                false => self.lift(victim),
            }
        } else if self.goes_unnoticed(victim) {
            self.lift(victim);
        } else {
            if let Some(actor) = self.state.actors.get_mut(&victim) {
                actor.turn_on_player(&self.content, rules.caught.id());
            }
            self.say(Msg::new(msg::skills::CAUGHT_STEALING).role("who", who));
            // Caught: it costs Presence marks.
            self.stat_deed(crate::content::StatDeed::Caught);
        }
        if self.trains(Use::Steal) {
            self.train(Use::Steal);
        }
        Spent::Turn(price)
    }

    /// Whether the player's hand wins the contest with `victim`.
    fn goes_unnoticed(&mut self, victim: ActorId) -> bool {
        let mut rng = draw!(self, "steal/{}", self.state.actors.key(victim));
        self.steal_contest(victim, &mut rng)
    }

    /// The player's hand goes unnoticed into `victim`'s pack: one stack of what it neither wears
    /// nor wields comes out ([`World::pockets`]: its coins first, else picked uniformly, a
    /// gameplay draw only with two or more) and goes into the player's.
    fn lift(&mut self, victim: ActorId) {
        let loose = self.pockets(victim);
        let actor = &self.state.actors[&victim];
        let pick = match loose.len() {
            0 => {
                let who = self.called_phrase(actor);
                self.say(Msg::new(msg::skills::NOTHING_TO_TAKE).role("who", who));
                return;
            }
            1 => loose[0],
            n => loose[draw!(self, "steal/lift/{}", actor.key).index(n)],
        };
        if let Some(stack) = self.take_from(victim, pick) {
            self.got_away_with(victim, &stack);
        }
    }

    /// Where in `victim`'s pack what a thief's hand may take lies: its coins (the shops'
    /// currency, [`crate::wealth::currency`]) when it carries any loose;
    /// else every stack it neither wears nor wields. The Steal ability and a unique's Pilfer
    /// power (`world/combat/pilfer.rs`) take one of these, picked uniformly.
    pub(in crate::world) fn pockets(&self, victim: ActorId) -> Vec<usize> {
        let Some(actor) = self.state.actors.get(&victim) else {
            return Vec::new();
        };
        let loose: Vec<usize> = (0..actor.inventory.len())
            .filter(|&i| !actor.equipment().holds(i))
            .collect();
        let coins = crate::wealth::currency(&self.content);
        let purse: Vec<usize> = (loose.iter().copied())
            .filter(|&i| actor.inventory[i].object == coins)
            .take(1)
            .collect();
        if purse.is_empty() { loose } else { purse }
    }

    /// Stack `pick` of `victim`'s pack, all of it, leaves it (its letters follow) for the
    /// player's pack; returns what was taken.
    pub(in crate::world) fn take_from(&mut self, victim: ActorId, pick: usize) -> Option<Stack> {
        let content = self.content.clone();
        let actor = self.state.actors.get_mut(&victim)?;
        if pick >= actor.inventory.len() {
            return None;
        }
        let mut stack = actor.edit(&content).inventory.remove_one(pick, &content);
        if stack.is_for_sale() {
            stack.set_for_sale(false);
            self.mark_stolen(&mut stack, victim);
        }
        self.edit_player().inventory.add(stack.clone(), &content);
        Some(stack)
    }

    /// The Steal skill's contest of the player's hand against `victim`'s notice
    /// ([`World::steal_contest_of`] with the player as the thief).
    pub(in crate::world) fn steal_contest(&self, victim: ActorId, rng: &mut Rng) -> bool {
        self.steal_contest_of(self.state.player, victim, 0, rng)
    }

    /// The one contest of a thief's hand against its victim's notice, the player's Steal and a
    /// creature's snatch alike ([`check::contest`]: `thief`'s Dexterity modifier, the
    /// Steal benefit of its skills, and `hand` (a thief's `steals.hand`, 0 for the player) against
    /// `victim`'s Willpower modifier, both of the effective scores, four draws from `rng`):
    /// whether the hand goes unnoticed.
    pub(in crate::world) fn steal_contest_of(
        &self,
        thief: ActorId,
        victim: ActorId,
        hand: i32,
        rng: &mut Rng,
    ) -> bool {
        let content = &self.content;
        let (Some(thief), Some(them)) = (
            self.state.actors.get(&thief),
            self.state.actors.get(&victim),
        ) else {
            return false;
        };
        let modifier = thief.effective_stats().modifier(Stat::Dexterity)
            + thief.skill_effect(content, Effect::Steal)
            + hand;
        let against = them.effective_stats().modifier(Stat::Willpower);
        check::contest(rng, modifier, against)
    }

    /// The player stole `stack` from `victim` unnoticed: says so, and it is a [`Deed::Theft`]
    /// (alignment: stealing is evil). **The one place a theft that took something has its
    /// consequences beyond the goods**: anything else a successful theft should touch hooks in
    /// beside them.
    pub(in crate::world) fn got_away_with(&mut self, victim: ActorId, stack: &Stack) {
        let what = self.lore().phrase(stack);
        let who = self.called_phrase(&self.state.actors[&victim]);
        self.say(
            Msg::new(msg::skills::STOLE)
                .role("what", what)
                .role("who", who),
        );
        self.player_did(Deed::Theft);
    }
}
