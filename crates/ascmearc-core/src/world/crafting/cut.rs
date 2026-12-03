//! Cutting a gem (docs/design/recipes.md §5; docs/dev/crafting.md "Cutting a gem"): Jewelcraft's
//! built-in recipe Cut (`data/recipes/jewelcraft/cut.toml`, `use = "cut"`), made by
//! [`Action::Craft`] with one pick, the gem (`craft:cut:LETTER`), from its profession's screen
//! through the Cut list.
//!
//! - **What**: a loose gem carried ([`cuttable`]): any uncut one, and any cut one above the
//!   smallest size and below the finest cut. Refused, taking no time: a tiny cut gem ("There is
//!   nothing left to cut."), a gem of the finest cut ("It could not be finer."), anything else
//!   ("That is no loose gem."), a protected one, and unpaid shop goods (`may_loose`).
//! - **Time**: the recipe's `seconds`, in turns of the `craft` action ([`World::work`], as
//!   Temper): interrupted, nothing happens to the gem, but the time is spent.
//! - **The check**: done, two gameplay draws (the natural roll), plus the gem's profession's stat
//!   modifier (`data/stock.toml`: Dexterity), its talents' checks of that stat, and the recipe
//!   skill's own [`Effect::Craft`] ([`Actor::skill_effect_of`]), against the recipe's
//!   `difficulty` + the gem's `work`. The margin sets the cut ([`cut_band`]): below 0 failed,
//!   then a cut higher every `cut_step` (`data/recipes.toml`) from the roughest true cut, up to
//!   the finest. A check failed by `cut_shatters_by` or more shatters the gem
//!   ([`crate::check::fumbled`]).
//! - **The outcome** ([`cut_outcome`]): on an uncut gem, a failure leaves it uncut and a size
//!   smaller, the roughest cut a size smaller too, a better cut keeps the size. A re-cut (a gem
//!   already cut) takes the better of the old cut and the check's, and always a size. A gem that
//!   would go below the smallest size is lost. One gem of a stack is cut (set apart first).
//! - **Marks**: [`Use::Craft`] on the recipe's skill alone ([`World::train_skill`]), whatever came
//!   of it. No noise, no alignment.
//!
//! [`Action::Craft`]: crate::action::Action::Craft
//! [`Actor::skill_effect_of`]: crate::world::Actor::skill_effect_of
//! [`Effect::Craft`]: crate::skills::Effect::Craft

use super::work::{Job, Task};
use crate::action::Event;
use crate::combat;
use crate::content::{Content, CutId, Cutting, Gems, MaterialId, RecipeDef, RecipeId};
use crate::item_parts::ItemPart;
use crate::lang::{MessageId, Msg, Phrase};
use crate::msg;
use crate::object::Stack;
use crate::rng::draw;
use crate::skills::Use;
use crate::stats::Stat;
use crate::world::{Spent, World};

/// What the check comes to, before the gem's own state is weighed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutBand {
    /// Failed by `cut_shatters_by` or more ([`crate::check::fumbled`]): the gem is lost.
    Shattered,
    /// The margin fell below 0.
    Failed,
    /// The cut the check reaches.
    Cut(CutId),
}

/// The cut a check made by `margin` reaches, with bands of `step`, shattering the gem when it
/// failed by `shatters_by` or more (the module docs).
pub fn cut_band(gems: &Gems, step: i32, shatters_by: i32, margin: i32) -> CutBand {
    if crate::check::fumbled(margin, shatters_by) {
        return CutBand::Shattered;
    }
    let cuts = gems.cuts();
    let first = roughest_true(gems);
    let top = cuts.len().saturating_sub(1);
    let reached = (margin >= 0).then(|| (first + (margin / step.max(1)) as usize).min(top));
    match reached {
        Some(i) => CutBand::Cut(CutId(i as u8)),
        None => CutBand::Failed,
    }
}

/// The index of the roughest true cut (crude): the first that is not `rough`.
fn roughest_true(gems: &Gems) -> usize {
    (gems.cuts().iter()).position(|c| !c.rough).unwrap_or(0)
}

