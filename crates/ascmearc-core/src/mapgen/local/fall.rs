//! The fall: where the overworld's water runs (docs/design/level-generators.md §7.4), the
//! router of streams.
//!
//! Water runs downhill. Every overworld cell has an **elevation**, integers: a river or a lake
//! (or other water a swimmer crosses) 0; a land cell somewhere in its land's `elevation` range
//! (`data/lands.toml`; a road cell's land is the one it is made as), rising away from the water:
//! its place in the range is a slope summed along the shortest way over the land to the water,
//! steeper or gentler by the world `elevation` field (octaves spanning many squares), so the
//! ground rises smoothly from square to square and only a lower land walled in by a higher one
//! makes a hollow; a mountain or the volcano the file's `[mountains]`
//! elevation at the foot of its range (beside land or water), `rise` more for each cell further
//! in, so above every land. A location's cell (stairs; not a steading's, whose square is made
//! like a road's), a bridge, a ford, and the pass carry no water: it goes round them.
//!
//! The **fall** is a priority flood from the water: cells are taken lowest first (ties by a hash
//! of the seed and the cell), each reached from the lowest of its neighbours, its water **level**
//! the higher of its own elevation and that neighbour's level, so a dip fills to where it spills
//! and its water runs on from there: a square in a filled hollow shows that standing water as a
//! pond its stream runs through, so no stream is ever seen to climb. A cell's **down** is that neighbour, an orthogonal one, so
//! streams cross sides, never corners, and water never runs to a higher level. Only from the
//! land into the mountains does it never run: a valley walled in by them fills to a pond, where
//! its streams end, as they do in a cell the water never reaches. So the mountains' water comes
//! down onto the land and the land's never goes back up.
//!
//! Each carrying cell has a **spring** or not, by a hash of the seed and the cell against its
//! land's `springs` per thousand (mountains the file's `[mountains]`). A stream runs from its
//! spring down, cell to cell, to the water; its width on an edge is the number of springs above it,
//! one to three cells. A swamp cell ends a stream (it spreads into the fen). It is all a pure
//! function of the seed and the overworld, so both squares of an edge read the same stream there. A
//! hand-made level placed on the surface with a **watercourse** (`content::Watercourse`, #3602: its
//! running water off two edges of its map) makes its square, a location's that carries nothing
//! otherwise, carry water as the land it is made as, its flood linked so the water comes in by the
//! watercourse's upstream side and leaves by the other: the square is reached from the square
//! downstream alone and reaches only the one upstream, the watercourse's head, which nothing else
//! reaches and which has a spring, so the watercourse is always fed, and runs on to the water. A
//! run of the world makes it once, as the world is made or loaded (`World`'s, not state;
//! `world/levels/surface.rs`), and hands it to whatever makes its squares (#3415); a local area of
//! the map makes its own.

use crate::content::{Content, Landscape, LevelTemplate};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

/// The widest a stream gets, in cells: three springs above it, or more.
pub(super) const WIDEST: i32 = 3;

/// What an overworld cell is to the fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    /// A river, a lake: where every stream goes. Its fall is 0.
    Water,
    /// Land, a road, a mountain: water runs across it, downhill.
    Carries,
    /// A location, a bridge, a ford, the pass: water goes round.
    Blocked,
}

/// The streams of one square: where they cross its sides, and what begins or ends in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Streams {
    /// Streams coming in, by the side they cross and their width.
    pub inflow: Vec<(Dir, i32)>,
    /// The stream going out, by its side and width: none where the square ends it, or has none.
    pub out: Option<(Dir, i32)>,
    /// A stream rises here.
    pub spring: bool,
    /// The water stands here in a pond: the stream ends in it (nowhere is lower), or the square
    /// lies in a hollow filled to where it spills and the stream runs through it and on out.
    pub pond: bool,
}

impl Streams {
    /// Whether any stream runs here.
    #[cfg(test)]
    pub fn any(&self) -> bool {
        self.spring || self.out.is_some() || !self.inflow.is_empty()
    }
}

