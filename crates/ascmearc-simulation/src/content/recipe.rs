//! Recipes (`assets/data/recipes/<skill>/<id>.toml`, `data/recipes.toml`; docs/dev/items.md):
//! what a profession makes, as data.
//!
//! A **profession** is a skill with a directory of recipes (`recipes/alchemy/`): the abilities
//! menu lists one row for it ([`crate::ability::Ability::Profession`]), which opens its screen.
//! Each file holds one `[[recipe]]`, its file name its id (unique across professions); they are
//! read in path order into [`Content::recipes`], a [`RecipeId`] being an index (never saved:
//! actions name recipes by id). A recipe is either **built in** (`use`: Jewelcraft's Cut and Set)
//! or **generic** (a `result` made from its inputs). `data/recipes.toml` holds what the
//! professions share: each one's line, stat, and verb, and the bands ([`RecipeSettings`]).
//! Recipes are known by skill value (`from`), never learned: there is no state.

use super::table::{Ref, Table};
use super::{Content, ContentError, Landscape, ObjectDef, ObjectId, SkillDef};
use crate::dice::Dice;
use crate::skills::SkillId;
use crate::stats::Stat;
use crate::text::capitalized;
use serde::Deserialize;

/// Index of a recipe in [`Content::recipes`]: in path order. Not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecipeId(pub u16);

/// A built-in recipe: the work its row begins, in place of the generic making.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecipeUse {
    /// Cut or re-cut a loose gem (`world/crafting/cut.rs`).
    Cut,
    /// Set a cut gem in an item (`world/crafting/set.rs`).
    Set,
}

impl RecipeUse {
    /// The row's name when the recipe gives none.
    pub const fn name(self) -> &'static str {
        match self {
            RecipeUse::Cut => "Cut",
            RecipeUse::Set => "Set",
        }
    }
}

/// What a recipe uses up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipeInput {
    pub object: ObjectId,
    /// How many, for the whole work (or for each one made, with `per_made`).
    pub count: u32,
    pub per_made: bool,
}

/// How many a generic recipe makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeCount {
    /// Dice (`count = 10`, `count = "2d6"`; 1 by default).
    Dice(Dice),
    /// Fletch's rule (`count = "fletch"`): `fletch.toml`'s count and Woodcraft's share, the
    /// margin scaling it by the counted bands; the ranger's Fletcher read with it (the arrows
    /// and bolts, `world/crafting/craft_make.rs`).
    Fletch,
}

/// What a generic recipe makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipeResult {
    pub object: ObjectId,
    /// How many: above 1 only for a stackable object.
    pub count: RecipeCount,
}

/// One recipe (the module docs; `data/recipes.toml` has the fields).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeDef {
    /// The file name: what `craft:ID` names.
    pub id: String,
    /// The profession: the skill whose directory it is in.
    pub skill: SkillId,
    /// The row's name: the given one, else the result's (capitalized) or the use's.
    pub name: String,
    /// What a generic recipe makes; `None` for a built-in one.
    pub result: Option<RecipeResult>,
    /// At most one of them `per_made`: the stack the maker chooses.
    pub inputs: Vec<RecipeInput>,
    /// The check's base.
    pub difficulty: i32,
    /// The work's time, in seconds.
    pub seconds: u32,
    /// A knife carried.
    pub knife: bool,
    /// A launcher ready that shoots the result (its `ammo`; `data/fletch.toml`'s `[[makes]]`).
    pub launcher: bool,
    /// The trained value the recipe is listed from (0: anyone with the skill).
    pub from: u16,
    /// The built-in work the row begins, if it is one.
    pub uses: Option<RecipeUse>,
    /// What a brew spoils into (stackable; the inputs are spent): a failed check's, and one's
    /// failed by `fumble_by` or more. Every recipe that makes one thing has both, no other any.
    pub spoils: Option<[ObjectId; 2]>,
}

super::table::record!(RecipeDef: RecipeId = "recipe");

impl RecipeDef {
    /// Whether it is counted: makes a batch, its size by the check's margin.
    pub fn is_counted(&self) -> bool {
        match self.result.map(|r| r.count) {
            Some(RecipeCount::Dice(dice)) => dice.max() > 1,
            Some(RecipeCount::Fletch) => true,
            None => false,
        }
    }

    /// The input whose stack the maker chooses, for it caps the batch (the flaming arrows'
    /// arrows).
    pub fn chosen(&self) -> Option<&RecipeInput> {
        self.inputs.iter().find(|i| i.per_made)
    }
}

/// What `data/recipes.toml` says of a profession.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfessionText {
    pub skill: SkillId,
    /// Its abilities-menu row's line ("Your recipes as a woodworker.").
    pub description: String,
    /// The check's stat.
    pub stat: Stat,
    /// The dialog's verb ("Brew"); "Make" without one.
    pub verb: Option<String>,
    /// What is said when a brew fails ("The brew clouds over.").
    pub failed: Option<String>,
    /// What is said when a brew fails by `fumble_by` or more.
    pub fumbled: Option<String>,
}

