//! Alternative resources in the world: the pools beside hit points
//! and mana that something grants a character (`Actor::resources`; the pure rules are
//! [`crate::resource`], the data `content/resource.rs`). These are the only ways a resource
//! changes:
//!
//! - [`World::grant_resource`]: the actor holds it from now on, at its `start` (an ability, a
//!   song, the pool everyone holds; the dev action `resource:ID`, [`World::grant_resource_dev`]).
//! - [`World::gain_resource`]: an event builds up every resource the actor holds that builds on
//!   it, called where the event happens: a kill in `fight.rs::dies`, a hit, a critical, and being
//!   hit in `resolve`, a sneak attack that hits in `ambush.rs`.
//! - [`World::spend_resource`]: an ability spends it (a class active's `resource` cost,
//!   `world/classes/class_ability.rs`); refused when the actor holds too little.
//! - [`World::end_resource`]: it ends (one that `ends_at_zero`, at 0): the actor loses it, and
//!   its bar with it, until something grants it again.
//! - Time: regeneration and decay are moments of `World::live`'s loop (`world/health/status.rs`, with a
//!   hit point and a point of mana back), at [`World::resource_rate`]'s pace, so it makes no
//!   difference how time is cut up, and an end at zero comes at its exact moment.
//!
//! The maximum ([`Actor::resource_max`]), the start ([`Actor::resource_start`]), and the pace
//! ([`World::resource_rate`]) are the one hooks for the talents and class
//! features that move onto resources (the progression design §4.18), and the maximum and
//! the pace the hooks for the affixes that name a pool (Tireless, of Breath, of Fury; the
//! affixes design): never a grant, so one without the
//! pool gets nothing. Taking off what raised a maximum lowers what is held at once
//! ([`World::keep_resources_within_max`], called in `World::apply`). Mana is separate: nothing
//! converts between them.

use crate::action::Event;
use crate::content::Effect as ItemEffect;
use crate::content::{Build, Content, ResourceId};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::resource::Pace;
use crate::status::Effect;
use crate::world::{Actor, ActorId, Spent, World};

impl Actor {
    /// The most of `resource` it may hold: its maximum by data
    /// ([`Actor::data_resource_max`]), what its talents add (Deep lungs' 4 more stamina), and
    /// what it wears adds for that pool (Tireless's `resource_max`, of Fury's), never below 0. The
    /// one place that decides it; the player is shown it. An affix never grants the pool: one who
    /// does not hold it gets nothing of this.
    pub fn resource_max(&self, content: &Content, resource: ResourceId) -> u16 {
        let mods = self.talent_mods(content);
        let talents: i32 = (mods.resource.resource_max.iter())
            .filter(|(r, _)| *r == resource)
            .map(|(_, more)| i32::from(*more))
            .sum();
        let worn = (self.mods()).resource(ItemEffect::ResourceMax, resource);
        let max = i32::from(self.data_resource_max(content, resource)) + talents + worn;
        u16::try_from(max.max(0)).unwrap_or(u16::MAX)
    }

    /// The most of `resource` it may hold before its talents: the `max` in data, with what
    /// its `max_from` adds at its level (stamina: the Toughness modifier, of the scores as the
    /// rules read them, at least 5).
    fn data_resource_max(&self, content: &Content, resource: ResourceId) -> u16 {
        let def = content.resource(resource);
        def.max_from.map_or(def.max, |from| {
            let modifier = self.effective_stats().modifier(from.stat);
            from.max(def.max, modifier, self.own_level)
        })
    }

    /// How much of `resource` it holds; `None` without the pool. What everyone holds (stamina) is
    /// written down for a creature only while it is not full: without a pool it is.
    pub(crate) fn held(&self, content: &Content, resource: ResourceId) -> Option<u16> {
        let pool = self.rare().resources.get(resource).map(|p| p.value);
        pool.or_else(|| {
            (content.everyone_resource() == Some(resource))
                .then(|| self.resource_max(content, resource))
        })
    }

    /// What `resource` holds when it is granted: its `start` in data (one
    /// without starts full: at its maximum by data, [`Actor::data_resource_max`], so stamina
    /// starts at what Toughness and the level give) and what its talents add (Battle trance's 6
    /// more rage), at most its maximum. The one place that decides it.
    pub fn resource_start(&self, content: &Content, resource: ResourceId) -> u16 {
        let def = content.resource(resource);
        let start = if def.starts_full {
            self.data_resource_max(content, resource)
        } else {
            def.start
        };
        let more: u16 = (self.talent_mods(content).resource.resource_start.iter())
            .filter(|(r, _)| *r == resource)
            .map(|(_, more)| *more)
            .sum();
        start
            .saturating_add(more)
            .min(self.resource_max(content, resource))
    }
}

impl World {
    /// The most of `resource` actor `id` may hold ([`Actor::resource_max`]).
    pub(in crate::world) fn resource_max(&self, id: ActorId, resource: ResourceId) -> u16 {
        (self.state.actors.get(&id)).map_or(0, |a| a.resource_max(&self.content, resource))
    }

