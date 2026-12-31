//! Gems in play (the data is [`crate::content::Gems`]): what a loose gem is
//! called and looks like, and how loot finds gems and sets them in items.
//!
//! **Names**: a loose gem is called by its gem, with its size and cut unless they are the plain
//! ones, and a rough cut before the size: "a ruby", "a large fine emerald", "an uncut tiny
//! garnet", "3 medium rubies". An ornament shows in its item's name as its part does ("an
//! emerald-pommelled long sword", "a gold and sapphire amulet", [`crate::content::Part`]), and
//! with its size and cut in the item's description ([`phrase`]).
//!
//! **Loot** draws from the generator it is given (a find's items' or its gems', `rng.rs`
//! [`crate::rng::Fork`]), so maps never change:
//!
//! - [`loose`]: a loose gem, as a purse finds it ([`crate::wealth::purse`], docs/dev/items.md) and
//!   a gem dealer lays it out ([`crate::content::Shops::lay_out`]).
//! - [`ornament`]: for an item whose class is set with gems, one draw against its `chance`; on a
//!   hit, a gem (never a rough one) as the class's part, or the object's own `ornament` part.
//! - [`roll`]: one draw for the gem among the gem materials by `rarity` (by material id), one
//!   for the size and one for the cut by their weights at the item level (`find` plus
//!   `per_level` for each level above the first), so finds of a higher item level run larger
//!   and finer.

use crate::color::Rgb;
use crate::content::{Content, Cutting, MaterialId, ObjectDef, ObjectId, PartId, dull};
use crate::item_parts::ItemPart;
use crate::lang::{Arg, Modifier, Msg, Phrase, Word};
use crate::magic::loot::pick_weighted;
use crate::object::Stack;
use crate::rng::Rng;

/// What a loose `gem` cut as `cutting` is called, singular and plural, without an article or a
/// count: "ruby"/"rubies", "large fine emerald", "uncut tiny garnet".
pub fn names(content: &Content, gem: MaterialId, cutting: Cutting) -> (String, String) {
    let one = name_phrase(content, gem, cutting);
    (
        content.english_of(&one, "bare"),
        content.english_of(&one.count(2), "bare"),
    )
}

/// [`names`] as a phrase: the gem with its size and cut before it, a rough cut first.
pub fn name_phrase(content: &Content, gem: MaterialId, cutting: Cutting) -> Phrase {
    let phrase = Phrase::id(format!("material:{}", content.material(gem).id));
    let gems = content.gems();
    let plain = gems.plain();
    let cut = gems.cut(cutting.cut);
    let size = (cutting.size != plain.size)
        .then(|| Word::id(format!("gem_size:{}", gems.size(cutting.size).id)));
    let cut_word = (cutting.cut != plain.cut).then(|| Word::id(format!("gem_cut:{}", cut.id)));
    let order = if cut.rough {
        [cut_word, size]
    } else {
        [size, cut_word]
    };
    (order.into_iter().flatten()).fold(phrase, |p, w| p.with(Modifier::Adjective(w)))
}

/// `gem` cut as `cutting` in words for a description, its size and cut always said: "small
/// emerald, fine cut", "tiny garnet, uncut" (`describe.gem_cut`, `describe.gem_rough`).
pub fn phrase(content: &Content, gem: MaterialId, cutting: Cutting) -> Arg {
    let name = Phrase::id(format!("material:{}", content.material(gem).id));
    let gems = content.gems();
    let (size, cut) = (gems.size(cutting.size), gems.cut(cutting.cut));
    let id = if cut.rough {
        crate::msg::describe::GEM_ROUGH
    } else {
        crate::msg::describe::GEM_CUT
    };
    (Msg::new(id).role("size", Phrase::id(format!("gem_size:{}", size.id))))
        .role("gem", name)
        .role("cut", Phrase::id(format!("gem_cut:{}", cut.id)))
        .into()
}

/// The colour of `gem` cut as `cutting`: its own, duller if the cut is rough.
pub fn color(content: &Content, gem: MaterialId, cutting: Cutting) -> Option<Rgb> {
    let def = content.material(gem).gem.as_ref()?;
    let rough = content.gems().cut(cutting.cut).rough;
    Some(if rough { dull(def.color) } else { def.color })
}

