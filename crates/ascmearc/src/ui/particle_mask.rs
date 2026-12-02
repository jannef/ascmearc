//! The particles' cell mask (docs/design/particles.md §3.2 "Masks", §9.3): 16 bits a cell over
//! the map grid and a margin round it, saying where particles may spawn and show. Every bit is
//! set from what the player perceives and only on cells in sight, so the engine cannot show a
//! particle where the client did not say the player sees; the one exception is `marked`, the
//! cells out of sight a running spell effect or a burning missile was seen over.
//!
//! The bits are made from a closure that says what is known of a cell ([`fill`]), so a scene
//! that is no run can make a mask the same way.
//!
//! - `seen`: the cell is in sight.
//! - `sky`: it is under the open sky: not roofed, and not a building's wall or door beside a
//!   roof the player knows (the rain rule: a roof covers its walls).
//! - `ground`: open ground (walkable, see-through, not water); `still_water`; `roofed`.
//! - the content's own (`[[mask]]`): the cell has one of the mask's terrains.

use crate::client::watch::{Seen, Tracked};
use crate::frontend::particles::CellMask;
use crate::game::Game;
use crate::render::grid::MapGrid;
use crate::render::particles::Layer;
use ascmearc_core::Pos;
use ascmearc_core::content::{Content, GlyphAnim, MaskSet, TerrainDef};
use ascmearc_core::perception::CellView;
use glam::{IVec2, UVec2};

/// Whether `def` belongs to a building when it stands beside a roof: a wall (solid and opaque) or
/// a door. A roof covers its walls; the rain stays off them.
fn eaves(def: &TerrainDef) -> bool {
    (!def.walkable && !def.transparent) || def.is_door()
}

/// Whether a cell around `p` is roofed, as far as the player knows (seen or remembered).
fn beside_roof(content: &Content, cell: &impl Fn(Pos) -> CellView, p: Pos) -> bool {
    (-1..=1).any(|dy| {
        (-1..=1).any(|dx| match cell(Pos::new(p.x + dx, p.y + dy)) {
            CellView::Visible(t) | CellView::Remembered(t) => content.terrain(t).roofed,
            CellView::Unknown => false,
        })
    })
}

/// The masks of the cell `p`, of which `cell` says what is known: none unless it is in sight.
pub(super) fn masks(content: &Content, cell: &impl Fn(Pos) -> CellView, p: Pos) -> MaskSet {
    let CellView::Visible(terrain) = cell(p) else {
        return MaskSet::NONE;
    };
    let def = content.terrain(terrain);
    let mut set = MaskSet::SEEN;
    if def.roofed {
        set = set.union(MaskSet::ROOFED);
    } else if !(eaves(def) && beside_roof(content, cell, p)) {
        set = set.union(MaskSet::SKY);
    }
    match def.anim {
        Some(GlyphAnim::Wave { .. }) => set = set.union(MaskSet::STILL_WATER),
        _ if def.walkable && def.transparent && !def.flows() => {
            set = set.union(MaskSet::GROUND);
        }
        _ => {}
    }
    for (i, mask) in content.particles().masks().iter().enumerate() {
        if mask.terrain.contains(&terrain) {
            set = set.union(MaskSet::content(i));
        }
    }
    set
}

/// The bits of the `size` cells from `origin`, row-major, into `out`.
pub(super) fn fill(
    content: &Content,
    origin: IVec2,
    size: UVec2,
    cell: impl Fn(Pos) -> CellView,
    out: &mut Vec<u16>,
) {
    out.clear();
    for y in origin.y..origin.y + size.y as i32 {
        for x in origin.x..origin.x + size.x as i32 {
            out.push(masks(content, &cell, Pos::new(x, y)).bits());
        }
    }
}

/// The mask of the view, kept until the view or what is seen changes.
#[derive(Debug, Default)]
pub(super) struct Mask {
    key: Option<(IVec2, UVec2)>,
    /// The bits perception gives, row-major: everything but `marked`.
    seen: Vec<u16>,
    /// The marked cells the layer's mask was last written with.
    marked: Vec<Pos>,
    /// The bits changed since the layer's mask was written.
    stale: bool,
    /// The cells in sight, as a rectangle: its first cell and its size.
    sight: Option<(IVec2, IVec2)>,
}

