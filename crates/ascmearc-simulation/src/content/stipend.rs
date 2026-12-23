//! The aristocrat's stipend (`assets/data/rules/stipend.toml`: Stipend):
//! what each level-up of a character with the Stipend class ability adds to what their
//! family holds for them, until their servant hands it over (`world/classes/stipend.rs`).
//!
//! Each level reached makes, by `loot.chance` percent, one loot roll at
//! the level as item level, with the stipend's own finder `loot.finder` (`{ rarity = 100 }`: the
//! magic and rare rarities twice as likely; [`crate::magic::finder::Finder`], whose `coins` and
//! `gems` scale the purse); what is rolled is kept when it is magic or better or of one of the
//! `loot.keep` item classes, and otherwise thrown away; and apart from it its `purse`, the one
//! shape of `data/purses.toml` (the purse table's `stipend` row, [`crate::wealth`]), for the same
//! finder: its gold, and now and then a loose gem, kept.

use super::{ItemClassDef, ItemClassId, Rarity, Ref};
use crate::magic::finder::Finder;
use crate::wealth::Purse;
use serde::Deserialize;

/// The stipend's rules that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StipendRules {
    /// What each level reached puts by after the loot roll: its coins.
    pub purse: Purse,
    /// The percent chance a level-up makes its loot roll at all.
    pub chance: u32,
    /// The finder of its loot roll and its purse (the rarities better than normal `rarity`
    /// percent more likely), Landed noble's added.
    pub finder: Finder,
    /// The item classes kept whatever their rarity (potions, scrolls, gems).
    pub keep: Vec<ItemClassId>,
}

impl StipendRules {
    /// Whether a find of `rarity` and `class` is kept: magic or better, or of a class kept
    /// whatever its rarity.
    pub fn keeps(&self, rarity: Rarity, class: ItemClassId) -> bool {
        rarity != Rarity::Normal || self.keep.contains(&class)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StipendFile {
    purse: Purse,
    loot: LootSpec,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LootSpec {
    chance: u32,
    #[serde(default)]
    finder: Finder,
    #[serde(default)]
    keep: Vec<Ref<ItemClassDef>>,
}

impl super::table::Rules for StipendRules {
    const PATH: &'static str = "data/rules/stipend.toml";
    type File = StipendFile;

    fn resolve(parsed: StipendFile, _: &super::Content) -> Result<Self, String> {
        (parsed.purse.check()).map_err(|m| format!("`purse`: {m}"))?;
        Ok(Self {
            purse: parsed.purse,
            chance: parsed.loot.chance.min(100),
            finder: parsed.loot.finder,
            keep: parsed.loot.keep.into_iter().map(Ref::id).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn a_find_is_kept_for_its_magic_or_its_class() {
        let (kept, other) = (ItemClassId(1), ItemClassId(2));
        let rules = StipendRules {
            keep: vec![kept],
            ..crate::test_support::builtin().stipend().clone()
        };
        for (rarity, class, keeps) in [
            (Rarity::Normal, kept, true),
            (Rarity::Normal, other, false),
            (Rarity::Magic, other, true),
        ] {
            assert_eq!(rules.keeps(rarity, class), keeps, "{rarity:?} {class:?}");
        }
    }

    #[test]
    fn an_unknown_class_is_refused() {
        let unknown = "unknown item class `nothing`";
        refused_rules::<StipendRules>(&[("\"potions\"", "\"nothing\"", unknown)]);
    }
}