/// A gem at item level `level`, drawn from `rng` (the module docs give the draws): its
/// material and its size and cut; `set`: one to set in an item, never rough. `None` without
/// a gem material to find.
pub fn roll(
    content: &Content,
    rng: &mut Rng,
    level: u8,
    set: bool,
) -> Option<(MaterialId, Cutting)> {
    let gems = content.gems();
    let gem = by_rarity(content, rng)?;
    let size = *pick_weighted(rng, &gems.size_weights(level))?;
    let cut = *pick_weighted(rng, &gems.cut_weights(level, set))?;
    Some((gem, Cutting { size, cut }))
}

/// A gem by its `rarity`, one draw, among the gem materials by material id (never by load
/// order: docs/dev/content.md).
fn by_rarity(content: &Content, rng: &mut Rng) -> Option<MaterialId> {
    let mut found: Vec<(MaterialId, u32)> = (content.materials().iter().enumerate())
        .filter_map(|(i, m)| Some((MaterialId(i as u16), m.gem.as_ref()?.rarity)))
        .collect();
    found.sort_by(|a, b| content.material(a.0).id.cmp(&content.material(b.0).id));
    pick_weighted(rng, &found).copied()
}

/// A loose gem at item level `level` ([`roll`]'s draws): a stack of one. `None` without gems to
/// find.
pub fn loose(content: &Content, rng: &mut Rng, level: u8) -> Option<Stack> {
    let (gem, cutting) = roll(content, rng, level, false)?;
    Some(
        Stack::one(content.gems().object)
            .with_parts(vec![ItemPart::gem(content, None, gem, cutting)]),
    )
}

/// One of `object` with nothing drawn: a loose gem is the first gem there is to find, of the
/// plain size and cut; anything else is made of its own parts.
pub fn plain(content: &Content, object: ObjectId) -> Stack {
    let (gems, stack) = (content.gems(), Stack::one(object));
    let found = (content.materials().iter())
        .position(|m| object == gems.object && m.gem.as_ref().is_some_and(|g| g.rarity > 0));
    match found {
        Some(i) => {
            let gem = MaterialId(i as u16);
            stack.with_parts(vec![ItemPart::gem(content, None, gem, gems.plain())])
        }
        None => stack,
    }
}

/// An uncut loose gem at item level `level`, as a miner breaks one out of the rock
/// (`world/crafting/mine.rs`): its gem by rarity and its size by the level ([`roll`]'s first two
/// draws), the roughest cut. A stack of one; `None` without gems or a rough cut.
pub fn uncut(content: &Content, rng: &mut Rng, level: u8) -> Option<Stack> {
    let gems = content.gems();
    let cut = (gems.cuts().iter().position(|c| c.rough))
        .and_then(|i| u8::try_from(i).ok())
        .map(crate::content::CutId)?;
    let gem = by_rarity(content, rng)?;
    let size = *pick_weighted(rng, &gems.size_weights(level))?;
    let cutting = Cutting { size, cut };
    Some(Stack::one(gems.object).with_parts(vec![ItemPart::gem(content, None, gem, cutting)]))
}

/// The gems of `stack`, loose, in part order: each part's with its size and cut, a base item's
/// the plain cut. All that is left of a thing that breaks ([`crate::content::Animated`]).
pub fn left_of(stack: &Stack, content: &Content) -> Vec<Stack> {
    let gems = content.gems();
    (stack.parts(content).iter())
        .filter(|p| content.material(p.material).gem.is_some())
        .map(|p| {
            let cutting = p.gem.unwrap_or(gems.plain());
            let part = ItemPart::gem(content, None, p.material, cutting);
            Stack::new(gems.object, stack.count).with_parts(vec![part])
        })
        .collect()
}

/// Whether loot sets an item of `def` at item level `level` with a gem, by its class's
/// ornament `chance` and `more` percent besides (by the item level, `gear_condition.toml`'s
/// `[[item_level]]`; one draw, none for a class never set), and if so the part it becomes.
pub fn ornament(
    content: &Content,
    rng: &mut Rng,
    def: &ObjectDef,
    (level, more): (u8, u8),
) -> Option<ItemPart> {
    let placed = content.gems().ornament(def.class)?;
    let chance = u32::from(placed.chance);
    if chance == 0 || !rng.chance((chance + u32::from(more)).min(100)) {
        return None;
    }
    let (gem, cutting) = roll(content, rng, level, true)?;
    let part = def.ornament.unwrap_or(placed.part);
    Some(ItemPart::gem(content, Some(part), gem, cutting))
}

/// The part a gem is set as in an item of `def`: its own `ornament`, else its class's.
pub fn ornament_part(content: &Content, def: &ObjectDef) -> Option<PartId> {
    let placed = content.gems().ornament(def.class).map(|o| o.part);
    def.ornament.or(placed)
}
