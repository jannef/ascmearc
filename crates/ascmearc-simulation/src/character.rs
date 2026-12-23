//! Character creation: who the player is, made when a run
//! starts. A [`CharacterSpec`] is the choice — a race (`data/races.toml`) and a class
//! (`data/classes/`) — written `dwarf,warrior` on the command line. A [`Character`]
//! is what came of it in a run: the name, the choice, the birth date, and the birth sign
//! (`data/horoscope.toml`).
//!
//! - **Name**: chosen with the character, or one of the race's names (`data/names.toml`)
//!   picked from the run seed ([`random_name`]: the stream `character/name/<race>/<draw>`, so
//!   no other roll moves), at most [`MAX_NAME`]
//!   characters ([`check_name`]). A run told no name gets [`default_name`]: the scenario's own
//!   name for its own character, else the race's first random name. The rules never read it.
//! - **Age and birthday**: the age is uniform in the race's `age` range and the birthday
//!   (month, then day) uniform over the year, from the random stream `character/birth/<race>`.
//!   The birth date counts back from the run's start date, so the character is exactly that old
//!   on it ([`BirthDate::counted_back`]).
//! - **Height**: rolled from the race's `height` dice on the stream `character/height/<race>`
//!   (the lineage's own dice for a half-elf), so no other roll moves; the body's mass follows
//!   from it ([`crate::body`]).
//! - **Birth sign**: the horoscope's sign of the birth year
//!   ([`Horoscope::sign_of_year`](crate::content::Horoscope::sign_of_year)); never chosen.
//! - **Starting scores**: [`AVERAGE`] plus the race's adjustment, plus the class's, plus the
//!   sign's animal's and element's, kept within [`SCORES`](crate::stats::SCORES).
//! - **Potentials**: the races file's `base_potential` plus the race's potential adjustment,
//!   kept within the same range, then multiplied by the race's `potential_percent` for the stat
//!   (rounded to the nearest, a half up; humans' 150), within the range again and never below
//!   the starting score; like every potential they are hidden from the player.
//! - **Dice**: adjustments may be dice ([`Dice`](crate::dice::Dice)), rolled from the stream
//!   `character/rolls/<race>,<class>` in this order: the race's scores, the class's,
//!   the animal's, the element's (each in stat order), then the race's potentials, then the
//!   skills (below). Fixed numbers draw nothing.
//! - **Skills**: the race's and the class's skills, each by its dice, rolled
//!   after everything above (so they never change a score) in this order: the race's skills, the
//!   class's (each in skill order), then the race's extra class skill (`class_skill`, humans):
//!   one of the class's skills picked uniformly, then its dice. A skill both train sums the two.
//!   Every other skill is untrained, but for the class's and then the race's **optional skills**
//!   (ADOM-like; the half-elf's Bluff): each comes with its chance, then its dice, in skill
//!   order, from their own stream, `character/optional-skills/<race>,<class>`, the
//!   class's first, so no other roll moves (a race's draws come after every class's); a skill
//!   the race or the class trains too sums the two. The race's extra class skill picks among
//!   the guaranteed ones only. Last, a class's **skill choice** (`skill_choice`, the
//!   commoner's one profession): one of its skills picked uniformly, then its dice, from its own
//!   stream, `character/skill-choice/<race>,<class>`, so again nothing else moves; and the birth sign's
//!   skills, the animal's and then the element's, from `character/sign-skills/<race>,<class>`.
//! - **Eyes**: the player's vision profile is the race's.
//! - **Weapon skills**: the race's starting ranks plus the class's,
//!   and one set of the class's `weapon_skill_choice` if it has one, at most 10 each. Dice
//!   among them are rolled from their own stream,
//!   `character/weapon-skills/<race>,<class>`, in this order: the race's (in skill
//!   order), the class's, the pick of the choice (one draw), then the chosen set's; so the
//!   stat rolls above never move.
//! - **Fighting styles**: the class's starting ranks in styles, and
//!   one set of its `style_choice` if it has one, from yet another stream,
//!   `character/styles/<race>,<class>`: the class's (in skill order), the pick of the
//!   choice, then the chosen set's; so neither the stats nor the weapon skills move. Styles
//!   raise the styles they default to, like weapon skills.
//! - **Starting kit**: what the class gives, then the race, then
//!   the birth sign, from yet another stream, `character/kit/<race>,<class>`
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
use crate::talent::Talents;
use crate::time::{DAYS_PER_MONTH, GameTime, MONTHS_PER_YEAR};
use crate::weapon_skills::{self, WeaponSkills};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// What the player chooses: a race and a class, by id, and the talents picked at
/// creation. Written `race,class` (`dwarf,warrior`) on the command line (the
/// talents with `--talents`); an object with those fields in scenarios, replays, and saves.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterSpec {
    pub race: String,
    pub class: String,
    /// The talents picked at creation, in the order taken, each `id` or
    /// `id:choice` (`weapon_focus:long_blades`). Empty: none chosen, so a run that starts with
    /// the character's kit takes the Random picks (`world/character/creation.rs`) and records them here.
    /// May be left out of a replay's JSON (`replay.rs`), where it reads as empty.
    #[serde(default)]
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
    pub born: BirthDate,
    /// Their height in whole centimetres, rolled once from their race's dice (`height` in
    /// `data/races.toml`); 0 for a race without a body. Their mass follows from it
    /// ([`crate::body`]).
    pub height: u16,
    /// The birth sign; `None` for content without a horoscope.
    pub sign: Option<Sign>,
    /// The background story told when the run began, by ids: the
    /// text is told again from the content (`background::retell`). Empty for a character
    /// nobody chose.
    pub story: Vec<crate::background::Told>,
    /// The familiar they remember: the kind, name, and tier of the last that came to them, set
    /// as it comes (`World::make_familiar`) and kept after it dies, so a familiar spell of its
    /// tier brings that one back. While one lives it is this one.
    pub familiar: Option<RememberedFamiliar>,
    /// The creature type they were changed into for good (`World::change_species`, a rat):
    /// their species in place of their race, whose id `spec.race` still keeps.
    pub species: Option<CreatureId>,
    /// What the bounds of a score and of a potential added to each at the last change of race
    /// ([`Stats::shift`]): the next change takes it back first, so going round gains nothing.
    pub bent: PerStat<(i32, i32)>,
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
    /// The racial table of their species: the creature type's they
    /// were changed into for good ([`Character::species`]), else their race's.
    pub fn table<'c>(&self, content: &'c Content) -> Option<&'c RaceDef> {
        match self.species {
            Some(t) => content.species(crate::content::Species::Type(t)),
            None => content.race(&self.spec.race),
        }
    }

    /// The race they are of now, by id, with `talents` held: the lineage whose template they hold
    /// (a half-elf, a human holding it), else their [`Character::table`]'s. The one answer for
    /// whatever names a race.
    pub fn lineage<'a>(&'a self, content: &'a Content, talents: &Talents) -> &'a str {
        let race = (self.table(content)).map_or(self.spec.race.as_str(), |r| &r.id);
        content.races().lineage_of(race, |t| talents.has(t))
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
        Some(content.horoscope().name(sign))
    }

    /// The birth sign as a sentence names it: `sign:<element>.<animal>` where the horoscope has
    /// both parts, else [`Character::sign_name`]'s text; `None` without one.
    pub fn sign_arg(&self, content: &Content) -> Option<crate::lang::Arg> {
        let sign = self.sign.as_ref()?;
        match content.horoscope().parts(sign) {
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
    /// the element's, then a lucky day's. None without a sign.
    pub fn grants<'c>(&self, content: &'c Content) -> Vec<&'c str> {
        match &self.sign {
            Some(sign) => content.horoscope().grants(sign, self.born.day),
            None => Vec::new(),
        }
    }

    /// Whether `content` has everything this character names: race, class, and sign.
    pub fn check(&self, content: &Content) -> Result<(), String> {
        self.spec.check(content)?;
        match &self.sign {
            None => Ok(()),
            Some(sign) if content.horoscope().parts(sign).is_some() => Ok(()),
            Some(sign) => Err(format!(
                "unknown birth sign `{} {}`",
                sign.element, sign.animal
            )),
        }
    }
}

