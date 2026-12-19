//! Procedural level generation.
//!
//! [`generate`] builds the [`LevelTemplate`] of a dungeon-branch level such as `depths:3` (see
//! [`crate::content::DungeonDef`]), or of a local area of the overworld such as `local:12,30`
//! ([`local`]). The level is a pure function of the content, the run seed, the level id, and (for
//! a branch's first level) the level it was entered from. Branch levels:
//!
//! 1. Draw from the level's own stream, [`Rng::map`]`(seed, id, attempt)`.
//! 2. Build the map with the branch's generator for that depth: `rooms` (rooms joined by
//!    corridors, doors at room entrances; with the branch's `key`, a few rooms locked and the
//!    key left where the player can reach it), `caves` (cellular automata), `tunnels` (caverns
//!    joined by narrow winding tunnels), or `passage` (one long way between the stairs). All stamp
//!    [vaults](crate::content::Vault) where they fit (with their locks and keys), place the
//!    stairs, light sources (torches in rooms; lamps and glowing fungus in caves), and a few
//!    patrolling creatures, and last now and then make a room (a cave chamber) special
//!    (`special.rs`) and, rarer, a room of a rooms level a shop
//!    (`shop.rs`).
//! 3. Turn rock that touches open ground into walls.
//! 4. Validate (`connect::validate`): every stair, door, and walkable cell is reachable from the
//!    up staircase (flood fill), the stairs and a key to every lock without unlocking a door,
//!    patrols are valid, and something emits light. A failed attempt is discarded and the next
//!    attempt's stream is used, so retries are deterministic too.
//! 5. Hide the branch's traps from the level's trap stream ([`Rng::traps`]),
//!    then a few of its doors (secret doors) from its secret stream
//!    ([`Rng::secrets`]), only where the stairs and every key are still reached without them,
//!    then roll its loot from its loot stream ([`Rng::loot`]), then, on a branch with a danger,
//!    lay its initial population down from its population stream ([`Rng::population`],
//!    `population.rs`), then its teeming dens' sleepers from its swarm stream ([`Rng::swarm`],
//!    `den.rs`); the dens' hoards, the tempting hoards (`hoard.rs`), and the special rooms' own
//!    loot (`room_loot.rs`) go on drawing from the loot stream, in that order (one loot stream a
//!    level, [`Loot`]); then what its vaults' empty chests hold from its vault chest stream
//!    ([`Rng::vault_chests`]), then its chests from its chest stream ([`Rng::chests`],
//!    `chest.rs`), then its creatures' gear from its gear stream ([`Rng::gear`],
//!    [`crate::gear::arm`]). Every find of them that came out rare may be a unique of the drop
//!    pool, none twice on the level ([`Loot::taken`]).
//!
//! Generation is integer-only and never iterates a hash map. Seeds are stable within a game
//! version; the snapshot tests in this module flag any change in generator output.

mod castle;
mod caves;
mod chest;
mod connect;
mod contents;
mod deep;
mod den;
mod dress;
mod fill;
pub mod graph;
mod growth;
mod hidden;
mod hidden_cave;
mod hoard;
mod leavings;
pub mod local;
mod loops;
pub(crate) mod loot_cell;
mod mines;
mod minster;
mod outline;
mod place;
mod population;
mod room_loot;
mod rooms;
mod ruin;
mod seals;
mod shallows;
mod shop;
mod site;
mod special;
mod tower;
mod treasury;
mod tunnels;
mod vault;
mod vein;
mod way_up;

use crate::chest::Chest;
use crate::content::{
    Altar, AltarWeights, Content, CreatureId, CreatureSpawn, DungeonDef, FaithId, Flow, Generator,
    GeneratorKind, LevelKind, LevelPlan, LevelTemplate, LightId, ObjectId, Place, RoomEffectId,
    RoomOdds, Seals, Secret, ShopOdds, ShopPlan, SpecialRoom, StairsDir, StairsLink, TerrainId,
    Trap, TrapEffect, TrapId, Vault, VaultMonsters, secret_look, sibling,
};
use crate::door::Lock;
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::ident::Ident;
use crate::magic::LootCell;
use crate::magic::loot::{self, Finder, Origin, Spec};
use crate::object::{Stack, add_to_pile};
use crate::rng::Rng;
use crate::wealth::{self, PurseSpec, Source};
use std::collections::{BTreeMap, BTreeSet};

pub use contents::{Shape, Terrain, contents};
pub(crate) use local::Fall;

/// The generators' version: bumped by any change to what a generator makes from a seed and a
/// place (docs/dev/mapgen.md "The generator's version"). A save records it and is refused by a
/// build with another (`save::SaveError::GeneratorMismatch`), since a stored chunk is kept as its
/// differences from regenerated terrain (docs/design/continuous-world.md §3.3); the golden chunk
/// hashes (`golden_tests.rs`) fail until it is bumped.
pub const MAPGEN_VERSION: u32 = 23;

/// Attempts before giving up on a level (each with its own derived stream).
const MAX_ATTEMPTS: u32 = 16;

/// The four directions corridors, tunnels, and flood fills use.
const CARDINALS: [Dir; 4] = [Dir::N, Dir::E, Dir::S, Dir::W];

/// Why a level could not be generated.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GenError {
    #[error("`{0}` is neither a level of a dungeon branch nor a local area of the overworld")]
    NotAGeneratedLevel(String),
    #[error("{0}")]
    Content(String),
    #[error("no valid map after {0} attempts")]
    Exhausted(u32),
}

/// The terrain and light ids generators build with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Palette {
    /// Solid rock; rock that touches open ground becomes `wall`.
    pub void: TerrainId,
    pub wall: TerrainId,
    pub floor: TerrainId,
    pub door_closed: TerrainId,
    pub door_open: TerrainId,
    pub stairs_up: TerrainId,
    pub stairs_down: TerrainId,
    pub water: TerrainId,
    /// Deep water: a cave pool's middle, where only a swimmer goes (`deep.rs`).
    pub deep_water: TerrainId,
    /// Wall torches lighting rooms.
    pub sconce: TerrainId,
    /// Faintly glowing cave fungus.
    pub fungus: TerrainId,
    /// Hanging lamps lighting caves.
    pub lamp: LightId,
}

