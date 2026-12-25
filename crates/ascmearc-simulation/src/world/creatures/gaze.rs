//! Gazes: harm at sight, not at touch. A body has one (`[creature.gaze]` in its type,
//! `content/gaze.rs`), or a talent gives one (the Transfixing stare of a birth sign or a profane
//! gift, `talent/sign.rs`).
//!
//! **When**: a creature gazes ([`World::gazes_at`], asked in `ai.rs::fight` after a summoning and
//! before a throw) if the hostile it sees (the look's target, so in its line of sight: never
//! through a wall) stands within the gaze's `range`, has eyes to meet (not `eyeless`), and its
//! cooldown status is off. Deciding draws nothing. The player asks for theirs
//! (`character/gifts.rs`, with its refusals).
//!
//! **What** ([`World::gaze_at`]), whoever gazes: the eyes must meet, the player's when the gazer
//! stands where they see actors (the snapshot's `sight`, not disguised:
//! `Perception::sees_actors_at`), a creature's by its own eyes (`World::sees_now`), if it has any.
//! Unmet, the stare is wasted. Met, one draw at the gaze's `chance` (below 100 only), a glance's
//! share of it against the player's averted eyes (`avert.rs`, a gaze marked `averted`); caught,
//! each rider falls by its own chance as a blow's does (`World::rider`: a status's degrees, a
//! drain's check). A body's gaze is spent met or not, a gift's (hours of rest) only when met. It
//! takes the time of a wait and makes no noise.
//!
//! **Words**: "The vampire's eyes find yours." then what the riders begin ("You are
//! transfixed."); "You tear your eyes from the vampire's." when they do not catch, "You keep your
//! eyes from the basilisk's." when averted eyes escape it; "You feel a cold stare on you." when
//! the player does not see the gazer. The player's own: "The kobold freezes under your gaze."
//! Between two others, where the player sees the gazer: "The vampire stares at the wolf."

use crate::action::Event;
use crate::content::{ActionKind, Gaze, Trait};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::rng::draw;
use crate::world::combat::fight;
use crate::world::{ActorId, World};

impl World {
    /// Whether creature `id` gazes now at `target`, a hostile it sees at `at` (module docs).
    pub(super) fn gazes_at(&self, id: ActorId, target: ActorId, at: Pos) -> bool {
        let me = &self.state.actors[&id];
        self.gaze_of(id).is_some_and(|gaze| {
            me.pos.chebyshev(at) <= gaze.range
                && !me.effects.has(gaze.status)
                && !self.has_trait(target, Trait::Eyeless)
        })
    }

    /// Actor `id`'s gaze: its body's, else its talents'.
    fn gaze_of(&self, id: ActorId) -> Option<Gaze> {
        let me = &self.state.actors[&id];
        let own = self.content.creature(me.creature).gaze.clone();
        own.or_else(|| me.talent_mods(&self.content).sign.gaze())
    }

    /// Actor `id` gazes at `target` (module docs); returns the price: a `wait`.
    pub(in crate::world) fn gaze_at(
        &mut self,
        id: ActorId,
        target: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let price = self.price_of(id, ActionKind::Wait);
        let Some(gaze) = self.gaze_of(id) else {
            return price;
        };
        let met = self.eyes_meet(id, target);
        let averted = self.averted(target) && gaze.averted;
        let caught = met && self.caught(id, gaze.chance_against(averted));
        self.say_gaze(id, target, (met, caught, averted));
        for rider in gaze.riders.into_iter().filter(|_| caught) {
            if !self.state.actors.contains_key(&target) {
                break;
            }
            self.rider(id, target, rider, events);
        }
        let creature = self.state.actors[&id].creature;
        if met || self.content.creature(creature).gaze.is_some() {
            self.gift_cooldown(id, gaze.status, gaze.degrees, events);
        }
        price
    }

    /// Whether `target` looks back into actor `id`'s eyes.
    fn eyes_meet(&mut self, id: ActorId, target: ActorId) -> bool {
        if target == self.state.player {
            return self.perception.sees_actors_at(self.state.actors[&id].pos);
        }
        !self.has_trait(target, Trait::Eyeless) && self.sees_now(target, id)
    }

    /// Whether actor `id`'s gaze catches the eyes it met, at `chance`: one draw below 100.
    fn caught(&mut self, id: ActorId, chance: u8) -> bool {
        chance >= 100 || draw!(self, "gaze/{}", self.state.actors.key(id)).chance(u32::from(chance))
    }

    /// Tells the player of actor `id`'s gaze at `target`: whether their eyes `met`, whether it
    /// `caught` them, and whether they were `averted` from it.
    fn say_gaze(
        &mut self,
        id: ActorId,
        target: ActorId,
        (met, caught, averted): (bool, bool, bool),
    ) {
        let you = |who: ActorId| who == self.state.player;
        let (gazer, stared) = (&self.state.actors[&id], &self.state.actors[&target]);
        let theirs = |line| Msg::new(line).role("who", self.called_phrase(stared));
        let its = |line| {
            let gazer = self.content.creature(gazer.creature);
            Msg::new(line).role("who", fight::creature(gazer))
        };
        let line = match (you(id), you(target)) {
            (true, _) if caught => theirs(msg::character::FREEZES_UNDER_GAZE),
            (true, _) => theirs(msg::character::DOES_NOT_MEET_GAZE),
            (_, true) if !met => msg::creatures::COLD_STARE.into(),
            (_, true) if caught => its(msg::creatures::EYES_FIND_YOURS),
            (_, true) if averted => its(msg::creatures::KEEP_EYES_FROM),
            (_, true) => its(msg::creatures::TEAR_EYES_FROM),
            // As the fight's lines name them: "Your vampire", "the hobgoblin", "Snel".
            _ if met && self.perception.sees_actors_at(gazer.pos) => {
                let shown = self.perception.sees_actors_at(stared.pos);
                Msg::new(msg::creatures::STARES_AT)
                    .role("who", self.end_of(id, true).phrase())
                    .role("target", self.end_of(target, shown).phrase())
            }
            _ => return,
        };
        self.say(line);
    }
}
