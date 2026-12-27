//! Intimidating (Intimidate): the Intimidate skill's use,
//! [`crate::Action::Intimidate`] (`intimidate:X,Y`), chosen from the abilities menu
//! ([`crate::ability::Ability::Intimidate`]) and aimed at a place the player sees.
//!
//! War cry's check at one foe (`war_cry.rs`, whose [`threat`], [`World::heard_by`], and
//! [`World::cow`] it shares): whoever is trained in a skill with the `intimidate` benefit
//! (`data/skills/`: Intimidate), the player or a creature, threatens a hostile they see on a cell
//! within the `range` of `data/rules/intimidate.toml`. It is spoken aloud ([`Act::Mutter`]'s
//! voice, where they stand), takes the `intimidate` action's time, and marks the player's
//! Intimidate, whatever comes of it.
//!
//! If the foe **hears** the voice (asked before it is made) and **sees** the one who threatens it
//! now ([`World::sees_now`]), it takes the threat by the fear rule ([`World::frighten`]): one
//! fearless by type, talent, or ward pays no heed; else it checks Willpower, two draws, against
//! the file's `difficulty` + the Strength modifier + the Intimidate of who threatens. Failed,
//! it suffers the file's status (Frightened) at the degrees its ladder gives for what the
//! Intimidate of theirs adds ([`crate::content::IntimidateRules::degrees_at`]: a little skill one
//! degree, War cry's three at the top); made, it stands. A foe that does not hear or see
//! them pays no heed: the turn and the noise are spent, and no draw is made.
//!
//! Refused, taking no time and no draw: untrained ("You do not know how to intimidate."), at
//! their own cell, out of range, at no creature they see, at one not hostile to them, or at one
//! without a mind (the trait `mindless`: the mindless undead, constructs, vermin, the animated). Nothing
//! limits trying again.

use crate::ability::Ability;
use crate::action::Event;
use crate::content::{ActionKind, Trait};
use crate::fov::radius2;
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::skills::Effect;
use crate::world::classes::war_cry::threat;
use crate::world::combat::weapon_active::Aimed;
use crate::world::health::fear::Fright;
use crate::world::turn::plan::Plan;
use crate::world::{ActorId, Spent, World};

impl World {
    /// [`crate::Action::Intimidate`]: the player threatens the creature on `at` (see the module
    /// docs).
    pub(in crate::world) fn intimidate(&mut self, at: Pos, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let ability = Ability::Intimidate;
        if !ability.had_by(self.state.player(), &self.content) {
            return self.refuse(msg::skills::INTIMIDATE_UNTRAINED);
        }
        let aim = Aimed::Cell(at);
        if let Err(why) = self.may_aim(player, ability, aim) {
            return self.refuse(why);
        }
        Spent::Turn(self.carry_out(player, Plan::Use { ability, aim }, events))
    }

    /// The one actor `by` may threaten on `at` from where it stands, else why not (the module
    /// docs).
    pub(in crate::world) fn may_threaten(&self, by: ActorId, at: Pos) -> Result<ActorId, Msg> {
        let here = self.state.actors[&by].pos;
        if at == here {
            return Err(msg::skills::INTIMIDATE_YOURSELF.into());
        }
        if at.dist2(here) > radius2(self.content.intimidate().range) {
            return Err(msg::skills::OUT_OF_RANGE.into());
        }
        let Some(foe) = (self.state.actor_at(&self.state.current_level, at))
            .filter(|them| self.makes_out(by, them))
        else {
            return Err(msg::skills::NO_ONE_TO_INTIMIDATE.into());
        };
        let about = |id| Err(Msg::new(id).role("who", self.called_phrase(foe)));
        if !self.may_strike(by, foe.id) {
            return about(msg::skills::NO_FOE);
        }
        if self.has_trait(foe.id, Trait::Mindless) {
            return about(msg::skills::NO_HEART);
        }
        Ok(foe.id)
    }

    /// Actor `by` threatens `foe` ([`World::may_threaten`]; the module docs). Returns the price.
    pub(in crate::world) fn threaten(
        &mut self,
        by: ActorId,
        foe: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let content = self.content.clone();
        let rules = content.intimidate();
        let price = self.price_of(by, ActionKind::Intimidate);
        let who = self.called_phrase(&self.state.actors[&foe]);
        self.say_as(by, Msg::new(msg::skills::THREATEN).role("who", who.clone()));
        let heard = self.heard_by(by, Act::Mutter).binary_search(&foe).is_ok();
        self.make_noise(by, Act::Mutter);
        self.train_threat(by);
        let mut took = Fright::NoHeed;
        if heard && self.sees_now(foe, by) {
            let me = &self.state.actors[&by];
            let degrees = rules.degrees_at(me.skill_effect(&content, Effect::Intimidate));
            let difficulty = threat(me, &content, rules.difficulty);
            took = self.cow(by, foe, difficulty, (rules.status.id(), degrees), events);
        }
        if took == Fright::NoHeed {
            self.say_as(by, Msg::new(msg::skills::NO_HEED).role("who", who));
        }
        price
    }
}
