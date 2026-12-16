//! The `woods` kind (docs/design/level-generators.md §6.1): forest and dense forest, one
//! algorithm and two tables in `data/lands.toml`. Stands by age, then trails worn between the
//! places animals go.
//!
//! 1. **Clearings and stands**, from the world fields (`fields.rs`): where the canopy lies under
//!    the land's level there is a clearing, grassy away from the woods' edge. The age picks the
//!    stand: **old** (big trees four or five cells apart, bare floor, bluebells), **middle**
//!    (trees two or three apart, bushes), **young** (a thicket of bushes packed close, a few
//!    trees). The woods are conifers, the clear majority (#3543), spruces and pines (the land's
//!    `spruce` percent of them spruces): leafy trees grow at the woods' edge, a clearing's too,
//!    and by a hash of the place the land's `young` percent of a young stand's trees (birch
//!    springs up first) and its `leafy` percent of the rest. Ground cover and bushes are field passes (world fields and hashes of the cell's
//!    world coordinates), so they reach the rim; so do the rim's trees, one by a hash of the cell
//!    against the stand's density.
//! 2. **Trees inside the rim** by spacing, `cover::scatter`'s rule (no two nearer than the gap,
//!    rows counting double), the gap read from the stand at each place: cells drawn in a shuffled
//!    order, a tree wherever none stands within its gap.
//! 3. **Attractors**: the glade, a bank of every pond and stream (each piece of water), the middle
//!    of each of the largest clearings (the land's `clearings`, per 80 × 40 cells), the cell inside
//!    every way port.
//! 4. **Trails**: a spanning tree over the attractors, grown from the glade, each branch the
//!    cheapest path from the trails so far to the nearest attractor not yet on them (one search
//!    carried on from branch to branch, [`spanning`]) over a cost
//!    grid (old stand cheap, thicket dear, water dearer), cleared one cell wide; then up to the
//!    land's `loops` more, each between the two attractors whose walk along the trails is longest
//!    beside the way straight between them ([`DETOUR`]), as a loop that cuts a detour does
//!    (§2.5). Trails bend round thickets and meet at water. A trail never changes a rim cell: it
//!    ends at a way port's inside cell, and the ports are courses.
//!
//! Dense forest is the same kind with the canopy level lower (more woods), the age level lower
//! (more young stand), and fewer clearings drawn to.

use super::super::connect::{cheapest_path, distances};
use super::cover::{field_open, scatter};
use super::fields::Fields;
use super::land::{Claim, Land};
use super::ports::{Port, PortKind};
use crate::content::{TerrainId, Woods};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::rng::Rng;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How far below the land's age level the middle stand reaches; older below.
const MIDDLE: i32 = 150;

/// Below this the old stand's trees stand five apart, above it four.
const ANCIENT: i32 = 250;

/// The woods' edge, where leafy trees grow: this deep (in canopy) into the woods.
const EDGE: i32 = 15;

/// Grass in a clearing this far (in canopy) from the woods.
const GRASSY: i32 = 30;

/// The fewest cells a clearing has for its middle to draw a trail.
const CLEARING: usize = 24;

/// A loop trail is laid only where the walk along the trails is longer than the way straight
/// between its ends by at least this percent of the longest walk along them.
const DETOUR: u32 = 40;

/// Each bend of a trail costs as much as this many steps over open floor, so trails run on.
const BEND: u32 = 1;

/// A stand of the woods, by the age field against the land's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stand {
    Old,
    Middle,
    Young,
}

impl Stand {
    fn at(fields: &Fields, p: Pos) -> Self {
        match fields.youth(p) {
            y if y > 0 => Stand::Young,
            y if y > -MIDDLE => Stand::Middle,
            _ => Stand::Old,
        }
    }
}

/// The least gap between two trees at `p` (columns; rows count double): four or five in the old
/// stand, three in the middle, six in a thicket (a few pines among the bushes).
pub(super) fn gap(fields: &Fields, p: Pos) -> i32 {
    match Stand::at(fields, p) {
        Stand::Young => 6,
        Stand::Middle => 3,
        Stand::Old if fields.youth(p) > -ANCIENT => 4,
        Stand::Old => 5,
    }
}

