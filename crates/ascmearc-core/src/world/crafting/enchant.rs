//! Enchanting's recipes (docs/design/enchanting.md §7, §8; docs/dev/enchanting.md "The
//! recipes"): the built-in recipes of `data/recipes/enchanting/` (`use = "enchant"`, an
//! [`EnchantKind`] each), made by [`Action::Craft`] with the item's position, then a crystal's
//! for each the recipe takes (`craft:kindle:ITEM,CRYSTAL`, `craft:quicken:ITEM,CRYSTAL`,
//! `craft:recast:ITEM,CRYSTAL`, `craft:imbue:ITEM,C1,C2,C3`, `craft:ennoble:ITEM,CRYSTAL`,
//! `craft:unbind:ITEM`), then up to three seals and Recast's affix kept (`world/crafting/seal.rs`:
//! `craft:kindle:ITEM,CRYSTAL,SEAL`, `craft:recast:ITEM,CRYSTAL,-,-,-,AFFIX`), from the
//! profession's screen through the wizard's steps ([`steps`], [`plan`]). One stack may give
//! several of Imbue's crystals, one each.
//!
//! - **What**: an item carried, not worn or wielded: a base item (one with a kind; ammunition is
//!   one, the whole stack worked at once), its magic identified, not a
//!   unique ([`refusal`]); a quest's object is refused at the start ("It will not take your
//!   will."), unpaid goods as everywhere ([`World::may_loose`]). Then each kind's own: **Kindle**
//!   a plain item; **Quicken** a magic item with one affix and room for another
//!   (`magic::capacity`), or a rare with room, which takes a heart-crystal too; **Recast** a
//!   magic (not rare: Unbind, then Imbue) item; **Imbue** a plain item of capacity 3 or more ("It would not
//!   hold so much."); **Ennoble** a magic item of capacity 3 or more with room for one affix
//!   more; **Unbind** a magic or rare item. No station, no tool: anywhere.
//! - **The colour**: the crystal's colour (`data/crystals.toml`) narrows the roll to its
//!   families, less those the seals shut ([`crate::magic::loot::roll_affix_within`]); with
//!   nothing left to roll there the work is refused before it starts ("No more of that nature will take."). Imbue's first
//!   affix is of its first crystal's families, the second of the second's, the third of the
//!   third's, any more of all three; each of its crystals must have something to roll.
//! - **The item level of the roll**: the greater of the item's own and the enchanter's reach
//!   (Enchanting's [`Effect::EnchantLevel`], 1 to 40); Kindle's and Imbue's are the reach,
//!   Unbind's the item's own. The item takes the roll's level. The level sets the highest tier
//!   the roll reaches, not the tier: each affix's tier is loot's roll among the tiers the level
//!   reaches ([`crate::magic::loot::roll_affix_within`]).
//! - **Time**: the recipe's `seconds` and each seal's `seal_seconds` (Quick hands' share of
//!   them, `mastery::craft_seconds`), in turns of the `craft` action (the work driver,
//!   [`World::work`]):
//!   interrupted, nothing is spent, but the time is. No grade, so Master's hand has nothing to ease.
//! - **The roll, then the check**: the work's draws are made first (below), then the check:
//!   two gameplay draws (the natural roll), plus the modifier of `data/rules/enchanting.toml`'s
//!   `stat` (Willpower), its talents' checks, and the recipe's skill's [`Effect::Craft`]
//!   ([`World::craft_check`]), against the recipe's `difficulty` + the item level of the
//!   highest tier the work rolled ÷ `level_step` ([`enchant_difficulty`], [`rolled_level`]:
//!   the level the tier is found from; Unbind's, the highest of the affixes it takes off). The
//!   reach is the ceiling of the tiers, and the skill makes every tier below it easier (#2593).
//!   Made, the roll is kept ([`enchant_band`]): Kindle draws the kind (`[magic]`'s prefix and suffix weights among the kinds that can
//!   roll), then the affix, tier, and value; Quicken the affix of the kind the item lacks;
//!   Recast takes every affix off and rolls as many of the same kinds, in order; Imbue draws the
//!   count (`[rare] affixes`, held to the capacity), the split (`loot::rare_split`), each affix
//!   (a prefix while the split has one and the crystal can roll it, else a suffix), and the name
//!   (`loot::rare_name`); Ennoble draws the kind evenly among those with room that can roll,
//!   the affix, and the name; Unbind draws nothing and takes the magic off. Failed: the crystals are spent, the item as it was. Failed
//!   by `warps_by` or more ([`crate::check::fumbled`]): the crystals spent and the item warped ([`ItemHarm::Enchant`], as a failed
//!   Temper damages; of Proof, spared, and said so), one of a stack alone, set apart (#1487).
//! - **Found again**: the picks in the pack are kept as the work begins and found again when it
//!   ends (`work_on.rs`), so a stack gone meanwhile never turns the work on another (#1564).
//! - **Known**: the magic made is identified: the enchanter knows their work.
//! - **Marks**: [`Use::Craft`] on the recipe's skill alone, whatever came of it. No noise, no
//!   alignment.
//!
//! [`Action::Craft`]: crate::action::Action::Craft

use super::craft::RecipeLack;
use super::craft_make::{
    CraftOption, CraftPlan, CraftStep, CraftStepKind, MAX_PICKS, about, counted_msg, list,
    own_verb, the_msg, uses_msg,
};
use super::seal;
use super::temper::WITHSTOOD;
use super::work::{Job, Task};
use crate::action::Event;
use crate::combat;
use crate::content::{
    AffixKind, Content, EnchantKind, EnchantingRules, ItemHarm, ObjectDef, Rarity, RecipeDef,
    RecipeId, RecipeUse,
};
use crate::lang::{Arg, MessageId, Msg, Phrase};
use crate::magic::loot::{pick_weighted, rare_name, rare_split, roll_affix_within, rolls_within};
use crate::magic::{Affix, Magic, capacity, name};
use crate::msg;
use crate::object::Stack;
use crate::rng::Rng;
use crate::rng::draw;
use crate::scroll_label::Lore;
use crate::skills::{Effect, MAX_ENCHANT_LEVEL, Use};
use crate::stats::Stat;
use crate::world::combat::item_damage::Harmed;
use crate::world::{Actor, LevelState, Spent, World};

