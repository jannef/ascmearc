//! Making a generic recipe (professions; docs/dev/items.md "Making a recipe"): the arrows and
//! bolts, the sling stones, the flaming arrows, and the brews.
//!
//! - **The step** ([`craft_steps`], what the wizard lists, through
//!   [`PerceptionView::craft_steps`]): one choice for the recipe's `per_made` input (the flaming
//!   arrows' arrows), whose stack caps the batch; none for a recipe without one, whose dialog
//!   only confirms. The other inputs are taken from the pack, the first stacks of each.
//!   Set's two steps are `world/crafting/set.rs`'s ([`super::set`]).
//! - **The plan** ([`craft_plan`]): the pick, an inventory position, checked by the rules, and
//!   what comes of it, in words. The dialog asks with it, and [`World::plan_making`] refuses with
//!   its reason, taking no time; it refuses a quest's object among what would be spent too ("You
//!   keep 2 moonwort for a quest.", `untakeable.rs`).
//! - **The work** (`world/turn/work.rs`): the recipe's seconds in turns of
//!   [`ActionKind::Craft`]; an interruption costs only the time. Done, the plan is made again from
//!   the pack ("You have nothing left to work with." if it fails), then
//!   one check (two gameplay draws, the natural roll): what every crafting check adds
//!   ([`World::craft_check`]) and Fletcher's for the arrows, against the recipe's `difficulty`.
//!   No sure ends ([`crate::check`]).
//! - **Counted** (a count above 1, or `"fletch"`): the count is rolled (its dice, or
//!   `world/crafting/fletch.rs`'s), then the margin keeps all of it, half rounded up within
//!   `half_within`, one within `one_within`, else none ([`batch_made`]), then Fletcher's multiple,
//!   at most what the chosen stack covers. A batch of nothing spends nothing. Ammunition (`kind =
//!   "ammo"`) takes the margin's [`Grade`], the whole batch alike, with no draw
//!   (`magic/worked.rs::ammunition_make`).
//! - **Brews** (one thing made; docs/dev/items.md "Brewing"): made, or spoilt into the recipe's
//!   `failure`, or its `fumble` when failed by `fumble_by` or more ([`crate::check::fumbled`]);
//!   the inputs are spent either way. What is made of a labelled type (a potion) is named truly
//!   beforehand and its type learned when made: the maker knows their work.
//! - What it used up, if anything, makes the work count for the skill, the stat, and the gods
//!   (`world/turn/work.rs`).
//!
//! [`PerceptionView::craft_steps`]: crate::perception::PerceptionView::craft_steps
//! [`ActionKind::Craft`]: crate::content::ActionKind::Craft

use super::craft::{RecipeLack, known_object, lack, object};
use super::fletch;
use crate::action::Event;
use crate::combat;
use crate::content::data_line;
use crate::content::{
    Content, RecipeCount, RecipeDef, RecipeId, RecipeInput, RecipeSettings, RecipeUse,
};
use crate::lang::{Arg, Msg, Phrase};
use crate::magic::worked::ammunition_make;
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::scroll_label::Lore;
use crate::stats::Stat;
use crate::time::Duration;
use crate::world::turn::work::{Begun, Job, Task, Work};
use crate::world::{Actor, LevelState, World};

/// One stack a step may take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftOption {
    /// Its inventory position.
    pub at: usize,
    /// As the inventory lists it (`Lore::listed`), a message the screen renders.
    pub name: Msg,
    /// What it is, in a word for the running choice: a gem's material ("ruby"), or its title.
    pub short: String,
}

/// One step of the wizard: what it is for, and the stacks it may take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftStep {
    /// Said `bare`: the input ("arrows"), or a fixed `word:`.
    pub label: Phrase,
    pub options: Vec<CraftOption>,
}

/// What a recipe with the picks chosen would make and use, in words (the dialog's): messages
/// and phrases the screen renders in its language (`messages/crafting.toml`'s `plan_*` and
/// `work_*`; docs/dev/localization.md "Reasons core composes").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftPlan {
    /// "Brew": the profession row's `verb`, a line of data, the recipe's name (Set's), or
    /// `crafting.plan_make`.
    pub verb: Arg,
    /// The item, as it would be named: "a potion of healing", or a counted recipe's in
    /// the plural, "arrows"; a message that says it in its form.
    pub name: Msg,
    /// What it uses: "2 moonwort"; `None` for nothing.
    pub uses: Option<Msg>,
    /// How long it takes: "about 1 hour".
    pub time: Msg,
}

