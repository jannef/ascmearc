//! Character creation: who the player is, made when a run
//! starts. A [`CharacterSpec`] is the choice — a race (`data/races.toml`), a gender, and a class
//! (`data/classes/`) — written `dwarf,female,warrior` on the command line. A [`Character`]
//! is what came of it in a run: the name, the choice, the stat the gender raised, the birth
//! date, and the birth sign (`data/horoscope.toml`).
//!
//! - **Name**: chosen with the character, or one of the race's names for the gender
//!   (`data/names.toml`) picked from the run seed ([`random_name`]: the stream
//!   `character/name/<race>,<gender>/<draw>`, so no other roll moves), at most [`MAX_NAME`]
//!   characters ([`check_name`]). A run told no name gets [`default_name`]: the scenario's own
//!   name for its own character, else the race's first random name. The rules never read it.
//! - **Age and birthday**: the age is uniform in the race's `age` range and the birthday
//!   (month, then day) uniform over the year, from the random stream `character/birth/<race>`.
//!   The birth date counts back from the run's start date, so the character is exactly that old
//!   on it ([`BirthDate::counted_back`]).
//! - **Birth sign**: the horoscope's sign of the birth year
//!   ([`Horoscope::sign_of_year`](crate::content::Horoscope::sign_of_year)); never chosen.
//! - **Starting scores**: [`AVERAGE`] plus the race's adjustment, plus the gender's (male:
//!   Strength +1; female: Dexterity +1; other: +1 to a stat picked from the run seed, see
//!   [`Gender::raises`]), plus the class's, plus the sign's animal's and element's, kept within
//!   [`SCORES`](crate::stats::SCORES).
//! - **Potentials**: the races file's `base_potential` plus the race's potential adjustment,
//!   kept within the same range, then multiplied by the race's `potential_percent` for the stat
//!   (rounded to the nearest, a half up; humans' 150), within the range again and never below
//!   the starting score; like every potential they are hidden from the player.
//! - **Dice**: adjustments may be dice ([`Dice`](crate::dice::Dice)), rolled from the stream
//!   `character/rolls/<race>,<gender>,<class>` in this order: the race's scores, the class's,
//!   the animal's, the element's (each in stat order), then the race's potentials, then the
//!   skills (below). Fixed numbers draw nothing.
//! - **Skills**: the race's and the class's skills, each by its dice, rolled
//!   after everything above (so they never change a score) in this order: the race's skills, the
//!   class's (each in skill order), then the race's extra class skill (`class_skill`, humans):
//!   one of the class's skills picked uniformly, then its dice. A skill both train sums the two.
//!   Every other skill is untrained, but for the class's and then the race's **optional skills**
//!   (ADOM-like; the half-elf's Bluff): each comes with its chance, then its dice, in skill
//!   order, from their own stream, `character/optional-skills/<race>,<gender>,<class>`, the
//!   class's first, so no other roll moves (a race's draws come after every class's); a skill
//!   the race or the class trains too sums the two. The race's extra class skill picks among
//!   the guaranteed ones only. Last, a class's **skill choice** (`skill_choice`, the
//!   commoner's one profession): one of its skills picked uniformly, then its dice, from its own
//!   stream, `character/skill-choice/<race>,<gender>,<class>`, so again nothing else moves.
//! - **Eyes**: the player's vision profile is the race's.
//! - **Weapon skills**: the race's starting ranks plus the class's,
//!   and one set of the class's `weapon_skill_choice` if it has one, at most 10 each. Dice
//!   among them are rolled from their own stream,
//!   `character/weapon-skills/<race>,<gender>,<class>`, in this order: the race's (in skill
//!   order), the class's, the pick of the choice (one draw), then the chosen set's; so the
//!   stat rolls above never move.
//! - **Fighting styles**: the class's starting ranks in styles, and
//!   one set of its `style_choice` if it has one, from yet another stream,
//!   `character/styles/<race>,<gender>,<class>`: the class's (in skill order), the pick of the
//!   choice, then the chosen set's; so neither the stats nor the weapon skills move. Styles
//!   raise the styles they default to, like weapon skills.
//! - **Starting kit**: what the class gives, then the race, then
//!   the birth sign, from yet another stream, `character/kit/<race>,<gender>,<class>`
//!   ([`crate::kit`]); a line may go only with a weapon skill or style the class trained (the
//!   picked choice included), so the kit follows those rolls without moving them.
//!
//! Everything follows from the content, the spec, the run seed, and the start date, so a run
//! (and its replay) is reproduced by its scenario, seed, and character.

use crate::alignment::Score;
use crate::content::{ClassDef, Content, CreatureId, RaceDef, ScenarioDef, Sign, WeaponSkillId};
use crate::kit::{self, Pack};
use crate::lang::Arg;
use crate::rng::Rng;
use crate::skills::{self, Skills};
use crate::stats::{self, AVERAGE, PerStat, Stat, Stats, adjusted};
use crate::time::{DAYS_PER_MONTH, GameTime, MONTHS_PER_YEAR};
use crate::weapon_skills::{self, WeaponSkills};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// The player's gender. It raises one stat by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
    Other,
}

impl Gender {
    /// Every gender, in the order offered.
    pub const ALL: [Gender; 3] = [Gender::Male, Gender::Female, Gender::Other];

    /// The gender as the languages know it (a phrase's, for its pronouns and agreement).
    pub fn spoken(self) -> crate::lang::Gender {
        match self {
            Gender::Male => crate::lang::Gender::Male,
            Gender::Female => crate::lang::Gender::Female,
            Gender::Other => crate::lang::Gender::Other,
        }
    }

    /// The id on the command line and in saves: `female`.
    pub const fn id(self) -> &'static str {
        match self {
            Gender::Male => "male",
            Gender::Female => "female",
            Gender::Other => "other",
        }
    }

    /// The name: `Female`.
    pub const fn name(self) -> crate::lang::MessageId {
        match self {
            Gender::Male => crate::msg::words::GENDER_MALE,
            Gender::Female => crate::msg::words::GENDER_FEMALE,
            Gender::Other => crate::msg::words::GENDER_OTHER,
        }
    }

    pub fn from_id(id: &str) -> Option<Gender> {
        Gender::ALL.into_iter().find(|g| g.id() == id)
    }

    /// The stat this gender raises by one in a run with `seed`: Strength for male, Dexterity
    /// for female, and for other a stat picked from the seed ([`other_stat`]).
    pub fn raises(self, seed: u64) -> Stat {
        match self {
            Gender::Male => Stat::Strength,
            Gender::Female => Stat::Dexterity,
            Gender::Other => other_stat(seed),
        }
    }
}

/// The stat the gender "other" raises in a run with `seed`: uniform over the stats, from the
/// random stream `character/gender` (`rng.rs`), so it never depends on the rest of the
/// character or on gameplay.
pub fn other_stat(seed: u64) -> Stat {
    let mut rng = Rng::stream(seed, "character/gender");
    Stat::ALL[rng.index(Stat::COUNT)]
}

/// What the player chooses: a race, a gender, and a class, by id, and the talents picked at
/// creation. Written `race,gender,class` (`dwarf,female,warrior`) on the command line (the
/// talents with `--talents`); an object with those fields in scenarios, replays, and saves.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterSpec {
    pub race: String,
    pub gender: Gender,
    pub class: String,
    /// The talents picked at creation, in the order taken, each `id` or
    /// `id:choice` (`weapon_focus:long_blades`). Empty: none chosen, so a run that starts with
    /// the character's kit takes the Random picks (`world/character/creation.rs`) and records them here.
    /// Left out of the JSON while empty, so replays and saves from before creation picks load.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub talents: Vec<String>,
}

/// A date on the calendar that may lie before its year 1: a birth date. `month` is 1 to 12,
/// `day` 1 to 30.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BirthDate {
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

impl BirthDate {
    /// The birth date of someone who is `age` years old on `today` and has their birthday on
    /// `month`/`day`: their last birthday on or before `today` was their `age`th.
    pub fn counted_back(today: GameTime, age: u32, month: u32, day: u32) -> Self {
        let not_yet = (month, day) > (today.month(), today.day());
        Self {
            year: today.year() as i64 - i64::from(age) - i64::from(not_yet),
            month,
            day,
        }
    }

    /// Age in whole years on `date`: one more on every birthday; 0 before the first.
    pub fn age_on(&self, date: GameTime) -> u32 {
        let before = (date.month(), date.day()) < (self.month, self.day);
        let age = date.year() as i64 - self.year - i64::from(before);
        u32::try_from(age).unwrap_or(0)
    }

    /// Day, month, and year, as a message (`character.birth_date`, the month a line of data):
    /// `3 Seedtide 1417`.
    pub fn arg(&self) -> crate::lang::Arg {
        (crate::lang::Msg::new(crate::msg::character::BIRTH_DATE))
            .role("day", i64::from(self.day))
            .role(
                "month",
                crate::lang::Arg::said(crate::content::data_line::month(self.month)),
            )
            .role("year", self.year)
            .into()
    }
}

/// The class `class` (an id), as the character screen and the Characters list name it
/// ([`Character::class_arg`]), said as a label (the `label` form); a class the content lacks by
/// its id, as text.
pub fn class_arg(content: &Content, class: &str) -> Arg {
    match content.class(class) {
        Some(def) => content.class_phrase(&def.id).into(),
        None => Arg::id(class),
    }
}

