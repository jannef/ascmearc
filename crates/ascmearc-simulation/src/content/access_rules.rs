//! Content's accessors for the rules files: the numbers of one system each.

use super::{Content, HungerDef, MiningRules, OutcomeTable, RequiredIds, TagDrops};

impl Content {
    /// The plural of `word` by the plural dictionary
    /// ([`Plurals::plural`](crate::lang::en::Plurals::plural)): "wolves", "goblins".
    pub fn plural(&self, word: &str) -> String {
        self.plurals.plural(word)
    }

    /// The ids the engine names in code (`content/required.rs`), resolved at load.
    pub fn ids(&self) -> &RequiredIds {
        &self.ids
    }

    /// What a wall a miner digs through gives (`data/mining.toml`).
    pub fn mining(&self) -> &MiningRules {
        &self.mining
    }

    /// The divine wrath table (`data/outcomes/divine_wrath.toml`): the one source of divine
    /// punishment (`world/faith/wrath.rs`); `None` without it.
    pub fn divine_wrath(&self) -> Option<&OutcomeTable> {
        self.outcomes.get(super::DIVINE_WRATH)
    }

    /// Material drops by creature tag (`data/drops/`), in path order; a creature type's own
    /// resolved rows are [`CreatureDef::drops`](super::CreatureDef::drops).
    pub fn tag_drops(&self) -> &[TagDrops] {
        &self.drops
    }

    /// How the player hungers, `data/hunger.toml`.
    pub fn hunger(&self) -> &HungerDef {
        &self.hunger
    }
}