/// What the check comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnchantBand {
    /// The work takes.
    Made,
    /// The crystals go dark; the item is as it was.
    Failed,
    /// Failed by `warps_by` or more ([`crate::check::fumbled`]): the crystals go dark and the
    /// item warps.
    Warped,
}

/// The band of a check made by `margin`, the item warping when it failed by `warps_by` or more
/// (the module docs).
pub fn enchant_band(margin: i32, warps_by: i32) -> EnchantBand {
    const BANDS: [EnchantBand; 3] = [EnchantBand::Warped, EnchantBand::Failed, EnchantBand::Made];
    BANDS[crate::check::band(margin, &crate::check::worst(warps_by))]
}

/// The refusal of an item with no room for one more affix (the row's [`RecipeLack::Room`]).
const FULL: MessageId = msg::crafting::HOLDS_ALL_IT_CAN;

/// The refusal of a roll with nothing of the crystal's families left to draw.
const NOTHING: MessageId = msg::crafting::NO_MORE_OF_THAT_NATURE;

/// The refusal of an item whose capacity is below a rare's three affixes (Imbue's and
/// Ennoble's; the row's [`RecipeLack::Room`] too).
const SMALL: MessageId = msg::crafting::WOULD_NOT_HOLD_SO_MUCH;

/// The fewest affixes a rare holds, and so the capacity Imbue and Ennoble want.
const RARE_LEAST: u8 = 3;

/// What `kind` works on, the row's words: "a plain item" (`crafting.takes_*_item`).
fn item_words(kind: EnchantKind) -> MessageId {
    match kind {
        EnchantKind::Kindle | EnchantKind::Imbue => msg::crafting::TAKES_PLAIN_ITEM,
        EnchantKind::Quicken | EnchantKind::Recast | EnchantKind::Ennoble | EnchantKind::Unbind => {
            msg::crafting::TAKES_MAGIC_ITEM
        }
    }
}

/// What a recipe of `kind` taking `crystals` takes, before its time, in the row's words: "a
/// plain item", "a crystal" (`crafting.takes_crystals`).
pub(super) fn takes(kind: EnchantKind, crystals: u8) -> Vec<Msg> {
    let mut words = vec![item_words(kind).into()];
    if crystals > 0 {
        words.push(Msg::new(msg::crafting::TAKES_CRYSTALS).role("n", i64::from(crystals)));
    }
    words
}

/// Why `player`'s stack at `at` cannot take work of `kind`, if it cannot (the module docs; a
/// quest's object and unpaid goods are the start's).
pub(super) fn refusal(
    content: &Content,
    player: &Actor,
    at: usize,
    kind: EnchantKind,
) -> Option<MessageId> {
    let Some(stack) = player.inventory.get(at) else {
        return Some(msg::crafting::CARRY_NO_SUCH_THING);
    };
    let def = content.object(stack.object);
    if def.kind.is_none() {
        return Some(msg::crafting::NO_MAGIC_BOUND);
    }
    if !stack.is_identified() {
        return Some(msg::crafting::MUST_KNOW_FIRST);
    }
    if player.equipment().holds(at) {
        return Some(msg::crafting::TAKE_IT_OFF_FIRST);
    }
    let magic = stack.magic();
    if stack.is_unique() {
        return Some(msg::crafting::WILL_NOT_TAKE_YOUR_WILL);
    }
    let room = capacity(stack, content);
    match (kind, magic) {
        (EnchantKind::Kindle | EnchantKind::Imbue, Some(_)) => {
            Some(msg::crafting::MAGIC_IN_IT_ALREADY)
        }
        (EnchantKind::Kindle, None) => None,
        (EnchantKind::Imbue, None) => (room < RARE_LEAST).then_some(SMALL),
        (
            EnchantKind::Quicken | EnchantKind::Recast | EnchantKind::Ennoble | EnchantKind::Unbind,
            None,
        ) => Some(msg::crafting::NO_MAGIC_IN_IT),
        // A rare's Quicken takes a heart-crystal too (`resolve`).
        (EnchantKind::Quicken, Some(m)) if m.rarity == Rarity::Rare => {
            let full =
                m.affixes.len() >= usize::from(room) || with_room(content, &m.affixes).is_empty();
            full.then_some(FULL)
        }
        (EnchantKind::Ennoble, Some(magic)) if magic.rarity == Rarity::Rare => {
            Some(msg::crafting::RARE_ALREADY)
        }
        (EnchantKind::Recast, Some(magic)) if magic.rarity == Rarity::Rare => {
            Some(msg::crafting::RARE_UNBIND_FIRST)
        }
        (EnchantKind::Quicken, Some(m)) => {
            let full = m.affixes.len() >= 2 || m.affixes.len() >= usize::from(room);
            full.then_some(FULL)
        }
        (EnchantKind::Ennoble, Some(_)) if room < RARE_LEAST => Some(SMALL),
        (EnchantKind::Ennoble, Some(m)) => (m.affixes.len() >= usize::from(room)).then_some(FULL),
        (EnchantKind::Recast | EnchantKind::Unbind, Some(_)) => None,
    }
}

/// Whether `stack` is a crystal (the colours' objects; the rare materials are none).
fn is_crystal(content: &Content, stack: &Stack) -> bool {
    content
        .crystals()
        .is_some_and(|c| c.colour_of_object(stack.object).is_some())
}

/// The first reason `player` cannot work `recipe` now, past the skill: no item it may work, none
/// with room (Quicken's), no crystal.
pub(super) fn lack(content: &Content, player: &Actor, recipe: &RecipeDef) -> Option<RecipeLack> {
    let Some(RecipeUse::Enchant(kind)) = recipe.uses else {
        return None;
    };
    let why: Vec<Option<MessageId>> = (0..player.inventory.len())
        .map(|at| refusal(content, player, at, kind))
        .collect();
    if !why.contains(&None) {
        return Some(
            match why.contains(&Some(FULL)) || why.contains(&Some(SMALL)) {
                true => RecipeLack::Room,
                false => RecipeLack::Nothing,
            },
        );
    }
    let crystals: u32 = (player.inventory.iter())
        .filter(|s| is_crystal(content, s))
        .map(|s| s.count)
        .sum();
    (crystals < u32::from(recipe.crystals)).then_some(RecipeLack::Crystal)
}

