//! Heresy (`docs/dev/faith.md` "Heresy"; the design `docs/design/prayer-streamlined.md` §2.4):
//! Pray at a living altar of the other side (a goodly faith's follower at an unhallowed altar, a
//! wicked one's at a hallowed altar). There is no question and no dialog: the prayer is the act.
//! Whatever the standing, and whether or not anything ails the player, it takes a cast's time
//! and then, in this order:
//!
//! 1. **The regard torn**: the score with the player's god falls by `piety.toml`'s `heresy`, but
//!    not below 0; a score at 0 or below is left where it is.
//! 2. **The strain** rises by `prayer.toml`'s `heresy_strain`.
//! 3. **The alignment deed** of a prayer at an altar of that side ([`Deed::prayed`]).
//! 4. **The god's wrath** (`wrath.rs`, [`Trigger::Heresy`], the forsaken god's `heresy` line),
//!    every time, its tier by the strain now.
//! 5. **Apostasy**: if the player lives and their score with their god is now 0 or below, the
//!    altar's church takes them in, if the altar is named for one and their race and class may
//!    hold it by the rules creation uses ([`Content::faiths_offered`]): their faith is that
//!    church's from now on (its `taken` line), and their score with it is what it was (0 for a
//!    god they never served). The old god's score stays where it ended.
//! 6. Otherwise the altar's `stranger` line (its church's, else its face's).
//!
//! Nothing is mended and no price is taken beyond the regard. The only draws are the wrath's.

use super::wrath::Trigger;
use crate::action::Event;
use crate::content::{ActionKind, Altar, Content, FaithId};
use crate::piety::Piety;
use crate::world::character::alignment::Deed;
use crate::world::faith::pray::Strain;
use crate::world::{Spent, World};

impl World {
    /// The player, of `faith`, prays at `altar`, of the other side (module docs).
    pub(super) fn heresy(
        &mut self,
        faith: FaithId,
        altar: Altar,
        events: &mut Vec<Event>,
    ) -> Spent {
        let content = self.content.clone();
        let spent = Spent::Turn(self.price_of(self.state.player, ActionKind::Cast));
        if let Some(rules) = content.piety() {
            let score = self.piety_score(faith);
            if score > 0 {
                self.pay_piety(faith, score.min(rules.heresy));
            }
        }
        if let Some(rules) = content.prayer() {
            let found = self.strain_now();
            self.state.progress.prayer = Some(Strain {
                value: found.saturating_add(rules.heresy_strain),
                at: self.state.time,
                pace: self.strain_pace(),
            });
        }
        if let Some(deed) = Deed::prayed(altar.side) {
            self.player_did(deed);
        }
        if let Some(face) = own_face(&content, faith) {
            let line = self.prayer_line(Some(faith), face, "heresy");
            self.divine_wrath(Trigger::Heresy, line, events);
        }
        if self.state.death.is_some() || self.state.player().hp <= 0 {
            return spent;
        }
        match self
            .church_taking_in(&altar)
            .filter(|_| self.piety_score(faith) <= 0)
        {
            Some(church) => self.convert(church),
            None => {
                if let Some(face) = content.altar_face(&altar) {
                    self.say(self.prayer_line(altar.faith, face, "stranger"));
                }
            }
        }
        spent
    }

    /// The church that would take the player in at `altar`: the one it is named for, if their
    /// race and class may hold it (creation's rules); `None` at an unnamed altar.
    fn church_taking_in(&self, altar: &Altar) -> Option<FaithId> {
        let church = altar.faith?;
        let character = self.state.character.as_ref()?;
        let race = self.content.race(&character.spec.race)?;
        let class = self.content.class(&character.spec.class)?;
        (self.content.faiths_offered(race, class))
            .contains(&church)
            .then_some(church)
    }

    /// The player's faith becomes `church` (apostasy): its score kept as it is (0 for a god they
    /// never served, never their class's start), its `taken` line said.
    fn convert(&mut self, church: FaithId) {
        let content = self.content.clone();
        let score = self.state.progress.piety.get(&church).copied();
        let noticed = (content.piety()).is_some_and(|r| r.table(church).is_some());
        if noticed {
            (self.state.progress.piety).insert(church, score.unwrap_or(Piety::new(0)));
        }
        self.player_mut().faith = Some(church);
        if let Some(face) = own_face(&content, church) {
            self.say(self.prayer_line(Some(church), face, "taken"));
        }
    }
}

/// The face `faith`'s words are said in: its own, else its side's (holy good, dark evil).
fn own_face(content: &Content, faith: FaithId) -> Option<crate::content::Face> {
    let def = content.faith(faith);
    def.face
        .or_else(|| content.altar_face(&Altar::of(def.side?)))
}
