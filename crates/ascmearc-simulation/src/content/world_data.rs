//! The world's data: a campaign's `data/world.toml` (docs/design/continuous-world.md §4,
//! docs/dev/overworld.md "The world's data"). The surface is `world:0`: every square of the
//! campaign's overworld map is a chunk of it, (x, y, 0). The file places the hand-made outdoor
//! levels each in its square; the map names the location squares, each holding the entrance of
//! the level its location leads to. Every run of the campaign walks the surface
//! (`world/levels/surface.rs`, `world/levels/walk_map.rs`; the design's O17b).

use super::plan::{Placement, Places};
use super::{
    Content, ContentError, ContentFiles, HiddenLocation, Landscape, LevelTemplate, StairsDir,
    StairsLink, TerrainId, campaign,
};
use crate::chunk::{CHUNK, Chunk};
use crate::geom::{Dir, Pos};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The surface's level id: the world level the walk is on (§3.2).
pub const SURFACE: &str = "world:0";

/// The depth z of world level `id`, `world:z` (§10.1): 0 the surface, 2, 4, ... down, and -2, -4,
/// ... up. `None` for any other id, one at an odd z too: that is the rock or the ceiling between
/// two floors, where nothing is made.
pub fn world_depth(id: &str) -> Option<i32> {
    let z: i32 = id.strip_prefix("world:")?.parse().ok()?;
    (z % 2 == 0 && id == format!("world:{z}")).then_some(z)
}

/// The level id of a rock chunk's record (§3.2, §10.1): underground, wherever it is.
pub const ROCK: &str = "rock";

/// The key of a chunk of open air above the map and the level id of its record (§10.1): the same
/// everywhere.
pub const AIR: &str = "air";

/// The key of the rock chunk at chunk `c` and depth `z`, `rock:x,y,z`: what its terrain is made
/// from (`mapgen/fill.rs`), never its record's id, which is [`ROCK`].
pub fn rock_id(c: Chunk, z: i32) -> String {
    format!("{ROCK}:{},{},{z}", c.x, c.y)
}

/// The chunk and depth of a rock chunk's key `rock:x,y,z` ([`rock_id`]).
pub fn parse_rock(id: &str) -> Option<(Chunk, i32)> {
    let rest = id.strip_prefix(ROCK)?.strip_prefix(':')?;
    let mut parts = rest.split(',').map(|n| n.parse::<i32>().ok());
    let (x, y, z) = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some((Chunk::new(x, y), z))
}

/// The land a placed level keeps on every side of its chunk:
/// the rim (1), a road port's stub (3), a road two cells wide along the level (2), the cleared
/// ring beside a road (1), and one spare (1). A placed level is at most `CHUNK - 2 × MARGIN`
/// across, 104 × 104.
pub const MARGIN: i32 = 8;

/// The water terrains no placed level may have on its edge but as its watercourse
/// ([`Watercourse`]): the land beyond knows nothing of any other.
const WATER: [&str; 4] = ["water", "deep_water", "shallow_water", "running_water"];

/// A placed level's **watercourse**: its running water off two edges of its map, in by
/// one and out by the other as the map's flow runs. It is the course of the river the overworld
/// map runs into its square and on out of it (`mapgen/local/course.rs`), so the river runs on
/// through the level as the level's own water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Watercourse {
    /// The end the water comes in by: its side and its first cell on the map's edge.
    pub into: (Dir, Pos),
    /// The end it leaves by.
    pub out: (Dir, Pos),
}

