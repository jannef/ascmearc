//! Classes (`assets/data/classes/`, one file per class): the third
//! choice of a new run. A class adjusts the starting scores, by fixed numbers or dice, trains the
//! character in skills, by dice, names the skills it is known for, and gives starting ranks in weapon skills
//! and fighting styles: some always, and perhaps one set of a
//! choice, rolled when the character is made. Its `kit` is what the character starts with
//! ([`super::kit`]).
//!
//! Its level table names the **class abilities** each level gives,
//! talents of the class tree (`data/talents/`, given, never picked) or ordinary talents the class
//! hands out. The talents it names are checked once the talents are loaded
//! ([`ClassDef::check_table`]).
//!
//! The classes are offered in path order: the files are named `NN-id.toml`, so the number keeps
//! the order (adventurers first, then everyday folk) and a new class picks its place.

use super::kit::{Kit, KitLineSpec, RandomScrolls, RandomScrollsSpec};
use super::race::RaceDef;
use super::skill::{OptionalSkill, OptionalSpec};
use super::weapon_skill::Ranked;
use super::{
    ActionKind, ContentError, TalentBook, TalentId, TreeId, WeaponSkillId, WeaponSkillTable,
    duplicate_id,
};
use crate::character::Gender;
use crate::dice::Dice;
use crate::skills::{self, SkillId};
use crate::stats::{PerStat, Stat, adjustments};
use crate::text::article;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClassFile {
    #[serde(default)]
    class: Vec<ClassSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClassSpec {
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    stats: BTreeMap<Stat, Dice>,
    #[serde(default)]
    alignment: i32,
    #[serde(default)]
    skills: BTreeMap<String, Dice>,
    #[serde(default)]
    known_for: Vec<String>,
    #[serde(default)]
    optional_skills: BTreeMap<String, OptionalSpec>,
    skill_choice: Option<SkillChoiceSpec>,
    #[serde(default)]
    creation_talents: u8,
    creation_bonus: Option<CreationBonus>,
    #[serde(default)]
    weapon_skills: BTreeMap<String, Dice>,
    #[serde(default)]
    weapon_skill_choice: Vec<BTreeMap<String, Dice>>,
    #[serde(default)]
    styles: BTreeMap<String, Dice>,
    #[serde(default)]
    style_choice: Vec<BTreeMap<String, Dice>>,
    #[serde(default)]
    kit: Vec<KitLineSpec>,
    random_scrolls: Option<RandomScrollsSpec>,
    #[serde(default)]
    abilities: Vec<AbilitySpec>,
    school_dice: Option<Dice>,
    #[serde(default)]
    races_not: Vec<String>,
    #[serde(default)]
    only: Vec<OnlySpec>,
    #[serde(default)]
    hidden: bool,
}

/// `{ skills = ["alchemy", "metalcraft"], dice = "2d4+4" }`: one of the skills, picked at
/// random, by the dice.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillChoiceSpec {
    skills: Vec<String>,
    dice: Dice,
}

/// One skill a new character of the class always starts trained in, picked at random from a few
/// (the commoner's one profession).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillChoice {
    /// The skills it picks from, in skill order (at least two, none of the class's skills).
    pub skills: Vec<SkillId>,
    /// The picked skill's starting value.
    pub dice: Dice,
}

/// `{ race = "drow", genders = ["female"] }`: a character of that race may take the class
/// only with one of those genders.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnlySpec {
    pub race: String,
    pub genders: Vec<Gender>,
}

/// `{ level = 6, talent = "pack_mule" }`: at that level the class gives that talent; with
/// `races = ["elf", "drow"]`, only to those races (a raced row, #3113).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AbilitySpec {
    level: u8,
    talent: String,
    races: Option<Vec<String>>,
}

/// `{ count = 2, trees = ["crafts"] }`: that many bonus talent picks at creation, from those
/// trees (the craftsperson's two trades; the craftsperson design §4).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreationBonus {
    /// How many (1 to 8).
    pub count: u8,
    /// The trees they come from, by id (at least one).
    pub trees: Vec<String>,
}

/// The `abilities` rows of a class, by level, lowest first (stable: a level's
/// rows keep their order), as `abilities_to` reads them; and its raced rows' races, by talent,
/// in table order.
type Raced = Vec<(String, Vec<String>)>;
fn table_rows(rows: Vec<AbilitySpec>) -> (Vec<(u8, String)>, Raced) {
    let mut rows = rows;
    rows.sort_by_key(|a| a.level);
    let raced = (rows.iter())
        .filter_map(|a| Some((a.talent.clone(), a.races.clone()?)))
        .collect();
    let abilities = rows.into_iter().map(|a| (a.level, a.talent)).collect();
    (abilities, raced)
}

/// Checks a level table (`abilities`) against `book` once the talents are loaded (nothing to
/// check against a book without a class tree, whose tables give nothing): every talent named is
/// in the book.
fn check_rows(
    err: &impl Fn(String) -> ContentError,
    abilities: &[(u8, String)],
    book: &TalentBook,
) -> Result<(), ContentError> {
    if !book.has_class_tree() {
        return Ok(());
    }
    for (_, talent) in abilities {
        if book.id(talent).is_none() {
            return Err(err(format!("abilities: unknown talent `{talent}`")));
        }
    }
    Ok(())
}