/// Who the player is in a run: the choice and what came of it.
/// Saved with the run; the player knows all of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// The character's name ([`check_name`]): shown on the character screen, the death screen,
    /// and the list of saved characters; the rules never read it.
    pub name: String,
    /// What was chosen.
    pub spec: CharacterSpec,
    /// The stat the gender raised by one.
    pub raised: Stat,
    pub born: BirthDate,
    /// The birth sign; `None` for content without a horoscope.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign: Option<Sign>,
    /// The background story told when the run began, by ids: the
    /// text is told again from the content (`background::retell`). Empty for a character
    /// nobody chose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub story: Vec<crate::background::Told>,
    /// The familiar they remember: the kind, name, and tier of the last that came to them, set
    /// as it comes (`World::make_familiar`) and kept after it dies, so a familiar spell of its
    /// tier brings that one back. While one lives it is this one. Left out of the JSON while
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub familiar: Option<RememberedFamiliar>,
    /// The creature type they were changed into for good (`World::change_species`, a rat):
    /// their species in place of their race, whose id `spec.race` still keeps. Left out of the
    /// JSON while none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<CreatureId>,
}

/// A familiar remembered by its caster ([`Character::familiar`]): its kind, its name, and the
/// tier of the familiar spell that called it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RememberedFamiliar {
    pub creature: CreatureId,
    pub name: String,
    pub tier: u8,
}

impl Character {
    /// The racial table of their species (docs/design/polymorph.md §1): the creature type's they
    /// were changed into for good ([`Character::species`]), else their race's.
    pub fn table<'c>(&self, content: &'c Content) -> Option<&'c RaceDef> {
        match self.species {
            Some(t) => content.species(crate::content::Species::Type(t)),
            None => content.race(&self.spec.race),
        }
    }

    /// Their species by id, as a graveyard record keeps it: the creature type's they were
    /// changed into for good, else their race's.
    pub fn species_id(&self, content: &Content) -> String {
        self.species.map_or_else(
            || self.spec.race.clone(),
            |t| content.creature(t).id.clone(),
        )
    }

    /// Age in whole years on `date`.
    pub fn age_on(&self, date: GameTime) -> u32 {
        self.born.age_on(date)
    }

    /// The Class row of the character screen ([`class_arg`]), said as a label.
    pub fn class_arg(&self, content: &Content) -> Arg {
        class_arg(content, &self.spec.class)
    }

    /// Whether the character was born in a year of `element` (an id: "is this character
    /// Fire-born?" is `born_of_element("fire")`).
    pub fn born_of_element(&self, element: &str) -> bool {
        self.sign.as_ref().is_some_and(|s| s.is_element(element))
    }

    /// Whether the character was born in a year of `animal` (an id: `manticore`).
    pub fn born_in_year_of(&self, animal: &str) -> bool {
        self.sign.as_ref().is_some_and(|s| s.is_animal(animal))
    }

    /// The birth sign as players say it (`Fire Manticore`); `None` without one.
    pub fn sign_name(&self, content: &Content) -> Option<String> {
        let sign = self.sign.as_ref()?;
        Some(content.horoscope().map_or_else(
            || format!("{} {}", sign.element, sign.animal),
            |h| h.name(sign),
        ))
    }

    /// The birth sign as a sentence names it: `sign:<element>.<animal>` where the horoscope has
    /// both parts, else [`Character::sign_name`]'s text; `None` without one.
    pub fn sign_arg(&self, content: &Content) -> Option<crate::lang::Arg> {
        let sign = self.sign.as_ref()?;
        match content.horoscope().and_then(|h| h.parts(sign)) {
            Some(_) => Some(content.sign_phrase(sign).into()),
            // lang: id a sign the horoscope lacks a part of, by its ids
            None => self.sign_name(content).map(crate::lang::Arg::text),
        }
    }

    /// The lucky day the character was born on, if they were.
    pub fn lucky<'c>(&self, content: &'c Content) -> Option<&'c crate::content::Lucky> {
        content.lucky(self.sign.as_ref()?, &self.born)
    }

    /// The title a lucky day gives, after the name ("the Iron Scourge"); `None` for most.
    pub fn title<'c>(&self, content: &'c Content) -> Option<&'c str> {
        self.lucky(content).map(|l| l.title.as_str())
    }

    /// The name with a lucky day's title, as the character and death screens say it: `Brakka,
    /// the Iron Scourge`; the name alone for most.
    pub fn titled_name(&self, content: &Content) -> String {
        match self.title(content) {
            Some(title) => format!("{}, {title}", self.name),
            None => self.name.clone(),
        }
    }

    /// The sign as players say it with a lucky day's title: `Metal Manticore, the Iron
    /// Scourge`; `None` without a sign.
    pub fn sign_title(&self, content: &Content) -> Option<String> {
        let name = self.sign_name(content)?;
        Some(match self.title(content) {
            Some(title) => format!("{name}, {title}"),
            None => name,
        })
    }

    /// The talents the character's sign gives them, by id: the animal's,
    /// the element's, then a lucky day's. None without a sign or a horoscope.
    pub fn grants<'c>(&self, content: &'c Content) -> Vec<&'c str> {
        match (&self.sign, content.horoscope()) {
            (Some(sign), Some(h)) => h.grants(sign, self.born.day),
            _ => Vec::new(),
        }
    }

    /// Whether `content` has everything this character names: race, class, and sign.
    pub fn check(&self, content: &Content) -> Result<(), String> {
        self.spec.check(content)?;
        match (&self.sign, content.horoscope()) {
            (None, _) => Ok(()),
            (Some(sign), Some(h)) if h.parts(sign).is_some() => Ok(()),
            (Some(sign), _) => Err(format!(
                "unknown birth sign `{} {}`",
                sign.element, sign.animal
            )),
        }
    }
}

/// The longest name a character may have, in characters.
pub const MAX_NAME: usize = 20;

/// The name of a character there is no name for: no names for their race and gender, and no
/// scenario name.
pub const NAMELESS: &str = "Wanderer";

/// `name` as a character's name: without the spaces around it. An error when that is empty or
/// longer than [`MAX_NAME`] characters, or when it holds a control character.
pub fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a character's name cannot be empty".into());
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!(
            "the name `{name}` is longer than {MAX_NAME} characters"
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(format!(
            "the name `{}` holds a control character",
            name.escape_debug()
        ));
    }
    Ok(name)
}

/// The `draw`th random name (0 first) for a character of `spec` in a run with `seed`: one of the
/// race's names for the gender (`data/names.toml`; `other` picks from both lists), from the
/// stream `character/name/<race>,<gender>/<draw>`. `None` when there are none to pick from.
pub fn random_name(
    content: &Content,
    seed: u64,
    spec: &CharacterSpec,
    draw: u32,
) -> Option<String> {
    let names = content.names().offered(&spec.race, spec.gender);
    if names.is_empty() {
        return None;
    }
    let label = format!("character/name/{},{}/{draw}", spec.race, spec.gender.id());
    let mut rng = Rng::stream(seed, &label);
    Some(names[rng.index(names.len())].to_string())
}

/// The name a run of `scenario` with `seed` gives a character of `spec` when it is told none (a
/// replay or a command line without one): the scenario's own name when `spec` is its own
/// character, else the race's first random name ([`random_name`]), else [`NAMELESS`].
pub fn default_name(
    content: &Content,
    scenario: &ScenarioDef,
    seed: u64,
    spec: &CharacterSpec,
) -> String {
    (scenario.character.as_ref())
        .filter(|own| own.same_choice(spec))
        .and(scenario.character_name.clone())
        .or_else(|| random_name(content, seed, spec, 0))
        .unwrap_or_else(|| NAMELESS.into())
}

/// What a character starts a run with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Start {
    /// The starting scores and (hidden) potentials.
    pub stats: Stats,
    /// The player's vision profile: the race's.
    pub vision: String,
    /// What the race adds to the hit points (a class adds none, #2807).
    pub hp: i32,
    /// What the race adds to the mana (a class adds none).
    pub mana: i32,
    /// The trained skills, with their starting values.
    pub skills: Skills,
    /// Starting ranks in weapon skills.
    pub weapon_skills: WeaponSkills,
    /// The starting alignment score: the race's plus the class's plus the
    /// birth animal's nudge, kept on the scale.
    pub alignment: Score,
    pub character: Character,
    /// The starting kit: what the class, the race, and the sign give (a scenario may add to it
    /// or leave it out, [`kit::starting_pack`]).
    pub kit: Pack,
}

impl CharacterSpec {
    /// A character of `race`, `gender`, and `class`, with no talents picked yet.
    pub fn new(race: impl Into<String>, gender: Gender, class: impl Into<String>) -> Self {
        Self {
            race: race.into(),
            gender,
            class: class.into(),
            talents: Vec::new(),
        }
    }

    /// Whether `other` is the same race, gender, and class (whatever talents either picked).
    pub fn same_choice(&self, other: &CharacterSpec) -> bool {
        self.race == other.race && self.gender == other.gender && self.class == other.class
    }

    /// This race, gender, and class with `talents` picked at creation.
    pub fn with_talents(mut self, talents: Vec<String>) -> Self {
        self.talents = talents;
        self
    }