/// What a square of the surface holds besides its land, stamped as the square is made
/// (docs/design/continuous-world.md §9.3, §9.4; `mapgen/local/placed.rs`).
#[derive(Clone, Copy, Debug)]
pub enum Placed<'a> {
    /// A hand-made level, stamped centred: its id and its map.
    Level(&'a str, &'a LevelTemplate),
    /// A branch's first floor, stamped centred: its id. The location's way in is a gate in its wall
    /// (a castle that climbs), or a cave's mouth or a hand-drawn place (a branch's entrance).
    Floor(&'a str),
    /// A location's entrance: the map's stairs there.
    Entrance(&'a StairsLink),
    /// A hidden location's entrance, plain ground until revealed.
    Hidden(&'a HiddenLocation),
}

/// The top-left cell of a `size` level stamped centred in a `square` (a chunk, `CHUNK` across).
pub fn centred(square: (i32, i32), size: (i32, i32)) -> Pos {
    Pos::new((square.0 - size.0) / 2, (square.1 - size.1) / 2)
}

/// What the walk makes of a square of the map with no local area (§9.2): the fill, rock, a
/// crossing, or the pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fill {
    /// A lake: deep water.
    Water,
    /// A river: land with the river through it as a band (`mapgen/local/course.rs`).
    River,
    /// The mountains or the volcano: a rock chunk at surface level.
    Rock,
    /// A bridge or a ford: the river with the road across it, laid as this terrain over the
    /// water (the map terrain's `crossing`; `mapgen/local/crossing.rs`).
    Crossing(TerrainId),
    /// The pass: rock with a way of this ground cut through it (the map terrain's `cut`;
    /// `mapgen/fill.rs`).
    Pass(TerrainId),
}

/// A campaign's world: what each chunk of its surface holds.
#[derive(Clone, Debug)]
pub struct WorldDef {
    /// The campaign it is the world of.
    pub campaign: String,
    /// The surface's size in chunks: its overworld map's.
    width: i32,
    height: i32,
    /// The hand-made levels stamped in their chunks, by chunk.
    levels: BTreeMap<Chunk, String>,
    /// The location squares, by chunk: the level each one's entrance leads to.
    locations: BTreeMap<Chunk, String>,
    /// The towns' outskirts, by chunk: the placed level
    /// whose place the square is, and the outdoor vaults sited in it.
    outskirts: BTreeMap<Chunk, (String, Vec<String>)>,
    /// Where each place lies, at every depth.
    places: Places,
}

/// What a chunk of the surface holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceChunk<'a> {
    /// A hand-made level, stamped centred (its id).
    Level(&'a str),
    /// A location's square: the land with the entrance to that level in it.
    Location(&'a str),
    /// The map's own square: its land, water, or rock.
    Square,
}

impl WorldDef {
    /// The chunk hand-made level `level` is placed in, if it is.
    pub fn chunk_of(&self, level: &str) -> Option<Chunk> {
        (self.levels.iter()).find_map(|(c, l)| (l == level).then_some(*c))
    }

    /// The hand-made levels placed, each with its chunk, in chunk order.
    pub fn levels(&self) -> impl Iterator<Item = (Chunk, &str)> {
        self.levels.iter().map(|(c, l)| (*c, l.as_str()))
    }

    /// Where place `id`, a hand-made level or a branch's floor, lies in the world; `None` for one
    /// outside it.
    pub fn place(&self, id: &str) -> Option<&Placement> {
        self.places.get(id)
    }

    pub(crate) fn places(&self) -> &Places {
        &self.places
    }

    /// The town whose outskirts chunk `chunk` is, and the vaults sited in it, if it is one.
    pub fn outskirts(&self, chunk: Chunk) -> Option<(&str, &[String])> {
        (self.outskirts.get(&chunk)).map(|(town, vaults)| (town.as_str(), vaults.as_slice()))
    }

    /// What surface chunk `chunk` holds; `None` off the map.
    pub fn surface(&self, chunk: Chunk) -> Option<SurfaceChunk<'_>> {
        if !(0..self.width).contains(&chunk.x) || !(0..self.height).contains(&chunk.y) {
            return None;
        }
        Some(if let Some(level) = self.levels.get(&chunk) {
            SurfaceChunk::Level(level)
        } else if let Some(to) = self.locations.get(&chunk) {
            SurfaceChunk::Location(to)
        } else {
            SurfaceChunk::Square
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorldFile {
    #[serde(default)]
    surface: Vec<SurfaceSpec>,
    #[serde(default)]
    outskirts: Vec<OutskirtsSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutskirtsSpec {
    town: String,
    chunk: [i32; 2],
    vaults: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SurfaceSpec {
    level: String,
    chunk: [i32; 2],
}

/// The cells of `map`'s locations (its stairs down and hidden locations) with the level each
/// leads to, in the map's order.
fn locations(map: &LevelTemplate) -> impl Iterator<Item = (Pos, &str)> {
    let stairs = (map.stairs.iter())
        .filter(|s| s.dir == StairsDir::Down)
        .filter_map(|s| Some((s.pos, s.to.as_deref()?)));
    let hidden = (map.hidden.iter()).filter_map(|(p, h)| Some((*p, h.to.as_deref()?)));
    stairs.chain(hidden)
}

impl Content {
    /// The square chunk `c` of campaign `campaign`'s surface holds, as the walk makes it now
    /// (`world/levels/surface.rs`), by the key its terrain is made from
    /// ([`crate::mapgen::square_terrain`]): its land, the map's local area there (`local:x,y`),
    /// under the same key a location's square with its entrance, and a hand-made level's with
    /// the level stamped in it ([`Content::placed_at`], the design's O16); a lake or a river, the
    /// fill, under the same id (O14); the mountains or the volcano, the rock chunk at surface
    /// level ([`rock_id`], its record [`ROCK`]); a crossing or the pass, under the same id as
    /// land (O15). `None` off the map.
    pub fn surface_square(&self, campaign: &str, c: Chunk) -> Option<String> {
        let map = self.overworld_of(campaign)?;
        let at = Pos::new(c.x, c.y);
        if self.placed_at(campaign, c).is_some() || self.local_area_at(map, at).is_some() {
            return Some(super::local_area_id(at));
        }
        match self.fill_at(map, at)? {
            Fill::Water | Fill::River | Fill::Crossing(_) | Fill::Pass(_) => {
                Some(super::local_area_id(at))
            }
            Fill::Rock => Some(rock_id(c, 0)),
        }
    }

    /// What chunk `c` of campaign `campaign`'s world holds at depth `z`, by the key its terrain is
    /// made from: at 0 [`Content::surface_square`]; elsewhere, the id of the place the world's plan
    /// has there, the same for each chunk a place covers, else the rock chunk ([`rock_id`]) below
    /// the map, open air ([`AIR`]) above it. `None` off the map.
    pub fn world_square(&self, campaign: &str, (c, z): (Chunk, i32)) -> Option<String> {
        if z == 0 {
            return self.surface_square(campaign, c);
        }
        let map = self.overworld_of(campaign)?;
        let world = self.world_of(campaign)?;
        if !map.terrain.in_bounds(Pos::new(c.x, c.y)) {
            return None;
        }
        Some(match world.places().at(c, z) {
            Some(place) => place.to_owned(),
            None if z < 0 => AIR.to_owned(),
            None => rock_id(c, z),
        })
    }

    /// What square `c` of campaign `campaign`'s surface holds besides its land ([`Placed`]): the
    /// hand-made level `data/world.toml` places there; else the map's location there, its stairs
    /// down or its hidden location (a steading, whose stairs lead into its own square, is its
    /// land alone); `None` for any other square and off the map. A campaign without a
    /// `data/world.toml` (the test world) has no levels placed.
    pub fn placed_at(&self, campaign: &str, c: Chunk) -> Option<Placed<'_>> {
        let map = self.overworld_of(campaign)?;
        let at = Pos::new(c.x, c.y);
        if let Some(SurfaceChunk::Level(id)) = self.world_of(campaign).and_then(|w| w.surface(c)) {
            return Some(Placed::Level(id, self.levels.named(id)?));
        }
        let own = super::local_area_id(at);
        let on_land = |to: &str| {
            let place = self.world_of(campaign).and_then(|w| w.place(to));
            place.is_some_and(|p| p.z == 0)
        };
        let stairs = (map.stairs.iter())
            .find(|s| s.pos == at && s.dir == StairsDir::Down && s.to.as_deref() != Some(&own));
        if let Some(link) = stairs {
            let floor = link.to.as_deref().filter(|to| on_land(to));
            return Some(floor.map_or(Placed::Entrance(link), Placed::Floor));
        }
        // Hidden on the map alone: a floor on the land stands there from the start.
        let hidden = map.hidden.get(&at)?;
        let floor = hidden.to.as_deref().filter(|to| on_land(to));
        Some(floor.map_or(Placed::Hidden(hidden), Placed::Floor))
    }

    /// The way from square `c` of campaign `campaign`'s surface to the town whose outskirts it
    /// is (each of x and y -1, 0, or 1), and the vaults sited in it
    /// (`mapgen/local/outskirts.rs`); `None` for a square that is none.
    pub fn outskirts_at(
        &self,
        campaign: &str,
        c: Chunk,
    ) -> Option<((i32, i32), Vec<&super::Vault>)> {
        let world = self.world_of(campaign)?;
        let (town, names) = world.outskirts(c)?;
        let at = world.chunk_of(town)?;
        let vaults = (names.iter())
            .filter_map(|n| self.vaults.named(n))
            .collect();
        Some(((at.x - c.x, at.y - c.y), vaults))
    }

    /// The cell of overworld `map` whose location leads to level `to`.
    pub(crate) fn location_of(&self, map: &LevelTemplate, to: &str) -> Option<Pos> {
        locations(map).find_map(|(p, id)| (id == to).then_some(p))
    }

    /// What cell `at` of overworld `map` is filled with if it has no local area (§9.2): a lake
    /// or a river (their `landscape`) water; the mountains and the volcano, the terrain the land
    /// beside rises towards (its `levels`) and nobody walks, rock; a terrain with a `crossing`
    /// (a bridge, a ford), a crossing; one with a `cut` (the pass), the pass; `None` for
    /// anything else.
    pub fn fill_at(&self, map: &LevelTemplate, at: Pos) -> Option<Fill> {
        let def = self.terrain(*map.terrain.get(at)?);
        if let Some(surface) = def.crossing {
            return Some(Fill::Crossing(surface));
        }
        if let Some(ground) = def.cut {
            return Some(Fill::Pass(ground));
        }
        match def.landscape {
            Some(Landscape::River) => Some(Fill::River),
            Some(Landscape::Lake) => Some(Fill::Water),
            _ if def.levels.is_some() && !def.walkable => Some(Fill::Rock),
            _ => None,
        }
    }

    /// The square of campaign `campaign`'s surface that lays its map's place named `name` on the
    /// walk (docs/design/continuous-world.md §9.6): a pass's, at its mouth (`mapgen/fill.rs`); or
    /// the one that holds the hand-made level of that id. `None` for a place of the map no square
    /// lays, and for any other name.
    pub fn walk_place(&self, campaign: &str, name: &str) -> Option<Chunk> {
        if let Some(c) = self.world_of(campaign).and_then(|w| w.chunk_of(name)) {
            return Some(c);
        }
        let map = self.overworld_of(campaign)?;
        let (at, _) = map.places.iter().find(|(_, p)| p.name == name)?;
        matches!(self.fill_at(map, *at)?, Fill::Pass(_)).then_some(Chunk::new(at.x, at.y))
    }

    /// The name of square `c` of campaign `campaign`'s surface as the game says it: its map
    /// terrain's (a lake, a mountain range), for a square that is no local area.
    pub fn square_name(&self, campaign: &str, c: Chunk) -> Option<crate::lang::Arg> {
        let map = self.overworld_of(campaign)?;
        let terrain = &self.terrain(*map.terrain.get(Pos::new(c.x, c.y))?).id;
        Some(crate::lang::Phrase::id(format!("terrain:{terrain}")).into())
    }

    /// Campaign `campaign`'s world, if it has a `data/world.toml`.
    pub fn world_of(&self, campaign: &str) -> Option<&WorldDef> {
        self.worlds.iter().find(|w| w.campaign == campaign)
    }

    /// Each campaign's `data/world.toml`, in campaign order, checked: every level it places is
    /// a hand-made level of the campaign's own that fits one chunk, on the map, one level to a
    /// chunk, and in the square of the map's location that leads into it, with its road ends
    /// ([`Content::check_road_ends`]). After the levels' own checks.
    pub(super) fn load_worlds(&mut self, files: &ContentFiles) -> Result<(), ContentError> {
        for id in files.campaign_order() {
            let path = format!("{}/{id}/data/world.toml", campaign::CAMPAIGNS);
            let Some(text) = files.get_optional(&path) else {
                continue;
            };
            let world = self.parse_world(id, &path, text)?;
            // A vault the outskirts name is sited there for certain, never drawn as a ruin.
            for (_, vaults) in world.outskirts.values() {
                for v in self
                    .vaults
                    .iter_mut()
                    .filter(|v| vaults.iter().any(|n| n == v.id()))
                {
                    v.pinned = true;
                }
            }
            self.worlds.push(world);
        }
        // A branch's passage to the floor `below` it is the world's to lay (`plan.rs`).
        for def in self.dungeons.iter().filter(|d| d.below.is_some()) {
            let world = self.world_of(def.campaign.as_deref().unwrap_or_default());
            if world.and_then(|w| w.place(&def.first_id())).is_none() {
                let m = "`below` needs a place in its campaign's `data/world.toml`";
                return Err(self.dungeons.err(&def.id, m));
            }
        }
        // Nor is there a way into a castle that climbs but over the land, by its gate, or into an
        // entrance but by its mouth.
        for def in self.dungeons.iter().filter(|d| d.climbs || d.entrance) {
            let first = def.first_id();
            let drawn = self.drawn(&first);
            let (field, rock) = match def.entrance {
                true if drawn.is_some() => ("[dungeon.entrance]", 0),
                true => ("[dungeon.entrance]", crate::mapgen::local::CRAG),
                false => ("climbs", 0),
            };
            let world = self.world_of(def.campaign.as_deref().unwrap_or_default());
            let place = world.and_then(|w| w.place(&first));
            let Some(place) = place.filter(|p| p.z == 0) else {
                let m = format!(
                    "`{field}` needs a place on the land of its campaign's `data/world.toml`"
                );
                return Err(self.dungeons.err(&def.id, m));
            };
            let most = CHUNK - 2 * (MARGIN + rock);
            if place.cells.w > most || place.cells.h > most {
                let m = format!("`{field}`: a floor on the land is at most {most} × {most}");
                return Err(self.dungeons.err(&def.id, m));
            }
            // The land grows round a hand-drawn one as round any hand-made level.
            let map = def.campaign.as_deref().and_then(|c| self.overworld_of(c));
            if let Some((drawn, map)) = drawn.zip(map) {
                let c = place.chunk();
                self.check_road_ends(map, &drawn.id, drawn, Pos::new(c.x, c.y))
                    .and_then(|()| self.watercourse(&drawn.id, drawn))
                    .map_err(|m| self.dungeons.err(&def.id, m))?;
            }
        }
        Ok(())
    }

    fn parse_world(
        &self,
        campaign: &str,
        path: &str,
        text: &str,
    ) -> Result<WorldDef, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let file: WorldFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let map = (self.overworld_of(campaign))
            .ok_or_else(|| err(format!("campaign `{campaign}` has no overworld")))?;
        let (width, height) = (map.terrain.width(), map.terrain.height());
        let locations: BTreeMap<Chunk, String> = locations(map)
            .map(|(p, to)| (Chunk::new(p.x, p.y), to.to_string()))
            .collect();
        let mut levels: BTreeMap<Chunk, String> = BTreeMap::new();
        for spec in &file.surface {
            let id = spec.level.as_str();
            // A lure's creature is made, and bound, on arriving on a level of its own
            // (`world/people/lure.rs`), which a square of the surface never is.
            let lure = (self.quests.iter()).find(|q| {
                (q.lure()).is_some_and(|(_, home, waits, _)| home == id || waits.level == id)
            });
            if let Some(quest) = lure {
                return Err(err(format!(
                    "`surface`: lure quest `{}` names level `{id}`",
                    quest.id
                )));
            }
            let level = (self.levels.named(id))
                .filter(|_| self.level_campaign(id) == Some(campaign))
                .ok_or_else(|| {
                    err(format!(
                        "`surface`: no hand-made level `{id}` of campaign `{campaign}`"
                    ))
                })?;
            let (w, h) = (level.terrain.width(), level.terrain.height());
            let most = CHUNK - 2 * MARGIN;
            if w > most || h > most {
                return Err(err(format!(
                    "level `{id}` is {w} × {h}: a world level fits one chunk with {MARGIN} cells \
                     of land on every side, at most {most} × {most}"
                )));
            }
            let [x, y] = spec.chunk;
            let chunk = Chunk::new(x, y);
            if !(0..width).contains(&x) || !(0..height).contains(&y) {
                return Err(err(format!(
                    "level `{id}`: chunk ({x}, {y}) is off the map ({width} × {height} squares)"
                )));
            }
            if let Some(other) = levels.get(&chunk) {
                return Err(err(format!(
                    "level `{id}`: chunk ({x}, {y}) holds `{other}` already"
                )));
            }
            if levels.values().any(|l| l == id) {
                return Err(err(format!("level `{id}` is placed twice")));
            }
            let squares: Vec<Pos> = (locations.iter())
                .filter(|(_, to)| *to == id)
                .map(|(c, _)| Pos::new(c.x, c.y))
                .collect();
            if !squares.contains(&Pos::new(x, y)) {
                let at = match squares.first() {
                    Some(p) => format!("the square of the location leading into it is {p}"),
                    None => "no location of the map leads into it".to_string(),
                };
                return Err(err(format!("level `{id}` at chunk ({x}, {y}): {at}")));
            }
            self.check_road_ends(map, id, level, Pos::new(x, y))
                .map_err(err)?;
            self.watercourse(id, level).map_err(err)?;
            levels.insert(chunk, id.to_string());
        }
        let mut outskirts = BTreeMap::new();
        for spec in &file.outskirts {
            let [x, y] = spec.chunk;
            let chunk = Chunk::new(x, y);
            let at = (levels.iter()).find_map(|(c, l)| (*l == spec.town).then_some(*c));
            let at = at.ok_or_else(|| {
                err(format!(
                    "`outskirts`: no level `{}` placed on the surface",
                    spec.town
                ))
            })?;
            let beside = (x - at.x).abs() <= 1 && (y - at.y).abs() <= 1 && chunk != at;
            if !beside {
                return Err(err(format!(
                    "outskirts of `{}` at chunk ({x}, {y}): not beside its chunk ({}, {})",
                    spec.town, at.x, at.y
                )));
            }
            let pos = Pos::new(x, y);
            if self.local_area_at(map, pos).is_none() || locations.contains_key(&chunk) {
                return Err(err(format!(
                    "outskirts at chunk ({x}, {y}): not a square of land with nothing placed"
                )));
            }
            if outskirts.contains_key(&chunk) {
                return Err(err(format!("outskirts at chunk ({x}, {y}) given twice")));
            }
            for name in &spec.vaults {
                self.check_outskirts_vault(campaign, name).map_err(err)?;
            }
            outskirts.insert(chunk, (spec.town.clone(), spec.vaults.clone()));
        }
        let places = Places::lay(self, campaign, (width, height), (&levels, &locations));
        Ok(WorldDef {
            campaign: campaign.to_string(),
            places: places.map_err(err)?,
            width,
            height,
            levels,
            locations,
            outskirts,
        })
    }

    /// Vault `name`, named by campaign `campaign`'s outskirts, is an outdoor vault of the
    /// campaign's own that fits a square inside the margin the siting keeps off its rim
    /// (`mapgen/local/outskirts.rs`).
    fn check_outskirts_vault(&self, campaign: &str, name: &str) -> Result<(), String> {
        let vault = (self.vaults.iter())
            .find(|v| v.id() == name && v.is_outdoor())
            .ok_or_else(|| format!("`outskirts`: no outdoor vault `{name}`"))?;
        if vault.campaign.as_deref() != Some(campaign) {
            return Err(format!("`outskirts`: vault `{name}` is not {campaign}'s"));
        }
        let most = CHUNK - 2 * crate::mapgen::local::OUTSKIRTS_MARGIN - 2;
        let (w, h) = (vault.width(), vault.height());
        if w > most || h > most {
            return Err(format!(
                "`outskirts`: vault `{name}` is {w} × {h}: it does not fit a square, at most \
                 {most} × {most}"
            ));
        }
        Ok(())
    }

    /// The watercourse of placed level `level` ([`Watercourse`]), if its map has water on its
    /// edge: the water there is running water flowing across the edge, in on one side and out on
    /// another (by the map's `flow`), else an error naming the level by `id`. `Ok(None)`: no water on
    /// its edge.
    pub fn watercourse(
        &self,
        id: &str,
        level: &LevelTemplate,
    ) -> Result<Option<Watercourse>, String> {
        let water: Vec<_> = WATER.iter().filter_map(|w| self.terrain_id(w)).collect();
        let running = self.terrain_id("running_water");
        // Each end's side and cells, in the order of the edges.
        let (mut into, mut out) = (Vec::new(), Vec::new());
        for (side, cells) in edges(level) {
            for p in cells {
                let Some(t) = level.terrain.get(p).filter(|t| water.contains(t)) else {
                    continue;
                };
                let flow = (Some(*t) == running)
                    .then(|| level.flow.get(&p).map(|f| f.dir))
                    .flatten();
                match flow {
                    Some(d) if d == side => out.push((side, p)),
                    Some(d) if d == side.opposite() => into.push((side, p)),
                    _ => {
                        return Err(format!(
                            "level `{id}`: water at {p} on the edge of its map: a placed level's \
                             water ends inside it, but for its watercourse, running water flowing \
                             across the edge"
                        ));
                    }
                }
            }
        }
        match (into.first(), out.first()) {
            (None, None) => Ok(None),
            (Some(&i), Some(&o)) if i.0 != o.0 => Ok(Some(Watercourse { into: i, out: o })),
            _ => Err(format!(
                "level `{id}`: its watercourse runs across its edge {} cells in and {} out: a \
                 watercourse is running water in and out, on two sides",
                into.len(),
                out.len()
            )),
        }
    }

    /// Level `id` (`level`), placed in overworld square `at` of `map`, meets the roads: every run
    /// of `dirt_road` along an edge of its map is one cell (a track end) or two (a **road end**),
    /// and a level whose square has a road beside it on the overworld (any of the eight neighbours)
    /// has at least one road end.
    fn check_road_ends(
        &self,
        map: &LevelTemplate,
        id: &str,
        level: &LevelTemplate,
        at: Pos,
    ) -> Result<(), String> {
        let Some(road) = self.terrain_id("dirt_road") else {
            return Ok(());
        };
        let mut road_end = false;
        for (side, cells) in &edges(level) {
            let mut run: Vec<Pos> = Vec::new();
            // A sentinel past the side's end closes the last run.
            for p in cells.iter().map(Some).chain([None]) {
                if let Some(p) = p.filter(|p| level.terrain.get(**p) == Some(&road)) {
                    run.push(*p);
                    continue;
                }
                match run.len() {
                    0 | 1 => {}
                    2 => road_end = true,
                    n => {
                        return Err(format!(
                            "level `{id}`: a run of {n} cells of `dirt_road` on its {side:?} \
                             edge from {}: a road end is two cells, a track end one",
                            run[0]
                        ));
                    }
                }
                run.clear();
            }
        }
        let on_road = Dir::ALL.into_iter().any(|d| {
            (map.terrain.get(at.step(d)))
                .is_some_and(|t| self.terrain(*t).landscape == Some(Landscape::Road))
        });
        if on_road && !road_end {
            return Err(format!(
                "level `{id}`: its square {at} has a road beside it, but its map has no road end \
                 (two cells of `dirt_road` on its edge)"
            ));
        }
        Ok(())
    }
}

/// The cells of each edge of `level`'s map, N, E, S, W, each from its west or north end.
fn edges(level: &LevelTemplate) -> [(Dir, Vec<Pos>); 4] {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    [
        (Dir::N, (0..w).map(|x| Pos::new(x, 0)).collect()),
        (Dir::E, (0..h).map(|y| Pos::new(w - 1, y)).collect()),
        (Dir::S, (0..w).map(|x| Pos::new(x, h - 1)).collect()),
        (Dir::W, (0..h).map(|y| Pos::new(0, y)).collect()),
    ]
}
