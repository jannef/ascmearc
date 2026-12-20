//! A creature's patrol route ([`Patrol`], `Actor::patrol`), kept small (#3354): nearly every
//! creature walks one, and the generated ones are 18 steps at most (`mapgen::out_and_back`). A
//! route of up to [`SHORT`] steps is kept inline, three bits a step in one word, with its length
//! and the next step beside it: 16 bytes and no allocation. A longer one (a town's walk in level
//! data) is boxed. Either reads and compares the same, and saves as it is held.

use crate::geom::Dir;
use serde::{Deserialize, Serialize};

/// Most steps a route kept inline holds: three bits each in a `u64`.
const SHORT: usize = 21;

/// A fixed, looping patrol route: what a creature does while no hostile is about. Never empty.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patrol(Route);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Route {
    /// Up to [`SHORT`] steps, the first in the lowest bits; `len` of them, `step` the next.
    Short { dirs: u64, len: u8, step: u8 },
    /// Any longer route.
    Long(Box<Long>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Long {
    dirs: Box<[Dir]>,
    step: usize,
}

impl Patrol {
    /// The route `dirs`, its first step next; `None` for no steps.
    pub fn new(dirs: &[Dir]) -> Option<Self> {
        if dirs.is_empty() {
            return None;
        }
        Some(Self(if dirs.len() <= SHORT {
            let bits = (dirs.iter().rev()).fold(0u64, |bits, &d| bits << 3 | d as u64);
            Route::Short {
                dirs: bits,
                len: dirs.len() as u8,
                step: 0,
            }
        } else {
            Route::Long(Box::new(Long {
                dirs: dirs.into(),
                step: 0,
            }))
        }))
    }

    /// How many steps the route has.
    pub fn len(&self) -> usize {
        match &self.0 {
            Route::Short { len, .. } => usize::from(*len),
            Route::Long(long) => long.dirs.len(),
        }
    }

    /// Never: a patrol has a step (clippy asks for it beside [`Patrol::len`]).
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The index of the next step to take.
    pub fn step(&self) -> usize {
        match &self.0 {
            Route::Short { step, .. } => usize::from(*step),
            Route::Long(long) => long.step,
        }
    }

    /// Step `i` of the route (taken modulo its length).
    pub fn dir(&self, i: usize) -> Dir {
        let i = i % self.len();
        match &self.0 {
            Route::Short { dirs, .. } => Dir::ALL[(dirs >> (3 * i) & 7) as usize],
            Route::Long(long) => long.dirs[i],
        }
    }

    /// The next step to take.
    pub fn next(&self) -> Dir {
        self.dir(self.step())
    }

    /// Its steps, in order.
    pub fn dirs(&self) -> impl Iterator<Item = Dir> + '_ {
        (0..self.len()).map(|i| self.dir(i))
    }

    /// Moves on by `steps` taken, round the loop.
    pub fn advance(&mut self, steps: usize) {
        let next = (self.step() + steps) % self.len();
        match &mut self.0 {
            Route::Short { step, .. } => *step = next as u8,
            Route::Long(long) => long.step = next,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Dir::{E, N, NE, S, SW, W};

    /// A route of any length keeps its steps and its place, moves round the loop, and reads back
    /// from its save as itself: inline up to 21 steps, boxed past them.
    #[test]
    fn a_route_reads_moves_and_saves_as_its_steps() {
        for len in [1, 2, 20, 21, 22, 116] {
            let route: Vec<Dir> = (0..len).map(|i| [E, SW, N, NE, S, W][i % 6]).collect();
            let mut patrol = Patrol::new(&route).expect("a route");
            patrol.advance(len - 1);
            assert_eq!(patrol.dirs().collect::<Vec<_>>(), route, "{len}");
            assert_eq!(matches!(patrol.0, Route::Short { .. }), len <= SHORT);
            assert_eq!((patrol.next(), patrol.step()), (route[len - 1], len - 1));
            patrol.advance(2);
            let step = (len + 1) % len;
            assert_eq!(patrol.step(), step);
            let bytes = postcard::to_allocvec(&patrol).expect("writes");
            assert_eq!(
                postcard::from_bytes::<Patrol>(&bytes).expect("reads"),
                patrol
            );
        }
        assert_eq!(Patrol::new(&[]), None);
    }

    /// A patrol route of up to 21 steps is kept in the actor itself, its step beside it (#3354): 16
    /// bytes and no allocation, where a `Vec` and a `usize` took 32 and a heap chunk.
    #[test]
    fn a_patrol_route_is_kept_inline() {
        assert!(std::mem::size_of::<Option<Patrol>>() <= 16);
    }
}
