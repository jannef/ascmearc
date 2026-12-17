//! Local areas of the overworld (`local:x,y`): the outdoor level behind one overworld
//! cell, entered with `>` there and left by walking off any edge, which leads back to the cell.
//!
//! An area is generated from its own random stream, [`Rng::map`]`(seed, id, attempt)`, so it
//! depends only on the run seed and its overworld position, never on when it is first visited.
//! What it looks like follows the overworld around its cell ([`Setting`]):
//!
//! - the cell's **landscape** picks its land in `data/lands.toml` (`content/lands.rs`): how it
//!   is grown (`open.rs`: open country, the plains and the grassland; `woods.rs`: forest and
//!   dense forest, stands by age crossed by trails; `terraces.rs`: the hills; `fen.rs`: the
//!   swamp, pools joined by channels) and its numbers; a road cell takes the land of most of its
//!   neighbors;
//! - a **river** or **lake** next to the cell runs or lies along that side (or corner) of the
//!   area (`water.rs`), the river flowing the way the overworld's does;
//! - a **stream** of shallow water crosses the sides the overworld's drainage sends one across
//!   (`fall.rs`: from springs down to the nearest river or lake), one to three cells wide;
//! - on a road cell the **road** runs from near the middle out to its port on every side with a
//!   neighboring road, bridge, or location, and to the corner of every diagonal one (`road.rs`);
//! - every side between two walkable cells has a **way**, two cells of open ground on the rim;
//!   a road's, a way's, or a stream's place on a side is its **port** (`ports.rs`), a function of
//!   the world both squares of the edge compute alike, so the road, the way, and the stream meet
//!   across it. A side whose neighbour cannot be walked (mountains, water, the map's rim) has no
//!   way, unless a walkable corner neighbour asks for one at that end, or the square would have
//!   no way out;
//! - a diagonal road crosses at the corner, whose three rim cells every square meeting there
//!   opens alike (the corner rule, `road.rs`); at a corner the four squares' levels meet at a
//!   quarter each (`fields.rs`); mountains raise the rock towards their side;
//! - the land's shape (woods, pines, crags, pools) is read from **world fields**, noise over the
//!   whole world sampled at each cell's world coordinates (`noise.rs`, `fields.rs`), against the
//!   land's levels, which blend towards the neighbors' near each side, so a tree line or a crag
//!   line runs on into the next square.
//!
//! Each attempt lays the courses first: the river and lake bands (world functions), the streams
//! (from the area's `courses/<id>` stream, the same in every attempt), the road (straight,
//! drawing nothing), and the ways, the streams', the road's, and the ways' rim cells at their
//! ports. Then the rim is
//! sealed (`land.rs`, the rim rule: the outermost row and column come only from fields and
//! courses, so a retry never changes an edge). Then it keeps a glade clear around the middle (the
//! arrival when the player did not come from a side), adds a pond and sometimes ruins (outdoor
//! vaults), grows the land (a road that ends here runs on as a trail), then joins every walkable
//! pocket to the middle (`reach.rs`); deer may graze, and a wild beast of the land roam (a
//! forest's boar, a dense forest's lynx, the hills' badger). An attempt that fails validation is
//! discarded and the last attempt made, on its own stream: it joins every pocket whatever lies
//! between and is checked only for that, so it never fails (`reach::join`'s `last`). What is
//! counted per area (the land's pond, ruins, and herd, the scattered trees and rocks) is counted
//! per 80 × 40 cells, so a square of another size has as many per cell. Integer-only; no
//! hash-map iteration.

mod borders;
mod course;
mod cover;
mod crossing;
mod fall;
mod farm;
mod fen;
mod fields;
mod kit;
mod land;
mod lanes;
mod noise;
mod open;
mod outskirts;
mod pass;
mod placed;
mod ports;
mod reach;
mod road;
mod steading;
mod terraces;
mod water;
mod woods;

pub(crate) use borders::land_at;
pub(crate) use fall::Fall;
pub(crate) use kit::Kit;
pub(super) use pass::way as pass_way;
pub use placed::embed;
pub use ports::{Port, PortKind};
pub use reach::arrival;
pub(crate) use steading::MARGIN as OUTSKIRTS_MARGIN;

