//! The rite (`docs/dev/faith.md` "The rite"; the design `docs/design/defile.md`): one rite with
//! two names, **Consecrate** a goodly faith's (`consecrate.rs`) and **Defile** a wicked one's
//! (`defile.rs`), each the other's mirror. What the two share lives here: who holds which (a
//! talent's `side`, [`Actor::faith_side`]), the gate, the altars they take, and the minute's
//! work.
//!
//! **The gate** (the design §3): the rite is answered only while the player's god holds them at
//! `[rite] standing` or better (`data/prayer.toml`; Heard, piety 0 or more). Below it, or with no
//! faith, it is used and does nothing: the faith's `unheard` words, a cast's time, no mana. No
//! alignment bars it.
//!
//! **The altars** (§5, the free rows): the altar on the player's cell, else the first beside them
//! in [`Dir::ALL`] order, that the rite can take:
//! - a **spent** one, whatever it was: woken, the player's church's, a deed for the side;
//! - an **old** one (unaligned) that still answers: taken the same way (the wrath roll it will
//!   cost is a later slice, R2);
//! - a living one **of the player's side** that is not their church's (another church's, an
//!   unnamed one, a home altar): it becomes theirs, free, with no deed; a home altar keeps its
//!   mark.
//!
//! Never the player's own church's altar, nor one of the other side (R2's attempt). Taken, the
//! record is the player's church's, on their side, the cell the living altar, its light the
//! faith's glow. Nothing here draws at random.

use crate::action::Event;
use crate::alignment::Alignment;
use crate::content::{ActionKind, Altar, Content, Standing, data_line};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::talent::Rite as Cost;
use crate::time::GameTime;
use crate::world::{Actor, Deed, Spent, World, turn::rest::Ended};

/// Which rite: Consecrate or Defile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) enum Rite {
    Consecrate,
    Defile,
}

impl Rite {
    /// The side whose faiths work it.
    fn side(self) -> Alignment {
        match self {
            Rite::Consecrate => Alignment::Good,
            Rite::Defile => Alignment::Evil,
        }
    }

    /// The line said where there is nothing for it.
    pub(super) fn nothing(self) -> MessageId {
        match self {
            Rite::Consecrate => msg::classes::NOTHING_TO_CONSECRATE,
            Rite::Defile => msg::classes::NOTHING_TO_DEFILE,
        }
    }
}

/// An altar a rite takes: where, the record it becomes, and whether it is a deed (not for a
/// flip within the side: the god already had it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Taking {
    pub(super) at: Pos,
    pub(super) altar: Altar,
    pub(super) deed: bool,
}

impl Actor {
    /// The side of its faith: `None` without one, or for a faith of no side.
    pub(crate) fn faith_side(&self, content: &Content) -> Option<Alignment> {
        self.faith.and_then(|f| content.faith(f).side)
    }
}

impl World {
    /// The rite's cost, if the player holds it.
    fn rite_cost(&self, rite: Rite) -> Option<Cost> {
        let mods = self.state.player().talent_mods(&self.content);
        match rite {
            Rite::Consecrate => mods.faith.consecrate,
            Rite::Defile => mods.faith.defile,
        }
    }

    /// Whether the player's god answers the rite now: they have a faith, and it holds them at
    /// `[rite] standing` or better (module docs).
    fn rite_heard(&self) -> bool {
        let Some(faith) = self.state.player().faith else {
            return false;
        };
        let least = (self.content.prayer()).map_or(Standing::Heard, |r| r.rite.standing);
        self.standing(faith).at_least(least)
    }

    /// The rite used unheard: the faith's `unheard` words (its own, else its face's), a cast's
    /// time, nothing spent.
    fn rite_unheard(&mut self) -> Spent {
        let me = self.state.player();
        let text = match (me.faith, me.prayer_face(&self.content)) {
            (Some(faith), Some(face)) => {
                let def = self.content.faith(faith);
                data_line::said(match def.words.get("unheard") {
                    Some(_) => data_line::faith_words(&def.id, "unheard"),
                    None => data_line::prayer_words(face, "unheard"),
                })
            }
            _ => msg::classes::UNANSWERED_PRAYER.into(),
        };
        self.say(text);
        Spent::Turn(self.price_of(self.state.player, ActionKind::Cast))
    }