/// A class, in the order offered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassDef {
    pub id: String,
    pub name: String,
    /// One line, shown when choosing.
    pub description: String,
    /// Adjustments to the starting scores.
    pub stats: PerStat<Dice>,
    /// Its part of a new character's alignment score, added to the
    /// race's: a paladin starts Good.
    pub alignment: i32,
    /// The skills it trains, each by dice rolled when the character is made,
    /// in skill order; added to the race's.
    pub skills: Vec<(SkillId, Dice)>,
    /// The skills it is known for, of [`ClassDef::skills`], in skill order:
    /// a level-up roll on one throws the die one step up the ladder.
    pub known_for: Vec<SkillId>,
    /// The weapon skills and styles it is known for (`known_for` names them beside the skills,
    /// #2840), in skill order: a roll on one throws the die a step up, as a skill's.
    pub known_for_weapons: Vec<WeaponSkillId>,
    /// The skills a new character may start with besides [`ClassDef::skills`], each by its
    /// chance, in skill order; none of them one of the class's skills.
    pub optional_skills: Vec<OptionalSkill>,
    /// One skill picked at random that a new character always starts with, by its dice (the
    /// commoner's profession); none for most classes.
    pub skill_choice: Option<SkillChoice>,
    /// Talent picks at creation beyond everyone's (the bard's one more).
    pub creation_talents: u8,
    /// Bonus talent picks at creation, from its own trees (the craftsperson's two trades):
    /// level 1's `Due::bonus` (`world/character/creation.rs`).
    pub creation_bonus: Option<CreationBonus>,
    /// Starting ranks in weapon skills, in skill order: added to the
    /// race's.
    pub weapon_skills: Vec<(WeaponSkillId, Dice)>,
    /// Sets of starting ranks of which one is picked at random (the berserker: axes or great
    /// blades); empty for none.
    pub weapon_skill_choice: Vec<Vec<(WeaponSkillId, Dice)>>,
    /// Starting ranks in fighting styles, in skill order.
    pub styles: Vec<(WeaponSkillId, Dice)>,
    /// Sets of starting ranks in fighting styles of which one is picked at random (the thief:
    /// Twin Blades or Duelist); empty for none.
    pub style_choice: Vec<Vec<(WeaponSkillId, Dice)>>,
    /// The starting kit as written; resolved by the loader into `kit`.
    pub(super) kit_spec: Vec<KitLineSpec>,
    /// What the class starts with: first in a new character's
    /// pack; filled in by the loader once objects are known.
    pub kit: Kit,
    /// Its `random_scrolls` as written; resolved by the loader into `random_scrolls`.
    pub(super) random_scrolls_spec: Option<RandomScrollsSpec>,
    /// The spell scrolls its kit adds at random (the casters'), after every kit's lines;
    /// filled in by the loader once objects and spells are known.
    pub random_scrolls: Option<RandomScrolls>,
    /// Its class abilities: at each level, the talent it gives, by
    /// id, ascending by level (the raced rows among them, for their races only).
    pub abilities: Vec<(u8, String)>,
    /// Its raced rows (`races` on a row, #3113): each talent given only to those races, by
    /// race id, in table order.
    pub raced: Vec<(String, Vec<String>)>,
    /// The dice by which a raced row that gives a spell trains the spell's school, added to
    /// [`ClassDef::skills`]'s (`school_dice`; none: no school).
    pub school_dice: Option<Dice>,
    /// The races that may not take it, by id (no goblin paladin).
    pub races_not: Vec<String>,
    /// The races that may take it only with some genders (a drow priest is a woman).
    pub only: Vec<OnlySpec>,
    /// Never offered at character creation (the everyday folk, for now); still taken by
    /// `--character` and a scenario's own character.
    pub hidden: bool,
    /// The file it was read from, for the errors of [`ClassDef::check_table`].
    pub(super) file: String,
}

