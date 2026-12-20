//! Praying at an altar (`docs/dev/character.md` "Faiths, altars, and the rite"; the design
//! `docs/design/prayer-streamlined.md` §2.2, §2.4, narrowed by #2808): the Faith group's Pray on
//! or beside an altar prays at it. What happens is the **relation** between the player's faith
//! and the altar's ([`Content::altar_relation`]):
//!
//! - **Where**: the altar with a record the player stands on, else the first around them in
//!   [`Dir::ALL`] order, living or spent ([`World::prayer_altar`]). An altar with no record (a
//!   test level's prop) is no altar to pray at.
//! - **Spent**: refused, taking no time ("Whatever listened here has stopped.").
//! - **Old** (the gamble, `world/fixtures/pray.rs`): open to everyone, faith or none.
//! - **Every living altar** is refused to a faith that answers nothing (the Frogs Beyond, at
//!   their own altar too), and while a status blocks casting.
//! - **Convert** (the faithless at a living altar): taking up its faith, if their race may hold
//!   it, else refused, no time (`convert.rs`, #2810).
//! - **Own** (an altar of the player's own faith, their church's home altar no different): the
//!   plain prayer (`pray.rs`) to their own god, in their faith's words and face (a faith with no
//!   face, the Big Ones: the altar kind's), its standing asked, at the place's share of the price
//!   ([`Content::altar_price`]: `prayer.toml`'s `[place] own`, the whole for the Big Ones).
//! - **Other** (another faith's living altar that is not heresy): refused, no time ("This is not
//!   your god's altar.").
//! - **Sacrifice** (`sacrifice.rs`): at their own altar, first of all, while something the god
//!   takes lies on the altar: the offering, not the prayer.
//! - **Worship** (`worship.rs`): at their own altar, a prayer with nothing to answer, or one the
//!   god does not hear, is worship.
//! - **Heresy** (an altar of the other side): `heresy.rs`, whatever the standing and whatever
//!   ails the player.
//!
//! The altar is never spent by such a prayer: only the gamble spends one.

use super::pray::Hearer;
use crate::ability::Unavailable;
use crate::action::Event;
use crate::content::{ActionKind, Altar, Content, Relation};
use crate::geom::{Dir, Pos};
use crate::msg;
use crate::world::{Spent, World};

impl World {
    /// The altar the player prays at: the one they stand on, else the first beside them in
    /// [`Dir::ALL`] order, with its record, on the altar terrain or a spent one.
    pub(in crate::world) fn prayer_altar(&self) -> Option<(Pos, Altar)> {
        let level = self.state.current();
        let here = self.player_pos();
        let altars = self.content.altars();
        (std::iter::once(here).chain(Dir::ALL.iter().map(|&d| here.step(d)))).find_map(|p| {
            let terrain = level.terrain_at(p)?;
            altars
                .holds(terrain)
                .then(|| level.altar_at(p).map(|a| (p, *a)))
                .flatten()
        })
    }

    /// The player prays at `altar`, on `at` (module docs).
    pub(super) fn pray_at_altar(
        &mut self,
        at: Pos,
        altar: Altar,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        if self.state.current().terrain_at(at) == content.altars().spent {
            self.say(msg::fixtures::ALTAR_SPENT);
            return Spent::Nothing;
        }
        let me = self.state.player();
        let faith = me.rare().faith;
        let relation = content.altar_relation(faith, &altar);
        if relation == Relation::Gamble {
            return self.start_prayer(at);
        }
        if let Some(why) = living_refusal(me, &content) {
            let refusal = self.unavailable_msg(why);
            self.say(refusal);
            return Spent::Nothing;
        }
        if relation == Relation::Convert {
            return self.take_up(altar);
        }
        let Some(faith) = faith else {
            return Spent::Nothing;
        };
        let hearer = match relation {
            Relation::Heresy => return self.heresy(faith, altar, events),
            Relation::Other => {
                self.say(msg::fixtures::ALTAR_NOT_YOURS);
                return Spent::Nothing;
            }
            Relation::Own => {
                let face = (self.state.player().prayer_face(&content))
                    .or_else(|| content.altar_face(&altar));
                let Some(face) = face else {
                    return Spent::Nothing;
                };
                Hearer {
                    words: Some(faith),
                    face,
                    asks: Some(faith),
                    percent: content.altar_price(faith, relation),
                    worships: true,
                }
            }
            Relation::Gamble | Relation::Convert => return Spent::Nothing,
        };
        if let Some(spent) = self.sacrifice(at, &hearer, events) {
            return spent;
        }
        self.pray_to(hearer, events)
    }
}

/// Why a living altar will not take the player's prayer, if it will not: with a faith that
/// answers nothing (the Frogs Beyond), or while a status blocks casting. The faithless may pray
/// at one: it is where they take up a faith (`convert.rs`).
pub(crate) fn living_refusal(me: &crate::world::Actor, content: &Content) -> Option<Unavailable> {
    let refusal = (me.rare().faith)
        .filter(|&faith| !content.faith(faith).answers)
        .map(Unavailable::Unanswered);
    refusal.or_else(|| (me.effects.blocking(content, ActionKind::Cast)).map(Unavailable::While))
}
