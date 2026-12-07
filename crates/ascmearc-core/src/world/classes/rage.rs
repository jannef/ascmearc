//! The berserker's rage in the world (the
//! progression design §4.18, R1): the Rage ability grants the Rage resource, which brings the
//! Raging status (its benefits and what it blocks) for as long as it lasts. Rage decays a point a
//! base turn and ends at zero, taking Raging with it, and Exhausted follows (`World::live`,
//! `World::end_resource`). The talents on it read their one place each: Blood frenzy's rage a
//! kill is a resource build (`World::gain_resource`), Mighty rage's maximum is
//! `Actor::resource_max`, and Unstoppable is here and in `World::live`'s numb statuses.
//!
//! **Involuntary rage** (the rage design §4, #2998; [`World::rage_provoked`]): whoever can rage
//! and loses at least 1/`big_share` of their maximum hit points to one harm by another makes a
//! Willpower check against `difficulty` (`data/rules/rage.toml`), on one keyed draw. Failed, the
//! rage begins as the ability begins it, free; made, "Your blood rises, but you master it." No
//! check while the Rage ability is unavailable (raging, or Exhausted: `class_cooldown`).

use crate::ability::class_cooldown;
use crate::action::Event;
use crate::check;
use crate::content::{ActionKind, ClassActive};
use crate::msg;
use crate::rng::draw;
use crate::stats::Stat;
use crate::world::{ActorId, Spent, World};

impl World {
    /// Rage: the player is granted the rage's resource (Rage) and suffers its status (Raging),
    /// for the time of a wait.
    pub(super) fn rage(&mut self, events: &mut Vec<Event>) -> Spent {
        let player = self.state.player;
        let Some(resource) = self.state.player().talent_mods(&self.content).martial.rage else {
            return Spent::Nothing;
        };
        self.grant_resource_with_status(player, resource, Some(player), events);
        Spent::Turn(self.price_of(player, ActionKind::Wait))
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
        let (Some(rules), Some(actor)) = (content.rage_rules(), self.state.actors.get(&id)) else {
            return;
        };
        let Some(resource) = actor.talent_mods(&content).martial.rage else {
            return;
        };
        if by == id
            || !rules.big(damage, actor.max_hp(&content))
            || class_cooldown(actor, &content, ClassActive::Rage).is_some()
        {
            return;
        }
        let will = actor.check_modifier(&content, Stat::Willpower);
        let draw = &mut draw!(self, "rage/provoked/{}", actor.key);
        let made = check::check(draw, will, rules.difficulty);
        // Said after the blow's own line, as a kill's news is (inside a free blow, already held).
        let hold = self.held.is_none();
        if hold {
            self.held = Some(Vec::new());
        }
        if !made {
            self.grant_resource_with_status(id, resource, Some(id), events);
        } else if id == self.state.player {
            self.say(msg::classes::RAGE_MASTERED);
        }
        if hold {
            let lines = self.held.take().unwrap_or_default();
            self.news.extend(lines);
        }
    }

    /// Whether actor `id`, hit for `damage`, holds on with Unstoppable: a blow that would take
    /// its last hit point while it rages leaves it that one, for Unstoppable's cost of its rage
    /// (spent to nothing, the rage ends and what follows it begins). Without that much rage it
    /// falls. The caller then does no more harm.
    pub(in crate::world) fn unstoppable(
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