impl ClassDef {
    /// Parses the class table (`data/classes/*.toml`, or a single `data/classes.toml`), given
    /// as its files in path order: the classes in that order; `skill_id` says which skill a
    /// skill id is, and `weapon_table` holds the weapon skills starting ranks may name.
    pub(super) fn parse<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        skill_id: impl Fn(&str) -> Option<SkillId>,
        weapon_table: &WeaponSkillTable,
    ) -> Result<Vec<Self>, ContentError> {
        let mut list: Vec<ClassDef> = Vec::new();
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        let mut last = "data/classes/";
        for (file, text) in files {
            last = file;
            let err = |m: String| ContentError::new(file, m);
            let parsed: ClassFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            for spec in parsed.class {
                if let Some(first) = seen.insert(spec.id.clone(), file) {
                    return Err(duplicate_id("class", &spec.id, file, first));
                }
                list.push(Self::resolve(file, spec, &skill_id, weapon_table)?);
            }
        }
        if list.is_empty() {
            return Err(ContentError::new(last, "at least one class is required"));
        }
        Ok(list)
    }

    /// One class of `file`, checked.
    fn resolve(
        file: &str,
        spec: ClassSpec,
        skill_id: &impl Fn(&str) -> Option<SkillId>,
        weapon_table: &WeaponSkillTable,
    ) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let id = &spec.id;
        let stats = adjustments(&spec.stats);
        let skills = skills::grants(&spec.skills, skill_id)
            .map_err(|m| err(format!("class `{id}`: skills: {m}")))?;
        let mut known_for = Vec::with_capacity(spec.known_for.len());
        let mut known_for_weapons = Vec::new();
        for name in &spec.known_for {
            match (skill_id(name), weapon_table.id(name)) {
                (Some(skill), _) => known_for.push(skill),
                (None, Some(weapon)) => known_for_weapons.push(weapon),
                (None, None) => {
                    return Err(err(format!(
                        "class `{id}`: known_for: unknown skill `{name}`"
                    )));
                }
            }
        }
        known_for.sort();
        known_for_weapons.sort();
        let optional_skills = super::skill::optional_skills(&spec.optional_skills, skill_id)
            .map_err(|m| err(format!("class `{id}`: optional_skills: {m}")))?;
        let skill_choice = match spec.skill_choice {
            None => None,
            Some(choice) => {
                let mut picks = Vec::with_capacity(choice.skills.len());
                for name in &choice.skills {
                    let skill = skill_id(name).ok_or_else(|| {
                        err(format!(
                            "class `{id}`: skill_choice: unknown skill `{name}`"
                        ))
                    })?;
                    if skills.iter().any(|&(s, _)| s == skill) || picks.contains(&skill) {
                        return Err(err(format!(
                            "class `{id}`: skill_choice: `{name}` is named twice or is one of its skills"
                        )));
                    }
                    picks.push(skill);
                }
                if picks.len() < 2 {
                    return Err(err(format!(
                        "class `{id}`: skill_choice: name two skills or more"
                    )));
                }
                picks.sort();
                Some(SkillChoice {
                    skills: picks,
                    dice: choice.dice,
                })
            }
        };
        let ranks = |data: &BTreeMap<String, Dice>, ranked| {
            (weapon_table.starting_values(data, ranked))
                .map_err(|m| err(format!("class `{id}`: {m}")))
        };
        let choice = |sets: &[BTreeMap<String, Dice>], ranked| {
            (sets.iter())
                .map(|set| ranks(set, ranked))
                .collect::<Result<Vec<_>, _>>()
        };
        let weapon_skills = ranks(&spec.weapon_skills, Ranked::Weapons)?;
        let weapon_skill_choice = choice(&spec.weapon_skill_choice, Ranked::Weapons)?;
        let styles = ranks(&spec.styles, Ranked::Styles)?;
        let style_choice = choice(&spec.style_choice, Ranked::Styles)?;
        if let Some(row) =
            (spec.abilities.iter()).find(|a| a.races.as_ref().is_some_and(Vec::is_empty))
        {
            return Err(err(format!(
                "class `{id}`: abilities: the row of `{}` names no race",
                row.talent
            )));
        }
        let (abilities, raced) = table_rows(spec.abilities);
        if let Some(b) = &spec.creation_bonus {
            if !(1..=8).contains(&b.count) {
                return Err(err(format!(
                    "class `{id}`: creation_bonus: count {} is not 1 to 8",
                    b.count
                )));
            }
            if b.trees.is_empty() {
                return Err(err(format!("class `{id}`: creation_bonus names no tree")));
            }
        }
        for o in &spec.only {
            if o.genders.is_empty() {
                return Err(err(format!(
                    "class `{id}`: only: race `{}` names no gender",
                    o.race
                )));
            }
        }
        Ok(ClassDef {
            id: spec.id,
            name: spec.name,
            description: spec.description,
            stats,
            alignment: spec.alignment,
            skills,
            known_for,
            known_for_weapons,
            optional_skills,
            skill_choice,
            creation_talents: spec.creation_talents,
            creation_bonus: spec.creation_bonus,
            weapon_skills,
            weapon_skill_choice,
            styles,
            style_choice,
            kit_spec: spec.kit,
            kit: Kit::default(),
            random_scrolls_spec: spec.random_scrolls,
            random_scrolls: None,
            abilities,
            raced,
            school_dice: spec.school_dice,
            races_not: spec.races_not,
            only: spec.only,
            hidden: spec.hidden,
            file: file.to_string(),
        })
    }

    /// Checks the races its `races_not`, `only`, and raced rows name against `races` (once the
    /// races are read); and, when it has raced rows, that each race it allows (all but
    /// `races_not`) is named by exactly one of them (#3113).
    pub(super) fn check_races(&self, races: &[RaceDef]) -> Result<(), ContentError> {
        let err = |m: String| ContentError::new(&self.file, format!("class `{}`: {m}", self.id));
        let named = (self.races_not.iter())
            .chain(self.only.iter().map(|o| &o.race))
            .chain(self.raced.iter().flat_map(|(_, r)| r));
        for race in named {
            if !races.iter().any(|r| &r.id == race) {
                return Err(err(format!("unknown race `{race}`")));
            }
        }
        if self.raced.is_empty() {
            return Ok(());
        }
        for race in races.iter().filter(|r| !self.races_not.contains(&r.id)) {
            let rows = (self.raced.iter())
                .filter(|(_, r)| r.contains(&race.id))
                .count();
            if rows != 1 {
                return Err(err(format!(
                    "abilities: race `{}` is named by {rows} raced rows: name each race the \
                     class allows in exactly one",
                    race.id
                )));
            }
        }
        Ok(())
    }

    /// Whether its level table gives talent `talent` to a character of race `race`: a raced row
    /// only to its races, every other row to all.
    pub fn gives(&self, talent: &str, race: &str) -> bool {
        (self.raced.iter())
            .find(|(t, _)| t == talent)
            .is_none_or(|(_, races)| races.iter().any(|r| r == race))
    }

    /// The races a raced row of talent `talent` is given to; `None` for a row every race gets.
    pub fn races_of(&self, talent: &str) -> Option<&[String]> {
        (self.raced.iter())
            .find(|(t, _)| t == talent)
            .map(|(_, races)| races.as_slice())
    }

    /// The school skill a character of race `race` starts trained in by its raced row's spell,
    /// with [`ClassDef::school_dice`]: the school of the spell the row's talent gives. `None`
    /// without `school_dice`, a raced row for the race, or a spell (#3113).
    pub fn school(&self, content: &super::Content, race: &str) -> Option<(SkillId, Dice)> {
        use super::TalentEffect;
        use crate::talent::MagicEffect;
        let dice = self.school_dice?;
        let (talent, _) = (self.raced.iter()).find(|(_, r)| r.iter().any(|r| r == race))?;
        let book = content.talents();
        let def = book.get(book.id(talent)?);
        let spell = def.effects.iter().find_map(|e| match e {
            TalentEffect::Magic(MagicEffect::Spell { spell }) => Some(spell),
            _ => None,
        })?;
        let school = content.spell(content.spell_id(spell)?).school;
        Some((content.skill_id(school.id())?, dice))
    }

    /// Why a character of `race` and `gender` may not take it, in words (`a goblin cannot be a
    /// paladin`); `None` when they may. Hidden classes are not refused here: they are only left
    /// out of character creation ([`ClassDef::offered_to`]).
    pub fn refuses(&self, race: &RaceDef, gender: Gender) -> Option<String> {
        let who = race.name.to_lowercase();
        let class = self.name.to_lowercase();
        let a = |noun: &str| format!("{} {noun}", article(noun));
        if self.races_not.contains(&race.id) {
            return Some(format!("{} cannot be {}", a(&who), a(&class)));
        }
        let only = self.only.iter().find(|o| o.race == race.id)?;
        if only.genders.contains(&gender) {
            return None;
        }
        // The genders by their ids, which are their English words: this refusal is English text
        // throughout until the class's words are converted (#1949).
        let genders: Vec<&str> = (only.genders.iter()).map(|g| g.id()).collect();
        Some(format!(
            "{} may be {} only if {}",
            a(&who),
            a(&class),
            genders.join(" or ")
        ))
    }

    /// Whether character creation offers it to a character of `race` and `gender`: not hidden
    /// and not refused.
    pub fn offered_to(&self, race: &RaceDef, gender: Gender) -> bool {
        !self.hidden && self.refuses(race, gender).is_none()
    }

    /// Whether it trains skill `skill` (any of its grants, known for or not).
    pub fn trains(&self, skill: SkillId) -> bool {
        self.skills.iter().any(|&(s, _)| s == skill)
    }

    /// Whether it is known for skill `skill`.
    pub fn is_known_for(&self, skill: SkillId) -> bool {
        self.known_for.contains(&skill)
    }

    /// Whether it is known for weapon skill or style `id` (#2840).
    pub fn is_known_for_weapon(&self, id: WeaponSkillId) -> bool {
        self.known_for_weapons.contains(&id)
    }

    /// Whether a character of it may start in weapon skill or style `id`: its `weapon_skills`,
    /// `styles`, or one of their choices (a level-up roll on it adds 1, #2840).
    pub fn starts_in(&self, id: WeaponSkillId) -> bool {
        let given = |list: &[(WeaponSkillId, Dice)]| list.iter().any(|&(w, _)| w == id);
        given(&self.weapon_skills)
            || given(&self.styles)
            || self.weapon_skill_choice.iter().any(|set| given(set))
            || self.style_choice.iter().any(|set| given(set))
    }

    /// The talents its level table gives a character of race `race` up to `level`, in table
    /// order (a raced row only to its races); none from a book without a class tree (content
    /// whose talents have no class abilities, a fixture's).
    pub fn abilities_to(&self, book: &TalentBook, level: u8, race: &str) -> Vec<TalentId> {
        if !book.has_class_tree() {
            return Vec::new();
        }
        (self.abilities.iter())
            .take_while(|(l, _)| *l <= level)
            .filter(|(_, id)| self.gives(id, race))
            .filter_map(|(_, id)| book.id(id))
            .collect()
    }

    /// The trees of `book` its creation bonus picks come from, in display order; `None` for a
    /// class without them.
    pub fn creation_trees(&self, book: &TalentBook) -> Option<Vec<TreeId>> {
        let bonus = self.creation_bonus.as_ref()?;
        let mut trees: Vec<TreeId> = (bonus.trees.iter())
            .filter_map(|t| book.tree_id(t))
            .collect();
        trees.sort();
        Some(trees)
    }

    /// Checks its level table against `book` (once the talents are loaded; nothing to check
    /// against a book without a class tree, whose class tables give nothing): every talent it
    /// names is in the book, and every tree of its creation bonus is a tree that is no class tree.
    pub(super) fn check_table(&self, book: &TalentBook) -> Result<(), ContentError> {
        let err = |m: String| ContentError::new(&self.file, format!("class `{}`: {m}", self.id));
        check_rows(&err, &self.abilities, book)?;
        if !book.has_class_tree() {
            return Ok(());
        }
        for tree in self.creation_bonus.iter().flat_map(|b| &b.trees) {
            if book.tree_id(tree).is_none() {
                return Err(err(format!("creation_bonus: unknown tree `{tree}`")));
            }
        }
        Ok(())
    }
}