use super::{GenError, out_and_back};
use crate::chunk::Chunk;
use crate::content::{
    Content, CreatureId, CreatureSpawn, FieldLevels, Fill, Folk, HiddenLocation, LandDef, LandKind,
    Landscape, LevelKind, LevelTemplate, LocalArea, Placed, StairsDir, StairsLink, TerrainId,
};
use crate::geom::{Dir, Pos};
use crate::rng::Rng;
use crate::text::capitalized;
use land::{Claim, Land};
use noise::World;
use placed::Stamp;
use std::collections::BTreeMap;

/// Width and height of a local area: a square of the walk, a chunk across
/// (docs/design/continuous-world.md §3.1).
pub const SIZE: (i32, i32) = (crate::chunk::CHUNK, crate::chunk::CHUNK);

/// A square's attempts: its first, and if that fails validation the last, which cannot
/// (docs/design/continuous-world.md §8.6): so no square takes more than twice the work of one.
const ATTEMPTS: u32 = 2;

/// What the overworld says about a local area: its land, and what lies around its cell.
#[derive(Clone, Debug)]
pub(super) struct Setting {
    /// The land (never a road or water).
    pub landscape: Landscape,
    pub ground: TerrainId,
    /// Directions of the neighboring roads, bridges, and locations, if the cell is a road.
    pub roads: Vec<Dir>,
    /// The pieces of a river's course that come near enough for its band to reach the square
    /// (`course.rs`): the band is a world function of them (`water.rs`).
    pub course: Vec<course::Segment>,
    /// The square is a river's: land with the river through it (#3433), no road of its own.
    pub river: bool,
    /// The neighbours (sides and corners) that are a lake's square, deep water in every cell.
    pub lakes: Vec<Dir>,
    /// What the square and the eight around it are made as, for the borders between lands
    /// (`borders.rs`).
    pub around: borders::Around,
    /// The field levels of the neighboring cells' land (a road cell's: the land it is made as;
    /// a cell with no land of its own, the mountains: its terrain's `levels`).
    pub neighbors: Vec<(Dir, FieldLevels)>,
    /// The corners of the square a diagonal road crosses (from this cell to the diagonal one, or
    /// between the two cells beside that corner): the corner rule opens them (`road.rs`).
    pub crossings: Vec<Dir>,
    /// Where the area lies in the world: the run seed and its top-left cell's world coordinates.
    pub world: World,
    /// The square's width and height in cells ([`SIZE`] in the game).
    pub size: (i32, i32),
    /// A crossing's square on the world (a bridge, a ford): the river through it
    /// (`crossing.rs`).
    pub crossing: Option<crossing::Crossing>,
}

/// Whether the overworld's road runs diagonally from cell `p` to cell `q`: `p` is a road cell
/// with a local area, whose road runs to that corner (`road.rs`), `q` a road, a bridge, or a
/// location, and the corner is not [`turned`].
fn road_to(content: &Content, overworld: &LevelTemplate, p: Pos, q: Pos) -> bool {
    let def = |at: Pos| overworld.terrain.get(at).map(|t| content.terrain(*t));
    def(p).is_some_and(|d| d.landscape == Some(Landscape::Road) && d.local.is_some())
        && def(q).is_some_and(|d| d.stairs.is_some() || d.landscape == Some(Landscape::Road))
        && !turned(content, overworld, p, q)
}

/// Whether the road between the diagonal cells `p` and `q` turns through one of the two cells
/// beside both (a road, a bridge, or a location there), so it cuts no corner: two arms of a
/// crossroads, or a road and a location beside it, are joined through that cell, never by a
/// diagonal of their own round it (#3489).
fn turned(content: &Content, overworld: &LevelTemplate, p: Pos, q: Pos) -> bool {
    let on = |at: Pos| {
        (overworld.terrain.get(at)).is_some_and(|t| {
            let d = content.terrain(*t);
            d.stairs.is_some() || d.landscape == Some(Landscape::Road)
        })
    };
    on(Pos::new(q.x, p.y)) || on(Pos::new(p.x, q.y))
}

/// The corners of the square of overworld cell `pos` a diagonal road crosses: from the cell to
/// the diagonal one, or between the two cells beside that corner, either way.
fn crossings(content: &Content, overworld: &LevelTemplate, pos: Pos) -> Vec<Dir> {
    [Dir::NE, Dir::SE, Dir::SW, Dir::NW]
        .into_iter()
        .filter(|corner| {
            let (dx, dy) = corner.delta();
            let at = |x: i32, y: i32| Pos::new(pos.x + x, pos.y + y);
            let pairs = [(at(0, 0), at(dx, dy)), (at(dx, 0), at(0, dy))];
            (pairs.iter()).any(|(a, b)| {
                road_to(content, overworld, *a, *b) || road_to(content, overworld, *b, *a)
            })
        })
        .collect()
}

