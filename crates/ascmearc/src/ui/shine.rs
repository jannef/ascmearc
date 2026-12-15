//! How shiny the thing in a map cell is (#3419), the fact the painted highlights are drawn from
//! on the GPU (`Console::set_shine`; docs/dev/rendering.md "Painted highlights"): an item's
//! main material's `shine`, a creature's own, or the armour it is seen wearing when that is
//! shinier. Perception only.

use ascmearc_core::content::Content;
use ascmearc_core::object::Stack;
use ascmearc_core::perception::{PerceptionView, SeenActor};

/// The slots whose gear shows on a creature's body: what it wears, a shield.
const ARMOUR_SLOTS: [&str; 5] = ["head", "body", "hands", "feet", "off_hand"];

/// An item's shine: its main part's material's.
pub(super) fn of_stack(content: &Content, stack: &Stack) -> f32 {
    (stack.parts(content).first()).map_or(0.0, |p| content.material(p.material).shine)
}

/// A creature's shine: its type's, an animated thing's material's, or the shiniest armour it is
/// seen wearing (the player's own, which the player knows).
pub(super) fn of_actor(view: &PerceptionView<'_>, actor: &SeenActor) -> f32 {
    let content = view.content();
    let shape = (actor.shape).map_or(0.0, |s| content.material(s.material).shine);
    let armour = |slot: &str| ARMOUR_SLOTS.contains(&slot);
    let worn = (view.gear(actor.id))
        .filter(|g| armour(content.slot(g.slot).id.as_str()))
        .map(|g| of_stack(content, &g.stack));
    let own = (actor.pos == view.viewer()).then(|| {
        let equipped = view.equipment();
        (content.slot_ids())
            .filter(|(_, def)| armour(def.id.as_str()))
            .filter_map(|(slot, _)| view.inventory().get(equipped.get(slot)?))
            .map(|stack| of_stack(content, stack))
            .collect::<Vec<_>>()
    });
    (worn.chain(own.into_iter().flatten()))
        .fold(content.creature(actor.creature).shine.max(shape), f32::max)
}
