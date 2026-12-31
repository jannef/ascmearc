//! Setting a gem (docs/dev/items.md "Gems at the bench"): Jewelcraft's
//! built-in recipe Set (`data/recipes/jewelcraft/set.toml`, `use = "set"`), made by
//! [`Action::Craft`] with two picks, the item and the gem (`craft:set:ITEM,GEM`), from its
//! profession's screen through the wizard's two steps ([`steps`], [`plan`]).
//!
//! - **What**: an item carried, not worn or wielded, whose ornament part ([`ornament_part`]: its
//!   object's own `ornament`, else its class's `[[ornament]]` row in `data/gems.toml`) is unset:
//!   no part of a gem's material in that place ([`settable`]; a gold amulet's ruby is set
//!   already); and a cut loose gem (never an uncut one).
//! - **Time**: the recipe's `seconds`, in turns of the `craft` action ([`World::work`], as
//!   Cut): interrupted, nothing happens to either, but the time is spent.
//! - **The check**: Cut's: two gameplay draws (the natural roll), plus the profession's stat
//!   modifier (Dexterity), the talents' checks of that stat, and the recipe
//!   skill's own [`Effect::Craft`], against the recipe's `difficulty` + the gem's `work`
//!   ([`set_band`]). Made: the gem becomes the item's ornament part with its size
//!   and cut, the gem spent. Failed: the item untouched, the gem chipped
//!   ([`chipped`]: a cut rougher while above crude, else a size smaller), lost
//!   with neither to lose. Failed by `set_shatters_by` or more, the gem shatters
//!   ([`crate::check::fumbled`]).
//! - **What a set gem does**: nothing but its worth, as a found one.
//! - **Marks**: [`Use::Craft`] on the recipe's skill alone ([`World::train_skill`]), whatever came
//!   of it. No noise, no alignment.
//!
//! [`Action::Craft`]: crate::action::Action::Craft
//! [`Effect::Craft`]: crate::skills::Effect::Craft

use super::craft::RecipeLack;
use super::craft_make::{
    CraftOption, CraftPlan, CraftStep, about, counted_msg, profession_stat, uses_msg,
};
use crate::action::Event;
use crate::combat;
use crate::content::{Content, Cutting, Gems, MaterialId, PartId, RecipeDef, RecipeId};
pub use crate::gem::ornament_part;
use crate::item_parts::{self, ItemPart};
use crate::lang::{MessageId, Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::scroll_label::Lore;
use crate::skills::Use;
use crate::stats::Stat;
use crate::world::turn::work::{Begun, Job, Task, Work};
use crate::world::{Actor, World};

/// What the check comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetBand {
    /// The gem is set.
    Set,
    /// The gem slips and chips; the item is untouched.
    Chipped,
    /// Failed by `set_shatters_by` or more ([`crate::check::fumbled`]): the gem is lost.
    Shattered,
}

/// The band of a check made by `margin`, the gem shattering when it failed by `shatters_by` or
/// more (the module docs).
pub fn set_band(margin: i32, shatters_by: i32) -> SetBand {
    const BANDS: [SetBand; 3] = [SetBand::Shattered, SetBand::Chipped, SetBand::Set];
    BANDS[crate::check::band(margin, &crate::check::worst(shatters_by))]
}

/// What is left of a gem cut as `cutting` when it chips: a cut rougher while above the roughest
/// true cut, else a size smaller; `None` with neither to lose.
pub fn chipped(gems: &Gems, cutting: Cutting) -> Option<Cutting> {
    let cut = usize::from(cutting.cut.0);
    let mut less = cutting;
    if cut > 0 && !gems.cuts()[cut - 1].rough {
        less.cut.0 -= 1;
    } else {
        less.size.0 = cutting.size.0.checked_sub(1)?;
    }
    Some(less)
}

/// The cut loose gem of `stack`, if it is one (an uncut one is never set).
fn cut_gem(content: &Content, stack: &Stack) -> Option<(MaterialId, Cutting)> {
    let gems = content.gems();
    let (gem, cutting) = (stack.gem(content)).filter(|_| stack.object == gems.object)?;
    (!gems.cut(cutting.cut).rough).then_some((gem, cutting))
}

/// Whether `stack` has a gem in its ornament part `part` already.
fn is_set(content: &Content, stack: &Stack, part: PartId) -> bool {
    (stack.parts(content).iter())
        .any(|p| p.part == Some(part) && content.material(p.material).gem.is_some())
}

/// Whether `stack` is an item the Set step offers: one with an ornament part, unset, not a loose
/// gem or a unique (worn or wielded ones are left out by the
/// caller).
pub fn settable(content: &Content, stack: &Stack) -> bool {
    !stack.is_unique() && refusal(content, stack).is_none()
}

/// Why a gem cannot be set in `stack`, if it cannot.
fn refusal(content: &Content, stack: &Stack) -> Option<MessageId> {
    let def = content.object(stack.object);
    let loose = content.gems().object == stack.object;
    let Some(part) = ornament_part(content, def).filter(|_| !loose) else {
        return Some(msg::crafting::NO_GEM_CAN_BE_SET);
    };
    is_set(content, stack, part).then_some(msg::crafting::SET_ALREADY)
}