/// The land a road cell at `pos` of `overworld` is made as, and its ground: the land of most of
/// its neighbors (sides count double), else none.
fn road_land(
    content: &Content,
    overworld: &LevelTemplate,
    pos: Pos,
) -> Option<(Landscape, Option<TerrainId>)> {
    let mut lands: BTreeMap<Landscape, (i32, Option<TerrainId>)> = BTreeMap::new();
    for dir in Dir::ALL {
        let Some(t) = overworld.terrain.get(pos.step(dir)) else {
            continue;
        };
        let def = content.terrain(*t);
        let Some(land) = def.landscape.filter(|l| content.lands().get(*l).is_some()) else {
            continue;
        };
        let weight = if dir.delta().0 == 0 || dir.delta().1 == 0 {
            2
        } else {
            1
        };
        let entry = lands.entry(land).or_insert((0, def.local));
        entry.0 += weight;
    }
    lands
        .into_iter()
        .max_by_key(|(land, (weight, _))| (*weight, std::cmp::Reverse(*land)))
        .map(|(l, (_, g))| (l, g))
}

impl Setting {
    fn read(content: &Content, area: &LocalArea<'_>, seed: u64, size: (i32, i32)) -> Self {
        let (w, h) = size;
        let mut setting = Setting {
            landscape: area.landscape,
            ground: area.ground,
            roads: Vec::new(),
            course: Vec::new(),
            river: matches!(content.fill_at(area.overworld, area.pos), Some(Fill::River)),
            lakes: Vec::new(),
            around: borders::Around::of(content, area.overworld, area.pos),
            neighbors: Vec::new(),
            crossings: crossings(content, area.overworld, area.pos),
            world: World {
                seed,
                origin: Pos::new(area.pos.x * w, area.pos.y * h),
            },
            size,
            crossing: crossing::of(content, area),
        };
        let levels = |land: Landscape| content.lands().get(land).map(|d| d.levels);
        for dir in Dir::ALL {
            let Some(t) = area.neighbor(dir) else {
                continue;
            };
            let def = content.terrain(t);
            // Mountains raise the height towards their side, so crags close most of it.
            if let Some(l) = def.levels {
                setting.neighbors.push((dir, l));
            }
            // A location counts as a road (a steading is one by its `landscape`, below).
            if def.stairs.is_some() && def.landscape != Some(Landscape::Road) {
                setting.roads.push(dir);
            }
            // So does the pass beside it on a side: the road runs into its cut, which opens at
            // the road's port (`pass.rs`).
            let side = dir.delta().0 == 0 || dir.delta().1 == 0;
            let pass = || {
                let fill = content.fill_at(area.overworld, area.pos.step(dir));
                matches!(fill, Some(crate::content::Fill::Pass(_)))
            };
            if side && pass() {
                setting.roads.push(dir);
            }
            match def.landscape {
                Some(Landscape::Road) => {
                    setting.roads.push(dir);
                    // Its land, as its own area is made, so the levels meet at the edge.
                    if let Some((land, _)) = road_land(content, area.overworld, area.pos.step(dir))
                        && let Some(l) = levels(land)
                    {
                        setting.neighbors.push((dir, l));
                    }
                }
                // A river's square is land made as a road's is, the river through it (#3433).
                Some(Landscape::River) => {
                    if let Some((land, _)) = road_land(content, area.overworld, area.pos.step(dir))
                        && let Some(l) = levels(land)
                    {
                        setting.neighbors.push((dir, l));
                    }
                }
                Some(Landscape::Lake) => setting.lakes.push(dir),
                Some(land) => setting.neighbors.extend(levels(land).map(|l| (dir, l))),
                None => {}
            }
        }
        if area.landscape == Landscape::Road {
            let most = road_land(content, area.overworld, area.pos);
            let (land, ground) = most.unwrap_or((Landscape::Plains, None));
            setting.landscape = land;
            setting.ground = ground.unwrap_or(area.ground);
        }
        if area.landscape != Landscape::Road || setting.river {
            setting.roads.clear();
        }
        let (map, pos) = (area.overworld, area.pos);
        let diagonal = |d: &Dir| d.delta().0 != 0 && d.delta().1 != 0;
        (setting.roads).retain(|d| !diagonal(d) || !turned(content, map, pos, pos.step(*d)));
        let course = course::Course::of(content, area.overworld, size);
        setting.course = course.near(setting.world.origin, size, water::REACH);
        setting
    }
}

