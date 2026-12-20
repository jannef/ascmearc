//! Marking (Survival's Mark; #3146): a foe singled out for the hunt, [`crate::Action::Mark`]
//! (`mark:X,Y`), chosen from the abilities menu ([`crate::ability::Ability::Mark`]) and aimed at
//! a creature the player sees. Its numbers are `data/rules/mark.toml`
//! ([`crate::content::MarkingRules`]), each read at the player's value in the file's `skill`
//! (Survival, what lifts it counted).
//!
//! - **Marking**: the player, at the file's `from` or more, marks the hostile creature they see
//!   on a cell: it carries the file's status (shown in look mode, as statuses are) and joins
//!   [`WorldState::marks`](crate::world::WorldState), the oldest first. It takes the `cost` rung
//!   of energy (slowed by the burden as every price is) and marks Survival ([`Use::Mark`]).
//!   Refused, taking no time: below `from`, at no creature they see, at one not hostile to them,
//!   or at one marked already.
//! - **How many**: the `count` rung, plus the `extra` of a launcher's Mark power they wield
//!   (Fēolaga's). A mark past it ends the oldest ([`World::hold_mark`]).
//! - **The bonus** ([`World::marked_blow`], in `fight.rs::resolve` beside Sworn foe): an attack
//!   (a blow, a shot, a throw) at a marked creature gets the `bonus` rung to hit and to damage,
//!   when the player makes it, or an ally of theirs (any: companion, summon, tamed beast,
//!   familiar) while the player has the file's `allies` skill at its rung. Below `from` (a mark a
//!   bow made) it is the first rung.
//! - **A bow's marks** ([`World::mark_struck`], where a missile's blow is resolved): a hostile
//!   creature the player's shot from a launcher with the Mark power hits, and does not kill, is
//!   marked for nothing (no time, no training), by the same count; the player is told only of
//!   one they see.
//! - **The end**: a mark lasts until its creature dies (its status goes with it; the list drops
//!   it as it is next read), is replaced, or the player leaves the level ([`World::marks_left`],
//!   from `travel.rs`).
//!
//! Nothing is drawn.

use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile};
use crate::content::{BASE_TURN, Power, price};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::skills::Use;
use crate::world::{ActorId, Spent, World};

impl World {
    /// [`crate::Action::Mark`]: the player marks the creature on `at` (see the module docs).
    pub(in crate::world) fn mark(&mut self, at: Pos, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let had = crate::ability::Ability::Mark.had_by(self.state.player(), &content);
        let Some(rules) = content.mark().filter(|_| had) else {
            self.say(msg::skills::MARK_UNTRAINED);
            return Spent::Nothing;
        };
        let Some(foe) = self.seen_creature_at(at).filter(|&id| id != player) else {
            self.say(msg::skills::NO_ONE_TO_MARK);
            return Spent::Nothing;
        };
        let who = self.called_phrase(&self.state.actors[&foe]);
        let about = |id| Msg::new(id).role("who", who.clone());
        if !self.may_strike(player, foe) {
            self.say(about(msg::skills::NO_FOE));
            return Spent::Nothing;
        }
        if self.state.actors[&foe].effects.has(rules.status) {
            self.say(about(msg::skills::ALREADY_MARKED));
            return Spent::Nothing;
        }
        let value = self.marker_value();
        let price = self.burdened(player, price(rules.cost_at(value), BASE_TURN));
        self.say(about(msg::skills::MARK));
        self.hold_mark(foe, events);
        if self.trains(Use::Mark) {
            self.train(Use::Mark);
        }
        Spent::Turn(price)
    }

    /// The player's value in the mark's skill, what lifts it counted.
    fn marker_value(&self) -> u16 {
        let content = &self.content;
        (content.mark()).map_or(0, |r| self.state.player().skill_value_of(content, r.skill))
    }

    /// The `extra` marks the launcher the player wields gives (a Mark power's), if it has one.
    fn bow_marks(&self) -> Option<u8> {
        let content = &self.content;
        let me = self.state.player();
        let launcher = me.inventory.get(me.launcher_item(content)?)?;
        match content.unique(launcher.magic()?.unique.as_deref()?)?.power {
            Some(Power::Mark { extra }) => Some(extra),
            _ => None,
        }
    }