/// The tree that grows at `p` (the module docs): leafy at the woods' edge and, by its place,
/// `woods.young` percent of the trees in a young stand and `woods.leafy` percent of the rest; a
/// conifer elsewhere, a spruce `woods.spruce` percent of the time by its place, else a pine.
fn tree(land: &Land, fields: &Fields, woods: &Woods, p: Pos) -> TerrainId {
    let share = match Stand::at(fields, p) {
        Stand::Young => woods.young,
        _ => woods.leafy,
    };
    let hash = |name| land.world.hash(name, p, 100);
    if fields.depth(p) < EDGE || hash("leafy_tree") < share as i32 {
        land.kit.tree
    } else if hash("spruce") < woods.spruce as i32 {
        land.kit.spruce
    } else {
        land.kit.pine
    }
}

/// Grows the woods (the module's steps), the trails ending at the way `ports`.
pub(super) fn grow(land: &mut Land, fields: &Fields, woods: &Woods, ports: &[Port], rng: &mut Rng) {
    cover(land, fields, woods);
    plant(land, fields, woods, rng);
    let n = rng.range(1, 3);
    scatter(land, rng, n, 10, land.kit.boulder);
    let attractors = attractors(land, fields, woods, ports);
    trails(land, fields, &attractors, woods.loops);
}

/// The field passes: grass in the clearings, flowers in the grass, bluebells on the old stand's
/// floor, bushes by the stand (and the odd one at the woods' edge), and the rim's trees.
pub(super) fn cover(land: &mut Land, fields: &Fields, woods: &Woods) {
    let k = land.kit;
    let (w, h) = (land.width(), land.height());
    let world = land.world;
    let fine = &[(3, 2), (1, 1)][..];
    let flowers = world.field("flowers", w, h, fine);
    let bluebells = world.field("bluebells", w, h, fine);
    for p in land.cells() {
        let depth = fields.depth(p);
        let plain = land.may_cover(p) && land.get(p) == Some(land.ground);
        if depth <= 0 {
            if depth < -GRASSY && plain {
                // About a ninth of the grass in flower.
                let t = if flowers[p] > 720 { k.flowers } else { k.grass };
                land.set_by_field(p, t);
            } else if depth > -20 && field_open(land, p) && world.hash("edge_bush", p, 100) < 10 {
                land.set_by_field(p, k.bush);
            }
            continue;
        }
        let stand = Stand::at(fields, p);
        let rim = land.on_edge(p);
        let g = gap(fields, p);
        // A rim tree by its hash against the stand's density (about as many as the spacing
        // leaves inside: 1393 / gap² per thousand cells, rows counting double).
        if rim && field_open(land, p) && world.hash("rim_tree", p, 1000) < 1393 / (g * g) {
            land.set_by_field(p, tree(land, fields, woods, p));
            continue;
        }
        let bushes = match stand {
            Stand::Young => 70,
            Stand::Middle => 20,
            Stand::Old => 0,
        };
        if field_open(land, p) && world.hash("undergrowth", p, 100) < bushes {
            land.set_by_field(p, k.bush);
        } else if stand == Stand::Old && plain && bluebells[p] > 675 {
            land.set_by_field(p, k.bluebells);
        }
    }
}

/// Whether a tree stands on `p`.
fn is_tree(land: &Land, p: Pos) -> bool {
    land.get(p)
        .is_some_and(|t| [land.kit.tree, land.kit.pine, land.kit.spruce].contains(&t))
}

/// Trees inside the rim by spacing: the woods' open cells in a shuffled order, a tree on each
/// that has no tree within its stand's gap (rows counting double), the rim's trees counted.
pub(super) fn plant(land: &mut Land, fields: &Fields, woods: &Woods, rng: &mut Rng) {
    let mut cells: Vec<Pos> = land
        .cells()
        .filter(|p| !land.on_edge(*p) && fields.depth(*p) > 0)
        .collect();
    rng.shuffle(&mut cells);
    for p in cells {
        if !field_open(land, p) {
            continue;
        }
        let g = gap(fields, p);
        let near = (-g / 2..=g / 2).any(|dy| {
            (-g..=g).any(|dx| {
                let q = Pos::new(p.x + dx, p.y + dy);
                dx * dx + 4 * dy * dy < g * g && is_tree(land, q)
            })
        });
        if !near {
            land.set(p, tree(land, fields, woods, p));
        }
    }
}

/// The cell nearest the square's middle among `cells` (rows count double; ties in row order).
fn nearest_middle(land: &Land, cells: impl Iterator<Item = Pos>) -> Option<Pos> {
    let c = land.center();
    cells.min_by_key(|p| {
        let (dx, dy) = (p.x - c.x, 2 * (p.y - c.y));
        (dx * dx + dy * dy, p.y, p.x)
    })
}