/// The class actives: what a class ability with an active effect
/// does when it is used from the abilities menu, each its own rule (`world/classes/class_ability.rs`).
/// The ability that has one is named by its id (`use:rage`, `use:smite:E`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassActive {
    /// Fly into a rage: the rage's status (Raging), then what it `follows` into.
    Rage,
    /// A roar, for rage, that frightens the hostiles who hear and see you unless they keep
    /// their nerve (the berserker's War cry, `world/classes/war_cry.rs`).
    WarCry,
    /// Hit points back by the level, then a cooldown (the paladin's Lay on hands).
    LayOnHands,
    /// A blow of holy wrath in a direction with dice more damage, for zeal (`world/classes/smite.rs`).
    Smite,
    /// A kick at every hostile beside the player for the time of one, for stamina (the ascetic's
    /// Roundhouse, `world/classes/ascetic.rs`).
    Roundhouse,
    /// An unarmed blow in a direction that leaves a wounded foe Stunned, for stamina (the
    /// ascetic's Stunning strike).
    StunningStrike,
    /// An unarmed blow in a direction that leaves a wound bleeding, for stamina.
    QuiveringPalm,
    /// Light on the feet for stamina, taking no time: the next action at half its price (the
    /// ascetic's Step of the wind, `world/classes/ascetic.rs`).
    StepOfTheWind,
    /// What clouds the mind or holds the body ended at once, for stamina, taking no time (the
    /// ascetic's Stillness, on Still mind, `world/classes/ascetic.rs`).
    Stillness,
    /// A rush to a hostile the player sees, ending beside it with a blow, provoking no free
    /// blows on the way, for stamina by the distance (the warrior's Charge, `world/classes/charge.rs`).
    Charge,
    /// The companion set on a creature the player sees, savage, for stamina (the ranger's Sic 'em,
    /// `world/allies/sic.rs`).
    Sic,
    /// A minute's prayer that lifts an unholy room's effect for good, or gives an altar to the
    /// player's goodly faith, for mana (the priest's and the paladin's Consecrate,
    /// `world/classes/rite.rs`).
    Consecrate,
    /// Consecrate's wicked mirror: a minute's dark rite that gives an altar to the player's
    /// wicked faith, for mana (the wicked priest's Defile, `world/classes/defile.rs`).
    Defile,
    /// A minute's kneeling rite that hallows the ground about the priest for an hour, for mana:
    /// no foe sets foot in it and wounds and mind mend there faster (`world/classes/sanctuary.rs`).
    Sanctuary,
    /// A loud cackle that holds every hex of the witch's on the creatures she sees a degree
    /// longer (the witch's Cackle, `world/classes/witch.rs`).
    Cackle,
    /// An hour's sitting that brings a new familiar when the witch has none (the witch's Call
    /// familiar, given by Familiar, `world/allies/familiar.rs`).
    CallFamiliar,
    /// A word that springs the lock of a door or chest open, for mana (the wizard's Knock).
    Knock,
    /// A careful look that tells a thing the player carries for what it is, as the scroll of
    /// identify would (the merchant's Merchant's eye).
    MerchantsEye,
    /// An ingot set on a heap of stones beside the player in an hour: a makeshift anvil, for
    /// good (the craftsperson's Field forge, `world/crafting/field_forge.rs`).
    FieldForge,
    /// A damaged thing the player carries mended in the field, without an anvil, by a check that
    /// destroys nothing (the craftsperson's Make do and mend, `world/crafting/make_do.rs`).
    MakeDo,
    /// A trap rigged on a cell beside the player, from the rig list then a direction (the
    /// craftsperson's Trapwright, `world/crafting/rig.rs`, `rig:tripwire:E`).
    Rig,
}

