//! Species tables (docs/design/polymorph.md §1, `data/rules/polymorph.toml`): every species has a
//! racial table. A race's is its `data/races.toml` entry as written; a creature type's is derived
//! once at load from the type's own fields, in the same shape ([`RaceDef`]), so a body of any kind
//! reads one table. A type with a `race` (the drow, duergar, and human types) uses that race's.
//!
//! The derivation (`[derive]`): each stat adjustment is the type's score less the average
//! ([`AVERAGE`]) times `stat_percent`; hit points and mana are its `base_hp` and `base_mana` times
//! `hp_percent` and `mana_percent`, each rounded to the nearest (a half up); size, eyes, natural
//! armour, and resistances are the type's own; its talents are the kin talents of the tags it
//! carries (`kin`, in tag order). The rest of a race's fields act only when a character is made,
//! and keep their defaults. Without the file no type has a table of its own.
//! The derivation reads only the type's own fields: a new creature field a table should carry is
//! one more line there.

use super::kit::Kit;
use super::{Content, ContentError, CreatureDef, CreatureId, RaceDef};
use crate::dice::Dice;
use crate::stats::{AVERAGE, PerStat, Stat};
use serde::Deserialize;
use std::collections::BTreeMap;

/// A species: a race of `data/races.toml` by id, or a creature type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species<'a> {
    Race(&'a str),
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
    #[serde(default)]
    pub kin: BTreeMap<String, String>,
}

const PATH: &str = "data/rules/polymorph.toml";

/// `value` times `percent`, rounded to the nearest (a half up).
fn percent_of(value: i32, percent: u16) -> i32 {
    (value * i32::from(percent) + 50).div_euclid(100)
}

impl Content {
    /// The racial table of `species`: a race's as written, a creature type's derived (its race's,
    /// if it has one). `None` for an unknown race, or a type without a race when there is no
    /// `data/rules/polymorph.toml`.
    pub fn species(&self, species: Species<'_>) -> Option<&RaceDef> {
        match species {
            Species::Race(id) => self.race(id),
            Species::Type(id) => match &self.creature(id).race {
                Some(race) => self.race(race),
                None => self.species.get(usize::from(id.0))?.as_ref(),
            },
        }
    }

    /// A species by id as the player reads it: a race's (`race:<id>`), else a creature type's
    /// (`creature:<id>`: a character changed into one for good, `Character::species_id`); an id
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

    /// How the creature types' tables are derived (`[derive]`); `None` without
    /// `data/rules/polymorph.toml`.
    pub fn species_rules(&self) -> Option<&SpeciesRules> {
        self.species_rules.as_ref()
    }

    /// Derives every creature type's table from `data/rules/polymorph.toml`, once the creatures,
    /// the vision profiles, and the talents are known: `None` for a type with a race.
    pub(super) fn load_species(&mut self, text: Option<&str>) -> Result<(), ContentError> {
        let Some(text) = text else {
            return Ok(());
        };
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
            super::tag::check(tag).map_err(|m| err(format!("`derive.kin`: {m}")))?;
            let racial = (self.talents.id(talent))
                .is_some_and(|t| Some(self.talents.get(t).tree) == self.talents.tree_id("racial"));
            if !racial {
                return Err(err(format!(
                    "`derive.kin.{tag}`: `{talent}` is no talent of the racial tree"
                )));
            }
        }
        let tables = (self.creatures.iter())
            .map(|c| c.race.is_none().then(|| self.derive(&rules, c)))
            .collect();
        self.species = tables;
        self.species_rules = Some(rules);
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
            .filter(|(tag, _)| c.tags.contains(tag))
            .map(|(_, talent)| talent.clone())
            .collect();
        RaceDef {
            id: c.id.clone(),
            name: c.name.clone(),
            description: String::new(),
            vision: self.vision_profiles()[c.vision].id.clone(),
            age: 0..=0,
            stats,
            potential: PerStat::splat(Dice::fixed(0)),
            potential_percent: PerStat::splat(super::race::PLAIN),
            marks_percent: PerStat::splat(super::race::PLAIN),
            skill_marks_percent: super::race::PLAIN,
            hp: percent_of(c.base_hp, rules.hp_percent),
            mana: percent_of(c.base_mana, rules.mana_percent),
            natural: c.natural.clone(),
            resist: c.resist.clone(),
            light_blind: None,
            disease_check: 0,
            eats_rotten: false,
            alignment: 0,
            size: c.size,
            ignores_burdened: false,
            passive_search: None,
            search: 0,
            skills: Vec::new(),
            optional_skills: Vec::new(),
            class_skill: Dice::fixed(0),
            rolls: 0,
            talents,
            tags: Vec::new(),
            lineage: None,
            body: None,
            experience: super::race::PLAIN,
            weapon_skills: Vec::new(),
            kit_spec: Vec::new(),
            kit: Kit::default(),
            bare_spec: Vec::new(),
            bare: Vec::new(),
            faith_spec: None,
            faiths_spec: Vec::new(),
            faith: None,
            faiths: Vec::new(),
        }
    }
}