/// The wizard's steps of `recipe` as `picks` (in step order, so far) narrow them: the item, a
/// crystal for each it takes, the seals, and Recast's affix kept (`seal::steps`).
pub(super) fn steps(
    content: &Content,
    lore: Lore<'_>,
    player: &Actor,
    recipe: &RecipeDef,
    picks: &[Option<usize>],
) -> Vec<CraftStep> {
    let Some(RecipeUse::Enchant(kind)) = recipe.uses else {
        return Vec::new();
    };
    let option = |at: usize, stack: &Stack, short: String| CraftOption {
        at,
        name: lore.listed(stack),
        short,
        takes: 1,
        each: false,
        enough: true,
    };
    let pack = player.inventory.iter().enumerate();
    let items = (pack.clone())
        .filter(|&(at, _)| refusal(content, player, at, kind).is_none())
        .map(|(at, s)| option(at, s, lore.title(s)))
        .collect::<Vec<_>>();
    let crystals = pack
        .filter(|(_, s)| is_crystal(content, s))
        .map(|(at, s)| option(at, s, lore.title(s)))
        .collect::<Vec<_>>();
    let mut steps = vec![CraftStep {
        kind: CraftStepKind::Item,
        label: super::craft_make::step_word("item"),
        optional: false,
        options: items,
    }];
    for n in 0..recipe.crystals {
        // Imbue's crystals are told apart: the first affix is the first crystal's.
        let label = match (recipe.crystals, n) {
            (1, _) => "crystal",
            (_, 0) => "first crystal",
            (_, 1) => "second crystal",
            _ => "third crystal",
        };
        steps.push(CraftStep {
            kind: CraftStepKind::Input,
            label: super::craft_make::step_word(label),
            optional: false,
            options: crystals.clone(),
        });
    }
    let item = (picks.first().copied().flatten())
        .filter(|&at| refusal(content, player, at, kind).is_none())
        .map(|at| {
            let stack = &player.inventory[at];
            let affixes: &[Affix] = stack.magic().map_or(&[], |m| &m.affixes);
            seal::Item {
                def: content.object(stack.object),
                level: roll_level(content, player, kind, stack),
                had: match kind {
                    EnchantKind::Recast => Vec::new(),
                    _ => affixes.to_vec(),
                },
                affixes,
            }
        });
    steps.extend(seal::steps(
        content,
        player,
        kind,
        recipe.crystals,
        picks,
        item,
    ));
    steps
}

/// The steps of `recipe` for `player` as `picks` narrow them: an Enchanting recipe's seals and
/// affix kept follow its picks (`seal::steps`); any other's are [`craft_steps`]'s.
///
/// [`craft_steps`]: crate::world::craft_steps
pub(crate) fn craft_steps_given(
    content: &Content,
    lore: Lore<'_>,
    (campaign, level): (&str, &LevelState),
    player: &Actor,
    recipe: RecipeId,
    picks: &[Option<usize>],
) -> Vec<CraftStep> {
    let def = content.recipe(recipe);
    match def.uses {
        Some(RecipeUse::Enchant(_)) => steps(content, lore, player, def, picks),
        _ => crate::world::craft_steps(content, lore, (campaign, level), player, recipe),
    }
}

/// The item level a work of `kind` on `stack` rolls at (the module docs).
fn roll_level(content: &Content, player: &Actor, kind: EnchantKind, stack: &Stack) -> u8 {
    let own = stack.magic().map_or(0, |m| m.level);
    let reach = reach(content, player);
    match kind {
        EnchantKind::Kindle | EnchantKind::Imbue => reach,
        EnchantKind::Quicken | EnchantKind::Recast | EnchantKind::Ennoble => own.max(reach),
        EnchantKind::Unbind => own,
    }
}

/// The picks checked: the item's position, the crystals' (none for Unbind, the same stack once
/// for each it gives), the item level of the roll, the families each crystal allows (in pick
/// order, the seals' shut out), and the kinds of affix the roll may draw: Kindle's and Ennoble's
/// choice, Quicken's (a rare's: those with room), Recast's in the item's order (less the one
/// kept); empty for Imbue (its split draws them) and Unbind. Then the seals' categories, what
/// else is spent (a crystal for each seal, the heart-crystal, the soul-fetter: positions), and
/// Recast's affix kept (its index among the item's).
struct Resolved {
    item: usize,
    crystals: Vec<usize>,
    level: u8,
    families: Vec<Vec<String>>,
    kinds: Vec<AffixKind>,
    seals: Vec<String>,
    spent: Vec<usize>,
    heart: Option<usize>,
    fetter: Option<usize>,
    kept: Option<usize>,
}

impl Resolved {
    /// The families of the first crystal (the one-crystal works'), or every family (none).
    fn first(&self) -> Option<&[String]> {
        self.families.first().map(Vec::as_slice)
    }

    /// Every position spent, a stack once for each of it: the crystals, then the rest.
    fn all_spent(&self) -> Vec<usize> {
        let mut all = self.crystals.clone();
        all.extend(&self.spent);
        all
    }
}

