//! Tempting hoards (`docs/dev/special-rooms.md`): a generated floor's
//! special room whose effect has a `hoard` gets its items on the floor: `hoard.items` of them at
//! the floor's item level + `hoard.loot_level`, with the finder's talents (finds of the hoard
//! row), and apart from them its `hoard.purse` (the purse table's `hoard` row: its coins and
//! loose gems), each on a cell of the room's plain floor drawn anew (no stairs, light, or trap).
//! Lifting them is what seals the room (`world/fixtures/hoard.rs`).
//!
//! Each hoard draws one fork of the level's loot stream ([`super::Loot`], `loot/<level id>`,
//! [`crate::rng::Rng::fork`]), going on after its dens' hoards (`den.rs`) and before the special
//! rooms' own loot (`room_loot.rs`), so the rest of the level is the same with or without a
//! hoard; its items, coins, and gems each draw from the fork's own generator. A rare one may be
//! a unique of the drop pool, none the level has laid already.

use super::{Loot, Palette, Visit};
use crate::content::{Content, LevelTemplate};
use crate::geom::Pos;
use crate::magic::loot::{self, Finder, Origin, Spec};
use crate::object::add_to_pile;
use crate::rng::Fork;
use crate::wealth::{self, PurseSpec, Source};
use std::collections::BTreeSet;

/// Lays the items of every tempting hoard of generated level `template` (see the module docs):
/// `danger` its danger, `visit` whom it is made for (the finder's talents), `loot` the level's
/// loot as laid so far.
pub(super) fn fill(
    template: &mut LevelTemplate,
    content: &Content,
    (pal, danger): (Palette, u8),
    (visit, loot): (&Visit, &mut Loot),
) {
    let hoards: Vec<(usize, u8, u8, Option<wealth::Purse>)> = (template.rooms.iter().enumerate())
        .filter_map(|(i, r)| {
            let h = content.room_effect(r.effect).hoard?;
            Some((i, h.items, h.loot_level, h.purse))
        })
        .collect();
    if danger == 0 || hoards.is_empty() {
        return;
    }
    let Loot { rng, taken } = loot;
    for (i, items, loot_level, purse) in hoards {
        let floor = floor(template, pal, i);
        if floor.is_empty() {
            continue;
        }
        let level = template.item_level.saturating_add(loot_level);
        let spec = Spec::new(Origin::Hoard, level).count(u32::from(items));
        let purse = PurseSpec::of(content, Source::Hoard, level, purse.as_ref());
        let fork = rng.fork();
        lay(
            template,
            content,
            (&visit.finder, taken),
            (fork, &floor),
            Some(&spec),
            &purse,
        );
    }
}

/// The cells of room `i` of `template` a hoard or a special room's loot lies on: its plain floor
/// but a staircase's, a light's, or a trap's cell.
pub(super) fn floor(template: &LevelTemplate, pal: Palette, i: usize) -> Vec<Pos> {
    (template.rooms[i].cells().into_iter())
        .filter(|&p| template.terrain.get(p) == Some(&pal.floor))
        .filter(|&p| !template.stairs.iter().any(|s| s.pos == p))
        .filter(|&p| !template.lights.contains_key(&p))
        .filter(|p| !template.traps.contains_key(p))
        .collect()
}

/// Lays a hoard from `fork` over `floor`, each piece on a cell drawn anew: `spec`'s items when
/// given (from the fork's items generator), then `purse`'s coins and gems; `finder` finds them,
/// and `taken` are the uniques the level may not lay again.
pub(super) fn lay(
    template: &mut LevelTemplate,
    content: &Content,
    (finder, taken): (&Finder, &mut BTreeSet<String>),
    (fork, floor): (Fork, &[Pos]),
    spec: Option<&Spec>,
    purse: &PurseSpec,
) {
    if let Some(spec) = spec {
        let items = &mut fork.items();
        for _ in 0..loot::count(content, spec, finder, items) {
            let p = floor[items.index(floor.len())];
            if let Some(stack) = loot::find(content, spec, finder, taken, items) {
                add_to_pile(template.objects.entry(p).or_default(), &[stack], content);
            }
        }
    }
    let laid = wealth::purse_placed(content, purse, finder, fork, |rng| {
        Some(floor[rng.index(floor.len())])
    });
    for (p, stack) in laid {
        add_to_pile(template.objects.entry(p).or_default(), &[stack], content);
    }
}