    /// The race, or why there is none.
    pub fn race<'c>(&self, content: &'c Content) -> Result<&'c RaceDef, String> {
        content
            .race(&self.race)
            .ok_or_else(|| format!("unknown race `{}`", self.race))
    }

    /// The class, or why there is none.
    pub fn class<'c>(&self, content: &'c Content) -> Result<&'c ClassDef, String> {
        content
            .class(&self.class)
            .ok_or_else(|| format!("unknown class `{}`", self.class))
    }

    /// Whether `content` has the race and the class.
    pub fn check(&self, content: &Content) -> Result<(), String> {
        self.race(content)?;
        self.class(content).map(|_| ())
    }

    /// [`CharacterSpec::check`], and that the class is open to the race and gender (no goblin
    /// paladin): what `--character` asks of
    /// a character. A hidden class passes (the everyday folk
    /// stay usable there, for development and tests).
    pub fn check_open(&self, content: &Content) -> Result<(), String> {
        let race = self.race(content)?;
        let class = self.class(content)?;
        match class.refuses(race, self.gender) {
            Some(why) => Err(format!("`{self}` is refused: {why}")),
            None => Ok(()),
        }
    }

    /// What this character starts a run with `seed` on `today` (the run's start) with: see the
    /// module docs. Its name is the first random name ([`random_name`]) until the caller names
    /// it.
    pub fn start(&self, content: &Content, seed: u64, today: GameTime) -> Result<Start, String> {
        let race = self.race(content)?;
        let class = self.class(content)?;
        let raised = self.gender.raises(seed);
        let born = birth(race, seed, today);
        let horoscope = content.horoscope();
        let sign = horoscope.map(|h| h.sign_of_year(born.year));
        let mut rng = Rng::stream(seed, &format!("character/rolls/{self}"));
        let mut by = stats::roll(&race.stats, &mut rng);
        by[raised] += 1;
        let mut add = |more: PerStat<i32>| {
            for stat in Stat::ALL {
                by[stat] += more[stat];
            }
        };
        add(stats::roll(&class.stats, &mut rng));
        if let Some((animal, element)) = horoscope.zip(sign.as_ref()).and_then(|(h, s)| h.parts(s))
        {
            add(stats::roll(&animal.stats, &mut rng));
            add(stats::roll(&element.stats, &mut rng));
        }
        let nudge = horoscope
            .zip(sign.as_ref())
            .map_or(0, |(h, s)| h.alignment(s));
        let potential = stats::roll(&race.potential, &mut rng);
        let mut skills = starting_skills(race, class, &mut rng);
        optional_skills((race, class), &mut skills, seed, self);
        skill_choice(class, &mut skills, seed, self);
        raced_school(content, class, &mut skills, seed, self);
        let (weapon_skills, trained) = self.weapon_skills(content, seed);
        let mut character = Character {
            name: random_name(content, seed, self, 0).unwrap_or_else(|| NAMELESS.into()),
            spec: self.clone(),
            raised,
            born,
            sign,
            story: Vec::new(),
            familiar: None,
            species: None,
        };
        let kit = kit::roll(content, &character, &trained, seed);
        // A lineage's character is of its race (a half-elf a human), and holds its template from
        // the start (`World::start_run`, docs/design/polymorph.md §3).
        if let Some(lineage) = &race.lineage {
            character.spec.race = lineage.race.clone();
        }
        Ok(Start {
            stats: starting_stats(race, by, potential, content.races().base_potential),
            vision: race.vision.clone(),
            hp: race.hp,
            mana: race.mana,
            skills,
            weapon_skills,
            alignment: Score::new(
                (race.alignment)
                    .saturating_add(class.alignment)
                    .saturating_add(nudge),
            ),
            kit,
            character,
        })
    }
}

impl CharacterSpec {
    /// The starting values in weapon skills of this character in a run with `seed` (see the
    /// module docs), and the weapon skills and styles the class trained: its fixed values and the
    /// sets of its choices that were picked (what a kit's `trained` asks). Content without
    /// races or classes gives none.
    fn weapon_skills(&self, content: &Content, seed: u64) -> (WeaponSkills, Vec<WeaponSkillId>) {
        let (Ok(race), Ok(class)) = (self.race(content), self.class(content)) else {
            return (WeaponSkills::default(), Vec::new());
        };
        let mut rng = Rng::stream(seed, &format!("character/weapon-skills/{self}"));
        let mut values = Vec::new();
        weapon_skills::roll_values(&race.weapon_skills, &mut rng, &mut values);
        let mut trained: Vec<WeaponSkillId> = Vec::new();
        let mut train = |set: &[(WeaponSkillId, crate::dice::Dice)]| {
            trained.extend(set.iter().map(|&(id, _)| id));
        };
        train(&class.weapon_skills);
        weapon_skills::roll_values(&class.weapon_skills, &mut rng, &mut values);
        let mut choose =
            |rng: &mut Rng, choice: &[weapon_skills::ValueDice], values: &mut Vec<_>| {
                if !choice.is_empty() {
                    let picked = &choice[rng.index(choice.len())];
                    train(picked);
                    weapon_skills::roll_values(picked, rng, values);
                }
            };
        choose(&mut rng, &class.weapon_skill_choice, &mut values);
        let mut rng = Rng::stream(seed, &format!("character/styles/{self}"));
        weapon_skills::roll_values(&class.styles, &mut rng, &mut values);
        choose(&mut rng, &class.style_choice, &mut values);
        trained.extend(class.styles.iter().map(|&(id, _)| id));
        let values = values.into_iter().map(|(id, value)| {
            (
                id,
                value.clamp(0, i32::from(weapon_skills::MAX_VALUE)) as u16,
            )
        });
        let skills = WeaponSkills::from_values(values);
        (skills, trained)
    }
}

/// The birth date of a new character of `race` in a run with `seed` that starts `today`.
fn birth(race: &RaceDef, seed: u64, today: GameTime) -> BirthDate {
    let mut rng = Rng::stream(seed, &format!("character/birth/{}", race.id));
    let (young, old) = (*race.age.start() as i32, *race.age.end() as i32);
    let age = rng.range(young, old) as u32;
    let month = rng.range(1, MONTHS_PER_YEAR as i32) as u32;
    let day = rng.range(1, DAYS_PER_MONTH as i32) as u32;
    BirthDate::counted_back(today, age, month, day)
}

/// Starting skills: the race's, then the class's, then the race's extra class skill on one of
/// the class's skills picked uniformly (drawing nothing when there is none to pick from).
fn starting_skills(race: &RaceDef, class: &ClassDef, rng: &mut Rng) -> Skills {
    let mut out = Skills::default();
    skills::roll_grants(&race.skills, &mut out, rng);
    skills::roll_grants(&class.skills, &mut out, rng);
    if !race.class_skill.is_zero() && !class.skills.is_empty() {
        let (skill, _) = class.skills[rng.index(class.skills.len())];
        out.add(skill, race.class_skill.roll(rng));
    }
    out
}

/// The class's and the race's optional skills a character of `spec` in a run with `seed` starts
/// with, added to `skills`: each by its chance, then its dice, from the stream
/// `character/optional-skills/<spec>`, the class's first (so a race's never move a class's
/// draws); nothing drawn when neither has any.
fn optional_skills(
    (race, class): (&RaceDef, &ClassDef),
    skills: &mut Skills,
    seed: u64,
    spec: &CharacterSpec,
) {
    if class.optional_skills.is_empty() && race.optional_skills.is_empty() {
        return;
    }
    let mut rng = Rng::stream(seed, &format!("character/optional-skills/{spec}"));
    for o in class.optional_skills.iter().chain(&race.optional_skills) {
        if rng.chance(u32::from(o.chance)) {
            skills.add(o.skill, o.dice.roll(&mut rng));
        }
    }
}

/// The class's one skill picked at random (`skill_choice`, the commoner's profession) a
/// character of `spec` in a run with `seed` starts with, added to `skills`: the pick, then its
/// dice, from the stream `character/skill-choice/<spec>`, so no other roll moves; nothing drawn
/// for a class without one.
fn skill_choice(class: &ClassDef, skills: &mut Skills, seed: u64, spec: &CharacterSpec) {
    let Some(choice) = &class.skill_choice else {
        return;
    };
    let mut rng = Rng::stream(seed, &format!("character/skill-choice/{spec}"));
    let skill = choice.skills[rng.index(choice.skills.len())];
    skills.add(skill, choice.dice.roll(&mut rng));
}

/// The school a character of `spec` in a run with `seed` starts trained in by its class's raced
/// row (the wizard's spell by race, #3113; [`ClassDef::school`]), its `school_dice` added to
/// `skills` (summed with what the class's `skills` gave it), from the stream
/// `character/school/<spec>`, so no other roll moves; nothing drawn without one.
fn raced_school(
    content: &Content,
    class: &ClassDef,
    skills: &mut Skills,
    seed: u64,
    spec: &CharacterSpec,
) {
    let Some((skill, dice)) = class.school(content, &spec.race) else {
        return;
    };
    let mut rng = Rng::stream(seed, &format!("character/school/{spec}"));
    skills.add(skill, dice.roll(&mut rng));
}

/// Starting stats from the adjustments: scores 10 plus `by`, potentials `base_potential` plus
/// `potential` multiplied by the race's `potential_percent` ([`RaceDef::potential_of`]), all
/// within 1 to 40 and no potential below its score.
fn starting_stats(
    race: &RaceDef,
    by: PerStat<i32>,
    potential: PerStat<i32>,
    base_potential: u8,
) -> Stats {
    let mut scores = PerStat::splat(AVERAGE);
    let mut potentials = PerStat::splat(AVERAGE);
    for stat in Stat::ALL {
        scores[stat] = adjusted(AVERAGE, by[stat]);
        potentials[stat] = race.potential_of(stat, base_potential, potential[stat]);
    }
    Stats::new(scores, potentials)
}

impl fmt::Display for CharacterSpec {
    /// `race,gender,class`, as on the command line. Never the talents: the random
    /// streams keyed by it (`character/rolls/<spec>`, ...) do not move with them.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{},{}", self.race, self.gender.id(), self.class)
    }
}

impl FromStr for CharacterSpec {
    type Err = String;

