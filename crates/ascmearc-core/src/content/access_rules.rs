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

    /// The numbers of encounters (`data/encounters.toml`).
    pub fn encounters(&self) -> &EncounterRules {
        &self.encounters
    }

    /// The numbers of searching for hidden features (`data/rules/search.toml`).
    pub fn search(&self) -> &SearchRules {
        &self.search
    }

    /// The rules of stealing that live in data (`data/rules/steal.toml`).
    pub fn steal(&self) -> &StealRules {
        &self.steal
    }

    /// The rules of surprise that live in data (`data/surprise.toml`).
    pub fn surprise(&self) -> &SurpriseRules {
        &self.surprise
    }

    /// How arrows and bolts are made (`data/fletch.toml`).
    pub fn fletch(&self) -> &FletchRules {
        &self.fletch
    }

    /// The numbers of salvaging an item for its materials (`data/rules/salvage.toml`).
    pub fn salvage(&self) -> &SalvageRules {
        &self.salvage
    }

    /// The numbers of mending in the field and of the field forge (`data/rules/mend.toml`).
    pub fn mend(&self) -> &MendRules {
        &self.mend
    }

    /// The seals' marks and terrains (`data/seals.toml`).
    pub fn seals(&self) -> &SealRules {
        &self.seals
    }

    /// The traps one trained in Disable device rigs (`data/rigs.toml`).
    pub fn rigs(&self) -> &RigRules {
        &self.rigs
    }

    /// What foraging in the wild gives (`data/forage.toml`).
    pub fn forage(&self) -> &ForageRules {
        &self.forage
    }

    /// The lands of the local areas: each land's generator and numbers (`data/lands.toml`).
    pub fn lands(&self) -> &Lands {
        &self.lands
    }

    /// What the glowing fungus gives a gatherer (Herbalism; `data/herbs.toml`).
    pub fn herbs(&self) -> &HerbRules {
        &self.herbs
    }

    /// What a wall a miner digs through gives (`data/mining.toml`).
    pub fn mining(&self) -> &MiningRules {
        &self.mining
    }

    /// The penalties of shots by distance (`data/ranged.toml`).
    pub fn ranged(&self) -> &RangedRules {
        &self.ranged
    }

    /// The numbers of feinting (Bluff; `data/rules/feint.toml`).
    pub fn feint(&self) -> &FeintRules {
        &self.feint
    }

    /// The numbers of smoking a pipe (`data/rules/pipe.toml`).
    pub fn pipe(&self) -> &super::PipeRules {
        &self.pipe
    }

    /// The numbers of involuntary rage (`data/rules/rage.toml`).
    pub fn rage_rules(&self) -> &super::RageRules {
        &self.rage
    }

    /// Fire on the ground (`data/rules/fire.toml`).
    pub fn fire(&self) -> &FireRules {
        &self.fire
    }

    /// How much blood a big hit and a kill spill (`data/rules/blood.toml`).
    pub fn blood(&self) -> &BloodRules {
        &self.blood
    }

    /// How much char fire leaves where it burns (`data/rules/char.toml`).
    pub fn scorch(&self) -> &CharRules {
        &self.scorch
    }

    /// What an aristocrat's stipend grows by (Stipend; `data/rules/stipend.toml`).
    pub fn stipend(&self) -> &StipendRules {
        &self.stipend
    }

    /// What investing pays and costs (`data/rules/invest.toml`).
    pub fn invest(&self) -> &InvestRules {
        &self.invest
    }

    /// What a craftsperson's patron pays (Patron; `data/rules/patron.toml`).
    pub fn patron(&self) -> &PatronRules {
        &self.patron
    }

    /// What magic adds to an item's worth (`data/rules/magic_worth.toml`).
    pub fn magic_worth(&self) -> &MagicWorth {
        &self.magic_worth
    }

    /// How shops restock as the player gains levels (`data/rules/restock.toml`).
    pub fn restock(&self) -> &RestockRules {
        &self.restock
    }

    /// The songs, Music's uses (`data/rules/songs.toml`; `content/song.rs`).
    pub fn songs(&self) -> &super::Songs {
        &self.songs
    }

    /// The numbers of intimidating (Intimidate; `data/rules/intimidate.toml`).
    pub fn intimidate(&self) -> &IntimidateRules {
        &self.intimidate
    }

    /// The numbers of marking (Survival's Mark; `data/rules/mark.toml`).
    pub fn mark(&self) -> &MarkingRules {
        &self.mark
    }

    /// The two laws (`data/rules/laws.toml`).
    pub fn laws(&self) -> &LawRules {
        &self.laws
    }

    /// The ratfolk craving (`data/rules/craving.toml`).
    pub fn craving(&self) -> &CravingRules {
        &self.craving
    }

    /// The dwarves' oath table (`data/rules/oaths.toml`).
    pub fn oaths(&self) -> &OathRules {
        &self.oaths
    }

    /// What area spells do to the items lying in them (`data/ruin.toml`).
    pub fn ruin(&self) -> &RuinRules {
        &self.ruin
    }

    /// The numbers of swimming in deep water (Swim; `data/rules/swim.toml`).
    pub fn swim(&self) -> &SwimRules {
        &self.swim
    }

    /// The webs' catch and burning (`data/rules/webs.toml`).
    pub fn webs(&self) -> &WebRules {
        &self.webs
    }

    /// The priest's prayer (`data/prayer.toml`).
    pub fn prayer(&self) -> &PrayerRules {
        &self.prayer
    }

    /// The divine wrath table (`data/outcomes/divine_wrath.toml`): the one source of divine
    /// punishment (`world/faith/wrath.rs`); `None` without it.
    pub fn divine_wrath(&self) -> Option<&OutcomeTable> {
        self.outcomes.get(super::DIVINE_WRATH)
    }

    /// The constants of the ally core (`data/allies.toml`).
    pub fn allies(&self) -> &AllyRules {
        &self.allies
    }

    /// The animal companion's data (`data/companions.toml`).
    pub fn companions(&self) -> &CompanionRules {
        &self.companions
    }

    /// The familiar's data (`data/familiars.toml`).
    pub fn familiars(&self) -> &FamiliarRules {
        &self.familiars
    }

    /// The rules of stat training (`data/stats.toml`).
    pub fn stat_training(&self) -> &StatTraining {
        &self.stat_training
    }

    /// The tuning numbers of rules without a data file of their own (`data/rules/tuning.toml`,
    /// #1541).
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// The numbers of working an item at an anvil (`data/rules/temper.toml`).
    pub fn temper(&self) -> &TemperRules {
        &self.temper
    }

    /// Material drops by creature tag (`data/drops/`), in path order; a creature type's own
    /// resolved rows are [`CreatureDef::drops`].
    pub fn tag_drops(&self) -> &[TagDrops] {
        &self.drops
    }

    /// The condition creature gear spawns in (`data/gear_condition.toml`).
    pub fn gear_condition(&self) -> &GearConditions {
        &self.gear_condition
    }

    /// The loot sources (`data/loot_sources.toml`).
    pub fn loot_sources(&self) -> &super::LootSources {
        &self.loot_sources
    }

    /// The purse table (`data/purses.toml`).
    pub fn purses(&self) -> &super::Purses {
        &self.purses
    }

    /// How the player hungers, `data/hunger.toml`.
    pub fn hunger(&self) -> &HungerDef {
        &self.hunger
    }
}
