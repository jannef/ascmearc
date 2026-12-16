//! Races (`assets/data/races.toml`): the first choice of a new
//! run. A race adjusts the starting scores and the potentials (fixed numbers or dice), gives the
//! player their eyes, sets the range of their starting age, gives the player their size
//! (how much they can carry), whether being Burdened costs them nothing, and
//! their body (height and shape, [`RaceBody`]: how much they need to eat), adds hit points and mana, how
//! much experience their levels need, trains them in skills (dice, and humans' extra class skill),
//! gives them starting ranks in weapon skills (fixed numbers or dice), says what they notice of
//! hidden features in passing, adds a few things to the starting kit (`kit`,
//! [`super::kit`]), and may give them natural armour, resistances, eyes that strong light dazzles
//! ([`LightBlind`]), a bonus on disease checks, and a stomach for rotten food.

use super::kit::{Kit, KitLineSpec};
use super::skill::{OptionalSkill, OptionalSpec};
use super::weapon_skill::Ranked;
use super::{
    ContentError, DamageTypeId, FACTORS, FaithId, Hide, PassiveSearch, SlotId, TalentBook,
    WeaponSkillId, WeaponSkillTable,
};
use crate::dice::Dice;
use crate::light::Light;
use crate::skills::{self, SkillId};
use crate::stats::{PerStat, Stat, adjusted, adjustments};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

fn normal_experience() -> u16 {
    100
}

/// A race's growth percents ([`RaceDef::potential_percent`], [`RaceDef::marks_percent`],
/// [`RaceDef::skill_marks_percent`]): at most ten times, never nothing.
pub const GROWTH: RangeInclusive<u16> = 1..=1000;

/// No change: a growth percent's default.
pub(super) const PLAIN: u16 = 100;

fn plain() -> u16 {
    PLAIN
}

/// `value` scaled by `percent`, rounded to the nearest (a half up).
fn scaled_nearest(value: u32, percent: u16) -> u32 {
    (value * u32::from(percent) + 50) / 100
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RaceFile {
    base_potential: u8,
    #[serde(default)]
    bulk: Bulk,
    #[serde(default)]
    looks: Looks,
    race: Vec<RaceSpec>,
}

/// How Strength and Toughness move a body's mass (`[bulk]`, [`crate::body::bulk`]): each point
/// of the two together above or below `pivot` adds or takes `per_mille` thousandths, within
/// `least` and `most` thousandths. Without the table nothing moves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bulk {
    pub pivot: u16,
    pub per_mille: u16,
    pub least: u16,
    pub most: u16,
}

impl Default for Bulk {
    fn default() -> Self {
        Self {
            pivot: 0,
            per_mille: 0,
            least: 1000,
            most: 1000,
        }
    }
}

/// The bands of the words the character screen says of a body (`[looks]`,
/// [`crate::body::Looks`]): `height`, the least height of each word after the first, in percent
/// of the race's average; `build`, the most Strength + Toughness of each word but the last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Looks {
    pub height: [u16; 4],
    pub build: [u16; 5],
}

/// A race's body ([`RaceDef::body`]): the dice of a new character's height in centimetres, and
/// its shape, tenths of a kilogram per square metre of height at Strength + Toughness
/// [`Bulk::pivot`] ([`crate::body::mass`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaceBody {
    pub height: Dice,
    pub shape: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RaceSpec {
    id: String,
    name: String,
    description: String,
    /// Required but on a lineage row, which takes its race's.
    vision: Option<String>,
    lineage: Option<Lineage>,
    age: [u16; 2],
    height: Option<Dice>,
    shape: Option<u16>,
    #[serde(default)]
    stats: BTreeMap<Stat, Dice>,
    #[serde(default)]
    potential: BTreeMap<Stat, Dice>,
    #[serde(default)]
    potential_percent: BTreeMap<Stat, u16>,
    #[serde(default)]
    marks_percent: BTreeMap<Stat, u16>,
    #[serde(default = "plain")]
    skill_marks_percent: u16,
    #[serde(default)]
    hp: u16,
    natural: Option<Hide>,
    #[serde(default)]
    resist: BTreeMap<String, i32>,
    light_blind: Option<LightBlind>,
    #[serde(default)]
    disease_check: i32,
    #[serde(default)]
    eats_rotten: bool,
    #[serde(default)]
    mana: u16,
    #[serde(default)]
    alignment: i32,
    size: Option<String>,
    #[serde(default)]
    ignores_burdened: bool,
    passive_search: Option<PassiveSearch>,
    #[serde(default)]
    search: i32,
    #[serde(default)]
    skills: BTreeMap<String, Dice>,
    #[serde(default)]
    optional_skills: BTreeMap<String, OptionalSpec>,
    #[serde(default)]
    class_skill: Dice,
    #[serde(default)]
    rolls: u8,
    #[serde(default)]
    talents: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default = "normal_experience")]
    experience: u16,
    #[serde(default)]
    weapon_skills: BTreeMap<String, Dice>,
    #[serde(default)]
    kit: Vec<KitLineSpec>,
    #[serde(default)]
    bare: Vec<String>,
    faith: Option<String>,
    #[serde(default)]
    faiths: Vec<String>,
}

