//! The rite (`docs/dev/faith.md` "The rite"; the design `docs/design/faithless-priest-paladin.md`
//! §1, the ground half from `docs/design/defile.md`): one rite with two names, **Consecrate**
//! (`consecrate.rs`) and **Defile** (`defile.rs`), each the other's mirror. What the two share
//! lives here: who holds which (a talent's `side`, the sign of their alignment:
//! [`crate::world::Actor::leans`]), the altars they make old, the deed, and the minute's work.
//!
//! **The altar half** makes an altar faithless: the altar on the player's cell, else the first
//! beside them in [`Dir::ALL`] order, that is a living one of any faith ([`altar_for`]:
//! hallowed, unhallowed, crude, a home altar, the player's own church's). An old altar and a
//! spent one have no work for it: a spent one made old would offer the dead gods' gamble again,
//! and loot sources deplete. It becomes an old altar (no faith, its home mark gone): the living altar terrain,
//! the old altar's glow. It serves no god, so no faith or standing is asked, nothing is drawn,
//! and no wrath falls. On a town's level the town turns on the player
//! (`world/people/town_outrage.rs`), and the rite asks first
//! ([`PerceptionView::rite_turns_town`]).
//!
//! **The deed**: every use, ground or altar, is [`Deed::Consecrated`] (Consecrate) or
//! [`Deed::Desecrated`] (Defile). Nothing here draws at random.

use crate::ability::Ability;
use crate::action::Event;
use crate::alignment::Alignment;
use crate::content::{ActionKind, Altar, AltarKindId, ClassActive, Content};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::perception::PerceptionView;
use crate::talent::Rite as Cost;
use crate::time::GameTime;
use crate::world::{Deed, LevelState, Spent, World, turn::rest::Ended};

/// Which rite: Consecrate or Defile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rite {
    Consecrate,
    Defile,
}

impl Rite {
    /// The line said where there is nothing for it.
    pub(super) fn nothing(self) -> MessageId {
        match self {
            Rite::Consecrate => msg::classes::NOTHING_TO_CONSECRATE,
            Rite::Defile => msg::classes::NOTHING_TO_DEFILE,
        }
    }

    /// The deed every use of it is.
    pub(super) fn deed(self) -> Deed {
        match self {
            Rite::Consecrate => Deed::Consecrated,
            Rite::Defile => Deed::Desecrated,
        }
    }
}

/// The altar a rite would make old for a player at `here` on `level`, on their cell or beside
/// them (module docs); `None` with no such altar.
pub(crate) fn altar_for(level: &LevelState, content: &Content, here: Pos) -> Option<Pos> {
    let altars = content.altars();
    let takes = |at: Pos| {
        let terrain = level.terrain_at(at);
        terrain.is_some()
            && terrain == altars.terrain
            && (level.altar_at(at)).is_some_and(|a| a.kind() != AltarKindId::Old)
    };
    (std::iter::once(here).chain(Dir::ALL.iter().map(|&d| here.step(d)))).find(|&at| takes(at))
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

    /// The altar a rite would make old for the player, on or beside them ([`altar_for`]).
    pub(super) fn rite_altar(&self) -> Option<Pos> {
        altar_for(self.state.current(), &self.content, self.player_pos())
    }

    /// `use:consecrate`, `use:defile`: the player begins the rite, its mana spent; refused with
    /// no time where there is nothing for it (`has_work`).
    pub(super) fn begin_rite(&mut self, rite: Rite, has_work: bool) -> Spent {
        let Some(cost) = self.rite_cost(rite) else {
            return Spent::Nothing;
        };
        if !has_work {
            self.say(rite.nothing());
            return Spent::Nothing;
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
            // The rite's last turn was perceived before the altar changed: its end is perceived
            // on its own, so the new light shows now, not a turn later, and the last turn's
            // messages are not said again.
            _ if self.state.time >= until => self.end_seen(events, |w, _| match rite {
                Rite::Consecrate => w.consecrated(),
                Rite::Defile => w.defiled(),
            }),
            Ended::Came(who) => {
                let who = self.came_msg(who);
                self.say(Msg::new(came).role("came", who));
            }
            Ended::Said | Ended::Done => self.say(stopped),
        }
    }

    /// The rite is done at the altar at `at`: it becomes an old altar (module docs), the rite's
    /// deed is done, and a town's level turns the town.
    pub(super) fn make_old(&mut self, rite: Rite, at: Pos) {
        let content = self.content.clone();
        let old = Altar::of(Alignment::Neutral);
        let level = self.state.current_mut();
        level.altars.insert(at, old);
        match content.altar_glow(&old) {
            Some(glow) => level.lights.insert(at, glow),
            None => level.lights.remove(&at),
        };
        if let Some(terrain) = content.altars().terrain {
            self.set_terrain(at, terrain);
        }
        self.say(msg::classes::ALTAR_MADE_OLD);
        self.player_did(rite.deed());
        self.outrage_town_here();
    }
}

impl PerceptionView<'_> {
    /// Whether using `ability` would turn a town, so that it asks first: a rite that would make
    /// an altar old, or Defile cursing the ground, on a town's level. Read where the rite will
    /// work: Consecrate on unholy ground lifts it, not the altar, and turns nobody.
    pub fn rite_turns_town(&self, ability: Ability) -> bool {
        let rite = match ability {
            Ability::Class(ClassActive::Consecrate) => Rite::Consecrate,
            Ability::Class(ClassActive::Defile) => Rite::Defile,
            _ => return false,
        };
        let (content, level, here) = (self.content, self.level, self.player.pos);
        if content.town_at(&level.record.id).is_none() {
            return false;
        }
        if rite == Rite::Consecrate && super::consecrate::lifts_ground(level, content, here) {
            return false;
        }
        altar_for(level, content, here).is_some()
            || (rite == Rite::Defile
                && super::defile_ground::curse_at(level, content, here).is_some())
    }
}
