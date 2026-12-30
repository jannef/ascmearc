//! Working on an item already made, the rules every such work shares: which items take it, and
//! what it rolls. Pure: the scrolls (`world/magic/rework.rs`) and enchanting
//! (`world/crafting/enchant.rs`) apply them.
//!
//! - **Temper**: one improvement, or the damage mended ([`super::worked::improvable`]).
//! - **Kindle**: a plain item made magic with one affix, a prefix or a suffix by `[magic]`'s
//!   weights among the kinds that can roll.
//! - **Recast**: a magic item's affixes rolled anew, as many and of the same kinds.
//! - **Ennoble**: a magic item made rare: its affixes stay, and a rare's count is drawn and those
//!   it lacks rolled, the kind of each drawn evenly among those with room; and a name.
//! - **Quicken**: one affix more, where the item's rarity has room: of the kind a magic item of
//!   one affix lacks, or of either a rare has room for, evenly.
//! - **Heighten**: one affix of the item, drawn evenly among those that are no curse and not at
//!   their last tier, goes up one tier, whatever the item level and past the highest tier a roll
//!   gives ([`heightened`]).
//!
//! All but Temper ask for a base item, its magic known, and never a unique. None rolls a curse,
//! and its magic is known after; the item takes the level it was rolled at ([`rolled`]).

use super::loot::{pick_weighted, rare_count, rare_name, roll_affix_within, rolls_within};
use super::{Affix, Magic, worked};
use crate::content::{AffixKind, Content, Rarity};
use crate::ident::Ident;
use crate::lang::MessageId;
use crate::msg;
use crate::object::Stack;
use crate::rng::Rng;

/// A work that rolls magic on an item (the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagicWork {
    Kindle,
    Recast,
    Ennoble,
    Quicken,
}

/// A work on an item already made (the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rework {
    Temper,
    Magic(MagicWork),
    Heighten,
}

/// What a roll is held to.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Within<'a> {
    /// The item level it rolls at.
    pub level: u8,
    /// The affix categories it draws among (a crystal's colour); `None`: every one.
    pub families: Option<&'a [String]>,
    /// The affix Recast leaves as it is, by its index on the item.
    pub kept: Option<usize>,
}

impl Within<'_> {
    /// At item level `level`, and nothing else.
    pub(crate) const fn level(level: u8) -> Self {
        Within {
            level,
            families: None,
            kept: None,
        }
    }
}

/// The refusal of an item with no room for one more affix.
pub(crate) const FULL: MessageId = msg::crafting::HOLDS_ALL_IT_CAN;

/// The affixes of `stack`, none for a plain one.
pub(crate) fn affixes(stack: &Stack) -> &[Affix] {
    stack.magic().map_or(&[], |m| &m.affixes)
}

/// Why no magic is worked on `stack` whatever the work, if none is.
pub(crate) fn closed(content: &Content, stack: &Stack) -> Option<MessageId> {
    if content.object(stack.object).kind.is_none() {
        return Some(msg::crafting::NO_MAGIC_BOUND);
    }
    if !stack.is_identified() {
        return Some(msg::crafting::MUST_KNOW_FIRST);
    }
    (stack.is_unique()).then_some(msg::crafting::WILL_NOT_TAKE_YOUR_WILL)
}

/// Why `stack` cannot take `work`, if it cannot.
pub(crate) fn refusal(content: &Content, stack: &Stack, work: MagicWork) -> Option<MessageId> {
    if let Some(why) = closed(content, stack) {
        return Some(why);
    }
    let Some(magic) = stack.magic() else {
        return (work != MagicWork::Kindle).then_some(msg::crafting::NO_MAGIC_IN_IT);
    };
    let rare = magic.rarity == Rarity::Rare;
    match work {
        MagicWork::Kindle => Some(msg::crafting::MAGIC_IN_IT_ALREADY),
        MagicWork::Recast => rare.then_some(msg::crafting::RARE_UNBIND_FIRST),
        MagicWork::Ennoble => rare.then_some(msg::crafting::RARE_ALREADY),
        MagicWork::Quicken => {
            let full = match rare {
                true => with_room(content, &magic.affixes).is_empty(),
                false => lacking(content, &magic.affixes).is_none(),
            };
            full.then_some(FULL)
        }
    }
}