/// "about 1 hour": `seconds` of work, said `work_about` (the plan's time, a recipe row's last
/// part).
pub(super) fn about(seconds: u32) -> Msg {
    let time = Duration::seconds(u64::from(seconds)).spoken();
    Msg::new(msg::crafting::WORK_ABOUT).role("time", time)
}

/// `what` with its count, said `work_counted` ("3 moonwort", "a flask of oil").
pub(super) fn counted_msg(what: Phrase) -> Msg {
    Msg::new(msg::crafting::WORK_COUNTED).role("what", what)
}

/// What the work uses, `items` said with "and" (`plan_uses`); `None` for nothing.
pub(super) fn uses_msg(items: Vec<Msg>) -> Option<Msg> {
    let list = Arg::List(items.into_iter().map(Arg::from).collect());
    (list != Arg::List(Vec::new())).then(|| Msg::new(msg::crafting::PLAN_USES).role("items", list))
}

#[cfg(test)]
/// A plan in English (the built-in content's words), for the tests to compare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanEn {
    pub verb: String,
    pub name: String,
    /// Empty for nothing.
    pub uses: String,
    pub time: String,
}

#[cfg(test)]
impl CraftPlan {
    /// The plan in English by `content`.
    pub(crate) fn en(&self, content: &Content) -> PlanEn {
        let msg = |m: &Msg| crate::messages::english_msg(content, m);
        PlanEn {
            verb: crate::messages::english_arg(content, &self.verb, "bare"),
            name: msg(&self.name),
            uses: self.uses.as_ref().map(msg).unwrap_or_default(),
            time: msg(&self.time),
        }
    }
}

/// How well a batch of ammunition came out: the margin's band ([`grade`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Failed,
    Plain,
    Fine,
    Marvellous,
    Masterwork,
}

impl Grade {
    /// How many improvements an item of this grade has.
    pub const fn improvements(self) -> u8 {
        match self {
            Grade::Failed | Grade::Plain => 0,
            Grade::Fine => 1,
            Grade::Marvellous => 2,
            Grade::Masterwork => 3,
        }
    }
}

/// The grade of a check made by `margin` ([`crate::check::margin`]; below 0 a failure): its
/// band ([`crate::check::band`]) of `settings`' grade floors.
pub fn grade(settings: &RecipeSettings, margin: i32) -> Grade {
    const GRADES: [Grade; 5] = [
        Grade::Failed,
        Grade::Plain,
        Grade::Fine,
        Grade::Marvellous,
        Grade::Masterwork,
    ];
    GRADES[crate::check::band(margin, &settings.grade_floors())]
}

/// How many of `count` a counted recipe's check made by `margin` ([`crate::check::margin`])
/// makes, by its band ([`crate::check::band`]) of `settings`' counted floors: all of it from 0,
/// half rounded up within `half_within`, one within `one_within`, else none.
pub fn batch_made(settings: &RecipeSettings, margin: i32, count: i32) -> i32 {
    match crate::check::band(margin, &settings.counted_floors()) {
        0 => 0,
        1 => count.min(1),
        2 => (count + 1) / 2,
        _ => count,
    }
}

/// The stat of `recipe`'s check: its profession's.
pub(super) fn profession_stat(content: &Content, recipe: &RecipeDef) -> Stat {
    content.recipes().profession(recipe.skill).stat
}

/// The dialog's verb for `recipe`: its profession's ("Brew"), else "Make".
fn profession_verb(content: &Content, recipe: &RecipeDef) -> Arg {
    match content.recipes().profession(recipe.skill).verb {
        Some(_) => Arg::said(data_line::profession_verb(&content.skill(recipe.skill).id)),
        None => Msg::from(msg::crafting::PLAN_MAKE).into(),
    }
}

/// The wizard's steps of `recipe` for `player` (the module docs).
pub(crate) fn craft_steps(
    content: &Content,
    lore: Lore<'_>,
    player: &Actor,
    recipe: RecipeId,
) -> Vec<CraftStep> {
    let def = content.recipe(recipe);
    if def.uses == Some(RecipeUse::Set) {
        return super::set::steps(content, lore, player);
    }
    let Some(input) = def.chosen() else {
        return Vec::new();
    };
    let options = (player.inventory.iter().enumerate())
        .filter(|(_, stack)| known_object(lore, stack, input.object))
        .map(|(at, stack)| CraftOption {
            at,
            name: lore.listed(stack),
            short: lore.title(stack),
        })
        .collect();
    vec![CraftStep {
        label: object(content, input.object).count(2),
        options,
    }]
}