/// What a gem cut as `from` comes to by `band`: `None` when it is lost (shattered, or a size
/// lost below the smallest), else its new cut and size (the module docs).
pub fn cut_outcome(gems: &Gems, from: Cutting, band: CutBand) -> Option<Cutting> {
    let rough = gems.cut(from.cut).rough;
    let crude = roughest_true(gems);
    let (cut, smaller) = match band {
        CutBand::Shattered => return None,
        CutBand::Failed => (from.cut, true),
        CutBand::Cut(cut) if rough => (cut, usize::from(cut.0) <= crude),
        // A re-cut never worsens the cut, and always takes stone.
        CutBand::Cut(cut) => (cut.max(from.cut), true),
    };
    let size = match smaller {
        true => crate::content::GemSizeId(from.size.0.checked_sub(1)?),
        false => from.size,
    };
    Some(Cutting { size, cut })
}

/// Whether `stack` is a loose gem the Cut list offers: uncut, or cut above the smallest size and
/// below the finest cut.
pub fn cuttable(content: &Content, stack: &Stack) -> bool {
    let (Some(gems), Some((_, cutting))) = (content.gems(), stack.gem(content)) else {
        return false;
    };
    refusal(gems, cutting).is_none()
}

/// Why a loose gem cut as `cutting` cannot be cut, if it cannot.
fn refusal(gems: &Gems, cutting: Cutting) -> Option<MessageId> {
    if gems.cut(cutting.cut).rough {
        return None;
    }
    if usize::from(cutting.cut.0) + 1 >= gems.cuts().len() {
        return Some(msg::crafting::COULD_NOT_BE_FINER);
    }
    (cutting.size.0 == 0).then_some(msg::crafting::NOTHING_LEFT_TO_CUT)
}

/// A cut under way: the recipe and the gem's position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct GemWork {
    recipe: RecipeId,
    item: usize,
}

impl Job for GemWork {
    fn on(&self, _: &Content) -> Vec<Option<usize>> {
        vec![Some(self.item)]
    }

    fn found(&mut self, now: &[Option<usize>]) {
        self.item = super::work::one(now);
    }

    fn stat(&self, w: &World) -> Option<Stat> {
        let stack = w.state.player().inventory.get(self.item)?;
        stack.gem(&w.content).map(|(gem, _)| w.gem_stat(gem))
    }

    fn deed(&self) -> Option<crate::world::Deed> {
        Some(crate::world::Deed::GemCut)
    }

    fn done(&self, w: &mut World, _: &mut Vec<Event>) {
        w.gem_cut(*self);
    }
}

impl World {
    /// The player begins to cut the gem `picks` names with Cut recipe `id`; refused, taking no
    /// time (module docs).
    pub(super) fn start_cut(&mut self, id: RecipeId, picks: &[Option<usize>]) -> Spent {
        let content = self.content.clone();
        let def = content.recipe(id);
        let item = match picks {
            [Some(item)] => *item,
            [] | [None] => {
                self.say(msg::crafting::MUST_CHOOSE_GEM);
                return Spent::Nothing;
            }
            _ => {
                self.say(msg::crafting::MORE_THAN_THE_WORK_TAKES);
                return Spent::Nothing;
            }
        };
        let me = self.state.player();
        if me.skills.value(def.skill).unwrap_or(0) < def.from {
            self.say(msg::crafting::BEYOND_YOUR_SKILL);
            return Spent::Nothing;
        }
        let Some(stack) = me.inventory.get(item) else {
            self.say(msg::crafting::CARRY_NO_SUCH_THING);
            return Spent::Nothing;
        };
        let (Some(gems), Some((_, cutting))) = (content.gems(), stack.gem(&content)) else {
            self.say(msg::crafting::NO_LOOSE_GEM);
            return Spent::Nothing;
        };
        if let Some(text) = refusal(gems, cutting) {
            self.say(text);
            return Spent::Nothing;
        }
        if self.item_protected(stack) {
            self.say(msg::crafting::DARE_NOT_CUT);
            return Spent::Nothing;
        }
        if !self.may_loose(item) {
            return Spent::Nothing;
        }
        let name = self
            .lore()
            .title_phrase(&self.state.player().inventory[item]);
        self.say(Msg::new(msg::crafting::SET_TO_CUTTING).role("gem", name));
        self.craft_work(Task::Cut(GemWork { recipe: id, item }), def.seconds)
    }