impl Palette {
    /// Looks up the ids generators need; content with dungeon branches must provide them.
    pub(crate) fn resolve(content: &Content) -> Result<Self, String> {
        let terrain = |id: &str| {
            content
                .terrain_id(id)
                .ok_or_else(|| format!("procedural generation needs terrain `{id}`"))
        };
        let pal = Palette {
            void: terrain("void")?,
            wall: terrain("wall")?,
            floor: terrain("floor")?,
            door_closed: terrain("door_closed")?,
            door_open: terrain("door_open")?,
            stairs_up: terrain("stairs_up")?,
            stairs_down: terrain("stairs_down")?,
            water: terrain("water")?,
            deep_water: terrain("deep_water")?,
            sconce: terrain("sconce")?,
            fungus: terrain("fungus")?,
            lamp: content
                .light_id("lamp")
                .ok_or("procedural generation needs light `lamp`")?,
        };
        let def = |t: TerrainId| content.terrain(t);
        let checks = [
            (
                !def(pal.void).walkable && !def(pal.wall).walkable,
                "`void` and `wall` must not be walkable",
            ),
            (
                def(pal.floor).walkable && def(pal.water).walkable && def(pal.fungus).walkable,
                "`floor`, `water`, and `fungus` must be walkable",
            ),
            (
                !def(pal.water).flows(),
                "`water` must be still water (generated pools have no flow)",
            ),
            (
                def(pal.door_closed).opens_to == Some(pal.door_open),
                "`door_closed` must open to `door_open`",
            ),
            (
                def(pal.stairs_up).stairs == Some(StairsDir::Up)
                    && def(pal.stairs_down).stairs == Some(StairsDir::Down),
                "`stairs_up` and `stairs_down` must be stairs up and down",
            ),
            (
                def(pal.sconce).transparent && def(pal.sconce).light.is_some(),
                "`sconce` must be transparent (it stands in a room's corner) and emit light",
            ),
        ];
        match checks.iter().find(|(ok, _)| !ok) {
            Some((_, problem)) => Err(format!("procedural generation: {problem}")),
            None => Ok(pal),
        }
    }
}

/// What a generator must provide besides the map itself.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Needs<'a> {
    /// Whether the level gets a staircase down.
    pub down: bool,
    /// Creatures that may patrol the level.
    pub creatures: &'a [CreatureId],
    /// The key to the rooms the level locks (the branch's); `None`: it locks none.
    pub key: Option<ObjectId>,
    /// Vaults (ids) the level stamps for certain (its branch level's `vaults`): a generator
    /// that cannot fit one fails the attempt.
    pub vaults: &'a [String],
    /// The seal gates the level asks for, fewest and most (`seals.rs`); `[0, 0]`: none.
    pub seals: [u8; 2],
}

/// A level under construction.
#[derive(Clone, Debug)]
pub(crate) struct Canvas<'a> {
    pub content: &'a Content,
    pub pal: Palette,
    /// How often the level's rooms are special, and with what (the branch's odds at its depth).
    pub room_odds: &'a RoomOdds,
    /// How often the level has a shop, and what kind (the branch's); `None`: no shops at all.
    pub shop_odds: Option<&'a ShopOdds>,
    /// The vaults that may be stamped here ([`Vault::stamps_on`]), in the content's order.
    pub vaults: Vec<&'a Vault>,
    pub terrain: Grid<TerrainId>,
    /// The ground under features and doors laid on other ground than the palette's floor
    /// (`crate::ground`; [`Canvas::set`] keeps it).
    pub ground: BTreeMap<Pos, TerrainId>,
    pub lights: BTreeMap<Pos, LightId>,
    /// Altars: stamped from vaults, an altar room's (`special.rs`), and a minster's.
    pub altars: BTreeMap<Pos, Altar>,
    /// The weights an altar room draws its altar's side by, and the church a generated altar
    /// of that church's side is named for (the branch's at its depth).
    pub altar_odds: (AltarWeights, Option<FaithId>),
    /// Flow of running water stamped from vaults (generators make none of their own).
    pub flow: BTreeMap<Pos, Flow>,
    /// Objects stamped from vaults, and keys to locked rooms.
    pub objects: BTreeMap<Pos, Vec<Stack>>,
    /// Traps stamped from vaults.
    pub traps: BTreeMap<Pos, Trap>,
    /// Where vaults stamped loot to roll, and what it may be.
    pub loot: Vec<(Pos, LootCell)>,
    /// Where vaults stamped monster pools to draw, and who may come.
    pub monsters: Vec<VaultMonsters>,
    /// Locks on closed doors: stamped from vaults, and on locked rooms.
    pub locks: BTreeMap<Pos, Lock>,
    /// Secret doors stamped from vaults.
    pub secrets: BTreeMap<Pos, Secret>,
    /// Chests stamped from vaults, their level the floor's once it is known.
    pub chests: BTreeMap<Pos, Chest>,
    /// Named places stamped from vaults (a legend's `name` and `note`: an inscribed statue).
    pub places: BTreeMap<Pos, Place>,
    pub creatures: Vec<CreatureSpawn>,
    /// Special rooms (`special.rs`).
    pub rooms: Vec<SpecialRoom>,
    /// The effect covering the whole level, if one drawn for a room does (`special.rs`).
    pub pervading: Option<RoomEffectId>,
    /// The level's item level: a shop's goods are made at it (`shop.rs`).
    pub item_level: u8,
    /// Whether the level has another level below it (some effects need one).
    pub below: bool,
    /// The level's least danger (for a player of level 1): a den with its own
    /// population needs a type of it that weighs something there (`den::peopled`).
    pub least: u8,
    /// The branch's own population: a den kind that names factions needs one of them in it
    /// (`den::peopled`).
    pub population: &'a [CreatureId],
    /// Shops (`shop.rs`), their keepers among `creatures`.
    pub shops: Vec<ShopPlan>,
    /// Cells stamped from vaults; later passes leave them alone.
    pub stamped: Grid<bool>,
    /// The entrances of the vaults the level names (`Needs::vaults`), as stamped: what a way up
    /// from below is placed near (`way_up.rs`).
    pub named_doors: Vec<Pos>,
    pub up: Option<Pos>,
    pub down: Option<Pos>,
    /// A layer boss's lair's hidden way down, stamped as floor: its cell and the stairs' terrain
    /// ([`Vault::down`], `world/levels/layer_boss.rs`).
    pub lair: Option<(Pos, TerrainId)>,
    /// A mines floor's lodes where they are left in the rock (`mines.rs`): its veins lie there
    /// (`vein.rs`). Empty on other floors.
    pub lodes: Vec<Pos>,
    /// Its seal gates and stones (`seals.rs`).
    pub seals: Seals,
    /// Its room graph, as a kind that keeps one made it (`graph.rs`; `ascmearc-cli gen` prints
    /// it).
    pub plan: Option<graph::Plan>,
    /// The shape a caves floor grows inside (`outline.rs`): the cells [`Canvas::is_inner`]
    /// accepts besides the map's edge; `None`, every inner cell (a `box`).
    pub outline: Option<Grid<bool>>,
}

impl<'a> Canvas<'a> {
    fn new(
        content: &'a Content,
        pal: Palette,
        (room_odds, shop_odds): (&'a RoomOdds, Option<&'a ShopOdds>),
        vaults: Vec<&'a Vault>,
        (width, height): (i32, i32),
    ) -> Self {
        Self {
            content,
            pal,
            room_odds,
            shop_odds,
            vaults,
            terrain: Grid::new(width, height, pal.void),
            ground: BTreeMap::new(),
            lights: BTreeMap::new(),
            altars: BTreeMap::new(),
            altar_odds: (AltarWeights::default(), None),
            flow: BTreeMap::new(),
            objects: BTreeMap::new(),
            traps: BTreeMap::new(),
            loot: Vec::new(),
            monsters: Vec::new(),
            locks: BTreeMap::new(),
            secrets: BTreeMap::new(),
            chests: BTreeMap::new(),
            places: BTreeMap::new(),
            creatures: Vec::new(),
            rooms: Vec::new(),
            pervading: None,
            item_level: 1,
            below: false,
            least: 0,
            population: &[],
            shops: Vec::new(),
            stamped: Grid::new(width, height, false),
            named_doors: Vec::new(),
            up: None,
            down: None,
            lair: None,
            lodes: Vec::new(),
            seals: Seals::default(),
            plan: None,
            outline: None,
        }
    }