/// A lineage row's race and template (`lineage = { race = "human", template = "half_elf" }`,
/// docs/design/polymorph.md §3): a character made of it is of `race`, given `template`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lineage {
    /// The race its characters are, by id: a race that is no lineage.
    pub race: String,
    /// The template they are given, by id in `data/templates/`.
    pub template: String,
}

/// The fields a lineage row may write: the rest are its race's. Each is read only as a character
/// is made, over the race's.
const LINEAGE_FIELDS: &[&str] = &[
    "id",
    "name",
    "description",
    "lineage",
    "age",
    "height",
    "potential",
    "potential_percent",
    "optional_skills",
    "kit",
    "bare",
    "faith",
    "faiths",
];

/// Checks every lineage's template against the templates: each names one. Content without
/// templates (a fixture's talents) checks nothing.
pub(super) fn check_lineages(
    races: &Races,
    talents: &TalentBook,
    templates: &super::TemplateTable,
) -> Result<(), ContentError> {
    if templates.iter().next().is_none() {
        return Ok(());
    }
    for race in &races.list {
        let Some(lineage) = &race.lineage else {
            continue;
        };
        if (talents.id(&lineage.template)).is_none_or(|t| templates.template(t).is_none()) {
            return Err(ContentError::new(
                "data/races.toml",
                format!(
                    "race `{}`: `lineage` names no template `{}`",
                    race.id, lineage.template
                ),
            ));
        }
    }
    Ok(())
}

/// Resolves the races' granted talents against the talents: each exists, and none is of a class
/// tree (`Talents::regrant` gives a race only talents outside them, so one would be dropped).
/// Content without the `racial` tree (a fixture's talents) grants nothing, so it checks nothing.
pub(super) fn check_talents(races: &Races, talents: &TalentBook) -> Result<(), ContentError> {
    if talents.tree_id("racial").is_none() {
        return Ok(());
    }
    for race in &races.list {
        for id in &race.talents {
            let Some(talent) = talents.id(id) else {
                return Err(ContentError::new(
                    "data/races.toml",
                    format!("race `{}` grants unknown talent `{id}`", race.id),
                ));
            };
            if talents.tree(talents.get(talent).tree).class {
                return Err(ContentError::new(
                    "data/races.toml",
                    format!("race `{}` grants class talent `{id}`", race.id),
                ));
            }
        }
    }
    Ok(())
}

/// Eyes that strong light dazzles (drow): `light_blind = { glare
/// = 250, sight = 10, to_hit = -1 }`. While the light on the player's own cell, as their eyes
/// perceive it, is at least `glare` bright (the sun well up, a bright fire close by), they see no
/// farther than `sight` cells and their attacks are `to_hit` worse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightBlind {
    /// The perceived brightness ([`Light::brightness`]) from which light dazzles.
    pub glare: u16,
    /// How far a dazzled character sees, in cells.
    pub sight: i32,
    /// What being dazzled adds to every attack's to-hit (0 or less).
    pub to_hit: i32,
}

impl LightBlind {
    /// Whether light `light` on the character's cell, as their eyes perceive it, dazzles them.
    /// The one rule of light-blindness: perception reads it for sight, attacks for to-hit.
    pub fn dazzled_by(&self, light: Light) -> bool {
        light.brightness() >= self.glare
    }
}

