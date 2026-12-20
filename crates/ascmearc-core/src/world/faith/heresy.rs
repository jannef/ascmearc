//! Heresy (`docs/dev/character.md` "Faiths, altars, and the rite"; the design `docs/design/prayer-streamlined.md` §2.4):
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
//!    altar's church takes them in, if the altar is named for one and their race may hold it
//!    ([`Content::faiths_open`]: the race's faiths; no class plays a part): their faith is
//!    that church's from now on (its `taken` line), and their score with it is what it was (0
//!    for a god they never served; `convert.rs`). The old god's score stays where it ended.
//! 6. Otherwise the altar's `stranger` line (its church's, else its face's).
//!
//! Nothing is mended and no price is taken beyond the regard. The only draws are the wrath's.

use super::convert::{own_face, takes_in};
use super::wrath::Trigger;
use crate::action::Event;
use crate::content::{ActionKind, Altar, FaithId, OutcomeTier};
use crate::world::character::alignment::Deed;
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
            self.raise_strain(rules.heresy_strain);
        }
        if let Some(deed) = Deed::prayed(altar.side) {
            self.player_did(deed);
        }
        if let Some(face) = own_face(&content, faith) {
            let line = self.prayer_line(Some(faith), face, "heresy");
            self.divine_wrath(Trigger::Heresy, line, OutcomeTier::Minor, events);
        }
        if self.state.death.is_some() || self.state.player().hp <= 0 {
            return spent;
        }
        let who = (self.state.character.as_ref(), self.state.player());
        match takes_in(&content, who, &altar).filter(|_| self.piety_score(faith) <= 0) {
            Some(church) => self.convert(church, &altar),
            None => {
                if let Some(face) = content.altar_face(&altar) {
                    self.say(self.prayer_line(altar.faith, face, "stranger"));
                }
            }
        }
        spent
    }
}