    pub fn width(&self) -> i32 {
        self.terrain.width()
    }

    pub fn height(&self) -> i32 {
        self.terrain.height()
    }

    /// Inside the map, not on its outer edge (which always stays solid), and inside the floor's
    /// outline (`outline.rs`).
    pub fn is_inner(&self, p: Pos) -> bool {
        p.x > 0
            && p.y > 0
            && p.x < self.width() - 1
            && p.y < self.height() - 1
            && self.outline.as_ref().is_none_or(|o| o[p])
    }

    /// How many cells [`Canvas::is_inner`] accepts.
    pub fn inner_area(&self) -> i32 {
        match &self.outline {
            Some(o) => o.cells().iter().filter(|c| **c).count() as i32,
            None => (self.width() - 2) * (self.height() - 2),
        }
    }

    /// Terrain at `p`; rock outside the map.
    pub fn get(&self, p: Pos) -> TerrainId {
        self.terrain.get(p).copied().unwrap_or(self.pal.void)
    }

    pub fn is_rock(&self, p: Pos) -> bool {
        let t = self.get(p);
        t == self.pal.void || t == self.pal.wall
    }

    /// Whether a vault was stamped on `p`.
    pub fn is_stamped(&self, p: Pos) -> bool {
        self.stamped.get(p).copied().unwrap_or(false)
    }

    /// Walkable, or a door the player can open.
    pub fn is_passable(&self, p: Pos) -> bool {
        self.terrain.get(p).is_some_and(|t| {
            let def = self.content.terrain(*t);
            def.walkable || def.is_closed_door()
        })
    }

    pub fn is_walkable(&self, p: Pos) -> bool {
        self.terrain
            .get(p)
            .is_some_and(|t| self.content.terrain(*t).walkable)
    }

    /// Plain floor nothing has claimed yet: no vault, stairs, light, or creature.
    pub fn is_free_floor(&self, p: Pos) -> bool {
        self.get(p) == self.pal.floor
            && !self.is_stamped(p)
            && !self.lights.contains_key(&p)
            && !self.creatures.iter().any(|c| c.pos == p)
    }

    /// The 3×3 block around `p` is free floor (a roomy spot for stairs).
    pub fn is_open_area(&self, p: Pos) -> bool {
        (-1..=1).all(|dy| (-1..=1).all(|dx| self.is_free_floor(Pos::new(p.x + dx, p.y + dy))))
    }

    /// Sets the terrain of `p`; a feature or a door laid on plain ground keeps it under it
    /// (`crate::ground::keep`).
    pub fn set(&mut self, p: Pos, t: TerrainId) {
        if let Some(&old) = self.terrain.get(p) {
            let ground = (&mut self.ground, Some(self.pal.floor));
            crate::ground::keep(self.content, ground, p, (old, t));
        }
        self.terrain.set(p, t);
    }

    /// Every cell, row by row.
    pub fn cells(&self) -> impl Iterator<Item = Pos> + use<> {
        let (w, h) = (self.width(), self.height());
        (0..h).flat_map(move |y| (0..w).map(move |x| Pos::new(x, y)))
    }

    /// Places a staircase; the up staircase is also where the player arrives.
    pub fn place_stairs(&mut self, p: Pos, dir: StairsDir) {
        match dir {
            StairsDir::Up => {
                self.set(p, self.pal.stairs_up);
                self.up = Some(p);
            }
            StairsDir::Down => {
                self.set(p, self.pal.stairs_down);
                self.down = Some(p);
            }
        }
    }

    /// Spawns `creature` at `start` patrolling `route` if every step stays on walkable terrain
    /// and the route loops back; returns whether it was placed.
    pub fn add_patrol(&mut self, creature: CreatureId, start: Pos, route: Vec<Dir>) -> bool {
        let mut p = start;
        for dir in &route {
            p = p.step(*dir);
            if !self.is_walkable(p) {
                return false;
            }
        }
        if p != start || !self.is_free_floor(start) {
            return false;
        }
        self.creatures.push(CreatureSpawn {
            creature,
            faction: None,
            alignment: None,
            npc: None,
            pos: start,
            route,
            carry: Vec::new(),
            equipment: Default::default(),
            rolls_gear: true,
            asleep: false,
            status: Vec::new(),
        });
        true
    }

    /// Rock that touches open ground (8-neighborhood) becomes wall; deeper rock stays void.
    fn build_walls(&mut self) {
        let mut walls = Vec::new();
        for p in self.cells() {
            if self.get(p) != self.pal.void || self.is_stamped(p) {
                continue;
            }
            if Dir::ALL.iter().any(|d| !self.is_rock(p.step(*d))) {
                walls.push(p);
            }
        }
        for p in walls {
            self.set(p, self.pal.wall);
        }
    }
}

/// Generates the level `id` for a run of campaign `campaign` with `seed`: a branch level (e.g.
/// `depths:3`; on a branch's first level the up staircase leads to `entered_from`, or nowhere if
/// `None`) or a local area of the campaign's overworld (`local:12,30`).
pub fn generate(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    entered_from: Option<&str>,
) -> Result<LevelTemplate, GenError> {
    generate_with(content, (campaign, seed), id, entered_from, Finder::NONE)
}

/// [`generate`] for a player whose talents give their finds `finder` ([`Finder`]: Treasure
/// hunter, Hoard sense): the same draws from the same
/// streams, so the map is the same; only what its loot rolls may differ.
pub fn generate_with(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    entered_from: Option<&str>,
    finder: Finder,
) -> Result<LevelTemplate, GenError> {
    let visit = Visit {
        finder,
        ..Visit::default()
    };
    generate_for(content, (campaign, seed), id, entered_from, &visit)
}

/// A branch's floors repeat a random vault only every this many floors at the soonest.
const VAULT_PHASES: usize = 4;

/// The vaults that may be stamped on `def`'s level at `depth` ([`Vault::stamps_on`]): pinned ones
/// (named by a level, so stamped by [`Needs::vaults`] anyway) as they are, and of the random ones
/// only the phase of this depth that suit the floor's `danger` ([`Vault::suits`]). The run's seed
/// shuffles the branch's random vaults and deals them round the phases, so a vault can come at
/// most every [`VAULT_PHASES`] floors of the branch, and which ones differs from run to run and
/// branch to branch; a run keeps no count of what it met. The deal is made before the danger is
/// asked, so a vault's `danger` changes no other vault's phase.
fn spaced_vaults<'a>(
    content: &'a Content,
    seed: u64,
    (def, depth): (&DungeonDef, u32),
    danger: u8,
) -> Vec<&'a Vault> {
    let mut all: Vec<&Vault> = (content.vaults().iter())
        .filter(|v| v.stamps_on(def, depth))
        .collect();
    let mut random: Vec<&Vault> = all.iter().copied().filter(|v| !v.pinned).collect();
    // Sorted by id first: the content's order must not decide the deal.
    random.sort_by(|a, b| a.id().cmp(b.id()));
    Rng::stream(seed, &format!("vault_phases/{}", def.id)).shuffle(&mut random);
    let phase = depth as usize % VAULT_PHASES;
    let mine: Vec<&Vault> = (random.iter().copied().enumerate())
        .filter(|(i, _)| i % VAULT_PHASES == phase)
        .map(|(_, v)| v)
        .collect();
    all.retain(|v| v.pinned || (v.suits(danger) && mine.iter().any(|m| m.id() == v.id())));
    all
}