/// The settings of `data/recipes.toml` the recipes share.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeSettings {
    /// The check's margin from which a batch of ammunition is Fine.
    pub fine: i32,
    /// The margin from which it is Marvellous.
    pub marvellous: i32,
    /// The margin from which it is a Masterwork.
    pub masterwork: i32,
    /// The margins a gem's cut rises by, a cut a step (crude below one step, flawless at four).
    pub cut_step: i32,
    /// How far below the difficulty a counted recipe still makes half its count.
    pub half_within: i32,
    /// How far below the difficulty a counted recipe still makes one.
    pub one_within: i32,
    /// How far a recipe's check fails for its `fumble` object (an alchemist's blunder).
    pub fumble_by: i32,
    /// How far a Cut check fails for the gem to shatter.
    pub cut_shatters_by: i32,
    /// How far a Set check fails for the gem to shatter.
    pub set_shatters_by: i32,
    /// The landscapes where wood is free (arrows and bolts take no billet).
    pub free_wood: Vec<Landscape>,
}

impl RecipeSettings {
    /// The floors of a batch's grades ([`crate::check::band`]): Plain from 0, then Fine,
    /// Marvellous, and Masterwork.
    pub const fn grade_floors(&self) -> [i32; 4] {
        [0, self.fine, self.marvellous, self.masterwork]
    }

    /// The floors of a counted recipe's batch ([`crate::check::band`]): one within
    /// `one_within`, half within `half_within`, all from 0.
    pub const fn counted_floors(&self) -> [i32; 3] {
        [-self.one_within, -self.half_within, 0]
    }
}

/// Every recipe in path order, the professions' texts, and the shared settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recipes {
    pub list: Table<RecipeDef>,
    pub professions: Vec<ProfessionText>,
    /// `data/recipes.toml`'s settings: `None` only while the load reads them.
    settings: Option<RecipeSettings>,
}

impl Recipes {
    /// `data/recipes.toml`'s settings.
    pub fn settings(&self) -> &RecipeSettings {
        (self.settings.as_ref()).expect("the loader requires data/recipes.toml")
    }

    /// The skills with a recipe directory, in skill order: the professions.
    pub fn professions(&self) -> Vec<SkillId> {
        let mut skills: Vec<SkillId> = self.list.iter().map(|r| r.skill).collect();
        skills.sort();
        skills.dedup();
        skills
    }

    /// The recipes of profession `skill`, in path order, with their ids.
    pub fn of(&self, skill: SkillId) -> impl Iterator<Item = (RecipeId, &RecipeDef)> {
        (self.list.iter().enumerate())
            .filter(move |(_, r)| r.skill == skill)
            .map(|(i, r)| (RecipeId(i as u16), r))
    }

    /// The first recipe running built-in `uses` (the Cut list's: what `craft:` names).
    pub fn of_use(&self, uses: RecipeUse) -> Option<&RecipeDef> {
        self.list.iter().find(|r| r.uses == Some(uses))
    }

    /// The recipe with id `name`.
    pub fn id(&self, name: &str) -> Option<RecipeId> {
        self.list.id(name)
    }

    /// What `data/recipes.toml` says of `skill`, a profession.
    pub fn profession(&self, skill: SkillId) -> &ProfessionText {
        (self.professions.iter().find(|p| p.skill == skill))
            .expect("the loader requires a row for every skill with a recipe")
    }
}

/// `data/recipes.toml`: the settings the recipes share.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecipesFile {
    #[serde(default)]
    profession: Vec<ProfessionSpec>,
    fine: i32,
    marvellous: i32,
    masterwork: i32,
    cut_step: i32,
    half_within: i32,
    one_within: i32,
    fumble_by: i32,
    cut_shatters_by: i32,
    set_shatters_by: i32,
    free_wood: Vec<Landscape>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfessionSpec {
    skill: Ref<SkillDef>,
    description: String,
    stat: Stat,
    #[serde(default)]
    verb: Option<String>,
    #[serde(default)]
    failed: Option<String>,
    #[serde(default)]
    fumbled: Option<String>,
}