impl Mask {
    /// The smallest rectangle of the mask that holds every cell in sight, as its first cell and
    /// its size; `None` with nothing in sight. A field need not be larger: it spawns nowhere
    /// else.
    pub(super) fn sight(&self) -> Option<(IVec2, IVec2)> {
        self.sight
    }
}

/// The smallest rectangle that holds every cell of `bits` with a bit set, of the `size` cells
/// from `origin`: its first cell and its size.
pub(super) fn sight(bits: &[u16], origin: IVec2, size: UVec2) -> Option<(IVec2, IVec2)> {
    let columns = size.x.max(1) as usize;
    let seen = || bits.iter().enumerate().filter(|(_, bits)| **bits != 0);
    let (first, last) = (seen().next()?.0 / columns, seen().next_back()?.0 / columns);
    let (left, right) = seen().fold((columns, 0), |(left, right), (i, _)| {
        (left.min(i % columns), right.max(i % columns))
    });
    let min = IVec2::new(left as i32, first as i32);
    let max = IVec2::new(right as i32, last as i32);
    Some((origin + min, max - min + IVec2::ONE))
}

/// Writes the layer's mask over the `size` cells from `origin`: the bits `seen` ([`fill`]'s),
/// and the `marked` bit on the cells of `marked` that are not in sight.
pub(super) fn write(seen: &[u16], marked: &[Pos], origin: IVec2, size: UVec2, layer: &mut Layer) {
    let mut bits = seen.to_vec();
    for p in marked {
        let (x, y) = (p.x - origin.x, p.y - origin.y);
        if x < 0 || y < 0 || x >= size.x as i32 || y >= size.y as i32 {
            continue;
        }
        let at = &mut bits[(y * size.x as i32 + x) as usize];
        if *at & MaskSet::SEEN.bits() == 0 {
            *at |= MaskSet::MARKED.bits();
        }
    }
    layer.mask_origin = origin;
    layer.mask = CellMask {
        size: size.to_array(),
        bits: bits.iter().flat_map(|cell| cell.to_le_bytes()).collect(),
    };
}

/// Looks at what the player sees of the map grid and `margin` cells round it, when the view or
/// the run changed: the mask's bits from the run's perception. Before the frame's emitters are
/// placed (a field is as large as what is in sight, [`Mask::sight`]).
pub(super) fn look(
    game: &Tracked<Game>,
    grid: &MapGrid,
    margin: u32,
    mask: &mut Mask,
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    let origin = grid.level_origin - IVec2::splat(margin as i32);
    let size = UVec2::new(grid.console.cols(), grid.console.rows()) + 2 * UVec2::splat(margin);
    let key = (origin, size);
    if run_changed || mask.key != Some(key) {
        mask.key = Some(key);
        let view = game.world.perception();
        let cell = |p| view.cell(p);
        fill(view.content(), origin, size, cell, &mut mask.seen);
        mask.sight = sight(&mask.seen, origin, size);
        mask.stale = true;
    }
}