/// `stack` (one of it) with `gem` cut as `cutting` set in its ornament part; `None` where the
/// parts would not hold.
fn with_gem(content: &Content, stack: &Stack, gem: MaterialId, cutting: Cutting) -> Option<Stack> {
    let def = content.object(stack.object);
    let part = ornament_part(content, def)?;
    let set = ItemPart::gem(content, Some(part), gem, cutting);
    let mut own: Vec<ItemPart> = stack.own_parts().map(<[_]>::to_vec).unwrap_or_default();
    own.retain(|p| p.part != set.part);
    own.push(set);
    item_parts::check(def, &own, content).ok()?;
    Some(stack.single().with_parts(own))
}

/// The two picks checked against `player`'s pack, as the plan and the start say why not: the
/// item's and the gem's positions, the gem, and the item as it would be.
fn resolve(
    content: &Content,
    player: &Actor,
    picks: &[Option<usize>],
) -> Result<(usize, usize, MaterialId, Cutting, Stack), MessageId> {
    let (item, gem) = match picks {
        [Some(item), Some(gem)] => (*item, *gem),
        [] | [None, ..] => return Err(msg::crafting::MUST_CHOOSE_ITEM),
        [Some(_)] | [Some(_), None] => return Err(msg::crafting::MUST_CHOOSE_GEM),
        _ => return Err(msg::crafting::MORE_THAN_THE_WORK_TAKES),
    };
    let pack = &player.inventory;
    let stack = pack.get(item).ok_or(msg::crafting::CARRY_NO_SUCH_THING)?;
    if stack.is_unique() {
        return Err(msg::uniques::NO_CRAFT);
    }
    if let Some(text) = refusal(content, stack) {
        return Err(text);
    }
    if player.equipment().holds(item) {
        return Err(msg::crafting::TAKE_IT_OFF_FIRST);
    }
    let stone = pack.get(gem).ok_or(msg::crafting::CARRY_NO_SUCH_THING)?;
    let (material, cutting) = cut_gem(content, stone).ok_or(msg::crafting::ONLY_CUT_GEM)?;
    let made =
        with_gem(content, stack, material, cutting).ok_or(msg::crafting::NO_GEM_CAN_BE_SET)?;
    Ok((item, gem, material, cutting, made))
}

/// The first reason the player cannot set a gem now: nothing to set one in, or no cut gem.
pub(super) fn lack(content: &Content, player: &Actor) -> Option<RecipeLack> {
    let pack = player.inventory.iter().enumerate();
    if !pack
        .clone()
        .any(|(at, s)| settable(content, s) && !player.equipment().holds(at))
    {
        return Some(RecipeLack::Setting);
    }
    let gem = player
        .inventory
        .iter()
        .any(|s| cut_gem(content, s).is_some());
    (!gem).then_some(RecipeLack::Gem)
}

/// Set's two steps in the wizard: the item, then the cut gem.
pub(super) fn steps(content: &Content, lore: Lore<'_>, player: &Actor) -> Vec<CraftStep> {
    let option = |at: usize, stack: &Stack, short: String| CraftOption {
        at,
        name: lore.listed(stack),
        short,
    };
    let pack = player.inventory.iter().enumerate();
    let items = (pack.clone())
        .filter(|&(at, s)| settable(content, s) && !player.equipment().holds(at))
        .map(|(at, s)| option(at, s, lore.title(s)))
        .collect();
    let gems = pack
        .filter_map(|(at, s)| Some((at, s, cut_gem(content, s)?.0)))
        .map(|(at, s, m)| option(at, s, content.material(m).name.clone()))
        .collect();
    vec![
        CraftStep {
            // lang: label a fixed id, a word core names
            label: Phrase::id("word:item"),
            options: items,
        },
        CraftStep {
            // lang: label a fixed id, a word core names
            label: Phrase::id("word:gem"),
            options: gems,
        },
    ]
}

/// What setting with `picks` would make and use, in words (the dialog's), or why not.
pub(super) fn plan(
    content: &Content,
    lore: Lore<'_>,
    player: &Actor,
    def: &RecipeDef,
    picks: &[Option<usize>],
) -> Result<CraftPlan, Msg> {
    let (_, gem, _, _, made) = resolve(content, player, picks).map_err(Msg::from)?;
    let gem = lore.title_phrase(&player.inventory[gem]);
    Ok(CraftPlan {
        verb: content.recipe_phrase(&def.id).into(),
        name: counted_msg(lore.phrase(&made)),
        uses: uses_msg(vec![Msg::new(msg::crafting::WORK_THE).role("what", gem)]),
        time: about(def.seconds),
    })
}

/// A setting under way: the recipe, the item's and the gem's positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Setting {
    recipe: RecipeId,
    item: usize,
    gem: usize,
}

impl Job for Setting {
    fn on(&mut self, _: &Content) -> Vec<Option<usize>> {
        vec![Some(self.item), Some(self.gem)]
    }

