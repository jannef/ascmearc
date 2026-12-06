//! Content's accessors for the rules files: the numbers of one system each, most of them optional.

use super::{
    AllyRules, BloodRules, CharRules, CompanionRules, Content, CravingRules, EncounterRules,
    FamiliarRules, FeintRules, FireRules, FletchRules, ForageRules, GearConditions, HerbRules,
    HungerDef, IntimidateRules, InvestRules, Lands, LawRules, MagicWorth, MarkingRules, MendRules,
    MindEyesRules, MiningRules, OathRules, OutcomeTable, PatronRules, PrayerRules, RangedRules,
    RequiredIds, RestockRules, RigRules, RuinRules, SalvageRules, SealRules, SearchRules,
    SmiteRules, StatTraining, StealRules, StipendRules, SurpriseRules, SwimRules, TagDrops,
    TemperRules, Tuning, WebRules,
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

    /// The numbers of encounters (`data/encounters.toml`,
    /// else [`EncounterRules::default`]).
    pub fn encounters(&self) -> &EncounterRules {
        &self.encounters
    }

    /// The tags that take a mind or eyes away (`data/rules/mind_and_eyes.toml`, else none:
    /// [`Content::has_mind`], [`Content::has_eyes`]).
    pub fn mind_and_eyes(&self) -> &MindEyesRules {
        &self.mind_and_eyes
    }

    /// The numbers of searching for hidden features (`data/rules/search.toml`,
    /// else [`SearchRules::default`]).
    pub fn search(&self) -> &SearchRules {
        &self.search
    }

    /// The rules of stealing that live in data (`data/rules/steal.toml`);
    /// `None` without the file, when nobody steals.
    pub fn steal(&self) -> Option<&StealRules> {
        self.steal.as_ref()
    }

    /// The rules of surprise that live in data (`data/surprise.toml`); `None` without the file,
    /// when nothing is a sneak attack.
    pub fn surprise(&self) -> Option<&SurpriseRules> {
        self.surprise.as_ref()
    }

    /// The rules of smiting that live in data (`data/rules/smite.toml`); `None` without the file,
    /// when nothing is unholy.
    pub fn smite(&self) -> Option<&SmiteRules> {
        self.smite.as_ref()
    }

    /// How arrows and bolts are made (`data/fletch.toml`); `None` without the
    /// file, when nobody fletches.
    pub fn fletch(&self) -> Option<&FletchRules> {
        self.fletch.as_ref()
    }

    /// The numbers of salvaging an item for its materials (`data/rules/salvage.toml`); `None`
    /// without the file, when nobody salvages.
    pub fn salvage(&self) -> Option<&SalvageRules> {
        self.salvage.as_ref()
    }

    /// The numbers of mending in the field and of the field forge (`data/rules/mend.toml`);
    /// `None` without the file, when nobody does either.
    pub fn mend(&self) -> Option<&MendRules> {
        self.mend.as_ref()
    }

    /// The seals' marks and terrains (`data/seals.toml`); `None` without the file.
    pub fn seals(&self) -> Option<&SealRules> {
        self.seals.as_ref()
    }

    /// The traps one trained in Disable device rigs (`data/rigs.toml`); `None` without the file,
    /// when nobody rigs.
    pub fn rigs(&self) -> Option<&RigRules> {
        self.rigs.as_ref()
    }

    /// What foraging in the wild gives (`data/forage.toml`); `None` without
    /// the file, when nobody forages.
    pub fn forage(&self) -> Option<&ForageRules> {
        self.forage.as_ref()
    }

    /// The lands of the local areas: each land's generator and numbers (`data/lands.toml`, else
    /// [`Lands::default`]).
    pub fn lands(&self) -> &Lands {
        &self.lands
    }

    /// What the glowing fungus gives a gatherer (Herbalism; `data/herbs.toml`);
    /// `None` without the file, when nobody gathers.
    pub fn herbs(&self) -> Option<&HerbRules> {
        self.herbs.as_ref()
    }

    /// What a wall a miner digs through gives (`data/mining.toml`); `None`
    /// without the file, when nothing is mined.
    pub fn mining(&self) -> Option<&MiningRules> {
        self.mining.as_ref()
    }

    /// The penalties of shots by distance (`data/ranged.toml`); none
    /// without the file.
    pub fn ranged(&self) -> &RangedRules {
        &self.ranged
    }

    /// The numbers of feinting (Bluff; `data/rules/feint.toml`); `None` without
    /// the file, when nobody feints.
    pub fn feint(&self) -> Option<&FeintRules> {
        self.feint.as_ref()
    }

    /// The numbers of smoking a pipe (`data/rules/pipe.toml`); `None` without the file, when
    /// nobody smokes.
    pub fn pipe(&self) -> Option<&super::PipeRules> {
        self.pipe.as_ref()
    }

    /// The numbers of involuntary rage (`data/rules/rage.toml`); `None` without the file, when
    /// no hit provokes a rage.
    pub fn rage_rules(&self) -> Option<&super::RageRules> {
        self.rage.as_ref()
    }

    /// Fire on the ground (`data/rules/fire.toml`); `None` without the file, when nothing
    /// catches fire.
    pub fn fire(&self) -> Option<&FireRules> {
        self.fire.as_ref()
    }

    /// How much blood a big hit and a kill spill (`data/rules/blood.toml`); `None` without the
    /// file, when nothing bleeds.
    pub fn blood(&self) -> Option<&BloodRules> {
        self.blood.as_ref()
    }

    /// How much char fire leaves where it burns (`data/rules/char.toml`); `None` without the
    /// file, when nothing chars.
    pub fn scorch(&self) -> Option<&CharRules> {
        self.scorch.as_ref()
    }

    /// What an aristocrat's stipend grows by (Stipend;
    /// `data/rules/stipend.toml`); `None` without the file, when it never grows.
    pub fn stipend(&self) -> Option<&StipendRules> {
        self.stipend.as_ref()
    }

    /// What investing pays and costs (`data/rules/invest.toml`); `None` without the file, when no one invests.
    pub fn invest(&self) -> Option<&InvestRules> {
        self.invest.as_ref()
    }

    /// What a craftsperson's patron pays (Patron;
    /// `data/rules/patron.toml`); `None` without the file, when no one commissions work.
    pub fn patron(&self) -> Option<&PatronRules> {
        self.patron.as_ref()
    }

    /// What magic adds to an item's worth (`data/rules/magic_worth.toml`);
    /// `None` without the file, when magic adds nothing.
    pub fn magic_worth(&self) -> Option<&MagicWorth> {
        self.magic_worth.as_ref()
    }

    /// How shops restock as the player gains levels (`data/rules/restock.toml`); `None` without
    /// the file, when no shop restocks.
    pub fn restock(&self) -> Option<&RestockRules> {
        self.restock.as_ref()
    }

    /// The songs, Music's uses (`data/rules/songs.toml`; `content/song.rs`): none without the
    /// file.
    pub fn songs(&self) -> &super::Songs {
        &self.songs
    }

    /// The numbers of intimidating (Intimidate; `data/rules/intimidate.toml`);
    /// `None` without the file, when nobody intimidates.
    pub fn intimidate(&self) -> Option<&IntimidateRules> {
        self.intimidate.as_ref()
    }

    /// The numbers of marking (Survival's Mark; `data/rules/mark.toml`); `None` without the
    /// file, when nobody marks.
    pub fn mark(&self) -> Option<&MarkingRules> {
        self.mark.as_ref()
    }

    /// The two laws (`data/rules/laws.toml`); `None` without the file, when nothing is counted.
    pub fn laws(&self) -> Option<&LawRules> {
        self.laws.as_ref()
    }

    /// The ratfolk craving (`data/rules/craving.toml`); `None` without the file, when no race
    /// craves.
    pub fn craving(&self) -> Option<&CravingRules> {
        self.craving.as_ref()
    }

    /// The dwarves' oath table (`data/rules/oaths.toml`); `None` without the file, when there
    /// are no oath kills.
    pub fn oaths(&self) -> Option<&OathRules> {
        self.oaths.as_ref()
    }

    /// What area spells do to the items lying in them (`data/ruin.toml`); no rows without the file.
    pub fn ruin(&self) -> &RuinRules {
        &self.ruin
    }

    /// The numbers of swimming in deep water (Swim; `data/rules/swim.toml`);
    /// `None` without the file, when nobody swims.
    pub fn swim(&self) -> Option<&SwimRules> {
        self.swim.as_ref()
    }

    /// The webs' catch and burning (`data/rules/webs.toml`); `None` without the file, when no
    /// web catches or burns.
    pub fn webs(&self) -> Option<&WebRules> {
        self.webs.as_ref()
    }

    /// The priest's prayer (`data/prayer.toml`); `None` without the
    /// file, when every prayer is refused.
    pub fn prayer(&self) -> Option<&PrayerRules> {
        self.prayer.as_ref()
    }

    /// The divine wrath table (`data/outcomes/divine_wrath.toml`): the one source of divine
    /// punishment (`world/faith/wrath.rs`); `None` without it.
    pub fn divine_wrath(&self) -> Option<&OutcomeTable> {
        self.outcomes.get(super::DIVINE_WRATH)
    }

    /// The constants of the ally core (`data/allies.toml`); `None` without the
    /// file, when no ally can be made.
    pub fn allies(&self) -> Option<&AllyRules> {
        self.allies.as_ref()
    }

    /// The animal companion's data (`data/companions.toml`); `None` without
    /// the file, when no companion can be made.
    pub fn companions(&self) -> Option<&CompanionRules> {
        self.companions.as_ref()
    }

    /// The familiar's data (`data/familiars.toml`); `None` without
    /// the file, when no familiar can be made.
    pub fn familiars(&self) -> Option<&FamiliarRules> {
        self.familiars.as_ref()
    }

    /// The rules of stat training (`data/stats.toml`, else
    /// [`StatTraining::default`]: nothing trains).
    pub fn stat_training(&self) -> &StatTraining {
        &self.stat_training
    }

    /// The tuning numbers of rules without a data file of their own (`data/rules/tuning.toml`,
    /// #1541; its defaults without the file).
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// The numbers of working an item at an anvil (`data/rules/temper.toml`, else
    /// [`TemperRules::default`]).
    pub fn temper(&self) -> &TemperRules {
        &self.temper
    }

    /// Material drops by creature tag (`data/drops/`), in path
    /// order; a creature type's own resolved rows are [`CreatureDef::drops`].
    pub fn tag_drops(&self) -> &[TagDrops] {
        &self.drops
    }

    /// The condition creature gear spawns in (`data/gear_condition.toml`, else none: as made).
    pub fn gear_condition(&self) -> &GearConditions {
        &self.gear_condition
    }

    /// The loot sources (`data/loot_sources.toml`, else every source plain:
    /// [`crate::magic::loot::Rule::PLAIN`]).
    pub fn loot_sources(&self) -> &super::LootSources {
        &self.loot_sources
    }

    /// The purse table (`data/purses.toml`, else every purse the caller's data or none:
    /// [`crate::wealth`]).
    pub fn purses(&self) -> &super::Purses {
        &self.purses
    }

    /// How the player hungers, `data/hunger.toml`; `None` without the file:
    /// nobody hungers, nothing is eaten, and food does not rot.
    pub fn hunger(&self) -> Option<&HungerDef> {
        self.hunger.as_ref()
    }
}