/// Whom a level is generated for, as they first come: what their talents give their finds
/// (`finder`), their level (a player-scaled danger reads it), the unique creature types the
/// run has met (none comes twice), and those slain (a slain layer boss's floor has no lair; a
/// Pit's floor is given its own warden here once the Pit is sealed: its hall is made without it).
/// Its contents read it when the level is committed ([`contents`]); its terrain reads only the
/// [`Shape`] taken from it, so the map is otherwise the same for anyone.
#[derive(Clone, Copy, Debug, Default)]
pub struct Visit<'a> {
    /// The finder (`magic/finder.rs`): its items, and its purses' coins and gems
    /// ([`crate::wealth::purse`]; Hoard sense).
    pub finder: Finder,
    pub player_level: u8,
    pub uniques: Option<&'a std::collections::BTreeSet<String>>,
    pub slain: Option<&'a std::collections::BTreeSet<String>>,
    /// The drop pool's uniques the run has found (none comes twice; `magic/drop_pool.rs`).
    pub dropped: Option<&'a std::collections::BTreeSet<String>>,
    /// The run's campaign, whose quests protect gear from its condition (empty: every
    /// campaign's, a test's own scenario).
    pub campaign: &'a str,
}

/// What making a level took, for the timing report (`ascmearc-cli sweep --time`,
/// docs/dev/mapgen.md "Generation time"): the generator that made it (none for a local area of
/// an overworld), the size it was asked for, and the attempts used, the failed ones included.
/// Core counts; only the CLI reads the clock.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Effort {
    pub kind: Option<GeneratorKind>,
    pub size: (i32, i32),
    pub attempts: u32,
    /// The room graph of the attempt that made it, if its kind keeps one (`graph.rs`).
    pub plan: Option<graph::Plan>,
}

/// [`generate_with`], with what it took ([`Effort`]): the same level from the same draws.
pub fn generate_measured(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    finder: Finder,
) -> (Result<LevelTemplate, GenError>, Effort) {
    let visit = Visit {
        finder,
        ..Visit::default()
    };
    let mut effort = Effort::default();
    let made = generate_counting(content, (campaign, seed), id, None, (&visit, &mut effort));
    (made, effort)
}

/// [`generate_measured`] for a local area whose sides have the ports `edges` names instead of
/// the routers' (`ascmearc-cli gen --edge`; the sides it does not name keep theirs).
pub fn generate_local_with_ports(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    edges: &[local::Port],
) -> (Result<LevelTemplate, GenError>, Effort) {
    let mut effort = Effort::default();
    let made = local::generate(content, (campaign, seed), id, &mut effort, edges)
        .map(|terrain| contents(content, terrain, &Visit::default()));
    (made, effort)
}

/// [`generate_with`] for the player `visit` describes.
pub fn generate_for(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    entered_from: Option<&str>,
    visit: &Visit,
) -> Result<LevelTemplate, GenError> {
    let mut effort = Effort::default();
    generate_counting(
        content,
        (campaign, seed),
        id,
        entered_from,
        (visit, &mut effort),
    )
}

/// [`generate_for`], counting into `effort` what it takes: the level's [`terrain`], then its
/// [`contents`] for `visit`, the one moment it is committed.
fn generate_counting(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    entered_from: Option<&str>,
    (visit, effort): (&Visit, &mut Effort),
) -> Result<LevelTemplate, GenError> {
    let shape = Shape::of(content, id, visit);
    let terrain = terrain_counting(content, (campaign, seed), id, entered_from, (shape, effort))?;
    let visit = Visit { campaign, ..*visit };
    Ok(contents(content, terrain, &visit))
}

/// The terrain of level `id`, as [`generate`] makes it, with nothing of the run but `shape`
/// ([`Terrain`], [`Shape`]): what a worker may make ahead and a store may make again
/// (docs/design/continuous-world.md §3.2). Its contents are drawn when it is committed
/// ([`contents`]).
pub fn terrain(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    entered_from: Option<&str>,
    shape: Shape,
) -> Result<Terrain, GenError> {
    let effort = &mut Effort::default();
    terrain_counting(content, (campaign, seed), id, entered_from, (shape, effort))
}

/// The terrain of the surface's square `id` made `size` cells (docs/design/continuous-world.md
/// §3.1, §9.2; `world/levels/surface.rs`, [`Content::surface_square`]): a land square, the local
/// area `local:x,y` as [`terrain`] makes it at [`local::SIZE`]; a lake's or a river's, the fill;
/// a mountain's, the rock chunk `rock:x,y,z` (`fill.rs`). Its streams are read from `fall`, the
/// run's drainage of the campaign's overworld ([`Fall::of_world`]), made once for the run.
pub(crate) fn square_terrain(
    content: &Content,
    at: (&str, u64),
    id: &str,
    size: (i32, i32),
    fall: &Fall,
) -> Result<Terrain, GenError> {
    if let Some(made) = fill::make(content, at, id, (size, fall)) {
        return made;
    }
    local::make_square(content, at, id, size, fall)
}