    /// How fast `resource` changes over time for actor `id` now, in percent of its normal pace:
    /// 100, what its talents add (Inner calm's stamina), and
    /// what it wears adds for that pool (of Breath's `resource_rate`), never below 0; but none
    /// while the player rests for one that does not change while resting (`resting = false`).
    /// The one place that decides it.
    pub(crate) fn resource_rate(&self, id: ActorId, resource: ResourceId) -> u32 {
        let def = self.content.resource(resource);
        if self.resting() && id == self.state.player && !def.resting {
            return 0;
        }
        let Some(actor) = self.state.actors.get(&id) else {
            return 100;
        };
        let worn = (actor.mods()).resource(ItemEffect::ResourceRate, resource);
        if actor.rare().talents.is_empty() && worn == 0 {
            return 100;
        }
        let talents: i32 = (actor
            .talent_mods(&self.content)
            .resource
            .resource_rate
            .iter())
        .filter(|(r, _)| *r == resource)
        .map(|(_, more)| *more)
        .sum();
        u32::try_from(100 + talents + worn).unwrap_or(0)
    }

    /// Keeps each resource actor `id` holds within its maximum ([`Actor::resource_max`]), which
    /// falls when it takes off what raised it (a Tireless ring): at once, as
    /// `World::keep_mana_within_max` does mana, rather than only when time next passes
    /// (`resource::pass` clamps too).
    pub(in crate::world) fn keep_resources_within_max(&mut self, id: ActorId) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let maxes: Vec<(ResourceId, u16)> = (actor.rare().resources.iter())
            .map(|pool| {
                let max = actor.resource_max(&self.content, pool.resource);
                (pool.resource, max)
            })
            .collect();
        for (resource, max) in maxes {
            if let Some(pool) = actor
                .rare_held_mut()
                .and_then(|r| r.resources.get_mut(resource))
            {
                pool.value = pool.value.min(max);
            }
        }
    }

    /// The pace of each resource actor `id` holds, in order: what `World::live` passes time at.
    pub(in crate::world) fn resource_paces(&self, id: ActorId) -> Vec<Pace> {
        let Some(actor) = self.state.actors.get(&id) else {
            return Vec::new();
        };
        (actor.rare().resources.iter())
            .map(|pool| Pace {
                resource: pool.resource,
                max: self.resource_max(id, pool.resource),
                rate: self.resource_rate(id, pool.resource),
            })
            .collect()
    }

    /// Actor `id` is granted `resource` ([`World::grant_resource`]), and the status it brings
    /// (its `status`: Raging) begins at as many degrees as it has stages of that rage (at least
    /// 1: [`Actor::rage_stages`]), said as it begins. What grants a resource with a status calls
    /// this.
    pub(crate) fn grant_resource_with_status(
        &mut self,
        id: ActorId,
        resource: ResourceId,
        by: Option<ActorId>,
        events: &mut Vec<Event>,
    ) {
        self.grant_resource(id, resource);
        let Some(status) = self.content.resource(resource).status else {
            return;
        };
        let stages =
            (self.state.actors.get(&id)).map_or(0, |a| a.rage_stages(&self.content, resource));
        self.afflict(id, status, stages.max(1), by, events);
    }

    /// Actor `id` is granted `resource`: it holds it from now on, at its start
    /// ([`Actor::resource_start`]; or what it already holds, if that is more). Says nothing: what grants it does.
    pub(crate) fn grant_resource(&mut self, id: ActorId, resource: ResourceId) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let start = actor.resource_start(&self.content, resource);
        let value = actor.rare().resources.get(resource).map_or(0, |p| p.value);
        actor.rare_mut().resources.set(resource, value.max(start));
    }

    /// A creature's pool of what everyone holds is written down no more once it is full
    /// ([`Actor::held`]).
    pub(in crate::world) fn forget_full_pool(&mut self, id: ActorId) {
        let Some(pool) = self.content.everyone_resource() else {
            return;
        };
        let written = (self.state.actors.get(&id))
            .and_then(|a| a.rare().resources.get(pool))
            .map(|p| p.value);
        if id != self.state.player
            && written.is_some_and(|value| value >= self.resource_max(id, pool))
            && let Some(actor) = self.state.actors.get_mut(&id)
        {
            actor.rare_mut().resources.remove(pool);
        }
    }

    /// The player holds the resource every character holds (`everyone`: stamina), if content
    /// has one, at least at its start ([`World::grant_resource`]): at creation, and again once
    /// the creation picks are taken (`World::start_run`).
    pub(in crate::world) fn hold_everyones_pool(&mut self) {
        if let Some(pool) = self.content.everyone_resource() {
            self.grant_resource(self.state.player, pool);
        }
    }

    /// Event `on` builds up every resource actor `id` holds that builds on it (`builds` in data,
    /// and its talents' builds: Blood frenzy's rage a kill), each by its amount, up to its
    /// maximum. Resources it does not hold are not built.
    pub(crate) fn gain_resource(&mut self, id: ActorId, on: Build) {
        let Some(actor) = self.state.actors.get(&id) else {
            return;
        };
        let talents = &actor.talent_mods(&self.content).resource.resource_builds;
        let gains: Vec<(ResourceId, u16)> = (actor.rare().resources.iter())
            .map(|pool| {
                let more = (talents.iter())
                    .filter(|(r, b, _)| *r == pool.resource && *b == on)
                    .fold(0u16, |sum, (_, _, n)| sum.saturating_add(*n));
                let amount = self.content.resource(pool.resource).built_by(on);
                (pool.resource, amount.saturating_add(more))
            })
            .filter(|&(_, amount)| amount > 0)
            .collect();
        for (resource, amount) in gains {
            self.build_resource(id, resource, amount);
        }
    }

    /// Builds `amount` of `resource` for actor `id`, if it holds it, up to its maximum. A rage a
    /// unique lent only decays (`wakes.rs`).
    pub(crate) fn build_resource(&mut self, id: ActorId, resource: ResourceId, amount: u16) {
        let max = self.resource_max(id, resource);
        if let Some(actor) = self.state.actors.get_mut(&id)
            && !actor.lent_pool(&self.content, resource)
            && let Some(pool) = (actor.rare_held_mut()).and_then(|r| r.resources.get_mut(resource))
        {
            pool.value = pool.value.saturating_add(amount).min(max);
        }
    }

    /// Actor `id` spends `amount` of `resource` (an ability's cost; 0 asks only that it is
    /// held): the one way a resource is spent. Refused, spending nothing, when the actor does
    /// not hold it or holds less; returns whether it was spent. One that ends at zero and is
    /// spent to 0 ends ([`World::end_resource`]). Says nothing: the ability does.
    pub(crate) fn spend_resource(
        &mut self,
        id: ActorId,
        resource: ResourceId,
        amount: u16,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return false;
        };
        let held = actor.held(&self.content, resource);
        let Some(left) = held.and_then(|held| held.checked_sub(amount)) else {
            return false;
        };
        actor.rare_mut().resources.set(resource, left);
        if left == 0 && self.content.resource(resource).ends_at_zero {
            self.end_resource(id, resource, events);
        }
        true
    }

    /// `resource` ends for actor `id`: it holds it no more, and its bar goes
    /// ([`Event::ResourceEnded`], said in its `ended` words), and the status it brings ends
    /// with it (Raging, "Your rage subsides.", and what that `follows` into begins). Nothing
    /// when it does not hold it.
    pub(crate) fn end_resource(
        &mut self,
        id: ActorId,
        resource: ResourceId,
        events: &mut Vec<Event>,
    ) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let spent = ended(actor, &self.content, resource, events);
        self.ended(id, &spent, events);
    }

    /// Statuses ended on actor `id` (`World::ended`): a resource whose status that was ends with
    /// it (something cured the Raging: the rage goes too).
    pub(in crate::world) fn end_resources_of(
        &mut self,
        id: ActorId,
        statuses: &[Effect],
        events: &mut Vec<Event>,
    ) {
        let Some(actor) = self.state.actors.get_mut(&id) else {
            return;
        };
        let tied: Vec<ResourceId> = (actor.rare().resources.iter())
            .map(|pool| pool.resource)
            .filter(|&r| {
                let status = self.content.resource(r).status;
                statuses.iter().any(|e| Some(e.status) == status)
            })
            .collect();
        for resource in tied {
            if actor.rare_mut().resources.remove(resource) {
                events.push(Event::ResourceEnded {
                    actor: id,
                    resource,
                });
            }
        }
    }

    /// The dev action `resource:ID` ([`crate::action::Action::Resource`]): the player is granted
    /// resource `id` ([`World::grant_resource`]), for trying resources out and for captures.
    /// Refused for an unknown resource. Takes no time.
    pub(in crate::world) fn grant_resource_dev(
        &mut self,
        id: &str,
        events: &mut Vec<Event>,
    ) -> Spent {
        let Some(resource) = self.content.resource_id(id) else {
            return self.refuse(Msg::new(msg::character::NO_RESOURCE).role("id", Arg::id(id)));
        };
        let player = self.state.player;
        self.grant_resource_with_status(player, resource, None, events);
        let name = self.content.resource_phrase(resource);
        let value = (self.state.player().rare().resources.get(resource)).map_or(0, |p| p.value);
        self.say(
            Msg::new(msg::character::GAIN_RESOURCE_DEV)
                .role("name", name)
                .role("value", i64::from(value)),
        );
        Spent::NoTime
    }
}

/// `resource` ends for `actor` (see [`World::end_resource`]): also how `World::live` ends one
/// that decays to 0, at its moment. Returns the status it brought, taken off the actor, for the
/// caller to end as statuses end (`World::ended`).
pub(in crate::world) fn ended(
    actor: &mut Actor,
    content: &Content,
    resource: ResourceId,
    events: &mut Vec<Event>,
) -> Vec<Effect> {
    if !actor.rare_mut().resources.remove(resource) {
        return Vec::new();
    }
    events.push(Event::ResourceEnded {
        actor: actor.id,
        resource,
    });
    let Some(status) = content.resource(resource).status else {
        return Vec::new();
    };
    let effect = actor.effects.get(status).copied();
    actor.edit(content).effects.remove(status);
    effect.into_iter().collect()
}