/// `picks` checked against `player`'s pack for `recipe` (the module docs), as the plan and the
/// start say why not.
fn resolve(
    content: &Content,
    player: &Actor,
    recipe: &RecipeDef,
    picks: &[Option<usize>],
) -> Result<Resolved, Msg> {
    let Some(RecipeUse::Enchant(kind)) = recipe.uses else {
        return Err(msg::crafting::NO_SUCH_RECIPE.into());
    };
    let slots = seal::slots(kind, recipe.crystals);
    let item = match picks.first() {
        Some(Some(item)) => *item,
        _ => return Err(msg::crafting::MUST_CHOOSE_ITEM.into()),
    };
    if picks.len() > slots.len() {
        return Err(msg::crafting::MORE_THAN_THE_WORK_TAKES.into());
    }
    let pick = |i: usize| picks.get(i).copied().flatten();
    if slots.crystals.clone().any(|i| pick(i).is_none()) {
        let count = Arg::Number(i64::from(recipe.crystals));
        return Err(Msg::new(msg::crafting::MUST_CHOOSE_CRYSTALS).role("count", count));
    }
    if let Some(text) = refusal(content, player, item, kind) {
        return Err(text.into());
    }
    let stack = &player.inventory[item];
    let crystals: Vec<usize> = slots.crystals.clone().filter_map(pick).collect();
    let mut families = Vec::new();
    for (n, &at) in crystals.iter().enumerate() {
        let stone =
            (player.inventory.get(at)).ok_or(Msg::from(msg::crafting::CARRY_NO_SUCH_THING))?;
        let colour = (content.crystals())
            .and_then(|c| c.colour_of_object(stone.object))
            .ok_or(Msg::from(msg::crafting::NO_CRYSTAL))?;
        let picked = crystals[..=n].iter().filter(|&&c| c == at).count();
        if picked > stone.count as usize {
            return Err(msg::crafting::NOT_SO_MANY_CRYSTALS.into());
        }
        families.push(colour.families.clone());
    }
    let level = roll_level(content, player, kind, stack);
    let def = content.object(stack.object);
    let rolled: &[Affix] = stack.magic().map_or(&[], |m| &m.affixes);
    let rare = stack.magic().is_some_and(|m| m.rarity == Rarity::Rare);
    let rares = content.crystals().map(|c| (c.rare.heart, c.rare.fetter));
    let heart = match (kind, rare) {
        (EnchantKind::Quicken, true) => Some(
            (rares.and_then(|(heart, _)| seal::carried(player, heart)))
                .ok_or(Msg::from(msg::crafting::HEART_CRYSTAL_NEEDED))?,
        ),
        _ => None,
    };
    let kept = slots.affix.and_then(pick);
    if kept.is_some_and(|k| k >= rolled.len()) {
        return Err(msg::crafting::NO_SUCH_MAGIC.into());
    }
    let fetter = match kept {
        Some(_) => Some(
            (rares.and_then(|(_, fetter)| seal::carried(player, fetter)))
                .ok_or(Msg::from(msg::crafting::NO_SOUL_FETTER))?,
        ),
        None => None,
    };
    // What the item keeps through the work: Recast's kept affix alone, the rest all it has.
    let had: Vec<Affix> = match kind {
        EnchantKind::Recast => kept.map(|k| rolled[k].clone()).into_iter().collect(),
        _ => rolled.to_vec(),
    };
    let seals: Vec<usize> = slots.seals.clone().filter_map(pick).collect();
    let sealed = seal::check(content, player, (def, level), &had, &crystals, &seals)?;
    for family in &mut families {
        family.retain(|c| !sealed.categories.contains(c));
    }
    let first = families.first().map(Vec::as_slice);
    let can = |k: AffixKind, rolled: &[Affix], families: Option<&[String]>| {
        rolls_within(content, def, level, k, rolled, families)
    };
    let both = [AffixKind::Prefix, AffixKind::Suffix];
    let kinds: Vec<AffixKind> = match kind {
        EnchantKind::Kindle => both.into_iter().filter(|&k| can(k, &[], first)).collect(),
        EnchantKind::Quicken if rare => (with_room(content, rolled).into_iter())
            .filter(|&k| can(k, rolled, first))
            .collect(),
        EnchantKind::Quicken => (lacking(content, rolled).into_iter())
            .filter(|&k| can(k, rolled, first))
            .collect(),
        EnchantKind::Ennoble => (with_room(content, rolled).into_iter())
            .filter(|&k| can(k, rolled, first))
            .collect(),
        // Each kind the item has, again (less the one kept): a magic item holds one affix of
        // each kind, so no two of them can crowd each other's category out.
        EnchantKind::Recast => {
            let others: Vec<Affix> = (rolled.iter().enumerate())
                .filter(|&(i, _)| Some(i) != kept)
                .map(|(_, a)| a.clone())
                .collect();
            let kinds = kinds_of(content, &others);
            if kinds.is_empty() {
                return Err(msg::crafting::NOTHING_LEFT_TO_RECAST.into());
            }
            if !kinds.iter().all(|&k| can(k, &had, first)) {
                return Err(NOTHING.into());
            }
            kinds
        }
        EnchantKind::Imbue => {
            let rolls = |f: &Vec<String>| both.into_iter().any(|k| can(k, &[], Some(f)));
            if !families.iter().all(rolls) {
                return Err(NOTHING.into());
            }
            Vec::new()
        }
        EnchantKind::Unbind => Vec::new(),
    };
    let drawn = !matches!(kind, EnchantKind::Imbue | EnchantKind::Unbind);
    if drawn && kinds.is_empty() {
        return Err(NOTHING.into());
    }
    let mut spent = sealed.crystals;
    spent.extend(heart);
    spent.extend(fetter);
    Ok(Resolved {
        item,
        crystals,
        level,
        families,
        kinds,
        seals: sealed.categories,
        spent,
        heart,
        fetter,
        kept,
    })
}

/// How long work of recipe `def` with `seals` takes before Quick hands: its own time and each
/// seal's (`data/rules/enchanting.toml` `seal_seconds`).
fn work_seconds(content: &Content, def: &RecipeDef, seals: usize) -> u32 {
    let each = content.enchanting().map_or(0, |r| r.seal_seconds);
    def.seconds + each * seals as u32
}

/// The kinds of `rolled`'s affixes, in their order.
fn kinds_of(content: &Content, rolled: &[Affix]) -> Vec<AffixKind> {
    (rolled.iter())
        .filter_map(|a| content.affixes().get(&a.id).map(|d| d.kind))
        .collect()
}

/// The kind of affix a magic item with `rolled` lacks: a suffix beside its prefix, a prefix
/// beside its suffix.
fn lacking(content: &Content, rolled: &[Affix]) -> Option<AffixKind> {
    let kinds = kinds_of(content, rolled);
    match (
        kinds.contains(&AffixKind::Prefix),
        kinds.contains(&AffixKind::Suffix),
    ) {
        (true, false) => Some(AffixKind::Suffix),
        (false, true) => Some(AffixKind::Prefix),
        _ => None,
    }
}