/// [`terrain`], counting into `effort` what it takes.
fn terrain_counting(
    content: &Content,
    (campaign, seed): (&str, u64),
    id: &str,
    entered_from: Option<&str>,
    (shape, effort): (Shape, &mut Effort),
) -> Result<Terrain, GenError> {
    if content.local_area(campaign, id).is_some() {
        return local::generate(content, (campaign, seed), id, effort, &[]);
    }
    let (def, depth, plan) = floor_plan(content, seed, id)
        .ok_or_else(|| GenError::NotAGeneratedLevel(id.to_string()))?;
    effort.kind = Some(plan.generator.kind());
    effort.size = (plan.width, plan.height);
    let pal = Palette::resolve(content).map_err(GenError::Content)?;
    // A tower is built of its own terrain (`tower.rs`).
    let pal = match def.tower {
        Some(_) => tower::palette(content, pal).map_err(GenError::Content)?,
        None => pal,
    };
    // A puzzle floor's walls nothing breaks (`walls`, checked at load): the palette's, and a
    // vault's stamped walls of the plain wall too (below).
    let plain_wall = pal.wall;
    let walls = plan.walls.as_deref().and_then(|w| content.terrain_id(w));
    let pal = match walls {
        Some(wall) => Palette { wall, ..pal },
        None => pal,
    };
    let odds = (&plan.room_odds, plan.shop_odds.as_ref());
    // A layer boss not yet slain keeps its lair here, with the floor's way down hidden in it
    // (`world/levels/layer_boss.rs`).
    // A Pit's warden's hall is stamped whether the warden lives or not; slain (its Pit sealed),
    // the hall is made without it (`world/levels/pit.rs`).
    let slain = shape.boss_slain;
    let boss = (def.boss_at(depth)).filter(|_| def.portal.is_some() || !slain);
    let warden_gone = boss.filter(|_| slain).map(|b| b.creature);
    // Its lair hides the floor's way down, where the floor leads anywhere.
    let lair = boss.is_some() && def.leads_down(depth);
    let needs = Needs {
        // A tower's every floor has both: its `>` down, its `<` up.
        down: (def.leads_down(depth) && boss.is_none()) || def.tower.is_some(),
        creatures: &plan.creatures,
        key: plan.key,
        vaults: boss.map_or(plan.vaults.as_slice(), |b| std::slice::from_ref(&b.vault)),
        seals: plan.seals,
    };
    // A Pit's floors lead only to its own: the neighbours are the floor's
    // siblings, and its first floor's `<` is where it was entered from.
    let up_to = match (depth > 1, def.endless.is_some() || def.below.is_some()) {
        (true, _) => Some(sibling(id, depth - 1)),
        // A branch between two levels climbs to its `above` however it was entered (the
        // Skeul Hir, entered from Gimmwīc, climbs to Lytelscræf 2).
        (false, _) if def.above.is_some() => def.above.clone(),
        // However the first floor was reached (from the second, it may be), it climbs out: an
        // endless branch's, and a way up's.
        (false, true) => content.way_into(id).map(str::to_string),
        (false, false) => entered_from.map(str::to_string),
    };
    // A lair's hidden way down leads where the `>` would (the stairs need not be placed).
    let down_to = def
        .leads_down(depth)
        .then(|| def.down_to(id, depth))
        .flatten();
    // A tower's floors go up: its `<` to the floor above, its `>` to the one below.
    let (up_to, down_to) = match def.tower_ways(depth) {
        Some((up, down)) => (Some(up), Some(down)),
        None => (up_to, down_to),
    };
    let ways_up = content.ways_up_from(id);

    // The danger the floor's pools draw at, which a vault's `danger` asks (`Vault::suits`).
    let danger = (content.spawning(id)).map_or(0, |(rule, at, _)| rule.at(at, shape.player_level));
    // What every floor of the branch shares (`site.rs`): the same for every attempt.
    let mine_site = match &plan.generator {
        Generator::Mines(_) => {
            site::mine_floor(content, seed, def, (depth, (plan.width, plan.height)))
        }
        _ => None,
    };
    let castle_site = match &plan.generator {
        Generator::Castle(_) => castle::site::castle_site(content, seed, def),
        _ => None,
    };
    // The shape a caves floor grows inside, drawn once for every attempt (`outline.rs`).
    let outline = match &plan.generator {
        Generator::Caves(p) => outline::mask(
            outline::draw(&p.outline, seed, id),
            (plan.width, plan.height),
        ),
        _ => None,
    };
    for attempt in 0..MAX_ATTEMPTS {
        effort.attempts = attempt + 1;
        let mut rng = Rng::map(seed, id, attempt);
        let vaults = spaced_vaults(content, seed, (def, depth), danger);
        let size = (plan.width, plan.height);
        let mut canvas = Canvas::new(content, pal, odds, vaults, size);
        canvas.outline = outline.clone();
        canvas.item_level = content.item_level(id);
        canvas.least = content
            .spawning(id)
            .map_or(0, |(rule, depth, _)| rule.at(depth, 1));
        canvas.population = content.spawning(id).map_or(&[], |(_, _, s)| &s.population);
        canvas.below = needs.down;
        canvas.altar_odds = (plan.altars, plan.altar_faith);
        let built = match &plan.generator {
            Generator::Rooms(p) => rooms::build(&mut canvas, &mut rng, needs, p),
            Generator::Caves(p) => caves::build(&mut canvas, &mut rng, needs, p),
            Generator::Tunnels(p) => tunnels::build(&mut canvas, &mut rng, needs, p),
            Generator::Passage(p) => tunnels::build_passage(&mut canvas, &mut rng, needs, p),
            Generator::Minster(p) => minster::build(&mut canvas, &mut rng, needs, p),
            Generator::Mines(p) => mine_site
                .as_ref()
                .and_then(|site| mines::build(&mut canvas, &mut rng, (needs, site), p)),
            Generator::Tower(p) => (def.tower.as_ref())
                .and_then(|t| tower::build(&mut canvas, &mut rng, (t, p), depth)),
            // A climbing castle's top floor is its roof (`castle/roof.rs`).
            Generator::Castle(_) if def.is_roof(depth) => (castle_site.as_ref())
                .and_then(|site| castle::roof::build(&mut canvas, &mut rng, (needs, site, depth))),
            Generator::Castle(p) => (castle_site.as_ref())
                .and_then(|site| castle::build(&mut canvas, &mut rng, (needs, site, depth), p)),
        };
        if built.is_none() {
            continue;
        }
        let Some(extra) = way_up::place(&mut canvas, &ways_up) else {
            continue;
        };
        if plan.generator.kind() == GeneratorKind::Caves {
            deep::lay(&mut canvas, seed, id);
        }
        // A tower's walls are built, and its outside is no rock to wall in.
        if plan.generator.kind() != GeneratorKind::Tower {
            canvas.build_walls();
        }
        if let Some(wall) = walls {
            // A vault's other walls that break go too (a dug one would bare the rock behind
            // it, which shows as the plain wall): nothing on such a floor is dug.
            let breaks = |t: TerrainId| {
                let def = content.terrain(t);
                def.breaks.is_some() && !def.walkable && !def.transparent
            };
            let plain: Vec<Pos> = (canvas.terrain.iter())
                .filter(|(_, t)| **t == plain_wall || breaks(**t))
                .map(|(p, _)| p)
                .collect();
            plain.into_iter().for_each(|p| canvas.terrain[p] = wall);
        }
        let (Some(up), down) = (canvas.up, canvas.down) else {
            continue;
        };
        if down.is_some() != needs.down || canvas.lair.is_some() != lair {
            continue;
        }
        if let Some(gone) = warden_gone {
            canvas.creatures.retain(|c| c.creature != gone);
        }
        // A castle that climbs (`climbs`): past the gate floor its way in is a `>` back down,
        // and every way on a `<` up.
        let (in_dir, on_dir) = match (def.climbs, depth > 1) {
            (true, true) => (StairsDir::Down, StairsDir::Up),
            (true, false) => (StairsDir::Up, StairsDir::Up),
            (false, _) => (StairsDir::Up, StairsDir::Down),
        };
        let stair_terrain = |dir| match dir {
            StairsDir::Up => canvas.pal.stairs_up,
            StairsDir::Down => canvas.pal.stairs_down,
        };
        let turned = [(Some(up), in_dir), (down, on_dir)];
        for (pos, t) in turned.map(|(p, dir)| (p, stair_terrain(dir))) {
            if let Some(pos) = pos {
                canvas.terrain.set(pos, t);
            }
        }
        let mut stairs = vec![StairsLink {
            pos: up,
            dir: in_dir,
            to: up_to.as_deref().map(Ident::new),
            name: None,
        }];
        if let Some(pos) = down {
            stairs.push(StairsLink {
                pos,
                dir: on_dir,
                to: down_to.as_deref().map(Ident::new),
                name: None,
            });
        }
        stairs.extend(extra);
        let item_level = content.item_level(id);
        // A vault's chests are of the floor's level.
        let chests = (canvas.chests.into_iter())
            .map(|(p, chest)| {
                (
                    p,
                    Chest {
                        level: item_level,
                        ..chest
                    },
                )
            })
            .collect();
        let mut template = LevelTemplate {
            id: id.to_string(),
            name: def.level_name(depth),
            arrival: None,
            ambient: plan.ambient,
            // A tower's floors stand under the sky (docs/design/wizard-tower.md §7), and so does a
            // climbing castle's roof.
            kind: match def.tower.is_some() || def.is_roof(depth) {
                true => LevelKind::Outdoor,
                false => LevelKind::Dungeon,
            },
            terrain: canvas.terrain,
            ground: canvas.ground,
            floor: Some(canvas.pal.floor),
            player_start: Some(up),
            creatures: canvas.creatures,
            stairs,
            lights: canvas.lights,
            altars: canvas.altars,
            flow: canvas.flow,
            objects: canvas.objects,
            traps: canvas.traps,
            locks: canvas.locks,
            chests,
            statues: BTreeMap::new(),
            secrets: canvas.secrets,
            hidden: (boss.zip(canvas.lair))
                .map(|(b, lair)| layer_boss_stairs(content, b, lair, down_to.clone()))
                .into_iter()
                .collect(),
            places: canvas.places,
            regions: Vec::new(),
            rooms: canvas.rooms,
            folk: Default::default(),
            pervading: canvas.pervading,
            shops: canvas.shops,
            item_level,
            loot: Vec::new(),
            // Its vaults' pools, until they are drawn: a key one carries counts (`connect.rs`).
            monsters: canvas.monsters,
            outside_cap: Default::default(),
            // Under the open sky it is the weather's.
            temperature: plan.temperature.filter(|_| !def.is_roof(depth)),
            ice: Default::default(),
            // Its branch's, asked of [`Content::spawning`].
            spawning: None,
            burial: None,
            // A tower's floor stands over its clearing, `depth` storeys up: its air cells show
            // the clearing (docs/dev/towers.md).
            below: def.tower.as_ref().map(|t| t.clearing.clone()),
            storey: match def.tower {
                Some(_) => u8::try_from(depth).unwrap_or(u8::MAX),
                None => 0,
            },
            seals: canvas.seals,
            no_teleport: plan.no_teleport,
        };
        // A level that keeps a hidden way's far end picks its cell now (`hidden.rs`).
        let hides = |t: &mut LevelTemplate| {
            (def.hidden_location(depth))
                .is_none_or(|h| hidden::place(t, content, (seed, pal), h, &canvas.stamped))
        };
        if connect::validate(&template, content).is_ok() && hides(&mut template) {
            // From its own stream, so a floor without them is exactly its old self.
            let hollows =
                hidden_cave::place(&mut template, content, (seed, pal), plan, &canvas.stamped);
            treasury::seal(&mut template, content, pal);
            hide_traps(&mut template, content, pal, seed, plan);
            hide_secrets(&mut template, content, seed, plan, &canvas.stamped);
            // From its own stream: only walls change (`vein.rs`), which no content reads.
            let danger = content.floor_danger(id, shape.player_level);
            vein::lay(
                &mut template,
                content,
                (seed, pal),
                (plan, danger),
                (&canvas.stamped, &canvas.lodes, hollows.as_ref()),
            );
            effort.plan = canvas.plan;
            shallows::grade(&mut template.terrain, content);
            let floor = (pal, canvas.stamped, hollows);
            return Ok(Terrain::floor(seed, template, canvas.loot, floor));
        }
    }
    Err(GenError::Exhausted(MAX_ATTEMPTS))
}

