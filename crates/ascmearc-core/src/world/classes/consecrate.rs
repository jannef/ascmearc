//! Consecrate (#408): the priest's and the
//! paladin's class active, `use:consecrate`. Standing inside an unholy special room
//! ([`crate::content::RoomEffectDef::unholy`]: a cursed, a draining, or a haunted room), or anywhere on a
//! level an unholy effect covers whole, the player spends the ability's mana and prays for its
//! time ([`World::keep_at`], the rest's loop: anything that would stop a rest stops it, and an
//! interrupted prayer lifts nothing, its mana and time spent). Done, the room becomes a plain
//! room for good (it leaves the level's special rooms), or the whole level's effect is gone; the
//! risings that no longer lie under a curse are dropped, and it is a [`Deed::Consecrated`].
//!
//! Its second target (`docs/design/prayer.md` §8.1): an **old or a spent altar** on or beside
//! the player (the one they stand on, else the first around them in [`Dir::ALL`] order, as Pray
//! finds an altar). Done, the altar is the player's faith's, of its side, its terrain the living
//! altar and its glow the faith's (else its new kind's): the gamble is gone there for good, and
//! it is a deed by the hallowed side ([`Deed::dedicated`]: `dedicated_holy`, not the room's
//! [`Deed::Consecrated`]). It is the hallowed side's rite only (the owner): a priest of a
//! wicked or an unaligned faith, or of none, takes no altar by it (the wicked's own rite,
//! Defile, is a later one, and will be `dedicated_dark`). A hallowed or an unhallowed altar is
//! never taken. Where both an unholy place and such an altar are, the place is lifted first,
//! the altar on the next use.
//!
//! Anywhere else it is refused with no time spent; a player outside the bands its `alignment`
//! names prays unanswered (`World::unanswered`). Nothing here draws at random.

use crate::action::Event;
use crate::alignment::Alignment;
use crate::content::{ActionKind, Altar, ClassActive};
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::time::GameTime;
use crate::world::{Deed, Spent, World, turn::rest::Ended};

/// What a consecration lifts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hallow {
    /// The special room at this index of the level's rooms.
    Room(usize),
    /// The effect that covers the whole level.
    Level,
    /// The old or spent altar at this cell, and the record it takes: the player's faith's.
    Altar(Pos, Altar),
}

impl World {
    /// What Consecrate would lift where the player stands: the unholy room they stand in, else
    /// the level's unholy effect, else an old or spent altar to re-dedicate.
    fn hallowable(&self) -> Option<Hallow> {
        self.unholy_here()
            .or_else(|| self.rededicable().map(|(p, altar)| Hallow::Altar(p, altar)))
    }

    /// The unholy room the player stands in, else the level's unholy effect.
    fn unholy_here(&self) -> Option<Hallow> {
        let (level, here) = (self.state.current(), self.player_pos());
        let unholy = |id| self.content.room_effect(id).unholy;
        if let Some(i) = (level.rooms.iter()).position(|r| r.contains(here) && unholy(r.effect)) {
            return Some(Hallow::Room(i));
        }
        level
            .pervading
            .filter(|&id| unholy(id))
            .map(|_| Hallow::Level)
    }

    /// The old or spent altar Consecrate would give the player's faith, on or beside them, with
    /// the record it would take; `None` without a hallowed faith, or with no such altar (a
    /// living hallowed or unhallowed altar is never one, nor an altar without a record but a
    /// spent one).
    fn rededicable(&self) -> Option<(Pos, Altar)> {
        let faith = self.state.player().faith?;
        // The hallowed side's rite only: a wicked or an unaligned faith takes no altar by it
        // (the wicked's own rite, Defile, is a later one).
        self.content
            .faith(faith)
            .side
            .filter(|&s| s == Alignment::Good)?;
        let mine = Altar {
            side: Alignment::Good,
            faith: Some(faith),
            home: false,
        };
        let (level, here, altars) = (
            self.state.current(),
            self.player_pos(),
            self.content.altars(),
        );
        let takes = |p: Pos| {
            let terrain = level.terrain_at(p);
            let record = level.altar_at(p);
            match terrain {
                t if t.is_some() && t == altars.spent => true,
                t if t.is_some() && t == altars.terrain => {
                    record.is_some_and(|a| a.side == Alignment::Neutral && *a != mine)
                }
                _ => false,
            }
        };
        (std::iter::once(here).chain(Dir::ALL.iter().map(|&d| here.step(d))))
            .find(|&p| takes(p))
            .map(|p| (p, mine))
    }