/// The 4-connected pieces of the cells where `inside` holds, each in row order, the pieces in
/// the order of their first cell.
fn pieces(land: &Land, inside: impl Fn(Pos) -> bool) -> Vec<Vec<Pos>> {
    let (w, h) = (land.width(), land.height());
    let mut seen = Grid::new(w, h, false);
    let mut out = Vec::new();
    for p in land.cells() {
        if seen[p] || !inside(p) {
            continue;
        }
        seen[p] = true;
        let mut cells = vec![p];
        let mut i = 0;
        while let Some(&c) = cells.get(i) {
            i += 1;
            for d in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let q = c.step(d);
                if land.in_bounds(q) && !seen[q] && inside(q) {
                    seen[q] = true;
                    cells.push(q);
                }
            }
        }
        cells.sort_by_key(|c| (c.y, c.x));
        out.push(cells);
    }
    out
}

/// The places the trails lead to, the glade (the middle) first: the cell inside each way port,
/// a bank of each piece of water (the dry cell beside it nearest the middle), and the middle of
/// each of the largest clearings, at most the land's `clearings` per 80 × 40 cells. Only cells
/// inside the rim a trail may cross ([`cost`]), each once.
pub(super) fn attractors(land: &Land, fields: &Fields, woods: &Woods, ports: &[Port]) -> Vec<Pos> {
    let size = (land.width(), land.height());
    let mut out = vec![land.center()];
    for port in ports.iter().filter(|p| p.kind == PortKind::Way) {
        let cells = port.cells(size);
        out.push(cells[cells.len() / 2].step(port.side.opposite()));
    }
    for water in pieces(land, |p| land.is_water(p)) {
        let banks = (water.iter())
            .flat_map(|p| [Dir::N, Dir::E, Dir::S, Dir::W].map(|d| p.step(d)))
            .filter(|q| !land.on_edge(*q) && land.is_walkable(*q) && !land.is_water(*q));
        out.extend(nearest_middle(land, banks));
    }
    let mut clearings = pieces(land, |p| fields.depth(p) <= 0);
    clearings.retain(|c| c.len() >= CLEARING);
    // The largest first; ties by their first cell.
    clearings.sort_by_key(|c| std::cmp::Reverse(c.len()));
    let most = land.per_cells(woods.clearings as i32).max(0) as usize;
    for clearing in clearings.into_iter().take(most) {
        let n = clearing.len() as i32;
        let (sx, sy) = (clearing.iter()).fold((0, 0), |(x, y), p| (x + p.x, y + p.y));
        let mid = Pos::new(sx / n, sy / n);
        out.extend(clearing.iter().copied().min_by_key(|p| {
            let (dx, dy) = (p.x - mid.x, 2 * (p.y - mid.y));
            (dx * dx + dy * dy, p.y, p.x)
        }));
    }
    let mut kept: Vec<Pos> = Vec::new();
    for p in out {
        if cost(land, fields, p).is_some() && !kept.contains(&p) {
            kept.push(p);
        }
    }
    kept
}

/// What a trail pays to cross `p` (`None`: never, the rim and what is laid and cannot be walked):
/// the old stand and open ground cheap, the middle stand more, a thicket dear, a tree to fell or
/// a boulder to go round dearer, water dearest.
pub(super) fn cost(land: &Land, fields: &Fields, p: Pos) -> Option<u32> {
    if !land.in_bounds(p) || land.on_edge(p) {
        return None;
    }
    let t = land.get(p)?;
    let k = land.kit;
    if !land.is_walkable(p) && land.is_laid(p) {
        return None;
    }
    if land.is_water(p) {
        return Some(12);
    }
    let floor = match (fields.depth(p) > 0, Stand::at(fields, p)) {
        (false, _) | (true, Stand::Old) => 1,
        (true, Stand::Middle) => 2,
        (true, Stand::Young) => 3,
    };
    let obstacle = if t == k.bush {
        4
    } else if t == k.tree || t == k.pine || t == k.spruce {
        6
    } else if land.is_walkable(p) {
        0
    } else if t == k.boulder {
        10
    } else {
        return None;
    };
    Some(floor + obstacle)
}

/// Clears `path` one cell wide: what blocks or slows a step goes, down to the land's ground
/// (water, roads, and ruins are laid: a trail crosses them as they are), and nothing grows back
/// on it.
fn wear(land: &mut Land, path: &[Pos], on: &mut Grid<bool>, costs: &mut Grid<Option<u32>>) {
    for &p in path {
        if !land.is_laid(p) && !land.is_dry_footing(p) {
            land.set(p, land.ground);
        }
        land.claim_at_least(p, Claim::Clear);
        on[p] = true;
        costs[p] = Some(1);
    }
}