/// What a stack gives up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spend {
    at: usize,
    count: u32,
    /// `count` is for each one made.
    each: bool,
}

/// A plan checked against the pack: the item it makes, what it spends, and the most its chosen
/// stack covers.
#[derive(Clone, Debug)]
struct Resolved {
    made: Stack,
    spends: Vec<Spend>,
    most: u32,
}

/// `recipe` made of `inputs` (what it takes here, [`fletch::inputs_here`]) by `player` with
/// `picks` (the module docs): what it makes and spends, or why not, as the rules say it.
fn resolve(
    lore: Lore<'_>,
    player: &Actor,
    recipe: &RecipeDef,
    inputs: &[RecipeInput],
    picks: &[Option<usize>],
) -> Result<Resolved, Msg> {
    let content = lore.content;
    let result = (recipe.result).ok_or(Msg::from(msg::crafting::NO_SUCH_RECIPE))?;
    if picks.len() > usize::from(recipe.chosen().is_some()) {
        return Err(msg::crafting::MORE_THAN_THE_WORK_TAKES.into());
    }
    let pack = &player.inventory;
    let what = |input: &RecipeInput| object(content, input.object);
    let mut most = u32::MAX;
    let mut spends: Vec<Spend> = Vec::new();
    for input in inputs {
        let too_few = || Msg::new(msg::crafting::TOO_FEW).role("what", what(input));
        if input.per_made {
            let at = (picks.first().copied().flatten())
                .ok_or_else(|| Msg::new(msg::crafting::MUST_CHOOSE).role("what", what(input)))?;
            let stack = pack
                .get(at)
                .ok_or(Msg::from(msg::crafting::CARRY_NO_SUCH_THING))?;
            if !known_object(lore, stack, input.object) {
                return Err(Msg::new(msg::crafting::WILL_NOT_DO).role("what", what(input)));
            }
            most = stack.count / input.count;
            if most == 0 {
                return Err(too_few());
            }
            spends.push(Spend {
                at,
                count: input.count,
                each: true,
            });
            continue;
        }
        let mut left = input.count;
        for (at, stack) in pack.iter().enumerate() {
            if left > 0 && known_object(lore, stack, input.object) {
                let count = stack.count.min(left);
                left -= count;
                spends.push(Spend {
                    at,
                    count,
                    each: false,
                });
            }
        }
        if left > 0 {
            return Err(too_few());
        }
    }
    Ok(Resolved {
        made: Stack::one(result.object),
        spends,
        most,
    })
}

/// What `made` is called before it is made: truly, though its type (a potion's) is unknown, for
/// the recipe names it.
fn made_phrase(lore: Lore<'_>, recipe: &RecipeDef, made: &Stack) -> Phrase {
    match recipe.is_counted() {
        true => lore.names_phrase(made).count(2),
        false => made.title_phrase(lore.content),
    }
}

/// What `recipe` with `picks` would make and use, in words (the module docs), or why not (the
/// rules' refusal).
pub(crate) fn craft_plan(
    content: &Content,
    lore: Lore<'_>,
    (run, level): ((&str, u64), &LevelState),
    player: &Actor,
    recipe: RecipeId,
    picks: &[Option<usize>],
) -> Result<CraftPlan, Msg> {
    let def = content.recipe(recipe);
    if def.uses == Some(RecipeUse::Set) {
        return super::set::plan(content, lore, player, def, picks);
    }
    let inputs = fletch::inputs_here(content, (run, level), player, def);
    let resolved = resolve(lore, player, def, inputs, picks)?;
    let uses = (inputs.iter())
        .map(|input| {
            let what = object(content, input.object).count(input.count);
            match input.per_made {
                true => Msg::new(msg::crafting::WORK_EACH).role("what", what),
                false => counted_msg(what),
            }
        })
        .collect();
    let name = match def.is_counted() {
        true => {
            Msg::new(msg::crafting::PLAN_PLURAL).role("what", lore.names_phrase(&resolved.made))
        }
        false => counted_msg(resolved.made.phrase(content)),
    };
    Ok(CraftPlan {
        verb: profession_verb(content, def),
        name,
        uses: uses_msg(uses),
        time: about(fletch::seconds(content, player, def)),
    })
}