impl ClassActive {
    /// Every active, in menu order.
    pub const ALL: &[ClassActive] = &[
        ClassActive::Rage,
        ClassActive::WarCry,
        ClassActive::Charge,
        ClassActive::LayOnHands,
        ClassActive::Smite,
        ClassActive::Roundhouse,
        ClassActive::StunningStrike,
        ClassActive::QuiveringPalm,
        ClassActive::StepOfTheWind,
        ClassActive::Stillness,
        ClassActive::Sic,
        ClassActive::Consecrate,
        ClassActive::Defile,
        ClassActive::Sanctuary,
        ClassActive::Cackle,
        ClassActive::CallFamiliar,
        ClassActive::Knock,
        ClassActive::MerchantsEye,
        ClassActive::FieldForge,
        ClassActive::MakeDo,
        ClassActive::Rig,
    ];

    /// Its id: the id of the class ability that has it, and its replay text (`use:rage`).
    pub const fn id(self) -> &'static str {
        match self {
            ClassActive::Rage => "rage",
            ClassActive::WarCry => "war_cry",
            ClassActive::Charge => "charge",
            ClassActive::LayOnHands => "lay_on_hands",
            ClassActive::Smite => "smite",
            ClassActive::Roundhouse => "roundhouse",
            ClassActive::StunningStrike => "stunning_strike",
            ClassActive::QuiveringPalm => "quivering_palm",
            ClassActive::StepOfTheWind => "step_of_the_wind",
            ClassActive::Stillness => "stillness",
            ClassActive::Sic => "sic",
            ClassActive::Consecrate => "consecrate",
            ClassActive::Defile => "defile",
            ClassActive::Sanctuary => "sanctuary",
            ClassActive::Cackle => "cackle",
            ClassActive::CallFamiliar => "call_familiar",
            ClassActive::Knock => "knock",
            ClassActive::MerchantsEye => "merchants_eye",
            ClassActive::FieldForge => "field_forge",
            ClassActive::MakeDo => "make_do_and_mend",
            ClassActive::Rig => "trapwright",
        }
    }

    /// The active with id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }

    /// Whether it asks for a direction before it is used.
    pub const fn aimed(self) -> bool {
        matches!(
            self,
            ClassActive::Smite
                | ClassActive::StunningStrike
                | ClassActive::QuiveringPalm
                | ClassActive::Knock
                | ClassActive::FieldForge
        )
    }

    /// Whether it is a blow of the bare hand (refused, no time, with a weapon in hand): the
    /// ascetic's Stunning strike and Quivering palm (`World::palm_blow`).
    pub const fn bare_handed(self) -> bool {
        matches!(
            self,
            ClassActive::StunningStrike | ClassActive::QuiveringPalm
        )
    }

    /// Whether it is a blow aimed at someone in its direction (refused with nobody hostile
    /// there); Knock is aimed at a lock instead, Field forge at open ground.
    pub const fn strikes(self) -> bool {
        self.aimed() && !matches!(self, ClassActive::Knock | ClassActive::FieldForge)
    }

    /// Whether it asks for a cell before it is used (`use:sic:12,5`, `use:charge:12,5`).
    pub const fn aims_cell(self) -> bool {
        matches!(self, ClassActive::Sic | ClassActive::Charge)
    }

    /// Whether it asks for a stack the player carries before it is used
    /// (`use:merchants_eye:c`, `use:make_do_and_mend:c`).
    pub const fn aims_item(self) -> bool {
        matches!(self, ClassActive::MerchantsEye | ClassActive::MakeDo)
    }

    /// Whether it asks for a rig, then a direction, before it is used (the craftsperson's
    /// Trapwright: [`crate::action::Action::Rig`], `rig:tripwire:E`).
    pub const fn aims_rig(self) -> bool {
        matches!(self, ClassActive::Rig)
    }

    /// Whether it takes no time at all (Step of the wind, Stillness): its [`ClassActive::cost`]
    /// then names only the statuses that block it.
    pub const fn takes_no_time(self) -> bool {
        matches!(self, ClassActive::StepOfTheWind | ClassActive::Stillness)
    }

    /// What it costs, as an action of this kind (`data/actions.toml`).
    pub const fn cost(self) -> ActionKind {
        match self {
            ClassActive::Rage | ClassActive::WarCry | ClassActive::Sic => ActionKind::Wait,
            // For one's own sake, striking no foe: what blocks holding back blocks them (Raging).
            // Both take no time (`takes_no_time`).
            ClassActive::StepOfTheWind | ClassActive::Stillness => ActionKind::HoldBack,
            ClassActive::Smite | ClassActive::StunningStrike | ClassActive::QuiveringPalm => {
                ActionKind::Melee
            }
            ClassActive::Roundhouse => ActionKind::Kick,
            ClassActive::LayOnHands
            | ClassActive::Consecrate
            | ClassActive::Defile
            | ClassActive::Sanctuary
            | ClassActive::Cackle
            | ClassActive::Knock => ActionKind::Cast,
            // A run of steps: what blocks a step blocks it (the blow at its end comes free).
            ClassActive::Charge => ActionKind::Step,
            ClassActive::MerchantsEye => ActionKind::Read,
            // A turn of it; setting the block takes the talent's seconds (`world/crafting/field_forge.rs`).
            ClassActive::FieldForge => ActionKind::Craft,
            // A turn of it; a mend takes its `seconds` of them (`world/crafting/make_do.rs`).
            ClassActive::MakeDo => ActionKind::Craft,
            // A turn of it; a rig takes its `seconds` of them (`world/crafting/rig.rs`).
            ClassActive::Rig => ActionKind::Craft,
            // A turn of it; the ritual takes `call_turns` of them (`world/allies/familiar.rs`).
            ClassActive::CallFamiliar => ActionKind::CallFamiliar,
        }
    }
}

