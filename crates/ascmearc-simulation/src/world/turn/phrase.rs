//! Who a message speaks of, as the player perceives them (`docs/dev/localization.md`
//! "Phrases"): the player ([`World::you`]) and any actor ([`World::phrase_of`],
//! [`World::called_phrase`]), built at the `say` site by value, so a line reads the same after
//! the actor is gone.
//!
//! **A name is given only where the player perceives its bearer**: every function here asks
//! that itself, by the snapshot as it stands when the line is built, and says "something" else.
//! A line that is not to be told of one unseen asks [`World::seen_phrase`]. Only
//! two do not ask: [`World::end_of`] takes its caller's word, since the fight's lines judge each
//! side at the cell it stood on as the blow fell, and [`World::talker_phrase`] names a person
//! who talks with the player.

use crate::geom::Pos;
use crate::lang::{Gender, Person, Phrase};
use crate::world::combat::fight::{self, End};
use crate::world::{Actor, ActorId, World};

impl World {
    /// The player: their name, said "you" (`Person::You`), a person of no gender (none
    /// is chosen; "they" in the third person).
    pub fn you(&self) -> Phrase {
        let name = self.character().map_or("", |c| c.name.as_str());
        Phrase::literal(name)
            .person(Person::You)
            .gender(Gender::Other)
    }

    /// Whether the player sees that it is actor `id` who does something at `at`: not one unseen
    /// (`unseen.rs`), nor one they noticed only by its blow on them (`notice.rs`).
    pub(in crate::world) fn sees_doer(&self, id: ActorId, at: Pos) -> bool {
        id == self.state.player
            || (self.perception.sees_actors_at(at)
                && !self.perception.conceals(id)
                && !self.struck_unnoticed.contains(&id))
    }

    /// Whether the player knows actor `actor` in a line said now: they see it where it stands, or
    /// it is among those they perceive, or it is their own ally, wherever it is.
    fn knows(&self, actor: &Actor) -> bool {
        let id = actor.id;
        self.sees_doer(id, actor.pos)
            || actor.master() == Some(self.state.player)
            || (self.perception.shows(id) && !self.struck_unnoticed.contains(&id))
    }

    /// Actor `id` as a line names it, if the player knows it (else, or gone from the level,
    /// "something"): the player ([`World::you`]), their companion by its name ("Snel"), one of
    /// their allies as theirs ("your wolf"), anyone else by its creature type ("the kobold", a
    /// unique's proper name "Black Wystan").
    pub fn phrase_of(&self, id: ActorId) -> Phrase {
        match self.actor_or_fallen(id) {
            Some(actor) if self.knows(actor) => self.fight_name(actor),
            _ => something(),
        }
    }

    /// Actor `actor` as the player calls it in a line, if they know it (else "something"): a kept
    /// beast or a shop's keeper by its name, a named person by it, a servant as the player's
    /// ("your butler"), anyone else by its creature type ("the gardener").
    pub(in crate::world) fn called_phrase(&self, actor: &Actor) -> Phrase {
        match self.knows(actor) {
            true => self.name_of(actor),
            false => something(),
        }
    }

    /// Actor `actor` as [`World::called_phrase`] calls it, if the player sees it where it stands:
    /// for a line that is not told of one unseen.
    pub(in crate::world) fn seen_phrase(&self, actor: &Actor) -> Option<Phrase> {
        self.seen_phrase_at(actor, actor.pos)
    }

    /// [`World::seen_phrase`] for what `actor` did at `at`, wherever it is since.
    pub(in crate::world) fn seen_phrase_at(&self, actor: &Actor, at: Pos) -> Option<Phrase> {
        (self.sees_doer(actor.id, at)).then(|| self.name_of(actor))
    }

    /// Actor `actor`, who speaks to the player or deals with them, as [`World::called_phrase`]
    /// calls it: a person is known by their own words, seen or not (one who greets the player as
    /// they arrive speaks before the arrival is perceived). Only for a line in which they speak
    /// to the player, trade with them, or serve them; every other asks.
    pub(in crate::world) fn talker_phrase(&self, actor: &Actor) -> Phrase {
        self.name_of(actor)
    }

