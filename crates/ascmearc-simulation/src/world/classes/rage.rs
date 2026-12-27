//! Rage in the world (the
//! progression design §4.18): the Rage ability grants the Rage resource, which brings the
//! Raging status (its benefits and what it blocks) for as long as it lasts. Rage decays a point a
//! base turn and ends at zero, taking Raging with it, and Exhausted follows (`World::live`,
//! `World::end_resource`). The talents on it read their one place each: Blood frenzy's rage a
//! kill is a resource build (`World::gain_resource`), and Unstoppable is here and in
//! `World::live`'s numb statuses.
//!
//! **Stages** (the stages design §2; [`Actor::rage_stages`]): each `rage` talent effect
//! held gives its `stages`, and each worn Wakes power of the same pool its own; Raging begins at
//! that many degrees (at least 1, at most its `max`) and its penalty counts once a degree. A
//! stage gained mid-rage counts from the next.
//!
//! **Involuntary rage** (the rage design §4; [`World::rage_provoked`]): whoever can rage
//! and loses at least 1/`big_share` of their maximum hit points to one harm by another makes a
//! Willpower check against `difficulty` (`data/rules/rage.toml`), on one keyed draw. Failed, the
//! rage begins as the ability begins it, free; made, "Your blood rises, but you master it." No
//! check while the Rage ability is unavailable (raging, or Exhausted: `class_cooldown`). The
//! fury unbidden (Kinbane's `rage_unbidden`, the stages design §4.2) makes a
//! 1/`big_share` of its own a big hit when that share is smaller, and adds its `difficulty`.

use crate::ability::{Ability, class_cooldown};
use crate::action::Event;
use crate::check;
use crate::content::{ActionKind, ClassActive, Content, RageRules, ResourceId};
use crate::msg;
use crate::rng::draw;
use crate::stats::Stat;
use crate::world::{Actor, ActorId, World};

impl Actor {
    /// Its stages of the rage of pool `resource` (module docs): what its talents give when that
    /// is their Rage's pool, and what the Wakes powers it wears add. 0 for any other pool.
    pub fn rage_stages(&self, content: &Content, resource: ResourceId) -> u16 {
        let mods = self.talent_mods(content);
        let talents = if mods.martial.rage == Some(resource) {
            mods.martial.rage_stages
        } else {
            0
        };
        talents + self.wakes_stages(content, resource)
    }

    /// The degree of the rage it suffers: the most severe status a resource brings (Raging),
    /// 0 when calm.
    pub(in crate::world) fn rage_degree(&self, content: &Content) -> u16 {
        (content.resources().iter())
            .filter_map(|r| self.effects.get(r.status?))
            .map(|e| e.severity)
            .max()
            .unwrap_or(0)
    }
}

impl World {
    /// Rage: actor `by` is granted the rage's resource (Rage) and suffers its status (Raging).
    /// Returns the price, a wait's.
    pub(super) fn rage(&mut self, by: ActorId, events: &mut Vec<Event>) -> i64 {
        let price = self.price_of(by, ActionKind::Wait);
        let rage = self.state.actors[&by]
            .talent_mods(&self.content)
            .martial
            .rage;
        if let Some(resource) = rage {
            self.grant_resource_with_status(by, resource, Some(by), events);
        }
        price
    }

    /// Actor `id`, alive after losing `damage` hit points to a harm by `by`, may fly into a rage
    /// against its will (the module docs).
    pub(in crate::world) fn rage_provoked(
        &mut self,
        id: ActorId,
        damage: i32,
        by: ActorId,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let rules = content.rage_rules();
        let Some(actor) = self.state.actors.get(&id) else {
            return;
        };
        let martial = &actor.talent_mods(&content).martial;
        let Some(resource) = martial.rage else {
            return;
        };
        // The fury unbidden: a smaller share is a big hit, and the check is harder.
        let unbidden = martial.rage_unbidden.unwrap_or_default();
        let rules = RageRules {
            big_share: rules.big_share.max(unbidden.big_share),
            difficulty: rules.difficulty + unbidden.difficulty,
        };
        if by == id
            || !rules.big(damage, actor.max_hp())
            || class_cooldown(actor, &content, ClassActive::Rage).is_some()
        {
            return;
        }
        let will = actor.check_modifier(&content, Stat::Willpower);
        let draw = &mut draw!(self, "rage/provoked/{}", actor.key);
        let made = check::check(draw, will, rules.difficulty);
        // Said after the blow's own line, as a kill's news is.
        self.told_after(|w| {
            if !made {
                // A creature's is told as one it chose; the player is told of theirs by its status.
                if id != w.state.player {
                    let (at, ability) =
                        (w.state.actors[&id].pos, Ability::Class(ClassActive::Rage));
                    events.push(Event::Used {
                        by: id,
                        at,
                        ability,
                    });
                }
                w.grant_resource_with_status(id, resource, Some(id), events);
            } else if id == w.state.player {
                w.say(msg::classes::RAGE_MASTERED);
            }
        });
    }

    /// Whether actor `id`, hit for `damage`, holds on with Unstoppable: a blow that would take
    /// its last hit point while it rages leaves it that one, for Unstoppable's cost of its rage
    /// (spent to nothing, the rage ends and what follows it begins). Without that much rage it
    /// falls. The caller then does no more harm.
    pub(in crate::world) fn holds_on(
        &mut self,
        id: ActorId,
        damage: i32,
        events: &mut Vec<Event>,
    ) -> bool {
        let Some(actor) = self.state.actors.get(&id) else {
            return false;
        };
        if actor.hp - damage > 0 || actor.hp <= 0 {
            return false;
        }
        let mods = actor.talent_mods(&self.content);
        let (Some(rage), Some(unstoppable)) = (mods.martial.rage, &mods.martial.unstoppable) else {
            return false;
        };
        let raging =
            (mods.martial.rage_status(&self.content)).is_some_and(|s| actor.effects.has(s));
        if !raging || !self.spend_resource(id, rage, unstoppable.cost, events) {
            return false;
        }
        if let Some(actor) = self.state.actors.get_mut(&id) {
            actor.hp = 1;
        }
        if id == self.state.player {
            self.say(msg::classes::REFUSE_TO_FALL);
        }
        true
    }
}