/// The terrain of the local area `id` (`local:x,y`) for the run with `seed` ([`super::Terrain`]:
/// its ruins' loot is laid with its contents, [`super::contents`]); the sides `requested` names
/// have its ports instead of the routers' (`gen --edge`).
pub(super) fn generate(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    effort: &mut super::Effort,
    requested: &[Port],
) -> Result<super::Terrain, GenError> {
    make(content, (campaign, seed), id, effort, (requested, SIZE))
}

/// [`super::generate_measured`] for the local area `id` (`local:x,y`) made `size` cells instead
/// of [`SIZE`] (`ascmearc-cli sweep --time --area-size`; the continuous world's squares,
/// docs/design/continuous-world.md §3.1): the same world fields and ports, at that size, its
/// contents drawn for a finder with `finder`.
pub fn generate_sized(
    content: &Content,
    at: (&str, u64),
    id: &str,
    size: (i32, i32),
    finder: crate::magic::loot::Finder,
) -> (Result<LevelTemplate, GenError>, super::Effort) {
    let visit = super::Visit {
        finder,
        campaign: at.0,
        ..super::Visit::default()
    };
    let mut effort = super::Effort::default();
    let made = make(content, at, id, &mut effort, (&[], size))
        .map(|terrain| super::contents(content, terrain, &visit));
    (made, effort)
}

/// [`generate`] at `size`.
pub(super) fn make(
    content: &Content,
    at: (&str, u64),
    id: &str,
    effort: &mut super::Effort,
    made: (&[Port], (i32, i32)),
) -> Result<super::Terrain, GenError> {
    make_in(content, at, id, effort, made, None)
}

/// The world's square `local:x,y` made `size` cells (`mapgen::square_terrain`), its streams
/// read from the run's `fall`: as [`make`] makes its local area, and a location's square too,
/// with what it holds stamped in it (`placed.rs`).
pub(super) fn make_square(
    content: &Content,
    at: (&str, u64),
    id: &str,
    size: (i32, i32),
    fall: &Fall,
) -> Result<super::Terrain, GenError> {
    let effort = &mut super::Effort::default();
    make_in(content, at, id, effort, (&[], size), Some(fall))
}

/// The area square `pos` of campaign `campaign`'s map is made as on the world: its local area,
/// else a location's square or a crossing's (a bridge, a ford: the river through it,
/// `crossing.rs`), made as a road's square is (the land of most of its neighbours, its roads
/// coming in; docs/design/continuous-world.md §9.2, §9.3).
pub(super) fn world_area<'c>(
    content: &'c Content,
    campaign: &str,
    pos: Pos,
) -> Option<LocalArea<'c>> {
    let map = content.overworld_of(campaign)?;
    if let Some(area) = content.local_area_at(map, pos) {
        return Some(area);
    }
    let terrain = *map.terrain.get(pos)?;
    let def = content.terrain(terrain);
    let river = matches!(
        content.fill_at(map, pos),
        Some(Fill::Crossing(_) | Fill::River)
    );
    if !river && (def.stairs.is_none() || !def.walkable) {
        return None;
    }
    Some(LocalArea {
        overworld: map,
        pos,
        terrain,
        ground: Kit::resolve(content).ok()?.grass,
        landscape: Landscape::Road,
    })
}

