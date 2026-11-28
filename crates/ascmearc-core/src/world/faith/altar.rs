//! Praying at an altar (`docs/dev/faith.md` "Praying at an altar"; the design
//! `docs/design/prayer.md` §7): the Faith group's Pray on or beside an altar prays at it. What
//! happens is the **relation** between the player's faith's side and the altar's
//! ([`Content::altar_relation`]):
//!
//! - **Where**: the altar with a record the player stands on, else the first around them in
//!   [`Dir::ALL`] order, living or spent ([`World::prayer_altar`]). An altar with no record (a
//!   test level's prop) is no altar to pray at.
//! - **Spent**: refused, taking no time ("Whatever listened here has stopped.").
//! - **Old** (the gamble, `world/fixtures/pray.rs`): open to everyone, faith or none.
//! - **Every living altar** asks a faith whose god answers: refused without one, or with one
//!   that answers nothing (the Frogs Beyond), and while a status blocks casting; and a prayer
//!   with nothing among the uses held to answer is refused free, as anywhere.
//! - **Home** and **own** (an altar of the player's side; their church's home altar): the plain
//!   prayer (`pray.rs`) to their own god, in their faith's words and face, its standing asked,
//!   at the faith's `altar` strain (`prayer.toml`'s `[altar]`: 0 and 50 percent). A standing of
//!   `shunned` makes it a stranger's at a cold altar.
//! - **A stranger** (an altar of another side; every one for a faith with no side), by the
//!   custom of the church the altar is named for, else of its kind (`data/altars.toml`):
//!   **cold**, the altar's `stranger` line and a cast's time, no strain; **hears**, the plain
//!   prayer in the altar's face and words (the church's, else its face's), no standing asked, at
//!   the full strain, and the deed of a stranger's prayer by the altar's side
//!   ([`Deed::prayed`]; at a named altar also [`Deed::StrangerPrayed`] to its church's god),
//!   unless the prayer was refused or unheard; **bane**, the `stranger` line, a cast's time, no
//!   strain, then one of the gamble's minor and moderate banes that neither blows the altar
//!   apart nor changes it, drawn from the keyed stream (`pray/bane/<x>,<y>`).
//!
//! The altar is never spent by such a prayer: only the gamble spends one.

use super::pray::{Hearer, Prayed};
use crate::ability::Unavailable;
use crate::action::Event;
use crate::content::{
    ActionKind, Altar, Content, OutcomeDef, OutcomeKind, OutcomeTier, Relation, Standing, Stranger,
};
use crate::geom::{Dir, Pos};
use crate::msg;
use crate::rng::draw;
use crate::world::character::alignment::Deed;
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
        let faith = me.faith;
        let mut relation = content.altar_relation(faith, &altar);
        if relation == Relation::Gamble {
            return self.start_prayer(at);
        }
        if let Some(why) = living_refusal(me, &content) {
            let refusal = self.unavailable_msg(why);
            self.say(refusal);
            return Spent::Nothing;
        }
        let Some(faith) = faith else {
            return Spent::Nothing;
        };
        // The player's own god turned from them: their own altars treat them as a stranger.
        let own = matches!(relation, Relation::Home | Relation::Own);
        if own && self.standing(faith) == Standing::Shunned {
            relation = Relation::Stranger(Stranger::Cold);
        }
        let altar_face = content.altar_face(&altar);
        let hearer = match (relation, altar_face) {
            (Relation::Home | Relation::Own, _) => {
                let Some(face) = self.state.player().prayer_face(&content) else {
                    return Spent::Nothing;
                };
                Hearer {
                    words: Some(faith),
                    face,
                    asks: Some(faith),
                    percent: content.altar_strain(faith, relation),
                }
            }
            (Relation::Stranger(_), Some(face)) => Hearer {
                words: altar.faith,
                face,
                asks: None,
                percent: 100,
            },
            _ => return Spent::Nothing,
        };
        match relation {
            Relation::Stranger(custom @ (Stranger::Cold | Stranger::Bane)) => {
                if self.prayer_problems().is_none_or(|p| p.is_empty()) {
                    self.say(self.prayer_line(hearer.words, hearer.face, "nothing"));
                    return Spent::Nothing;
                }
                self.say(self.prayer_line(hearer.words, hearer.face, "stranger"));
                if custom == Stranger::Bane {
                    self.altar_bane(at, events);
                }
                Spent::Turn(self.price_of(self.state.player, ActionKind::Cast))
            }
            Relation::Stranger(Stranger::Hears) => {
                let (spent, prayed) = self.pray_to(hearer, events);
                if matches!(prayed, Prayed::Fizzled | Prayed::Answered) {
                    if let Some(deed) = Deed::prayed(altar.side) {
                        self.player_did(deed);
                    }
                    if let Some(named) = altar.faith {
                        self.please_faith(named, Deed::StrangerPrayed);
                    }
                }
                spent
            }
            _ => self.pray_to(hearer, events).0,
        }
    }

    /// A god that wants the player gone strikes: one of the gamble's minor and moderate banes
    /// that leaves the altar as it is (none that bursts or changes it), drawn from the keyed
    /// stream.
    fn altar_bane(&mut self, at: Pos, events: &mut Vec<Event>) {
        let content = self.content.clone();
        let Some(terrain) = content.altars().terrain else {
            return;
        };
        let Some((_, table)) = content.offer_at(terrain) else {
            return;
        };
        let banes: Vec<&OutcomeDef> = (table.of(OutcomeKind::Bane))
            .filter(|o| o.tier != OutcomeTier::Great)
            .filter(|o| o.effect.explode.is_none() && o.effect.becomes.is_none())
            .collect();
        let drawn = draw!(self, "pray/bane/{},{}", at.x, at.y)
            .weighted(&banes, |o| o.weight)
            .copied();
        if let Some(outcome) = drawn {
            self.befall(outcome, at, events);
        }
    }
}

/// Why a living altar will not take the player's prayer, if it will not: without a faith, with
/// one that answers nothing (the Frogs Beyond), or while a status blocks casting.
pub(crate) fn living_refusal(me: &crate::world::Actor, content: &Content) -> Option<Unavailable> {
    let refusal = match me.faith {
        None => Some(Unavailable::Faithless),
        Some(faith) => (!content.faith(faith).answers).then_some(Unavailable::Unanswered(faith)),
    };
    refusal.or_else(|| (me.effects.blocking(content, ActionKind::Cast)).map(Unavailable::While))
}