    /// What `actor` is called in English, known or not, for a test of the names themselves.
    #[cfg(test)]
    pub(in crate::world) fn called(&self, actor: &Actor) -> String {
        self.content.english_of(&self.name_of(actor), "the")
    }

    /// Actor `id` (alive, or fallen this action) as the fight's lines name it, `seen` or not by
    /// the caller's own judgement at the moment of the blow ([`World::sees_doer`]).
    pub(in crate::world) fn end_of(&self, id: ActorId, seen: bool) -> End {
        let player = self.state.player;
        match self.actor_or_fallen(id) {
            _ if id == player => End::You(self.you()),
            Some(a) if seen && a.master() == Some(player) => match a.kept() {
                Some(_) => End::Named(self.fight_name(a)),
                None => End::Yours(self.fight_name(a)),
            },
            Some(a) if seen => End::Seen(self.fight_name(a)),
            _ => End::Unseen,
        }
    }

    /// What [`World::phrase_of`] calls `actor`, known or not: never leaves this module unasked.
    fn fight_name(&self, actor: &Actor) -> Phrase {
        let player = self.state.player;
        if actor.id == player {
            return self.you();
        }
        let creature = fight::creature(self.content.creature(actor.creature));
        if actor.master() != Some(player) {
            return creature;
        }
        match actor.kept() {
            Some(data) => Phrase::literal(&data.name),
            None => creature.owned_by(self.you()),
        }
    }

    /// What [`World::called_phrase`] calls `actor`, known or not: never leaves this module
    /// unasked.
    fn name_of(&self, actor: &Actor) -> Phrase {
        if actor.id == self.state.player {
            return self.you();
        }
        if let Some(data) = actor.kept() {
            return Phrase::literal(&data.name);
        }
        let keeper = (self.state.levels.get(actor.level.as_str()))
            .and_then(|level| level.shops.iter().find(|s| s.keeper == actor.id));
        let proper = (self.dialogue_of(actor)).and_then(|d| self.content.proper_name_phrase(d));
        let servant = (self.dialogue_of(actor)).is_some_and(|d| {
            let d = self.content.dialogue(d);
            d.stipend.is_some() || d.partner.is_some() || d.patron.is_some()
        });
        let creature = fight::creature(self.content.creature(actor.creature));
        match (keeper, proper) {
            (Some(shop), _) => Phrase::literal(&shop.name),
            (None, Some(name)) => name,
            (None, None) if servant => creature.owned_by(self.you()),
            (None, None) => creature,
        }
    }
}

/// What the player cannot see: "something", said without an article.
pub(in crate::world) fn something() -> Phrase {
    Phrase::id("word:something").proper(true)
}

#[cfg(test)]
mod tests {
    use crate::lang::{Msg, Phrase};
    use crate::msg;
    use crate::test_support::{afflict, english_of, first_of, known, scene};
    use crate::world::ActorId;

    #[test]
    fn the_player_and_others_as_a_line_names_them() {
        let room = scene("#######\n#@.o..#\n#######");
        let mut w = room.legend('o', "creature = \"ogre\"").world();
        let content = w.content().clone();
        let line = |who: Phrase| {
            let msg = Msg::new(msg::combat::DRIVEN_BACK).role("who", who);
            english_of(&content, &msg)
        };
        let player = w.state.player;
        assert_eq!(line(w.you()), "You are driven back.");
        assert_eq!(line(w.phrase_of(player)), "You are driven back.");
        let ogre = first_of(&w, "ogre");
        known(&mut w, ogre);
        w.look_again();
        assert_eq!(line(w.phrase_of(ogre)), "The ogre is driven back.");
        afflict(&mut w, ogre, "invisible", 1);
        w.look_again();
        assert_eq!(line(w.phrase_of(ogre)), "Something is driven back.");
        assert_eq!(
            line(w.phrase_of(ActorId(u32::MAX))),
            "Something is driven back."
        );
    }
}