/// The kinds a rare with `rolled` has room for: those below `rare.most_per_kind`.
fn with_room(content: &Content, rolled: &[Affix]) -> Vec<AffixKind> {
    let kinds = kinds_of(content, rolled);
    let most = usize::from(content.affixes().most_per_kind);
    [AffixKind::Prefix, AffixKind::Suffix]
        .into_iter()
        .filter(|k| kinds.iter().filter(|&x| x == k).count() < most)
        .collect()
}

/// `affix`, of `kind`, put among `affixes` with prefixes before suffixes: a prefix after the
/// last prefix, a suffix at the end.
fn place(content: &Content, affixes: &mut Vec<Affix>, affix: Affix, kind: AffixKind) {
    match kind {
        AffixKind::Prefix => {
            let at = (kinds_of(content, affixes).iter())
                .filter(|&&k| k == AffixKind::Prefix)
                .count();
            affixes.insert(at.min(affixes.len()), affix);
        }
        AffixKind::Suffix => affixes.push(affix),
    }
}

/// `player`'s reach: the item level their Enchanting rolls at, 1 to 40.
fn reach(content: &Content, player: &Actor) -> u8 {
    let skill = content.enchanting().map(|r| r.skill);
    let value = skill.map_or(1, |s| {
        player.skill_effect_of(content, s, Effect::EnchantLevel)
    });
    u8::try_from(value.clamp(1, MAX_ENCHANT_LEVEL)).unwrap_or(1)
}

/// `stack` named as the work speaks of it, said `{item:the}` ("the long sword", "the arrows"):
/// one by its title (a known rare by its name, "the Grim Bite"), several by what they are
/// called as made.
fn item_phrase(lore: Lore<'_>, stack: &Stack) -> Phrase {
    match stack.count {
        1 => lore.title_phrase(stack),
        n => lore.names_phrase(stack).count(n),
    }
}

/// What the work `resolved` uses, in words, in order (the order of the crystals matters to
/// Imbue): "a red crystal", "a red crystal, a red crystal, and a blue crystal", then the seals'
/// crystals, the heart-crystal, the soul-fetter with what it keeps, and what the seals shut out:
/// "a red crystal and one more red crystal, sealing out fire" (`crafting.plan_uses`,
/// `plan_uses_sealing`, `plan_sealing`; the families the crystals table's words, `word:` phrases);
/// `None` for nothing (Unbind).
fn uses_words(
    content: &Content,
    lore: Lore<'_>,
    player: &Actor,
    resolved: &Resolved,
) -> Option<Msg> {
    let pack = &player.inventory;
    let single = |at: usize| counted_msg(lore.phrase(&pack[at].single()));
    let mut words: Vec<Msg> = resolved.crystals.iter().map(|&at| single(at)).collect();
    let mut more: Vec<(usize, u32)> = Vec::new();
    for &at in &resolved.spent {
        if Some(at) == resolved.heart || Some(at) == resolved.fetter {
            continue;
        }
        match more.iter_mut().find(|(a, _)| *a == at) {
            Some(seen) => seen.1 += 1,
            None => more.push((at, 1)),
        }
    }
    for (at, n) in more {
        let what = match n {
            1 => lore.title_phrase(&pack[at].single()),
            _ => lore.names_phrase(&pack[at]),
        };
        let more = Msg::new(msg::crafting::PLAN_MORE).role("n", i64::from(n));
        words.push(more.role("what", what));
    }
    if let Some(at) = resolved.heart {
        words.push(single(at));
    }
    if let (Some(at), Some(k)) = (resolved.fetter, resolved.kept) {
        let item = &pack[resolved.item];
        let affix = (item.magic().and_then(|m| m.affixes.get(k)))
            .filter(|a| content.affixes().get(&a.id).is_some())
            .map_or(Arg::empty(), |a| {
                Phrase::id(format!("affix:{}", a.id)).into()
            });
        let keeping = Msg::new(msg::crafting::PLAN_KEEPING)
            .role("what", lore.phrase(&pack[at].single()))
            .role("affix", affix);
        words.push(keeping);
    }
    if resolved.seals.is_empty() {
        return uses_msg(words);
    }
    let shut = seal::words(content, &resolved.seals);
    Some(match words.is_empty() {
        true => Msg::new(msg::crafting::PLAN_SEALING).role("shut", shut),
        false => (Msg::new(msg::crafting::PLAN_USES_SEALING).role("items", list(words)))
            .role("shut", shut),
    })
}

/// What working `recipe` with `picks` would do and use, in words (the dialog's), or why not.
pub(super) fn plan(
    content: &Content,
    lore: Lore<'_>,
    player: &Actor,
    recipe: &RecipeDef,
    picks: &[Option<usize>],
) -> Result<CraftPlan, Msg> {
    let resolved = resolve(content, player, recipe, picks)?;
    let seconds = work_seconds(content, recipe, resolved.seals.len());
    let item = item_phrase(lore, &player.inventory[resolved.item]);
    Ok(CraftPlan {
        verb: own_verb(content, recipe),
        name: the_msg(item),
        uses: uses_words(content, lore, player, &resolved),
        station: None,
        time: about(super::mastery::craft_seconds(content, player, seconds)),
    })
}

/// Enchanting's rules (`data/rules/enchanting.toml`), which the loader requires with any
/// enchanting recipe.
fn rules(content: &Content) -> &EnchantingRules {
    (content.enchanting()).expect("the loader requires data/rules/enchanting.toml to enchant")
}

/// An enchanting under way: the recipe and the picks (in step order).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::world) struct Enchanting {
    recipe: RecipeId,
    picks: [Option<usize>; MAX_PICKS],
    len: u8,
}

impl Job for Enchanting {
    fn on(&self, content: &Content) -> Vec<Option<usize>> {
        self.in_pack(content)
    }

    /// The seals and the kept affix, no pack positions, stay as they were.
    fn found(&mut self, now: &[Option<usize>]) {
        for (pick, at) in self.picks.iter_mut().zip(now) {
            *pick = at.or(*pick);
        }
    }