/// [`make`], or on the world [`make_square`], with the run's `world` fall.
fn make_in(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    effort: &mut super::Effort,
    (requested, size): (&[Port], (i32, i32)),
    world: Option<&Fall>,
) -> Result<super::Terrain, GenError> {
    effort.size = size;
    let area = match world {
        Some(_) => (crate::content::parse_local_area(id))
            .and_then(|pos| world_area(content, campaign, pos)),
        None => content.local_area(campaign, id),
    }
    .ok_or_else(|| GenError::NotAGeneratedLevel(id.to_string()))?;
    let kit = Kit::resolve(content).map_err(GenError::Content)?;
    let setting = Setting::read(content, &area, seed, size);
    // A crossing's road is laid over the river as its map terrain says: a bridge, a ford's
    // shallows (`crossing.rs`).
    let kit = match &setting.crossing {
        Some(c) => Kit {
            bridge: c.surface,
            ..kit
        },
        None => kit,
    };
    let streams = match world {
        Some(fall) => fall.at(area.pos),
        // A local area of the map alone (`gen`, `sweep`, the balance probes): no level is stamped
        // in it and no road lines up with one, so no placed level's watercourse runs through it
        // either (`Fall::of`). The game's squares are the world's, above.
        None => Fall::of(content, area.overworld, seed).at(area.pos),
    };
    let on_world = world.map(|_| campaign);
    let routed = ports::route_in(content, &area, &setting, &streams, on_world);
    // What the square holds besides its land, on the world only (`placed.rs`).
    let holds = (on_world).and_then(|c| content.placed_at(c, Chunk::new(area.pos.x, area.pos.y)));
    let stamp = holds.and_then(|p| Stamp::of(p, area.terrain, size));
    // A town's outskirts: the vaults sited in the square, and the way to the town (`outskirts.rs`).
    let outskirts =
        (on_world).and_then(|c| content.outskirts_at(c, Chunk::new(area.pos.x, area.pos.y)));
    let ports = ports::overridden(routed, requested);
    let streams = (streams.spring, streams.pond);
    let def = (content.lands().get(setting.landscape))
        .ok_or_else(|| GenError::Content(format!("no land `{}`", setting.landscape.id())))?;
    let beast = match &def.beast {
        Some(b) => Some((
            (content.creature_id(&b.creature))
                .ok_or_else(|| GenError::Content(format!("no creature `{}`", b.creature)))?,
            b.count,
        )),
        None => None,
    };
    // A location with a square of its own is a steading (design §6.6): its farm is planned from
    // a stream of its own, the same in every attempt.
    let steading = content.terrain(area.terrain).stairs.is_some() && holds.is_none();
    // Its household, if the overworld's legend gives it one (`steading::settle`).
    let folk = (area.overworld.folk.get(&area.pos)).filter(|_| steading);
    for attempt in 0..ATTEMPTS {
        effort.attempts = attempt + 1;
        // The last attempt cannot fail (docs/design/continuous-world.md §8.6): it joins every
        // pocket whatever lies between, and is checked only for what a seamless world needs.
        let last = attempt + 1 == ATTEMPTS;
        let mut rng = Rng::map(seed, id, attempt);
        let draws = (&mut courses(seed, id), &mut rng);
        let course = (&ports[..], streams);
        let land = (&setting, def, beast);
        let mut plan = steading.then(|| Rng::stream(seed, &format!("steading/{id}")));
        let laid = ((plan.as_mut(), folk), stamp, outskirts.as_ref());
        let Some((land, start, banks)) = build(content, kit, land, course, (draws, last), laid)
        else {
            continue;
        };
        let mut template = LevelTemplate {
            id: id.to_string(),
            name: capitalized(&content.terrain(area.terrain).name),
            arrival: None,
            ambient: crate::light::Light::DARK,
            kind: LevelKind::Outdoor,
            player_start: Some(start),
            terrain: land.terrain,
            ground: land.under,
            floor: Some(land.ground),
            creatures: land.creatures,
            stairs: Vec::new(),
            lights: land.lights,
            altars: Default::default(),
            flow: land.flow,
            objects: land.objects,
            traps: Default::default(),
            locks: land.locks,
            chests: Default::default(),
            statues: Default::default(),
            secrets: Default::default(),
            hidden: Default::default(),
            places: Default::default(),
            regions: Vec::new(),
            rooms: Vec::new(),
            folk: Default::default(),
            pervading: None,
            shops: Vec::new(),
            item_level: content.item_level(id),
            loot: Vec::new(),
            monsters: Vec::new(),
            outside_cap: Default::default(),
            // Under the open sky: the weather's temperature, and ice as it brings.
            temperature: None,
            ice: Default::default(),
            // Local areas have no danger.
            spawning: None,
            burial: None,
            below: None,
            storey: 0,
            seals: Default::default(),
            no_teleport: false,
        };
        if last {
            let route = |c: &CreatureSpawn| crate::content::validate_route(&template, content, c);
            let kept: Vec<CreatureSpawn> = (template.creatures.iter())
                .filter(|c| route(c).is_ok())
                .cloned()
                .collect();
            template.creatures = kept;
        }
        let valid = match last {
            true => reach::validate_joined(&template, content, &banks),
            false => reach::validate(&template, content, kit, (&ports, &banks)),
        };
        if valid.is_ok() {
            super::shallows::grade(&mut template.terrain, content);
            // What the square holds (`placed.rs`): the level laid whole, or the entrance in the
            // middle leading on, a hidden one's until revealed.
            let middle = Pos::new(size.0 / 2, size.1 / 2);
            match (stamp, holds) {
                (Some(Stamp::Level { map, at }), _) => {
                    placed::paste(content, &mut template, map, at)
                }
                (_, Some(Placed::Entrance(link))) => template.stairs.push(StairsLink {
                    pos: middle,
                    dir: StairsDir::Down,
                    ..link.clone()
                }),
                (_, Some(Placed::Hidden(hidden))) => {
                    template
                        .hidden
                        .insert(middle, HiddenLocation::clone(hidden));
                }
                _ => {}
            }
            // Ruins may hold loot; the land holds none of its own.
            return Ok(super::Terrain::local(seed, template, land.loot));
        }
    }
    Err(GenError::Exhausted(ATTEMPTS))
}

