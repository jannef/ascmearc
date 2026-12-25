//! Classes (`assets/data/classes/`, one file per class): the third
//! choice of a new run. A class adjusts the starting scores, by fixed numbers or dice, trains the
//! character in skills, by dice, says how easily it learns each skill (`affinity`), and gives starting ranks in weapon skills
//! and fighting styles: some always, and perhaps one set of a
//! choice, rolled when the character is made. Its `kit` is what the character starts with
//! ([`super::kit`]).
//!
//! Its level table names the **class abilities** each level gives,
//! talents of the class tree (`data/talents/`, given, never picked) or ordinary talents the class
//! hands out. The talents it names are checked once the talents are loaded
//! ([`Ref`]).
//!
//! The classes are offered in path order: the files are named `NN-id.toml`, so the number keeps
//! the order (adventurers first, then everyday folk) and a new class picks its place.

use super::affinity::{Affinities, SkillRef};
use super::faith::FaithDef;
use super::kit::{Kit, KitLineSpec, RandomScrolls, RandomScrollsSpec};
use super::race::{RaceDef, Races};
use super::skill::{OptionalSkill, OptionalSpec};
use super::table::{Keyed, Ref, Table};
use super::weapon_skill::Ranked;
use super::{ActionKind, Content, ContentError, TalentBook, TalentId, TreeId, WeaponSkillId};
use super::{SkillDef, WeaponSkillDef};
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
    skills: Keyed<SkillDef, Dice>,
    #[serde(default)]
    affinity: BTreeMap<String, i32>,
    #[serde(default)]
    optional_skills: Keyed<SkillDef, OptionalSpec>,
    skill_choice: Option<SkillChoiceSpec>,
    #[serde(default)]
    creation_talents: u8,
    creation_bonus: Option<CreationBonus>,
    #[serde(default)]
    weapon_skills: WeaponsSpec,
    #[serde(default)]
    weapon_skill_choice: Vec<Keyed<WeaponSkillDef, Dice>>,
    #[serde(default)]
    styles: Keyed<WeaponSkillDef, Dice>,
    #[serde(default)]
    style_choice: Vec<Keyed<WeaponSkillDef, Dice>>,
    #[serde(default)]
    kit: Vec<KitLineSpec>,
    random_scrolls: Option<RandomScrollsSpec>,
    #[serde(default)]
    abilities: Vec<AbilitySpec>,
    #[serde(default)]
    practises: Vec<String>,
    school_dice: Option<Dice>,
    #[serde(default, deserialize_with = "Ref::<RaceDef>::names")]
    races_not: Vec<String>,
    #[serde(default)]
    hidden: bool,
    faith: Option<Ref<FaithDef>>,
}

/// `{ long_blades = 20 }`; a calling's may be of whatever its creature attacks with,
/// `{ attack = 20 }`.
#[derive(Default, Deserialize)]
struct WeaponsSpec {
    attack: Option<Dice>,
    #[serde(flatten)]
    named: Keyed<WeaponSkillDef, Dice>,
}

/// `{ skills = ["alchemy", "metalcraft"], dice = "2d4+4" }`: one of the skills, picked at
/// random, by the dice.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillChoiceSpec {
    #[serde(deserialize_with = "Ref::<super::SkillDef>::once")]
    skills: Vec<SkillId>,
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

/// `{ level = 6, talent = "pack_mule" }`: at that level the class gives that talent; with
/// `races = ["elf", "drow"]`, only to those races (a raced row).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AbilitySpec {
    level: u8,
    #[serde(deserialize_with = "Ref::<super::TalentDef>::name")]
    talent: String,
    #[serde(default, deserialize_with = "Ref::<RaceDef>::some_names")]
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
    #[serde(deserialize_with = "Ref::<super::TreeDef>::names")]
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

/// What a level's skill rolls go to where nobody chooses (`practises`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Practised {
    /// Whatever it attacks with (`"attack"`).
    Attack,
    Skill(SkillRef),
}