    fn stat(&self, w: &World) -> Option<Stat> {
        w.content.enchanting().map(|r| r.stat)
    }

    fn done(&self, w: &mut World, _: &mut Vec<Event>) {
        w.enchanted(*self);
    }
}

impl Enchanting {
    fn picks(self) -> Vec<Option<usize>> {
        self.picks[..usize::from(self.len)].to_vec()
    }

    /// The picks that are pack positions, the item's and the crystals' (`None` for the rest:
    /// the seals and the kept affix are indices of their own).
    fn in_pack(self, content: &Content) -> Vec<Option<usize>> {
        let def = content.recipe(self.recipe);
        let end = match def.uses {
            Some(RecipeUse::Enchant(kind)) => seal::slots(kind, def.crystals).crystals.end,
            _ => 1,
        };
        (self.picks().into_iter().enumerate())
            .map(|(i, pick)| pick.filter(|_| i < end))
            .collect()
    }
}

impl World {
    /// The player begins to work Enchanting recipe `id` with `picks`; refused, taking no time
    /// (module docs).
    pub(super) fn start_enchant(&mut self, id: RecipeId, picks: &[Option<usize>]) -> Spent {
        let content = self.content.clone();
        let def = content.recipe(id);
        let me = self.state.player();
        if me.skills.value(def.skill).unwrap_or(0) < def.from {
            self.say(msg::crafting::BEYOND_YOUR_SKILL);
            return Spent::Nothing;
        }
        let resolved = match resolve(&content, me, def, picks) {
            Ok(resolved) => resolved,
            Err(text) => {
                self.say(text);
                return Spent::Nothing;
            }
        };
        let item = resolved.item;
        if self
            .quest_objects()
            .contains(&self.state.player().inventory[item].object)
        {
            self.say(msg::crafting::WILL_NOT_TAKE_YOUR_WILL);
            return Spent::Nothing;
        }
        if !self.may_loose(item) || !resolved.all_spent().iter().all(|&c| self.may_loose(c)) {
            return Spent::Nothing;
        }
        let thing = item_phrase(self.lore(), &self.state.player().inventory[item]);
        self.say(Msg::new(msg::crafting::TAKE_IN_LAP).role("item", thing));
        let mut held = [None; MAX_PICKS];
        held[..picks.len()].copy_from_slice(picks);
        let seconds = work_seconds(&content, def, resolved.seals.len());
        let work = Enchanting {
            recipe: id,
            picks: held,
            len: picks.len() as u8,
        };
        self.craft_work(Task::Enchant(work), seconds)
    }

    /// The enchanting of `work` is done: the check, what comes of it, the mark.
    fn enchanted(&mut self, work: Enchanting) {
        let content = self.content.clone();
        let def = content.recipe(work.recipe);
        let picks = work.picks();
        let Ok(resolved) = resolve(&content, self.state.player(), def, &picks) else {
            self.say(msg::crafting::NOTHING_LEFT_TO_WORK_ON);
            return;
        };
        let Some(RecipeUse::Enchant(kind)) = def.uses else {
            return;
        };
        // The work is rolled first: the check is against the tiers it rolled (the module docs).
        let before = self.state.player().inventory[resolved.item].clone();
        let made = self.worked(&content, kind, before.clone(), &resolved);
        let tier_level = rolled_level(&content, kind, &before, &made, resolved.kept);
        let modifier = self.craft_check(rules(&content).stat, def.skill);
        let against = enchant_difficulty(&content, def, tier_level);
        let natural = combat::roll_natural(&mut draw!(self, "enchant/check/player"));
        let warps_by = rules(&content).warps_by;
        let band = enchant_band(crate::check::margin(natural, modifier, against), warps_by);
        self.enchant_out(def, &resolved, band, made);
        if self.trains(Use::Craft) {
            self.train_skill(Use::Craft, def.skill);
        }
    }

    /// What band `band` makes of the work `resolved` of recipe `def`, which rolled `made`: the
    /// item made so, or left, or warped; the crystals spent either way.
    fn enchant_out(
        &mut self,
        def: &RecipeDef,
        resolved: &Resolved,
        band: EnchantBand,
        made: Stack,
    ) {
        let Some(RecipeUse::Enchant(kind)) = def.uses else {
            return;
        };
        let content = self.content.clone();
        let at = resolved.item;
        let thing = item_phrase(self.lore(), &self.state.player().inventory[at]);
        let stone = (resolved.crystals.first())
            .map(|&c| self.lore().title_phrase(&self.state.player().inventory[c]));
        let gone_dark = resolved.crystals.len() + resolved.seals.len();
        let dark =
            Msg::new(msg::crafting::CRYSTALS_GO_DARK).role("count", Arg::Number(gone_dark as i64));
        let mut crystals = resolved.all_spent();
        // What the fetter keeps, by name, before the work changes the item.
        let kept = (resolved.kept)
            .and_then(|k| self.state.player().inventory[at].magic()?.affixes.get(k))
            .and_then(|a| content.affixes().get(&a.id))
            .map(|d| Phrase::id(format!("affix:{}", d.id)));
        match band {
            EnchantBand::Made => {
                if let Some(kept) = kept {
                    self.say(Msg::new(msg::crafting::FETTER_HOLDS).role("affix", kept));
                }
                let name = self.lore().phrase(&made);
                let title = (made.magic())
                    .and_then(|m| Some(name::name_phrase(m.name.as_deref()?, m.unique.is_some())))
                    .unwrap_or_else(|| name.clone());
                self.player_mut()
                    .edit(&content)
                    .inventory
                    .change(at, &content, |s| *s = made);
                let text = match (kind, stone) {
                    (EnchantKind::Unbind, _) | (_, None) => Msg::new(msg::crafting::MAGIC_GOES_OUT)
                        .role("item", thing)
                        .role("what", name),
                    (EnchantKind::Imbue, _) => Msg::new(msg::crafting::IMBUE_WAKES)
                        .role("item", thing)
                        .role("count", Arg::Number(crystals.len() as i64))
                        .role("title", title),
                    (EnchantKind::Ennoble, Some(stone)) => Msg::new(msg::crafting::ENNOBLE_WAKES)
                        .role("item", thing)
                        .role("stone", stone)
                        .role("title", title),
                    (EnchantKind::Quicken, Some(stone)) if resolved.heart.is_some() => {
                        Msg::new(msg::crafting::QUICKEN_HEART)
                            .role("item", thing)
                            .role("stone", stone)
                    }
                    (_, Some(stone)) => Msg::new(msg::crafting::ENCHANTED_NOW)
                        .role("item", thing)
                        .role("stone", stone)
                        .role("what", name),
                };
                self.say(text);
            }
            EnchantBand::Failed => match kind {
                EnchantKind::Unbind => {
                    self.say(Msg::new(msg::crafting::CLINGS_TO_MAGIC).role("item", thing))
                }
                _ => {
                    self.say(dark);
                    self.rare_lost(resolved);
                }
            },
            EnchantBand::Warped => {
                if stone.is_some() {
                    self.say(dark);
                    self.rare_lost(resolved);
                }
                // One of a stack (of arrows) warps, set apart at the end of the pack, after
                // every crystal's position (#1487).
                let at = self.set_apart(at);
                let thing = item_phrase(self.lore(), &self.state.player().inventory[at]);
                match self.harm_item(at, ItemHarm::Enchant) {
                    Harmed::Withstood => self.say(WITHSTOOD),
                    Harmed::Damaged => self.say(Msg::new(msg::crafting::WARPS).role("item", thing)),
                    Harmed::Destroyed => {
                        self.say(Msg::new(msg::crafting::WARPS_APART).role("item", thing));
                        for c in &mut crystals {
                            if *c > at {
                                *c -= 1;
                            }
                        }
                    }
                }
            }
        }
        self.spend_crystals(&crystals);
    }