/// Whether `stack` takes `work` at item level `level`, with something to roll there.
pub(crate) fn takes(content: &Content, stack: &Stack, work: Rework, level: u8) -> bool {
    match work {
        Rework::Temper => worked::improvable(content, stack),
        Rework::Magic(work) => {
            refusal(content, stack, work).is_none()
                && !kinds(content, stack, work, Within::level(level)).is_empty()
        }
        Rework::Heighten => !heightenable(content, stack).is_empty(),
    }
}

/// The kinds of affix `work` may roll on `stack`: Recast's are those it does roll, in order.
/// Empty when it has nothing to draw.
pub(crate) fn kinds(
    content: &Content,
    stack: &Stack,
    work: MagicWork,
    within: Within<'_>,
) -> Vec<AffixKind> {
    let def = content.object(stack.object);
    let held = affixes(stack);
    let can = |k: &AffixKind, beside: &[Affix]| {
        rolls_within(content, def, within.level, *k, beside, within.families)
    };
    let rare = stack.rarity() == Rarity::Rare;
    let mut among = match work {
        MagicWork::Kindle => vec![AffixKind::Prefix, AffixKind::Suffix],
        MagicWork::Quicken if !rare => lacking(content, held).into_iter().collect(),
        MagicWork::Quicken | MagicWork::Ennoble => with_room(content, held),
        // A magic item holds one affix of each kind, so no two of them can crowd each other's
        // category out.
        MagicWork::Recast => {
            let (kept, others) = parted(held, within.kept);
            let kinds = kinds_of(content, &others);
            let all = kinds.iter().all(|k| can(k, &kept));
            return if all { kinds } else { Vec::new() };
        }
    };
    among.retain(|k| can(k, held));
    among
}

/// `stack` after `work`, its draws in this order: the count of a rare made of it (Ennoble's),
/// then for each affix its kind where there is a choice, the affix, its tier, and its value, then
/// a rare's name. As it was with nothing to draw ([`kinds`]).
pub(crate) fn rolled(
    rng: &mut Rng,
    content: &Content,
    work: MagicWork,
    mut stack: Stack,
    within: Within<'_>,
) -> Stack {
    let def = content.object(stack.object);
    let count = (work == MagicWork::Ennoble).then(|| rare_count(content, rng));
    let kinds = kinds(content, &stack, work, within);
    let roll = |rng: &mut Rng, k: AffixKind, beside: &[Affix]| {
        roll_affix_within(content, rng, def, within.level, k, beside, within.families)
    };
    let mut magic = (stack.magic().cloned())
        .unwrap_or_else(|| fresh(Rarity::Magic, within.level, Vec::new(), None));
    let drawn = match work {
        MagicWork::Kindle => {
            let [prefix, suffix, _] = content.affixes().magic_affixes;
            let weight = |k: AffixKind| match k {
                AffixKind::Prefix => prefix,
                AffixKind::Suffix => suffix,
            };
            let shapes: Vec<_> = kinds.iter().map(|&k| (k, weight(k))).collect();
            pick_weighted(rng, &shapes).copied().into_iter().collect()
        }
        // The one kind a magic item lacks is no choice.
        MagicWork::Quicken if magic.rarity != Rarity::Rare => kinds,
        MagicWork::Quicken => rng.pick(&kinds).copied().into_iter().collect(),
        MagicWork::Ennoble => Vec::new(),
        MagicWork::Recast => {
            magic.affixes = parted(&magic.affixes, within.kept).0;
            kinds
        }
    };
    let before = magic.affixes.len();
    for k in drawn {
        if let Some(affix) = roll(rng, k, &magic.affixes) {
            place(content, &mut magic.affixes, affix, k);
        }
    }
    while count.is_some_and(|n| magic.affixes.len() < n) {
        let mut open = with_room(content, &magic.affixes);
        let beside = &magic.affixes;
        open.retain(|&k| rolls_within(content, def, within.level, k, beside, within.families));
        let Some(&k) = rng.pick(&open) else { break };
        let Some(affix) = roll(rng, k, beside) else {
            break;
        };
        place(content, &mut magic.affixes, affix, k);
    }
    if magic.affixes.len() == before {
        return stack;
    }
    if work == MagicWork::Ennoble {
        magic.rarity = Rarity::Rare;
        magic.name = Some(rare_name(content, rng, def));
    }
    magic.level = within.level;
    magic.identified = true;
    stack.set_magic(Some(magic));
    stack
}

