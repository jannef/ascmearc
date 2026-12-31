//! The plan of a run's world (`docs/design/continuous-world.md` §10.2): on which cells the stairs
//! between the places of `content/plan.rs` stand and the passages between them cross. A function
//! of the content and the seed, worked out as the run starts and never saved.

use super::local::Fall;
use super::{GenError, Shape, Terrain, fill, passage, square_terrain, stairs};
use crate::chunk::{CHUNK, Chunk};
use crate::content::{
    AIR, Content, Placed, Placement, Stair, centred, crossings, parse_local_area, parse_rock,
    turned_template,
};
use crate::geom::Pos;
use crate::rng::Rng;

/// The lay of a run's world, all its chunks' terrain is made from besides the content and the seed.
#[derive(Debug, PartialEq)]
pub(crate) struct Lay {
    pub fall: Fall,
    /// Empty for a campaign with no world.
    pub plan: Plan,
}

impl Lay {
    /// `None` for a campaign with no overworld.
    pub fn of_run(content: &Content, campaign: &str, seed: u64) -> Option<Self> {
        Some(Self {
            fall: Fall::of_world(content, campaign, seed)?,
            plan: Plan::of_run(content, campaign, seed).unwrap_or_default(),
        })
    }

    /// The terrain of what lies in a chunk, by its key `id` ([`Content::world_square`]): a place
    /// over several chunks is made whole, in the rock of them all.
    pub fn terrain(
        &self,
        content: &Content,
        at: (&str, u64),
        id: &str,
    ) -> Result<Terrain, GenError> {
        let place = (content.world_of(at.0)).and_then(|w| w.place(id));
        match (parse_rock(id), place) {
            (Some((c, z)), _) if z != 0 => fill::deep_rock(content, at, (c, z), &self.plan),
            (_, Some(place)) if place.z != 0 => self.place(content, at, (id, place)),
            _ if id == AIR => fill::open_air(content, at.1),
            _ => {
                let pos = parse_local_area(id);
                let way_in = pos.and_then(|p| self.plan.way_in(p));
                // A branch's floor on the land, which grows round it.
                let floor = pos.and_then(|p| content.placed_at(at.0, Chunk::new(p.x, p.y)));
                let floor = match floor {
                    Some(Placed::Floor(id)) => {
                        Some(super::terrain(content, at, id, None, Shape::default())?)
                    }
                    _ => None,
                };
                let map = floor.as_ref().map(Terrain::template);
                let land = (&self.fall, way_in, map);
                let land = square_terrain(content, at, id, (CHUNK, CHUNK), land)?;
                let Some(floor) = floor else {
                    return Ok(land);
                };
                let map = &floor.template().terrain;
                let corner = centred((CHUNK, CHUNK), (map.width(), map.height()));
                Ok(floor.standing_in(land, corner))
            }
        }
    }

    /// The chunks of place `id` under or above the map, which lies at `place`: a floor of a branch
    /// or a hand-made level, in the rock or the air that would be there without it, its tunnels cut
    /// on through the rock.
    fn place(
        &self,
        content: &Content,
        at: (&str, u64),
        (id, place): (&str, &Placement),
    ) -> Result<Terrain, GenError> {
        let mut made = match content.level(id) {
            Some(level) => Terrain::local(at.1, turned_template(level, place.turn), Vec::new()),
            None => super::terrain(content, at, id, content.way_into(id), Shape::default())?,
        };
        let tunnels = passage::open(content, &mut made, (&self.plan, place))?;
        let mut round = fill::round(content, at, place, &self.plan)?;
        fill::cut(content, &mut round, (place.chunk(), &tunnels))?;
        let cells = place.in_chunk().cells;
        Ok(made.laid_in(content, round, Pos::new(cells.x, cells.y)))
    }
}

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
            // The way in, unless a portal is it: the Skeul Hir's.
            let mut above = def.above.is_none().then_some(0);
            if world.place(&def.first_id()).is_none() {
                continue;
            }
            let floors = stairs::of_branch(content, seed, (def, &def.id));
            for (depth, given) in (def.first()..).zip(floors) {
                let id = def.level_id(depth);
                let Some(place) = world.place(&id) else {
                    break;
                };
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

    /// Where in map square `at` the way down into the place under it stands, in the square's own
    /// cells: over that place's `<`. `None` where none leads to a floor the plan holds.
    fn way_in(&self, at: Pos) -> Option<Pos> {
        let c = Chunk::new(at.x, at.y);
        let stair = self.stairs_at(c, 0).find(|s| s.z.0 == 0)?;
        let o = c.origin();
        Some(Pos::new(stair.cell.x - o.x, stair.cell.y - o.y))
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
