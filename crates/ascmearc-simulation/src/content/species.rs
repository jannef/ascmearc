//! Species tables (`data/rules/polymorph.toml`): every species has a
//! racial table. A race's is its `data/races.toml` entry as written; a creature type's is derived
//! once at load from the type's own fields, in the same shape ([`RaceDef`]), so a body of any kind
//! reads one table. A type with a `race` (the drow, duergar, and human types) uses that race's.
//!
//! Every actor is of one ([`People`], `Inputs::people`): what its people give it is read there,
//! whoever it is, beside what its type is by itself.
//!
//! The derivation (`[derive]`): each stat adjustment is the type's score less the average
//! ([`AVERAGE`]) times `stat_percent`; hit points and mana are its `base_hp` and `base_mana` times
//! `hp_percent` and `mana_percent`, each rounded to the nearest (a half up); size and eyes are the
//! type's own; its talents are the kin talents of the tags it carries (`kin`, in tag order). Its
//! natural armour and resistances are not in it: whoever has the body has them of the type. The
//! rest of a race's fields keep their defaults.

use super::kit::Kit;
use super::{Content, ContentError, CreatureDef, CreatureId, RaceDef};
use crate::dice::Dice;
use crate::stats::{AVERAGE, PerStat, Stat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The people an actor is of: a race of `data/races.toml`, played or met, or a creature type
/// that is of none. A template is a layer on it: a templated type's people are its base's
/// ([`Content::people_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum People {
    /// The race's place in the file.
    Race(u8),
    Type(CreatureId),
}

/// `data/rules/polymorph.toml` as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PolymorphFile {
    derive: SpeciesRules,
    /// The beast's body (`content/form.rs`).
    #[serde(default)]
    beast: super::form::BlocksSpec,
    /// A temporary form's blocks (`content/form.rs`).
    #[serde(default)]
    temporary: super::form::BlocksSpec,
}

/// How a creature type's table is derived (`[derive]`; the wiki prints these).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeciesRules {
    /// What part of a score's distance from the average its adjustment is, in percent.
    pub stat_percent: u16,
    /// What part of the type's `base_hp` the table's hit points are, in percent.
    pub hp_percent: u16,
    /// What part of the type's `base_mana` the table's mana is, in percent.
    pub mana_percent: u16,
    /// The kin talent of each group, by tag: a talent of the `racial` tree.
    #[serde(default, deserialize_with = "super::Ref::<super::TraitDef>::keys")]
    pub kin: BTreeMap<String, String>,
}

const PATH: &str = "data/rules/polymorph.toml";

/// `value` times `percent`, rounded to the nearest (a half up).
fn percent_of(value: i32, percent: u16) -> i32 {
    (value * i32::from(percent) + 50).div_euclid(100)
}

impl Content {
    /// The table of `people`: a race's as written, a creature type's derived.
    pub fn people(&self, people: People) -> &RaceDef {
        match people {
            People::Race(i) => &self.races.list[usize::from(i)],
            People::Type(id) => &self.species[usize::from(id.0)],
        }
    }

    /// The people of the race with id `id`: a lineage's (the half-elf) are its race's.
    pub fn race_people(&self, id: &str) -> Option<People> {
        let lineage = self.race(id)?.lineage.as_ref();
        let id = lineage.map_or(id, |l| &l.race);
        let i = self.races.list.iter().position(|r| r.id == id)?;
        u8::try_from(i).ok().map(People::Race)
    }

    /// The people a creature of type `id` is of: its race if it has one, else its type's, a
    /// templated type's its base's.
    pub fn people_of(&self, id: CreatureId) -> People {
        let def = self.creature(id);
        (def.race.as_deref().and_then(|race| self.race_people(race)))
            .unwrap_or(People::Type(def.layered.as_ref().map_or(id, |l| l.base)))
    }

    /// The size of a creature of type `def`: its own if it names one, else its race's.
    pub fn size_of(&self, def: &CreatureDef) -> usize {
        let race = def.race.as_deref().and_then(|race| self.race(race));
        (def.size.or(race.map(|r| r.size))).unwrap_or(self.sizes.id(super::MEDIUM).unwrap_or(0))
    }