/// A lair's hidden way down: the level keeps it as a hidden location named for the boss, which
/// its death reveals (`world/levels/layer_boss.rs`).
fn layer_boss_stairs(
    content: &Content,
    boss: &crate::content::LayerBoss,
    (at, terrain): (Pos, TerrainId),
    to: Option<String>,
) -> (Pos, crate::content::HiddenLocation) {
    let creature = content.creature(boss.creature);
    let hidden = crate::content::HiddenLocation {
        id: creature.id.clone(),
        terrain,
        to: to.as_deref().map(Ident::new),
        name: creature.name.clone(),
        opens: None,
    };
    (at, hidden)
}

/// The branch, depth, and plan of floor `id` ([`endless_plan`]); `None` if it is no generated
/// floor of a branch.
fn floor_plan<'a>(
    content: &'a Content,
    seed: u64,
    id: &str,
) -> Option<(&'a DungeonDef, u32, &'a LevelPlan)> {
    let (def, depth) = content.branch_level(id)?;
    let plan = def.plan(depth)?;
    Some((def, depth, endless_plan((def, depth), plan, seed, id)))
}

/// The plan of a floor of an endless branch, drawn as it is made from its own stream
/// `floor_kind/<level id>`, so the draw moves nothing else: with the branch's `caves` percent
/// its caves plan ([`DungeonDef::caves_plan`]), else `plan`, the template's. Any other branch's
/// floor keeps `plan`.
fn endless_plan<'a>(
    (def, depth): (&'a DungeonDef, u32),
    plan: &'a LevelPlan,
    seed: u64,
    id: &str,
) -> &'a LevelPlan {
    let (Some(endless), Some(caves)) = (def.endless, def.caves_plan()) else {
        return plan;
    };
    // A floor with a row of its own is made by it.
    if def.pinned(depth) {
        return plan;
    }
    if Rng::stream(seed, &format!("floor_kind/{id}")).chance(endless.caves.into()) {
        caves
    } else {
        plan
    }
}