    /// `race,gender,class` (`dwarf,female,warrior`). Only the gender is checked here; the race
    /// and class are checked against content when a run starts ([`CharacterSpec::check`]).
    fn from_str(text: &str) -> Result<Self, String> {
        let parts: Vec<&str> = text.split(',').map(str::trim).collect();
        let [race, gender, class] = parts[..] else {
            return Err(format!(
                "expected RACE,GENDER,CLASS (e.g. dwarf,female,warrior), got `{text}`"
            ));
        };
        let gender = Gender::from_id(gender).ok_or_else(|| {
            format!("unknown gender `{gender}` (expected male, female, or other)")
        })?;
        if race.is_empty() || class.is_empty() {
            return Err(format!(
                "the race and the class must be named, got `{text}`"
            ));
        }
        Ok(Self::new(race, gender, class))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;
    use crate::dice::Dice;
    use crate::skills::SkillId;
    use std::collections::BTreeSet;

    fn content() -> Content {
        Content::builtin().expect("builtin content")
    }

    fn spec(text: &str) -> CharacterSpec {
        text.parse().expect("a character")
    }

    /// 08:00 on `day` `month` `year`.
    fn date(year: u64, month: u32, day: u32) -> GameTime {
        GameTime::from_calendar(year, month, day, 8, 0).expect("a date")
    }

    /// The default start: 11 Darkening 1444.
    fn start_date() -> GameTime {
        date(1444, 11, 11)
    }

    fn start(content: &Content, text: &str, seed: u64) -> Start {
        spec(text)
            .start(content, seed, start_date())
            .expect("starts")
    }

    fn scores(stats: &Stats) -> Vec<u8> {
        Stat::ALL.map(|s| stats.score(s)).to_vec()
    }

    fn potentials(stats: &Stats) -> Vec<u8> {
        Stat::ALL.map(|s| stats.potential(s)).to_vec()
    }

    /// The builtin content plus a race `giant` and a class `brute` with fixed adjustments, and a
    /// horoscope of one animal and one element; `horoscope: false` leaves the horoscope out.
    fn fixed_content(horoscope: bool) -> Content {
        let mut files = ContentFiles::builtin();
        let races = include_str!("../../../assets/data/races.toml");
        files.insert(
            "data/races.toml",
            &format!(
                "{races}\n[[race]]\nid = \"giant\"\nname = \"Giant\"\ndescription = \"\"\n\
                 vision = \"normal\"\nage = [20, 20]\nfaith = \"mynster\"\n\
                 stats = {{ strength = 4, dexterity = -2 }}\npotential = {{ strength = 3 }}\n"
            ),
        );
        // The raced rows (the wizard's, #3113; the bard's, #3135) name every race: the giant
        // starts as a human does.
        files.edit_table("classes", |text| {
            text.replace("races = [\"human\"", "races = [\"human\", \"giant\"")
        });
        files.insert(
            "data/classes/99-brute.toml",
            "[[class]]\nid = \"brute\"\nname = \"Brute\"\ndescription = \"\"\n\
             stats = { strength = 2, intelligence = -3 }\n",
        );
        if horoscope {
            // The builtin signs' picks name animals and elements this horoscope lacks.
            let picks: Vec<String> = (files.table("talents"))
                .filter(|(_, text)| text.contains("animal = \"") || text.contains("element = \""))
                .map(|(path, _)| path.to_string())
                .collect();
            for path in picks {
                files.remove(&path);
            }
            files.insert(
                "data/horoscope.toml",
                "anchor_year = 1\n\
                 [[animal]]\nid = \"ox\"\nname = \"Ox\"\ndescription = \"\"\n\
                 stats = { toughness = 2, strength = 1 }\n\
                 [[element]]\nid = \"stone\"\nname = \"Stone\"\ndescription = \"\"\n\
                 stats = { willpower = 1 }\n",
            );
        } else {
            files.remove("data/horoscope.toml");
        }
        // The stories' lines name the builtin animals and elements too.
        files.remove("data/background.toml");
        Content::load(&files).expect("valid content")
    }

    #[test]
    fn specs_parse_and_print_as_race_gender_class() {
        let dwarf = spec("dwarf,female,warrior");
        assert_eq!(dwarf.race, "dwarf");
        assert_eq!(dwarf.gender, Gender::Female);
        assert_eq!(dwarf.class, "warrior");
        assert_eq!(dwarf.to_string(), "dwarf,female,warrior");
        assert_eq!(spec(" elf , other , wizard "), spec("elf,other,wizard"));
        for (bad, why) in [
            ("dwarf,female", "expected RACE,GENDER,CLASS"),
            // No faith is chosen (#2566): a fourth word is refused.
            ("dwarf,female,warrior,spark", "expected RACE,GENDER,CLASS"),
            ("dwarf,female,warrior,", "expected RACE,GENDER,CLASS"),
            ("dwarf,woman,warrior", "unknown gender `woman`"),
            (",male,warrior", "must be named"),
        ] {
            let err = bad.parse::<CharacterSpec>().unwrap_err();
            assert!(err.contains(why), "{bad}: {err}");
        }
        let json = serde_json::to_string(&dwarf).expect("serializes");
        assert_eq!(
            json,
            r#"{"race":"dwarf","gender":"female","class":"warrior"}"#
        );
        assert_eq!(
            serde_json::from_str::<CharacterSpec>(&json).ok(),
            Some(dwarf)
        );
    }

    #[test]
    fn scores_add_race_gender_class_animal_and_element_to_ten() {
        let content = fixed_content(true);
        // Giant: St +4 Dx -2; male: St +1; brute: St +2 In -3; ox: St +1 To +2; stone: Wi +1.
        let giant = start(&content, "giant,male,brute", 1);
        assert_eq!(scores(&giant.stats), [18, 8, 12, 7, 11, 10]);
        // Potentials: 15 plus the race's (St +3), never below the score.
        assert_eq!(potentials(&giant.stats), [18, 15, 15, 15, 15, 15]);
        assert_eq!(giant.vision, "normal");
        assert_eq!(giant.character.raised, Stat::Strength);
        let sign = giant.character.sign.as_ref().expect("a sign");
        assert!(giant.character.born_of_element("stone"));
        assert!(giant.character.born_in_year_of("ox"));
        assert!(!giant.character.born_of_element("fire"));
        assert_eq!(
            sign,
            &Sign {
                animal: "ox".into(),
                element: "stone".into()
            }
        );
        assert_eq!(
            giant.character.sign_name(&content).as_deref(),
            Some("Stone Ox")
        );
        // Female raises Dexterity instead; other the stat its seed picks.
        let female = start(&content, "giant,female,brute", 1);
        assert_eq!(scores(&female.stats), [17, 9, 12, 7, 11, 10]);
        for seed in 0..12 {
            let other = start(&content, "giant,other,brute", seed);
            let raised = other_stat(seed);
            assert_eq!(other.character.raised, raised);
            let mut expected = [17, 8, 12, 7, 11, 10];
            expected[Stat::ALL.iter().position(|&s| s == raised).expect("a stat")] += 1;
            assert_eq!(scores(&other.stats), expected, "seed {seed}");
        }
        // Without a horoscope there is no sign, and nothing from it.
        let content = fixed_content(false);
        let signless = start(&content, "giant,male,brute", 1);
        assert_eq!(signless.character.sign, None);
        assert_eq!(scores(&signless.stats), [17, 8, 10, 7, 10, 10]);
        assert!(!signless.character.born_of_element("stone"));
        assert_eq!(signless.character.sign_name(&content), None);
    }

    #[test]
    fn scores_and_potentials_are_clamped_to_the_valid_range() {
        let by = |pairs: &[(Stat, i32)]| {
            let mut out = PerStat::splat(0);
            for &(stat, v) in pairs {
                out[stat] = v;
            }
            out
        };
        // A race without potential percents (the dwarf's).
        let content = content();
        let race = content.race("dwarf").expect("a dwarf");
        // St 10 + 31 caps at 40 and its potential 35 + 10 too; Dx 10 - 30 stops at 1, its
        // potential 35 - 10 = 25.
        let stats = starting_stats(
            race,
            by(&[(Stat::Strength, 31), (Stat::Dexterity, -30)]),
            by(&[(Stat::Strength, 10), (Stat::Dexterity, -10)]),
            35,
        );
        assert_eq!(scores(&stats), [40, 1, 10, 10, 10, 10]);
        assert_eq!(potentials(&stats), [40, 25, 35, 35, 35, 35]);
        // A potential below the score is raised to it; a potential of 1 - 10 stops at 1.
        let low = starting_stats(
            race,
            by(&[(Stat::Strength, 20)]),
            by(&[(Stat::Dexterity, -10)]),
            1,
        );
        assert_eq!(scores(&low)[..2], [30, 10]);
        assert_eq!(potentials(&low)[..3], [30, 10, 10]);
        let floor = starting_stats(race, by(&[]), by(&[(Stat::Dexterity, -10)]), 5);
        assert_eq!(potentials(&floor)[..2], [10, 10]);
    }

    #[test]
    fn the_same_seed_and_choices_roll_the_same_character() {
        let content = content();
        let warrior = start(&content, "dwarf,female,warrior", 1);
        assert_eq!(warrior, start(&content, "dwarf,female,warrior", 1));
    }

    /// The birth depends on the seed and the race only: the class does not move a birthday.
    #[test]
    fn the_class_does_not_move_a_birthday() {
        let content = content();
        let a = start(&content, "elf,male,wizard", 9);
        let b = start(&content, "elf,female,merchant", 9);
        assert_eq!(a.character.born, b.character.born);
    }

    /// Another seed, another birthday.
    #[test]
    fn another_seed_moves_the_birthday() {
        let content = content();
        let a = start(&content, "elf,male,wizard", 9);
        assert_ne!(
            a.character.born,
            start(&content, "elf,male,wizard", 10).character.born
        );
    }

    #[test]
    fn rolled_scores_stay_within_what_the_dice_allow() {
        let content = content();
        let h = content.horoscope().expect("a horoscope");
        for seed in 0..40 {
            let s = start(&content, "half_orc,other,berserker", seed);
            let race = content.race("half_orc").expect("race");
            let class = content.class("berserker").expect("class");
            let (animal, element) = h
                .parts(s.character.sign.as_ref().expect("a sign"))
                .expect("parts");
            for stat in Stat::ALL {
                let dice: [Dice; 4] = [
                    race.stats[stat],
                    class.stats[stat],
                    animal.stats[stat],
                    element.stats[stat],
                ];
                let gender = i32::from(stat == s.character.raised);
                let lo = 10 + gender + dice.iter().map(Dice::min).sum::<i32>();
                let hi = 10 + gender + dice.iter().map(Dice::max).sum::<i32>();
                let score = i32::from(s.stats.score(stat));
                assert!(
                    (lo..=hi).contains(&score),
                    "seed {seed} {stat:?}: {score} not in {lo}..={hi}"
                );
            }
        }
    }

    /// Characters of every race, started from a few seeds on the default date.
    fn born() -> Vec<(String, std::ops::RangeInclusive<u32>, Character)> {
        let content = content();
        let mut all = Vec::new();
        for race in &content.races().list {
            for seed in 0..20 {
                let c = spec(&format!("{},male,commoner", race.id))
                    .start(&content, seed, start_date())
                    .expect("starts")
                    .character;
                all.push((race.id.clone(), race.age.clone(), c));
            }
        }
        all
    }

    /// A new character's age is within its race's (an invariant of each).
    #[test]
    fn an_age_is_within_the_races_range() {
        for (race, ages, c) in born() {
            let age = c.age_on(start_date());
            assert!(ages.contains(&age), "{race} {age}");
        }
    }

    /// A birthday is a day of the calendar (an invariant of each).
    #[test]
    fn a_birthday_is_a_day_of_the_calendar() {
        for (_, _, c) in born() {
            assert!((1..=12).contains(&c.born.month) && (1..=30).contains(&c.born.day));
        }
    }

    /// The birth year counts back from the start: a birthday still to come this year was last
    /// year's age (an invariant of each).
    #[test]
    fn the_birth_year_counts_back_from_the_start() {
        for (_, _, c) in born() {
            let age = c.age_on(start_date());
            let not_yet = (c.born.month, c.born.day) > (11, 11);
            assert_eq!(c.born.year, 1444 - i64::from(age) - i64::from(not_yet));
        }
    }

    /// The age, the month, and the day are three even draws of the birth stream: a human of
    /// the seed whose draws are each the first is of the race's least age, born on the first of
    /// the first month; one whose draws are the last, of its most, on the last day of the last.
    #[test]
    fn the_birth_is_drawn_evenly_over_the_ages_and_the_calendar() {
        let content = content();
        let human = content.race("human").expect("human");
        let (young, old) = (*human.age.start() as i32, *human.age.end() as i32);
        for (age, month, day) in [(young, 1, 1), (old, 12, 30)] {
            let seed = crate::test_support::rig_seed("character/birth/human", |r| {
                r.range(young, old) == age && r.range(1, 12) == month && r.range(1, 30) == day
            });
            let c = start(&content, "human,male,commoner", seed).character;
            assert_eq!((c.born.month, c.born.day), (month as u32, day as u32));
            assert_eq!(c.age_on(start_date()), age as u32);
        }
    }

    #[test]
    fn ages_count_birthdays() {
        let born = BirthDate {
            year: 1417,
            month: 3,
            day: 3,
        };
        assert_eq!(born.age_on(date(1444, 3, 2)), 26);
        assert_eq!(born.age_on(date(1444, 3, 3)), 27, "on the birthday");
        assert_eq!(born.age_on(date(1444, 11, 11)), 27);
        assert_eq!(born.age_on(date(1445, 1, 1)), 27);
        assert_eq!(born.age_on(date(1417, 3, 3)), 0);
        assert_eq!(born.age_on(date(1416, 1, 1)), 0, "before birth");
        assert_eq!(BirthDate::counted_back(date(1444, 11, 11), 27, 3, 3), born);
        assert_eq!(BirthDate::counted_back(date(1444, 3, 3), 27, 3, 3), born);
        assert_eq!(BirthDate::counted_back(date(1444, 3, 2), 26, 3, 3), born);
        // Before the calendar's year 1, years go on down through 0.
        let early = BirthDate::counted_back(date(1, 6, 1), 30, 12, 30);
        assert_eq!(early.year, -30);
        assert_eq!(early.age_on(date(1, 6, 1)), 30);
        let said = crate::messages::english_arg(&content(), &born.arg(), "bare");
        assert_eq!(said, "3 Seedtide 1417");
    }

    #[test]
    fn the_sign_follows_the_birth_year_and_changes_on_the_first_of_frostmere() {
        let content = content();
        let h = content.horoscope().expect("a horoscope");
        assert_eq!(h.anchor_year, 1);
        assert_eq!(h.great_cycle(), 60);
        let name = |year| h.name(&h.sign_of_year(year));
        // Year 1, the year of the Great Race, starts a great cycle, and so do 1381 and 1441.
        for year in [1, 61, 1381, 1441] {
            assert_eq!(name(year), "Wood Salamander", "{year}");
        }
        assert_eq!(name(1444), "Metal Unicorn");
        assert_eq!(name(1417), "Fire Salamander");
        assert_eq!(name(1416), "Wood Barghest");
        assert_eq!(name(1440), "Water Barghest", "the last of a great cycle");
        // On 1 Frostmere 1444 someone aged 27 with a birthday on 30 Deepwinter was born in 1416,
        // one with a birthday that day in 1417: across the year boundary, another sign.
        let today = date(1444, 1, 1);
        let late = BirthDate::counted_back(today, 27, 12, 30);
        let early = BirthDate::counted_back(today, 27, 1, 1);
        assert_eq!((late.year, early.year), (1416, 1417));
        assert_ne!(h.sign_of_year(late.year), h.sign_of_year(early.year));
        // A new character's sign is their birth year's.
        for seed in 0..50 {
            let c = start(&content, "gnome,female,bard", seed).character;
            assert_eq!(c.sign, Some(h.sign_of_year(c.born.year)));
        }
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(check_name("  Brakka "), Ok("Brakka"));
        assert_eq!(check_name("Ånne-Marie O'Hara"), Ok("Ånne-Marie O'Hara"));
        assert_eq!(
            check_name(&"x".repeat(MAX_NAME)).map(str::len),
            Ok(MAX_NAME)
        );
        assert!(check_name(&"x".repeat(MAX_NAME + 1)).is_err());
        assert!(check_name("").is_err());
        assert!(check_name("   ").is_err());
        assert!(check_name("Bra\nkka").is_err());
    }

    /// A random name is one the race and gender offer (an invariant of each draw).
    #[test]
    fn a_random_name_is_one_the_race_and_gender_offer() {
        let content = content();
        let females = content.names().offered("dwarf", Gender::Female);
        for draw in 0..20 {
            let name =
                random_name(&content, 7, &spec("dwarf,female,warrior"), draw).expect("a name");
            assert!(females.contains(&name.as_str()), "{name}");
        }
        let both = content.names().offered("dwarf", Gender::Other);
        let other = random_name(&content, 7, &spec("dwarf,other,warrior"), 0).expect("a name");
        assert!(both.contains(&other.as_str()), "{other}");
    }

    /// A name is one even draw among those offered: the first on the lowest draw, the last on
    /// the highest.
    #[test]
    fn a_random_name_is_drawn_evenly_among_those_offered() {
        let content = content();
        let females = content.names().offered("dwarf", Gender::Female);
        let n = females.len();
        for at in [0, n - 1] {
            let seed = crate::test_support::rig_seed("character/name/dwarf,female/0", |r| {
                r.index(n) == at
            });
            let name = random_name(&content, seed, &spec("dwarf,female,warrior"), 0);
            assert_eq!(name.as_deref(), Some(females[at]));
        }
    }

    /// The same seed and draw, the same name; the class plays no part.
    #[test]
    fn a_random_name_follows_the_seed_and_not_the_class() {
        let content = content();
        let dwarf = spec("dwarf,female,warrior");
        assert_eq!(
            random_name(&content, 7, &dwarf, 3),
            random_name(&content, 7, &dwarf, 3)
        );
        let ascetic = spec("dwarf,female,ascetic");
        assert_eq!(
            random_name(&content, 7, &ascetic, 0),
            random_name(&content, 7, &dwarf, 0)
        );
    }

    /// A new character starts with the first draw.
    #[test]
    fn a_new_character_takes_the_first_random_name() {
        let content = content();
        let c = start(&content, "dwarf,female,warrior", 7).character;
        assert_eq!(
            Some(c.name),
            random_name(&content, 7, &spec("dwarf,female,warrior"), 0)
        );
    }

    /// Without names to pick from there is none, and the character is nameless.
    #[test]
    fn without_names_a_character_is_nameless() {
        let mut files = ContentFiles::builtin();
        files.remove("data/names.toml");
        let bare = Content::load(&files).expect("valid");
        assert_eq!(
            random_name(&bare, 7, &spec("dwarf,female,warrior"), 0),
            None
        );
        assert_eq!(
            start(&bare, "dwarf,female,warrior", 7).character.name,
            NAMELESS
        );
    }

    #[test]
    fn names_never_move_a_roll() {
        let content = content();
        let mut files = ContentFiles::builtin();
        files.remove("data/names.toml");
        let bare = Content::load(&files).expect("valid");
        for text in [
            "dwarf,female,warrior",
            "human,other,thief",
            "gnome,male,bard",
        ] {
            let (named, unnamed) = (start(&content, text, 11), start(&bare, text, 11));
            assert_eq!(named.stats, unnamed.stats, "{text}");
            assert_eq!(named.skills, unnamed.skills, "{text}");
            assert_eq!(named.weapon_skills, unnamed.weapon_skills, "{text}");
            let (mut a, b) = (named.character, unnamed.character);
            a.name = b.name.clone();
            assert_eq!(a, b, "{text}");
        }
    }

    #[test]
    fn the_default_name_is_the_scenarios_for_its_own_character() {
        let content = content();
        let showcase = content.scenario("showcase").expect("showcase");
        let own = showcase.character.clone().expect("a character");
        let named = showcase.character_name.as_deref().expect("a name");
        assert_eq!(default_name(&content, showcase, 1, &own), named);
        assert_eq!(default_name(&content, showcase, 99, &own), named);
        let dwarf = spec("dwarf,female,warrior");
        assert_eq!(
            Some(default_name(&content, showcase, 1, &dwarf)),
            random_name(&content, 1, &dwarf, 0)
        );
    }

    #[test]
    fn characters_round_trip_and_check_against_content() {
        let content = content();
        let c = start(&content, "elf,other,ranger", 4).character;
        let json = serde_json::to_string(&c).expect("serializes");
        assert!(json.contains(&format!(r#""name":"{}""#, c.name)), "{json}");
        assert!(
            json.contains(r#""spec":{"race":"elf","gender":"other","class":"ranger"}"#),
            "{json}"
        );
        assert!(json.contains(r#""born":{"year":"#), "{json}");
        assert_eq!(
            serde_json::from_str::<Character>(&json).ok().as_ref(),
            Some(&c)
        );
        assert!(c.check(&content).is_ok());
        let mut odd = c.clone();
        odd.sign = Some(Sign {
            animal: "dragon".into(),
            element: "fire".into(),
        });
        assert_eq!(
            odd.check(&content).unwrap_err(),
            "unknown birth sign `fire dragon`"
        );
        let mut no_race = c;
        no_race.spec.race = "orc".into();
        assert_eq!(no_race.check(&content).unwrap_err(), "unknown race `orc`");
    }

    #[test]
    fn unknown_races_and_classes_are_errors() {
        let content = content();
        assert_eq!(
            spec("orc,male,warrior")
                .start(&content, 1, start_date())
                .unwrap_err(),
            "unknown race `orc`"
        );
        assert_eq!(
            spec("human,male,necromancer").check(&content).unwrap_err(),
            "unknown class `necromancer`"
        );
        assert!(spec("half_orc,other,witch").check(&content).is_ok());
    }

    #[test]
    fn classes_are_closed_to_some_races_and_genders() {
        let content = content();
        let refused = |text: &str| spec(text).check_open(&content).err();
        assert_eq!(
            refused("drow,male,priest").as_deref(),
            Some("`drow,male,priest` is refused: a drow may be a priest only if female")
        );
        assert!(refused("drow,other,priest").is_some());
        assert_eq!(refused("drow,female,priest"), None);
        assert_eq!(refused("human,male,priest"), None);
        for race in [
            "goblin",
            "drow",
            "kobold",
            "lizardfolk",
            "duergar",
            "ratfolk",
        ] {
            for gender in ["male", "female", "other"] {
                let why = refused(&format!("{race},{gender},paladin"));
                assert!(why.is_some_and(|w| w.contains("cannot be a paladin")));
            }
        }
        assert_eq!(
            refused("elf,female,witch").as_deref(),
            Some("`elf,female,witch` is refused: an elf cannot be a witch")
        );
        assert!(refused("dwarf,male,witch").is_some());
        assert_eq!(refused("human,female,paladin"), None);
        assert_eq!(refused("half_orc,other,witch"), None);
        assert_eq!(refused("human,male,craftsperson"), None);
        // What character creation offers is exactly what is open and not hidden.
        for race in &content.races().list {
            for gender in Gender::ALL {
                let offered: Vec<&str> = (content.classes_offered(&race.id, gender).iter())
                    .map(|c| c.id.as_str())
                    .collect();
                assert!(!offered.is_empty(), "{} {gender:?}", race.id);
                for class in content.classes() {
                    let open = (CharacterSpec::new(&race.id, gender, &class.id))
                        .check_open(&content)
                        .is_ok();
                    assert_eq!(offered.contains(&class.id.as_str()), open && !class.hidden);
                }
            }
        }
        let drow_men: Vec<&str> = (content.classes_offered("drow", Gender::Male).iter())
            .map(|c| c.id.as_str())
            .collect();
        assert!(!drow_men.contains(&"priest") && !drow_men.contains(&"paladin"));
        assert!(drow_men.contains(&"witch"));
    }

    #[test]
    fn class_limits_name_known_races() {
        let mut files = ContentFiles::builtin();
        let paladin = "data/classes/06-paladin.toml";
        let text = include_str!("../../../assets/data/classes/06-paladin.toml");
        files.insert(paladin, &text.replace("\"goblin\"", "\"orc\""));
        let err = Content::load(&files).expect_err("refused");
        assert!(err.to_string().contains("unknown race `orc`"), "{err}");
    }

    #[test]
    fn a_goblin_may_be_a_priest() {
        // No class decides faith (#2927): the race's own faith closes no class.
        let content = content();
        assert_eq!(spec("goblin,male,priest").check_open(&content).err(), None);
        let goblins = content.classes_offered("goblin", Gender::Male);
        assert!(goblins.iter().any(|c| c.id == "priest"));
    }

    #[test]
    fn a_start_carries_no_faith() {
        // Everyone starts faithless (#2810), and the spec names none.
        let content = content();
        let start = start(&content, "human,male,priest", 3);
        let json = serde_json::to_string(&start.character.spec).expect("serializes");
        assert!(!json.contains("faith"), "{json}");
    }

    /// The built-in content without skills: no skills file, and no race or class training any.
    fn skill_free_content() -> Content {
        let mut files = ContentFiles::builtin();
        files.remove("data/skills.toml");
        files.remove("data/skills/");
        // Background stories start skills.
        files.remove("data/background.toml");
        // Mining names its skill.
        files.remove("data/mining.toml");
        // Gathering herbs names its skill.
        files.remove("data/herbs.toml");
        // Enchanting names its skill (#1493).
        files.remove("data/rules/enchanting.toml");
        // Marking names its skills (Survival, Handle animal).
        files.remove("data/rules/mark.toml");
        // Rigging names its skill (Woodcraft).
        files.remove("data/rigs.toml");
        // The field forge names its skill (Metalcraft, #3126).
        files.remove("data/rules/mend.toml");
        // So does the identification look (Appraise, #2806): its table goes.
        let look = "[merchants_eye]\nskill = \"appraise\"\nfrom = 50\n";
        files.replace_in_table("rules/tuning", look, "");
        // Skill affixes go with the skills, and the uniques that have them.
        files.remove("campaigns/ascmearc/data/uniques");
        // And the endings and errand after the Ascmearc's ring (#2715).
        files.remove("campaigns/ascmearc/data/endings");
        // Wyrtruma (#2113, placed in the quarry) keeps its other affixes.
        files.replace_in_table("uniques", "\"of_balance=30\", ", "");
        files.replace_in_table("uniques", ", \"of_the_wanderer=30\"", "");
        let untrained = |text: &str| -> String {
            let kept: Vec<&str> = (text.lines())
                .filter(|l| {
                    !l.starts_with("skills = ")
                        && !l.starts_with("class_skill = ")
                        && !l.starts_with("known_for = ")
                        && !l.starts_with("optional_skills = ")
                        && !l.starts_with("skill_choice = ")
                })
                .collect();
            kept.join("\n")
        };
        files.edit_table("races", untrained);
        files.edit_table("classes", untrained);
        files.edit_table("creatures", untrained);
        // Quest rewards teach none (Grave goods' Heal, #1329): the reward's other fields kept.
        files.edit_table("quests", |text| {
            let kept: Vec<String> = (text.lines())
                .map(|l| match l.split_once(", skills = ") {
                    Some((reward, _)) if l.starts_with("reward = ") => format!("{reward} }}"),
                    _ => l.to_string(),
                })
                // Nor does a binding's boon name a skill (the crystal guardian's, #1446).
                .filter(|l| !l.starts_with("boon = "))
                .collect();
            kept.join("\n")
        });
        // A trader's offer names no unique then (the pedlar's, #808).
        files.edit_table("dialogue", |text| {
            let kept: Vec<&str> = (text.lines())
                .filter(|l| !l.starts_with("uniques = "))
                .collect();
            kept.join("\n")
        });
        // The creatures that carry a unique carry its plain base item instead.
        let full = content();
        let bases: Vec<(String, String)> = (full.uniques())
            .map(|u| {
                (
                    format!("\"unique:{}\"", u.id),
                    format!("\"{}\"", full.object(u.object).id),
                )
            })
            .collect();
        // So do the quests that pay one (Sigeric's Star, #1787).
        for table in ["creatures", "quests"] {
            files.edit_table(table, |text| {
                (bases.iter()).fold(text.to_string(), |text, (unique, base)| {
                    text.replace(unique, base)
                })
            });
        }
        // The shared uniques keep their other affixes: their skill ones go (Hushfoot's of the
        // Fox, #2133).
        let skilled: Vec<String> = (full.affixes().all().iter())
            .filter(|a| a.skill.is_some())
            .map(|a| a.id.clone())
            .collect();
        files.edit_table("uniques", |text| {
            let kept: Vec<String> = (text.lines())
                .map(|l| match l.strip_prefix("affixes = [") {
                    Some(list) => {
                        let left: Vec<&str> = (list.trim_end_matches(']').split(", "))
                            .filter(|a| {
                                let id = a.trim_matches('"').split('=').next().unwrap_or("");
                                !skilled.iter().any(|s| s == id)
                            })
                            .collect();
                        format!("affixes = [{}]", left.join(", "))
                    }
                    None => l.to_string(),
                })
                .collect();
            kept.join("\n")
        });
        Content::load(&files).expect("valid content")
    }

    /// The built-in content without the lines starting with any of `fields` in `tables`.
    fn without(tables: &[&str], fields: &[&str]) -> Content {
        let mut files = ContentFiles::builtin();
        for table in tables {
            files.edit_table(table, |text| {
                let kept: Vec<&str> = (text.lines())
                    .filter(|l| !fields.iter().any(|f| l.starts_with(f)))
                    .collect();
                kept.join("\n")
            });
        }
        Content::load(&files).expect("valid content")
    }

    /// The built-in content with no class's (`classes`) and no race's (`races`) optional skills.
    fn without_optional(tables: &[&str]) -> Content {
        without(tables, &["optional_skills = "])
    }

    /// The built-in content with no optional skills at all.
    fn no_optional_content() -> Content {
        without_optional(&["classes", "races"])
    }

    /// Every combination of the content with no optional skills and no skill choice, with and
    /// without skills at all, from one seed: (the race, the class, with, without). The class's
    /// `skills` hold the school its raced row trains for the race beside its own (#3113), so
    /// they are all the class grants that race.
    fn guaranteed() -> Vec<(RaceDef, ClassDef, Start, Start)> {
        let content = without(
            &["classes", "races"],
            &["optional_skills = ", "skill_choice = "],
        );
        let plain = skill_free_content();
        let mut all = Vec::new();
        for race in &content.races().list {
            for class in content.classes() {
                for gender in Gender::ALL {
                    let spec = CharacterSpec::new(&race.id, gender, &class.id);
                    let with = spec.start(&content, 1, start_date()).expect("starts");
                    let without = spec.start(&plain, 1, start_date()).expect("starts");
                    let mut class = class.clone();
                    class.skills.extend(class.school(&content, &race.id));
                    all.push((race.clone(), class, with, without));
                }
            }
        }
        all
    }

    /// The school skills `start` is trained in, by id.
    fn schools(content: &Content, start: &Start) -> BTreeSet<String> {
        (start.skills.iter())
            .map(|(id, _)| content.skill(id))
            .filter(|s| (s.benefits.iter()).any(|b| b.effect == crate::skills::Effect::School))
            .map(|s| s.id.clone())
            .collect()
    }

    /// A wizard whose race's spell is not Evocation starts trained in that spell's school and
    /// Evocation, and no other school (the wizard design §4, #3113).
    #[test]
    fn a_wizards_starting_school_is_trained_beside_evocation() {
        let content = content();
        let wizard = content.class("wizard").expect("wizard");
        let evocation = content.skill_id("evocation").expect("evocation");
        let mut checked = 0;
        for race in &content.races().list {
            let (school, _) = wizard.school(&content, &race.id).expect("a school");
            if school == evocation {
                continue;
            }
            let start = start(&content, &format!("{},female,wizard", race.id), 7);
            let wanted: BTreeSet<String> = [school, evocation]
                .into_iter()
                .map(|s| content.skill(s).id.clone())
                .collect();
            assert_eq!(schools(&content, &start), wanted, "{}", race.id);
            checked += 1;
        }
        assert!(checked > 0, "some race's spell is of another school");
    }

    /// A bard starts trained in its race's spell's school and no other school: one school, no
    /// Evocation beside it (the bard design §4, #3135).
    #[test]
    fn a_bard_starts_trained_in_its_spells_school_alone() {
        let content = content();
        let bard = content.class("bard").expect("bard");
        for race in &content.races().list {
            let (school, _) = bard.school(&content, &race.id).expect("a school");
            let start = start(&content, &format!("{},female,bard", race.id), 7);
            let wanted = BTreeSet::from([content.skill(school).id.clone()]);
            assert_eq!(schools(&content, &start), wanted, "{}", race.id);
        }
    }

    /// A raced row's school is trained by the class's `school_dice`, added to what its `skills`
    /// give that school: a wizard whose spell is Evocation rolls Evocation twice, summed (the
    /// owner on #3113). On fixed dice, so every value is exact; the human's extra class skill
    /// may land anywhere, so humans are left out.
    #[test]
    fn a_raced_school_adds_the_school_dice_to_the_class_skill() {
        let mut files = ContentFiles::builtin();
        files.edit_table("classes", |text| {
            (text.replace("evocation = \"2d6+10\"", "evocation = 20"))
                .replace("school_dice = \"2d6+10\"", "school_dice = 15")
        });
        let content = Content::load(&files).expect("valid content");
        let wizard = content.class("wizard").expect("wizard");
        let evocation = content.skill_id("evocation").expect("evocation");
        let mut doubled = 0;
        for race in content
            .races()
            .list
            .iter()
            .filter(|r| r.class_skill.is_zero())
        {
            let (school, dice) = wizard.school(&content, &race.id).expect("a school");
            let start = start(&content, &format!("{},male,wizard", race.id), 3);
            let class: i32 = (wizard.skills.iter())
                .filter(|&&(s, _)| s == school)
                .map(|&(_, d)| d.min())
                .sum();
            let value = start.skills.value(school).map(i32::from);
            assert_eq!(value, Some(class + dice.min()), "{}", race.id);
            doubled += usize::from(school == evocation);
        }
        assert!(doubled > 0, "some race's spell is Evocation");
    }

    /// Skills are rolled after everything else: the scores, the potentials, the character, the
    /// eyes, and the hit points are as without skills.
    #[test]
    fn skills_never_move_a_score_or_the_character() {
        for (race, class, with, without) in guaranteed() {
            let at = format!("{} {}", race.id, class.id);
            assert_eq!(with.stats, without.stats, "{at}");
            assert_eq!(with.character, without.character, "{at}");
            assert_eq!((with.vision, with.hp), (without.vision, without.hp), "{at}");
            assert!(without.skills.is_empty());
        }
    }

    /// A character is trained in exactly what its race and its class train.
    #[test]
    fn a_character_is_trained_in_what_its_race_and_class_train() {
        for (race, class, with, _) in guaranteed() {
            let granted: BTreeSet<SkillId> = (race.skills.iter().chain(&class.skills))
                .map(|&(id, _)| id)
                .collect();
            let trained: BTreeSet<SkillId> = with.skills.iter().map(|(id, _)| id).collect();
            assert_eq!(trained, granted, "{} {}", race.id, class.id);
        }
    }

    /// Each value is within what the dice allow, both summed, but for a race's extra class
    /// skill on at most one; no marks.
    #[test]
    fn each_skill_starts_within_its_dice_and_one_extra_at_most() {
        for (race, class, with, _) in guaranteed() {
            let mut extra = 0;
            for (id, t) in with.skills.iter() {
                let dice: Vec<Dice> = (race.skills.iter().chain(&class.skills))
                    .filter(|&&(s, _)| s == id)
                    .map(|&(_, d)| d)
                    .collect();
                let lo: i32 = dice.iter().map(Dice::min).sum();
                let hi: i32 = dice.iter().map(Dice::max).sum();
                let v = i32::from(t.value);
                if v > hi {
                    extra += 1;
                    assert!(v <= hi + race.class_skill.max(), "{} {id}", class.id);
                }
                assert!(v >= lo, "{} {id}: {v} < {lo}", class.id);
                assert_eq!(t.marks, 0);
            }
            assert!(extra <= 1, "{} {}", race.id, class.id);
        }
    }

    /// The same seed and choices, the same skills.
    #[test]
    fn the_same_seed_and_choices_roll_the_same_skills() {
        let content = content();
        let thief = start(&content, "human,female,thief", 1);
        assert_eq!(
            thief.skills,
            start(&content, "human,female,thief", 1).skills
        );
    }

    /// Every pairing of a race and a class (female), with and without optional skills, from one
    /// seed.
    fn optional_pairs() -> Vec<(RaceDef, ClassDef, Start, Start)> {
        let content = content();
        let plain = no_optional_content();
        let mut all = Vec::new();
        for race in &content.races().list {
            for class in content.classes() {
                let spec = CharacterSpec::new(&race.id, Gender::Female, &class.id);
                let with = spec.start(&content, 3, start_date()).expect("starts");
                let without = spec.start(&plain, 3, start_date()).expect("starts");
                all.push((race.clone(), class.clone(), with, without));
            }
        }
        all
    }

    /// An optional skill never moves another roll: the scores, the birth, the weapon skills,
    /// the kit, and every guaranteed skill are as without them.
    #[test]
    fn optional_skills_never_move_another_roll() {
        for (race, class, with, without) in optional_pairs() {
            let at = format!("{} {}", race.id, class.id);
            assert_eq!(with.stats, without.stats, "{at}");
            assert_eq!(with.character, without.character, "{at}");
            assert_eq!(with.weapon_skills, without.weapon_skills, "{at}");
            assert_eq!(with.kit, without.kit, "{at}");
            for (id, _) in without.skills.iter() {
                assert!(with.skills.get(id).is_some(), "{at} lost {id}");
            }
        }
    }

    /// What an optional skill adds is within its dice (both the class's and the race's when
    /// both may add it), and nothing else is added.
    #[test]
    fn an_optional_skill_adds_within_its_dice_and_nothing_else_moves() {
        for (race, class, with, without) in optional_pairs() {
            for (id, t) in with.skills.iter() {
                let added = i32::from(t.value) - i32::from(without.skills.value(id).unwrap_or(0));
                let of_class = (class.optional_skills.iter()).find(|o| o.skill == id);
                let of_race = (race.optional_skills.iter()).find(|o| o.skill == id);
                match of_class.or(of_race) {
                    None => assert_eq!(added, 0, "{} {} {id}", race.id, class.id),
                    Some(o) if added > 0 => {
                        let both = of_class.and(of_race).map_or(0, |r| r.dice.max());
                        assert!(
                            (o.dice.min()..=o.dice.max() + both).contains(&added),
                            "{id}"
                        );
                    }
                    Some(_) => {}
                }
            }
        }
    }

    /// The seed whose optional-skill stream for `spec` comes to `roll` on the chance of the
    /// optional skill at `at` (of the class's then the race's), every one before it missing.
    fn optional_roll(
        race: &RaceDef,
        class: &ClassDef,
        spec: &CharacterSpec,
        at: usize,
        roll: u32,
    ) -> u64 {
        let all: Vec<_> = class
            .optional_skills
            .iter()
            .chain(&race.optional_skills)
            .collect();
        crate::test_support::rig_seed(&format!("character/optional-skills/{spec}"), |r| {
            all[..at]
                .iter()
                .all(|o| r.below(100) >= u32::from(o.chance))
                && r.below(100) == roll
        })
    }

    /// Each optional skill, every class's (a human's) and every race's (a warrior's), comes on a
    /// roll under its chance and not on one of it. How often some come is a balance probe
    /// (`cargo xtask balance --only character_`).
    #[test]
    fn an_optional_skill_comes_on_a_roll_under_its_chance() {
        let content = content();
        let plain = no_optional_content();
        let human = content.race("human").expect("human");
        let warrior = content.class("warrior").expect("warrior");
        let pairs = (content.classes().iter().map(|c| (human, c)))
            .chain(content.races().list.iter().map(|r| (r, warrior)));
        for (race, class) in pairs {
            let spec = CharacterSpec::new(&race.id, Gender::Female, &class.id);
            let all: Vec<_> = class
                .optional_skills
                .iter()
                .chain(&race.optional_skills)
                .collect();
            for (at, o) in all.iter().enumerate() {
                if o.chance == 0 || o.chance >= 100 {
                    continue;
                }
                for (roll, comes) in [
                    (u32::from(o.chance) - 1, true),
                    (u32::from(o.chance), false),
                ] {
                    let seed = optional_roll(race, class, &spec, at, roll);
                    let with = spec.start(&content, seed, start_date()).expect("starts");
                    let without = spec.start(&plain, seed, start_date()).expect("starts");
                    let added = with.skills.value(o.skill) > without.skills.value(o.skill);
                    assert_eq!(added, comes, "{spec} {} on {roll}", o.skill);
                }
            }
        }
    }

    /// The same seed and choices, the same optional skills.
    #[test]
    fn the_same_seed_and_choices_roll_the_same_optional_skills() {
        let content = content();
        let one = start(&content, "elf,male,commoner", 7);
        assert_eq!(one.skills, start(&content, "elf,male,commoner", 7).skills);
    }

    /// Commoners of every race from a few seeds, with and without the skill choice.
    fn commoners() -> Vec<(Start, Start)> {
        let content = content();
        let plain = without(&["classes"], &["skill_choice = "]);
        let mut all = Vec::new();
        for race in &content.races().list {
            let spec = CharacterSpec::new(&race.id, Gender::Female, "commoner");
            for seed in 0..3 {
                let with = spec.start(&content, seed, start_date()).expect("starts");
                let before = spec.start(&plain, seed, start_date()).expect("starts");
                all.push((with, before));
            }
        }
        all
    }

    /// The commoner's skill choice is every profession but Enchanting, which binds magic and
    /// works no trade's material (#1430): no commoner grew up an enchanter.
    #[test]
    fn the_commoners_choice_is_every_trade() {
        let content = content();
        let choice = (content
            .class("commoner")
            .and_then(|c| c.skill_choice.as_ref()))
        .expect("a skill choice");
        let enchanting = content.skill_id("enchanting");
        let mut professions = content.recipes().professions();
        professions.retain(|&p| Some(p) != enchanting);
        assert_eq!(choice.skills, professions);
    }

    /// A commoner always starts with Handle Animal (#1406).
    #[test]
    fn a_commoner_always_starts_with_handle_animal() {
        let handle = content().skill_id("handle_animal").expect("the skill");
        for (with, _) in commoners() {
            assert!(with.skills.get(handle).is_some());
        }
    }

    /// A commoner starts with one profession more, within its dice, and nothing else moves.
    #[test]
    fn a_commoner_starts_with_one_profession_and_nothing_else_moves() {
        let content = content();
        let choice = (content
            .class("commoner")
            .and_then(|c| c.skill_choice.clone()))
        .expect("a skill choice");
        for (with, before) in commoners() {
            assert_eq!(with.stats, before.stats);
            let mut grew = Vec::new();
            for (id, t) in with.skills.iter() {
                let gain = i32::from(t.value) - i32::from(before.skills.value(id).unwrap_or(0));
                if !choice.skills.contains(&id) {
                    assert_eq!(gain, 0, "{id}");
                } else if gain > 0 {
                    grew.push(id);
                    assert!(
                        (choice.dice.min()..=choice.dice.max()).contains(&gain),
                        "{id}: {gain}"
                    );
                }
            }
            assert_eq!(grew.len(), 1, "{grew:?}");
        }
    }

    /// The profession is one even draw of the skill-choice stream: each on its own draw.
    #[test]
    fn each_profession_is_drawn_on_its_own_draw() {
        let content = content();
        let plain = without(&["classes"], &["skill_choice = "]);
        let choice = (content
            .class("commoner")
            .and_then(|c| c.skill_choice.clone()))
        .expect("a skill choice");
        let spec = spec("human,female,commoner");
        let n = choice.skills.len();
        for (at, &skill) in choice.skills.iter().enumerate() {
            let seed =
                crate::test_support::rig_seed(&format!("character/skill-choice/{spec}"), |r| {
                    r.index(n) == at
                });
            let with = spec.start(&content, seed, start_date()).expect("starts");
            let before = spec.start(&plain, seed, start_date()).expect("starts");
            assert!(
                with.skills.value(skill) > before.skills.value(skill),
                "{skill}"
            );
        }
    }

    /// A race without optional skills draws nothing more: the class's optional rolls are where
    /// they were; a race with them moves only its own (an invariant of each character).
    #[test]
    fn a_races_optional_skills_move_only_its_own() {
        let content = content();
        let classes_only = without_optional(&["races"]);
        for race in &content.races().list {
            for class in content.classes() {
                let spec = CharacterSpec::new(&race.id, Gender::Male, &class.id);
                let with = spec.start(&content, 5, start_date()).expect("starts");
                let before = spec.start(&classes_only, 5, start_date()).expect("starts");
                for (id, t) in with.skills.iter() {
                    let own = (race.optional_skills.iter()).any(|o| o.skill == id);
                    if !own {
                        let was = before.skills.value(id).unwrap_or(0);
                        assert_eq!(t.value, was, "{spec} {id}");
                    }
                }
            }
        }
    }

    /// A thief is always trained in Bluff (#2649, `docs/design/thief.md` §4.2).
    #[test]
    fn a_thief_is_always_trained_in_bluff() {
        let content = content();
        let bluff = content.skill_id("bluff").expect("the skill");
        for seed in 0..10 {
            let s = start(&content, "elf,male,thief", seed);
            assert!(s.skills.value(bluff).is_some(), "seed {seed}");
        }
    }

    /// A human adds the extra class skill to the class's skill its draw picks: each of a
    /// merchant's on its own draw (after the grants' dice).
    #[test]
    fn a_humans_extra_class_skill_goes_to_the_class_skill_its_draw_picks() {
        let content = content();
        let human = content.race("human").expect("human");
        let class = content.class("merchant").expect("merchant");
        let n = class.skills.len();
        let granted = |r: &mut Rng| {
            let mut skills = Skills::default();
            skills::roll_grants(&human.skills, &mut skills, r);
            skills::roll_grants(&class.skills, &mut skills, r);
            skills
        };
        for (at, &(skill, _)) in class.skills.iter().enumerate() {
            let rng = crate::test_support::rigged_stream("extra", |r| {
                granted(r);
                r.index(n) == at
            });
            let plain = granted(&mut rng.clone());
            let with = starting_skills(human, class, &mut rng.clone());
            for &(other, _) in &class.skills {
                let more = with.value(other) > plain.value(other);
                assert_eq!(more, other == skill, "draw {at}: {other}");
            }
        }
    }

    /// Every built-in combination starts with its scores within 4 to 22 and its potentials
    /// between its score and 40 (a race's `potential_percent` may lift one to the top), its eyes
    /// known, and a valid character (an invariant of each). How weak and how strong the scores
    /// come is a balance probe (`cargo xtask balance --only character_`).
    #[test]
    fn every_builtin_combination_starts_within_range() {
        let content = content();
        for race in &content.races().list {
            for gender in Gender::ALL {
                for class in content.classes() {
                    let spec = CharacterSpec::new(&race.id, gender, &class.id);
                    let start = spec.start(&content, 1, start_date()).expect("starts");
                    for stat in Stat::ALL {
                        let (s, p) = (start.stats.score(stat), start.stats.potential(stat));
                        assert!((4..=22).contains(&s), "{spec} {stat:?} {s}");
                        assert!(p >= s && p <= 40, "{spec} {stat:?} {p}");
                    }
                    assert!(content.vision(&start.vision).is_some());
                    assert!(start.character.check(&content).is_ok());
                }
            }
        }
    }
}
