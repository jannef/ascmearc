//! War cry, the berserker's class active at 25 (`use:war_cry`;
//! docs/design/berserker.md §6.4): a roar, for 4 rage (its talent's `resource`, spent by
//! `World::use_class`) and the time of a wait, as loud as a howl ([`Act::Howl`]: heard across
//! the floor, it wakes a den's sleepers and sends patrols to look, by the rules of every noise).
//!
//! Every hostile that **hears** it (the howl's hearers, asked before it is made, as Hound's bay
//! does) and **sees** the player now ([`World::sees_now`]: fear needs the sight of the roaring
//! berserker) takes it by the fear rule ([`World::frighten`], `fear.rs`), in actor-id order: the
//! fearless (no mind, immune, warded) pay no heed and draw nothing; the rest check Willpower,
//! two draws apiece, against the talent's `difficulty` + the player's Strength modifier + their
//! Intimidate ([`Effect::Intimidate`], read here and nowhere else). Failed, it suffers the
//! talent's status (Frightened, one that `flees`) at its degrees, caused by the player; made, it
//! stands. No level cut (the owner: "check alone").
//!
//! The one refusal is the rage's: the cost not held ("You have not the rage for it.", in
//! `use_class`). A roar with nobody to hear it is no refusal: the turn, the rage, and the noise
//! are spent, and nobody quails. Each cry marks Intimidate ([`Use::Intimidate`], the training
//! stream), whatever comes of it.
//!
//! The threat's difficulty ([`World::threat_difficulty`]), who hears it ([`World::heard_by`]),
//! and the nerve check with its outcome ([`World::cow`]) are shared with the Intimidate skill's
//! single-target use (`intimidate.rs`, #868).

use crate::action::Event;
use crate::content::{ActionKind, Content, Stance, StatusId};
use crate::lang::Msg;
use crate::msg;
use crate::noise::{self, Act};
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::health::fear::{Degrees, Fear, Fright};
use crate::world::{ActorId, Spent, World};

impl World {
    /// War cry (module docs), for the time of a wait; its rage was spent by `use_class`.
    pub(super) fn war_cry(&mut self, events: &mut Vec<Event>) -> Spent {
        let content = self.content.clone();
        let player = self.state.player;
        let me = self.state.player();
        let Some(cry) = me.talent_mods(&content).martial.war_cry else {
            return Spent::Nothing;
        };
        let price = self.price_of(player, ActionKind::Wait);
        let difficulty = self.threat_difficulty(cry.difficulty);
        // Who hears it: the same noise the howl makes, before it is made.
        self.say(msg::classes::ROAR_YOUR_FURY);
        let heard = self.heard_by(Act::Howl);
        self.make_noise(player, Act::Howl);
        if self.trains(Use::Intimidate) {
            self.train(Use::Intimidate);
        }
        for id in heard {
            if self.stance(player, id) != Stance::Hostile || !self.sees_now(id, player) {
                continue;
            }
            self.cow(id, difficulty, cry.status, cry.severity, events);
        }
        Spent::Turn(price)
    }

    /// The difficulty of a threat of the player's (War cry's, Intimidate's): `base` + their
    /// Strength modifier + their Intimidate ([`Effect::Intimidate`], read here and nowhere else).
    pub(in crate::world) fn threat_difficulty(&self, base: i32) -> i32 {
        threat(self.state.player(), &self.content, base)
    }

    /// Who the noise of the player's `act` would reach, asked before it is made
    /// ([`noise::hearers`]: it arrives where they stand and they are not deaf; no hearing check):
    /// in actor-id order.
    pub(in crate::world) fn heard_by(&self, act: Act) -> Vec<ActorId> {
        let content = &self.content;
        let me = self.state.player();
        let burden = self.state.load(content, me).penalty();
        let noise = noise::noise(content, self.state.current(), me, burden, act);
        let mut heard: Vec<_> = noise.map_or_else(Vec::new, |n| {
            (noise::hearers(&self.state, content, n).into_iter())
                .map(|r| r.id)
                .collect()
        });
        heard.sort_unstable();
        heard
    }

    /// `id` takes a threat of the player's of `difficulty` by the fear rule (`fear.rs`): the
    /// fearless pay no heed; failed, it suffers `degrees` of `status`, caused by the player. The
    /// player is told how it took it if they see it. How it took it.
    pub(in crate::world) fn cow(
        &mut self,
        id: ActorId,
        difficulty: i32,
        status: StatusId,
        degrees: u16,
        events: &mut Vec<Event>,
    ) -> Fright {
        let Some(them) = self.state.actors.get(&id) else {
            return Fright::NoHeed;
        };
        let seen = self.perception.sees_actors_at(them.pos);
        let who = self.called_phrase(them);
        let fear = Fear {
            source: "war_cry",
            status,
            difficulty,
            degrees: Degrees::Fixed(degrees),
            mindless: false,
        };
        let player = self.state.player;
        let fright = self.frighten(Some(player), id, fear, events);
        let line = match fright {
            Fright::NoHeed => None,
            Fright::Stands => Some(msg::classes::DOES_NOT_FLINCH),
            Fright::Quails => Some(msg::classes::QUAILS_AND_FLEES),
        };
        if let Some(line) = line.filter(|_| seen) {
            self.say(Msg::new(line).role("who", who));
        }
        fright
    }
}

/// The difficulty of a threat of `me`'s: `base` + their Strength modifier + their Intimidate
/// ([`Effect::Intimidate`], read here and nowhere else): the player's ([`World::threat_difficulty`])
/// and a roaring weapon's wielder's (`world/combat/roar.rs`).
pub(in crate::world) fn threat(me: &crate::world::Actor, content: &Content, base: i32) -> i32 {
    base + me.effective_stats(content).modifier(Stat::Strength)
        + me.skill_effect(content, Effect::Intimidate)
}