/// The built-in class files of `files` without their level tables (for tests of talents, which
/// those would put abilities in the way of).
#[cfg(test)]
pub fn strip_tables(files: &mut super::ContentFiles) {
    let classes: Vec<(String, String)> = (files.table("classes"))
        .map(|(path, text)| {
            let mut skipping = false;
            let mut kept = String::new();
            for line in text.lines() {
                if line.starts_with("abilities = [") {
                    skipping = true;
                }
                if !skipping {
                    kept.push_str(line);
                    kept.push('\n');
                }
                if skipping && line.starts_with(']') {
                    skipping = false;
                }
            }
            (path.to_string(), kept)
        })
        .collect();
    for (path, text) in classes {
        files.insert(&path, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "[[class]]\nid = \"wizard\"\nname = \"Wizard\"\ndescription = \"Books.\"\n";

    /// Parses `text` with the built-in weapon skills and one skill, `spellcraft`.
    fn parse(text: &str) -> Result<Vec<ClassDef>, ContentError> {
        let content = super::super::Content::builtin().expect("content");
        let skill = |k: &str| match k {
            "spellcraft" => Some(SkillId(0)),
            "knowledge" => Some(SkillId(1)),
            _ => None,
        };
        ClassDef::parse([("c", text)], skill, content.weapon_skills())
    }

    /// Skill scale slice 3 (#2840): `known_for` may name a weapon skill or style beside the
    /// skills; a class starts in its weapons, styles, and their choices.
    #[test]
    fn known_for_names_weapon_skills_and_a_class_starts_in_its_weapons() {
        let content = super::super::Content::builtin().expect("content");
        let table = content.weapon_skills();
        let id = |name: &str| table.id(name).expect(name);
        let text = format!(
            "{ONE}known_for = [\"spellcraft\", \"staves\"]\nweapon_skills = {{ staves = 10 }}\n\
             styles = {{ sniper = 10 }}\nweapon_skill_choice = [{{ daggers = 10 }}, {{ slings = 10 }}]\n"
        );
        let wizard = &parse(&text).expect("valid")[0];
        assert_eq!(wizard.known_for, [SkillId(0)]);
        assert_eq!(wizard.known_for_weapons, [id("staves")]);
        assert!(wizard.is_known_for_weapon(id("staves")));
        assert!(!wizard.is_known_for_weapon(id("daggers")));
        for name in ["staves", "sniper", "daggers", "slings"] {
            assert!(wizard.starts_in(id(name)), "{name}");
        }
        assert!(!wizard.starts_in(id("long_blades")));
        let text = format!("{ONE}known_for = [\"juggling\"]\n");
        let err = parse(&text).expect_err("unknown").message;
        assert!(err.contains("known_for: unknown skill `juggling`"), "{err}");
    }

    #[test]
    fn classes_read_adjustments_and_refuse_bad_ones() {
        let text = format!(
            "{ONE}stats = {{ intelligence = \"2d2+1\", toughness = \"-1d2\", willpower = 1 }}\n"
        );
        let classes = parse(&text).expect("valid");
        assert!(classes[0].skills.is_empty());
        assert!(classes[0].known_for.is_empty(), "unless named");
        let text = format!(
            "{ONE}skills = {{ spellcraft = \"2d6+10\", knowledge = 5 }}\n\
             known_for = [\"spellcraft\"]\n"
        );
        let wizard = &parse(&text).expect("valid")[0];
        assert_eq!(wizard.known_for.as_slice(), &[SkillId(0)][..]);
        assert!(wizard.is_known_for(SkillId(0)) && !wizard.is_known_for(SkillId(1)));
        assert!(wizard.trains(SkillId(1)));
        assert!(classes[0].optional_skills.is_empty(), "unless named");
        let text = format!(
            "{ONE}skills = {{ spellcraft = \"2d6+10\" }}\n\
             optional_skills = {{ knowledge = {{ chance = 30, dice = \"2d4\" }} }}\n"
        );
        assert_eq!(
            parse(&text).expect("valid")[0].optional_skills,
            [OptionalSkill {
                skill: SkillId(1),
                chance: 30,
                dice: "2d4".parse().expect("dice"),
            }]
        );
        let text = format!("{ONE}skills = {{ spellcraft = \"2d6+10\" }}\n");
        let wizard = parse(&text).expect("valid");
        assert_eq!(
            wizard[0].skills,
            [(SkillId(0), "2d6+10".parse().expect("dice"))]
        );
        assert_eq!(classes[0].stats[Stat::Intelligence].to_string(), "2d2+1");
        assert_eq!(classes[0].stats[Stat::Toughness].to_string(), "-1d2");
        assert_eq!(classes[0].stats[Stat::Willpower], Dice::fixed(1));
        assert!(classes[0].stats[Stat::Strength].is_zero());
        assert!(classes[0].weapon_skills.is_empty() && classes[0].weapon_skill_choice.is_empty());
        let text = format!(
            "{ONE}weapon_skills = {{ staves = 10 }}\n\
             weapon_skill_choice = [{{ daggers = \"1d11+9\" }}, {{ slings = 10, thrown = 10 }}]\n"
        );
        let wizard = &parse(&text).expect("valid")[0];
        assert_eq!(wizard.weapon_skills.len(), 1);
        assert_eq!(wizard.weapon_skill_choice.len(), 2);
        assert_eq!(wizard.weapon_skill_choice[1].len(), 2);
        assert!(wizard.styles.is_empty() && wizard.style_choice.is_empty());
        let text = format!(
            "{ONE}styles = {{ staff_fighter = 10 }}\n\
             style_choice = [{{ duelist = \"1d11+9\" }}, {{ great_weapon = 10 }}]\n"
        );
        let wizard = &parse(&text).expect("valid")[0];
        assert_eq!(wizard.styles.len(), 1);
        assert_eq!(wizard.style_choice.len(), 2);
        for (text, why) in [
            (
                format!("{ONE}stats = {{ cunning = 1 }}\n"),
                "unknown stat `cunning`",
            ),
            (format!("{ONE}{ONE}"), "duplicate class id `wizard`"),
            ("class = []\n".into(), "at least one class"),
            (
                format!("{ONE}known_for = [\"necromancy\"]\n"),
                "known_for: unknown skill `necromancy`",
            ),
            (
                format!("{ONE}optional_skills = {{ necromancy = {{ chance = 5, dice = 3 }} }}\n"),
                "optional_skills: unknown skill `necromancy`",
            ),
            (
                format!("{ONE}skills = {{ necromancy = 5 }}\n"),
                "class `wizard`: skills: unknown skill `necromancy`",
            ),
            (
                format!("{ONE}weapon_skills = {{ wands = 10 }}\n"),
                "class `wizard`: unknown weapon skill `wands`",
            ),
            (
                format!("{ONE}weapon_skills = {{ duelist = 10 }}\n"),
                "`duelist` is a fighting style: classes give styles in `styles`",
            ),
            (
                format!("{ONE}styles = {{ staves = 10 }}\n"),
                "`staves` is a weapon skill, not a fighting style",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    /// A class adds no hit points, mana, experience cost, skill rolls, or bonus talent picks
    /// (#2807): the race carries hit points, mana, and the experience cost, every level gives
    /// everyone the same base rolls and picks, and a class file naming one is refused.
    #[test]
    fn classes_refuse_hp_mana_experience_rolls_and_bonus_talents() {
        for (field, line) in [
            ("hp", "hp = 4"),
            ("mana", "mana = 8"),
            ("experience", "experience = 125"),
            ("rolls", "rolls = 3"),
            ("bonus_talents", "bonus_talents = { levels = [10] }"),
        ] {
            let err = match parse(&format!("{ONE}{line}\n")) {
                Ok(_) => panic!("`{line}` is accepted"),
                Err(e) => e.to_string(),
            };
            assert!(
                err.contains(&format!("unknown field `{field}`")),
                "{line}: {err}"
            );
        }
    }

    /// A class's schools are its school skills' starting dice (the spell difficulty design §8):
    /// the `affinity` table is refused.
    #[test]
    fn a_class_file_with_affinity_is_refused() {
        let err = match parse(&format!("{ONE}affinity = {{ evocation = 2 }}\n")) {
            Ok(_) => panic!("`affinity` is accepted"),
            Err(e) => e.to_string(),
        };
        assert!(err.contains("unknown field `affinity`"), "{err}");
    }

    /// No built-in class lowers a stat (#1800): every adjustment rolls 0 or more.
    #[test]
    fn built_in_classes_give_no_stat_penalties() {
        let content = super::super::Content::builtin().expect("content");
        for class in content.classes() {
            for (stat, dice) in class.stats.iter() {
                assert!(dice.min() >= 0, "{} {stat:?} {dice}", class.id);
            }
        }
    }

    /// The built-in content with the aristocrat's file changed by `edit`, loaded.
    fn with_aristocrat(
        edit: impl Fn(&str) -> String,
    ) -> Result<super::super::Content, ContentError> {
        let mut files = super::super::ContentFiles::builtin();
        let path = "data/classes/12-aristocrat.toml";
        let text = files
            .table("classes")
            .find(|(p, _)| *p == path)
            .expect("aristocrat")
            .1;
        let text = edit(text);
        files.insert(path, &text);
        super::super::Content::load(&files)
    }

    #[test]
    fn level_tables_name_known_talents_in_order() {
        let content = with_aristocrat(|t| t.to_string()).expect("built-in");
        let aristocrat = content.class("aristocrat").expect("aristocrat");
        let book = content.talents();
        let at = |level| -> Vec<&str> {
            (aristocrat.abilities_to(book, level, "human").into_iter())
                .map(|t| book.get(t).id.as_str())
                .collect()
        };
        // Level 1's (Family wealth, #1404; the Stipend, #1405) and nothing more (#3040).
        assert_eq!(at(5), ["family_wealth", "stipend"]);
        let e = with_aristocrat(|t| t.replacen("\"stipend\"", "\"stipen\"", 1)).unwrap_err();
        let why = "abilities: unknown talent `stipen`";
        assert!(e.message.contains(why), "{why}: {}", e.message);
        // Rows out of order are read by level, lowest first.
        let content = with_aristocrat(|t| {
            t.replacen(
                "level = 1, talent = \"family_wealth\"",
                "level = 9, talent = \"family_wealth\"",
                1,
            )
        })
        .expect("rows in any order");
        let aristocrat = content.class("aristocrat").expect("aristocrat");
        let levels: Vec<u8> = aristocrat.abilities.iter().map(|(l, _)| *l).collect();
        assert!(levels.windows(2).all(|w| w[0] <= w[1]), "{levels:?}");
        // A row comes only once its level is reached.
        let book = content.talents();
        let wealth = |level| {
            (aristocrat.abilities_to(book, level, "human").into_iter())
                .any(|t| book.get(t).id == "family_wealth")
        };
        assert!(!wealth(8) && wealth(9));
    }

    /// A class with raced rows names each race it allows in exactly one of them (#3113): a race
    /// left out, or named twice, is refused.
    #[test]
    fn a_class_with_raced_rows_must_name_every_race() {
        let wizard = |edit: &dyn Fn(&str) -> String| {
            let mut files = super::super::ContentFiles::builtin();
            files.edit_table("classes", |text| match text.contains("id = \"wizard\"") {
                true => edit(text),
                false => text.to_string(),
            });
            super::super::Content::load(&files)
        };
        wizard(&|t| t.to_string()).expect("the built-in wizard names every race once");
        let goblin = "{ level = 1, talent = \"evil_eye\", races = [\"goblin\"] },";
        let left_out = wizard(&|t| t.replacen(goblin, "", 1));
        let twice =
            wizard(&|t| t.replacen("races = [\"goblin\"]", "races = [\"goblin\", \"elf\"]", 1));
        for (result, race) in [(left_out, "goblin"), (twice, "elf")] {
            let e = result.expect_err("refused");
            assert!(
                e.message.contains(&format!("race `{race}` is named by")),
                "{}",
                e.message
            );
        }
    }

    #[test]
    fn the_paladin_and_priest_tables_hold_no_removed_ability() {
        // #2925: Communion with the dark and Holy radiance are gone, code and all.
        let content = super::super::Content::builtin().expect("content");
        for class in ["paladin", "priest"] {
            let table = &content.class(class).expect(class).abilities;
            for removed in ["communion", "holy_radiance"] {
                assert!(
                    !table.iter().any(|(_, t)| t == removed),
                    "{class} still lists {removed}"
                );
            }
        }
    }
}
