//! War cry, the berserker's class active at 25, the player's (`use:war_cry`) as any creature's that
//! has the talent and rages: a roar, for 4 rage (its talent's `resource`, spent by
//! `World::class_deed`) and the time of a wait, as loud as a howl ([`Act::Howl`]: heard across
//! the floor, it wakes a den's sleepers and sends patrols to look, by the rules of every noise).
//!
//! Every hostile that **hears** it (the howl's hearers, asked before it is made, as Hound's bay
//! does) and **sees** the crier now ([`World::sees_now`]: fear needs the sight of the roaring
//! berserker) takes it by the fear rule ([`World::frighten`], `fear.rs`), in actor-id order: the
//! fearless (no mind, immune, warded) pay no heed and draw nothing; the rest check Willpower,
//! two draws apiece, against the talent's `difficulty` + the crier's Strength modifier + their
//! Intimidate ([`Effect::Intimidate`], read here and nowhere else). Failed, it suffers the
//! talent's status (Frightened, one that `flees`) at its degrees, caused by the crier; made, it
//! stands. No level cut (the owner: "check alone").
//!
//! The one refusal is the rage's: the cost not held ("You have not the rage for it.", in
//! `use_class`). A roar with nobody to hear it is no refusal: the turn, the rage, and the noise
//! are spent, and nobody quails. Each cry of the player's marks Intimidate ([`Use::Intimidate`], the training
//! stream), whatever comes of it.
//!
//! The threat's difficulty ([`threat`]), who hears it ([`World::heard_by`]),
//! and the nerve check with its outcome ([`World::cow`]) are shared with the Intimidate skill's
//! single-target use (`intimidate.rs`).

use crate::action::Event;
use crate::content::{ActionKind, Content, StatusId};
use crate::lang::Msg;
use crate::msg;
use crate::noise::{self, Act};
use crate::skills::{Effect, Use};
use crate::stats::Stat;
use crate::world::health::fear::{Degrees, Fear, Fright};
use crate::world::{Actor, ActorId, World};

impl World {
    /// Actor `by`'s War cry (module docs), its rage spent. Returns the price, a wait's.
    pub(super) fn war_cry(&mut self, by: ActorId, events: &mut Vec<Event>) -> i64 {
        let content = self.content.clone();
        let price = self.price_of(by, ActionKind::Wait);
        let me = &self.state.actors[&by];
        let Some(cry) = me.talent_mods(&content).martial.war_cry else {
            return price;
        };
        let difficulty = threat(me, &content, cry.difficulty);
        self.say_as(by, msg::classes::ROAR_YOUR_FURY);
        // Who hears it: the same noise the howl makes, before it is made.
        let heard = self.heard_by(by, Act::Howl);
        self.make_noise(by, Act::Howl);
        self.train_threat(by);
        for id in heard {
            if !self.may_strike(by, id) || !self.sees_now(id, by) {
                continue;
            }
            self.cow(by, id, difficulty, (cry.status, cry.severity), events);
        }
        price
    }

    /// Actor `by` threatened, whatever comes of it: a mark of the player's Intimidate.
    pub(in crate::world) fn train_threat(&mut self, by: ActorId) {
        if by == self.state.player && self.trains(Use::Intimidate) {
            self.train(Use::Intimidate);
        }
    }

    /// Who the noise of actor `by`'s `act` would reach, asked before it is made
    /// ([`noise::hearers`]: it arrives where they stand and they are not deaf; no hearing check):
    /// in actor-id order.
    pub(in crate::world) fn heard_by(&self, by: ActorId, act: Act) -> Vec<ActorId> {
        let content = &self.content;
        let me = &self.state.actors[&by];
        let burden = crate::burden::load(me, content).penalty();
        let noise = noise::noise(content, self.state.current(), me, burden, act);
        let mut heard: Vec<_> = noise.map_or_else(Vec::new, |n| {
            (noise::hearers(&self.state, content, n).into_iter())
                .map(|r| r.id)
                .collect()
        });
        heard.sort_unstable();
        heard
    }

    /// `id` takes a threat of actor `by`'s of `difficulty` by the fear rule (`fear.rs`): the
    /// fearless pay no heed; failed, it suffers `degrees` of `status`, caused by `by`. The
    /// player is told how another they see took it, and their own fear by its status. A creature
    /// remembers whom it left cold for a ward it cannot see. How it took it.
    pub(in crate::world) fn cow(
        &mut self,
        by: ActorId,
        id: ActorId,
        difficulty: i32,
        (status, degrees): (StatusId, u16),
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
        let fright = self.frighten(Some(by), id, fear, events);
        let line = match fright {
            Fright::NoHeed => None,
            Fright::Stands => Some(msg::classes::DOES_NOT_FLINCH),
            Fright::Quails if by == self.state.player => Some(msg::classes::QUAILS_AND_FLEES),
            Fright::Quails => Some(msg::uniques::ROAR_QUAILS),
        };
        if let Some(line) = line.filter(|_| seen && id != self.state.player) {
            self.say(Msg::new(line).role("who", who));
        }
        let warded = fright == Fright::NoHeed && !self.heedless(id, status);
        if warded
            && let Some(me) = self
                .state
                .actors
                .get_mut(&by)
                .filter(|_| by != self.state.player)
        {
            me.mind.unmoved = Some(id);
        }
        fright
    }
}

/// The difficulty of a threat of `me`'s (War cry's, Intimidate's, a roaring weapon's:
/// `world/combat/roar.rs`): `base` + their Strength modifier + their Intimidate
/// ([`Effect::Intimidate`], read here and nowhere else).
pub(in crate::world) fn threat(me: &Actor, content: &Content, base: i32) -> i32 {
    base + me.effective_stats().modifier(Stat::Strength)
        + me.skill_effect(content, Effect::Intimidate)
}
