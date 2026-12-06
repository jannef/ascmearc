//! Throwing one's voice (#235): the player makes a voice sound at a cell they
//! see within the `[throw_voice]` range of `data/rules/tuning.toml`, as loud there as a voice
//! ([`crate::noise::VOICE_NOISE`]) and made there, not where they stand. It goes through the one
//! noise path ([`World::make_noise`], [`Act::ThrowVoice`]): creatures that hear it and do not see
//! its cell go and look there (the AI's listening step, `ai.rs`), as they go to any noise whose
//! source they do not see. The player made it, so they do not hear it; the map shows where it
//! sounded ([`Event::VoiceThrown`]). Bluff's use (the bard design §2, #3132): had by whoever is
//! trained in a skill with the `throw_voice` benefit, an ability in the one registry
//! ([`crate::ability`]); each voice thrown marks Bluff ([`Use::ThrowVoice`]).

use crate::action::Event;
use crate::content::ActionKind;
use crate::geom::Pos;
use crate::msg;
use crate::noise::Act;
use crate::skills::Use;
use crate::world::{Spent, World};

impl World {
    /// The player throws their voice to `at`: refused, taking no time, without the ability
    /// (untrained in Bluff), on the overworld (which is silent), at their own cell, out of reach,
    /// or at a cell they do not see or that is solid.
    pub(in crate::world) fn throw_voice(&mut self, at: Pos, events: &mut Vec<Event>) -> Spent {
        if !crate::ability::Ability::ThrowVoice.had_by(self.state.player(), &self.content) {
            self.say(msg::turn::THROW_VOICE_UNKNOWN);
            return Spent::Nothing;
        }
        let range = self.content.tuning().throw_voice.range;
        if !self.can_loose_here()
            || !self.within_reach(at, range, crate::msg::combat::AIM_THROW_VOICE)
        {
            return Spent::Nothing;
        }
        let solid = self.state.current().is_opaque(&self.content, at);
        if solid || !self.perception.sees_actors_at(at) {
            self.say(msg::turn::THROW_VOICE_ONLY_SEEN);
            return Spent::Nothing;
        }
        let player = self.state.player;
        let price = self.price_of(player, ActionKind::ThrowVoice);
        self.make_noise(player, Act::ThrowVoice(at));
        events.push(Event::VoiceThrown { at });
        self.say(msg::turn::THROW_VOICE);
        self.train_stat(crate::content::StatUse::Inspired);
        if self.trains(Use::ThrowVoice) {
            self.train(Use::ThrowVoice);
        }
        Spent::Turn(price)
    }
}