/// A race, in the order offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaceDef {
    pub id: String,
    pub name: String,
    /// One line, shown when choosing.
    pub description: String,
    /// The race's eyes: a profile id in `data/vision.toml`.
    pub vision: String,
    /// The starting age in years: a character is this old, uniformly at random, when a run
    /// starts.
    pub age: RangeInclusive<u32>,
    /// Adjustments to the starting scores.
    pub stats: PerStat<Dice>,
    /// Adjustments to the potentials on [`Races::base_potential`]; hidden from the player.
    pub potential: PerStat<Dice>,
    /// What each rolled potential is multiplied by, in percent ([`RaceDef::potential_of`]; 100
    /// by default): humans' 150 in every stat.
    pub potential_percent: PerStat<u16>,
    /// How much each stat training mark counts, in percent (100 by default): each whole hundred
    /// is a mark for certain, the rest a chance of one more (humans' 125: a mark counts twice
    /// one time in four; `World::gain_stat_marks`).
    pub marks_percent: PerStat<u16>,
    /// The same for every skill training mark (`World::mark_skill`).
    pub skill_marks_percent: u16,
    /// What the race adds to the hit points: maximum hit points are
    /// Toughness plus the race's and the class's.
    pub hp: i32,
    /// What the race adds to the mana: maximum mana is the race's and the
    /// class's plus the mental stats' modifiers.
    pub mana: i32,
    /// Its natural armour, as a creature type's: Defence in the Natural
    /// category and Protection, added to what the player wears. Lizardfolk's scales.
    pub natural: Option<Hide>,
    /// What it resists, in percent per damage type, in damage type order, as a creature type's
    /// `resist`: added to what the player wears. Drow and poison.
    pub resist: Vec<(DamageTypeId, i32)>,
    /// Whether strong light dazzles the player, and what that costs them ([`LightBlind`]).
    pub light_blind: Option<LightBlind>,
    /// Points added to the player's checks against diseases: resisting
    /// one they are exposed to, and each progression. Ratfolk.
    pub disease_check: i32,
    /// Whether the player eats rotten food without harm: it feeds them, no
    /// more, as plain food would, and never sickens them or carries a disease. Ratfolk.
    pub eats_rotten: bool,
    /// Its part of a new character's alignment score, added to the
    /// class's.
    pub alignment: i32,
    /// Its size: an index into [`super::Content::sizes`], which scales how
    /// much the player can carry.
    pub size: usize,
    /// Whether the player suffers nothing for being Burdened, the first level of burden (no
    /// slowdown, no cap on Dexterity in Defence, no louder steps); from Strained on they are
    /// treated like everyone else. Dwarves.
    pub ignores_burdened: bool,
    /// Which hidden features the player notices in passing, untrained:
    /// elves everything, dwarves what is on stone; `None`: only with the Spot skill trained.
    pub passive_search: Option<PassiveSearch>,
    /// Points added to searching and to noticing in passing alike.
    pub search: i32,
    /// The skills it trains, each by dice rolled when the character is made,
    /// in skill order; added to the class's.
    pub skills: Vec<(SkillId, Dice)>,
    /// The skills a new character of it may start with, each by a chance (the
    /// drow's Sneak attack): rolled after the class's, from the same stream, in skill order.
    pub optional_skills: Vec<OptionalSkill>,
    /// Dice added to one of the class's skills, picked when the character is made (0: none).
    /// Humans: one extra class skill.
    pub class_skill: Dice,
    /// The skill rolls each level gives beyond the class's: humans, 1.
    pub rolls: u8,
    /// The talents the race grants (the humans' Versatile), by id: granted
    /// talents of the `racial` tree ([`check_talents`]), held from the start, never picked.
    pub talents: Vec<String>,
    /// The tags its body adds to its creature type's (`tags`, docs/design/polymorph.md §3): what
    /// a template `needs`. None unless named; a type's derived table adds none.
    pub tags: Vec<String>,
    /// A lineage row's race and template (the half-elf: a human given the `half_elf` template):
    /// offered at creation as a race, its own fields read as the character is made, every other
    /// field its race's. `None` for a race.
    pub lineage: Option<Lineage>,
    /// Its body: the dice of a new character's height and its shape; `None` for a race that
    /// weighs what the player creature does (a fixture's, a creature type's derived table).
    pub body: Option<RaceBody>,
    /// How much experience a level needs, in percent: multiplied with
    /// the class's onto every threshold. Long-lived races pay more (an elf, 140).
    pub experience: u16,
    /// Starting ranks in weapon skills, in skill order: added to the
    /// class's.
    pub weapon_skills: Vec<(WeaponSkillId, Dice)>,
    /// The starting kit as written; resolved by the loader into `kit`.
    pub(super) kit_spec: Vec<KitLineSpec>,
    /// What the race adds to a new character's pack after the class's kit; filled in by the loader
    /// once objects are known.
    pub kit: Kit,
    /// The slots, by id as written, the race's starting kits leave bare; resolved into `bare`.
    pub(super) bare_spec: Vec<String>,
    /// The slots every kit leaves bare for the race: nothing of any kit is worn or wielded
    /// there (the halflings' feet); filled in by the loader once slots are known.
    pub bare: Vec<SlotId>,
    /// The faith as written (`faith`) and the others open (`faiths`); resolved into `faith` and
    /// `faiths` once the faiths are known ([`super::faith`]).
    pub(super) faith_spec: Option<String>,
    pub(super) faiths_spec: Vec<String>,
    /// The faith of their people, which every new character of the race starts with (`None`
    /// without faiths).
    pub faith: Option<FaithId>,
    /// The other faiths open to them (a heretic's new church), as the race lists them.
    pub faiths: Vec<FaithId>,
}

