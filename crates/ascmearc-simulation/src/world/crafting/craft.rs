//! Crafting by recipe (professions;
//! docs/dev/items.md): what a profession's screen lists, and [`Action::Craft`].
//!
//! - **The rows** ([`recipe_rows`], what [`PerceptionView::recipes`] reads): a profession's
//!   recipes in path order, for one trained in the skill (none for the untrained: every recipe
//!   is a skill's), each with what it takes in words the player sees elsewhere ("a knife, about
//!   10 minutes"; never a difficulty or odds) and the first reason it cannot be made
//!   now, if any ([`RecipeLack`]): computed here, from the pack, the ground, and
//!   the skills, so presentation never decides availability.
//! - **Known inputs** ([`known_object`]): an input counts only once the player knows its
//!   type ([`Lore::is_identified`]: a labelled potion, flask, scroll, wand, or rod does not), in
//!   the rows, the wizard's steps, and the action alike, so no row tells what an unknown stack is.
//! - **The action** ([`Action::Craft`], `craft:ID[:POS,...]`): refused, taking no time, for one
//!   untrained in the recipe's skill ("You are not trained in Woodcraft."; `World::trained_at`).
//!   Cut and Set are `craft:cut:LETTER` and `craft:set:ITEM,GEM` (`world/crafting/cut.rs`,
//!   `world/crafting/set.rs`); a generic recipe is made by `world/crafting/craft_make.rs`.
//!
//! [`Action::Craft`]: crate::action::Action::Craft
//! [`PerceptionView::recipes`]: crate::perception::PerceptionView::recipes

use super::fletch;
use crate::content::{Content, ObjectId, RecipeDef, RecipeId, RecipeInput, RecipeUse};
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::scroll_label::Lore;
use crate::skills::SkillId;
use crate::stats::Stat;
use crate::world::turn::work::Begun;
use crate::world::{Actor, LevelState, World};

/// One recipe as the profession's screen lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeRow {
    pub id: RecipeId,
    pub name: String,
    /// What it takes, in words: "a cut gem, about 20 minutes" (a
    /// `crafting.takes_listed` list of `takes_*` and `work_*` clauses).
    pub takes: Msg,
    /// Why it cannot be made now, the first reason that applies; `None` when it can.
    pub unavailable: Option<RecipeLack>,
}

/// Why a recipe cannot be made now (the screen greys its row with [`RecipeLack::reason`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeLack {
    /// The player's trained value is below the recipe's `from`.
    Skill,
    /// No knife carried.
    Knife,
    /// No launcher ready that shoots this result (a bow for arrows).
    Launcher(ObjectId),
    /// Too few of an input carried.
    Input(ObjectId),
    /// No cut loose gem carried (Set's).
    Gem,
    /// Nothing carried with an unset ornament part (Set's).
    Setting,
}

impl RecipeLack {
    /// The reason, as the row says it, a clause of `crafting.lacking_*`: "no knife".
    pub fn reason(self, content: &Content) -> Msg {
        match self {
            RecipeLack::Skill => msg::crafting::LACKING_SKILL.into(),
            RecipeLack::Knife => msg::crafting::LACKING_KNIFE.into(),
            RecipeLack::Launcher(o) => Msg::new(msg::crafting::LACKING_LAUNCHER)
                .role("launcher", content.launcher_phrase(o)),
            RecipeLack::Input(o) => {
                Msg::new(msg::crafting::LACKING_INPUT).role("what", object(content, o))
            }
            RecipeLack::Gem => msg::crafting::LACKING_GEM.into(),
            RecipeLack::Setting => msg::crafting::LACKING_SETTING.into(),
        }
    }

    /// Its id in dumps: `skill`, `knife`, `launcher`, `input:billet`, `gem`, `setting`.
    pub fn id(self, content: &Content) -> String {
        match self {
            RecipeLack::Skill => "skill".into(),
            RecipeLack::Knife => "knife".into(),
            RecipeLack::Launcher(_) => "launcher".into(),
            RecipeLack::Input(o) => format!("input:{}", content.object(o).id),
            RecipeLack::Gem => "gem".into(),
            RecipeLack::Setting => "setting".into(),
        }
    }
}

/// The object `o` as a line names it: `object:<id>`.
pub(super) fn object(content: &Content, o: ObjectId) -> Phrase {
    Phrase::id(format!("object:{}", content.object(o).id))
}

/// The rows of profession `skill` for `player` on `level` (the module docs).
pub(crate) fn recipe_rows(
    content: &Content,
    lore: Lore<'_>,
    (run, level): ((&str, u64), &LevelState),
    player: &Actor,
    skill: SkillId,
) -> Vec<RecipeRow> {
    if player.skills.get(skill).is_none() {
        return Vec::new();
    }
    (content.recipes().of(skill))
        .map(|(id, recipe)| {
            let inputs = fletch::inputs_here(content, (run, level), player, recipe);
            RecipeRow {
                id,
                name: recipe.name.clone(),
                takes: takes(content, player, recipe, inputs),
                unavailable: lack(lore, player, recipe, inputs),
            }
        })
        .collect()
}