/// The ports the routers give the local area `id` (`local:x,y`) of campaign `campaign`'s
/// overworld for the run with `seed` (`ports.rs`), side by side in the order N, E, S, W; none if
/// there is no such area. As the area is made alone (`gen`): no placed level's road end or
/// watercourse moves them, as on the world's squares (`placed.rs`).
pub fn ports(content: &Content, (campaign, seed): (&str, u64), id: &str) -> Vec<Port> {
    let Some(area) = content.local_area(campaign, id) else {
        return Vec::new();
    };
    let setting = Setting::read(content, &area, seed, SIZE);
    let streams = fall::Fall::of(content, area.overworld, seed).at(area.pos);
    ports::route(content, &area, &setting, &streams)
}

/// The stream of the area's courses (its streams): the same in every attempt, since
/// they reach the rim.
fn courses(seed: u64, id: &str) -> Rng {
    Rng::stream(seed, &format!("courses/{id}"))
}

/// A land's wild beast, its creature looked up, and how many roam (least, most).
type Roaming = (CreatureId, (i32, i32));

/// A steading's square: its farm plan's stream and its household.
type Steading<'a> = (Option<&'a mut Rng>, Option<&'a Vec<Folk>>);

/// A town's outskirts: the way to the town's square, and the vaults sited in it
/// ([`Content::outskirts_at`]).
type Outskirts<'c> = ((i32, i32), Vec<&'c crate::content::Vault>);