/// The overworld's drainage for one run.
#[derive(Debug, PartialEq)]
pub(crate) struct Fall {
    ground: Grid<Ground>,
    /// Each cell's elevation: water 0, land above, mountains highest; none where it carries no
    /// water.
    elevation: Grid<Option<i32>>,
    /// Each cell's water level: its elevation, or in a dip filled to where it spills, that.
    level: Grid<Option<i32>>,
    /// The neighbour the cell's water runs to, never higher; none where it ends in a pond.
    down: Grid<Option<Dir>>,
    spring: Grid<bool>,
    /// The cell ends every stream that reaches it (a swamp).
    ends: Grid<bool>,
    /// Springs at or above the cell.
    springs: Grid<u32>,
}

/// A placed level's watercourse (`content::Watercourse`): its square, the side its water comes in
/// by, and the side it leaves by.
type Watercourse = (Pos, Dir, Dir);

/// The four sides in the order they are tried.
const SIDES: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];

impl Fall {
    /// The drainage of campaign `campaign`'s overworld for the run with `seed`: what the world's
    /// squares are made with ([`crate::mapgen::square_terrain`]). `None` for a campaign with no
    /// overworld.
    pub fn of_world(content: &Content, campaign: &str, seed: u64) -> Option<Self> {
        let overworld = content.overworld_of(campaign)?;
        // The watercourses of the levels placed on the surface: each square's, and its sides in and
        // out.
        let watercourses: Vec<Watercourse> = (content.world_of(campaign).into_iter())
            .flat_map(|w| w.levels())
            .filter_map(|(c, id)| {
                let watercourse = content.watercourse(id, content.level(id)?).ok()??;
                Some((Pos::new(c.x, c.y), watercourse.into.0, watercourse.out.0))
            })
            .collect();
        Some(Self::with_watercourses(
            content,
            overworld,
            seed,
            &watercourses,
        ))
    }

    /// The drainage of `overworld` for the run with `seed`.
    pub fn of(content: &Content, overworld: &LevelTemplate, seed: u64) -> Self {
        Self::with_watercourses(content, overworld, seed, &[])
    }