    /// The eyes of a creature of type `def`, an index into [`Content::vision_profiles`]: its own if
    /// it names some, else its race's, else normal ones.
    pub fn vision_of(&self, def: &CreatureDef) -> usize {
        let race = def.race.as_deref().and_then(|race| self.race(race));
        (def.vision)
            .or_else(|| self.vision_index(race.map_or("normal", |r| &r.vision)))
            .unwrap_or(0)
    }

    /// A species by id as the player reads it: a race's (`race:<id>`), else a creature type's
    /// (`creature:<id>`: a character changed into one for good); an id
    /// of neither as a race's.
    pub fn species_phrase(&self, id: &str) -> crate::lang::Phrase {
        match self.creature_id(id).filter(|_| self.race(id).is_none()) {
            Some(_) => crate::lang::Phrase::id(format!("creature:{id}")),
            None => self.race_phrase(id),
        }
    }

    /// Whether `id` is a species of this content: a race or a creature type.
    pub fn is_species(&self, id: &str) -> bool {
        self.race(id).is_some() || self.creature_id(id).is_some()
    }

    /// How the creature types' tables are derived (`[derive]`).
    pub fn species_rules(&self) -> &SpeciesRules {
        &self.species_rules
    }

    /// Derives every creature type's table from `data/rules/polymorph.toml`, once the creatures,
    /// the vision profiles, and the talents are known.
    pub(super) fn load_species(&mut self, text: &str) -> Result<(), ContentError> {
        let err = |m: String| ContentError::new(PATH, m);
        let file: PolymorphFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        self.load_blocks(&file.beast, &file.temporary)?;
        let mut rules = file.derive;
        // Content without the `racial` tree (a fixture's talents) has no kin to give, as it
        // grants no race's talents (`race::check_talents`).
        if self.talents.tree_id("racial").is_none() {
            rules.kin.clear();
        }
        for (tag, talent) in &rules.kin {
            let racial = (self.talents.id(talent))
                .is_some_and(|t| Some(self.talents.get(t).tree) == self.talents.tree_id("racial"));
            if !racial {
                return Err(err(format!(
                    "`derive.kin.{tag}`: `{talent}` is no talent of the racial tree"
                )));
            }
        }
        self.species = (self.creatures.iter())
            .map(|c| self.derive(&rules, c))
            .collect();
        self.species_rules = rules.into();
        Ok(())
    }

    /// Creature type `c`'s table by `rules`.
    fn derive(&self, rules: &SpeciesRules, c: &CreatureDef) -> RaceDef {
        let mut stats = PerStat::splat(Dice::fixed(0));
        for stat in Stat::ALL {
            let off = i32::from(c.stats.score(stat)) - i32::from(AVERAGE);
            stats[stat] = Dice::fixed(percent_of(off, rules.stat_percent));
        }
        let talents = (rules.kin.iter())
            .filter(|(tag, _)| self.traits.id(tag).is_some_and(|t| c.traits.has(t)))
            .map(|(_, talent)| talent.clone())
            .collect();
        RaceDef {
            id: c.id.clone(),
            name: c.name.clone(),
            met: true,
            description: String::new(),
            vision: self.vision_profiles()[self.vision_of(c)].id.clone(),
            age: 0..=0,
            stats,
            potential: PerStat::splat(Dice::fixed(0)),
            potential_percent: PerStat::splat(super::race::PLAIN),
            marks_percent: PerStat::splat(super::race::PLAIN),
            affinity: super::Affinities::default(),
            hp: percent_of(c.base_hp, rules.hp_percent),
            mana: percent_of(c.base_mana, rules.mana_percent),
            natural: None,
            resist: Vec::new(),
            light_blind: None,
            disease_check: 0,
            eats_rotten: false,
            alignment: 0,
            size: self.size_of(c),
            ignores_burdened: false,
            passive_search: None,
            search: 0,
            skills: Vec::new(),
            optional_skills: Vec::new(),
            class_skill: Dice::fixed(0),
            rolls: 0,
            talents,
            lineage: None,
            body: None,
            experience: super::race::PLAIN,
            weapon_skills: Vec::new(),
            kit_spec: Vec::new(),
            kit: Kit::default(),
            bare: Vec::new(),
            faith_spec: None,
            faiths_spec: Vec::new(),
            faith: None,
            faiths: Vec::new(),
        }
    }
}
