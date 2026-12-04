//! Listening at a door (#1026): the use of the Listen skill, the Listen
//! ability ([`crate::ability::Ability::Listen`], [`crate::Action::Listen`]).
//!
//! The player stops at a closed door next to them for a turn. During it their hearing check for
//! a sound whose loudest path reaches them by way of that door gets the `[listen]` `keener` of
//! `data/rules/tuning.toml` (`noise::hearers` says which, `world/turn/hearing.rs` adds it; their
//! Listen counts as in every check). What is heard comes as
//! ever: sound markers in the perception, and every sound of the turn told in words, or that
//! nothing was heard. Every listen marks Listen, whatever is heard. Refused, taking no time,
//! without the skill or a closed door that way.

use crate::ability::Ability;
use crate::content::ActionKind;
use crate::geom::Dir;
use crate::msg;
use crate::noise::Listening;
use crate::skills::Use;
use crate::world::{Spent, World};

impl World {
    /// The player listens at the door in `dir` (module docs).
    pub(in crate::world) fn listen(&mut self, dir: Dir) -> Spent {
        let player = self.state.player;
        if !Ability::Listen.had_by(self.state.player(), &self.content) {
            self.say(msg::skills::LISTEN_UNTRAINED);
            return Spent::Nothing;
        }
        let at = self.player_pos().step(dir);
        let level = self.state.current();
        let closed = level
            .terrain
            .get(at)
            .is_some_and(|t| self.content.terrain(*t).opens_to.is_some());
        if !closed {
            self.say(msg::skills::NO_DOOR_TO_LISTEN_AT);
            return Spent::Nothing;
        }
        let keener = i32::from(self.content.tuning().listen.keener);
        self.state.listening = Some(Listening { at, keener });
        if self.trains(Use::Listen) {
            self.train(Use::Listen);
        }
        self.say(msg::skills::LISTEN);
        Spent::Turn(self.price_of(player, ActionKind::Wait))
    }
}
