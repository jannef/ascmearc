//! Content's accessors for the rules files: the numbers of one system each.

use super::{
    AllyRules, BloodRules, CharRules, CompanionRules, Content, CravingRules, EncounterRules,
    FamiliarRules, FeintRules, FireRules, FletchRules, ForageRules, GearConditions, HerbRules,
    HungerDef, IntimidateRules, InvestRules, Lands, LawRules, MagicWorth, MarkingRules, MendRules,
    MiningRules, OathRules, OutcomeTable, PatronRules, PrayerRules, RangedRules, RequiredIds,
    RestockRules, RigRules, RuinRules, SalvageRules, SealRules, SearchRules, StatTraining,
    StealRules, StipendRules, SurpriseRules, SwimRules, TagDrops, TemperRules, Tuning, WebRules,
};

impl Content {
    /// The plural of `word` by the plural dictionary ([`Plurals::plural`]): "wolves", "goblins".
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
    /// resolved rows are [`CreatureDef::drops`].
    pub fn tag_drops(&self) -> &[TagDrops] {
        &self.drops
    }

    /// How the player hungers, `data/hunger.toml`.
    pub fn hunger(&self) -> &HungerDef {
        &self.hunger
    }
}