    fn found(&mut self, now: &[Option<usize>]) {
        if let &[Some(item), Some(gem)] = now {
            (self.item, self.gem) = (item, gem);
        }
    }

    fn stat(&self, w: &World) -> Option<Stat> {
        Some(profession_stat(&w.content, w.content.recipe(self.recipe)))
    }

    fn deed(&self) -> Option<crate::world::Deed> {
        Some(crate::world::Deed::GemSet)
    }

    fn done(&self, w: &mut World, _: &mut Vec<Event>) {
        w.gem_set(*self);
    }
}

impl World {
    /// The setting of the gem `picks` names in the item it names, with Set recipe `id`, or why it
    /// is refused (module docs).
    pub(super) fn plan_set(&self, id: RecipeId, picks: &[Option<usize>]) -> Begun {
        let content = self.content.clone();
        let def = content.recipe(id);
        let me = self.state.player();
        if me.skills.value(def.skill).unwrap_or(0) < def.from {
            return Err(msg::crafting::BEYOND_YOUR_SKILL.into());
        }
        let (item, gem, ..) = resolve(&content, me, picks)?;
        let pack = &self.state.player().inventory;
        if self.item_protected(&pack[item]) || self.item_protected(&pack[gem]) {
            return Err(msg::crafting::DARE_NOT_WORK_ON_IT.into());
        }
        self.may_use_up(item)?;
        self.may_use_up(gem)?;
        let pack = &self.state.player().inventory;
        let (stone, thing) = (
            self.lore().title_phrase(&pack[gem]),
            self.lore().title_phrase(&pack[item]),
        );
        let said = Msg::new(msg::crafting::BEGIN_TO_SET)
            .role("gem", stone)
            .role("item", thing);
        let work = Setting {
            recipe: id,
            item,
            gem,
        };
        Ok((said, Work::spent(Task::Set(work), def.seconds)))
    }

    /// The setting of `work` is done: the check, the item and the gem after it, the mark.
    fn gem_set(&mut self, work: Setting) {
        let content = self.content.clone();
        let def = content.recipe(work.recipe);
        let picks = [Some(work.item), Some(work.gem)];
        let Ok((_, _, gem, cutting, made)) = resolve(&content, self.state.player(), &picks) else {
            self.say(msg::crafting::NOTHING_LEFT_TO_WORK_ON);
            return;
        };
        let (modifier, against) = self.gem_check(def, gem);
        let natural = combat::roll_natural(&mut draw!(self, "set/player"));
        let shatters_by = content.recipes().settings().set_shatters_by;
        let band = set_band(
            crate::check::margin(natural, modifier, against),
            shatters_by,
        );
        self.set_out(work, gem, cutting, made, band);
        if self.trains(Use::Craft) {
            self.train_skill(Use::Craft, def.skill);
        }
    }

    /// What came of band `band` on `work`: the item `made` replaces one of the item and the gem
    /// is spent, or the gem chips or is lost.
    pub(super) fn set_out(
        &mut self,
        work: Setting,
        gem: MaterialId,
        cutting: Cutting,
        made: Stack,
        band: SetBand,
    ) {
        let content = self.content.clone();
        let gems = content.gems();
        let gem_name = Phrase::id(format!("material:{}", content.material(gem).id));
        if band == SetBand::Set {
            let at = self.set_apart(work.item);
            self.player_mut()
                .edit(&content)
                .inventory
                .change(at, &content, |s| *s = made);
            let name = self.lore().phrase(&self.state.player().inventory[at]);
            let said = Msg::new(msg::crafting::SET_GEM)
                .role("gem", gem_name.clone())
                .role("what", name);
            self.say(said);
        }
        // One gem is spent, set or not; a chipped one comes back.
        let stone = self.set_apart(work.gem);
        crate::world::fixtures::outcome::remove_stacks(self.player_mut(), &[stone], &content);
        if band == SetBand::Set {
            return;
        }
        let left = (band == SetBand::Chipped)
            .then(|| chipped(gems, cutting))
            .flatten();
        let Some(less) = left else {
            self.say(Msg::new(msg::crafting::SHATTERS).role("gem", gem_name.clone()));
            return;
        };
        self.say(Msg::new(msg::crafting::SLIPS_AND_CHIPS).role("gem", gem_name));
        let part = ItemPart::gem(&content, None, gem, less);
        let chipped = Stack::new(gems.object, 1).with_parts(vec![part]);
        self.say(Msg::new(msg::crafting::IT_IS_NOW).role("what", self.lore().phrase(&chipped)));
        self.edit_player().inventory.add(chipped, &content);
    }
}

/// What band `band` makes of setting the gem at `gem` in the item at `item` (the check skipped).
#[cfg(test)]
pub(super) fn set_out_for_test(w: &mut World, item: usize, gem: usize, band: SetBand) {
    let content = w.content.clone();
    let picks = [Some(item), Some(gem)];
    let (_, _, material, cutting, made) =
        resolve(&content, w.state.player(), &picks).expect("the picks hold");
    let recipe = content.recipes().id("set").expect("set");
    let work = Setting { recipe, item, gem };
    w.set_out(work, material, cutting, made, band);
}
