//! The plan of a run's world (`docs/design/continuous-world.md` §10.2): on which cells the stairs
//! between the places of `content/plan.rs` stand and the passages between them cross. A function
//! of the content and the seed, worked out as the run starts and never saved.

use super::stairs;
use crate::chunk::Chunk;
use crate::content::{Content, Stair, crossings};
use crate::geom::Pos;
use crate::rng::Rng;

/// A tunnel between two places side by side at one depth.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    /// The ids of the two places, each of which carves its own half (`passage.rs`).
    pub places: (String, String),
    pub z: i32,
    /// The cells it crosses from one place's chunk into the other's by, beside each other.
    pub cells: (Pos, Pos),
}

/// The stairs and passages of a run's world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub stairs: Vec<Stair>,
    pub passages: Vec<Passage>,
}

impl Plan {
    /// The plan of `campaign`'s world in a run of `seed`; `None` for a campaign without one.
    pub fn of_run(content: &Content, campaign: &str, seed: u64) -> Option<Self> {
        let world = content.world_of(campaign)?;
        let mut stairs = world.places().stairs.clone();
        for def in content.dungeons() {
            // The way in, unless a portal is: the Skeul Hir's.
            let mut above = def.above.is_none().then_some(0);
            if world.place(&def.level_id(1)).is_none() {
                continue;
            }
            let floors = stairs::of_branch(content, seed, (def, &def.id));
            for (depth, given) in (1..).zip(floors) {
                let id = def.level_id(depth);
                let Some(place) = world.place(&id) else {
                    break;
                };
                // A castle no site passes for has no stair to share.
                let given = given.unwrap_or_default();
                let (way_in, on) = match def.tower {
                    Some(_) => (given.down, given.up),
                    None => (given.up, given.down),
                };
                let last = depth == def.depth;
                let below = match &def.tower {
                    Some(tower) => Some(tower.top.clone()),
                    None => def.down_to(&id, depth),
                };
                let below = below.filter(|_| last).and_then(|to| world.place(&to));
                let ways = [(way_in, above), (on, below.map(|p| p.z))];
                for (cells, z) in ways {
                    if let Some((cell, z)) = cells.first().zip(z).filter(|(_, z)| *z != place.z) {
                        let cell = Pos::new(place.cells.x + cell.x, place.cells.y + cell.y);
                        stairs.push(Stair::new(cell, z, place.z));
                    }
                }
                above = Some(place.z);
            }
        }
        let passage = |(a, b): &(String, String)| {
            let (from, to) = (world.place(a)?, world.place(b)?);
            let mut rng = Rng::stream(seed, &format!("passage/{a}/{b}"));
            let cells = *rng.pick(&crossings(from.cells, to.cells))?;
            Some(Passage {
                places: (a.clone(), b.clone()),
                z: from.z,
                cells,
            })
        };
        let passages = (world.places().passages.iter())
            .filter_map(passage)
            .collect();
        Some(Self { stairs, passages })
    }

    /// The stairs that stand in chunk `c` at depth `z`, those that only pass it with them.
    pub fn stairs_at(&self, c: Chunk, z: i32) -> impl Iterator<Item = &Stair> {
        let here = move |s: &&Stair| Chunk::of(s.cell) == c && (s.z.0..=s.z.1).contains(&z);
        self.stairs.iter().filter(here)
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