/// A class, in the order offered; or a calling, a creature's ([`Content::callings`]).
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
    /// How easily it learns each skill.
    pub affinity: Affinities,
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
    /// A calling's own ranks in the skill of its creature's own weapon, whatever that is
    /// (`weapon_skills`' `attack`).
    pub attack_skill: Option<Dice>,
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
    /// Its raced rows (`races` on a row): each talent given only to those races, by
    /// race id, in table order.
    pub raced: Vec<(String, Vec<String>)>,
    /// What its levels' skill rolls go to where nobody chooses, each to mastery before the next
    /// (a calling's; none: [`crate::world::Actor::grow_to`]'s own order).
    pub practises: Vec<Practised>,
    /// The dice by which a raced row that gives a spell trains the spell's school, added to
    /// [`ClassDef::skills`]'s (`school_dice`; none: no school).
    pub school_dice: Option<Dice>,
    /// The races that may not take it, by id (no goblin paladin).
    pub races_not: Vec<String>,
    /// Never offered at character creation (the everyday folk, for now); still taken by
    /// `--character` and a scenario's own character.
    pub hidden: bool,
    /// The faith its character starts professing, at piety 0 with the gifts of `heard` (the
    /// berserker's Howl; the stages design §3.4), as written; resolved into `faith`.
    pub(super) faith_spec: Option<Ref<FaithDef>>,
    /// That faith, once the faiths are resolved (`content/faith.rs`); `None`: faithless.
    pub faith: Option<super::FaithId>,
    /// The file it was read from, for the errors of [`ClassDef::check_races`].
    pub(super) file: String,
}

super::table::record!(ClassDef = "class");