/// The first reason `player` cannot make `recipe` now, in the screen's order: skill, knife,
/// Set's item and gem, launcher, `inputs` (what it takes here, [`fletch::inputs_here`]).
pub(super) fn lack(
    lore: Lore<'_>,
    player: &Actor,
    recipe: &RecipeDef,
    inputs: &[RecipeInput],
) -> Option<RecipeLack> {
    let content = lore.content;
    if player.skills.value(recipe.skill).unwrap_or(0) < recipe.from {
        return Some(RecipeLack::Skill);
    }
    if recipe.knife && !player.has_knife(content) {
        return Some(RecipeLack::Knife);
    }
    if recipe.uses == Some(RecipeUse::Set) {
        return super::set::lack(content, player);
    }
    if let Some(result) = recipe.result.filter(|_| recipe.launcher)
        && !fletch::shoots(player, content, result.object)
    {
        return Some(RecipeLack::Launcher(result.object));
    }
    let held = |input: &RecipeInput| -> u32 {
        (player.inventory.iter())
            .filter(|s| known_object(lore, s, input.object))
            .map(|s| s.count)
            .sum()
    };
    (inputs.iter().find(|i| held(i) < i.count)).map(|i| RecipeLack::Input(i.object))
}

/// Whether `stack` is of `object` as the player knows it: of that object, and of a type they
/// have identified (module docs). An unknown flask of oil is no flask of oil to a recipe, so its
/// row cannot tell what it is. A unique is never an input: no craft spends one.
/// The one test every input is matched by.
pub(super) fn known_object(lore: Lore<'_>, stack: &Stack, object: ObjectId) -> bool {
    stack.object == object && lore.is_identified(object) && !stack.is_unique()
}

/// What `recipe` takes, in words, listed with commas (`crafting.takes_listed`): what a built-in
/// one works on, its `inputs` here, a knife, a launcher, then the time.
fn takes(content: &Content, player: &Actor, recipe: &RecipeDef, inputs: &[RecipeInput]) -> Msg {
    let mut words: Vec<Msg> = Vec::new();
    match recipe.uses {
        Some(RecipeUse::Cut) => words.push(msg::crafting::TAKES_CUT.into()),
        Some(RecipeUse::Set) => words.push(msg::crafting::TAKES_SET.into()),
        None => {}
    }
    words.extend(inputs.iter().map(|input| {
        let what = object(content, input.object).count(input.count);
        let said = match input.per_made {
            true => msg::crafting::WORK_EACH,
            false => msg::crafting::WORK_COUNTED,
        };
        Msg::new(said).role("what", what)
    }));
    if recipe.knife {
        words.push(msg::crafting::TAKES_KNIFE.into());
    }
    if let Some(result) = recipe.result.filter(|_| recipe.launcher) {
        let launcher = content.launcher_phrase(result.object);
        words.push(Msg::new(msg::crafting::TAKES_LAUNCHER).role("launcher", launcher));
    }
    let time = super::craft_make::about(fletch::seconds(content, player, recipe));
    (words.into_iter().rev()).fold(time, |rest, first| {
        Msg::new(msg::crafting::TAKES_LISTED)
            .role("first", first)
            .role("rest", rest)
    })
}

impl Actor {
    /// Whether they carry a knife (`data/fletch.toml`'s `knives`).
    pub(in crate::world) fn has_knife(&self, content: &Content) -> bool {
        (self.inventory.iter()).any(|stack| content.is_knife(stack.object))
    }
}

impl World {
    /// What the player adds to a crafting check of `stat` made with profession `skill`: the
    /// stat's modifier, its talents' checks, and the skill's own `craft` points
    /// ([`Actor::craft_modifier`]), and the boon of a creature bound by a lure quest of that
    /// skill ([`World::binding_boon`]: the jewelcraft lure's on every Jewelcraft check). The one
    /// read of what every recipe's check adds; Fletcher's comes on top for the arrows
    /// (docs/dev/items.md "One check").
    pub(in crate::world) fn craft_check(&self, stat: Stat, skill: SkillId) -> i32 {
        let me = self.state.player();
        me.craft_modifier(&self.content, stat, skill) + self.binding_boon(skill)
    }

    /// Whether the player is trained in profession `skill` ("You are not trained in
    /// Woodcraft."): every recipe is its skill's, so its action is else refused.
    fn trained_at(&self, skill: SkillId) -> Result<(), Msg> {
        if self.state.player().skills.get(skill).is_some() {
            return Ok(());
        }
        let name = self.content.skill_phrase(skill);
        Err(Msg::new(msg::crafting::NOT_TRAINED).role("skill", name))
    }

    /// The work on a recipe (the module docs), or why it is refused.
    pub(in crate::world) fn plan_craft(&self, recipe: &str, picks: &[Option<usize>]) -> Begun {
        let content = self.content.clone();
        let Some(id) = content.recipes().id(recipe) else {
            return Err(msg::crafting::NO_SUCH_RECIPE.into());
        };
        let def = content.recipe(id);
        self.trained_at(def.skill)?;
        match def.uses {
            Some(RecipeUse::Cut) => self.plan_cut(id, picks),
            Some(RecipeUse::Set) => self.plan_set(id, picks),
            None => self.plan_making(id, picks),
        }
    }
}
