//! Taking up a faith (`docs/dev/character.md` "Faiths, altars, and the rite", #2810): every new character
//! starts faithless, and a faithless player's Pray at a living altar ([`Relation::Convert`]) takes
//! up the altar's faith, if their race may hold it ([`Content::faiths_open`]: the faith of their
//! people and the others open to the race; no class plays a part, #2927):
//!
//! - **Open**: a cast's time; the faith is theirs from now on, their score with it written as it
//!   stands (0 for a god never served), and its `taken` line said (the faith's own, else its
//!   side's face's, else the altar's face's: the Big Ones' crude altar answers in its alien hum).
//!   No price, no strain, no deed, no wrath, nothing mended, no draw.
//! - **Closed**: refused, no time ("This god will not take you in."). Pray's description beside
//!   the altar says which it is.
//!
//! Heresy's apostasy (`heresy.rs`) ends in the same [`World::convert`].
//!
//! [`Relation::Convert`]: crate::content::Relation::Convert

use crate::character::Character;
use crate::content::{ActionKind, Altar, Content, Face, FaithId};
use crate::lang::{Arg, Msg};
use crate::msg;
use crate::piety::Piety;
use crate::world::{Actor, Spent, World};

/// The church that would take a player who is `character` (the actor `player`) in at `altar`:
/// the one it is named for, if their lineage may hold it ([`Content::faiths_open`]: a half-elf's
/// faiths are the half-elf row's, `world/character/template.rs`); `None` at an unnamed altar or
/// without a character.
pub(crate) fn takes_in(
    content: &Content,
    (character, player): (Option<&Character>, &Actor),
    altar: &Altar,
) -> Option<FaithId> {
    let church = altar.faith?;
    let spec = &character?.spec;
    let lineage = (content.races()).lineage_of(&spec.race, |t| player.rare().talents.has(t));
    let race = content.race(lineage)?;
    (content.faiths_open(race))
        .contains(&church)
        .then_some(church)
}

impl World {
    /// The faithless player prays at living `altar` (module docs).
    pub(super) fn take_up(&mut self, altar: Altar) -> Spent {
        let who = (self.state.character.as_ref(), self.state.player());
        let Some(church) = takes_in(&self.content, who, &altar) else {
            self.say(msg::fixtures::ALTAR_CLOSED);
            return Spent::Nothing;
        };
        let spent = Spent::Turn(self.price_of(self.state.player, ActionKind::Cast));
        self.convert(church, &altar);
        spent
    }

    /// The dev action `profess:ID` ([`crate::action::Action::Profess`]): the player's faith
    /// becomes `id`, their score with it untouched. Refused for an unknown faith. Takes no time.
    pub(in crate::world) fn profess_dev(&mut self, id: &str) -> Spent {
        let Some(faith) = self.content.faiths().id(id) else {
            self.say(Msg::new(msg::character::NO_FAITH_ID).role("id", Arg::id(id)));
            return Spent::Nothing;
        };
        self.player_mut().rare_mut().faith = Some(faith);
        let phrase = self.content.faith_phrase(faith);
        self.say(Msg::new(msg::character::PROFESS_DEV).role("faith", phrase));
        Spent::NoTime
    }

    /// The player's faith becomes `church`, taken up at `altar`: its score kept as it is (0 for a
    /// god they never served), its `taken` line said, then the gifts of the standing it stands
    /// at (`gifts.rs`; the Howl's Rage at `heard`).
    pub(super) fn convert(&mut self, church: FaithId, altar: &Altar) {
        let content = self.content.clone();
        self.profess(church);
        if let Some(face) = own_face(&content, church).or_else(|| content.altar_face(altar)) {
            self.say(self.prayer_line(Some(church), face, "taken"));
        }
        self.give_gifts(church, self.standing(church));
    }

    /// The player's faith becomes `church`, their score with it kept as it is (0 for a god they
    /// never served): a conversion's, and a class's starting faith's (`World::begin`).
    pub(in crate::world) fn profess(&mut self, church: FaithId) {
        let score = self.state.progress.piety.get(&church).copied();
        let noticed = (self.content.piety()).is_some_and(|r| r.table(church).is_some());
        if noticed {
            (self.state.progress.piety).insert(church, score.unwrap_or(Piety::new(0)));
        }
        self.player_mut().rare_mut().faith = Some(church);
    }
}

/// The face `faith`'s words are said in: its own, else its side's (holy good, dark evil).
pub(super) fn own_face(content: &Content, faith: FaithId) -> Option<Face> {
    let def = content.faith(faith);
    def.face
        .or_else(|| content.altar_face(&Altar::of(def.side?)))
}
