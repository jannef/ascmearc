//! The world fields under a square (docs/design/level-generators.md §7.2): canopy, age, height,
//! and wetness, each noise over the whole world (`noise::World::field`), read against the land's
//! levels (`data/lands.toml`). A tree line, a crag line, or a pool's shore is where a field
//! crosses a level, so it runs across an edge without anyone placing it there.
//!
//! Near a side the levels blend towards the neighboring cell's land (or a mountain's levels,
//! terrain's `levels`) and meet halfway at the edge, over the third of the square nearest it, so
//! both squares read their facing rims with the same levels and the class of a rim cell carries
//! on across a border between two lands; at a corner the four squares there meet at a quarter
//! each ([`blend`], the corner rule).

use super::Setting;
use super::land::Land;
use crate::content::FieldLevels;
use crate::geom::Pos;
use crate::grid::Grid;

/// Each field's octaves: lattice steps (rows) and weights. One shape per field for the whole
/// world, so it is one field across every land.
const CANOPY: &[(i32, i32)] = &[(7, 3), (3, 1)];
const AGE: &[(i32, i32)] = &[(5, 2), (2, 1)];
const HEIGHT: &[(i32, i32)] = &[(4, 2), (2, 1)];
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
        let own = (land.content.lands().get(setting.landscape))
            .map_or_else(Default::default, |d| d.levels);
        // A cell's shares across depend on its column alone, and down on its row alone.
        let across: Vec<Shares> = (0..w).map(|x| shares_at(x, w)).collect();
        let mut cells = Vec::with_capacity((w * h).max(0) as usize);
        for y in 0..h {
            let down = shares_at(y, h);
            cells.extend(
                across
                    .iter()
                    .map(|&across| blend(setting, own, (across, down))),
            );
        }
        let levels = Grid::from_vec(w, h, cells);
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

    /// The canopy level `p` reads the field against: the land's own, or drawn towards a
    /// neighbour's near a side.
    pub fn canopy_level(&self, p: Pos) -> i32 {
        self.levels[p].canopy
    }

    /// Whether the stand at `p` is young (pines) rather than old (leafy trees).
    pub fn young(&self, p: Pos) -> bool {
        self.youth(p) > 0
    }

    /// How far above its land's age level the age field lies at `p`: positive in a young stand,
    /// the further below 0 the older.
    pub fn youth(&self, p: Pos) -> i32 {
        self.age[p] - self.levels[p].age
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

/// A cell's shares along one axis: `(own, west or north, east or south)` ([`shares`]).
type Shares = (i32, i32, i32);

/// The [`shares`] of the cell `i` of `n` along one axis.
fn shares_at(i: i32, n: i32) -> Shares {
    shares(i * 1000 / (n - 1).max(1))
}

/// How far the levels at a cell `t` permille of the way across a square (0 and 1000: its two
/// sides) are drawn towards each side's neighbour: `(own, west or north, east or south)`, the
/// three adding to 1000. The neighbour's share is half at the side and nothing a third of the
/// way in, so both squares of an edge read their facing rims with the same levels.
fn shares(t: i32) -> Shares {
    // As a neighbour weighing `f` (0 a third of the way in, 1 at the side) beside the square's
    // own 1: `f / (1 + f)`.
    let near = |d: i32| {
        let f = (d - 667).max(0) * 1000 / 333;
        f * 1000 / (1000 + f)
    };
    let (before, after) = (near(1000 - t), near(t));
    (1000 - before - after, before, after)
}

/// The levels of a cell of a square with the shares `across` and `down` ([`shares`]): the
/// land's own, drawn towards each neighbour's within the third of the square nearest it, halfway
/// at the edge. The **corner rule**: a neighbour's
/// weight is its share across the columns times its share across the rows (the square's own
/// column or row for a side neighbour's other axis), so at a corner the square and its three
/// neighbours there each weigh a quarter, and the four squares meeting at that corner read it
/// alike. A neighbour with no levels (water, the map's rim) drops out, for every square around it
/// alike.
///
/// In `i32`: the weights add to at most 1000 × 1000 (the shares of each axis add to 1000), so
/// with every level 0 to 1000 (checked at load) a sum is at most 10⁹.
fn blend(setting: &Setting, own: FieldLevels, (across, down): (Shares, Shares)) -> FieldLevels {
    let field = |l: FieldLevels| [l.canopy, l.age, l.height, l.wetness];
    let share = |(own, before, after): Shares, d: i32| match d {
        -1 => before,
        1 => after,
        _ => own,
    };
    let mut weight = across.0 * down.0;
    let mut total = field(own).map(|l| l * weight);
    for &(dir, levels) in &setting.neighbors {
        let (dx, dy) = dir.delta();
        let wt = share(across, dx) * share(down, dy);
        for (t, l) in total.iter_mut().zip(field(levels)) {
            *t += wt * l;
        }
        weight += wt;
    }
    // `t / weight` for the four sums, by one reciprocal: with `m = ⌈2⁵⁴ / w⌉ = (2⁵⁴ + e) / w`,
    // `0 ≤ e < w`, and `0 ≤ t ≤ 1000 w`, `t m / 2⁵⁴ = t / w + t e / (w 2⁵⁴)`, and `t e < 1000 w²
    // < 2⁵⁴` for `w` up to 4 million, so the floor is `t / w`'s; `t m < 1000 · 2⁵⁴ + 1000 w`
    // fits a `u64`. Where every neighbour has levels the weight is 10⁶ and `m` a constant.
    let recip = |w: u64| (1_u64 << 54).div_ceil(w);
    let m = match weight {
        1_000_000 => recip(1_000_000),
        w => recip(w.max(1) as u64),
    };
    let [canopy, age, height, wetness] = total.map(|t| ((t as u64 * m) >> 54) as i32);
    FieldLevels {
        canopy,
        age,
        height,
        wetness,
    }
}

/// The levels at `p` of a `w`×`h` square ([`blend`]): the tests' reading of one cell.
#[cfg(test)]
pub(super) fn levels_at(
    setting: &Setting,
    own: FieldLevels,
    (w, h): (i32, i32),
    p: Pos,
) -> FieldLevels {
    blend(setting, own, (shares_at(p.x, w), shares_at(p.y, h)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Landscape;
    use crate::geom::Dir;

    fn levels(landscape: Landscape) -> FieldLevels {
        let content = crate::test_support::builtin();
        content.lands().get(landscape).expect("a land").levels
    }

    /// A setting of `neighbors`' lands, for `levels_at`.
    fn setting(neighbors: &[(Dir, Landscape)]) -> Setting {
        let content = crate::test_support::builtin();
        let kit = super::super::Kit::resolve(&content).expect("kit");
        Setting {
            landscape: Landscape::Forest,
            ground: kit.grass,
            roads: Vec::new(),
            course: Vec::new(),
            river: false,
            rivers: *content.lands().rivers(),
            lakes: Vec::new(),
            around: Default::default(),
            neighbors: (neighbors.iter()).map(|(d, l)| (*d, levels(*l))).collect(),
            crossings: Vec::new(),
            world: super::super::noise::World {
                seed: 1,
                origin: Pos::new(0, 0),
            },
            size: super::super::SIZE,
            crossing: None,
        }
    }

    #[test]
    fn levels_blend_towards_the_neighbors_at_the_sides() {
        let own = levels(Landscape::Forest);
        let setting = setting(&[(Dir::E, Landscape::Plains), (Dir::SE, Landscape::Plains)]);
        let at = |x, y| levels_at(&setting, own, (80, 40), Pos::new(x, y)).canopy;
        let (own, plains) = (own.canopy, levels(Landscape::Plains).canopy);
        // The area's own level in the middle and away from the plains.
        assert_eq!(at(40, 20), own);
        assert_eq!(at(0, 39), own);
        // Halfway at the side, more open still in the corner (two of the three squares there
        // are plains).
        assert!(
            (at(79, 20) - (own + plains) / 2).abs() <= 1,
            "{}",
            at(79, 20)
        );
        assert!(
            (at(79, 39) - (own + 2 * plains) / 3).abs() <= 1,
            "{}",
            at(79, 39)
        );
        // Rising towards the plains' level (thinning out).
        let row: Vec<i32> = (40..80).map(|x| at(x, 20)).collect();
        assert!(row.windows(2).all(|w| w[1] >= w[0]), "{row:?}");
    }

    /// The blend in `i32` with one reciprocal a cell gives what the plain `i64` sum and four
    /// divisions gave, for every cell of a square and every set of neighbours, levels at the
    /// bounds (0 and 1000; every level at 1000 makes the largest sum).
    #[test]
    fn the_blend_equals_the_exact_i64_division() {
        fn exact(setting: &Setting, own: FieldLevels, (w, h): (i32, i32), p: Pos) -> [i64; 4] {
            let share = |i: i32, n: i32, d: i32| {
                let (own, before, after) = shares_at(i, n);
                i64::from(match d {
                    -1 => before,
                    1 => after,
                    _ => own,
                })
            };
            let field = |l: FieldLevels| [l.canopy, l.age, l.height, l.wetness].map(i64::from);
            let mut weight = share(p.x, w, 0) * share(p.y, h, 0);
            let mut total = field(own).map(|l| l * weight);
            for &(dir, levels) in &setting.neighbors {
                let (dx, dy) = dir.delta();
                let wt = share(p.x, w, dx) * share(p.y, h, dy);
                for (t, l) in total.iter_mut().zip(field(levels)) {
                    *t += wt * l;
                }
                weight += wt;
            }
            total.map(|t| t / weight)
        }
        let at = |canopy, age, height, wetness| FieldLevels {
            canopy,
            age,
            height,
            wetness,
        };
        let mut setting = setting(&[]);
        for own in [at(1000, 1000, 1000, 1000), at(0, 1000, 1, 999)] {
            let around = [own, at(0, 1000, 999, 1), at(1000, 0, 1, 999)];
            for mask in 0..256 {
                setting.neighbors = (Dir::ALL.iter().enumerate())
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(i, &d)| (d, around[i % 3]))
                    .collect();
                for (w, h) in [(80, 40), (7, 5)] {
                    for (x, y) in (0..w).flat_map(|x| (0..h).map(move |y| (x, y))) {
                        let p = Pos::new(x, y);
                        let l = levels_at(&setting, own, (w, h), p);
                        let got = [l.canopy, l.age, l.height, l.wetness].map(i64::from);
                        assert_eq!(got, exact(&setting, own, (w, h), p), "{mask} {p:?}");
                    }
                }
            }
        }
    }

    /// The corner rule: the four squares meeting at a corner, each of another land, read their
    /// corner cells, and the rim cells facing each other beside them, with the same levels.
    #[test]
    fn four_squares_meet_alike_at_a_corner() {
        use Landscape::*;
        // The squares around one corner point, by their offset on the overworld.
        let lands = [
            ((0, 0), Forest),
            ((1, 0), Hills),
            ((0, 1), Plains),
            ((1, 1), DenseForest),
        ];
        let land = |x: i32, y: i32| lands.iter().find(|(at, _)| *at == (x, y)).map(|(_, l)| *l);
        let read = |(x, y): (i32, i32), p: Pos| {
            let neighbors: Vec<(Dir, Landscape)> = (Dir::ALL.iter())
                .filter_map(|d| land(x + d.delta().0, y + d.delta().1).map(|l| (*d, l)))
                .collect();
            let own = levels(land(x, y).expect("a square"));
            levels_at(&setting(&neighbors), own, (80, 40), p)
        };
        let corner = [
            read((0, 0), Pos::new(79, 39)),
            read((1, 0), Pos::new(0, 39)),
            read((0, 1), Pos::new(79, 0)),
            read((1, 1), Pos::new(0, 0)),
        ];
        let close = |a: FieldLevels, b: FieldLevels| {
            [
                (a.canopy, b.canopy),
                (a.age, b.age),
                (a.height, b.height),
                (a.wetness, b.wetness),
            ]
            .iter()
            .all(|(x, y)| (x - y).abs() <= 1)
        };
        for c in &corner[1..] {
            assert!(close(corner[0], *c), "{corner:?}");
        }
        // A quarter each.
        let mean = (lands.iter()).map(|(_, l)| levels(*l).canopy).sum::<i32>() / 4;
        assert!((corner[0].canopy - mean).abs() <= 1, "{corner:?}");
        // Beside the corner, the facing rims.
        for i in 1..20 {
            let a = read((0, 0), Pos::new(79 - i, 39));
            let b = read((0, 1), Pos::new(79 - i, 0));
            assert!(close(a, b), "{i}: {a:?} {b:?}");
            let a = read((0, 0), Pos::new(79, 39 - i / 2));
            let b = read((1, 0), Pos::new(0, 39 - i / 2));
            assert!(close(a, b), "{i}: {a:?} {b:?}");
        }
    }
}