    /// The heart-crystal or the soul-fetter of a work that did not take, said gone.
    fn rare_lost(&mut self, resolved: &Resolved) {
        if resolved.heart.is_some() {
            self.say(msg::crafting::HEART_GOES_DARK);
        }
        if resolved.fetter.is_some() {
            self.say(msg::crafting::FETTER_CRUMBLES);
        }
    }

    /// One crystal from the stack at each of `crystals` (a stack named twice gives two); a stack
    /// given whole is taken out of the pack.
    fn spend_crystals(&mut self, crystals: &[usize]) {
        let mut sorted = crystals.to_vec();
        sorted.sort_unstable();
        let mut gone = Vec::new();
        let content = self.content.clone();
        let mut player = self.player_mut().edit(&content);
        let pack = &mut player.inventory;
        for (n, &at) in sorted.iter().enumerate() {
            if n > 0 && sorted[n - 1] == at {
                continue;
            }
            let times = sorted.iter().filter(|&&c| c == at).count() as u32;
            match pack.get(at) {
                Some(stack) if stack.count > times => {
                    pack.change(at, &content, |s| s.count -= times)
                }
                Some(_) => gone.push(at),
                None => {}
            }
        }
        drop(player);
        crate::world::fixtures::outcome::remove_stacks(self.player_mut(), &gone, &content);
    }

    /// `stack` after kind `kind`'s work, made (the draws in the module docs' order).
    fn worked(
        &mut self,
        content: &Content,
        kind: EnchantKind,
        mut stack: Stack,
        resolved: &Resolved,
    ) -> Stack {
        let def = content.object(stack.object);
        let families = resolved.first();
        let level = resolved.level;
        let room = capacity(&stack, content);
        let mut rng = draw!(self, "enchant/affixes/player");
        let rng = &mut rng;
        let fresh =
            |affixes: Vec<Affix>, rarity: Rarity, name: Option<crate::ident::Ident>| Magic {
                rarity,
                level,
                affixes,
                name,
                identified: true,
                carried: 0,
                curse_known: false,
                unique: None,
            };
        match kind {
            EnchantKind::Unbind => stack.set_magic(None),
            EnchantKind::Kindle => {
                let [prefix, suffix, _] = content.affixes().magic_affixes;
                let shapes: Vec<(AffixKind, u32)> =
                    [(AffixKind::Prefix, prefix), (AffixKind::Suffix, suffix)]
                        .into_iter()
                        .filter(|(k, _)| resolved.kinds.contains(k))
                        .collect();
                let affix = pick_weighted(rng, &shapes)
                    .copied()
                    .and_then(|k| roll_affix_within(content, rng, def, level, k, &[], families));
                if let Some(affix) = affix {
                    stack.set_magic(Some(fresh(vec![affix], Rarity::Magic, None)));
                }
            }
            EnchantKind::Quicken | EnchantKind::Ennoble => {
                let Some(mut magic) = stack.magic().cloned() else {
                    return stack;
                };
                // Ennoble and a rare's Quicken draw evenly among the kinds with room.
                let evenly = kind == EnchantKind::Ennoble || magic.rarity == Rarity::Rare;
                let drawn = match (evenly, resolved.kinds.as_slice()) {
                    (_, []) => return stack,
                    (true, kinds) => kinds[rng.index(kinds.len())],
                    (false, kinds) => kinds[0],
                };
                let rolled = &magic.affixes;
                let Some(affix) =
                    roll_affix_within(content, rng, def, level, drawn, rolled, families)
                else {
                    return stack;
                };
                place(content, &mut magic.affixes, affix, drawn);
                if kind == EnchantKind::Ennoble {
                    magic.rarity = Rarity::Rare;
                    magic.name = Some(rare_name(content, rng, def));
                }
                magic.level = level;
                magic.identified = true;
                stack.set_magic(Some(magic));
            }
            EnchantKind::Recast => {
                let Some(mut magic) = stack.magic().cloned() else {
                    return stack;
                };
                // The kept affix stays; the rest roll anew, each placed by its kind.
                let kept: Vec<Affix> = (resolved.kept)
                    .and_then(|k| magic.affixes.get(k).cloned())
                    .into_iter()
                    .collect();
                let mut rolled = kept.clone();
                for &k in &resolved.kinds {
                    if let Some(affix) =
                        roll_affix_within(content, rng, def, level, k, &rolled, families)
                    {
                        place(content, &mut rolled, affix, k);
                    }
                }
                if rolled.len() == kept.len() {
                    return stack;
                }
                magic.affixes = rolled;
                magic.level = level;
                magic.identified = true;
                stack.set_magic(Some(magic));
            }
            EnchantKind::Imbue => {
                let rolled = imbued(content, rng, (def, level, room), &resolved.families);
                if rolled.is_empty() {
                    return stack;
                }
                let name = rare_name(content, rng, def);
                stack.set_magic(Some(fresh(rolled, Rarity::Rare, Some(name))));
            }
        }
        stack
    }
}