/// One file of `data/recipes/<skill>/`: one recipe (none in a file of comments only).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecipeFile {
    #[serde(default)]
    recipe: Vec<RecipeSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecipeSpec {
    id: String,
    name: Option<String>,
    result: Option<ResultSpec>,
    #[serde(default)]
    inputs: Vec<InputSpec>,
    difficulty: i32,
    seconds: u32,
    #[serde(default)]
    knife: bool,
    #[serde(default)]
    launcher: bool,
    #[serde(default)]
    from: u16,
    #[serde(rename = "use")]
    uses: Option<RecipeUse>,
    failure: Option<ObjectSpec>,
    fumble: Option<ObjectSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResultSpec {
    object: Ref<ObjectDef>,
    #[serde(default = "one")]
    count: CountSpec,
}

/// `count`: dice, or the word `fletch`.
#[derive(Deserialize)]
#[serde(untagged)]
enum CountSpec {
    Dice(Dice),
    Word(String),
}

fn one() -> CountSpec {
    CountSpec::Dice(Dice::fixed(1))
}

/// `failure = { object = "murky_draught" }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ObjectSpec {
    object: Ref<ObjectDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputSpec {
    object: Ref<ObjectDef>,
    count: u32,
    #[serde(default)]
    per_made: bool,
}

/// The settings file's path.
pub(super) const SETTINGS: &str = "data/recipes.toml";

/// Parses the settings file `settings` and every recipe file of `files` (path order; the settings
/// file among them is skipped), checking each as
/// docs/dev/items.md's table lists: a file in a skill's
/// directory, one recipe a file, its id its file name and unique, then [`resolve`]'s checks. The
/// settings file: known skills, each once, non-empty descriptions, each band above the last.
pub(super) fn parse<'a>(
    settings: (&str, &str),
    files: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Recipes, ContentError> {
    let mut recipes = Recipes::default();
    let (path, text) = settings;
    let err = |m: String| ContentError::new(path, m);
    let file: RecipesFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    for row in &file.profession {
        let skill = row.skill.id();
        let name = &content.skill(skill).id;
        if recipes.professions.iter().any(|p| p.skill == skill) {
            return Err(err(format!("profession `{name}` is listed twice")));
        }
        if row.description.is_empty() {
            return Err(err(format!("profession `{name}`: empty description")));
        }
        let empty = |line: &Option<String>| line.as_ref().is_some_and(String::is_empty);
        if empty(&row.verb) || empty(&row.failed) || empty(&row.fumbled) {
            return Err(err(format!("profession `{name}`: an empty line")));
        }
        recipes.professions.push(ProfessionText {
            skill,
            description: row.description.clone(),
            stat: row.stat,
            verb: row.verb.clone(),
            failed: row.failed.clone(),
            fumbled: row.fumbled.clone(),
        });
    }
    recipes.settings = Some(settings_of(file).map_err(err)?);
    for (path, text) in files {
        if path == SETTINGS {
            continue;
        }
        let err = |m: String| ContentError::new(path, m);
        let file: RecipeFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        if file.recipe.len() > 1 {
            return Err(err("one `[[recipe]]` a file".into()));
        }
        let Some(spec) = file.recipe.into_iter().next() else {
            continue;
        };
        let (dir, stem) = place(path).ok_or_else(|| {
            err("a recipe goes in its skill's directory: data/recipes/<skill>/<id>.toml".into())
        })?;
        if spec.id != stem {
            return Err(err(format!(
                "recipe `{}`: its id is its file name",
                spec.id
            )));
        }
        let skill = (content.skill_id(dir))
            .ok_or_else(|| err(format!("recipe `{stem}`: no skill `{dir}` (its directory)")))?;
        let recipe =
            resolve(spec, skill, content).map_err(|m| err(format!("recipe `{stem}`: {m}")))?;
        let Some(row) = recipes.professions.iter().find(|p| p.skill == skill) else {
            return Err(err(format!(
                "no [[profession]] row for `{dir}` in {SETTINGS}"
            )));
        };
        if recipe.spoils.is_some() && (row.failed.is_none() || row.fumbled.is_none()) {
            return Err(err(format!(
                "a brew needs `{dir}`'s `failed` and `fumbled` lines in {SETTINGS}"
            )));
        }
        recipes.list.push(path, recipe)?;
    }
    Ok(recipes)
}

/// The settings of the file, checked: each band above the last (Fine above 0, Marvellous above
/// Fine, Masterwork above Marvellous; a cut's step above 0; `half_within` 0 or more and
/// `one_within` above it; each fumble's margin above 0), and each free-wood landscape once.
fn settings_of(file: RecipesFile) -> Result<RecipeSettings, String> {
    // Each band and the one below it (`None`: a floor, the value it must be above).
    let bands = [
        ("fine", file.fine, None, 0),
        ("marvellous", file.marvellous, Some("fine"), file.fine),
        (
            "masterwork",
            file.masterwork,
            Some("marvellous"),
            file.marvellous,
        ),
        ("cut_step", file.cut_step, None, 0),
        ("half_within", file.half_within, None, -1),
        (
            "one_within",
            file.one_within,
            Some("half_within"),
            file.half_within,
        ),
        ("fumble_by", file.fumble_by, None, 0),
        ("cut_shatters_by", file.cut_shatters_by, None, 0),
        ("set_shatters_by", file.set_shatters_by, None, 0),
    ];
    for (name, value, below, floor) in bands {
        if value <= floor {
            return Err(match below {
                Some(below) => format!("`{name}` ({value}) must be above `{below}` ({floor})"),
                None => format!("`{name}` ({value}) must be above {floor}"),
            });
        }
    }
    let mut free_wood = file.free_wood.clone();
    free_wood.sort();
    free_wood.dedup();
    if free_wood.len() != file.free_wood.len() {
        return Err("`free_wood` lists a landscape twice".into());
    }
    Ok(RecipeSettings {
        fine: file.fine,
        marvellous: file.marvellous,
        masterwork: file.masterwork,
        cut_step: file.cut_step,
        half_within: file.half_within,
        one_within: file.one_within,
        fumble_by: file.fumble_by,
        cut_shatters_by: file.cut_shatters_by,
        set_shatters_by: file.set_shatters_by,
        free_wood: file.free_wood,
    })
}

/// The skill directory and the file stem of a recipe file's `path`
/// (`data/recipes/jewelcraft/cut.toml` → `jewelcraft`, `cut`); `None` for a file not
/// directly in a directory of `recipes/`.
fn place(path: &str) -> Option<(&str, &str)> {
    let mut segments = path.rsplit('/');
    let stem = segments.next()?.strip_suffix(".toml")?;
    let dir = segments.next()?;
    (segments.next()? == "recipes").then_some((dir, stem))
}

/// One recipe, checked: `seconds` of 1 or more; a built-in one with no result, inputs, failure, or
/// fumble; a generic one with a count that makes at least one and above 1 (or `fletch`) only of a
/// stackable object, inputs of 1 or more with at most one `per_made` (and that of a counted
/// recipe), and stackable `failure` and `fumble` objects exactly where it makes one thing.
fn resolve(spec: RecipeSpec, skill: SkillId, content: &Content) -> Result<RecipeDef, String> {
    if spec.seconds == 0 {
        return Err("needs `seconds` of 1 or more".into());
    }
    let mut recipe = RecipeDef {
        id: spec.id,
        skill,
        name: String::new(),
        result: None,
        inputs: Vec::new(),
        difficulty: spec.difficulty,
        seconds: spec.seconds,
        knife: spec.knife,
        launcher: spec.launcher,
        from: spec.from,
        uses: spec.uses,
        spoils: None,
    };
    let spoils = [&spec.failure, &spec.fumble].map(|s| s.as_ref().map(|s| s.object.id()));
    let result = match (spec.uses, &spec.result) {
        (Some(uses), None) if spec.inputs.is_empty() && spoils == [None; 2] => {
            recipe.name = spec.name.unwrap_or_else(|| uses.name().into());
            return Ok(recipe);
        }
        (Some(_), _) => {
            return Err("a `use` recipe has no result, inputs, failure, or fumble".into());
        }
        (None, result) => result.as_ref().ok_or("needs a `result` or a `use`")?,
    };
    let object = result.object.id();
    let def = content.object(object);
    let count = match &result.count {
        CountSpec::Dice(dice) if dice.min() < 1 => {
            return Err(format!("result count `{dice}` may make none"));
        }
        CountSpec::Dice(dice) => RecipeCount::Dice(*dice),
        CountSpec::Word(word) if word == "fletch" => RecipeCount::Fletch,
        CountSpec::Word(word) => {
            return Err(format!(
                "result count `{word}` is neither dice nor `\"fletch\"`"
            ));
        }
    };
    recipe.name = spec.name.unwrap_or_else(|| capitalized(&def.name));
    recipe.result = Some(RecipeResult { object, count });
    let stacks = |object: ObjectId| match content.object(object) {
        def if def.stackable => Ok(object),
        def => Err(format!("`{}` does not stack", def.id)),
    };
    for input in &spec.inputs {
        let object = input.object.id();
        if input.count == 0 {
            return Err(format!("input `{}`: count 0", content.object(object).id));
        }
        recipe.inputs.push(RecipeInput {
            object,
            count: input.count,
            per_made: input.per_made,
        });
    }
    let chosen = recipe.inputs.iter().filter(|i| i.per_made).count();
    if recipe.is_counted() {
        stacks(object)?;
        if chosen > 1 {
            return Err("only one input may be `per_made`".into());
        }
        if spoils != [None; 2] {
            return Err("`failure` and `fumble` are only for a recipe that makes one".into());
        }
    } else {
        let [Some(failure), Some(fumble)] = spoils else {
            return Err("a recipe that makes one needs a `failure` and a `fumble`".into());
        };
        if chosen > 0 {
            return Err("`per_made` is only for a recipe that makes several".into());
        }
        recipe.spoils = Some([stacks(failure)?, stacks(fumble)?]);
    }
    Ok(recipe)
}