    /// [`Fall::of`], the placed levels' `watercourses` run through their squares (module docs).
    fn with_watercourses(
        content: &Content,
        overworld: &LevelTemplate,
        seed: u64,
        watercourses: &[Watercourse],
    ) -> Self {
        let terrain = &overworld.terrain;
        let (w, h) = (terrain.width(), terrain.height());
        let lands = content.lands();
        let mountains = lands.mountains();
        let mut ground = Grid::new(w, h, Ground::Blocked);
        let mut elevation: Grid<Option<i32>> = Grid::new(w, h, None);
        // Each cell's springs per thousand, whether it ends streams, and whether it is a
        // mountain (its elevation from its range, below).
        let mut rate = Grid::new(w, h, 0u32);
        let mut ends = Grid::new(w, h, false);
        let mut mountain = Grid::new(w, h, false);
        let mut range: Grid<Option<(i32, i32)>> = Grid::new(w, h, None);
        for (p, t) in terrain.iter() {
            let def = content.terrain(*t);
            let g = if Self::water_at(content, overworld, p) {
                elevation[p] = Some(0);
                Ground::Water
            } else if let Some(land) = Self::land_at(content, overworld, p) {
                ends[p] = land == Landscape::Swamp;
                let def = lands.get(land);
                rate[p] = def.map_or(0, |d| d.springs);
                range[p] = Some(def.map_or((1, 1), |d| d.elevation));
                Ground::Carries
            } else if !def.walkable && def.stairs.is_none() {
                rate[p] = mountains.springs;
                mountain[p] = true;
                Ground::Carries
            } else {
                Ground::Blocked
            };
            ground[p] = g;
        }
        // A watercourse's square carries water as the land it is made as (#3602).
        for &(p, _, _) in watercourses {
            let land =
                super::road_land(content, overworld, p).map_or(Landscape::Plains, |(l, _)| l);
            range[p] = Some(lands.get(land).map_or((1, 1), |d| d.elevation));
            ground[p] = Ground::Carries;
        }
        // The land rises away from the water: each cell's place in its land's range is the
        // slope summed along the shortest way to the water over the land, so every land cell
        // has a neighbour on that way no higher in its own land and only a lower land walled in
        // by a higher one makes a hollow. A cell the way never reaches stands at the top.
        let mut rise: Grid<Option<i32>> = Grid::new(w, h, None);
        let mut queue = VecDeque::new();
        for (p, g) in ground.iter() {
            if *g == Ground::Water {
                rise[p] = Some(0);
                queue.push_back(p);
            }
        }
        while let Some(p) = queue.pop_front() {
            let below = rise[p].unwrap_or(0);
            for side in SIDES {
                let q = p.step(side);
                if range.get(q).is_some_and(|r| r.is_some()) && rise[q].is_none() {
                    rise[q] = Some((below + slope(seed, q)).min(super::noise::MAX));
                    queue.push_back(q);
                }
            }
        }
        for (p, r) in range.iter() {
            if let Some((lo, hi)) = *r {
                let place = rise[p].unwrap_or(super::noise::MAX);
                elevation[p] = Some(lo + (hi - lo) * place / super::noise::MAX);
            }
        }
        // A range rises inwards: steps from the land or water beside it, over its cells. A
        // mountain never reached (walled in by locations) carries nothing.
        let mut queue = VecDeque::new();
        for (p, e) in elevation.iter() {
            if e.is_some() {
                queue.push_back((p, 0));
            }
        }
        while let Some((p, d)) = queue.pop_front() {
            for side in SIDES {
                let q = p.step(side);
                if mountain.get(q) == Some(&true) && elevation[q].is_none() {
                    elevation[q] = Some(mountains.elevation + mountains.rise * d);
                    queue.push_back((q, d + 1));
                }
            }
        }
        for (p, m) in mountain.iter() {
            if *m && elevation[p].is_none() {
                ground[p] = Ground::Blocked;
                rate[p] = 0;
            }
        }
        // The priority flood from the water: lowest first, each cell reached from the lowest
        // of its neighbours, its level never below theirs.
        let tie = |p: Pos| crate::rng::lattice(seed, "fall_down", 0, (p.x, p.y));
        let mut level: Grid<Option<i32>> = Grid::new(w, h, None);
        let mut from: Grid<Option<Dir>> = Grid::new(w, h, None);
        let mut heap = BinaryHeap::new();
        for (p, g) in ground.iter() {
            if *g == Ground::Water {
                level[p] = Some(0);
                heap.push(Reverse((0, tie(p), p.y, p.x)));
            }
        }
        // Each cell's place in the flood: the order the springs are counted in.
        let mut taken = Grid::new(w, h, 0usize);
        let mut n = 0;
        // A watercourse's square is reached from the square its water leaves to alone, and reaches
        // only the one its water comes from, its head, which nothing else reaches: so the head's
        // water runs down through the watercourse and out.
        let link = |p: Pos, q: Pos| {
            (watercourses.iter()).all(|&(r, into, out)| {
                (q != r || p == r.step(out))
                    && (p != r || q == r.step(into))
                    && (q != r.step(into) || p == r)
            })
        };
        while let Some(Reverse((l, _, y, x))) = heap.pop() {
            let p = Pos::new(x, y);
            n += 1;
            taken[p] = n;
            for side in SIDES {
                let q = p.step(side);
                if ground.get(q) == Some(&Ground::Carries) && level[q].is_none() && link(p, q) {
                    let lq = l.max(elevation[q].unwrap_or(l));
                    level[q] = Some(lq);
                    from[q] = Some(side.opposite());
                    heap.push(Reverse((lq, tie(q), q.y, q.x)));
                }
            }
        }
        // Down: the flood's way, which never climbs, except from the land up into the
        // mountains: a valley walled in by them fills to a pond.
        let mut down: Grid<Option<Dir>> = Grid::new(w, h, None);
        let mut spring = Grid::new(w, h, false);
        for (p, g) in ground.iter() {
            if *g != Ground::Carries {
                continue;
            }
            down[p] = from[p].filter(|d| mountain[p] || !mountain[p.step(*d)]);
            let roll = crate::rng::lattice(seed, "spring", 0, (p.x, p.y)) % 1000;
            spring[p] = !ends[p] && roll < u64::from(rate[p]);
        }
        // A watercourse's head has a spring, so its water always runs.
        for &(r, into, _) in watercourses {
            let head = r.step(into);
            if ground.get(head) == Some(&Ground::Carries) && !ends[head] {
                spring[head] = true;
            }
        }
        // Springs above each cell, the flood's last cells first: each runs to an earlier one.
        let mut springs = Grid::new(w, h, 0u32);
        for (p, s) in spring.iter() {
            if *s {
                springs[p] = 1;
            }
        }
        let mut order: Vec<(usize, Pos)> = (ground.iter())
            .filter(|(_, g)| **g == Ground::Carries)
            .map(|(p, _)| (taken[p], p))
            .collect();
        order.sort_by_key(|(t, _)| Reverse(*t));
        for (_, p) in order {
            let n = springs[p];
            if n == 0 || ends[p] {
                continue;
            }
            if let Some(d) = down[p] {
                let q = p.step(d);
                if ground[q] == Ground::Carries {
                    springs[q] += n;
                }
            }
        }
        Self {
            ground,
            elevation,
            level,
            down,
            spring,
            ends,
            springs,
        }
    }

