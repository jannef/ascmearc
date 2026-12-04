//! The feint rider (Bluff; the thief design §4.2, #2648): a free feint with each weapon attack
//! action of anyone trained in Bluff. There is no feint action: the rider is all of it.
//!
//! - **Who**: an actor trained in a skill with the `feint` benefit (`data/skills/`: Bluff).
//!   Untrained, nothing is rolled or said. Creatures have no Bluff today, so it is in practice
//!   the player's.
//! - **When**: once per weapon attack action, at its target, after the action's blows, hit or
//!   miss, at no cost in time ([`World::feint_rider`]): the player's melee attack at any reach,
//!   bare hands included ([`World::player_attacks`]), a kick, a shield bash, and a creature's
//!   melee attack ([`World::attack`]). Two weapons or a flurry feint once. Shots, throws, and
//!   spells never feint, and neither do the free blows outside an attack action (a riposte, an
//!   opportunist's).
//! - **At whom**: a hostile target still standing, with a mind (`Content::has_mind`: the mindless
//!   are immune, no roll and no word).
//! - **The roll**: the attacker's check ([`check::check`], two gameplay draws keyed
//!   `feint/<attacker>/<target>`): 2d12 + Bluff's `feint` points ([`Effect::Feint`]) + its feint
//!   talents (Practised feint, `TalentMods::stealth.feint`) against `data/rules/feint.toml`'s
//!   `difficulty` + the target's Willpower check modifier. A check has no sure ends (#2578).
//! - **Made**: the target suffers the file's status (Staggered: its next action costs half again
//!   as much), and "The kobold falls for it." is said if the player sees it. **Failed**: nothing,
//!   and nothing is said. Staggered gives nothing else: not unaware, not flat-footed.
//! - **Training**: each roll of the player's, made or not, may mark Bluff ([`Use::Feint`]: one in
//!   ten, `skills/bluff.toml`).

use crate::action::Event;
use crate::check;
use crate::content::Stance;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::{ActorId, World};

impl World {
    /// `attacker`'s weapon attack action at `target` is over: its feint, if it feints (the
    /// module docs). Takes no time; draws only when there is a roll to make.
    pub(in crate::world) fn feint_rider(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let Some(rules) = content.feint().copied() else {
            return;
        };
        if self.state.death.is_some() {
            return;
        }
        let (Some(me), Some(them)) = (
            self.state.actors.get(&attacker),
            self.state.actors.get(&target),
        ) else {
            return;
        };
        if !me.skills.trains_effect(&content, Effect::Feint)
            || self.stance(attacker, target) != Stance::Hostile
            || !self.has_mind(target)
        {
            return;
        }
        let bonus =
            me.skill_effect(&content, Effect::Feint) + me.talent_mods(&content).stealth.feint;
        let difficulty = rules.difficulty + them.check_modifier(&content, Stat::Willpower);
        let (mine, theirs) = (me.key.clone(), them.key.clone());
        let made = check::check(
            &mut draw!(self, "feint/{}/{}", mine, theirs),
            bonus,
            difficulty,
        );
        if made {
            let them = &self.state.actors[&target];
            let (pos, called) = (them.pos, self.called_phrase(them));
            self.afflict(target, rules.status, 1, Some(attacker), events);
            let seen = target != self.state.player && self.perception.sees_actors_at(pos);
            if seen {
                self.say(Msg::new(msg::skills::FALLS_FOR_IT).role("who", called));
            }
        }
        if attacker == self.state.player && self.trains(Use::Feint) {
            self.train(Use::Feint);
        }
    }
}
