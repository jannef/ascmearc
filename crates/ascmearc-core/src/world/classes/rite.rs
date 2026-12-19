//! The rite (`docs/dev/character.md` "Faiths, altars, and the rite"; the design `docs/design/faithless-priest-paladin.md`
//! §1, the ground half from `docs/design/defile.md`, the spells from
//! `docs/design/class-priest-paladin.md` §7): one rite with two names, **Consecrate**
//! (`consecrate.rs`) and **Defile** (`defile.rs`), each the other's mirror, and each a spell
//! (`data/spells/consecrate.toml`, `defile.toml`: `effect = { rite = ... }`), cast through the
//! one cast path (`world/magic/cast.rs`), from a class row, a scroll, or a grimoire. What the two
//! share lives here: the side its caster must lean to ([`crate::content::SpellRite::side`],
//! [`crate::world::Actor::leans`]), the refusals before the mana, the altars they make old, and
//! the deed. Its time is the spell's casts.
//!
//! **The refusals**, each said and free, before the mana: a caster who does not lean to its side
//! (exactly 0 leans neither way), then nothing for it to do where they stand.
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
use crate::alignment::Alignment;
use crate::content::{Altar, AltarKindId, Content};
use crate::geom::{Dir, Pos};
use crate::lang::{MessageId, Msg};
use crate::msg;
use crate::perception::PerceptionView;
use crate::world::magic::cast::Cast;
use crate::world::{Deed, LevelState, World};

/// Which rite: Consecrate or Defile (a spell's `rite`).
pub(crate) use crate::content::SpellRite as Rite;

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
    /// The altar a rite would make old for the player, on or beside them ([`altar_for`]).
    pub(super) fn rite_altar(&self) -> Option<Pos> {
        altar_for(self.state.current(), &self.content, self.player_pos())
    }

    /// A spell with a `rite` (Consecrate, Defile): refused, said and free, for a caster who does
    /// not lean to its side or where there is nothing for it; else paid, and the rite is done
    /// (module docs). Whether it went off.
    pub(in crate::world) fn cast_rite(&mut self, cast: &Cast<'_>) -> bool {
        let Some(rite) = cast.def.effect.rite else {
            return false;
        };
        if !self.state.player().leans(rite.side()) {
            let spell = self.content.spell_phrase(cast.def);
            self.say(Msg::new(msg::classes::RITE_OFF_ITS_SIDE).role("spell", spell));
            return false;
        }
        let has_work = match rite {
            Rite::Consecrate => self.may_consecrate(),
            Rite::Defile => self.rite_altar().is_some() || self.cursable().is_some(),
        };
        if !has_work {
            self.say(rite.nothing());
            return false;
        }
        if !self.pay_cast(cast) {
            return true;
        }
        self.say_cast_message(cast.def);
        match rite {
            Rite::Consecrate => self.consecrated(),
            Rite::Defile => self.defiled(),
        }
        self.spell_landed(cast, self.state.player, true);
        true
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
            Ability::Spell(spell) => match self.content.spell(spell).effect.rite {
                Some(rite) => rite,
                None => return false,
            },
            _ => return false,
        };
        let (content, level, here) = (self.content, self.level, self.player.pos);
        // The record where the player stands: on the walk the town's chunk or its outskirts.
        if content.town_at(&level.record_at(here).id).is_none() {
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