/// Writes the particle layer's mask when [`look`] saw something new or the `marked` cells
/// changed. `marked` is this frame's: the cells running spell effects and burning missiles
/// were seen over. After the frame's emitters are placed.
pub(super) fn update(marked: &mut Vec<Pos>, mask: &mut Mask, layer: &mut Layer) {
    let Some((origin, size)) = mask.key else {
        return;
    };
    marked.sort();
    marked.dedup();
    if std::mem::take(&mut mask.stale) || mask.marked != *marked {
        mask.marked.clone_from(marked);
        write(&mask.seen, &mask.marked, origin, size, layer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use std::sync::Arc;

    /// A walled garden under the sky: grass, a pond, a roofed porch (the player on it, by a
    /// lamp), a wall, and a tree; in high summer, so the pond is open water.
    fn garden() -> World {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/garden.toml",
            "name = \"Garden\"\nkind = \"outdoor\"\nmap = '''\n\
             ##########\n#..~~..T.#\n#..~~....#\n#.....=@=#\n##########\n'''\n\
             [legend]\n\"@\" = { terrain = \"gazebo_floor\", light = \"lamp\", spawn = \"player\" }\n\
             \".\" = \"grass\"\n\"~\" = \"water\"\n\"T\" = \"tree\"\n\"=\" = \"gazebo_floor\"\n",
        );
        files.insert(
            "scenarios/garden.toml",
            "name = \"G\"\nstart_level = \"garden\"\nstart_time = \"12:00\"\n\
             start_date = [1444, 6, 11]\n",
        );
        let content = Content::load(&files).expect("test content loads");
        World::new(Arc::new(content), "garden", None).expect("scenario starts")
    }

    #[test]
    fn the_sky_is_over_visible_cells_not_under_a_roof() {
        let world = garden();
        let view = world.perception();
        let at = |x, y| masks(view.content(), &|p| view.cell(p), Pos::new(x, y));
        let sky = MaskSet::SEEN.union(MaskSet::SKY);
        // Grass is in the fireflies' `meadow`, a mask of the content's.
        let meadow = meadow(view.content());
        assert_eq!(at(1, 1), sky.union(MaskSet::GROUND).union(meadow), "grass");
        assert_eq!(at(3, 1), sky.union(MaskSet::STILL_WATER), "the pond");
        assert_eq!(at(7, 1), sky, "the tree");
        assert_eq!(at(0, 0), sky, "the wall");
        let porch = MaskSet::SEEN.union(MaskSet::ROOFED).union(MaskSet::GROUND);
        assert_eq!(at(6, 3), porch, "the porch is roofed");
        assert!(at(5, 3).contains(MaskSet::SKY));
        // The walls round the porch are under its roof, the ones further off are not.
        for p in [(5, 4), (7, 4), (9, 4), (9, 2)] {
            assert_eq!(at(p.0, p.1), MaskSet::SEEN, "the wall at {p:?}");
        }
        assert!(at(4, 4).contains(MaskSet::SKY) && at(9, 1).contains(MaskSet::SKY));
        // Nothing is known outside the level: no bit.
        assert_eq!(at(-1, 0), MaskSet::NONE);
        assert_eq!(at(3, 9), MaskSet::NONE);
    }

    // A scene that is no run feeds the same function: a cell is what the closure says.
    #[test]
    fn a_closure_says_what_is_known_of_a_cell() {
        let world = garden();
        let content = world.content();
        let grass = content.terrain_id("grass").expect("grass");
        let mut bits = Vec::new();
        let cell = |p: Pos| match p.x {
            0 => CellView::Visible(grass),
            1 => CellView::Remembered(grass),
            _ => CellView::Unknown,
        };
        fill(content, IVec2::new(0, 5), UVec2::new(3, 1), cell, &mut bits);
        let open = MaskSet::SEEN.union(MaskSet::SKY).union(MaskSet::GROUND);
        assert_eq!(bits, [open.union(meadow(content)).bits(), 0, 0]);
    }

    /// The bit of the content's `meadow` mask (`data/particles/fireflies.toml`).
    fn meadow(content: &Content) -> MaskSet {
        let masks = content.particles().masks();
        MaskSet::content((masks.iter().position(|m| m.id == "meadow")).expect("meadow"))
    }

    #[test]
    fn the_sight_is_the_rectangle_of_what_is_seen() {
        let (origin, size) = (IVec2::new(-4, 10), UVec2::new(5, 4));
        assert_eq!(sight(&[0; 20], origin, size), None);
        let mut bits = [0; 20];
        // Cells (1, 1), (3, 1), and (2, 2) of the mask.
        for i in [6, 8, 12] {
            bits[i] = 1;
        }
        let seen = sight(&bits, origin, size);
        assert_eq!(seen, Some((IVec2::new(-3, 11), IVec2::new(3, 2))));
        bits[19] = 4;
        let seen = sight(&bits, origin, size);
        assert_eq!(seen, Some((IVec2::new(-3, 11), IVec2::new(4, 3))));
    }

    #[test]
    fn marked_cells_are_the_unseen_ones_an_effect_was_seen_over() {
        let seen = [MaskSet::SEEN.bits(), 0, 0];
        let marked = [Pos::new(4, 7), Pos::new(5, 7), Pos::new(9, 9)];
        let mut layer = Layer::default();
        write(
            &seen,
            &marked,
            IVec2::new(4, 7),
            UVec2::new(3, 1),
            &mut layer,
        );
        assert_eq!(layer.mask_origin, IVec2::new(4, 7));
        assert_eq!(layer.mask.size, [3, 1]);
        let marked = MaskSet::MARKED.bits() as u8;
        assert_eq!(layer.mask.bits, [1, 0, marked, 0, 0, 0]);
    }
}
