//! The world fields under a square (docs/design/level-generators.md §7.2): canopy, age, height,
//! and wetness, each noise over the whole world (`noise::World::field`), read against the land's
//! levels (`data/lands.toml`). A tree line, a crag line, or a pool's shore is where a field
//! crosses a level, so it runs across an edge without anyone placing it there.
//!
//! Near a side the levels blend towards the neighboring cell's land and meet halfway at the edge,
//! over the third of the square nearest it (corners count half), so both squares read their
//! facing rims with the same levels and the class of a rim cell carries on across a border
//! between two lands.

use super::Setting;
use super::land::Land;
use crate::content::{Content, FieldLevels, Landscape};
use crate::geom::Pos;
use crate::grid::Grid;

/// Each field's octaves: lattice steps (rows) and weights. One shape per field for the whole
/// world, so it is one field across every land.
const CANOPY: &[(i32, i32)] = &[(7, 3), (3, 1)];
const AGE: &[(i32, i32)] = &[(5, 2), (2, 1)];
pub(super) const HEIGHT: &[(i32, i32)] = &[(4, 2), (2, 1)];
const WETNESS: &[(i32, i32)] = &[(5, 2), (2, 1)];

/// The fields over one square and the levels each cell reads them against.
pub(super) struct Fields {
    canopy: Grid<i32>,
    age: Grid<i32>,
    height: Grid<i32>,
    wetness: Grid<i32>,
    levels: Grid<FieldLevels>,
}

impl Fields {
    pub fn new(land: &Land, setting: &Setting) -> Self {
        let (w, h) = (land.width(), land.height());
        let world = land.world;
        let mut levels = Grid::new(w, h, FieldLevels::default());
        for p in land.cells() {
            levels[p] = levels_at(land.content, setting, (w, h), p);
        }
        Self {
            canopy: world.field("canopy", w, h, CANOPY),
            age: world.field("age", w, h, AGE),
            height: world.field("height", w, h, HEIGHT),
            wetness: world.field("wetness", w, h, WETNESS),
            levels,
        }
    }

    /// How deep into the woods `p` lies: positive inside, negative in the open.
    pub fn depth(&self, p: Pos) -> i32 {
        self.canopy[p] - self.levels[p].canopy
    }

    /// Whether the stand at `p` is young (pines) rather than old (leafy trees).
    pub fn young(&self, p: Pos) -> bool {
        self.age[p] > self.levels[p].age
    }

    /// How far above its land's rock level the ground rises at `p` (positive: rock).
    pub fn rock(&self, p: Pos) -> i32 {
        self.height[p] - self.levels[p].height
    }

    /// How far above its land's water level the wet lies at `p` (positive: standing water).
    pub fn wet(&self, p: Pos) -> i32 {
        self.wetness[p] - self.levels[p].wetness
    }
}

/// The levels of `landscape` (none for a road or water: never the case for a neighbor's land).
fn levels_of(content: &Content, landscape: Landscape) -> Option<FieldLevels> {
    content.lands().get(landscape).map(|def| def.levels)
}

/// The levels at `p` of a `w`×`h` square: the land's own, drawn towards each land neighbor's
/// within the third of the square nearest it (halfway at the edge; corners count half).
pub(super) fn levels_at(
    content: &Content,
    setting: &Setting,
    (w, h): (i32, i32),
    p: Pos,
) -> FieldLevels {
    let own = levels_of(content, setting.landscape).unwrap_or_default();
    let (w, h) = (w - 1, h - 1);
    let u = p.x * 1000 / w.max(1);
    let v = p.y * 1000 / h.max(1);
    let mut total = own.zip(own, |a, _| 1000 * a);
    let mut weight = 1000;
    for &(dir, landscape) in &setting.neighbors {
        let Some(theirs) = levels_of(content, landscape) else {
            continue;
        };
        let (dx, dy) = dir.delta();
        let near_x = match dx {
            -1 => 1000 - u,
            1 => u,
            _ => 1000,
        };
        let near_y = match dy {
            -1 => 1000 - v,
            1 => v,
            _ => 1000,
        };
        // 1000 at the side (or corner), 0 a third of the way in.
        let near = (near_x.min(near_y) - 667).max(0) * 3;
        let near = if dx != 0 && dy != 0 { near / 2 } else { near };
        total = total.zip(theirs, |t, l| t + near * l);
        weight += near;
    }
    total.zip(total, |t, _| t / weight)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Dir;

    #[test]
    fn levels_blend_towards_the_neighbors_at_the_sides() {
        let content = crate::test_support::builtin();
        let kit = super::super::Kit::resolve(&content).expect("kit");
        let setting = Setting {
            landscape: Landscape::Forest,
            ground: kit.grass,
            roads: Vec::new(),
            rivers: Vec::new(),
            lakes: Vec::new(),
            neighbors: vec![(Dir::E, Landscape::Plains), (Dir::SE, Landscape::Plains)],
            world: super::super::noise::World {
                seed: 1,
                origin: Pos::new(0, 0),
            },
        };
        let at = |x, y| levels_at(&content, &setting, (80, 40), Pos::new(x, y)).canopy;
        let level = |l| levels_of(&content, l).expect("a land").canopy;
        let (own, plains) = (level(Landscape::Forest), level(Landscape::Plains));
        // The area's own level in the middle and away from the plains.
        assert_eq!(at(40, 20), own);
        assert_eq!(at(0, 39), own);
        // Halfway at the side, a little more open still in the corner (the corner counts half).
        assert!(
            (at(79, 20) - (own + plains) / 2).abs() <= 1,
            "{}",
            at(79, 20)
        );
        assert!(at(79, 39) > at(79, 20));
        // Rising towards the plains' level (thinning out).
        let row: Vec<i32> = (40..80).map(|x| at(x, 20)).collect();
        assert!(row.windows(2).all(|w| w[1] >= w[0]), "{row:?}");
    }
}