/// Hides the branch's traps on a generated level: `traps_per_level` of them,
/// each of a kind from the branch's list, all hidden. They are drawn from the level's own trap
/// stream ([`Rng::traps`]), so the rest of the level is the same with or without them. A trap
/// lies on plain floor that nothing else claims: never on or next to a staircase (the player
/// arrives there), never on a creature's patrol nor on a route a vault's monster pool writes
/// ([`patrolled`]: creatures do not know where traps are, and would spring one every round), nor
/// where objects lie or a light stands, nor in a shop, nor in a sealed room (a greater treasure
/// room).
fn hide_traps(
    template: &mut LevelTemplate,
    content: &Content,
    pal: Palette,
    seed: u64,
    plan: &LevelPlan,
) {
    // No teleport trap where teleports fail (`no_teleport`), a vault's neither.
    let teleport = |t: TrapId| content.trap(t).effect == TrapEffect::Teleport;
    if plan.no_teleport {
        template.traps.retain(|_, trap| !teleport(trap.kind));
    }
    let kinds: Vec<TrapId> = (plan.traps.iter().copied())
        .filter(|&t| !(plan.no_teleport && teleport(t)))
        .collect();
    if kinds.is_empty() {
        return;
    }
    let mut rng = Rng::traps(seed, &template.id);
    let [least, most] = plan.traps_per_level;
    let count = least + rng.below(most - least + 1);
    let patrolled = patrolled(template);
    // A lair's hidden way down counts: it will be stairs.
    let near_stairs = |p: Pos| {
        (template.stairs.iter().map(|s| s.pos))
            .chain(template.hidden.keys().copied())
            .any(|s| s.chebyshev(p) <= 1)
    };
    // A sealed room (a greater treasure room) is walled up: nothing springs in it.
    let sealed = |p: Pos| {
        (template.rooms.iter())
            .any(|r| content.room_effect(r.effect).sealed.is_some() && r.contains(p))
    };
    let mut free: Vec<Pos> = (template.terrain.iter())
        .filter(|&(p, t)| {
            *t == pal.floor
                && !sealed(p)
                && !near_stairs(p)
                && !patrolled.contains(&p)
                && !template.objects.contains_key(&p)
                && !template.lights.contains_key(&p)
                && !template.traps.contains_key(&p)
                && !template.shops.iter().any(|s| s.contains(p))
        })
        .map(|(p, _)| p)
        .collect();
    for _ in 0..count {
        if free.is_empty() {
            break;
        }
        let at = free.swap_remove(rng.index(free.len()));
        let kind = kinds[rng.index(kinds.len())];
        (template.traps).insert(at, Trap::new(kind, content.trap(kind), false, None));
    }
}

/// The cells creatures walk on their patrols, where they start included, and the cells a vault's
/// monster pool walks the route its map writes from any cell it marks (its draws come after the
/// traps, and a written route is not walked round them, #2070).
fn patrolled(template: &LevelTemplate) -> std::collections::BTreeSet<Pos> {
    let mut patrolled = std::collections::BTreeSet::new();
    let spawns = (template.creatures.iter()).map(|s| (s.pos, &s.route));
    let pools = (template.monsters.iter())
        .filter(|m| !m.route.is_empty())
        .flat_map(|m| m.cells.iter().map(|c| (*c, &m.route)));
    for (start, route) in spawns.chain(pools) {
        let mut p = start;
        patrolled.insert(p);
        for dir in route {
            p = p.step(*dir);
            patrolled.insert(p);
        }
    }
    patrolled
}

/// Hides a few of a generated level's doors: `secret_doors` of them, drawn
/// from the level's own secret stream ([`Rng::secrets`]), so the rest of the level is the same
/// with or without them. A door is hidden only if it is closed and nothing else claims it (no
/// lock, no trap, no patrol through it, no shop it leads into, no vault it was `stamped` from: vaults
/// bring their own secrets), and only where the level stays valid without
/// it: the stairs and a key to every lock are still reached from the arrival
/// (`connect::validate`), so a secret door only ever hides a way the player may do without. It
/// becomes the wall around it ([`secret_look`]), with the branch's difficulty for secret doors
/// ([`crate::content::SearchRules::secret_door`]).
fn hide_secrets(
    template: &mut LevelTemplate,
    content: &Content,
    seed: u64,
    plan: &LevelPlan,
    stamped: &Grid<bool>,
) {
    let [least, most] = plan.secret_doors;
    if most == 0 {
        return;
    }
    let mut rng = Rng::secrets(seed, &template.id);
    let count = least + rng.below(most - least + 1);
    let patrolled = patrolled(template);
    let shop_door =
        |p: Pos| (template.shops.iter()).any(|s| Dir::ALL.iter().any(|d| s.contains(p.step(*d))));
    let mut doors: Vec<Pos> = (template.terrain.iter())
        .filter(|&(p, t)| {
            content.terrain(*t).is_closed_door()
                && !template.locks.contains_key(&p)
                && !template.traps.contains_key(&p)
                && !patrolled.contains(&p)
                && !shop_door(p)
                && !stamped[p]
        })
        .map(|(p, _)| p)
        .collect();
    let difficulty = content.search().secret_door;
    let mut hidden = 0;
    while hidden < count && !doors.is_empty() {
        let at = doors.swap_remove(rng.index(doors.len()));
        let door = template.terrain[at];
        let Some(look) = secret_look(&template.terrain, content, at) else {
            continue;
        };
        template.terrain.set(at, look);
        template.secrets.insert(at, Secret { door, difficulty });
        if connect::validate(template, content).is_ok() {
            hidden += 1;
        } else {
            template.terrain.set(at, door);
            template.secrets.remove(&at);
        }
    }
}

/// The floor loot of a generated level: how many items, the terrain they lie on, and its purse.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Floor {
    pub terrain: TerrainId,
    /// Fewest and most.
    pub count: [u8; 2],
    /// Its coins and loose gems (the dungeon's `purse`); `None`: none.
    pub purse: Option<wealth::Purse>,
}

/// A generated level's loot as it is laid: the level's one loot stream, and the drop pool's
/// uniques it may no longer give.
pub(crate) struct Loot {
    /// The stream `loot/<level id>`, drawn from first by the vaults' loot cells and the floor
    /// loot ([`place_loot`]), then by the dens' hoards, the tempting hoards, and the special
    /// rooms' own loot, in that order and never restarted, so the rest of the level is the same
    /// with or without its loot, and no two of them draw the same sequence.
    pub rng: Rng,
    /// The drop pool's uniques taken: those the run has found ([`Visit::dropped`]) and those the
    /// level has laid already (its chests' too), so none comes twice (`magic/drop_pool.rs`).
    pub taken: BTreeSet<String>,
}

impl Loot {
    /// The loot of level `id` for the player `visit` describes, before any is laid.
    pub(crate) fn new(seed: u64, id: &str, visit: &Visit) -> Self {
        Self {
            rng: Rng::loot(seed, id),
            taken: visit.dropped.cloned().unwrap_or_default(),
        }
    }
}