/// One attempt, its courses drawn from `courses` (the same stream in every attempt) and the rest
/// from `rng` (the attempt's), its streams, road, and ways crossing the sides at `ports`, a
/// spring rising in it and its streams ending in a pond as `(spring, pond)` say: the land and its
/// start (the middle, for arrivals not from a side; a steading's yard), and the start of each
/// other bank a river's band parts it into (`reach::banks`). The `last` attempt always
/// has both ([`reach::join`]). A steading's square (`farm_plan`, its plan's stream) has its farm
/// laid after the streams, its road ending in its yard, and no ruins, and its household (`folk`)
/// placed last. A town's outskirts (`outskirts`) have their vaults sited once the courses are laid.
fn build<'c>(
    content: &'c Content,
    kit: Kit,
    (setting, features, beast): (&Setting, &LandDef, Option<Roaming>),
    (ports, streams): (&[Port], (bool, bool)),
    ((courses, rng), last): ((&mut Rng, &mut Rng), bool),
    ((farm_plan, folk), stamp, outskirts): (Steading<'_>, Option<Stamp>, Option<&Outskirts<'_>>),
) -> Option<(Land<'c>, Pos, Vec<Pos>)> {
    let mut land = Land::new(content, kit, setting.world, setting.ground, setting.size);
    let divide = water::sides(&mut land, setting);
    // A placed level is laid first, as a block the courses keep round (`placed.rs`).
    let level = match stamp {
        Some(Stamp::Level { map, at }) => {
            placed::block(&mut land, map, at);
            Some((map, at))
        }
        _ => None,
    };
    let keep_out = level.map(|(map, at)| (at, (map.terrain.width(), map.terrain.height())));
    water::streams(
        &mut land,
        courses,
        ports,
        streams,
        (keep_out, setting.river),
    );
    let farm = farm_plan.map(|plan| steading::lay(&mut land, setting, ports, plan));
    let junction = match (&farm, stamp) {
        (Some(farm), _) => Some(farm.yard),
        (None, Some(Stamp::Level { map, at })) => {
            placed::roads(&mut land, (map, at), setting, ports)
        }
        // A location's roads end at its entrance, in the middle.
        (None, Some(Stamp::Entrance(_))) => {
            let middle = land.center();
            road::lay_to(&mut land, &setting.roads, ports, Some(middle)).or(Some(middle))
        }
        (None, None) => road::lay(&mut land, &setting.roads, ports),
    };
    let blocks = match features.kind {
        LandKind::Fields(f) => Some(farm::Blocks::new(setting.world.seed, f.block)),
        _ => None,
    };
    let middle = land.center();
    lanes::lay(&mut land, ports, blocks, junction.unwrap_or(middle));
    road::open_corners(&mut land, &setting.crossings);
    ports::lay(&mut land, ports);
    if let Some(Stamp::Entrance(terrain)) = stamp {
        placed::entrance(&mut land, terrain);
    }
    if let Some((toward, vaults)) = outskirts {
        outskirts::lay(&mut land, setting, ports, (vaults, *toward));
    }
    land.seal_rim();
    glade(&mut land, rng, features.kind, features.glade);
    // The land's counts are per 80 × 40 cells: a bigger square has as many per cell.
    for _ in 0..land.per_cells_chance(rng, features.pond) {
        water::pond(&mut land, rng, (4, 8));
    }
    if farm.is_none() {
        for _ in 0..land.per_cells_chance(rng, features.ruins) {
            ruins(&mut land, rng, setting.landscape);
        }
    }
    cover::grow(&mut land, setting, (features.kind, ports), rng);
    if let Some(farm) = &farm {
        steading::graze(&mut land, farm);
    }
    // A road that ends here thins to a trail past its junction (design §7.5); at a steading it
    // ends in the yard.
    if farm.is_none()
        && stamp.is_none()
        && let Some(junction) = junction
        && let Some(side) = road::dead_end(&setting.roads, ports)
    {
        reach::trail(&mut land, rng, junction, side);
    }
    reach::close_corners(&mut land);
    let start = match farm
        .as_ref()
        .map(|f| f.yard)
        .or_else(|| reach::start(&land))
    {
        Some(start) => start,
        // The last attempt: nothing open off the rim, so the middle is cleared for the start.
        None if last => {
            let middle = land.center();
            land.set(middle, land.ground);
            middle
        }
        None => return None,
    };
    let banks = reach::banks(&land, &divide, start);
    reach::join_banks(&mut land, (start, &banks), last)?;
    let deer = land.per_cells(rng.range(features.deer.0, features.deer.1));
    graze(&mut land, rng, kit.deer, deer, start);
    // After the deer, so an area's land and herd are what they were before the beasts came.
    if let Some((beast, (lo, hi))) = beast {
        let count = land.per_cells(rng.range(lo, hi));
        graze(&mut land, rng, beast, count, start);
    }
    // Last, so the land and its beasts are what they were before the folk came.
    if let (Some(farm), Some(folk)) = (&farm, folk) {
        steading::settle(&mut land, farm, folk, start);
    }
    Some((land, start, banks))
}

/// Keeps a glade clear around the middle; in the woods it is grassy, in a swamp a dry hummock.
fn glade(land: &mut Land, rng: &mut Rng, kind: LandKind, size: (i32, i32)) {
    let rx = rng.range(size.0, size.1);
    let grassy = matches!(kind, LandKind::Woods(_) | LandKind::Fen(_));
    for p in land.blob(rng, land.center(), rx, rx / 2, 350) {
        land.claim_at_least(p, Claim::Clear);
        if grassy && land.may_cover(p) && land.get(p) == Some(land.ground) {
            land.set(p, land.kit.grass);
        }
    }
}

/// The outdoor vaults a square of `landscape` stamps as ruins: those naming it in their `lands`
/// if any does (farmland's barns and byres), else those naming no land.
fn ruins_of(content: &Content, landscape: Landscape) -> Vec<&crate::content::Vault> {
    // A steading's intact farmhouse (`ruin = false`) is no ruin, nor a town's house its outskirts
    // name (`pinned`).
    let outdoor = || (content.vaults().iter()).filter(|v| v.is_outdoor() && v.ruin && !v.pinned);
    let named: Vec<_> = outdoor().filter(|v| v.lands.contains(&landscape)).collect();
    match named.is_empty() {
        true => outdoor().filter(|v| v.lands.is_empty()).collect(),
        false => named,
    }
}

