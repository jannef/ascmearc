//! Sic 'em, a Wayfarer pick for anyone with a companion and the Handle animal (the ranger's,
//! given, at level 40; `docs/dev/creatures.md`): an active
//! aimed at a creature the player sees ([`crate::action::Action::UseAt`], `use:sic:12,5`), listed
//! with the allies' orders, for stamina (the talent's `resource`) and the time of a wait.
//!
//! - **The hunt**: the companion takes `Hunt` at the creature's cell, with the creature as its
//!   [`CompanionData::quarry`](super::companion::CompanionData). While the beast senses it
//!   (sight, then the nose), it goes for that creature before any other, and the hunt's cell
//!   follows it where the player sees that cell (the cell shows in the dumps, so it never tells
//!   of what the player cannot see; Hunter's bond shows them what the beast senses). Lost, it is the ordinary hunt to the last cell. Any new order
//!   ends it (`World::set_order`).
//! - **Savage** (`data/status/`): the talent's `blows` degrees of a status with
//!   `auto_critical`. While the attacker suffers one, its blows are
//!   [`Profile::sure_critical`](crate::combat::Profile), the read `combat::strike_with` already
//!   has for Vital strike's sure critical, so a critical comes with no confirmation roll; a target with no
//!   vitals still takes a plain hit. Each blow that hits spends a degree. The status's `cost`
//!   makes the beast half again as fast. It is no buff spell's and no potion's status, so
//!   Hunter's bond never carries it to the master.
//!
//! Refused, taking no time and spending nothing, with no companion on the level, or at a cell
//! with no creature the player sees, out of reach, or not hostile to them. Nothing is drawn.

use crate::action::Event;
use crate::combat::Profile;
use crate::content::{ActionKind, ClassActive, Content, Stance};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::noise::Act;
use crate::skills::Use;
use crate::world::combat::fight;
use crate::world::{Actor, Order, WorldState, stance_between};
use crate::world::{ActorId, Spent, World};

impl World {
    /// Sic 'em at `at` (the module docs); `use_class_at` has checked the ability and its stamina.
    pub(in crate::world) fn sic(&mut self, at: Pos, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let Some(sic) = self.state.player().talent_mods(&content).ally.sic else {
            return Spent::Nothing;
        };
        let companion = self.companion().filter(|id| {
            let pet = &self.state.actors[id];
            pet.level == self.state.current_level && !pet.in_retinue()
        });
        let Some(companion) = companion else {
            self.say(msg::allies::NO_COMPANION_HERE);
            return Spent::Nothing;
        };
        if !self.within_reach(at, sic.range, crate::msg::combat::AIM_SET_COMPANION) {
            return Spent::Nothing;
        }
        let quarry = (self.state.actor_at(&self.state.current_level, at))
            .filter(|a| a.id != player && a.id != companion)
            // A disguised mimic is a chest to every eye (`mimic.rs`).
            .filter(|a| self.perception.sees_actors_at(at) && !a.effects.hides(&content))
            .map(|a| (a.id, a.creature));
        let who = self.ally_phrase(companion);
        let Some((quarry, creature)) = quarry else {
            self.say(Msg::new(msg::allies::NOTHING_TO_SET_ON).role("who", who));
            return Spent::Nothing;
        };
        let state = &self.state;
        if stance_between(state, &content, state.player(), &state.actors[&quarry])
            != Stance::Hostile
        {
            self.say(Msg::new(msg::allies::NO_QUARREL_TO_SET_ON).role("who", who));
            return Spent::Nothing;
        }
        let cost = (content.class_active(ClassActive::Sic)).and_then(|a| a.resource);
        let blood = cost.map_or(0, |cost| self.pay_class_cost(cost, events));
        self.set_order(companion, Order::Hunt { at });
        if let Some(a) = self.state.actors.get_mut(&companion)
            && let Some(data) = a.edit(&self.content).companion()
        {
            data.quarry = Some(quarry);
        }
        self.afflict(companion, sic.status, sic.blows, None, events);
        let target = fight::creature(content.creature(creature));
        self.say(
            Msg::new(msg::allies::GOES_FOR_THROAT)
                .role("who", who)
                .role("target", target),
        );
        self.make_noise(player, Act::Order);
        events.push(Event::Ordered {
            at: self.player_pos(),
        });
        if self.trains(Use::Handle) {
            self.train(Use::Handle);
        }
        self.pay_in_blood(blood, events);
        Spent::Turn(self.price_of(player, ActionKind::Wait))
    }

    /// Companion `id` looks for what it hunts for Sic 'em, `ally_decides`'s target if it senses it
    /// now: the hunt's cell moves with it where the player sees that (the module docs).
    pub(super) fn look_for_quarry(
        &mut self,
        id: ActorId,
        hostile: &dyn Fn(&WorldState, &Content, &Actor, &Actor) -> bool,
    ) -> Option<(ActorId, Pos, bool)> {
        let quarry = self.state.actors.get(&id)?.companion()?.quarry?;
        let found =
            self.look_or_smell(id, &|s, c, me, a| a.id == quarry && hostile(s, c, me, a))?;
        if self.perception.is_visible(found.1)
            && let Some(a) = self.state.actors.get_mut(&id)
            && let Some(ally) = a.edit(&self.content).ally()
        {
            ally.order = Order::Hunt { at: found.1 };
        }
        Some(found)
    }

    /// `profile` of a blow by `attacker`, a sure critical while it suffers a status with
    /// `auto_critical` (Savage). One of `blow.rs::resolve`'s hooks.
    pub(in crate::world) fn savage_blow(&self, attacker: ActorId, mut profile: Profile) -> Profile {
        if self.savage_status(attacker).is_some() {
            profile.sure_critical = true;
        }
        profile
    }

    /// `attacker`'s blow hit: its Savage eases a degree, gone at none.
    pub(in crate::world) fn savage_spent(&mut self, attacker: ActorId, events: &mut Vec<Event>) {
        let Some(status) = self.savage_status(attacker) else {
            return;
        };
        let Some(actor) = self.state.actors.get_mut(&attacker) else {
            return;
        };
        let left = (actor.edit(&self.content).effects.get_mut(status)).map_or(0, |e| {
            e.severity = e.severity.saturating_sub(1);
            e.severity
        });
        if left == 0 {
            // Not `ended`: Savage has no form and nothing follows it.
            actor.edit(&self.content).effects.remove(status);
            events.push(Event::Status {
                actor: attacker,
                status,
                began: false,
            });
        }
    }

    /// The status with `auto_critical` that `id` suffers, if any.
    fn savage_status(&self, id: ActorId) -> Option<crate::content::StatusId> {
        let actor = self.state.actors.get(&id)?;
        (actor.effects.iter())
            .map(|e| e.status)
            .find(|&s| self.content.status(s).auto_critical)
    }
}
