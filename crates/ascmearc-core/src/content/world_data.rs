//! The world's data: a campaign's `data/world.toml` (docs/design/continuous-world.md §4,
//! docs/dev/overworld.md "The world's data"). The surface is `world:0`: every square of the
//! campaign's overworld map is a chunk of it, (x, y, 0). The file places the hand-made outdoor
//! levels each in its square; the map names the location squares, each holding the entrance of
//! the level its location leads to. Only the `walk` dev scenario plays the surface yet
//! (`world/levels/surface.rs`); it goes live for the campaign with the walk (the design's O17b).

use super::{Content, ContentError, ContentFiles, Landscape, LevelTemplate, StairsDir, campaign};
use crate::chunk::{CHUNK, Chunk};
use crate::geom::{Dir, Pos};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The surface's level id: the world level the walk is on (§3.2).
pub const SURFACE: &str = "world:0";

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
    /// The land square chunk `c` of campaign `campaign`'s surface holds, as the walk makes it
    /// now (`world/levels/surface.rs`): the id of the map's local area there (`local:x,y`).
    /// `None` for what stays unmade until later slices (the design's O14 and O16): water, rock,
    /// a location's square, a hand-made level's, and off the map. A campaign without a
    /// `data/world.toml` (the test world) has no hand-made levels on its surface, and its map's
    /// locations are its stairs down and hidden locations.
    pub fn surface_square(&self, campaign: &str, c: Chunk) -> Option<String> {
        let map = self.overworld_of(campaign)?;
        let at = Pos::new(c.x, c.y);
        let square = match self.world_of(campaign) {
            Some(world) => world.surface(c) == Some(SurfaceChunk::Square),
            None => !locations(map).any(|(p, _)| p == at),
        };
        let area = self.local_area_at(map, at).filter(|_| square)?;
        Some(super::local_area_id(area.pos))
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
            self.worlds.push(world);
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
            let level = (self.levels.get(id))
                .filter(|_| self.level_campaign(id) == Some(campaign))
                .ok_or_else(|| {
                    err(format!(
                        "`surface`: no hand-made level `{id}` of campaign `{campaign}`"
                    ))
                })?;
            let (w, h) = (level.terrain.width(), level.terrain.height());
            if w > CHUNK || h > CHUNK {
                return Err(err(format!(
                    "level `{id}` is {w} × {h}: a world level fits one chunk, {CHUNK} × {CHUNK}"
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
            levels.insert(chunk, id.to_string());
        }
        Ok(WorldDef {
            campaign: campaign.to_string(),
            width,
            height,
            levels,
            locations,
        })
    }

    /// Level `id` (`level`), placed in overworld square `at` of `map`, meets the roads
    /// (docs/design/ceaptun-chunks.md §3.2): every run of `dirt_road` along an edge of its map
    /// is one cell (a track end) or two (a **road end**), and a level whose square has a road
    /// beside it on the overworld (any of the eight neighbours) has at least one road end.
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
        let (w, h) = (level.terrain.width(), level.terrain.height());
        let sides: [(Dir, Vec<Pos>); 4] = [
            (Dir::N, (0..w).map(|x| Pos::new(x, 0)).collect()),
            (Dir::E, (0..h).map(|y| Pos::new(w - 1, y)).collect()),
            (Dir::S, (0..w).map(|x| Pos::new(x, h - 1)).collect()),
            (Dir::W, (0..h).map(|y| Pos::new(0, y)).collect()),
        ];
        let mut road_end = false;
        for (side, cells) in &sides {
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
