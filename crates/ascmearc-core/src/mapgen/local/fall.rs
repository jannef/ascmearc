//! The fall: where the overworld's water runs (docs/design/level-generators.md §7.4), the
//! router of streams.
//!
//! Every overworld cell's **fall** is its steps to the nearest river or lake (or other water a
//! swimmer crosses), a breadth-first walk over the hand-made map. Land and road cells carry
//! water, and so do mountains and the volcano (cells neither walkable nor water); a location's
//! cell (stairs), a bridge, a ford, and the pass do not. A cell's **down** is the orthogonal
//! neighbour one step lower, ties by a hash of the seed and the cell, so streams cross sides,
//! never corners.
//!
//! Each carrying cell has a **spring** or not, by a hash of the seed and the cell against its
//! land's `springs` per thousand (`data/lands.toml`; a road cell's land is the one it is made
//! as, mountains the file's `[mountains]`). A stream runs from its spring down, cell to cell, to
//! the water; its width on an edge is the number of springs above it, one to three cells. A
//! swamp cell ends a stream (it spreads into the fen); a cell with nowhere lower ends it in a
//! pond. It is all a pure function of the seed and the overworld, made again for every square
//! (7,200 cells, one hash each), so both squares of an edge read the same stream there.

use crate::content::{Content, Landscape, LevelTemplate};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use std::collections::VecDeque;

/// The widest a stream gets, in cells: three springs above it, or more.
pub(super) const WIDEST: i32 = 3;

/// What an overworld cell is to the fall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    /// A river, a lake: where every stream goes. Its fall is 0.
    Water,
    /// Land, a road, a mountain: water runs across it.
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
    /// The stream ends here in a pond: nowhere is lower.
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
pub(crate) struct Fall {
    ground: Grid<Ground>,
    /// Steps to the nearest water; none if it never gets there.
    #[cfg(test)]
    steps: Grid<Option<u32>>,
    down: Grid<Option<Dir>>,
    spring: Grid<bool>,
    /// The cell ends every stream that reaches it (a swamp).
    ends: Grid<bool>,
    /// Springs at or above the cell.
    springs: Grid<u32>,
}

/// The four sides in the order they are tried.
const SIDES: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];

impl Fall {
    /// The drainage of `overworld` for the run with `seed`.
    pub fn of(content: &Content, overworld: &LevelTemplate, seed: u64) -> Self {
        let terrain = &overworld.terrain;
        let (w, h) = (terrain.width(), terrain.height());
        let lands = content.lands();
        let mut ground = Grid::new(w, h, Ground::Blocked);
        // Each cell's springs per thousand, and whether it ends streams.
        let mut rate = Grid::new(w, h, 0u32);
        let mut ends = Grid::new(w, h, false);
        for (p, t) in terrain.iter() {
            let def = content.terrain(*t);
            let landscape = def.landscape;
            let g = if matches!(landscape, Some(Landscape::River | Landscape::Lake)) || def.swim {
                Ground::Water
            } else if let Some(area) = content.local_area_at(overworld, p) {
                let land = match area.landscape {
                    Landscape::Road => super::road_land(content, overworld, p)
                        .map_or(Landscape::Plains, |(l, _)| l),
                    l => l,
                };
                ends[p] = land == Landscape::Swamp;
                rate[p] = lands.get(land).map_or(0, |d| d.springs);
                Ground::Carries
            } else if !def.walkable && def.stairs.is_none() {
                rate[p] = lands.mountain_springs();
                Ground::Carries
            } else {
                Ground::Blocked
            };
            ground[p] = g;
        }
        // Steps to the water, 4-connected, over the cells that carry it.
        let mut steps: Grid<Option<u32>> = Grid::new(w, h, None);
        let mut queue = VecDeque::new();
        for (p, g) in ground.iter() {
            if *g == Ground::Water {
                steps[p] = Some(0);
                queue.push_back(p);
            }
        }
        while let Some(p) = queue.pop_front() {
            let s = steps[p].unwrap_or(0);
            for d in SIDES {
                let q = p.step(d);
                if ground.get(q) == Some(&Ground::Carries) && steps[q].is_none() {
                    steps[q] = Some(s + 1);
                    queue.push_back(q);
                }
            }
        }
        // Down: the neighbour one step lower, ties by a hash of the cell.
        let mut down: Grid<Option<Dir>> = Grid::new(w, h, None);
        let mut spring = Grid::new(w, h, false);
        for (p, g) in ground.iter() {
            if *g != Ground::Carries {
                continue;
            }
            let cell = (p.x, p.y);
            if let Some(s) = steps[p] {
                let lower: Vec<Dir> = (SIDES.into_iter())
                    .filter(|d| steps.get(p.step(*d)).copied().flatten() == Some(s - 1))
                    .collect();
                if !lower.is_empty() {
                    let k = crate::rng::lattice(seed, "fall_down", 0, cell) % lower.len() as u64;
                    down[p] = Some(lower[k as usize]);
                }
            }
            let roll = crate::rng::lattice(seed, "spring", 0, cell) % 1000;
            spring[p] = !ends[p] && roll < u64::from(rate[p]);
        }
        // Springs above each cell, from the highest cells down.
        let mut springs = Grid::new(w, h, 0u32);
        for (p, s) in spring.iter() {
            if *s {
                springs[p] = 1;
            }
        }
        let mut order: Vec<(u32, Pos)> = (steps.iter())
            .filter_map(|(p, s)| s.filter(|s| *s > 0).map(|s| (s, p)))
            .collect();
        order.sort_by_key(|(s, p)| (std::cmp::Reverse(*s), p.y, p.x));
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
            #[cfg(test)]
            steps,
            down,
            spring,
            ends,
            springs,
        }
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