/// Imbue's affixes for `def` at `level` with capacity `room`, from crystals of `families` in
/// pick order (the module docs): the count (held to the capacity), the split, then each affix,
/// prefixes before suffixes.
fn imbued(
    content: &Content,
    rng: &mut Rng,
    (def, level, room): (&ObjectDef, u8, u8),
    families: &[Vec<String>],
) -> Vec<Affix> {
    let counts = &content.affixes().rare_counts;
    let count = pick_weighted(rng, counts).copied().unwrap_or(RARE_LEAST);
    let count = count.min(room).max(1);
    let (prefixes, suffixes) = rare_split(content, rng, i32::from(count));
    let mut left = [prefixes, suffixes];
    let mut every: Vec<String> = Vec::new();
    for family in families.iter().flatten() {
        if !every.contains(family) {
            every.push(family.clone());
        }
    }
    let slot = |k: AffixKind| usize::from(k == AffixKind::Suffix);
    let mut rolled: Vec<Affix> = Vec::new();
    for n in 0..usize::from(count) {
        let these = families.get(n).unwrap_or(&every);
        let order = match left[0] > 0 {
            true => [AffixKind::Prefix, AffixKind::Suffix],
            false => [AffixKind::Suffix, AffixKind::Prefix],
        };
        let fits = |k: &AffixKind| {
            left[slot(*k)] > 0 && rolls_within(content, def, level, *k, &rolled, Some(these))
        };
        let Some(k) = order.into_iter().find(fits) else {
            continue;
        };
        if let Some(affix) = roll_affix_within(content, rng, def, level, k, &rolled, Some(these)) {
            place(content, &mut rolled, affix, k);
            left[slot(k)] -= 1;
        }
    }
    rolled
}

/// The difficulty of recipe `def`'s check when the work rolled tiers found from item level
/// `tier_level` at the highest (the module docs): its `difficulty` + `tier_level` ÷
/// `data/rules/enchanting.toml`'s `level_step`.
pub fn enchant_difficulty(content: &Content, def: &RecipeDef, tier_level: u8) -> i32 {
    def.difficulty + i32::from(tier_level / rules(content).level_step)
}

/// The item level of the highest tier work of `kind` rolled, turning `before` into `after`
/// (0 when it rolled nothing): the level its tier is found from (`data/affixes/`). Kindle's
/// and Imbue's every affix, Quicken's and Ennoble's new one, Recast's every one but the affix
/// kept (`kept`, its index on `before`); Unbind's, which rolls nothing, the highest of the
/// affixes it takes off.
fn rolled_level(
    content: &Content,
    kind: EnchantKind,
    before: &Stack,
    after: &Stack,
    kept: Option<usize>,
) -> u8 {
    let level = |a: &Affix| {
        (content.affixes().get(&a.id))
            .and_then(|d| d.tier(a.tier))
            .map_or(0, |t| t.level)
    };
    let old: &[Affix] = before.magic().map_or(&[], |m| &m.affixes);
    let new: &[Affix] = after.magic().map_or(&[], |m| &m.affixes);
    let mut through: Vec<&Affix> = match kind {
        EnchantKind::Unbind => return old.iter().map(level).max().unwrap_or(0),
        EnchantKind::Kindle | EnchantKind::Imbue => Vec::new(),
        EnchantKind::Quicken | EnchantKind::Ennoble => old.iter().collect(),
        EnchantKind::Recast => kept.and_then(|k| old.get(k)).into_iter().collect(),
    };
    (new.iter())
        .filter(|a| match through.iter().position(|t| t == a) {
            Some(i) => {
                through.remove(i);
                false
            }
            None => true,
        })
        .map(level)
        .max()
        .unwrap_or(0)
}

/// What band `band` makes of working recipe `recipe` with `picks` (the check skipped; the
/// work rolled as a made check rolls it).
#[cfg(test)]
pub(super) fn enchant_out_for_test(
    w: &mut World,
    recipe: &str,
    picks: &[Option<usize>],
    band: EnchantBand,
) {
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id(recipe).expect("recipe"));
    let resolved = resolve(&content, w.state.player(), def, picks).expect("the picks hold");
    let Some(RecipeUse::Enchant(kind)) = def.uses else {
        return;
    };
    let before = w.state.player().inventory[resolved.item].clone();
    let made = w.worked(&content, kind, before, &resolved);
    w.enchant_out(def, &resolved, band, made);
}

/// The item level of the highest tier the work of recipe `recipe` with `picks` rolls (tests):
/// rolls it from the stream as the work's end would, and reads [`rolled_level`].
#[cfg(test)]
pub(super) fn rolled_level_for_test(w: &mut World, recipe: &str, picks: &[Option<usize>]) -> u8 {
    let content = w.content.clone();
    let def = content.recipe(content.recipes().id(recipe).expect("recipe"));
    let resolved = resolve(&content, w.state.player(), def, picks).expect("the picks hold");
    let Some(RecipeUse::Enchant(kind)) = def.uses else {
        return 0;
    };
    let before = w.state.player().inventory[resolved.item].clone();
    let made = w.worked(&content, kind, before.clone(), &resolved);
    rolled_level(&content, kind, &before, &made, resolved.kept)
}

/// The object a crystal of colour `id` is (tests).
#[cfg(test)]
pub(super) fn crystal_object(content: &Content, id: &str) -> crate::content::ObjectId {
    content
        .crystals()
        .and_then(|c| c.colour(id))
        .expect("colour")
        .object
}