impl RaceDef {
    /// Whether every one of the race starts in weapon skill `id` (its `weapon_skills`; a
    /// level-up roll on it adds 1, #2840).
    pub fn starts_in(&self, id: WeaponSkillId) -> bool {
        self.weapon_skills.iter().any(|&(w, _)| w == id)
    }

    /// Whether every one of the race has `skill` (its `skills`, never a chance of
    /// `optional_skills` nor a human's `class_skill`).
    pub fn teaches(&self, skill: SkillId) -> bool {
        self.skills.iter().any(|&(s, _)| s == skill)
    }

    /// The potential in `stat` of a new character of the race: `base` plus the rolled
    /// adjustment `rolled`, kept within the scores' range, then multiplied by
    /// [`RaceDef::potential_percent`], rounded to the nearest (a half up), within the range
    /// again.
    pub fn potential_of(&self, stat: Stat, base: u8, rolled: i32) -> u8 {
        let rolled = u32::from(adjusted(base, rolled));
        let scaled = scaled_nearest(rolled, self.potential_percent[stat]);
        adjusted(0, i32::try_from(scaled).unwrap_or(i32::MAX))
    }
}

/// Every race, and the base every potential starts from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Races {
    /// What every potential is before the race adjusts it.
    pub base_potential: u8,
    /// How Strength and Toughness move a body's mass.
    pub bulk: Bulk,
    /// The bands of the words said of a body.
    pub looks: Looks,
    /// In file order: the order offered.
    pub list: Vec<RaceDef>,
}

impl Races {
    /// The races that teach everyone `skill` ([`RaceDef::teaches`]), in file order.
    pub fn teaching(&self, skill: SkillId) -> impl Iterator<Item = &RaceDef> {
        self.list.iter().filter(move |r| r.teaches(skill))
    }