/// A recipe's work under way: which, and the stack chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Crafting {
    recipe: RecipeId,
    pick: Option<usize>,
}

impl Job for Crafting {
    fn item(&mut self) -> Option<&mut usize> {
        self.pick.as_mut()
    }

    fn nothing_left(&self) -> Msg {
        msg::crafting::NOTHING_LEFT_TO_WORK_WITH.into()
    }

    fn stat(&self, w: &World) -> Option<Stat> {
        let def = w.content.recipe(self.recipe);
        // Only work whose inputs still hold has a stat.
        w.makes(def, &[self.pick][..usize::from(self.pick.is_some())])
            .ok()?;
        Some(profession_stat(&w.content, def))
    }

    fn deed(&self) -> Option<crate::world::Deed> {
        Some(crate::world::Deed::Crafted)
    }

    fn recipe(&self) -> Option<RecipeId> {
        Some(self.recipe)
    }

    fn done(&self, w: &mut World, _: &mut Vec<Event>) -> bool {
        w.crafted(*self)
    }
}

impl World {
    /// [`resolve`] for the player, where they stand.
    fn makes(&self, def: &RecipeDef, picks: &[Option<usize>]) -> Result<Resolved, Msg> {
        resolve(
            self.lore(),
            self.state.player(),
            def,
            self.inputs_here(def),
            picks,
        )
    }

    /// The making of generic recipe `id` with `picks` (the module docs), or why it is refused:
    /// for a recipe beyond them, without its knife or launcher, with picks that do not hold, or
    /// with a quest's object among what it would spend.
    pub(super) fn plan_making(&self, id: RecipeId, picks: &[Option<usize>]) -> Begun {
        let content = self.content.clone();
        let def = content.recipe(id);
        let me = self.state.player();
        match lack(self.lore(), me, def, self.inputs_here(def)) {
            Some(RecipeLack::Skill) => return Err(msg::crafting::BEYOND_YOUR_SKILL.into()),
            Some(RecipeLack::Knife) => return Err(msg::crafting::NO_KNIFE.into()),
            Some(RecipeLack::Launcher(o)) => {
                return Err(Msg::new(msg::crafting::NO_LAUNCHER_READY)
                    .role("launcher", content.launcher_phrase(o)));
            }
            // The picks say what is missing; Set's are never a generic recipe's.
            Some(RecipeLack::Input(_) | RecipeLack::Gem | RecipeLack::Setting) | None => {}
        }
        let resolved = self.makes(def, picks)?;
        // A quest's object is never used up (`untakeable.rs`): "You keep … for a quest."
        for spend in &resolved.spends {
            self.may_use_up(spend.at)?;
        }
        let name = made_phrase(self.lore(), def, &resolved.made);
        let work = Crafting {
            recipe: id,
            pick: picks.first().copied().flatten(),
        };
        Ok((
            Msg::new(msg::crafting::SET_TO_WORK).role("what", name),
            Work::spent(Task::Craft(work), fletch::seconds(&content, me, def)),
        ))
    }

    /// The modifier of the player's check for recipe `def` (the module docs).
    pub(crate) fn craft_modifier(&self, def: &RecipeDef) -> i32 {
        let content = &self.content;
        self.craft_check(profession_stat(content, def), def.skill)
            + fletch::fletcher_check(content, self.state.player(), def)
    }

    /// The work of `work` is done: the plan again, the check, what comes of it. Whether
    /// anything was used up.
    fn crafted(&mut self, work: Crafting) -> bool {
        let content = self.content.clone();
        let def = content.recipe(work.recipe);
        let picks = &[work.pick][..usize::from(work.pick.is_some())];
        let Ok(resolved) = self.makes(def, picks) else {
            self.say(msg::crafting::NOTHING_LEFT_TO_WORK_WITH);
            return false;
        };
        let natural = combat::roll_natural(&mut draw!(self, "craft/check/player"));
        let margin = crate::check::margin(natural, self.craft_modifier(def), def.difficulty);
        self.make_out(def, resolved, margin)
    }

    /// What came of a check made by `margin` on `resolved` (the module docs). Whether anything
    /// was used up.
    fn make_out(&mut self, def: &RecipeDef, resolved: Resolved, margin: i32) -> bool {
        match def.spoils {
            Some(spoils) => self.brew_out(def, spoils, resolved, margin),
            None => self.batch_out(def, resolved, margin),
        }
    }

