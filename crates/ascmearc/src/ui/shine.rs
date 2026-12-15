//! How shiny the thing in a map cell is and how many facets of it catch the light (#3419; each
//! data's `shine` and `facets`), the facts the painted highlights are drawn from on the GPU
//! (`Console::set_shine`, `FreeGlyph::shiny`; docs/dev/rendering.md "Painted highlights"): an
//! item's main material's, a terrain's, a creature's own type's (an animated thing's
//! material's). Whatever gives off light has none, by one rule: a seen light source's cell (a
//! sconce, a lit lantern, a creature carrying a light) and a glowing terrain or creature (lava,
//! a fire elemental). Perception only.

use ascmearc_core::Pos;
use ascmearc_core::content::{Content, TerrainId};
use ascmearc_core::object::Stack;
use ascmearc_core::perception::{PerceptionView, SeenActor};

/// No shine: a matte thing's, and a light's own.
pub(super) const MATTE: (f32, u8) = (0.0, 1);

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

/// A terrain's shine and facets: none for one that glows.
pub(super) fn of_terrain(content: &Content, terrain: TerrainId) -> (f32, u8) {
    let def = content.terrain(terrain);
    if def.glow > 0.0 {
        MATTE
    } else {
        (def.shine, def.facets)
    }
}

/// An item's shine and facets: its main part's material's.
pub(super) fn of_stack(content: &Content, stack: &Stack) -> (f32, u8) {
    (stack.parts(content).first()).map_or(MATTE, |p| {
        let material = content.material(p.material);
        (material.shine, material.facets)
    })
}

/// A creature's shine and facets: its type's, or an animated thing's material's; none for one
/// that gives off light (`emitters`, or a glow).
pub(super) fn of_actor(
    view: &PerceptionView<'_>,
    actor: &SeenActor,
    emitters: &[Pos],
) -> (f32, u8) {
    let content = view.content();
    let def = content.creature(actor.creature);
    if def.glow > 0.0 || emitters.binary_search(&actor.pos).is_ok() {
        return MATTE;
    }
    match actor.shape {
        Some(shape) => {
            let material = content.material(shape.material);
            (material.shine, material.facets)
        }
        None => (def.shine, def.facets),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MapKey, Rect2, draw_map};
    use crate::render::anim::AnimTable;
    use crate::render::grid::MapGrid;
    use ascmearc_core::perception::CellView;
    use ascmearc_core::{Pos, World};
    use glam::IVec2;
    use std::sync::Arc;

    /// What gives off light takes no highlights: in the hub a lit sconce's cell is written
    /// matte though its terrain shines, and the gold beside it as its material is.
    #[test]
    fn a_light_s_own_cell_is_matte() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let world = World::new(content, "showcase", None).expect("world");
        let view = world.perception();
        let content = view.content();
        let anims = AnimTable::new(content, |_| 0, true, Default::default());
        let (w, h) = (view.width(), view.height());
        let key = MapKey {
            level_origin: IVec2::ZERO,
            area: Rect2 { x: 0, y: 0, w, h },
            covered: Vec::new(),
            arriving: Vec::new(),
            left: Vec::new(),
            dying: Vec::new(),
            path: Vec::new(),
            fire: Vec::new(),
            light_fx: true,
        };
        let mut grid = MapGrid::default();
        grid.console.resize(w as u32, h as u32);
        draw_map(&mut grid, &view, &anims, &key, true, false);
        let shine = |p: Pos| grid.console.shine()[(p.y * w + p.x) as usize];
        let (sconce, gold) = (Pos::new(11, 12), Pos::new(10, 14));
        let CellView::Visible(lit) = view.cell(sconce) else {
            panic!("the sconce is in sight");
        };
        assert!(content.terrain(lit).shine > 0.0 && content.terrain(lit).light.is_some());
        assert_eq!(shine(sconce), [0, 1]);
        let material = content.material(content.material_id("gold").unwrap());
        assert_eq!(
            shine(gold),
            [(material.shine * 255.0).round() as u8, material.facets]
        );
    }
}