    /// The stat of a check on gem `gem`: its profession's, Dexterity without one.
    pub(super) fn gem_stat(&self, gem: MaterialId) -> Stat {
        (self.profession_of(gem)).map_or(Stat::Dexterity, |(_, stat)| stat)
    }

    /// The modifier and the target of the player's check on gem `gem` by recipe `def`, Cut's
    /// and Set's alike (the module docs): the gem's profession's stat (Dexterity without one)
    /// in [`Actor::craft_modifier`] with the recipe's skill, plus the binding's boon, against
    /// the recipe's `difficulty` + the gem's `work`.
    ///
    /// [`Actor::craft_modifier`]: crate::world::Actor::craft_modifier
    pub(super) fn gem_check(&self, def: &RecipeDef, gem: MaterialId) -> (i32, i32) {
        let content = &self.content;
        let stat = self.gem_stat(gem);
        let modifier = (self.state.player()).craft_modifier(content, stat, def.skill)
            + self.binding_boon(def.skill);
        (modifier, def.difficulty + content.material(gem).work)
    }

    /// The cut of `work` is done: the check, the gem's new state, the mark (module docs).
    fn gem_cut(&mut self, work: GemWork) {
        let content = self.content.clone();
        let def = content.recipe(work.recipe);
        let Some(gems) = content.gems() else {
            return;
        };
        let still = (self.state.player().inventory.get(work.item))
            .filter(|s| cuttable(&content, s))
            .and_then(|s| s.gem(&content));
        let Some((gem, cutting)) = still else {
            self.say(msg::crafting::NOTHING_LEFT_TO_WORK_ON);
            return;
        };
        let (modifier, against) = self.gem_check(def, gem);
        let natural = combat::roll_natural(&mut draw!(self, "cut/player"));
        let settings = content.recipes().settings.as_ref();
        let step = settings.map_or(5, |s| s.cut_step);
        let shatters_by = settings.map_or(super::craft_make::FUMBLE_BY, |s| s.cut_shatters_by);
        // Master's hand: the cut comes sooner, never the making (`mastery.rs`).
        let margin = crate::check::margin(natural, modifier, against);
        let margin = super::mastery::graded_margin(&content, self.state.player(), margin);
        let band = cut_band(gems, step, shatters_by, margin);
        let left = cut_outcome(gems, cutting, band);

        let at = self.set_apart(work.item);
        crate::world::fixtures::outcome::remove_stacks(self.player_mut(), &[at]);
        let gem_name = Phrase::id(format!("material:{}", content.material(gem).id));
        let recut = !gems.cut(cutting.cut).rough;
        let line = match (band, recut) {
            (CutBand::Shattered, _) => Msg::new(msg::crafting::SHATTERS).role("gem", gem_name),
            // A tiny stone with a size to lose: nothing is left of it.
            (_, false) if left.is_none() => msg::crafting::STONE_CRUMBLES.into(),
            (CutBand::Failed, false) => msg::crafting::STONE_SPLITS.into(),
            (CutBand::Cut(c), false) if usize::from(c.0) <= roughest_true(gems) => {
                msg::crafting::ROUGH_IT_OUT.into()
            }
            (CutBand::Cut(_), false) => msg::crafting::CUT_THE_STONE.into(),
            (CutBand::Cut(c), true) if c > cutting.cut => msg::crafting::CUT_THE_STONE_AGAIN.into(),
            (CutBand::Failed | CutBand::Cut(_), true) => msg::crafting::NO_FINER.into(),
        };
        self.say(line);
        if let Some(less) = left {
            let part = ItemPart::gem(&content, None, gem, less);
            let made = Stack::new(gems.object, 1).with_parts(vec![part]);
            self.say(Msg::new(msg::crafting::IT_IS_NOW).role("what", self.lore().phrase(&made)));
            crate::object::add_to_inventory(self.state.inventory_mut(), made, &content);
        }
        if self.trains(Use::Craft) {
            self.train_skill(Use::Craft, def.skill);
        }
    }
}