    /// Whether overworld cell `p` is water to the fall: a river, a lake, or other water a
    /// swimmer crosses, where every stream goes.
    pub fn water_at(content: &Content, overworld: &LevelTemplate, p: Pos) -> bool {
        overworld.terrain.get(p).is_some_and(|t| {
            let def = content.terrain(*t);
            matches!(def.landscape, Some(Landscape::River | Landscape::Lake)) || def.swim
        })
    }

    /// The land overworld cell `p` carries water as, if it is a square of land and not water: its
    /// landscape, a road's the land it is made as. A swamp's ends every stream.
    pub fn land_at(content: &Content, overworld: &LevelTemplate, p: Pos) -> Option<Landscape> {
        if Self::water_at(content, overworld, p) {
            return None;
        }
        Some(match content.local_area_at(overworld, p)?.landscape {
            Landscape::Road => {
                super::road_land(content, overworld, p).map_or(Landscape::Plains, |(l, _)| l)
            }
            l => l,
        })
    }

    /// Whether a stream leaves `p` on its way down: it carries water, has springs above it, and
    /// does not end them.
    fn sends(&self, p: Pos) -> bool {
        self.ground.get(p) == Some(&Ground::Carries) && !self.ends[p] && self.springs[p] > 0
    }

    /// The width of the stream that leaves `p`.
    fn width(&self, p: Pos) -> i32 {
        (self.springs[p] as i32).min(WIDEST)
    }

    /// The streams of the square of overworld cell `p`: of water (a river's square, land with
    /// the river through it, #3433), only the streams that run into it.
    pub fn at(&self, p: Pos) -> Streams {
        let mut streams = Streams::default();
        let ground = self.ground.get(p);
        if ground != Some(&Ground::Carries) && ground != Some(&Ground::Water) {
            return streams;
        }
        for d in SIDES {
            let q = p.step(d);
            if self.ground.get(q).is_some() && self.sends(q) && self.down[q] == Some(d.opposite()) {
                streams.inflow.push((d, self.width(q)));
            }
        }
        if ground == Some(&Ground::Water) {
            return streams;
        }
        streams.spring = self.spring[p];
        if self.sends(p) {
            match self.down[p] {
                Some(d) => {
                    streams.out = Some((d, self.width(p)));
                    streams.pond = self.filled(p);
                }
                None => streams.pond = true,
            }
        }
        streams
    }

    /// Whether `p` lies in a filled hollow: its water level stands above its own ground, so the
    /// water it sends on spills over a higher neighbour's ground.
    fn filled(&self, p: Pos) -> bool {
        matches!((self.level[p], self.elevation[p]), (Some(l), Some(e)) if l > e)
    }

