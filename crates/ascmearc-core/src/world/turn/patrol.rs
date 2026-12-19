//! A creature's patrol route ([`Patrol`], `Actor::patrol`), kept small (#3354): nearly every
//! creature walks one, and the generated ones are 18 steps at most (`mapgen::out_and_back`). A
//! route of up to [`SHORT`] steps is kept inline, three bits a step in one word, with its length
//! and the next step beside it: 16 bytes and no allocation. A longer one (a town's walk in level
//! data) is boxed. Either reads, compares, and saves the same: as the list of steps and the index
//! of the next, the bytes a `Vec<Dir>` and a `usize` wrote.

use crate::geom::Dir;
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Most steps a route kept inline holds: three bits each in a `u64`.
const SHORT: usize = 21;

/// A fixed, looping patrol route: what a creature does while no hostile is about. Never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Patrol(Route);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Route {
    /// Up to [`SHORT`] steps, the first in the lowest bits; `len` of them, `step` the next.
    Short { dirs: u64, len: u8, step: u8 },
    /// Any longer route.
    Long(Box<Long>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Long {
    dirs: Box<[Dir]>,
    step: usize,
}

impl Patrol {
    /// The route `dirs`, its first step next; `None` for no steps.
    pub fn new(dirs: &[Dir]) -> Option<Self> {
        Self::at(dirs, 0)
    }

    /// The route `dirs` with step `step` next; `None` for no steps or a step past the end.
    pub fn at(dirs: &[Dir], step: usize) -> Option<Self> {
        if step >= dirs.len() {
            return None;
        }
        Some(Self(if dirs.len() <= SHORT {
            let bits = (dirs.iter().rev()).fold(0u64, |bits, &d| bits << 3 | d as u64);
            Route::Short {
                dirs: bits,
                len: dirs.len() as u8,
                step: step as u8,
            }
        } else {
            Route::Long(Box::new(Long {
                dirs: dirs.into(),
                step,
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

/// Saved as the list of steps and the next one's index: the bytes of a struct of a `Vec<Dir>`
/// and a `usize`.
impl Serialize for Patrol {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        struct Dirs<'a>(&'a Patrol);
        impl Serialize for Dirs<'_> {
            fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.collect_seq(self.0.dirs())
            }
        }
        let mut out = s.serialize_struct("Patrol", 2)?;
        out.serialize_field("route", &Dirs(self))?;
        out.serialize_field("step", &self.step())?;
        out.end()
    }
}

impl<'de> Deserialize<'de> for Patrol {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename = "Patrol")]
        struct Saved {
            route: Vec<Dir>,
            step: usize,
        }
        let saved = Saved::deserialize(d)?;
        Patrol::at(&saved.route, saved.step)
            .ok_or_else(|| serde::de::Error::custom("a patrol's step is past its route's end")) // lang: error
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Dir::{E, N, NE, S, SW, W};

    /// The save form of [`Patrol`] before it was packed (#3354).
    #[derive(Serialize)]
    struct Old {
        route: Vec<Dir>,
        step: usize,
    }

    /// A route of any length keeps its steps and its place, moves round the loop, and saves the
    /// bytes the `Vec` and `usize` it was made of wrote: inline up to 21 steps, boxed past them.
    #[test]
    fn a_route_reads_moves_and_saves_as_its_steps() {
        for len in [1, 2, 20, 21, 22, 116] {
            let route: Vec<Dir> = (0..len).map(|i| [E, SW, N, NE, S, W][i % 6]).collect();
            let mut patrol = Patrol::at(&route, len - 1).expect("a route");
            assert_eq!(patrol.dirs().collect::<Vec<_>>(), route, "{len}");
            assert_eq!(matches!(patrol.0, Route::Short { .. }), len <= SHORT);
            assert_eq!((patrol.next(), patrol.step()), (route[len - 1], len - 1));
            patrol.advance(2);
            let step = (len + 1) % len;
            assert_eq!(patrol.step(), step);
            let old = Old { route, step };
            let bytes = postcard::to_allocvec(&patrol).expect("writes");
            assert_eq!(bytes, postcard::to_allocvec(&old).expect("writes"));
            let json = serde_json::to_string(&patrol).expect("writes");
            assert_eq!(json, serde_json::to_string(&old).expect("writes"));
            assert_eq!(
                postcard::from_bytes::<Patrol>(&bytes).expect("reads"),
                patrol
            );
        }
        assert_eq!(Patrol::new(&[]), None);
        assert!(serde_json::from_str::<Patrol>(r#"{"route":["E"],"step":1}"#).is_err());
    }

    /// A patrol route of up to 21 steps is kept in the actor itself, its step beside it (#3354): 16
    /// bytes and no allocation, where a `Vec` and a `usize` took 32 and a heap chunk.
    #[test]
    fn a_patrol_route_is_kept_inline() {
        assert!(std::mem::size_of::<Option<Patrol>>() <= 16);
    }
}