impl ClassDef {
    /// Parses the class table (`data/classes/*.toml`, or a single `data/classes.toml`), given
    /// as its files in path order: the classes in that order, naming the skills and weapon skills
    /// of `content`.
    pub(super) fn parse<'a>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        content: &Content,
    ) -> Result<Table<Self>, ContentError> {
        let mut list: Table<ClassDef> = Table::default();
        let mut last = "data/classes/";
        for (file, text) in files {
            last = file;
            let err = |m: String| ContentError::new(file, m);
            let parsed: ClassFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            for spec in parsed.class {
                list.push(file, Self::resolve(file, spec, content)?)?;
            }
        }
        if list.is_empty() {
            return Err(ContentError::new(last, "at least one class is required"));
        }
        Ok(list)
    }

    /// One class of `file`, checked.
    fn resolve(file: &str, spec: ClassSpec, content: &Content) -> Result<Self, ContentError> {
        let weapon_table = &content.weapon_skills;
        let err = |m: String| ContentError::new(file, m);
        let id = &spec.id;
        let stats = adjustments(&spec.stats);
        let skills = skills::grants(spec.skills.0);
        let affinity = Affinities::resolve(&spec.affinity, content)
            .map_err(|m| err(format!("class `{id}`: {m}")))?;
        let optional_skills = super::skill::optional_skills(spec.optional_skills);
        let skill_choice = match spec.skill_choice {
            None => None,
            Some(choice) => {
                let mut picks = choice.skills;
                if let Some(&own) = picks.iter().find(|&&p| skills.iter().any(|&(s, _)| s == p)) {
                    let name = &content.skill(own).id;
                    return Err(err(format!(
                        "class `{id}`: skill_choice: `{name}` is one of its skills"
                    )));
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
        let ranks = |data: &Keyed<WeaponSkillDef, Dice>, ranked| {
            (weapon_table.starting_values(&data.0, ranked))
                .map_err(|m| err(format!("class `{id}`: {m}")))
        };
        let choice = |sets: &[Keyed<WeaponSkillDef, Dice>], ranked| {
            (sets.iter())
                .map(|set| ranks(set, ranked))
                .collect::<Result<Vec<_>, _>>()
        };
        let weapon_skills = ranks(&spec.weapon_skills.named, Ranked::Weapons)?;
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
        let practises = (spec.practises.iter())
            .map(|name| {
                let skill = (content.skill_id(name).map(SkillRef::Skill))
                    .or_else(|| weapon_table.id(name).map(SkillRef::Weapon));
                match name.as_str() {
                    "attack" => Ok(Practised::Attack),
                    _ => (skill.map(Practised::Skill))
                        .ok_or_else(|| err(format!("class `{id}`: practises: no skill `{name}`"))),
                }
            })
            .collect::<Result<_, _>>()?;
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
        Ok(ClassDef {
            id: spec.id,
            name: spec.name,
            description: spec.description,
            stats,
            alignment: spec.alignment,
            skills,
            affinity,
            optional_skills,
            skill_choice,
            creation_talents: spec.creation_talents,
            creation_bonus: spec.creation_bonus,
            weapon_skills,
            attack_skill: spec.weapon_skills.attack,
            weapon_skill_choice,
            styles,
            style_choice,
            kit_spec: spec.kit,
            kit: Kit::default(),
            random_scrolls_spec: spec.random_scrolls,
            random_scrolls: None,
            abilities,
            raced,
            practises,
            school_dice: spec.school_dice,
            races_not: spec.races_not,
            hidden: spec.hidden,
            faith_spec: spec.faith,
            faith: None,
            file: file.to_string(),
        })
    }

    /// Refuses what a calling would leave unread: the choices, the dice, and the kit of a new
    /// character (a creature's gear is its template's).
    pub(super) fn check_calling(&self) -> Result<(), ContentError> {
        let unread = [
            ("optional_skills", !self.optional_skills.is_empty()),
            ("skill_choice", self.skill_choice.is_some()),
            ("weapon_skill_choice", !self.weapon_skill_choice.is_empty()),
            ("style_choice", !self.style_choice.is_empty()),
            ("creation_talents", self.creation_talents != 0),
            ("creation_bonus", self.creation_bonus.is_some()),
            ("kit", !self.kit_spec.is_empty()),
            ("random_scrolls", self.random_scrolls_spec.is_some()),
            ("school_dice", self.school_dice.is_some()),
            ("races_not", !self.races_not.is_empty()),
            ("hidden", self.hidden),
            ("alignment", self.alignment != 0),
            ("faith", self.faith_spec.is_some()),
            ("races", !self.raced.is_empty()),
        ];
        match unread.iter().find(|(_, given)| *given) {
            Some((field, _)) => {
                let m = format!("calling `{}`: `{field}` is a player's class's", self.id);
                Err(ContentError::new(&self.file, m))
            }
            None => Ok(()),
        }
    }

    /// Refuses what only a calling has, then checks the races its `races_not` and raced rows name
    /// against `races` (once the races are read); and, when it has raced rows, that each race it
    /// allows (all but `races_not`) is named by exactly one of them.
    pub(super) fn check_races(&self, races: &Races) -> Result<(), ContentError> {
        let err = |m: String| ContentError::new(&self.file, format!("class `{}`: {m}", self.id));
        if self.attack_skill.is_some() || !self.practises.is_empty() {
            return Err(err("`attack` and `practises` are a calling's".into()));
        }
        if self.raced.is_empty() {
            return Ok(());
        }
        for race in races.offered().filter(|r| !self.races_not.contains(&r.id)) {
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
    /// without `school_dice`, a raced row for the race, or a spell.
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
        let school = content.spell(spell.id()).school;
        Some((content.skill_id(school.id())?, dice))
    }

    /// Why a character of `race` may not take it, in words (`a goblin cannot be a paladin`);
    /// `None` when they may. Hidden classes are not refused here: they are only left out of
    /// character creation ([`ClassDef::offered_to`]).
    pub fn refuses(&self, race: &RaceDef) -> Option<String> {
        let a = |noun: String| format!("{} {noun}", article(&noun));
        (self.races_not.contains(&race.id)).then(|| {
            format!(
                "{} cannot be {}",
                a(race.name.to_lowercase()),
                a(self.name.to_lowercase())
            )
        })
    }

    /// Whether character creation offers it to a character of `race`: not hidden and not
    /// refused.
    pub fn offered_to(&self, race: &RaceDef) -> bool {
        !self.hidden && self.refuses(race).is_none()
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
    /// A blow of holy wrath in a direction with dice more damage, for stamina (`world/classes/smite.rs`).
    Smite,
    /// Holy wrath on, for a turn's stamina and mana every turn it lasts, or off again, taking no
    /// time (the Mynster's gift, `world/classes/holy_wrath.rs`).
    HolyWrath,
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
    /// A loud cackle that holds every hex of the witch's on the creatures she sees a degree
    /// longer (the witch's Cackle, `world/classes/witch.rs`).
    Cackle,
}

impl ClassActive {
    /// Every active, in menu order.
    pub const ALL: &[ClassActive] = &[
        ClassActive::Rage,
        ClassActive::WarCry,
        ClassActive::Charge,
        ClassActive::LayOnHands,
        ClassActive::Smite,
        ClassActive::HolyWrath,
        ClassActive::Roundhouse,
        ClassActive::StunningStrike,
        ClassActive::QuiveringPalm,
        ClassActive::StepOfTheWind,
        ClassActive::Stillness,
        ClassActive::Sic,
        ClassActive::Cackle,
    ];

    /// Its id: the id of the class ability that has it, and its replay text (`use:rage`).
    pub const fn id(self) -> &'static str {
        match self {
            ClassActive::Rage => "rage",
            ClassActive::WarCry => "war_cry",
            ClassActive::Charge => "charge",
            ClassActive::LayOnHands => "lay_on_hands",
            ClassActive::Smite => "smite",
            ClassActive::HolyWrath => "holy_wrath",
            ClassActive::Roundhouse => "roundhouse",
            ClassActive::StunningStrike => "stunning_strike",
            ClassActive::QuiveringPalm => "quivering_palm",
            ClassActive::StepOfTheWind => "step_of_the_wind",
            ClassActive::Stillness => "stillness",
            ClassActive::Sic => "sic",
            ClassActive::Cackle => "cackle",
        }
    }

    /// The active with id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }

    /// Whether it asks for a direction before it is used: a blow at someone there (refused with
    /// nobody hostile there).
    pub const fn aimed(self) -> bool {
        matches!(
            self,
            ClassActive::Smite | ClassActive::StunningStrike | ClassActive::QuiveringPalm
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

    /// Whether it asks for a cell before it is used (`use:sic:12,5`, `use:charge:12,5`).
    pub const fn aims_cell(self) -> bool {
        matches!(self, ClassActive::Sic | ClassActive::Charge)
    }

    /// Whether it takes no time at all (Step of the wind, Stillness): its [`ClassActive::cost`]
    /// then names only the statuses that block it.
    pub const fn takes_no_time(self) -> bool {
        matches!(self, ClassActive::StepOfTheWind | ClassActive::Stillness)
    }

    /// What it costs, as an action of this kind (`data/actions.toml`).
    pub const fn cost(self) -> ActionKind {
        match self {
            // Holy wrath ended takes no time (`World::holy_wrath`).
            ClassActive::Rage | ClassActive::WarCry | ClassActive::Sic | ClassActive::HolyWrath => {
                ActionKind::Wait
            }
            // For one's own sake, striking no foe: what blocks holding back blocks them (Raging).
            // Both take no time (`takes_no_time`).
            ClassActive::StepOfTheWind | ClassActive::Stillness => ActionKind::HoldBack,
            ClassActive::Smite | ClassActive::StunningStrike | ClassActive::QuiveringPalm => {
                ActionKind::Melee
            }
            ClassActive::Roundhouse => ActionKind::Kick,
            ClassActive::LayOnHands | ClassActive::Cackle => ActionKind::Cast,
            // A run of steps: what blocks a step blocks it (the blow at its end comes free).
            ClassActive::Charge => ActionKind::Step,
        }
    }
}

/// The built-in class files of `files` without their level tables (for tests of talents, which
/// those would put abilities in the way of).
#[cfg(test)]
pub fn strip_tables(files: &mut super::ContentFiles) {
    let classes: Vec<(String, String)> = (files.table("classes").chain(files.table("callings")))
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
    use crate::content::table::tests::read_table;
    use crate::test_support::{builtin, refused, refused_by};

    const ONE: &str = "[[class]]\nid = \"wizard\"\nname = \"Wizard\"\ndescription = \"Books.\"\n";

    fn parse(text: &str) -> Result<Table<ClassDef>, ContentError> {
        read_table(text, |files, content| ClassDef::parse(files, content))
    }

    /// The one class of [`ONE`] and `more`.
    fn wizard(more: &str) -> ClassDef {
        parse(&format!("{ONE}{more}\n")).expect(more)[0].clone()
    }

    /// Each row `(lines, message)`: a class with `lines` is refused so.
    fn refused_lines(rows: &[(&str, &str)]) {
        refused_by(|lines| parse(&format!("{ONE}{lines}\n")), rows);
    }

    fn skill(id: &str) -> SkillId {
        builtin().skill_id(id).expect(id)
    }

    /// `affinity` names skills, weapon skills, styles, and groups; what is in a group has the
    /// group's added to its own.
    #[test]
    fn an_affinity_is_a_skills_own_and_its_groups() {
        use crate::content::SkillRef;
        let content = builtin();
        let wizard =
            wizard("affinity = { all = 1, melee = -2, staves = 4, styles = 2, schools = 3 }");
        let weapon = |name: &str| SkillRef::Weapon(content.weapon_skills().id(name).expect(name));
        let frost = SkillRef::Spell(content.spell_id("frost").expect("a spell"));
        for (of, value) in [
            (SkillRef::Skill(skill("stealth")), 1),
            (SkillRef::Skill(skill("evocation")), 4),
            (frost, 4),
            (weapon("staves"), 3),
            (weapon("unarmed"), -1),
            (weapon("shield_bash"), -1),
            (weapon("bows"), 1),
            (weapon("duelist"), 3),
            (weapon("sniper"), 1),
        ] {
            assert_eq!(wizard.affinity.of(&content, of), value, "{of:?}");
        }
        refused_lines(&[
            (
                "affinity = { juggling = 1 }",
                "affinity: unknown skill `juggling`",
            ),
            (
                "affinity = { stealth = 7 }",
                "affinity: stealth 7 is not within -4 to 6",
            ),
            ("affinity = { stealth = 0 }", "affinity: stealth 0 is not"),
        ]);
    }
    #[test]
    fn a_class_reads_its_stats_and_skills() {
        let of = wizard(
            "stats = { intelligence = \"2d2+1\", toughness = \"-1d2\" }\n\
             skills = { spellcraft = \"2d6+10\" }\n\
             optional_skills = { knowledge = { chance = 30, dice = \"2d4\" } }",
        );
        assert_eq!(of.stats[Stat::Intelligence].to_string(), "2d2+1");
        assert_eq!(of.stats[Stat::Toughness].to_string(), "-1d2");
        assert!(of.stats[Stat::Strength].is_zero(), "unless named");
        let dice = |dice: &str| dice.parse::<Dice>().expect("dice");
        assert_eq!(of.skills, [(skill("spellcraft"), dice("2d6+10"))]);
        let knowledge = OptionalSkill {
            skill: skill("knowledge"),
            chance: 30,
            dice: dice("2d4"),
        };
        assert_eq!(of.optional_skills, [knowledge]);
    }

    /// Weapon skills and styles: what every one of the class has, and each choice of some.
    #[test]
    fn a_class_reads_its_weapon_skills_and_styles() {
        let of = wizard(
            "weapon_skills = { staves = 10 }\n\
             weapon_skill_choice = [{ daggers = \"1d11+9\" }, { slings = 10, thrown = 10 }]\n\
             styles = { staff_fighter = 10 }\n\
             style_choice = [{ duelist = \"1d11+9\" }, { great_weapon = 10 }]",
        );
        assert_eq!((of.weapon_skills.len(), of.styles.len()), (1, 1));
        let choices = of.weapon_skill_choice.iter().map(Vec::len);
        assert_eq!(choices.collect::<Vec<_>>(), [1, 2]);
        assert_eq!(of.style_choice.len(), 2);
    }

    #[test]
    fn bad_classes_are_refused() {
        refused_by(
            parse,
            &[
                (
                    format!("{ONE}{ONE}").as_str(),
                    "duplicate class id `wizard`",
                ),
                ("class = []\n", "at least one class"),
            ],
        );
        refused_lines(&[
            ("stats = { cunning = 1 }", "unknown stat `cunning`"),
            // The race carries hit points, mana, and the experience cost.
            ("hp = 4", "unknown field `hp`"),
            (
                "optional_skills = { juggling = { chance = 5, dice = 3 } }",
                "unknown skill `juggling`",
            ),
            ("skills = { juggling = 5 }", "unknown skill `juggling`"),
            (
                "skill_choice = { skills = [\"alchemy\", \"alchemy\"], dice = \"4\" }",
                "`alchemy` is listed twice",
            ),
            (
                "skills = { alchemy = 5 }\n\
                 skill_choice = { skills = [\"alchemy\", \"woodcraft\"], dice = \"4\" }",
                "skill_choice: `alchemy` is one of its skills",
            ),
            (
                "weapon_skills = { wands = 10 }",
                "unknown weapon skill `wands`",
            ),
            (
                "weapon_skills = { duelist = 10 }",
                "`duelist` is a fighting style: classes give styles in `styles`",
            ),
            (
                "styles = { staves = 10 }",
                "`staves` is a weapon skill, not a fighting style",
            ),
            (
                "abilities = [{ level = 1, talent = \"stipen\" }]",
                "unknown talent `stipen`",
            ),
        ]);
    }

    /// No built-in class lowers a stat: every adjustment rolls 0 or more.
    #[test]
    fn built_in_classes_give_no_stat_penalties() {
        let content = builtin();
        for class in content.classes() {
            for (stat, dice) in class.stats.iter() {
                assert!(dice.min() >= 0, "{} {stat:?} {dice}", class.id);
            }
        }
    }

    /// The rows are read by level, lowest first, whatever their order; each comes once its level is
    /// reached.
    #[test]
    fn a_classs_talents_come_level_by_level() {
        let content = builtin();
        let of = wizard(
            "abilities = [{ level = 9, talent = \"family_wealth\" }, \
             { level = 1, talent = \"stipend\" }]",
        );
        let book = content.talents();
        let at = |level| {
            let given = of.abilities_to(book, level, "human").into_iter();
            given.map(|t| &*book.get(t).id).collect::<Vec<_>>()
        };
        assert_eq!(at(8), ["stipend"]);
        assert_eq!(at(9), ["stipend", "family_wealth"]);
    }

    /// A class with raced rows names each race it allows in exactly one of them: a race
    /// left out, or named twice, is refused.
    #[test]
    fn a_class_with_raced_rows_must_name_every_race() {
        let content = builtin();
        let path = (content.classes().iter())
            .find(|c| c.id == "wizard")
            .map(|c| c.file.as_str())
            .expect("the wizard");
        let goblin = "{ level = 1, talent = \"evil_eye\", races = [\"goblin\"] },";
        let twice = goblin.replace("]", ", \"elf\"]");
        refused(&[
            (path, goblin, "", "race `goblin` is named by 0 raced rows"),
            (path, goblin, &twice, "race `elf` is named by 2 raced rows"),
        ]);
    }
}
