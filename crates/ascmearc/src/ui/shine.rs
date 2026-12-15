//! How shiny the thing in a map cell is (#3419), the fact the painted highlights are drawn from
//! on the GPU (`Console::set_shine`; docs/dev/rendering.md "Painted highlights"): an item's
//! main material's `shine`, a creature's own, or the armour it is seen wearing when that is
//! shinier. Whatever gives off light has none, by one rule: a seen light source's cell (a
//! sconce, a lit lantern, a creature carrying a light) and a glowing terrain or creature (lava,
//! a fire elemental). Perception only.

use ascmearc_core::Pos;
use ascmearc_core::content::{Content, TerrainId};
use ascmearc_core::object::Stack;
use ascmearc_core::perception::{PerceptionView, SeenActor};

/// The slots whose gear shows on a creature's body: what it wears, a shield.
const ARMOUR_SLOTS: [&str; 5] = ["head", "body", "hands", "feet", "off_hand"];

/// The cells of the seen point lights, sorted: what stands there gives off light.
pub(super) fn emitters(view: &PerceptionView<'_>) -> Vec<Pos> {
    let mut cells: Vec<Pos> = view
        .light_sources()
        .iter()
        .filter_map(|s| s.pos())
        .collect();
    cells.sort_unstable();
    cells.dedup();
    cells
}

/// A terrain's shine: none for one that glows.
pub(super) fn of_terrain(content: &Content, terrain: TerrainId) -> f32 {
    let def = content.terrain(terrain);
    if def.glow > 0.0 { 0.0 } else { def.shine }
}

/// An item's shine: its main part's material's.
pub(super) fn of_stack(content: &Content, stack: &Stack) -> f32 {
    (stack.parts(content).first()).map_or(0.0, |p| content.material(p.material).shine)
}

/// A creature's shine: its type's, an animated thing's material's, or the shiniest armour it is
/// seen wearing (the player's own, which the player knows); none for one that gives off light
/// (`emitters`, or a glow).
pub(super) fn of_actor(view: &PerceptionView<'_>, actor: &SeenActor, emitters: &[Pos]) -> f32 {
    let content = view.content();
    let def = content.creature(actor.creature);
    if def.glow > 0.0 || emitters.binary_search(&actor.pos).is_ok() {
        return 0.0;
    }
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
    (worn.chain(own.into_iter().flatten())).fold(def.shine.max(shape), f32::max)
}