    /// The streams of the square of overworld cell `p`.
    pub fn at(&self, p: Pos) -> Streams {
        let mut streams = Streams::default();
        if self.ground.get(p) != Some(&Ground::Carries) {
            return streams;
        }
        for d in SIDES {
            let q = p.step(d);
            if self.ground.get(q).is_some() && self.sends(q) && self.down[q] == Some(d.opposite()) {
                streams.inflow.push((d, self.width(q)));
            }
        }
        streams.spring = self.spring[p];
        if self.sends(p) {
            match self.down[p] {
                Some(d) => streams.out = Some((d, self.width(p))),
                None => streams.pond = true,
            }
        }
        streams
    }

    /// The cell's steps to the nearest water, if it gets there.
    #[cfg(test)]
    pub fn steps(&self, p: Pos) -> Option<u32> {
        self.steps.get(p).copied().flatten()
    }

    /// The cell's way down, if it has one.
    #[cfg(test)]
    pub fn down(&self, p: Pos) -> Option<Dir> {
        self.down.get(p).copied().flatten()
    }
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
                            assert_eq!(fall.steps(next).map(|s| s + 1), fall.steps(q));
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
            if def.stairs.is_some() {
                assert_eq!(fall.ground[p], Ground::Blocked, "{p} {}", def.id);
                assert!(!fall.at(p).any());
            }
            if def.id == "mountains" {
                assert_eq!(fall.ground[p], Ground::Carries, "{p}");
            }
            if def.id == "river" || def.id == "lake" {
                assert_eq!(fall.steps(p), Some(0));
            }
        }
    }

    #[test]
    fn the_fall_is_the_same_for_every_square_and_ties_follow_the_seed() {
        let (a, _) = fall("ascmearc", 7);
        let (b, _) = fall("ascmearc", 7);
        let (c, overworld) = fall("ascmearc", 8);
        assert!(a.down == b.down && a.spring == b.spring && a.springs == b.springs);
        let differ = (overworld.terrain.iter()).filter(|(p, _)| a.down(*p) != c.down(*p));
        assert!(differ.count() > 50, "another seed breaks ties its own way");
        assert!(a.steps == c.steps, "the fall itself is the map's");
    }

    #[test]
    fn streams_cross_some_squares_not_most() {
        // The springs per land (`data/lands.toml`) are tuned for this share of the squares with
        // a stream: the brooks they replace were in about one square in four.
        for campaign in ["showcase", "ascmearc"] {
            let (mut squares, mut wet, mut wide) = (0, 0, 0);
            for seed in 0..4 {
                let (fall, overworld) = fall(campaign, seed);
                for (p, _) in overworld.terrain.iter() {
                    if CONTENT.local_area_at(overworld, p).is_none() {
                        continue;
                    }
                    squares += 1;
                    let at = fall.at(p);
                    wet += usize::from(at.any());
                    wide += usize::from(at.out.is_some_and(|(_, w)| w == WIDEST));
                }
            }
            println!("{campaign}: {wet} of {squares} squares with a stream, {wide} at the widest");
            assert!(
                (squares / 8..squares * 2 / 5).contains(&wet),
                "{campaign}: {wet} of {squares}"
            );
            assert!(wide > 0, "{campaign}: streams meet and grow");
        }
    }
}