/// The longest name a character may have, in characters.
pub const MAX_NAME: usize = 20;

/// The name of a character there is no name for: no names for their race, and no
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
/// race's names (`data/names.toml`), from the stream `character/name/<race>/<draw>`. `None`
/// when there are none to pick from.
pub fn random_name(
    content: &Content,
    seed: u64,
    spec: &CharacterSpec,
    draw: u32,
) -> Option<String> {
    let names = content.names().offered(&spec.race);
    if names.is_empty() {
        return None;
    }
    let label = format!("character/name/{}/{draw}", spec.race);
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
    /// What the race adds to the hit points (a class adds none).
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
    /// A character of `race` and `class`, with no talents picked yet.
    pub fn new(race: impl Into<String>, class: impl Into<String>) -> Self {
        Self {
            race: race.into(),
            class: class.into(),
            talents: Vec::new(),
        }
    }

    /// Whether `other` is the same race and class (whatever talents either picked).
    pub fn same_choice(&self, other: &CharacterSpec) -> bool {
        self.race == other.race && self.class == other.class
    }

    /// This race and class with `talents` picked at creation.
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

    /// [`CharacterSpec::check`], and that the class is open to the race (no goblin
    /// paladin): what `--character` asks of
    /// a character. A hidden class passes (the everyday folk
    /// stay usable there, for development and tests).
    pub fn check_open(&self, content: &Content) -> Result<(), String> {
        let race = self.race(content)?;
        let class = self.class(content)?;
        match class.refuses(race) {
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
        let born = birth(race, seed, today);
        let horoscope = content.horoscope();
        let sign = horoscope.sign_of_year(born.year);
        let stream = |label: &str| Rng::stream(seed, &format!("character/{label}/{self}"));
        let mut rng = stream("rolls");
        let mut by = stats::roll(&race.stats, &mut rng);
        let mut add = |more: PerStat<i32>| {
            for stat in Stat::ALL {
                by[stat] += more[stat];
            }
        };
        add(stats::roll(&class.stats, &mut rng));
        if let Some((animal, element)) = horoscope.parts(&sign) {
            add(stats::roll(&animal.stats, &mut rng));
            add(stats::roll(&element.stats, &mut rng));
        }
        let nudge = horoscope.alignment(&sign);
        let potential = stats::roll(&race.potential, &mut rng);
        let mut skills = starting_skills(race, class, &mut rng);
        optional_skills(race, class, &mut skills, &mut stream("optional-skills"));
        skill_choice(class, &mut skills, &mut stream("skill-choice"));
        if let Some((school, dice)) = class.school(content, &self.race) {
            skills.add(school, dice.roll(&mut stream("school")));
        }
        if let Some((animal, element)) = horoscope.parts(&sign) {
            let mut rng = stream("sign-skills");
            skills::roll_grants(&animal.skills, &mut skills, &mut rng);
            skills::roll_grants(&element.skills, &mut skills, &mut rng);
        }
        let (weapon_skills, trained) = self.weapon_skills(content, seed);
        let mut character = Character {
            name: random_name(content, seed, self, 0).unwrap_or_else(|| NAMELESS.into()),
            spec: self.clone(),
            born,
            height: height(race, seed),
            sign: Some(sign),
            story: Vec::new(),
            familiar: None,
            species: None,
            bent: PerStat::splat((0, 0)),
        };
        let kit = kit::roll(content, &character, &trained, seed);
        // A lineage's character is of its race (a half-elf a human), and holds its template from
        // the start (`World::start_run`).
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

/// The height in centimetres of a character of `race` in a run with `seed`: its dice, from a
/// stream of its own (`character/height/<race>`), so no other roll moves; 0 without a body.
pub(crate) fn height(race: &RaceDef, seed: u64) -> u16 {
    let Some(body) = race.body else {
        return 0;
    };
    let mut rng = Rng::stream(seed, &format!("character/height/{}", race.id));
    u16::try_from(body.height.roll(&mut rng).max(1)).unwrap_or(u16::MAX)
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

/// The class's and the race's optional skills, added to `skills`: each by its chance, then its
/// dice, the class's first (so a race's never move a class's draws).
fn optional_skills(race: &RaceDef, class: &ClassDef, skills: &mut Skills, rng: &mut Rng) {
    for o in class.optional_skills.iter().chain(&race.optional_skills) {
        if rng.chance(u32::from(o.chance)) {
            skills.add(o.skill, o.dice.roll(rng));
        }
    }
}

/// The class's one skill picked at random (`skill_choice`, the commoner's profession), added to
/// `skills`: the pick, then its dice; nothing drawn for a class without one.
fn skill_choice(class: &ClassDef, skills: &mut Skills, rng: &mut Rng) {
    if let Some(choice) = &class.skill_choice {
        let skill = choice.skills[rng.index(choice.skills.len())];
        skills.add(skill, choice.dice.roll(rng));
    }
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
    /// `race,class`, as on the command line. Never the talents: the random
    /// streams keyed by it (`character/rolls/<spec>`, ...) do not move with them.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{}", self.race, self.class)
    }
}

impl FromStr for CharacterSpec {
    type Err = String;

    /// `race,class` (`dwarf,warrior`). The race and class are checked against content when a
    /// run starts ([`CharacterSpec::check`]).
    fn from_str(text: &str) -> Result<Self, String> {
        let parts: Vec<&str> = text.split(',').map(str::trim).collect();
        let [race, class] = parts[..] else {
            return Err(format!(
                "expected RACE,CLASS (e.g. dwarf,warrior), got `{text}`"
            ));
        };
        if race.is_empty() || class.is_empty() {
            return Err(format!(
                "the race and the class must be named, got `{text}`"
            ));
        }
        Ok(Self::new(race, class))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;
    use crate::content::OptionalSkill;
    use crate::dice::Dice;
    use crate::skills::SkillId;
    use crate::test_support::builtin as content;
    use crate::test_support::{drawing, refused, rig_seed, scene};
    use std::collections::BTreeSet;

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
    /// horoscope of one animal and one element.
    fn fixed_content() -> Content {
        // The stories' lines name the builtin animals and elements too.
        let mut files = scene("").without_stories().files();
        let races = include_str!("../../../assets/data/races.toml");
        files.insert(
            "data/races.toml",
            &format!(
                "{races}\n[[race]]\nid = \"giant\"\nname = \"Giant\"\ndescription = \"\"\n\
                 vision = \"normal\"\nage = [20, 20]\nfaith = \"mynster\"\n\
                 stats = {{ strength = 4, dexterity = -2 }}\npotential = {{ strength = 3 }}\n"
            ),
        );
        // The raced rows (the wizard's; the bard's) name every race: the giant
        // starts as a human does.
        files.edit_table("classes", |text| {
            text.replace("races = [\"human\"", "races = [\"human\", \"giant\"")
        });
        files.insert(
            "data/classes/99-brute.toml",
            "[[class]]\nid = \"brute\"\nname = \"Brute\"\ndescription = \"\"\n\
             stats = { strength = \"1d4\", intelligence = -3 }\n",
        );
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
        Content::load(&files).expect("valid content")
    }

    #[test]
    fn specs_parse_and_print_as_race_class() {
        let dwarf = spec("dwarf,warrior");
        assert_eq!(dwarf.race, "dwarf");
        assert_eq!(dwarf.class, "warrior");
        assert_eq!(dwarf.to_string(), "dwarf,warrior");
        assert_eq!(spec(" elf , wizard "), spec("elf,wizard"));
        for (bad, why) in [
            ("dwarf", "expected RACE,CLASS"),
            // No gender is chosen, nor a faith: a third word is refused.
            ("dwarf,female,warrior", "expected RACE,CLASS"),
            ("dwarf,warrior,spark", "expected RACE,CLASS"),
            ("dwarf,warrior,", "expected RACE,CLASS"),
            (",warrior", "must be named"),
        ] {
            let err = bad.parse::<CharacterSpec>().unwrap_err();
            assert!(err.contains(why), "{bad}: {err}");
        }
        let json = serde_json::to_string(&dwarf).expect("serializes");
        assert_eq!(json, r#"{"race":"dwarf","class":"warrior","talents":[]}"#);
        assert_eq!(
            serde_json::from_str::<CharacterSpec>(&json).ok(),
            Some(dwarf)
        );
    }

    #[test]
    fn scores_add_race_class_animal_and_element_to_ten() {
        let content = fixed_content();
        // Giant: St +4 Dx -2; brute: St +1d4 In -3; ox: St +1 To +2; stone: Wi +1.
        let rolls = |two: u32| rig_seed("character/rolls/giant,brute", |r| r.below(4) == two);
        let strong = start(&content, "giant,brute", rolls(3));
        assert_eq!(scores(&strong.stats)[0], 19);
        let giant = start(&content, "giant,brute", rolls(1));
        assert_eq!(scores(&giant.stats), [17, 8, 12, 7, 11, 10]);
        // Potentials: 15 plus the race's (St +3), never below the score.
        assert_eq!(potentials(&giant.stats), [18, 15, 15, 15, 15, 15]);
        assert_eq!(giant.vision, "normal");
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

    /// The birth and the height are the race's rolls: the class moves neither.
    #[test]
    fn the_class_moves_no_birthday_and_no_height() {
        let content = content();
        let a = start(&content, "elf,wizard", 9).character;
        let b = start(&content, "elf,merchant", 9).character;
        assert_eq!((a.born, a.height), (b.born, b.height));
        assert_eq!(a.height, height(content.race("elf").expect("elf"), 9));
    }

    /// The height is the race's dice, on a stream of its own.
    #[test]
    fn a_height_is_the_races_dice() {
        let content = content();
        let mut race = content.race("elf").expect("elf").clone();
        let body = race.body.as_mut().expect("a body");
        body.height = "2d6+150".parse().expect("dice");
        let seed = rig_seed("character/height/elf", |r| {
            (r.below(6), r.below(6)) == (1, 4)
        });
        assert_eq!(height(&race, seed), 157);
        race.body = None;
        assert_eq!(height(&race, seed), 0, "no body");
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
            let seed = rig_seed("character/birth/human", |r| {
                r.range(young, old) == age && r.range(1, 12) == month && r.range(1, 30) == day
            });
            let c = start(&content, "human,commoner", seed).character;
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
    fn the_sign_is_the_birth_years_and_changes_on_the_first_of_frostmere() {
        let content = content();
        let h = content.horoscope();
        // On 1 Frostmere 1444 someone aged 27 with a birthday on 30 Deepwinter was born in 1416,
        // one with a birthday that day in 1417: across the year boundary, another sign.
        let today = date(1444, 1, 1);
        let late = BirthDate::counted_back(today, 27, 12, 30);
        let early = BirthDate::counted_back(today, 27, 1, 1);
        assert_eq!((late.year, early.year), (1416, 1417));
        assert_ne!(h.sign_of_year(late.year), h.sign_of_year(early.year));
        let c = start(&content, "gnome,bard", 1).character;
        assert_eq!(c.sign, Some(h.sign_of_year(c.born.year)));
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

    /// A name is one even draw among those offered: the first on the lowest draw, the last on
    /// the highest.
    #[test]
    fn a_random_name_is_drawn_evenly_among_those_offered() {
        let content = content();
        let names = content.names().offered("dwarf");
        let n = names.len();
        for at in [0, n - 1] {
            let seed = rig_seed("character/name/dwarf/0", |r| r.index(n) == at);
            let name = random_name(&content, seed, &spec("dwarf,warrior"), 0);
            assert_eq!(name.as_deref(), Some(names[at]));
        }
    }

    /// The class plays no part in the name.
    #[test]
    fn a_random_name_is_the_same_for_every_class() {
        let content = content();
        let dwarf = spec("dwarf,warrior");
        let ascetic = spec("dwarf,ascetic");
        assert_eq!(
            random_name(&content, 7, &ascetic, 0),
            random_name(&content, 7, &dwarf, 0)
        );
    }

    /// A new character starts with the first draw.
    #[test]
    fn a_new_character_takes_the_first_random_name() {
        let content = content();
        let c = start(&content, "dwarf,warrior", 7).character;
        assert_eq!(
            Some(c.name),
            random_name(&content, 7, &spec("dwarf,warrior"), 0)
        );
    }

    #[test]
    fn the_default_name_is_the_scenarios_for_its_own_character() {
        let content = content();
        let showcase = content.scenario("showcase").expect("showcase");
        let own = showcase.character.clone().expect("a character");
        let named = showcase.character_name.as_deref().expect("a name");
        assert_eq!(default_name(&content, showcase, 1, &own), named);
        assert_eq!(default_name(&content, showcase, 99, &own), named);
        let dwarf = spec("dwarf,warrior");
        assert_eq!(
            Some(default_name(&content, showcase, 1, &dwarf)),
            random_name(&content, 1, &dwarf, 0)
        );
    }

    #[test]
    fn characters_round_trip_and_check_against_content() {
        let content = content();
        let c = start(&content, "elf,ranger", 4).character;
        let json = serde_json::to_string(&c).expect("serializes");
        assert!(json.contains(&format!(r#""name":"{}""#, c.name)), "{json}");
        assert!(
            json.contains(r#""spec":{"race":"elf","class":"ranger","talents":[]}"#),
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
            spec("orc,warrior")
                .start(&content, 1, start_date())
                .unwrap_err(),
            "unknown race `orc`"
        );
        assert_eq!(
            spec("human,necromancer").check(&content).unwrap_err(),
            "unknown class `necromancer`"
        );
        assert!(spec("half_orc,witch").check(&content).is_ok());
    }

    #[test]
    fn classes_are_closed_to_some_races() {
        let content = content();
        let refused = |text: &str| spec(text).check_open(&content).err();
        // A class is closed by race alone: any drow may be a priest.
        assert_eq!(refused("drow,priest"), None);
        assert_eq!(
            refused("elf,witch").as_deref(),
            Some("`elf,witch` is refused: an elf cannot be a witch")
        );
        // What character creation offers is exactly what is open and not hidden.
        for race in &content.races().list {
            let offered: Vec<&str> = (content.classes_offered(&race.id).iter())
                .map(|c| c.id.as_str())
                .collect();
            assert!(!offered.is_empty(), "{}", race.id);
            for class in content.classes() {
                let open = (CharacterSpec::new(&race.id, &class.id))
                    .check_open(&content)
                    .is_ok();
                assert_eq!(offered.contains(&class.id.as_str()), open && !class.hidden);
            }
        }
    }

    #[test]
    fn class_limits_name_known_races() {
        let paladin = "data/classes/06-paladin.toml";
        refused(&[(paladin, "\"goblin\"", "\"orc\"", "unknown race `orc`")]);
    }

    /// The skills by name, for a fixture's grants: some of the content's, whatever they do.
    fn skill(id: &str) -> SkillId {
        content().skill_id(id).expect(id)
    }

    fn dice(text: &str) -> Dice {
        text.parse().expect("dice")
    }

    /// `skills` as a list of ids and values.
    fn listed(skills: &Skills) -> Vec<(SkillId, u8)> {
        let mut all: Vec<_> = skills.iter().map(|(id, t)| (id, t.value)).collect();
        all.sort();
        all
    }

    /// A race and a class without a skill, to grant some.
    fn unskilled() -> (RaceDef, ClassDef) {
        let content = content();
        let mut race = content.race("human").expect("human").clone();
        let mut class = content.class("warrior").expect("warrior").clone();
        (race.skills, race.optional_skills) = (Vec::new(), Vec::new());
        (class.skills, class.optional_skills) = (Vec::new(), Vec::new());
        race.class_skill = Dice::fixed(0);
        (race, class)
    }

    /// The race's skills, then the class's, are rolled and added up; then the race's extra goes
    /// to the class's skill the next draw picks.
    #[test]
    fn a_character_starts_with_the_skills_of_its_race_and_class() {
        let [heal, mining, stealth] = ["heal", "mining", "stealth"].map(skill);
        let (mut race, mut class) = unskilled();
        race.skills = vec![(heal, dice("1d6+10")), (stealth, Dice::fixed(5))];
        class.skills = vec![(heal, dice("1d6")), (mining, Dice::fixed(20))];
        let grants = [(6, 2), (6, 4)];
        let plain = starting_skills(&race, &class, &mut drawing("skills", &grants));
        let mut values = vec![(heal, 18), (mining, 20), (stealth, 5)];
        values.sort();
        assert_eq!(listed(&plain), values);
        race.class_skill = dice("1d4");
        for (pick, (skill, _)) in class.skills.iter().enumerate() {
            let [first, second] = grants;
            let draws = [first, second, (2, pick as u32), (4, 3)];
            let with = starting_skills(&race, &class, &mut drawing("skills", &draws));
            let more = (values.iter()).map(|&(id, v)| (id, v + 4 * u8::from(id == *skill)));
            assert_eq!(listed(&with), more.collect::<Vec<_>>(), "draw {pick}");
        }
        class.skills.clear();
        let mut rng = drawing("skills", &grants);
        let alone = starting_skills(&race, &class, &mut rng);
        assert_eq!(listed(&alone).len(), 2, "no class skill to add to");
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
    /// Evocation, and no other school (#2801 §4).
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
            let start = start(&content, &format!("{},wizard", race.id), 7);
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
    /// Evocation beside it (#2795 §4).
    #[test]
    fn a_bard_starts_trained_in_its_spells_school_alone() {
        let content = content();
        let bard = content.class("bard").expect("bard");
        for race in &content.races().list {
            let (school, _) = bard.school(&content, &race.id).expect("a school");
            let start = start(&content, &format!("{},bard", race.id), 7);
            let wanted = BTreeSet::from([content.skill(school).id.clone()]);
            assert_eq!(schools(&content, &start), wanted, "{}", race.id);
        }
    }

    /// A raced row's school is trained by the class's `school_dice`, added to what its `skills`
    /// give that school: a wizard whose spell is Evocation rolls Evocation twice, summed. On
    /// fixed dice, so every value is exact; the human's extra class skill may land anywhere, so
    /// humans are left out.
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
            let start = start(&content, &format!("{},wizard", race.id), 3);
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

    /// Names, optional skills, and a skill choice each have a stream of their own, and the skills
    /// granted for sure are rolled last: none moves anything else a character starts with. The
    /// optional skill drawn and the one chosen are what a new character has more.
    #[test]
    fn names_and_skills_never_move_another_roll() {
        let content = content();
        let without = |fields: &[&str]| {
            let kept = |text: &str| -> String {
                let line = |l: &&str| !fields.iter().any(|f| l.starts_with(f));
                text.lines().filter(line).collect::<Vec<_>>().join("\n")
            };
            let scene = scene("").rewrite("classes", kept).rewrite("races", kept);
            scene.file("data/names.toml", "").content()
        };
        let by_chance = ["optional_skills = ", "skill_choice = "];
        let any = [
            "optional_",
            "skill_choice",
            "skills = ",
            "class_skill",
            "school_dice",
        ];
        let race = content.race("dwarf").expect("dwarf");
        let class = content.class("commoner").expect("commoner");
        let [optional] = &race.optional_skills[..] else {
            panic!("one optional skill");
        };
        let choice = &class.skill_choice.as_ref().expect("a choice").skills;
        // The race's optional skill comes, and none of the class's.
        let seed = rig_seed("character/optional-skills/dwarf,commoner", |r| {
            let mut comes = |o: &OptionalSkill| r.below(100) < u32::from(o.chance);
            !class.optional_skills.iter().any(&mut comes) && comes(optional)
        });
        let with = start(&content, "dwarf,commoner", seed);
        let bare = start(&without(&by_chance), "dwarf,commoner", seed);
        let more: Vec<SkillId> = (with.skills.iter())
            .map(|(id, _)| id)
            .filter(|&id| with.skills.value(id) != bare.skills.value(id))
            .collect();
        assert_eq!(more.len(), 2, "{more:?}");
        assert!(more.contains(&optional.skill));
        assert!(
            more.iter()
                .any(|id| *id != optional.skill && choice.contains(id))
        );
        let untrained = start(&without(&any), "dwarf,commoner", seed);
        for other in [bare, untrained] {
            let mut same = with.clone();
            same.character.name = other.character.name.clone();
            same.skills = other.skills.clone();
            assert_eq!(same, other);
        }
    }

    /// An optional skill comes on a draw under its chance and not on one of it, with its dice;
    /// the class's are drawn before the race's.
    #[test]
    fn an_optional_skill_comes_on_a_draw_under_its_chance() {
        let [heal, mining] = ["heal", "mining"].map(skill);
        let (mut race, mut class) = unskilled();
        let optional = |skill, chance, dice| OptionalSkill {
            skill,
            chance,
            dice,
        };
        class.optional_skills = vec![optional(heal, 30, dice("1d4"))];
        race.optional_skills = vec![optional(mining, 40, Dice::fixed(6))];
        for (draws, came) in [
            (&[(100, 29), (4, 2), (100, 39)][..], (Some(3), Some(6))),
            (&[(100, 29), (4, 2), (100, 40)], (Some(3), None)),
            (&[(100, 30), (100, 39)], (None, Some(6))),
            (&[(100, 30), (100, 40)], (None, None)),
        ] {
            let mut skills = Skills::default();
            optional_skills(&race, &class, &mut skills, &mut drawing("optional", draws));
            assert_eq!(
                (skills.value(heal), skills.value(mining)),
                came,
                "{draws:?}"
            );
        }
    }

    /// The commoner's skill choice is every profession but Enchanting, which binds magic and
    /// works no trade's material: no commoner grew up an enchanter.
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

    /// A class's choice is one of its skills by an even draw, with its dice.
    #[test]
    fn a_skill_choice_is_the_skill_its_draw_picks() {
        let content = content();
        let mut class = content.class("commoner").expect("commoner").clone();
        let choice = class.skill_choice.as_mut().expect("a choice");
        choice.skills = ["heal", "mining", "stealth"].map(skill).to_vec();
        choice.dice = dice("1d6");
        for (pick, id) in choice.skills.clone().into_iter().enumerate() {
            let mut skills = Skills::default();
            let draws = [(3, pick as u32), (6, 1)];
            skill_choice(&class, &mut skills, &mut drawing("choice", &draws));
            assert_eq!(listed(&skills), [(id, 2)]);
        }
    }

    /// A new character is trained in what its race, its class, its raced row, and its birth sign
    /// train, for sure or by chance, and in nothing else.
    #[test]
    fn a_new_character_is_trained_by_its_race_class_school_and_sign() {
        let content = content();
        let (race, class) = (content.race("elf"), content.class("wizard"));
        let (race, class) = (race.expect("elf"), class.expect("wizard"));
        let start = start(&content, "elf,wizard", 1);
        let sign = start.character.sign.as_ref().expect("a sign");
        let (animal, element) = content.horoscope().parts(sign).expect("known");
        let granted = [&race.skills, &class.skills, &animal.skills, &element.skills];
        let mut granted: BTreeSet<SkillId> = granted.into_iter().flatten().map(|g| g.0).collect();
        granted.extend(class.school(&content, "elf").map(|(school, _)| school));
        let trained: BTreeSet<SkillId> = start.skills.iter().map(|(id, _)| id).collect();
        assert!(trained.is_superset(&granted));
        let optional = race.optional_skills.iter().chain(&class.optional_skills);
        granted.extend(optional.map(|o| o.skill));
        assert!(trained.is_subset(&granted));
        assert!(start.skills.iter().all(|(_, t)| t.marks == 0));
    }

    /// Every built-in combination starts, a valid character with eyes the content knows and no
    /// potential below its score. How weak and how strong the scores come is a balance probe
    /// (`cargo xtask balance --only character_`).
    #[test]
    fn every_builtin_combination_starts() {
        let content = content();
        for race in &content.races().list {
            for class in content.classes() {
                let spec = CharacterSpec::new(&race.id, &class.id);
                let start = spec.start(&content, 1, start_date()).expect("starts");
                let stats = &start.stats;
                let fair = |s: Stat| stats.potential(s) >= stats.score(s);
                assert!(Stat::ALL.into_iter().all(fair), "{spec} {stats:?}");
                assert!(content.vision(&start.vision).is_some());
                assert!(start.character.check(&content).is_ok());
            }
        }
    }
}