    /// The altar `rite` would take for the player, on or beside them (module docs); `None`
    /// without a faith of the rite's side, or with no such altar.
    pub(super) fn rite_altar(&self, rite: Rite) -> Option<Taking> {
        let faith = self.state.player().faith?;
        let side = rite.side();
        if self.content.faith(faith).side != Some(side) {
            return None;
        }
        let mine = Altar {
            side,
            faith: Some(faith),
            home: false,
        };
        let (level, here, altars) = (
            self.state.current(),
            self.player_pos(),
            self.content.altars(),
        );
        let take = |at: Pos| -> Option<Taking> {
            let terrain = level.terrain_at(at);
            let deed = |altar| Taking {
                at,
                altar,
                deed: true,
            };
            if terrain.is_some() && terrain == altars.spent {
                return Some(deed(mine));
            }
            if terrain.is_none() || terrain != altars.terrain {
                return None;
            }
            let record = *level.altar_at(at)?;
            match record.side {
                Alignment::Neutral => Some(deed(mine)),
                s if s == side && record.faith != Some(faith) => Some(Taking {
                    at,
                    altar: Altar {
                        home: record.home,
                        ..mine
                    },
                    deed: false,
                }),
                _ => None,
            }
        };
        (std::iter::once(here).chain(Dir::ALL.iter().map(|&d| here.step(d)))).find_map(take)
    }

    /// `use:consecrate`, `use:defile`: the player begins the rite, its mana spent; refused with
    /// no time where there is nothing for it (`has_work`), unheard below the gate.
    pub(super) fn begin_rite(&mut self, rite: Rite, has_work: bool) -> Spent {
        let Some(cost) = self.rite_cost(rite) else {
            return Spent::Nothing;
        };
        if !has_work {
            self.say(rite.nothing());
            return Spent::Nothing;
        }
        if !self.rite_heard() {
            return self.rite_unheard();
        }
        let player = self.state.player;
        if !self.spend_mana(player, cost.mana) {
            self.say(msg::classes::TOO_LITTLE_MANA);
            return Spent::Nothing;
        }
        self.say(match rite {
            Rite::Consecrate => msg::classes::KNEEL_TO_CONSECRATE,
            Rite::Defile => msg::classes::BEGIN_TO_DEFILE,
        });
        Spent::Rite(rite, self.state.time + cost.time)
    }

    /// Works the rite turn after turn until `until`, unless something interrupts (anything that
    /// would stop a rest: the mana and the time are spent, nothing is done); then it is done.
    pub(in crate::world) fn work_rite(
        &mut self,
        rite: Rite,
        until: GameTime,
        events: &mut Vec<Event>,
    ) {
        let wait = self.price_of(self.state.player, ActionKind::Wait);
        let ended = self.keep_at(
            events,
            |w| w.state.time < until,
            |w, _| wait.min(w.price_until(until)),
        );
        let (came, stopped) = match rite {
            Rite::Consecrate => (
                msg::classes::STOP_PRAYER_CAME,
                msg::classes::STOP_YOUR_PRAYER,
            ),
            Rite::Defile => (msg::classes::STOP_RITE_CAME, msg::classes::STOP_THE_RITE),
        };
        match ended {
            Ended::Died => {}
            _ if self.state.time >= until => {
                match rite {
                    Rite::Consecrate => self.consecrated(),
                    Rite::Defile => self.defiled(),
                }
                // The rite's last turn was perceived before the altar changed: seen again, its
                // new light shows now, not a turn later.
                self.perceive(events);
            }
            Ended::Came(who) => {
                let who = self.came_msg(who);
                self.say(Msg::new(came).role("came", who));
            }
            Ended::Said | Ended::Done => self.say(stopped),
        }
    }

    /// The altar `taking` names becomes the player's church's: the living altar, glowing as its
    /// church (else as its kind), the gamble gone there for good; a deed for its side unless it
    /// was a flip within the side.
    pub(super) fn take_altar(&mut self, rite: Rite, taking: Taking) {
        let Taking { at, altar, deed } = taking;
        let content = self.content.clone();
        let level = self.state.current_mut();
        level.altars.insert(at, altar);
        match content.altar_glow(&altar) {
            Some(glow) => level.lights.insert(at, glow),
            None => level.lights.remove(&at),
        };
        if let Some(terrain) = content.altars().terrain {
            self.set_terrain(at, terrain);
        }
        if let Some(faith) = altar.faith {
            let line = match rite {
                Rite::Consecrate => msg::classes::ALTAR_CONSECRATED,
                Rite::Defile => msg::classes::ALTAR_DEFILED,
            };
            self.say(Msg::new(line).role("faith", content.faith_phrase(faith)));
        }
        if let Some(deed) = deed.then(|| Deed::dedicated(altar.side)).flatten() {
            self.player_did(deed);
        }
    }
}