    /// `use:consecrate`: the player begins to pray, its mana spent, or is refused with no time
    /// where there is nothing unholy.
    pub(super) fn begin_consecrate(&mut self) -> Spent {
        let Some(consecrate) = self
            .state
            .player()
            .talent_mods(&self.content)
            .faith
            .consecrate
        else {
            return Spent::Nothing;
        };
        if self.hallowable().is_none() {
            self.say(msg::classes::NOTHING_TO_CONSECRATE);
            return Spent::Nothing;
        }
        if !self.answered(ClassActive::Consecrate) {
            return self.unanswered(ClassActive::Consecrate);
        }
        let player = self.state.player;
        if !self.spend_mana(player, consecrate.mana) {
            self.say(msg::classes::TOO_LITTLE_MANA);
            return Spent::Nothing;
        }
        self.say(msg::classes::KNEEL_TO_CONSECRATE);
        Spent::Consecrate(self.state.time + consecrate.time)
    }

    /// Prays turn after turn until `until`, unless something interrupts (module docs); then the
    /// place is consecrated.
    pub(in crate::world) fn consecrate(&mut self, until: GameTime, events: &mut Vec<Event>) {
        let wait = self.price_of(self.state.player, ActionKind::Wait);
        let ended = self.keep_at(
            events,
            |w| w.state.time < until,
            |w, _| wait.min(w.price_until(until)),
        );
        match ended {
            Ended::Died => {}
            _ if self.state.time >= until => self.consecrated(),
            Ended::Came(came) => {
                let came = self.came_msg(came);
                self.say(Msg::new(msg::classes::STOP_PRAYER_CAME).role("came", came));
            }
            Ended::Said | Ended::Done => self.say(msg::classes::STOP_YOUR_PRAYER),
        }
    }

    /// The prayer is done: what is unholy here is lifted for good.
    fn consecrated(&mut self) {
        let Some(hallow) = self.hallowable() else {
            self.say(msg::classes::NOTHING_TO_CONSECRATE);
            return;
        };
        if let Hallow::Altar(p, altar) = hallow {
            self.rededicate(p, altar);
            return;
        }
        let content = self.content.clone();
        let level = self.state.current_mut();
        let text = match hallow {
            Hallow::Room(i) => {
                level.rooms.remove(i);
                msg::classes::ROOM_CONSECRATED
            }
            _ => {
                level.pervading = None;
                msg::classes::LEVEL_CONSECRATED
            }
        };
        // The dead no longer under a curse lie still.
        let kept = (level.risings.iter())
            .filter(|r| level.effects_at(&content, r.pos).rise().is_some())
            .copied()
            .collect();
        level.risings = kept;
        self.say(text);
        self.player_did(Deed::Consecrated);
    }

    /// The altar at `p` becomes `altar`, the player's faith's: the living altar, glowing as its
    /// church (else as its kind), the gamble gone there for good.
    fn rededicate(&mut self, p: Pos, altar: Altar) {
        let content = self.content.clone();
        let level = self.state.current_mut();
        level.altars.insert(p, altar);
        match content.altar_glow(&altar) {
            Some(glow) => level.lights.insert(p, glow),
            None => level.lights.remove(&p),
        };
        if let Some(terrain) = content.altars().terrain {
            self.set_terrain(p, terrain);
        }
        if let Some(faith) = altar.faith {
            let text = Msg::new(msg::classes::ALTAR_CONSECRATED)
                .role("faith", content.faith_phrase(faith));
            self.say(text);
        }
        if let Some(deed) = Deed::dedicated(altar.side) {
            self.player_did(deed);
        }
    }
}