    /// Parses `data/races.toml`; `has_vision` says whether a vision profile id exists,
    /// `size_index` where a size id is in [`super::Content::sizes`], `skill_id` which skill a
    /// skill id is, `weapon_table` the weapon skills starting ranks may name, and `resist`
    /// resolves a `resist` table (damage types and percents, checked).
    pub(super) fn parse(
        file: &str,
        text: &str,
        has_vision: impl Fn(&str) -> bool,
        size_index: impl Fn(&str) -> Option<usize>,
        skill_id: impl Fn(&str) -> Option<SkillId>,
        weapon_table: &WeaponSkillTable,
        resist: impl Fn(&BTreeMap<String, i32>) -> Result<Vec<(DamageTypeId, i32)>, String>,
    ) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: RaceFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if parsed.race.is_empty() {
            return Err(err("at least one race is required".into()));
        }
        // The fields each row writes: a lineage row's own are read over its race's.
        let written: Vec<Vec<String>> = (toml::from_str::<toml::Table>(text).ok())
            .and_then(|t| t.get("race").and_then(|r| r.as_array()).cloned())
            .unwrap_or_default()
            .iter()
            .map(|row| {
                row.as_table()
                    .map_or(Vec::new(), |t| t.keys().cloned().collect())
            })
            .collect();
        let mut list: Vec<RaceDef> = Vec::new();
        for (n, spec) in parsed.race.into_iter().enumerate() {
            let id = &spec.id;
            if list.iter().any(|r| &r.id == id) {
                return Err(err(format!("duplicate race id `{id}`")));
            }
            let row = written.get(n).map_or(&[][..], |w| &w[..]);
            match (&spec.lineage, &spec.vision) {
                (Some(_), _) => {
                    if let Some(field) = row.iter().find(|f| !LINEAGE_FIELDS.contains(&f.as_str()))
                    {
                        return Err(err(format!(
                            "race `{id}`: a lineage writes no `{field}`: it is its race's"
                        )));
                    }
                }
                (None, None) => return Err(err(format!("race `{id}`: no `vision`"))),
                (None, Some(vision)) if !has_vision(vision) => {
                    return Err(err(format!(
                        "race `{id}`: unknown vision profile `{vision}`"
                    )));
                }
                (None, Some(_)) => {}
            }
            let body = match (spec.height, spec.shape, &spec.lineage) {
                (Some(height), Some(shape), None) if height.min() > 0 && shape > 0 => {
                    Some(RaceBody { height, shape })
                }
                // A lineage's height is read over its race's, its shape is its race's.
                (Some(height), None, Some(_)) if height.min() > 0 => {
                    Some(RaceBody { height, shape: 0 })
                }
                (None, None, _) => None,
                _ => {
                    return Err(err(format!(
                        "race `{id}`: `height` (dice of at least 1) and `shape` (at least 1) \
                         come together"
                    )));
                }
            };
            let [young, old] = spec.age;
            // An empty range has no age to draw.
            if young > old {
                return Err(err(format!(
                    "race `{id}`: age [{young}, {old}] must be [youngest, oldest]"
                )));
            }
            let (stats, potential) = (adjustments(&spec.stats), adjustments(&spec.potential));
            let percents = |field: &str, data: &BTreeMap<Stat, u16>| {
                let mut out = PerStat::splat(PLAIN);
                for (&stat, &percent) in data {
                    if !GROWTH.contains(&percent) {
                        return Err(err(format!(
                            "race `{id}`: {field} {} {percent} is not within {} to {}",
                            stat.id(),
                            GROWTH.start(),
                            GROWTH.end()
                        )));
                    }
                    out[stat] = percent;
                }
                Ok(out)
            };
            let potential_percent = percents("potential_percent", &spec.potential_percent)?;
            let marks_percent = percents("marks_percent", &spec.marks_percent)?;
            if !GROWTH.contains(&spec.skill_marks_percent) {
                return Err(err(format!(
                    "race `{id}`: skill_marks_percent {} is not within {} to {}",
                    spec.skill_marks_percent,
                    GROWTH.start(),
                    GROWTH.end()
                )));
            }
            if let Some(m) = spec.tags.iter().find_map(|t| super::tag::check(t).err()) {
                return Err(err(format!("race `{id}`: {m}")));
            }
            let resist = resist(&spec.resist).map_err(|m| err(format!("race `{id}`: {m}")))?;
            let size_id = spec.size.as_deref().unwrap_or(super::MEDIUM);
            let size = size_index(size_id)
                .ok_or_else(|| err(format!("race `{id}`: unknown size `{size_id}`")))?;
            let skills = skills::grants(&spec.skills, &skill_id)
                .map_err(|m| err(format!("race `{id}`: skills: {m}")))?;
            let optional_skills = super::skill::optional_skills(&spec.optional_skills, &skill_id)
                .map_err(|m| err(format!("race `{id}`: optional_skills: {m}")))?;
            // The top keeps every level's threshold within the experience counter.
            if spec.experience > *FACTORS.end() {
                return Err(err(format!(
                    "race `{id}`: experience {} is more than {} percent",
                    spec.experience,
                    FACTORS.end()
                )));
            }
            let weapon_skills = (weapon_table
                .starting_values(&spec.weapon_skills, Ranked::Weapons))
            .map_err(|m| err(format!("race `{id}`: {m}")))?;
            list.push(RaceDef {
                id: spec.id,
                name: spec.name,
                description: spec.description,
                vision: spec.vision.unwrap_or_default(),
                age: u32::from(young)..=u32::from(old),
                stats,
                potential,
                potential_percent,
                marks_percent,
                skill_marks_percent: spec.skill_marks_percent,
                hp: i32::from(spec.hp),
                mana: i32::from(spec.mana),
                natural: spec.natural,
                resist,
                light_blind: spec.light_blind,
                disease_check: spec.disease_check,
                eats_rotten: spec.eats_rotten,
                alignment: spec.alignment,
                size,
                ignores_burdened: spec.ignores_burdened,
                passive_search: spec.passive_search,
                search: spec.search,
                skills,
                optional_skills,
                class_skill: spec.class_skill,
                rolls: spec.rolls,
                talents: spec.talents,
                tags: spec.tags,
                lineage: spec.lineage,
                body,
                experience: spec.experience,
                weapon_skills,
                kit_spec: spec.kit,
                kit: Kit::default(),
                bare_spec: spec.bare,
                bare: Vec::new(),
                faith_spec: spec.faith,
                faiths_spec: spec.faiths,
                faith: None,
                faiths: Vec::new(),
            });
        }
        resolve_lineages(&mut list, &written).map_err(err)?;
        Ok(Self {
            base_potential: parsed.base_potential,
            bulk: parsed.bulk,
            looks: parsed.looks,
            list,
        })
    }

    /// The lineage a character of race `race` is of, if `holds` says which templates their body
    /// holds: the first lineage row whose template is held, else the race itself (a half-elf is
    /// a human holding the `half_elf` template, docs/design/polymorph.md §3).
    pub fn lineage_of<'a>(&'a self, race: &'a str, holds: impl Fn(&str) -> bool) -> &'a str {
        (self.list.iter())
            .find(|r| r.lineage.as_ref().is_some_and(|l| holds(&l.template)))
            .map_or(race, |r| r.id.as_str())
    }
}