/// The affixes of `stack` Heighten draws among, by their index on it: none on what takes no work
/// ([`closed`]), else each that is no curse and not at its last tier.
pub(crate) fn heightenable(content: &Content, stack: &Stack) -> Vec<usize> {
    if closed(content, stack).is_some() {
        return Vec::new();
    }
    let climbs = |a: &Affix| {
        (content.affixes().get(&a.id)).is_some_and(|d| !d.cursed && d.tier(a.tier + 1).is_some())
    };
    let held = affixes(stack).iter().enumerate();
    held.filter(|(_, a)| climbs(a)).map(|(i, _)| i).collect()
}

/// `stack` with one of its affixes a tier higher and which it is, by two draws: the affix, evenly
/// among [`heightenable`]'s, and its value in the new tier's range, never below the old one.
/// `None` with none to raise.
pub(crate) fn heightened(
    rng: &mut Rng,
    content: &Content,
    stack: &Stack,
) -> Option<(Stack, usize)> {
    let at = *rng.pick(&heightenable(content, stack))?;
    let mut magic = stack.magic()?.clone();
    let affix = magic.affixes.get_mut(at)?;
    let tier = content.affixes().get(&affix.id)?.tier(affix.tier + 1)?;
    affix.tier += 1;
    affix.value = rng.range(tier.min.max(affix.value.min(tier.max)), tier.max);
    let mut stack = stack.clone();
    stack.set_magic(Some(magic));
    Some((stack, at))
}

/// The item level a work on `stack` rolls at in a place of item level `place`: its own, where that
/// is higher.
pub(crate) fn level_of(stack: &Stack, place: u8) -> u8 {
    stack.magic().map_or(place, |m| m.level.max(place))
}

/// New magic, known.
pub(crate) fn fresh(
    rarity: Rarity,
    level: u8,
    affixes: Vec<Affix>,
    name: Option<Ident>,
) -> Magic {
    Magic {
        rarity,
        level,
        affixes,
        name,
        identified: true,
        carried: 0,
        curse_known: false,
        unique: None,
    }
}

/// `held` parted into the affix at `kept`, if any, and the others.
fn parted(held: &[Affix], kept: Option<usize>) -> (Vec<Affix>, Vec<Affix>) {
    let mut others = held.to_vec();
    let kept = (kept.filter(|&k| k < others.len())).map(|k| others.remove(k));
    (kept.into_iter().collect(), others)
}

/// The kinds of `affixes`, in their order.
pub(crate) fn kinds_of(content: &Content, affixes: &[Affix]) -> Vec<AffixKind> {
    (affixes.iter())
        .filter_map(|a| content.affixes().get(&a.id).map(|d| d.kind))
        .collect()
}

/// The kind of affix a magic item with `held` lacks: a suffix beside its prefix, a prefix
/// beside its suffix.
fn lacking(content: &Content, held: &[Affix]) -> Option<AffixKind> {
    let kinds = kinds_of(content, held);
    match (
        kinds.contains(&AffixKind::Prefix),
        kinds.contains(&AffixKind::Suffix),
    ) {
        (true, false) => Some(AffixKind::Suffix),
        (false, true) => Some(AffixKind::Prefix),
        _ => None,
    }
}

/// The kinds a rare with `held` has room for: those below `rare.most_per_kind`.
fn with_room(content: &Content, held: &[Affix]) -> Vec<AffixKind> {
    let kinds = kinds_of(content, held);
    let most = usize::from(content.affixes().most_per_kind);
    [AffixKind::Prefix, AffixKind::Suffix]
        .into_iter()
        .filter(|k| kinds.iter().filter(|&x| x == k).count() < most)
        .collect()
}

/// `affix`, of `kind`, put among `affixes` with prefixes before suffixes: a prefix after the
/// last prefix, a suffix at the end.
pub(crate) fn place(content: &Content, affixes: &mut Vec<Affix>, affix: Affix, kind: AffixKind) {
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