    /// How many marks the player may hold now: the `count` rung and a bow's `extra`.
    pub(in crate::world) fn marks_held(&self) -> usize {
        let count = (self.content.mark()).map_or(0, |r| r.count_at(self.marker_value()));
        count + usize::from(self.bow_marks().unwrap_or(0))
    }

    /// The player's marks that still stand: on a creature of the level, carrying the status.
    fn standing_marks(&self) -> Vec<ActorId> {
        let Some(rules) = self.content.mark() else {
            return Vec::new();
        };
        let level = &self.state.current_level;
        (self.state.marks.iter().copied())
            .filter(|id| {
                (self.state.actors.get(id))
                    .is_some_and(|a| &a.level == level && a.effects.has(rules.status))
            })
            .collect()
    }

    /// Creature `foe` is marked, the newest of the player's marks; the oldest end while more
    /// stand than [`World::marks_held`] allows.
    pub(in crate::world) fn hold_mark(&mut self, foe: ActorId, events: &mut Vec<Event>) {
        let Some(status) = self.content.mark().map(|r| r.status) else {
            return;
        };
        let mut marks = self.standing_marks();
        marks.push(foe);
        let over = marks.len().saturating_sub(self.marks_held().max(1));
        for old in marks.drain(..over) {
            if let Some(actor) = self.state.actors.get_mut(&old) {
                actor.edit(&self.content).effects.remove(status);
            }
        }
        self.state.marks = marks;
        let player = self.state.player;
        self.afflict(foe, status, 1, Some(player), events);
    }

    /// The player left the level: every mark of theirs ends.
    pub(in crate::world) fn marks_left(&mut self) {
        let Some(status) = self.content.mark().map(|r| r.status) else {
            return;
        };
        for id in std::mem::take(&mut self.state.marks) {
            if let Some(actor) = self.state.actors.get_mut(&id) {
                actor.edit(&self.content).effects.remove(status);
            }
        }
    }

    /// `profile` of an attack by `attacker` at `target`, with the mark's bonus to hit and to
    /// damage when `target` is marked and `attacker` is the player, or an ally of theirs while
    /// they have the rules' `allies` skill at its rung.
    pub(in crate::world) fn marked_blow(
        &self,
        attacker: ActorId,
        target: ActorId,
        mut profile: Profile,
    ) -> Profile {
        let content = &self.content;
        let Some(rules) = content.mark() else {
            return profile;
        };
        let marked = (self.state.actors.get(&target)).is_some_and(|t| t.effects.has(rules.status));
        if !marked {
            return profile;
        }
        let player = self.state.player;
        let (skill, from) = rules.allies;
        let shares = || {
            self.master_of(attacker) == Some(player)
                && self.state.player().skill_value_of(content, skill) >= from
        };
        if attacker == player || shares() {
            let bonus = rules.bonus_at(self.marker_value());
            profile.to_hit += bonus;
            profile.bonus += bonus;
        }
        profile
    }

    /// The player's shot (`kind`) hit `target` with `blow`: with a launcher's Mark power, the
    /// target is marked for nothing (module docs).
    pub(in crate::world) fn mark_struck(
        &mut self,
        (shooter, target): (ActorId, ActorId),
        kind: AttackKind,
        blow: Option<Blow>,
        events: &mut Vec<Event>,
    ) {
        let player = self.state.player;
        if shooter != player
            || kind != AttackKind::Ranged
            || !blow.is_some_and(|b| b.strike.is_hit())
            || self.state.death.is_some()
            || self.bow_marks().is_none()
        {
            return;
        }
        let Some(status) = self.content.mark().map(|r| r.status) else {
            return;
        };
        let Some(foe) = self.state.actors.get(&target) else {
            return;
        };
        if foe.effects.has(status) || !self.may_strike(player, target) {
            return;
        }
        // Said only of a creature the player sees: an unseen one is marked in silence.
        let who = (self.perception.sees_actors_at(foe.pos)).then(|| self.called_phrase(foe));
        self.hold_mark(target, events);
        // Said after the shot's own report (`World::say_news`).
        if let Some(who) = who {
            (self.action.news).push(Msg::new(msg::skills::MARKED_BY_ARROW).role("who", who));
        }
    }
}
