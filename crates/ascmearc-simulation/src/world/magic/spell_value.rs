//! How well a caster knows a spell: its **value** and training marks, the one
//! [`Trained`] every skill has, kept in [`Actor::spells`] beside the spell and saved. A spell is
//! learned at value 10 ([`LEARNED`], `learn.rs`), and grows as a skill grows: its marks
//! (`data/spells.toml` `cast_marks` for each own cast that goes off, `data/study.toml` `marks`
//! for each deepening made) set the die of its rolls, a level-up's (`advance:fireball`,
//! `world/character/skill_roll.rs`) or the free one a deepening gives, up to the skills'
//! [`MAX_VALUE`]. A spell a class (or a race) grants that was never trained is not there and is
//! at value 10, no marks.
//!
//! **Value 0 is forgotten** (a miscast's `forget`): [`Actor::forget_spell`] removes a
//! learned spell's entry, and writes value 0 for one the class grants, which no other value
//! could say; [`Actor::knows_spell`] and [`Actor::spell_value`] read it as not known, so it is
//! neither listed nor cast. It is learned again only from its grimoire, as any spell is
//! (`learn.rs`), at value 10. Value 0 never means a known spell: learning starts at 10 and a
//! miscast's `value_loss` stops at 10 (`forget.rs`).
//!
//! What the value gives is the spell's own `[spell.ranks]` table read as a curve over value
//! ([`crate::content::Ranks::at_value`]): [`Actor::value_mods`], one more source of
//! [`SpellMods`] joined in [`Actor::spell_mods`] for an own cast only. A scroll read or a wand
//! used casts at value 10 ([`crate::world::CastBy`]). A creature is made knowing its type's or its
//! calling's `spells` at value 10 ([`learned`]); they grow with its levels (`rise.rs`).

use crate::content::{Content, SpellData, SpellId, SpellMods};
use crate::skills::{MAX_VALUE, Trained};
use crate::world::Actor;
use std::collections::BTreeMap;

/// The value a spell is learned at, and a class's spell never trained is known at; the floor a
/// miscast's `value_loss` stops at.
pub(in crate::world) const LEARNED: u8 = 10;

/// `spells` known from the start: each as if just learned.
pub(in crate::world) fn learned(
    spells: impl Iterator<Item = SpellId>,
) -> BTreeMap<SpellId, Trained> {
    spells.map(|s| (s, Trained::at(LEARNED))).collect()
}

impl Actor {
    /// How well it knows `spell`: its value (10 to [`MAX_VALUE`]) and marks; `None` for a
    /// spell it does not know.
    pub fn spell_value(&self, content: &Content, spell: SpellId) -> Option<Trained> {
        match self.spells.get(&spell) {
            Some(t) if t.value == 0 => None,
            Some(&t) => Some(t),
            None => (self.knows_spell(content, spell)).then_some(Trained::at(LEARNED)),
        }
    }

    /// What its value in `spell` gives a cast of its own: the spell's table at its value;
    /// nothing at value 10, for a spell with no table, or for a spell it does not know.
    pub fn value_mods(&self, content: &Content, spell: &SpellData) -> SpellMods {
        if spell.ranks.is_empty() {
            return SpellMods::default();
        }
        let Some(trained) = content
            .spell_id(&spell.id)
            .and_then(|id| self.spell_value(content, id))
        else {
            return SpellMods::default();
        };
        spell.ranks.at_value(trained.value)
    }

    /// It knows `spell` as `trained` from now on (a learning at 10; marks, a roll, or a loss
    /// on a spell known), its value kept within 10 and [`MAX_VALUE`].
    pub(in crate::world) fn set_spell(&mut self, spell: SpellId, trained: Trained) {
        let most = u8::try_from(MAX_VALUE).unwrap_or(u8::MAX);
        let value = trained.value.clamp(LEARNED, most);
        self.spells.insert(spell, Trained { value, ..trained });
    }

    /// It forgets `spell` (module docs): a learned spell's entry goes, a class's spell is
    /// marked at value 0. Nothing for a spell it does not know.
    pub(super) fn forget_spell(&mut self, content: &Content, spell: SpellId) {
        if !self.knows_spell(content, spell) {
            return;
        }
        if self.talent_mods(content).magic.has_spell(spell) {
            self.spells.insert(spell, Trained::default());
        } else {
            self.spells.remove(&spell);
        }
    }
}