    /// The cell's elevation, if it carries water or is water.
    #[cfg(test)]
    pub fn elevation(&self, p: Pos) -> Option<i32> {
        self.elevation.get(p).copied().flatten()
    }

    /// The cell's water level (its elevation, a dip filled to where it spills), if water
    /// reaches it from the rivers and lakes.
    #[cfg(test)]
    pub fn level(&self, p: Pos) -> Option<i32> {
        self.level.get(p).copied().flatten()
    }

    /// The cell's way down, if it has one.
    #[cfg(test)]
    pub fn down(&self, p: Pos) -> Option<Dir> {
        self.down.get(p).copied().flatten()
    }
}

/// The world `elevation` field's octaves, lattice steps in squares (each a square tall and wide)
/// and weights: spanning many squares, so the ground's steepness changes smoothly from one square
/// to the next.
const ELEVATION: &[(i32, i32)] = &[(6, 3), (3, 1)];

/// The lattice the world `elevation` field is read on, a map cell to each 80 × 40 of it: the
/// field's own grain, laid down when squares were that size, which no square's size changes
/// (the slopes, and so every square's streams, stay as they were).
const ELEVATION_CELL: (i32, i32) = (80, 40);

/// How far up its land's range (in [`super::noise::MAX`]ths) the ground climbs from the
/// neighbour nearer the water into overworld cell `p`: 20 to 104, steeper where the world
/// `elevation` field at the middle of its square is high, so a land's ground reaches the top of
/// its range some 10 to 50 squares from the water.
fn slope(seed: u64, p: Pos) -> i32 {
    let (w, h) = ELEVATION_CELL;
    let world = super::noise::World {
        seed,
        origin: Pos::new(p.x * w + w / 2, p.y * h + h / 2),
    };
    // A lattice step is in rows, and spans twice as many columns: a square is `h` rows, `w = 2h`
    // columns.
    let octaves: Vec<(i32, i32)> = ELEVATION.iter().map(|&(s, k)| (s * h, k)).collect();
    (world.field("elevation", 1, 1, &octaves)[Pos::new(0, 0)] + 250) / 12
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;

    fn fall(campaign: &str, seed: u64) -> (Fall, &'static LevelTemplate) {
        let overworld = CONTENT.overworld_of(campaign).expect("an overworld");
        (Fall::of(&CONTENT, overworld, seed), overworld)
    }

    #[test]
    fn every_stream_runs_down_to_water_a_swamp_or_a_pond() {
        for campaign in ["showcase", "ascmearc"] {
            for seed in 0..4 {
                let (fall, overworld) = fall(campaign, seed);
                let (w, h) = (overworld.terrain.width(), overworld.terrain.height());
                let mut springs = 0;
                for y in 0..h {
                    for x in 0..w {
                        let p = Pos::new(x, y);
                        let at = fall.at(p);
                        if !at.spring {
                            continue;
                        }
                        springs += 1;
                        // Follow it down: one step lower each time, the width never shrinking.
                        let (mut q, mut width) = (p, 1);
                        loop {
                            let here = fall.at(q);
                            let Some((d, out)) = here.out else {
                                let wet = fall.ends[q] || here.pond;
                                assert!(wet, "{campaign} {seed}: {p} stops at {q}");
                                break;
                            };
                            assert!(out >= width && out <= WIDEST, "{q}: {out} after {width}");
                            let next = q.step(d);
                            // Water runs downhill: never into a higher cell (a dip it runs
                            // through is filled to where it spills).
                            let (from, to) = (fall.level(q), fall.level(next));
                            assert!(
                                to <= from,
                                "{campaign} {seed}: {q} {from:?} to {next} {to:?}"
                            );
                            if fall.ground[next] == Ground::Water {
                                break;
                            }
                            // The cell below takes it in on the facing side, as wide.
                            let below = fall.at(next);
                            assert!(below.inflow.contains(&(d.opposite(), out)), "{next}");
                            (q, width) = (next, out);
                        }
                    }
                }
                assert!(springs > 20, "{campaign} {seed}: {springs} springs");
            }
        }
    }

    #[test]
    fn locations_carry_no_water_and_mountains_do() {
        let (fall, overworld) = fall("ascmearc", 1);
        for (p, t) in overworld.terrain.iter() {
            let def = CONTENT.terrain(*t);
            // A steading's square is made like a road's (`steading.rs`), so it carries water.
            if def.stairs.is_some() && def.local.is_none() {
                assert_eq!(fall.ground[p], Ground::Blocked, "{p} {}", def.id);
                assert!(!fall.at(p).any());
            }
            if def.id == "mountains" {
                assert_eq!(fall.ground[p], Ground::Carries, "{p}");
            }
            if def.id == "river" || def.id == "lake" {
                assert_eq!(fall.elevation(p), Some(0));
            }
        }
    }

    #[test]
    fn the_fall_is_the_same_for_the_same_seed() {
        let (a, _) = fall("ascmearc", 7);
        let (b, _) = fall("ascmearc", 7);
        assert!(a.down == b.down && a.spring == b.spring && a.springs == b.springs);
    }

    /// The land's elevation varies by the world `height` field, so by the seed too; the water
    /// and the mountains are the map's alone.
    #[test]
    fn the_waters_and_the_mountains_elevation_is_the_maps_alone() {
        let (a, _) = fall("ascmearc", 7);
        let (c, overworld) = fall("ascmearc", 8);
        for (p, t) in overworld.terrain.iter() {
            if CONTENT.local_area_at(overworld, p).is_none() {
                let id = &CONTENT.terrain(*t).id;
                assert_eq!(a.elevation(p), c.elevation(p), "{p} {id}");
            }
        }
    }

    /// Water only ever runs to lower ground (#2781): a stream that steps from one land square up
    /// into a higher one does so only out of a filled hollow, a square whose water level stands
    /// above its own ground, and that square shows the standing water as a pond the stream runs
    /// through.
    #[test]
    fn no_stream_climbs_but_out_of_a_pond() {
        for campaign in ["showcase", "ascmearc"] {
            for seed in 0..2 {
                let (fall, overworld) = fall(campaign, seed);
                let area = |p: Pos| CONTENT.local_area_at(overworld, p).is_some();
                for (q, _) in overworld.terrain.iter() {
                    let at = fall.at(q);
                    let Some((d, _)) = at.out else { continue };
                    let next = q.step(d);
                    if !area(q) || !area(next) {
                        continue;
                    }
                    let (from, to) = (fall.elevation(q), fall.elevation(next));
                    let climbs = to > from;
                    assert!(
                        !climbs || at.pond,
                        "{campaign} {seed}: {q} {from:?} climbs to {next} {to:?} with no pond"
                    );
                }
            }
        }
    }

    /// Every stream that rises in the mountains comes down onto the land, and from there runs
    /// on downhill to the water, a swamp, or a pond in a land square; once on the land it never
    /// climbs back into the mountains (#2781).
    #[test]
    fn mountain_springs_come_down_onto_the_land() {
        for campaign in ["showcase", "ascmearc"] {
            for seed in 0..2 {
                let (fall, overworld) = fall(campaign, seed);
                let area = |p: Pos| CONTENT.local_area_at(overworld, p).is_some();
                for (p, _) in overworld.terrain.iter() {
                    if area(p) || fall.ground[p] != Ground::Carries || !fall.spring[p] {
                        continue;
                    }
                    let (mut q, mut on_land) = (p, false);
                    loop {
                        on_land |= area(q);
                        if fall.ends[q] {
                            break;
                        }
                        let Some(d) = fall.down(q) else {
                            let pond = area(q) && fall.at(q).pond;
                            assert!(pond, "{campaign} {seed}: {p}'s stream stops at {q}");
                            break;
                        };
                        let next = q.step(d);
                        if fall.ground[next] == Ground::Water {
                            break;
                        }
                        let back = on_land && !area(next);
                        assert!(!back, "{campaign} {seed}: {p}'s stream climbs into {next}");
                        q = next;
                    }
                }
            }
        }
    }
}