/// Lays the trails over `attractors` (the first, the glade, the root): the spanning tree, then up
/// to `loops` loops.
pub(super) fn trails(land: &mut Land, fields: &Fields, attractors: &[Pos], loops: u32) {
    let (w, h) = (land.width(), land.height());
    let Some(&root) = attractors.first() else {
        return;
    };
    let mut costs = Grid::new(w, h, None);
    for p in land.cells() {
        costs[p] = cost(land, fields, p);
    }
    let mut on = Grid::new(w, h, false);
    wear(land, &[root], &mut on, &mut costs);
    spanning(land, (&mut on, &mut costs), &attractors[1..]);
    let joined: Vec<Pos> = attractors.iter().copied().filter(|a| on[*a]).collect();
    for _ in 0..loops {
        let Some((a, b)) = detour(&joined, &on) else {
            break;
        };
        let found = cheapest_path(w, h, &[(a, 0)], |p| costs[p], |p| p == b, BEND);
        let Some(path) = found else {
            break;
        };
        wear(land, &path, &mut on, &mut costs);
    }
}

/// The spanning tree over `goals` from the trails `on` (Prim's on the cheapest paths): one
/// search from every trail cell, which stops at the nearest goal, wears the path back to the
/// trails, adds its cells as sources at no cost, and searches on, so each step reuses the work
/// before it. A cell reopens when a new trail brings it nearer (the heap keeps the order: what a
/// new trail improves comes out before what it left stale), so each goal is reached from the
/// trails as they then are. Goals no trail can reach are left off.
fn spanning(
    land: &mut Land,
    (on, costs): (&mut Grid<bool>, &mut Grid<Option<u32>>),
    goals: &[Pos],
) {
    let (w, h) = (land.width(), land.height());
    let index = |p: Pos| (p.y * w + p.x) as usize;
    let at = |i: usize| Pos::new(i as i32 % w, i as i32 / w);
    let mut dist = vec![u32::MAX; (w * h) as usize];
    let mut parent = vec![usize::MAX; (w * h) as usize];
    let mut goal = vec![false; (w * h) as usize];
    let mut left = 0;
    for g in goals {
        if !on[*g] && !goal[index(*g)] {
            goal[index(*g)] = true;
            left += 1;
        }
    }
    let mut heap = BinaryHeap::new();
    for p in land.cells().filter(|p| on[*p]) {
        dist[index(p)] = 0;
        heap.push(Reverse((0, index(p))));
    }
    while left > 0
        && let Some(Reverse((d, i))) = heap.pop()
    {
        if d > dist[i] {
            continue;
        }
        if goal[i] {
            let mut path = Vec::new();
            let mut c = i;
            while dist[c] != 0 {
                path.push(at(c));
                c = parent[c];
            }
            wear(land, &path, on, costs);
            for p in path {
                let j = index(p);
                left -= usize::from(goal[j]);
                goal[j] = false;
                dist[j] = 0;
                heap.push(Reverse((0, j)));
            }
            continue;
        }
        for dir in [Dir::N, Dir::E, Dir::S, Dir::W] {
            let q = at(i).step(dir);
            let Some(step) = costs.get(q).copied().flatten() else {
                continue;
            };
            let next = d.saturating_add(step);
            let j = index(q);
            if next < dist[j] {
                dist[j] = next;
                parent[j] = i;
                heap.push(Reverse((next, j)));
            }
        }
    }
}

/// The two attractors whose walk along the trails `on` most exceeds the way straight between
/// them, if by at least [`DETOUR`] percent of the longest walk along the trails between any two
/// (ties to the first pair in order).
pub(super) fn detour(attractors: &[Pos], on: &Grid<bool>) -> Option<(Pos, Pos)> {
    let (w, h) = (on.width(), on.height());
    let mut best: Option<(u32, (Pos, Pos))> = None;
    let mut longest = 0;
    for (i, &a) in attractors.iter().enumerate() {
        let walk = distances(w, h, a, |p| on[p]);
        for &b in &attractors[i + 1..] {
            let along = walk[b];
            if along == u32::MAX {
                continue;
            }
            longest = longest.max(along);
            let straight = (a.x - b.x).unsigned_abs() + (a.y - b.y).unsigned_abs();
            let saved = along.saturating_sub(straight);
            if best.is_none_or(|(s, _)| saved > s) {
                best = Some((saved, (a, b)));
            }
        }
    }
    let (saved, pair) = best?;
    (saved > 0 && saved * 100 >= DETOUR * longest).then_some(pair)
}
