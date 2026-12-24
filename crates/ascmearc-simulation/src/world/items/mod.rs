//! Objects, equipment, and magic items (docs/dev/items.md).

pub(in crate::world) mod body_slots;
pub(in crate::world) mod carry;
mod curse;
mod equip;
mod lamp;
pub(in crate::world) mod loot;
mod material_drops;
mod quiver;
mod siphon;
mod stock;
pub(in crate::world) mod untakeable;
pub(in crate::world) mod wish_dev;
mod worn;

use crate::lang::Arg;
use crate::object::Stack;
use crate::scroll_label::Lore;

/// Stacks as a line names them (`{what:counted}`): one stack its phrase, two or three a list of
/// them, more a count of objects ("17 objects"), as [`crate::object::phrase`] says them.
pub(crate) fn stacks_arg(stacks: &[Stack], lore: Lore<'_>) -> Arg {
    match stacks {
        [one] => Arg::Phrase(lore.phrase(one)),
        [_, _] | [_, _, _] => Arg::List(
            (stacks.iter())
                .map(|s| Arg::Phrase(lore.phrase(s)))
                .collect(),
        ),
        _ => {
            let count: u32 = stacks.iter().map(|s| s.count).sum();
            Arg::Phrase(crate::world::combat::fight::word("object").count(count))
        }
    }
}

cfg_if! {
    if #[cfg(test)] {
        mod affix_draught_tests;
        mod affix_effect_tests;
        mod affix_spell_tests;
        mod affix_stamina_tests;
        mod affix_utility_tests;
        mod body_slots_tests;
        mod curse_tests;
        mod drop_pool_tests;
        mod equip_tests;
        mod fyrwit_tests;
        pub(in crate::world) mod gear_tests;
        mod gem_tests;
        pub(in crate::world) mod lamp_tests;
        mod material_draw_tests;
        mod material_drops_tests;
        mod object_tests;
        mod parts_tests;
        mod quiver_tests;
        mod siphon_tests;
        mod untakeable_tests;
        mod wish_dev_tests;
    }
}