/// Rolls a generated level's loot at its item level, from its loot stream (`loot`, so that the
/// map is the same with or without it), for the finder `visit` describes: first each of
/// `markers` (vaults' loot cells, [`LootCell::roll`], a fork each), then the floor's, one fork
/// of the stream ([`Rng::fork`]): on its items' generator one draw for how many (between the
/// fewest and the most, scaled by [`loot::count`]) and, for each, one for a cell of `floor`
/// terrain where nothing lies, stands, shines, or leads away (in row order), then the item
/// ([`loot::find`]); and apart from them the floor's purse ([`wealth::purse_placed`], the
/// dungeon's `purse`), each stack on such a cell drawn on its kind's generator.
pub(crate) fn place_loot(
    template: &mut LevelTemplate,
    content: &Content,
    loot: &mut Loot,
    markers: &[(Pos, LootCell)],
    (floor, visit): (Option<Floor>, &Visit),
) {
    let finder = &visit.finder;
    let Loot { rng, taken } = loot;
    let level = template.item_level;
    let place = |template: &mut LevelTemplate, p: Pos, stack: Option<Stack>| {
        if let Some(stack) = stack {
            add_to_pile(template.objects.entry(p).or_default(), &[stack], content);
        }
    };
    for (p, cell) in markers {
        for stack in cell.roll(content, rng, level, (finder, taken)) {
            place(template, *p, Some(stack));
        }
    }
    let Some(floor) = floor else { return };
    let fork = rng.fork();
    let rng = &mut fork.items();
    let [fewest, most] = floor.count.map(i32::from);
    let spec =
        Spec::new(Origin::Floor, level).count(u32::try_from(rng.range(fewest, most)).unwrap_or(0));
    let count = loot::count(content, &spec, &visit.finder, rng);
    // A hidden cave's floor holds its own finds (`hidden_cave.rs`).
    let hidden: Vec<&SpecialRoom> = (template.rooms.iter())
        .filter(|r| content.room_effect(r.effect).cave.is_some())
        .collect();
    let mut free: Vec<Pos> = (template.terrain.iter())
        .map(|(p, _)| p)
        .filter(|&p| {
            template.terrain[p] == floor.terrain
                && !hidden.iter().any(|r| r.contains(p))
                && !template.objects.contains_key(&p)
                && !template.lights.contains_key(&p)
                && !template.stairs.iter().any(|s| s.pos == p)
                && !template.creatures.iter().any(|c| c.pos == p)
                && template.player_start != Some(p)
                && !template.shops.iter().any(|s| s.contains(p))
        })
        .collect();
    for _ in 0..count {
        if free.is_empty() {
            break;
        }
        let p = free.remove(rng.index(free.len()));
        let stack = loot::find(content, &spec, &visit.finder, taken, rng);
        place(template, p, stack);
    }
    // The floor's purse, apart from its items: each stack on a free cell.
    let purse = PurseSpec::of(content, Source::Floor, level, floor.purse.as_ref());
    let laid = wealth::purse_placed(content, &purse, finder, fork, |rng| {
        (!free.is_empty()).then(|| free.remove(rng.index(free.len())))
    });
    for (p, stack) in laid {
        place(template, p, Some(stack));
    }
}

/// The template as text: terrain glyphs, the top object of each pile over them, traps (hidden
/// ones too) over those, creatures on top, `*` for a light placed on floor, `&` for a locked
/// door, `S` for a secret door, and `V` for a vein of ore (`vein.rs`). Trailing spaces are
/// trimmed. Used by snapshot tests.
pub fn ascii(template: &LevelTemplate, content: &Content) -> String {
    draw(template, content, false)
}

/// [`ascii`] with the plain ground of each special room drawn as its
/// effect's mark, under creatures, traps, objects, and lights. Used by `ascmearc-cli gen`.
pub fn ascii_with_rooms(template: &LevelTemplate, content: &Content) -> String {
    draw(template, content, true)
}

fn draw(template: &LevelTemplate, content: &Content, rooms: bool) -> String {
    let floor = content.terrain_id("floor");
    let veins = content.mining();
    let mut out = String::new();
    for y in 0..template.terrain.height() {
        let row: String = (0..template.terrain.width())
            .map(|x| {
                let p = Pos::new(x, y);
                let t = template.terrain[p];
                let room = (template.rooms.iter())
                    .find(|r| rooms && r.contains(p) && content.terrain(t).is_plain_ground());
                if let Some(c) = template.creatures.iter().find(|c| c.pos == p) {
                    content.creature(c.creature).glyph
                } else if template.chests.contains_key(&p) {
                    // A chest by its own glyph, whatever its lock or trap.
                    content.terrain(t).glyph
                } else if let Some(trap) = template.traps.get(&p) {
                    content.trap(trap.kind).glyph
                } else if let Some(top) = template.objects.get(&p).and_then(|o| o.first()) {
                    content.object(top.object).glyph
                } else if template.lights.contains_key(&p) && Some(t) == floor {
                    '*'
                } else if template.locks.contains_key(&p) {
                    '&'
                } else if template.secrets.contains_key(&p) {
                    'S'
                } else if veins.is_some_and(|m| m.vein_of(t).is_some()) {
                    'V'
                } else if let Some(room) = room {
                    content.room_effect(room.effect).mark
                } else {
                    content.terrain(t).glyph
                }
            })
            .collect();
        out.push_str(row.trim_end());
        out.push('\n');
    }
    out
}

/// A random-walk patrol from `start` that goes out up to `len` steps over cells `ok` accepts and
/// returns along the same cells, so it always loops. `None` if it cannot get 3 steps out.
pub(crate) fn out_and_back(
    rng: &mut Rng,
    start: Pos,
    len: i32,
    ok: impl Fn(Pos) -> bool,
) -> Option<Vec<Dir>> {
    let mut steps: Vec<Dir> = Vec::new();
    let mut p = start;
    let mut dir = CARDINALS[rng.index(4)];
    for _ in 0..len {
        if rng.chance(25) {
            dir = CARDINALS[rng.index(4)];
        }
        let turn = CARDINALS.iter().position(|d| *d == dir).unwrap_or(0);
        let next = (0..4)
            .map(|k| CARDINALS[(turn + k) % 4])
            .find(|d| ok(p.step(*d)));
        let Some(d) = next else { break };
        p = p.step(d);
        steps.push(d);
        dir = d;
    }
    if steps.len() < 3 {
        return None;
    }
    let back: Vec<Dir> = steps.iter().rev().map(|d| d.opposite()).collect();
    steps.extend(back);
    Some(steps)
}

#[cfg(test)]
mod altar_tests;
#[cfg(test)]
mod cealdhlaw_tests;
#[cfg(test)]
mod chest_tests;
#[cfg(test)]
mod deep_tests;
#[cfg(test)]
mod fennmynster_tests;
#[cfg(test)]
mod fyrdelf_tests;
#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod growth_tests;
#[cfg(test)]
mod hellegeat_tests;
#[cfg(test)]
mod hidden_cave_tests;
#[cfg(test)]
pub(crate) use hidden_cave_tests::fixture as hidden_cave_fixture;
#[cfg(test)]
mod homes_tests;
#[cfg(test)]
mod lairs_tests;
#[cfg(test)]
mod leavings_tests;
#[cfg(test)]
mod lytelscraef_tests;
#[cfg(test)]
mod mines_tests;
#[cfg(test)]
mod minster_tests;
#[cfg(test)]
mod neutral_share_tests;
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod scriptorium_tests;
#[cfg(test)]
mod seeds_tests;
#[cfg(test)]
mod shrine_tests;
#[cfg(test)]
mod special_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tower_tests;
#[cfg(test)]
mod treasury_tests;
#[cfg(test)]
mod tunnels_tests;
#[cfg(test)]
mod vault_danger_tests;
#[cfg(test)]
mod vault_monsters_tests;
#[cfg(test)]
mod vault_stamp_tests;
#[cfg(test)]
mod vault_turn_tests;
#[cfg(test)]
mod vein_tests;
#[cfg(test)]
mod walk_distance_tests;
#[cfg(test)]
mod way_up_tests;