/// Stamps one outdoor vault (ruins) of the land `landscape` ([`ruins_of`]) on open land away from
/// the middle, with a ring of open ground around it, if one fits.
fn ruins(land: &mut Land, rng: &mut Rng, landscape: Landscape) {
    let content = land.content;
    let mut vaults = ruins_of(content, landscape);
    rng.shuffle(&mut vaults);
    let (w, h) = (land.width(), land.height());
    let c = land.center();
    for vault in vaults {
        let vault = super::vault::turned(vault, rng);
        let (vw, vh) = (vault.width(), vault.height());
        for _ in 0..30 {
            let at = Pos::new(rng.range(3, w - vw - 3), rng.range(2, h - vh - 2));
            let (dx, dy) = (at.x + vw / 2 - c.x, 2 * (at.y + vh / 2 - c.y));
            if dx * dx + dy * dy < 24 * 24 {
                continue;
            }
            let fits = (at.y - 1..=at.y + vh).all(|y| {
                (at.x - 1..=at.x + vw).all(|x| {
                    let p = Pos::new(x, y);
                    land.claim(p) == Claim::Free && !land.is_water(p)
                })
            });
            if !fits {
                continue;
            }
            for y in at.y - 1..=at.y + vh {
                for x in at.x - 1..=at.x + vw {
                    land.set_claim(Pos::new(x, y), Claim::Clear);
                }
            }
            stamp(land, &vault, at);
            return;
        }
    }
}

/// Stamps outdoor vault `vault` with its top-left at `at`: its cells but its open ground laid for
/// good, with what lies, shines, and lives there.
fn stamp(land: &mut Land, vault: &crate::content::Vault, at: Pos) {
    let content = land.content;
    let shift = |p: Pos| Pos::new(at.x + p.x, at.y + p.y);
    let template = &vault.template;
    for (p, t) in template.terrain.iter() {
        if *t != land.kit.void {
            land.set(shift(p), *t);
            land.set_claim(shift(p), Claim::Fixed);
            // Its features and doors stand on the ground it names, else on its floor.
            let named = (template.ground.get(&p).copied()).or(template.floor);
            let ground = (&mut land.under, Some(land.ground));
            crate::ground::stamp(content, ground, shift(p), *t, named);
        }
    }
    for (p, light) in &template.lights {
        land.lights.insert(shift(*p), *light);
    }
    for (p, flow) in &template.flow {
        land.flow.insert(shift(*p), *flow);
    }
    for (p, pile) in &template.objects {
        land.objects.insert(shift(*p), pile.clone());
    }
    for (p, pool) in &template.loot {
        land.loot.push((shift(*p), pool.clone()));
    }
    for (p, lock) in &template.locks {
        land.locks.insert(shift(*p), lock.clone());
    }
    for spawn in &template.creatures {
        land.creatures.push(CreatureSpawn {
            pos: shift(spawn.pos),
            ..spawn.clone()
        });
    }
}

/// `count` of `creature` (deer, a wild beast) grazing to and fro on open ground, away from the
/// middle.
fn graze(land: &mut Land, rng: &mut Rng, creature: CreatureId, count: i32, start: Pos) {
    let (w, h) = (land.width(), land.height());
    for _ in 0..count {
        for _ in 0..30 {
            let p = Pos::new(rng.range(2, w - 3), rng.range(2, h - 3));
            let (dx, dy) = (p.x - start.x, 2 * (p.y - start.y));
            let taken = |q: Pos| land.creatures.iter().any(|c| c.pos == q);
            let grazing = |q: Pos| land.is_dry_footing(q) && !land.on_edge(q);
            if dx * dx + dy * dy < 20 * 20 || !grazing(p) || taken(p) {
                continue;
            }
            let len = rng.range(4, 8);
            let Some(route) = out_and_back(rng, p, len, grazing) else {
                continue;
            };
            land.creatures.push(CreatureSpawn {
                creature,
                faction: None,
                alignment: None,
                npc: None,
                pos: p,
                route,
                carry: Vec::new(),
                equipment: Default::default(),
                rolls_gear: true,
                asleep: false,
                status: Vec::new(),
            });
            break;
        }
    }
}

#[cfg(test)]
mod crossing_tests;
#[cfg(test)]
mod farm_tests;
#[cfg(test)]
mod fen_tests;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod road_tests;
#[cfg(test)]
mod square_tests;
#[cfg(test)]
mod steading_tests;
#[cfg(test)]
mod terraces_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod walk_time_tests;
#[cfg(test)]
mod water_tests;
#[cfg(test)]
mod ways_tests;
#[cfg(test)]
mod woods_tests;