/// Makes each lineage row its race's table with the row's own fields written over it (`written`,
/// each row's field names, in file order). Its race must be a race that is no lineage.
fn resolve_lineages(list: &mut [RaceDef], written: &[Vec<String>]) -> Result<(), String> {
    for i in 0..list.len() {
        let Some(lineage) = list[i].lineage.clone() else {
            continue;
        };
        let base = (list.iter())
            .find(|r| r.id == lineage.race && r.lineage.is_none())
            .ok_or_else(|| {
                format!(
                    "race `{}`: `lineage` names no race `{}` (a lineage's race is no lineage)",
                    list[i].id, lineage.race
                )
            })?
            .clone();
        let row = std::mem::replace(&mut list[i], base);
        let wrote = |field: &str| written.get(i).is_some_and(|w| w.iter().any(|f| f == field));
        let merged = &mut list[i];
        merged.id = row.id;
        merged.name = row.name;
        merged.description = row.description;
        merged.age = row.age;
        if let (Some(own), Some(body)) = (row.body, merged.body.as_mut()) {
            body.height = own.height;
        }
        merged.lineage = row.lineage;
        if wrote("potential") {
            merged.potential = row.potential;
        }
        if wrote("potential_percent") {
            merged.potential_percent = row.potential_percent;
        }
        if wrote("optional_skills") {
            merged.optional_skills = row.optional_skills;
        }
        if wrote("kit") {
            merged.kit_spec = row.kit_spec;
        }
        if wrote("bare") {
            merged.bare_spec = row.bare_spec;
        }
        if wrote("faith") {
            merged.faith_spec = row.faith_spec;
        }
        if wrote("faiths") {
            merged.faiths_spec = row.faiths_spec;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> super::super::Content {
        super::super::Content::builtin().expect("content")
    }

    fn parse(text: &str) -> Result<Races, ContentError> {
        let sizes = ["small", "medium"];
        let skills = ["listen", "spot"];
        let content = content();
        Races::parse(
            "races.toml",
            text,
            |v| v == "normal",
            |s| sizes.iter().position(|id| *id == s),
            |k| (skills.iter().position(|id| *id == k)).map(|i| SkillId(i as u8)),
            content.weapon_skills(),
            |m| content.resolve_per_kind("resist", m, false),
        )
    }

    const ONE: &str = "base_potential = 15\n[[race]]\nid = \"human\"\nname = \"Human\"\n\
                       description = \"Everywhere.\"\nvision = \"normal\"\n\
                       age = [16, 35]\n";

    /// A half-elf of [`ONE`]'s human, writing `more`.
    fn lineage(more: &str) -> Result<Races, ContentError> {
        parse(&format!(
            "{ONE}[[race]]\nid = \"half\"\nname = \"Half\"\ndescription = \"Of two.\"\n\
             lineage = {{ race = \"human\", template = \"half\" }}\nage = [20, 60]\n{more}"
        ))
    }

    /// A race's `height` and `shape` come together; a lineage writes its own height over its
    /// race's and keeps the race's shape.
    #[test]
    fn a_body_is_a_height_and_a_shape() {
        assert!(parse(&format!("{ONE}height = \"4d12+144\"\n")).is_err());
        assert!(parse(&format!("{ONE}shape = 242\n")).is_err());
        assert!(parse(&format!("{ONE}height = \"0\"\nshape = 242\n")).is_err());
        let text = format!(
            "{ONE}height = \"4d12+144\"\nshape = 242\n[[race]]\nid = \"half\"\nname = \"Half\"\n\
             description = \"Of two.\"\nlineage = {{ race = \"human\", template = \"half\" }}\n\
             age = [20, 60]\nheight = \"4d12+146\"\n"
        );
        let races = parse(&text).expect("valid");
        let half = races.list[1].body.expect("its race's body");
        assert_eq!(
            (half.height.to_string(), half.shape),
            ("4d12+146".into(), 242)
        );
        assert!(
            lineage("shape = 200\n").is_err(),
            "a lineage keeps its race's shape"
        );
    }

    #[test]
    fn a_lineage_is_its_race_with_its_own_creation_fields() {
        let races = lineage("potential = { presence = 2 }\n").expect("valid");
        let (human, half) = (&races.list[0], &races.list[1]);
        assert_eq!(half.vision, human.vision, "its race's eyes");
        assert_eq!(
            (half.age.clone(), half.potential[Stat::Presence]),
            (20..=60, Dice::fixed(2))
        );
    }

    #[test]
    fn the_loader_refuses_a_lineage_writing_its_races_field() {
        let err = lineage("hp = 6\n").expect_err("refused").to_string();
        assert!(err.contains("a lineage writes no `hp`"), "{err}");
    }

    #[test]
    fn races_read_adjustments_that_default_to_zero() {
        let races = parse(&format!(
            "{ONE}stats = {{ strength = 2, toughness = \"1d2+1\" }}\n\
             potential = {{ presence = -1, willpower = \"1d2\" }}\n"
        ))
        .expect("valid");
        assert_eq!(races.base_potential, 15);
        let human = &races.list[0];
        assert_eq!(human.age, 16..=35);
        assert_eq!(human.stats[Stat::Strength], Dice::fixed(2));
        assert_eq!(human.stats[Stat::Toughness].to_string(), "1d2+1");
        assert!(human.stats[Stat::Dexterity].is_zero());
        assert_eq!(human.potential[Stat::Presence], Dice::fixed(-1));
        assert_eq!(human.potential[Stat::Willpower].to_string(), "1d2");
        assert_eq!(human.size, 1, "medium unless named");
        assert!(!human.ignores_burdened);
        assert!(human.skills.is_empty() && human.class_skill.is_zero());
        assert_eq!(
            human.body, None,
            "the player creature's weight unless named"
        );
        assert_eq!(human.experience, 100, "a human's experience unless named");
        assert_eq!(human.natural, None, "no hide unless named");
        let scaled = parse(&format!(
            "{ONE}natural = {{ protection = 1, name = \"scales\" }}\n"
        ))
        .expect("valid");
        let hide = scaled.list[0].natural.as_ref().expect("a hide");
        assert_eq!((hide.defence, hide.protection), (0, 1));
        assert_eq!(hide.name, "scales");
        assert!(human.resist.is_empty(), "nothing resisted unless named");
        assert_eq!(
            human.light_blind, None,
            "light does not dazzle unless named"
        );
        assert_eq!(human.disease_check, 0, "no disease bonus unless named");
        let ratfolk = parse(&format!("{ONE}disease_check = 4\neats_rotten = true\n"));
        let ratfolk = &ratfolk.expect("valid").list[0];
        assert_eq!(ratfolk.disease_check, 4);
        assert!(ratfolk.eats_rotten && !human.eats_rotten);
        let drow = parse(&format!(
            "{ONE}light_blind = {{ glare = 250, sight = 10, to_hit = -1 }}\n"
        ))
        .expect("valid");
        let blind = drow.list[0].light_blind.expect("light-blind");
        assert_eq!((blind.glare, blind.sight, blind.to_hit), (250, 10, -1));
        assert!(blind.dazzled_by(Light::new(250, 250, 250, 0)));
        assert!(!blind.dazzled_by(Light::new(249, 249, 249, 0)));
        assert!(
            blind.dazzled_by(Light::new(0, 0, 0, 250)),
            "UV, if the eyes see it"
        );
        let drow = parse(&format!("{ONE}resist = {{ poison = 25, fire = -10 }}\n")).expect("valid");
        let kinds = |r: &RaceDef| -> Vec<(String, i32)> {
            (r.resist.iter())
                .map(|&(k, p)| (content().damage_type(k).id.clone(), p))
                .collect()
        };
        assert_eq!(
            kinds(&drow.list[0]),
            [("fire".to_string(), -10), ("poison".to_string(), 25)],
            "in damage type order"
        );
        assert_eq!(human.rolls, 0, "no extra skill rolls unless named");
        assert!(human.tags.is_empty(), "no tags unless named");
        let text = format!("{ONE}tags = [\"stout\"]\n");
        assert_eq!(parse(&text).expect("valid").list[0].tags, ["stout"]);
        let text = format!("{ONE}rolls = 1\n");
        assert_eq!(parse(&text).expect("valid").list[0].rolls, 1);
        let dwarf = parse(&format!(
            "{ONE}size = \"small\"\nignores_burdened = true\nheight = \"4d8+120\"\nshape = 334\n\
             experience = 115\n"
        ))
        .expect("valid");
        assert_eq!(dwarf.list[0].size, 0);
        assert!(dwarf.list[0].ignores_burdened);
        let body = dwarf.list[0].body.expect("a body");
        assert_eq!(
            (body.height.to_string(), body.shape),
            ("4d8+120".into(), 334)
        );
        assert_eq!(dwarf.list[0].experience, 115);
        let elf = parse(&format!(
            "{ONE}skills = {{ spot = \"1d6+4\", listen = 3 }}\nclass_skill = \"1d4\"\n"
        ))
        .expect("valid");
        let elf = &elf.list[0];
        assert_eq!(
            elf.skills,
            [
                (SkillId(0), Dice::fixed(3)),
                (SkillId(1), "1d6+4".parse().expect("dice"))
            ],
            "in skill order"
        );
        assert_eq!(elf.class_skill.to_string(), "1d4");
        assert!(human.optional_skills.is_empty(), "unless named");
        assert!(elf.optional_skills.is_empty());
        let drow = parse(&format!(
            "{ONE}skills = {{ spot = 3 }}\n\
             optional_skills = {{ listen = {{ chance = 40, dice = \"2d4\" }} }}\n"
        ))
        .expect("valid");
        assert_eq!(
            drow.list[0].optional_skills,
            [OptionalSkill {
                skill: SkillId(0),
                chance: 40,
                dice: "2d4".parse().expect("dice"),
            }]
        );
        let text = format!("{ONE}optional_skills = {{ juggling = {{ chance = 5, dice = 2 }} }}\n");
        let err = parse(&text).expect_err("an unknown skill");
        assert!(
            (err.message).contains("optional_skills: unknown skill `juggling`"),
            "{}",
            err.message
        );
        assert!(human.weapon_skills.is_empty());
        let elf = parse(&format!(
            "{ONE}weapon_skills = {{ long_blades = 10, bows = \"1d11+9\" }}\n"
        ))
        .expect("valid");
        let ranks: Vec<String> = (elf.list[0].weapon_skills.iter())
            .map(|(id, dice)| format!("{} {dice}", id.0))
            .collect();
        // In skill order: long blades (2) before bows (10).
        assert_eq!(ranks, ["2 +10", "10 1d11+9"]);
    }

    #[test]
    fn bad_races_are_refused() {
        for (text, why) in [
            (
                ONE.replace("normal", "x-ray"),
                "unknown vision profile `x-ray`",
            ),
            (
                format!("{ONE}stats = {{ luck = 1 }}\n"),
                "unknown stat `luck`",
            ),
            (
                format!("{ONE}stats = {{ strength = \"2x\" }}\n"),
                "bad dice `2x`",
            ),
            (ONE.replace("[16, 35]", "[35, 16]"), "age [35, 16]"),
            (ONE.replace("age = [16, 35]\n", ""), "missing field `age`"),
            (format!("{ONE}size = \"huge\"\n"), "unknown size `huge`"),
            (
                format!("{ONE}experience = 201\n"),
                "experience 201 is more than 200 percent",
            ),
            (
                format!("{ONE}skills = {{ luck = 5 }}\n"),
                "race `human`: skills: unknown skill `luck`",
            ),
            (
                format!("{ONE}weapon_skills = {{ whips = 10 }}\n"),
                "race `human`: unknown weapon skill `whips`",
            ),
            (
                format!("{ONE}{}", ONE.replace("base_potential = 15\n", "")),
                "duplicate race id `human`",
            ),
            (
                "base_potential = 15\nrace = []\n".into(),
                "at least one race",
            ),
            (
                format!("{ONE}natural = {{ protection = 1 }}\n"),
                "missing field `name`",
            ),
            (
                format!("{ONE}resist = {{ luck = 25 }}\n"),
                "race `human`: `resist`: unknown damage type `luck`",
            ),
            (
                format!("{ONE}light_blind = {{ glare = 250, sight = 10 }}\n"),
                "missing field `to_hit`",
            ),
            (
                format!("{ONE}potential_percent = {{ strength = 0 }}\n"),
                "race `human`: potential_percent strength 0 is not within 1 to 1000",
            ),
            (
                format!("{ONE}marks_percent = {{ luck = 125 }}\n"),
                "unknown stat `luck`",
            ),
            (
                format!("{ONE}tags = [\"two words\"]\n"),
                "race `human`: tag `two words`",
            ),
            (
                format!("{ONE}skill_marks_percent = 1001\n"),
                "race `human`: skill_marks_percent 1001 is not within 1 to 1000",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn growth_percents_default_to_plain_and_scale_the_potential() {
        let plain = parse(ONE).expect("valid");
        let human = &plain.list[0];
        assert_eq!(human.potential_percent, PerStat::splat(100));
        assert_eq!(human.marks_percent, PerStat::splat(100));
        assert_eq!(human.skill_marks_percent, 100);
        assert_eq!(human.potential_of(Stat::Strength, 15, 1), 16);
        let grown = parse(&format!(
            "{ONE}potential_percent = {{ strength = 250, intelligence = 150 }}\n\
             marks_percent = {{ dexterity = 125 }}\nskill_marks_percent = 125\n"
        ))
        .expect("valid");
        let human = &grown.list[0];
        assert_eq!(human.marks_percent[Stat::Dexterity], 125);
        assert_eq!(human.marks_percent[Stat::Strength], 100);
        assert_eq!(human.skill_marks_percent, 125);
        // 15 × 1.5 = 22.5, a half up: 23; 16 × 1.5 = 24 exactly.
        assert_eq!(human.potential_of(Stat::Intelligence, 15, 0), 23);
        assert_eq!(human.potential_of(Stat::Intelligence, 15, 1), 24);
        // 15 × 2.5 = 37.5: 38; 19 × 2.5 = 47.5 tops out at 40.
        assert_eq!(human.potential_of(Stat::Strength, 15, 0), 38);
        assert_eq!(human.potential_of(Stat::Strength, 15, 4), 40);
        assert_eq!(human.potential_of(Stat::Presence, 15, -3), 12, "plain");
    }

    #[test]
    fn races_give_mana() {
        let elf = parse(&format!("{ONE}mana = 4\n")).expect("valid");
        assert_eq!(elf.list[0].mana, 4);
        assert_eq!(
            parse(ONE).expect("valid").list[0].mana,
            0,
            "none unless named"
        );
    }
}
