//! Fletching: what the `count = "fletch"` recipes (the arrows
//! and bolts of `recipes/woodcraft/`) and a recipe's `launcher` read beyond the generic making of
//! `world/crafting/craft_make.rs`, which makes them.
//!
//! - **A launcher ready** ([`shoots`]): a recipe with `launcher` wants a missile weapon ready
//!   whose `launches` is the result's `ammo` (a bow for arrows, a crossbow for bolts); the row
//!   names it by `data/fletch.toml`'s `[[makes]]` word (`launcher:<launches>`, `Content::launcher_phrase`: "a bow ready").
//! - **The count** ([`fletch_count`]): `data/fletch.toml`'s `count` dice (at
//!   least 1) plus one for every full `value_per_count` of the recipe's skill (Woodcraft), then
//!   the margin's bands, then the ranger's Fletcher's `count_times`. Fletcher also adds its
//!   `check` and cuts the time to its `time_percent` ([`seconds`]).
//! - **Wood where trees are** ([`inputs_here`]): on ground whose landscape `data/recipes.toml`'s
//!   `free_wood` lists (the overworld's or a local area's forest, dense forest, or swamp), a
//!   `count = "fletch"` recipe takes no billet: it is cut from what wood there is.

use crate::content::{Content, ObjectId, RecipeCount, RecipeDef, RecipeInput};
use crate::rng::Rng;
use crate::world::{Actor, LevelState, World};

/// Whether `actor` has a missile weapon ready that shoots `object` (its `ammo`).
pub(super) fn shoots(actor: &Actor, content: &Content, object: ObjectId) -> bool {
    let Some(ammo) = content.object(object).ammo.as_deref() else {
        return false;
    };
    let launches = (actor.launcher(content)).and_then(|(l, _)| content.object(l).launches.clone());
    launches.as_deref() == Some(ammo)
}

/// Whether `recipe` counts by Fletch's rule (`count = "fletch"`).
pub(super) fn is_fletch(recipe: &RecipeDef) -> bool {
    recipe
        .result
        .as_ref()
        .is_some_and(|r| r.count == RecipeCount::Fletch)
}

/// What `actor`'s skill in `recipe` (Woodcraft) adds to its count: one for every full
/// `value_per_count` of its value with what affixes and talents add ([`Actor::skill_value_of`]).
pub(super) fn share(content: &Content, actor: &Actor, recipe: &RecipeDef) -> i32 {
    let rules = content.fletch();
    i32::from(actor.skill_value_of(content, recipe.skill)) / i32::from(rules.value_per_count)
}

/// The count a batch rolls before the margin (one gameplay draw a die): `data/fletch.toml`'s
/// dice, at least 1, and the skill's `share`.
pub(super) fn fletch_count(rng: &mut Rng, content: &Content, share: i32) -> i32 {
    content.fletch().count.roll(rng).max(1) + share
}

/// What Fletcher multiplies a `count = "fletch"` batch's count by (1 without it, or for another
/// recipe).
pub(super) fn count_times(content: &Content, actor: &Actor, recipe: &RecipeDef) -> i32 {
    match is_fletch(recipe) {
        true => (actor.talent_mods(content).craft.fletcher).map_or(1, |f| f.count_times),
        false => 1,
    }
}

/// What Fletcher adds to a `count = "fletch"` batch's check (0 without it, or for another
/// recipe).
pub(super) fn fletcher_check(content: &Content, actor: &Actor, recipe: &RecipeDef) -> i32 {
    match is_fletch(recipe) {
        true => (actor.talent_mods(content).craft.fletcher).map_or(0, |f| f.check),
        false => 0,
    }
}

/// How long `actor`'s work on `recipe` takes, in seconds: its `seconds`, cut by Fletcher for a
/// `count = "fletch"` recipe.
pub(super) fn seconds(content: &Content, actor: &Actor, recipe: &RecipeDef) -> u32 {
    let percent = match is_fletch(recipe) {
        true => (actor.talent_mods(content).craft.fletcher).map_or(100, |f| f.time_percent),
        false => 100,
    };
    (recipe.seconds * percent / 100).max(1)
}

/// What `recipe` takes where `actor` stands on `level`: its inputs, none for a
/// `count = "fletch"` recipe where wood is free (module docs).
pub(super) fn inputs_here<'c>(
    content: &Content,
    (run, level): ((&str, u64), &LevelState),
    actor: &Actor,
    recipe: &'c RecipeDef,
) -> &'c [RecipeInput] {
    let free = &content.recipes().settings().free_wood;
    let wooded = is_fletch(recipe)
        && crate::world::skills::forage::landscape_at(content, run, level, actor.pos)
            .is_some_and(|l| free.contains(&l));
    match wooded {
        true => &[],
        false => &recipe.inputs,
    }
}

impl World {
    /// [`inputs_here`] for the player.
    pub(super) fn inputs_here<'c>(&self, recipe: &'c RecipeDef) -> &'c [RecipeInput] {
        let run = (self.state.campaign.as_str(), self.state.seed);
        let here = (run, self.state.current());
        inputs_here(&self.content, here, self.state.player(), recipe)
    }
}