    /// Gives up what `spends` take for `made` made, highest position
    /// first, so a stack used up leaves the others where they were; what is worn and wielded
    /// follows the stacks after it up a place. Whether there was anything to give up.
    fn spend_out(&mut self, mut spends: Vec<Spend>, made: u32) -> bool {
        let used = !spends.is_empty();
        let content = self.content.clone();
        spends.sort_by_key(|s| std::cmp::Reverse(s.at));
        for spend in spends {
            let gone = spend.count * if spend.each { made } else { 1 };
            self.edit_player().inventory.spend(spend.at, gone, &content);
        }
        used
    }

    /// `made` into the player's pack, known for what it is. Returns its name.
    fn hand_made(&mut self, mut made: Stack) -> Phrase {
        let content = self.content.clone();
        made.identify();
        self.learn_scroll(made.object);
        let name = self.lore().phrase(&made);
        self.edit_player().inventory.add(made, &content);
        name
    }

    /// A counted recipe's outcome: the count rolled and scaled, at most what the chosen stack
    /// covers. Whether anything was used up.
    fn batch_out(&mut self, def: &RecipeDef, resolved: Resolved, margin: i32) -> bool {
        let content = self.content.clone();
        let me = self.state.player();
        let share = fletch::share(&content, me, def);
        let times = fletch::count_times(&content, me, def);
        let count = match def.result.map(|r| r.count) {
            Some(RecipeCount::Fletch) => {
                fletch::fletch_count(&mut draw!(self, "craft/count/player"), &content, share)
            }
            Some(RecipeCount::Dice(dice)) => dice.roll(&mut draw!(self, "craft/count/player")),
            None => 1,
        };
        let settings = content.recipes().settings();
        let made = batch_made(settings, margin, count.max(1)) * times;
        let made = made.max(0).unsigned_abs().min(resolved.most);
        if made == 0 {
            self.say(msg::crafting::SPOIL_BATCH);
            return false;
        }
        let used = self.spend_out(resolved.spends, made);
        let mut stack = resolved.made;
        stack.count = made;
        let improved = grade(settings, margin).improvements();
        let object = content.object(stack.object);
        if let Some(worked) = ammunition_make(object, improved, content.gear_condition().most) {
            stack.set_worked(worked);
        }
        let name = self.hand_made(stack);
        self.say(Msg::new(msg::crafting::YOU_MAKE).role("what", name));
        used
    }

    /// A brew's outcome: the thing made, or what it spoils into (`spoils`), with the
    /// profession's line. Whether anything was used up.
    fn brew_out(
        &mut self,
        def: &RecipeDef,
        [failure, fumble]: [crate::content::ObjectId; 2],
        resolved: Resolved,
        margin: i32,
    ) -> bool {
        let content = self.content.clone();
        let used = self.spend_out(resolved.spends, 1);
        if margin >= 0 {
            let name = self.hand_made(resolved.made);
            self.say(Msg::new(msg::crafting::MADE_PLAIN).role("what", name));
            return used;
        }
        let fumbled = crate::check::fumbled(margin, content.recipes().settings().fumble_by);
        let skill = &content.skill(def.skill).id;
        self.say(data_line::said(data_line::profession(skill, fumbled)));
        let name = self.hand_made(Stack::one(if fumbled { fumble } else { failure }));
        self.say(Msg::new(msg::crafting::LEFT_WITH).role("what", name));
        used
    }
}

/// Makes `recipe` with `picks` as a check made by `margin` would: the
/// outcome without the time or the draws of the check (a counted recipe still rolls its count).
#[cfg(test)]
pub(in crate::world) fn make_out_for_test(
    w: &mut World,
    recipe: &str,
    picks: &[Option<usize>],
    margin: i32,
) {
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id(recipe).expect("recipe"));
    let resolved = w.makes(def, picks).expect("the picks hold");
    w.make_out(def, resolved, margin);
}

/// Rigs the check of recipe `recipe`, drawn as its time is up, to come to `margin`.
#[cfg(test)]
pub(super) fn rig_recipe(w: &mut World, recipe: &str, margin: i32) {
    use crate::world::turn::rigged::{natural_for, rig_naturals};
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id(recipe).expect("recipe"));
    let natural = natural_for(margin, w.craft_modifier(def), def.difficulty);
    let after = u64::from(fletch::seconds(&content, w.state.player(), def));
    rig_naturals(w, after, "craft/check/player", [natural]);
}
