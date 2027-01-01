//! Dungeon branches (`assets/data/dungeons.toml`): stacks of procedurally generated levels.
//!
//! A branch `depths` with `depth = 8` provides the levels `depths:1` … `depths:8`. Stairs in any
//! level may lead to `depths:N` (`to = "depths:1"`); such a level is generated on its first visit
//! from the run seed (see [`crate::mapgen`]) and then persists like a hand-made one. Its `<` leads
//! to `depths:N-1` (on depth 1: back to the level it was first entered from) and its `>` to
//! `depths:N+1` (the deepest level has none).
//!
//! A `[[dungeon]]` table holds the **branch** fields: its id and name, how deep it goes and where
//! it leads. Its `[dungeon.level]` table is the **level template**: how every level is made, from
//! its generator and size to who lives there. `[[dungeon.levels]]` rows (`from`, `to`) give
//! the same fields, each optional, layered field by field over the template for the depths of
//! their range (first match wins), so any level field may vary by depth. A table field (the
//! generator of the template's kind, `chests`, `spawn`, `room_effects`, `shops`) layers field by
//! field too; `danger` is one value. The resolved result is one [`LevelPlan`] per depth.
//!
//! A branch with `below` (a level of another branch, `below = "fyrdelf:12"`) is a way between
//! that level and the overworld: its deepest level lies beside it, a passage between them
//! (`mapgen/passage.rs`), and its first level's `<` climbs out to its way in, however the branch
//! was entered.
//!
//! A branch with `bottom` (a hand-made level of its campaign, `bottom = "gimmwic"`) ends in that
//! level: its deepest level's `>` leads there, and the hand-made level's own `<` names the deepest
//! level (checked by `Content::validate`), so it arrives on that staircase coming back up (or
//! will, once revealed: a hidden location's stairs up count).
//!
//! A branch with an `entrance` (`[dungeon.entrance]`, a level's fields over the template) begins
//! with level 0 on the land ([`crate::mapgen`]'s `mouth.rs`), walked into with no stair; its `>`
//! leads to `id:1`, and every way into the branch to `id:0`. A generator makes it, a cave in the
//! rock, or its `map` names the hand-made level it is ([`Content::drawn`]).
//!
//! A branch with `above` (a level of another bounded branch, `above = "lytelscraef:2"`) is joined to
//! that level by a portal, one end where its first level's `<` would stand and the other on a cell
//! that level picks, both hidden (that level's `[[dungeon.levels]]` row's `hidden`, checked by
//! `Content::validate`). The Skeul Hir is one, with Gimmwīc its `bottom`.
//! A branch of one floor calls it by its own name alone ("Skeul Hir", not "Skeul Hir 1").
//!
//! A branch with `endless` instead of `depth` has no last floor (`world/levels/endless.rs`): every
//! staircase makes a new floor, only the current one exists, and each floor is drawn as it is
//! made: the template's plan, or with `caves` percent the `caves_level` plan (the template with
//! that table's fields over it). Its `[[dungeon.levels]]` rows, if any, pin the floors of their
//! depths (any depth down, `to` unbounded): such a floor is made by the row's fields over the
//! template, never as a caves floor (Dēaþwīc's third, its seal puzzle). It names no vault. Its
//! `entrance`, on the land, is the one floor of it that lies in the world and is kept.
//!
//! A branch of `kind = "tower"` goes up from a hand-made clearing instead of down
//! (`super::tower`: `floors`, `clearing`, `top`, the `tower` generator, and what it refuses).
//! A castle branch with `climbs = true` goes up too: its first floor stands on the
//! land, entered by a gate (`mapgen/castle/gate.rs`), each floor's way on is a `<` up, the next
//! floor's way back a `>` down on the same cell, and the top floor is the roof, under the open sky
//! (`mapgen/castle/roof.rs`), with `roof_weather` (`"heavy_rain"`, ...) the weather always there.
//! Every floor of it is a castle's; refused beside `kind = "tower"`, `endless`, `portal`,
//! `below`, and `bottom`.
//!
//! A branch with `[dungeon.portal]` (Hellegeat) exists only as instances: a
//! Pit `S` (a positive integer) has the levels `id@S:1` … `id@S:depth`, each a pure function of
//! the run seed and its id, forgotten when left as an endless branch's floors are
//! (`world/levels/endless.rs`). No stairs, hidden location, or quest names its levels: only a `portal`
//! miscast opens one. Its floors' stairs lead to their own Pit's ([`sibling`]).
//!
//! ```toml
//! [[dungeon]]
//! id = "depths"
//! name = "The Depths"          # level names: "The Depths 3"; default: the id
//! arrival = "It is cold."      # said on arriving on its first level, or on depth 1 if the `map`
//!                              # of its entrance has a line of its own; optional
//! depth = 8                     # or, instead: [dungeon.endless] (below)
//!
//! [dungeon.level]               # the template: every level unless a row says otherwise
//! generator = { kind = "voronoi" } # "voronoi", "caves", "minster", "mines",
//!                               # or a tower's "tower", with any of the kind's parameters
//!                               # (`super::generator`, data/generators.toml)
//! size = [80, 21]
//! chunk = [0, 0]                # its place in the world (`super::plan`): its top-left chunk, counted
//! z = 2                         # from the entrance's; and its depth, by default 2 a floor
//! creatures = ["rat", "kobold"] # patrolling creatures generators may place; default none
//! traps = ["arrow", "pit"]      # traps generators may hide; default none
//! traps_per_level = [2, 4]      # how many a level gets, at least and at most; default [2, 4]
//! secret_doors = [0, 2]         # doors hidden on each level; default none
//! hidden_danger_percent = 50    # hidden features harder to find by this percent of the danger
//! locks_danger_percent = 50     # locks harder to pick by this percent of the floor's danger
//! loot = [2, 4]                 # items of loot on each level's floor; default none
//! purse = { gems = { chance = 15 } } # its floor's coins and loose gems (data/purses.toml); default none
//! chests = { chance = 20, count = [1, 1] } # chests a floor gets; the default
//! ambient = [0, 0, 0, 0]        # optional
//! temperature = 9               # °C; default the dungeon default (10)
//! key = "rusty_key"             # optional: rooms levels lock a few rooms with its lock
//! walls = "adamant"             # optional: a wall terrain nothing breaks, in place of the
//!                               # generators' (no sealed rooms)
//! no_teleport = true            # optional: everyone there holds the teleport anchor
//!                               # (`world/magic/teleport.rs`);
//!                               # default false
//! ground_noise = 2.5            # optional: how strongly the ground's colours vary, 0 to 10
//!                               # (presentation only); default 1
//! seals = [2, 3]                # optional: seal gates, fewest and most, each with its stone
//!                               # (`mapgen/seals.rs`); a floor of rooms with `walls` and
//!                               # `no_teleport` only; default none
//! danger = 4                    # required on every floor (`super::danger`): the
//! population = ["rat"]          # level's danger, who lives there, how many, and how they
//! population_count = 40         # come back; the danger is also its loot's item level
//! stray = 5                    # the draws' odds (`super::danger::Odds`); default
//! stray_pool = "populations"    # strays only from populations; default "all"
//! above_danger = 5             # data/dungeons.toml's `[defaults]`
//! deeper = 5
//! dread_one_in = 100            # one draw in this many among the dread types
//! spawn = { every = "15m", chance = 60 }
//! vaults = ["guard_post"]       # vaults (ids) stamped on every level of the range for certain
//!
//! [[dungeon.levels]]            # optional per-depth rows, first match wins: the template's
//! from = 3                      # fields, each optional, over the template
//! to = 5                        # inclusive; default: just `from`
//! generator = { kind = "caves", cover = 50 }
//! size = [120, 60]
//! temperature = 7
//! danger = { base = 9, per_depth = 2 }
//! room_effects = { chance = 40 } # field by field over the template's (below)
//! altars = { good = 1 }         # the weights a generated altar's kind is drawn by (good,
//!                               # unaligned (old), evil, crude; each default 0); default
//!                               # data/altars.toml's (content/altar.rs)
//! altar_faith = "mynster"       # the faith every generated altar of its kind belongs to
//! dread_one_in = 50
//! hidden = { id = "way", terrain = "stairs_down", to = "town", name = "The Way" }
//!                               # a row of one level only: a hidden location on a cell of
//!                               # floor its generator picks (`mapgen/hidden.rs`), the far end
//!                               # of a hand-made level's hidden way of the same id
//!
//! [dungeon.endless]             # instead of `depth`: floors without end
//! caves = 15                    # percent of floors made by `caves_level`, the rest the template
//! caves_level = { generator = { kind = "caves" }, size = [100, 40] }  # the level fields the
//!                               # caves floors change, over the template
//! dread = { steps = [[70, 40]], halves = 10, least = 5 }   # `dread_one_in` by danger
//!                               # (`super::dread`), as `[[dungeon.levels]]` give it elsewhere
//!
//! [dungeon.portal]              # with `depth`: a branch of Pits (no `endless`, no `below`)
//! boss = { depth = 5, creature = "gatewarden", vault = "wardens_hall" }
//!                               # optional: every Pit's boss and its lair, as a layer boss's row
//!                               # but of any type, its lair with no `>` on a floor that leads
//!                               # nowhere; its death seals its own Pit (`world/levels/pit.rs`)
//!
//! [[dungeon.endless.boss]]      # optional, one per layer: a layer boss and its lair
//! depth = 5                     # the floor (each depth once); left out: kept, on no floor
//! creature = "gnaegan"          # a unique type, placed by the lair alone
//! vault = "gnaegans_midden"     # the lair: a vault placing the boss, with a `>` (hidden)
//!
//! [dungeon.level.room_effects]  # optional: the level's own special-room odds
//! chance = 25                   # percent a room is special; default the shared `chance`
//! per_level = 2                 # at most this many a level (1 to 8); default the shared
//! favoured = { flooded = 40 }   # effects with a fixed share of the draws, in percent
//! banned = ["sanctuary"]        # effects never drawn here; the rest by their own `weight`
//!
//! [dungeon.level.shops]         # optional: the level's own shop odds
//! chance = 100                  # percent of rooms levels with a shop; default the shared
//! kinds = ["general_store"]     # ids in shops.toml, picked uniformly; default all generated
//! names = ["Durin"]             # the keepers' names; default the shared `names`
//! keeper = "shopkeeper"         # the keepers' creature type; default the shared `[keeper]`'s
//! ```
//!
//! A level without the tables gets the shared odds of `room_effects.toml` and `shops.toml`
//! ([`RoomOdds::shared`]: no favoured or banned effects; [`ShopOdds::shared`]), resolved here
//! once per depth ([`DungeonDef::room_odds`], [`DungeonDef::shop_odds`]); the generators draw
//! the same way whichever odds they read. The old `effects` list is refused.
//!
//! What is checked is the resolved plan of each depth, not which table gave a field: a plan
//! with no `danger` is refused wherever the rest came from (a floor's danger is its item level), as
//! is a size its generator does not build, a hidden location on more than one depth, or a tower
//! plan with what a tower has not.

use super::Content;
use super::ContentError;
use super::altar::AltarWeights;
use super::creature::{CreatureDef, CreatureId};
use super::danger::{
    CountSpec, DangerRule, DangerSpec, Odds, OddsSpec, SpawnSpec, Spawning, SpawningSpec, StrayPool,
};
use super::dread::{DreadCurve, DreadCurveSpec};
use super::faith::FaithDef;
use super::faith::FaithId;
use super::generator::{GeneratorDefaults, GeneratorKind, GeneratorSpec};
use super::level::{HiddenLocation, HiddenSpec};
use super::music::Music;
use super::object::ObjectId;
use super::room_effect::{RoomEffectDef, RoomEffectId, RoomEffects};
use super::seal::SealScope;
use super::shop::{ShopDef, ShopId, Shops};
use super::table::Ref;
use super::terrain::{TerrainDef, TerrainId};
use super::tower::{self, BranchKind, Tower};
use super::trap::TrapDef;
use super::trap::TrapId;
use crate::chunk::Chunk;
use crate::light::Light;
use crate::temperature::Temperature;
use crate::wealth::Purse;
use crate::weather::Weather;
use ascmearc_floors::Rect;
use serde::Deserialize;
use serde::de::Error as _;
use std::collections::BTreeMap;

pub use super::generator::Generator;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DungeonFile {
    #[serde(default)]
    dungeon: Vec<DungeonSpec>,
    /// The default odds of a draw: only `data/dungeons.toml` gives
    /// them, read before the levels (`danger::DefaultsFile`).
    pub(super) defaults: Option<Odds>,
}

/// A `[[dungeon]]` table: the branch's fields, its level template, and its rows.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DungeonSpec {
    id: String,
    name: Option<String>,
    /// A line said on arriving on its first level (`World::arrival_lines`); default none.
    arrival: Option<String>,
    /// `"tower"`: floors that go up from a clearing (`super::tower`); default `"dungeon"`.
    #[serde(default)]
    kind: BranchKind,
    /// A tower's floors, its ground floor and top included.
    floors: Option<u32>,
    /// A tower's clearing level, its ground floor.
    clearing: Option<String>,
    /// A tower's hand-made top floor.
    top: Option<String>,
    /// A castle whose floors go up from its gate, its top floor the roof ([`DungeonDef::climbs`]).
    #[serde(default)]
    climbs: bool,
    /// The weather always on a climbing castle's roof; default the day's.
    roof_weather: Option<Weather>,
    /// How many levels it has; left out of a branch with `endless`, and of a tower.
    depth: Option<u32>,
    /// The level (another branch's) a portal joins to its first level; default none.
    above: Option<String>,
    /// The level (another branch's) its deepest level's stairs down lead to; default none.
    below: Option<String>,
    /// The hand-made level of its campaign its deepest level's stairs down lead to; default none.
    bottom: Option<String>,
    /// Floors without end, instead of `depth`.
    endless: Option<EndlessSpec>,
    /// A branch of Pits, opened only by a portal.
    portal: Option<PortalSpec>,
    /// The level template.
    level: Option<LevelSpec>,
    /// Its level 0, on the land ([`DungeonDef::entrance`]): what differs from the template.
    entrance: Option<LevelSpec>,
    #[serde(default)]
    levels: Vec<LevelRow>,
}

/// The level fields, each optional: the `[dungeon.level]` template, a `[[dungeon.levels]]` row's,
/// or an endless branch's `caves_level`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelSpec {
    generator: Option<GeneratorSpec>,
    /// An entrance's alone: the hand-made level (by id) it is, in place of a generator's.
    map: Option<String>,
    /// Left out of a tower: its clearing's.
    size: Option<[i32; 2]>,
    chunk: Option<[i32; 2]>,
    z: Option<i32>,
    ambient: Option<Light>,
    creatures: Option<Vec<Ref<CreatureDef>>>,
    /// How many items of loot lie on the floor of each level, `[fewest, most]`.
    loot: Option<[u8; 2]>,
    /// Its floor's coins and loose gems, rolled once a level after the floor loot (the purse
    /// table's `floor` row, `data/purses.toml`); none: none.
    purse: Option<Purse>,
    /// How often its floors get chests; default one floor in five, one chest.
    chests: Option<ChestOddsSpec>,
    /// The temperature on its levels, in °C; default the dungeon default.
    temperature: Option<i8>,
    /// The key (an object) to the rooms the generators lock; none: no locked rooms.
    key: Option<String>,
    traps: Option<Vec<Ref<TrapDef>>>,
    traps_per_level: Option<[u32; 2]>,
    secret_doors: Option<[u32; 2]>,
    hidden_danger_percent: Option<u16>,
    locks_danger_percent: Option<u16>,
    /// The wall terrain it is built with, one with no `hardness` (`"adamant"`); none: the
    /// generators' own.
    walls: Option<Ref<TerrainDef>>,
    /// Whether every teleport that starts or would end there fails (`world/fixtures/seal.rs`).
    no_teleport: Option<bool>,
    /// How strongly the ground's colours vary on its floors, 0 to 10
    /// (`LevelTemplate::ground_noise_pct`); default 1.
    ground_noise: Option<f32>,
    /// The seal gates its floors get, fewest and most (`mapgen/seals.rs`); none: no seals.
    seals: Option<[u8; 2]>,
    /// How dangerous its floors are, and their loot's item level; every floor needs one.
    danger: Option<DangerSpec>,
    /// The creature types that live there; default: `creatures`.
    population: Option<Vec<Ref<CreatureDef>>>,
    population_count: Option<CountSpec>,
    stray: Option<u8>,
    /// Where its strays come from; default: every type that may stray.
    stray_pool: Option<StrayPool>,
    above_danger: Option<u8>,
    deeper: Option<u8>,
    dread_one_in: Option<u16>,
    /// Neutral animals' weight in percent; default `[defaults]`'s.
    neutral: Option<u8>,
    spawn: Option<SpawnSpec>,
    room_effects: Option<RoomOddsSpec>,
    shops: Option<ShopOddsSpec>,
    /// The weights its altar rooms draw their altar's side by; default `data/altars.toml`'s.
    altars: Option<AltarWeights>,
    /// The church (a faith id) its generated altars of that church's side are named for.
    altar_faith: Option<Ref<FaithDef>>,
    /// What plays there (`content/music.rs`): one value, a row's in place of the template's.
    music: Option<Music>,
    /// Vaults (by id) stamped on each of these levels, and nowhere else.
    #[serde(default, deserialize_with = "Ref::<super::Vault>::some_names")]
    vaults: Option<Vec<String>>,
    /// A hidden location the level keeps on a cell its generator picks (`mapgen/hidden.rs`); on
    /// one level only.
    hidden: Option<HiddenSpec>,
}

impl LevelSpec {
    /// `self`'s fields where given, else `under`'s; the tables field by field.
    fn over(&self, under: &Self) -> Self {
        let table = |a: &Option<RoomOddsSpec>, b: &Option<RoomOddsSpec>| match (a, b) {
            (Some(a), Some(b)) => Some(a.over(b)),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        let shops = |a: &Option<ShopOddsSpec>, b: &Option<ShopOddsSpec>| match (a, b) {
            (Some(a), Some(b)) => Some(a.over(b)),
            (a, b) => a.clone().or_else(|| b.clone()),
        };
        Self {
            generator: match (&self.generator, &under.generator) {
                (Some(a), Some(b)) => Some(a.over(b)),
                (a, b) => a.clone().or_else(|| b.clone()),
            },
            map: self.map.clone().or_else(|| under.map.clone()),
            size: self.size.or(under.size),
            chunk: self.chunk.or(under.chunk),
            z: self.z.or(under.z),
            ambient: self.ambient.or(under.ambient),
            creatures: self.creatures.clone().or_else(|| under.creatures.clone()),
            loot: self.loot.or(under.loot),
            purse: self.purse.or(under.purse),
            chests: match (self.chests, under.chests) {
                (Some(a), Some(b)) => Some(a.over(&b)),
                (a, b) => a.or(b),
            },
            temperature: self.temperature.or(under.temperature),
            key: self.key.clone().or_else(|| under.key.clone()),
            traps: self.traps.clone().or_else(|| under.traps.clone()),
            traps_per_level: self.traps_per_level.or(under.traps_per_level),
            secret_doors: self.secret_doors.or(under.secret_doors),
            hidden_danger_percent: self.hidden_danger_percent.or(under.hidden_danger_percent),
            locks_danger_percent: self.locks_danger_percent.or(under.locks_danger_percent),
            walls: self.walls.or(under.walls),
            no_teleport: self.no_teleport.or(under.no_teleport),
            ground_noise: self.ground_noise.or(under.ground_noise),
            seals: self.seals.or(under.seals),
            danger: self.danger.or(under.danger),
            population: self.population.clone().or_else(|| under.population.clone()),
            population_count: self.population_count.or(under.population_count),
            stray: self.stray.or(under.stray),
            stray_pool: self.stray_pool.or(under.stray_pool),
            above_danger: self.above_danger.or(under.above_danger),
            deeper: self.deeper.or(under.deeper),
            dread_one_in: self.dread_one_in.or(under.dread_one_in),
            neutral: self.neutral.or(under.neutral),
            spawn: match (&self.spawn, &under.spawn) {
                (Some(a), Some(b)) => Some(a.over(b)),
                (a, b) => a.clone().or_else(|| b.clone()),
            },
            room_effects: table(&self.room_effects, &under.room_effects),
            shops: shops(&self.shops, &under.shops),
            altars: self.altars.or(under.altars),
            altar_faith: self.altar_faith.or(under.altar_faith),
            music: self.music.clone().or_else(|| under.music.clone()),
            vaults: self.vaults.clone().or_else(|| under.vaults.clone()),
            hidden: self.hidden.clone().or_else(|| under.hidden.clone()),
        }
    }
}

/// A `[[dungeon.levels]]` row: its range and the [`LevelSpec`] fields beside it. Read by hand so
/// the fields stay one struct and an unknown one is still refused (serde's `flatten` would let
/// it through).
#[derive(Debug)]
struct LevelRow {
    from: u32,
    to: Option<u32>,
    level: LevelSpec,
}

impl<'de> Deserialize<'de> for LevelRow {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut table = toml::Table::deserialize(d)?;
        let from = table
            .remove("from")
            .ok_or_else(|| D::Error::missing_field("from"))?
            .try_into::<u32>()
            .map_err(D::Error::custom)?;
        let to = (table.remove("to"))
            .map(|v| v.try_into::<u32>())
            .transpose()
            .map_err(D::Error::custom)?;
        let level: LevelSpec = table.try_into().map_err(D::Error::custom)?;
        Ok(Self { from, to, level })
    }
}

/// A branch's `[dungeon.endless]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EndlessSpec {
    /// Percent of floors made by `caves_level`.
    caves: u8,
    /// The level fields a caves floor changes, over the template.
    caves_level: Option<LevelSpec>,
    #[serde(default)]
    boss: Vec<BossSpec>,
    /// `dread_one_in` by the floor's danger (`super::dread`).
    dread: Option<DreadCurveSpec>,
}

/// One `[[dungeon.endless.boss]]` row.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BossSpec {
    /// Left out: the boss and its lair are kept and checked, and stand on no floor.
    depth: Option<u32>,
    creature: Ref<CreatureDef>,
    #[serde(deserialize_with = "Ref::<super::Vault>::name")]
    vault: String,
}

/// A layer boss of an endless branch (`world/levels/layer_boss.rs`): the
/// unique creature whose lair, a vault, floor `depth` stamps until it is slain, with the floor's
/// only way down hidden in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerBoss {
    pub depth: u32,
    pub creature: CreatureId,
    /// The lair's vault id (checked by `Content::load_dungeons`: it places the boss and marks
    /// the stairs, [`super::Vault::down`]).
    pub vault: String,
}

/// What makes a branch endless: the odds of a floor's plan,
/// and how deep its danger still finds anything to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endless {
    /// Percent of floors made by the caves plan ([`DungeonDef::caves_plan`]); the rest by the
    /// template's.
    pub caves: u8,
    /// The first floor whose danger reaches the top of the branch's roster: floors below it draw as
    /// it does ([`crate::content::Content::spawning`]). Filled once everything is loaded
    /// (`Content::fill_generic`).
    pub roster_depth: u32,
}

/// A level's `room_effects` table: each field left out falls back to the template's, then to
/// the shared `room_effects/`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomOddsSpec {
    chance: Option<u8>,
    per_level: Option<u8>,
    favoured: Option<BTreeMap<Ref<RoomEffectDef>, u8>>,
    banned: Option<Vec<Ref<RoomEffectDef>>>,
}

/// A level's `shops` table, falling back as [`RoomOddsSpec`] does.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShopOddsSpec {
    chance: Option<u8>,
    kinds: Option<Vec<Ref<ShopDef>>>,
    names: Option<Vec<String>>,
    keeper: Option<Ref<CreatureDef>>,
}

/// How often a generated level's rooms are special, and which effects they get: the shared odds of
/// `room_effects.toml` or a branch's own. The effects not banned are drawn by their own `weight`,
/// but the favoured ones, which keep a fixed share of the draws (`mapgen/special.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomOdds {
    /// Percent per room (each of a cave's chambers) to be special.
    pub chance: u8,
    /// At most this many special rooms a level.
    pub per_level: u8,
    /// Effects with a fixed share of the draws, in percent (together at most 100), in effect
    /// order.
    pub favoured: Vec<(RoomEffectId, u8)>,
    /// Effects never drawn, in effect order.
    pub banned: Vec<RoomEffectId>,
}

impl RoomOdds {
    /// The shared odds: `room_effects.toml`'s `chance` and `per_level`, nothing favoured or
    /// banned.
    pub fn shared(rooms: &RoomEffects) -> Self {
        Self {
            chance: rooms.chance,
            per_level: rooms.per_level,
            favoured: Vec::new(),
            banned: Vec::new(),
        }
    }

    /// Whether levels with these odds get special rooms at all.
    pub fn generated(&self) -> bool {
        self.chance > 0 && self.per_level > 0
    }

    /// The share of the draws `effect` keeps here, if it is favoured.
    pub fn share(&self, effect: RoomEffectId) -> Option<u8> {
        (self.favoured.iter()).find_map(|&(e, share)| (e == effect).then_some(share))
    }

    /// Whether `effect` is never drawn here.
    pub fn bans(&self, effect: RoomEffectId) -> bool {
        self.banned.contains(&effect)
    }
}

/// How often a generated rooms level has a shop, of which kinds, and who keeps it: the shared odds
/// of `shops.toml` or a branch's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopOdds {
    /// Percent of rooms levels (with a fitting room) with a shop.
    pub chance: u8,
    /// The kinds a shop may be, picked uniformly.
    pub kinds: Vec<ShopId>,
    /// The keepers' names, picked uniformly.
    pub names: Vec<String>,
    /// The keepers' creature type (each carries, wields, and wears the shared `[keeper]`'s kit).
    pub keeper: CreatureId,
}

impl ShopOdds {
    /// The shared odds: `shops.toml`'s `chance`, every kind it generates (`generated`, the
    /// default) in file order, its `names`, and its `[keeper]`'s creature.
    pub fn shared(shops: &Shops) -> Self {
        Self {
            chance: shops.chance,
            kinds: (0..shops.defs().len())
                .filter_map(|i| u8::try_from(i).ok().map(ShopId))
                .filter(|&id| shops.get(id).generated)
                .collect(),
            names: shops.names.clone(),
            keeper: shops.keeper.creature,
        }
    }

    /// Whether levels with these odds get shops at all.
    pub fn generated(&self) -> bool {
        self.chance > 0 && !self.kinds.is_empty() && !self.names.is_empty()
    }
}

impl RoomOddsSpec {
    /// `self`'s fields where given, else `under`'s.
    fn over(&self, under: &Self) -> Self {
        Self {
            chance: self.chance.or(under.chance),
            per_level: self.per_level.or(under.per_level),
            favoured: self.favoured.clone().or_else(|| under.favoured.clone()),
            banned: self.banned.clone().or_else(|| under.banned.clone()),
        }
    }

    /// The odds, the shared ones filling in what the table leaves out.
    fn resolve(&self, rooms: &RoomEffects) -> RoomOdds {
        let shared = RoomOdds::shared(rooms);
        let favoured = (self.favoured.iter().flatten()).map(|(e, &share)| (e.id(), share));
        let mut favoured: Vec<_> = favoured.collect();
        favoured.sort();
        let mut banned: Vec<_> = self.banned.iter().flatten().map(|e| e.id()).collect();
        banned.sort();
        banned.dedup();
        RoomOdds {
            chance: self.chance.unwrap_or(shared.chance),
            per_level: self.per_level.unwrap_or(shared.per_level),
            favoured,
            banned,
        }
    }
}

impl ShopOddsSpec {
    /// `self`'s fields where given, else `under`'s.
    fn over(&self, under: &Self) -> Self {
        Self {
            chance: self.chance.or(under.chance),
            kinds: self.kinds.clone().or_else(|| under.kinds.clone()),
            names: self.names.clone().or_else(|| under.names.clone()),
            keeper: self.keeper.or(under.keeper),
        }
    }

    /// The odds, the shared ones filling in what the table leaves out; `creature_id` resolves
    /// the keeper's creature type.
    fn resolve(&self, content: &Content) -> Result<ShopOdds, String> {
        let shared = ShopOdds::shared(&content.shops);
        let kinds = match &self.kinds {
            Some(kinds) => kinds.iter().map(|k| k.id()).collect(),
            None => shared.kinds,
        };
        let keeper = match self.keeper.map(Ref::id) {
            Some(k) if content.creature(k).id == "player" => {
                return Err("unknown keeper creature `player`".into());
            }
            Some(k) => k,
            None => shared.keeper,
        };
        Ok(ShopOdds {
            chance: self.chance.unwrap_or(shared.chance),
            kinds,
            names: self.names.clone().unwrap_or(shared.names),
            keeper,
        })
    }
}

/// How many traps a level gets unless its branch says otherwise: 2 to 4.
const TRAPS_PER_LEVEL: [u32; 2] = [2, 4];

/// How often a branch's floors get chests (`mapgen/chest.rs`): with `chance`
/// percent a floor has some, between `count`'s least and most. One floor in five has one unless
/// the branch says otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestOdds {
    pub chance: u8,
    pub count: [u8; 2],
}

impl Default for ChestOdds {
    fn default() -> Self {
        Self {
            chance: 20,
            count: [1, 1],
        }
    }
}

/// A level's `chests` table, each field optional.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChestOddsSpec {
    chance: Option<u8>,
    count: Option<[u8; 2]>,
}

impl ChestOddsSpec {
    fn over(&self, under: &Self) -> Self {
        Self {
            chance: self.chance.or(under.chance),
            count: self.count.or(under.count),
        }
    }

    fn resolve(&self) -> ChestOdds {
        let default = ChestOdds::default();
        ChestOdds {
            chance: self.chance.unwrap_or(default.chance),
            count: self.count.unwrap_or(default.count),
        }
    }
}

/// A branch's `[dungeon.portal]` table.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PortalSpec {
    /// Each Pit's boss and its lair: a layer boss's row, but its
    /// type need not be unique, and its death seals only its own Pit (`world/levels/pit.rs`).
    boss: Option<BossSpec>,
}

/// What makes a branch a branch of Pits: it exists only as instances
/// `id@S:N`, opened by a portal, each floor forgotten when left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Portal;

/// How one level of a branch is generated and what it holds: the template with its depth's row
/// over it, resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelPlan {
    /// Which generator builds it, with its parameters.
    pub generator: Generator,
    /// The hand-made level an entrance is, which no generator makes ([`Content::drawn`]).
    pub map: Option<String>,
    pub width: i32,
    pub height: i32,
    /// Its top-left chunk, counted from the entrance's (`super::plan`).
    pub chunk: Chunk,
    /// Its depth in the world where it says one ([`DungeonDef::z`]).
    pub z: Option<i32>,
    /// Its temperature; `None`: the dungeon default.
    pub temperature: Option<Temperature>,
    pub ambient: Light,
    /// Creatures generators may place on patrol.
    pub creatures: Vec<CreatureId>,
    /// Traps generators may hide on the level; none: it has none.
    pub traps: Vec<TrapId>,
    /// How many traps it gets, at least and at most.
    pub traps_per_level: [u32; 2],
    /// How many of its doors are hidden (secret doors), at least and
    /// at most: only doors the level can do without, so it may get fewer.
    pub secret_doors: [u32; 2],
    /// How much harder its hidden features (secret doors, hidden traps) are to find, in percent
    /// of the floor's danger ([`DungeonDef::hidden_at`]).
    pub hidden_danger_percent: u16,
    /// How much harder its locks are to pick, in percent of the floor's danger
    /// ([`DungeonDef::locks_at`]).
    pub locks_danger_percent: u16,
    /// The wall terrain (an id) it is built with in place of the generators' wall, one nothing
    /// breaks; such a floor has no sealed rooms ([`DungeonDef::check_walls`]).
    /// `None`: the generators' own.
    pub walls: Option<TerrainId>,
    /// Whether everyone on it holds the teleport anchor.
    pub no_teleport: bool,
    /// Its floors' ground noise in hundredths (100: as written), a level's own key's twin.
    pub ground_noise_pct: u16,
    /// The seal gates it gets, fewest and most, each with its stone (`mapgen/seals.rs`; only a
    /// floor of rooms with `walls` and `no_teleport` asks, [`DungeonDef::check_walls`]); `[0, 0]`:
    /// none.
    pub seals: [u8; 2],
    /// How many items of loot lie on its floor, fewest and most (item level: its danger,
    /// `Content::item_level`).
    pub loot: [u8; 2],
    /// Its floor's coins and loose gems (the purse table's `floor` row); `None`: none.
    pub purse: Option<Purse>,
    /// How often it gets chests.
    pub chests: ChestOdds,
    /// The key to the rooms its generator locks: it locks them with the
    /// lock this key opens and leaves one where the player can reach it. `None`: no locked rooms.
    pub key: Option<ObjectId>,
    /// How dangerous it is, and its loot's item level; `Some` on every branch floor (the
    /// branch is refused without one; a caves plan's is checked as an endless branch's).
    pub danger: Option<DangerRule>,
    /// What lives there and how it comes back; `None` with `danger`.
    pub spawning: Option<Spawning>,
    /// Its special-room odds.
    pub room_odds: RoomOdds,
    /// Its shop odds.
    pub shop_odds: ShopOdds,
    /// The weights its generated altars draw their kind by (good, unaligned, evil, crude).
    pub altars: AltarWeights,
    /// The faith its generated altars of that faith's kind belong to.
    pub altar_faith: Option<FaithId>,
    /// What plays there, for the client.
    pub music: Option<Music>,
    /// The vaults (ids) it stamps for certain (checked against the vaults by
    /// `Content::load_dungeons`).
    pub vaults: Vec<String>,
    /// The hidden location it keeps: the far end of a hand-made level's hidden way
    /// (`Content::validate`).
    pub hidden: Option<HiddenLocation>,
}

super::table::record!(DungeonDef = "dungeon");

/// A validated dungeon branch.
#[derive(Clone, Debug)]
pub struct DungeonDef {
    pub id: String,
    pub name: String,
    /// A line said on arriving on its first level ([`DungeonDef::first`], `World::arrival_lines`).
    pub arrival: Option<String>,
    /// Number of levels: `id:1` to `id:depth`, an entrance's `id:0` not counted. An endless branch
    /// has no last floor and 1 here: its one plan, which is every floor's.
    pub depth: u32,
    /// The level of another branch a portal joins to its first level, which then has no `<`
    /// (checked by `Content::validate`); `None`: its `<` leads to the way in, or where it was
    /// entered from.
    pub above: Option<String>,
    /// The level of another branch its deepest level's `>` leads to, which gets a `<` back up
    /// (checked by `Content::validate`); `None`: the deepest level has no way down.
    pub below: Option<String>,
    /// The hand-made level of its campaign its deepest level's `>` leads to (checked by
    /// `Content::validate`; that level's `<` leads back); `None`: none.
    pub bottom: Option<String>,
    /// Floors without end; `None`: `depth` levels.
    pub endless: Option<Endless>,
    /// A branch of Pits: its levels are `id@S:N`, never `id:N`.
    pub portal: Option<Portal>,
    /// A tower: its floors go up from its clearing ([`super::tower`]).
    pub tower: Option<Tower>,
    /// A castle that climbs (`climbs = true`): its first floor stands on the land, entered by its
    /// gate, each floor's way on is a `<` up and the next floor's way back a `>` down, and its top
    /// floor is the roof, under the open sky (`mapgen/castle/roof.rs`).
    pub climbs: bool,
    /// Whether it has a level 0, `id:0`, before its first (`[dungeon.entrance]`): a floor of it on
    /// the land, walked into by the mouth of a cave or drawn by hand (`mapgen/mouth.rs`).
    pub entrance: bool,
    /// The weather always on its roof (`roof_weather`), whatever the day's; `None`: the day's.
    pub roof_weather: Option<Weather>,
    /// An endless branch's layer bosses, by depth, or a portal branch's one (every Pit's
    /// warden); none for any other branch.
    pub bosses: Vec<LayerBoss>,
    /// The bosses whose row names no depth: on no floor, but checked as any, their lairs pinned.
    pub unplaced_bosses: Vec<LayerBoss>,
    /// An endless branch's `dread_one_in` by danger (`[dungeon.endless.dread]`), if it gives one.
    pub dread: Option<DreadCurve>,
    /// The branch's folk as its template gives them: what lives on its floors unless a row says
    /// otherwise (a floor's own, a row's, is its plan's, [`LevelPlan::spawning`], which
    /// [`crate::content::Content::spawning`] reads); `None`: the template has no `danger`.
    pub spawning: Option<Spawning>,
    /// One plan per depth, from [`DungeonDef::first`]; an endless branch's: its entrance's, if it
    /// has one, its template's, then
    /// one per `[[dungeon.levels]]` row (`rows`).
    plans: Vec<LevelPlan>,
    /// An endless branch's rows' depths, first and last, one per plan after the template's.
    rows: Vec<(u32, u32)>,
    /// An endless branch's caves floors' plan.
    caves_plan: Option<LevelPlan>,
    /// The campaign whose `data/dungeons/` it is in; `None` outside every campaign.
    pub campaign: Option<String>,
}

/// Refuses a plan's `seals` without what makes the puzzle hold:
/// a floor of rooms (the kinds with the planner), `walls` nothing breaks,
/// `no_teleport`, and enough marks of scope `level` (`marks`) for its most gates.
fn check_seals(plan: &LevelPlan, marks: usize) -> Result<(), String> {
    let [fewest, most] = plan.seals;
    if most == 0 {
        return Ok(());
    }
    if fewest == 0 || fewest > most {
        return Err("`seals` is [fewest, most], at least 1".into());
    }
    let kind = plan.generator.kind();
    if kind != GeneratorKind::Voronoi {
        return Err("`seals` is planned on a floor of rooms only".into());
    }
    if plan.walls.is_none() || !plan.no_teleport {
        return Err("`seals` needs `walls` nothing breaks and `no_teleport = true`".into());
    }
    if usize::from(most) > marks {
        return Err(format!(
            "`seals` asks for {most} gates, and data/seals.toml has {marks} marks of the level"
        ));
    }
    Ok(())
}

/// Bans the room effects `banned` from a plan's draws (`why` refuses one it favours).
fn ban(
    plan: &mut LevelPlan,
    banned: &[RoomEffectId],
    rooms: &RoomEffects,
    why: &str,
) -> Result<(), String> {
    let odds = &mut plan.room_odds;
    if let Some(&(r, _)) = odds.favoured.iter().find(|(r, _)| banned.contains(r)) {
        return Err(format!("{why}: `{}` is favoured", rooms.get(r).id));
    }
    for &r in banned {
        if !odds.banned.contains(&r) {
            odds.banned.push(r);
        }
    }
    Ok(())
}

impl LevelPlan {
    /// Where it lies on the world's grid, counted from the entrance's chunk.
    pub(crate) fn lies(&self) -> Rect {
        super::plan::lies(self.chunk, (self.width, self.height))
    }
}

impl DungeonDef {
    /// The depth of floor `depth` in the world (`super::plan`): its own `z`, else two for each
    /// floor down; up for a tower, and for a castle that climbs from its gate at 0.
    pub fn z(&self, depth: u32) -> i32 {
        let n = depth as i32;
        match self.plan(depth).and_then(|p| p.z) {
            Some(z) => z,
            None if self.tower.is_some() => -2 * n,
            None if self.climbs => -2 * (n - 1),
            None => 2 * n,
        }
    }

    /// Whether floor `depth` is a climbing castle's roof: its top floor, under the open sky.
    pub fn is_roof(&self, depth: u32) -> bool {
        self.climbs && depth == self.depth
    }

    /// The depth of its first level: 0 with an entrance, else 1.
    pub fn first(&self) -> u32 {
        u32::from(!self.entrance)
    }

    /// The id of its first level, which every way into it leads to.
    pub fn first_id(&self) -> String {
        self.level_id(self.first())
    }

    /// The depths of its levels, from the first; an endless branch's: its entrance's, if it has
    /// one, and 1, every floor's plan.
    pub fn depths(&self) -> std::ops::RangeInclusive<u32> {
        self.first()..=self.depth
    }

    /// The first of its levels that a generator makes: past an entrance drawn by hand.
    pub fn first_generated(&self) -> u32 {
        let drawn = self.plan(self.first()).is_some_and(|p| p.map.is_some());
        self.first() + u32::from(drawn)
    }

    /// Those of its levels that lie in the world: of an endless branch its entrance alone, of a portal's none.
    pub fn depths_in_world(&self) -> impl Iterator<Item = u32> {
        let outside = self.endless.is_some() || self.portal.is_some();
        self.depths().filter(move |depth| !outside || *depth == 0)
    }

    /// The plan level `depth` reads: on an endless branch the plan of the row that
    /// names the depth ([`DungeonDef::pinned`]), else the template's at every depth.
    fn row(&self, depth: u32) -> Option<usize> {
        let i = usize::try_from(depth.checked_sub(self.first())?).ok()?;
        if self.endless.is_none() || depth == 0 {
            return Some(i);
        }
        let row = self
            .rows
            .iter()
            .position(|(from, to)| (from..=to).contains(&&depth));
        Some(usize::from(self.entrance) + row.map_or(0, |r| r + 1))
    }

    /// The first floor of each of an endless branch's `[[dungeon.levels]]` rows; none for any
    /// other branch.
    pub(crate) fn pinned_floors(&self) -> Vec<u32> {
        self.rows.iter().map(|(from, _)| *from).collect()
    }

    /// Whether an endless branch's floor at `depth` has a plan of its own, a `[[dungeon.levels]]`
    /// row's or the entrance's: it is made by that, never drawn as a caves floor.
    pub fn pinned(&self, depth: u32) -> bool {
        let row = |(from, to): &(u32, u32)| (from..=to).contains(&&depth);
        self.endless.is_some() && (depth == 0 || self.rows.iter().any(row))
    }

    /// Checks every plan's `walls`: a solid, opaque
    /// terrain nothing breaks (`breaks`, the burn), on a floor with no sealed rooms. A favoured
    /// sealed room is refused; the sealed rooms are banned from its draws.
    pub(super) fn check_walls(&mut self, content: &super::Content) -> Result<(), String> {
        let rooms = &content.room_effects;
        let effects = |keep: &dyn Fn(&RoomEffectDef) -> bool| -> Vec<RoomEffectId> {
            (0..rooms.defs().len())
                .map(|i| RoomEffectId(i as u8))
                .filter(|&r| keep(rooms.get(r)))
                .collect()
        };
        let sealed = effects(&|e| e.sealed.is_some());
        let marks = (content.seals().marks.iter())
            .filter(|m| m.scope == SealScope::Level)
            .count();
        for plan in self.plans_mut() {
            check_seals(plan, marks)?;
            let Some(wall) = plan.walls else {
                continue;
            };
            let def = content.terrain(wall);
            let id = &def.id;
            if def.walkable || def.transparent || def.breaks.is_some() || def.burn.is_some() {
                return Err(format!(
                    "`walls = \"{id}\"`: a solid, opaque terrain nothing breaks or burns"
                ));
            }
            ban(plan, &sealed, rooms, "`walls` has no sealed room")?;
        }
        Ok(())
    }

    /// The plan for level `depth` (1-based), if the branch has that level. On an endless branch
    /// the template's: a floor's own is drawn as it is made (`mapgen::generate_for`,
    /// [`DungeonDef::caves_plan`]).
    pub fn plan(&self, depth: u32) -> Option<&LevelPlan> {
        self.plans.get(self.row(depth)?)
    }

    /// An endless branch's caves floors' plan (`[dungeon.endless] caves_level` over the
    /// template); `None` on any other branch.
    pub fn caves_plan(&self) -> Option<&LevelPlan> {
        self.caves_plan.as_ref()
    }

    /// Its floors with their danger rules, depths, and folk; an endless branch's down to its
    /// roster's top (one whose danger never rises has none).
    pub(super) fn folk(&self) -> impl Iterator<Item = (DangerRule, u32, &Spawning)> {
        let top = |e: Endless| e.roster_depth.min(super::danger::MAX_DANGER.into());
        (self.first()..=self.endless.map_or(self.depth, top)).filter_map(|depth| {
            let plan = self.plan(depth)?;
            Some((plan.danger?, depth, plan.spawning.as_ref()?))
        })
    }

    /// Every plan of the branch: each depth's and an endless branch's caves plan.
    pub fn plans(&self) -> impl Iterator<Item = &LevelPlan> {
        self.plans.iter().chain(self.caves_plan.as_ref())
    }

    pub(super) fn plans_mut(&mut self) -> impl Iterator<Item = &mut LevelPlan> {
        self.plans.iter_mut().chain(self.caves_plan.as_mut())
    }

    /// Whether level `depth` (1-based) has a way down.
    pub fn leads_down(&self, depth: u32) -> bool {
        self.endless.is_some()
            || depth < self.depth
            || self.below.is_some()
            || self.bottom.is_some()
    }

    /// Where the `>` of level `id`, at `depth`, leads: the next level of its own instance
    /// ([`sibling`]), or below the deepest, [`Self::below`] or [`Self::bottom`].
    pub fn down_to(&self, id: &str, depth: u32) -> Option<String> {
        if self.endless.is_none() && depth >= self.depth {
            return self.below.clone().or_else(|| self.bottom.clone());
        }
        Some(sibling(id, depth + 1))
    }

    /// Level `depth`'s `dread_one_in` (1-based): an endless branch's curve at the floor's
    /// danger (its rising one, [`DangerRule::rising`], as `Content::floor_danger` gives it), else
    /// its plan's (its row's over the template's over `[defaults]`'); `None` without a danger.
    pub fn dread_one_in(&self, depth: u32) -> Option<u16> {
        let plan = self.plan(depth)?;
        let curve = (self.dread.as_ref()).zip(plan.danger);
        match curve.and_then(|(curve, rule)| curve.at(rule.rising(depth))) {
            Some(one_in) => Some(one_in),
            None => Some(plan.spawning.as_ref()?.odds.dread_one_in),
        }
    }

    /// The special-room odds of level `depth` (1-based), if the branch has that level.
    pub fn room_odds(&self, depth: u32) -> Option<&RoomOdds> {
        self.plan(depth).map(|p| &p.room_odds)
    }

    /// The shop odds of level `depth` (1-based).
    pub fn shop_odds(&self, depth: u32) -> Option<&ShopOdds> {
        Some(&self.plan(depth)?.shop_odds)
    }

    /// The vaults (ids) level `depth` (1-based) stamps for certain: its plan's `vaults`. A vault
    /// named by any branch level is stamped only where it is named.
    pub fn vaults(&self, depth: u32) -> &[String] {
        self.plan(depth).map_or(&[], |p| p.vaults.as_slice())
    }

    /// The hidden location level `depth` (1-based) keeps on a cell its generator picks
    /// (`mapgen/hidden.rs`), if it keeps one.
    pub fn hidden_location(&self, depth: u32) -> Option<&HiddenLocation> {
        self.plan(depth)?.hidden.as_ref()
    }

    /// Every hidden location of its levels, with its level's id, in depth order.
    pub fn hidden_locations(&self) -> impl Iterator<Item = (String, &HiddenLocation)> {
        (self.plans.iter().enumerate())
            .filter_map(|(i, p)| Some((self.level_id(i as u32 + self.first()), p.hidden.as_ref()?)))
    }

    /// The layer boss of floor `depth`, if it has one (slain or not).
    pub fn boss_at(&self, depth: u32) -> Option<&LayerBoss> {
        self.bosses.iter().find(|b| b.depth == depth)
    }

    /// The level id of `depth`, e.g. `depths:3`; of a portal branch, what a vault or a dungeon
    /// list names its floors by (no level is called so: see [`Self::pit_level_id`]).
    pub fn level_id(&self, depth: u32) -> String {
        format!("{}:{depth}", self.id)
    }

    /// The level id of floor `depth` of Pit `pit` of a portal branch, e.g. `hellegeat@7:3`.
    pub fn pit_level_id(&self, pit: u32, depth: u32) -> String {
        format!("{}@{pit}:{depth}", self.id)
    }

    /// What finding a hidden feature on level `depth`, at danger `danger` (the floor's,
    /// [`crate::content::Content::floor_danger`]), takes beyond its own difficulty: its plan's
    /// [`LevelPlan::hidden_danger_percent`] of the danger.
    pub fn hidden_at(&self, depth: u32, danger: u32) -> i32 {
        percent_of(
            self.plan(depth).map_or(0, |p| p.hidden_danger_percent),
            danger,
        )
    }

    /// What picking a lock on level `depth`, at danger `danger`, takes beyond the lock's own
    /// difficulty: its plan's [`LevelPlan::locks_danger_percent`] of the danger.
    pub fn locks_at(&self, depth: u32, danger: u32) -> i32 {
        percent_of(
            self.plan(depth).map_or(0, |p| p.locks_danger_percent),
            danger,
        )
    }

    /// The display name of level `depth`, e.g. `The Depths 3`; an entrance's is the branch's name
    /// alone; a tower's floors count from its
    /// ground floor, the clearing, so its depth 1 is `Drȳtorr 2`; the one floor of a branch of
    /// one is called by the branch's name alone (`Skeul Hir`).
    pub fn level_name(&self, depth: u32) -> String {
        match self.floor(depth) {
            None => self.name.clone(),
            Some(floor) => format!("{} {floor}", self.name),
        }
    }

    /// [`Self::level_name`] as the game says it: the branch's name, a line of data, alone or
    /// with the floor (`levels.branch_level`).
    pub fn level_name_arg(&self, depth: u32) -> crate::lang::Arg {
        let name = crate::lang::Arg::from(super::place_word::dungeon(&self.id));
        match self.floor(depth) {
            None => name,
            Some(floor) => (crate::lang::Msg::new(crate::msg::levels::BRANCH_LEVEL))
                .role("branch", name)
                .role("floor", i64::from(floor))
                .into(),
        }
    }

    /// The number a level of this branch is called by, a tower's counting its ground floor;
    /// `None` for an entrance, and for the one level of a branch of one level (no endless, portal,
    /// or tower).
    fn floor(&self, depth: u32) -> Option<u32> {
        if depth == 0
            || self.depth == 1
                && self.endless.is_none()
                && self.portal.is_none()
                && self.tower.is_none()
        {
            return None;
        }
        Some(depth + u32::from(self.tower.is_some()))
    }

    /// Sets every level's size: a tower's, its clearing's (`Content::fit_tower`).
    pub(super) fn fit_size(&mut self, (width, height): (i32, i32)) {
        for plan in &mut self.plans {
            (plan.width, plan.height) = (width, height);
        }
    }
}

/// An endless branch's `[[dungeon.endless.boss]]` rows, or a portal branch's `boss`, by depth:
/// each depth once and one the branch has (`deepest`: none for an endless branch), each creature
/// known. Then the rows without a depth, as at depth 0. What the content alone can tell (unique,
/// the lair's marks) `Content` checks.
fn resolve_bosses(
    id: &str,
    rows: &[BossSpec],
    deepest: Option<u32>,
) -> Result<(Vec<LayerBoss>, Vec<LayerBoss>), String> {
    let (mut bosses, mut unplaced) = (Vec::<LayerBoss>::new(), Vec::new());
    for row in rows {
        let boss = |depth| LayerBoss {
            depth,
            creature: row.creature.id(),
            vault: row.vault.clone(),
        };
        let Some(depth) = row.depth else {
            unplaced.push(boss(0));
            continue;
        };
        if depth == 0 || deepest.is_some_and(|d| depth > d) {
            return Err(format!(
                "dungeon `{id}`: a boss at depth {depth}, which it does not have"
            ));
        }
        if bosses.iter().any(|b| b.depth == depth) {
            return Err(format!(
                "dungeon `{id}`: two layer bosses at depth {depth}"
            ));
        }
        bosses.push(boss(depth));
    }
    bosses.sort_by_key(|b| b.depth);
    Ok((bosses, unplaced))
}

/// `percent` of `danger`, rounded down.
fn percent_of(percent: u16, danger: u32) -> i32 {
    let part = u64::from(danger) * u64::from(percent) / 100;
    i32::try_from(part).unwrap_or(i32::MAX)
}

/// The level `depth` of the branch (or Pit) branch level `id` is in: `depths:3` → `depths:4`,
/// `hellegeat@7:3` → `hellegeat@7:2`. A Pit's floors lead only to its own.
pub fn sibling(id: &str, depth: u32) -> String {
    let branch = id.rsplit_once(':').map_or(id, |(branch, _)| branch);
    format!("{branch}:{depth}")
}

/// Splits a Pit's branch `hellegeat@7` (what [`parse_branch_level`] gives of `hellegeat@7:3`) into
/// the branch id and the Pit's integer, if it is one: a positive `u32` written without leading
/// zeros, so one Pit has one id.
pub fn parse_instance(branch: &str) -> Option<(&str, u32)> {
    let (id, pit) = branch.split_once('@')?;
    if id.is_empty() || pit.starts_with('0') || !pit.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let pit: u32 = pit.parse().ok()?;
    (pit >= 1).then_some((id, pit))
}

/// Splits a branch level id `branch:N` into the branch id and the depth `N` (0: an entrance).
pub fn parse_branch_level(id: &str) -> Option<(&str, u32)> {
    let (branch, depth) = id.rsplit_once(':')?;
    if branch.is_empty() || depth.is_empty() || !depth.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((branch, depth.parse().ok()?))
}

/// What a depth's plan is resolved for: its generator's place among the branch's floors of that
/// kind (`(along, span)`), and whether it is a tower's or a Pit's.
struct Place {
    place: (u32, u32),
    tower: bool,
}

impl LevelSpec {
    /// The level fields a tower's plan has not: it is sized by its clearing, nothing is mined or
    /// hidden there, and it stands under the sky.
    fn tower_refuses(&self) -> Option<&'static str> {
        [
            ("size", self.size.is_some()),
            ("chunk", self.chunk.is_some()),
            ("z", self.z.is_some()),
            ("secret_doors", self.secret_doors.is_some()),
            ("key", self.key.is_some()),
            ("walls", self.walls.is_some()),
            ("seals", self.seals.is_some()),
            ("temperature", self.temperature.is_some()),
            ("vaults", self.vaults.is_some()),
            ("hidden", self.hidden.is_some()),
        ]
        .into_iter()
        .find_map(|(field, given)| given.then_some(field))
    }

    /// The level fields a hand-drawn entrance has not: its map says them, or nothing generated is
    /// there to have them.
    fn map_refuses(&self) -> Option<&'static str> {
        [
            ("generator", self.generator.is_some()),
            ("size", self.size.is_some()),
            ("temperature", self.temperature.is_some()),
            ("walls", self.walls.is_some()),
            ("seals", self.seals.is_some()),
            ("vaults", self.vaults.is_some()),
            ("hidden", self.hidden.is_some()),
            ("creatures", self.creatures.is_some()),
            ("key", self.key.is_some()),
            ("secret_doors", self.secret_doors.is_some()),
            ("chests", self.chests.is_some()),
            ("room_effects", self.room_effects.is_some()),
            ("shops", self.shops.is_some()),
            ("altars", self.altars.is_some()),
            ("altar_faith", self.altar_faith.is_some()),
            ("ambient", self.ambient.is_some()),
            ("ground_noise", self.ground_noise.is_some()),
            ("no_teleport", self.no_teleport.is_some()),
        ]
        .into_iter()
        .find_map(|(field, given)| given.then_some(field))
    }

    /// The plan of one depth from these (layered) fields.
    fn resolve(
        &self,
        at: Place,
        content: &Content,
        generators: &GeneratorDefaults,
    ) -> Result<LevelPlan, String> {
        let generator = self.generator.as_ref().ok_or("needs a `generator`")?;
        if (generator.kind() == GeneratorKind::Tower) != at.tower {
            return Err(if at.tower {
                "a tower's `generator` is \"tower\"".into()
            } else {
                "only `kind = \"tower\"` takes the `tower` generator".into()
            });
        }
        if at.tower
            && let Some(field) = self.tower_refuses()
        {
            return Err(format!("a tower has no `{field}`"));
        }
        // A tower's size is its clearing's, fitted once the levels are known.
        let size = match (&self.map, self.size, at.tower) {
            (Some(map), ..) => {
                let map = content.level(map).ok_or("`map` names no hand-made level")?;
                [map.terrain.width(), map.terrain.height()]
            }
            (None, Some(size), _) => size,
            (None, None, true) => [1, 1],
            (None, None, false) => return Err("needs a `size`".into()),
        };
        if self.map.is_none() {
            generator.kind().check_size(size)?;
        }
        if let Some(z) = self.z.filter(|z| *z == 0 || z % 2 != 0) {
            return Err(format!(
                "`z = {z}`: floors lie at even depths, 0 the surface"
            ));
        }
        let [x, y] = self.chunk.unwrap_or_default();
        let creatures: Vec<_> = self.creatures.iter().flatten().map(|c| c.id()).collect();
        let spawning = SpawningSpec {
            danger: self.danger,
            population: self.population.clone(),
            population_count: self.population_count,
            odds: OddsSpec {
                stray: self.stray,
                above_danger: self.above_danger,
                deeper: self.deeper,
                dread_one_in: self.dread_one_in,
                neutral: self.neutral,
            },
            stray_pool: self.stray_pool,
            spawn: self.spawn.clone(),
        }
        .resolve(true, &creatures, content.draw_odds)?;
        let traps: Vec<_> = self.traps.iter().flatten().map(|t| t.id()).collect();
        let traps_per_level = self.traps_per_level.unwrap_or(TRAPS_PER_LEVEL);
        // Each `[least, most]` is a range a draw is made in: never empty.
        let [least, most] = traps_per_level;
        if least > most {
            return Err("traps_per_level is [least, most]".into());
        }
        if self.traps_per_level.is_some() && traps.is_empty() {
            return Err("traps_per_level but no `traps`".into());
        }
        let secret_doors = self.secret_doors.unwrap_or([0, 0]);
        if secret_doors[0] > secret_doors[1] {
            return Err("secret_doors is [least, most]".into());
        }
        let loot = self.loot.unwrap_or([0, 0]);
        if loot[0] > loot[1] {
            return Err("`loot` is [fewest, most]".into());
        }
        if let Some(Err(m)) = self.purse.map(|p| p.check()) {
            return Err(format!("`purse`: {m}"));
        }
        let chests = self.chests.unwrap_or_default().resolve();
        if chests.count[0] > chests.count[1] {
            return Err("`chests.count` is [least, most]".into());
        }
        let key = match &self.key {
            Some(k) => Some(
                (content.object_id(k))
                    .filter(|o| content.object(*o).key.is_some())
                    .ok_or_else(|| format!("`key = \"{k}\"` is no key (objects.toml)"))?,
            ),
            None => None,
        };
        let room_odds =
            (self.room_effects.clone().unwrap_or_default()).resolve(&content.room_effects);
        let shop_odds = (self.shops.clone().unwrap_or_default())
            .resolve(content)
            .map_err(|m| format!("shops: {m}"))?;
        let hidden = match &self.hidden {
            Some(h) => Some(super::level::parse_generated_hidden(h, content)?),
            None => None,
        };
        let altars = self.altars.unwrap_or(content.altars.weights);
        altars.check()?;
        let altar_faith = match self.altar_faith.map(Ref::id) {
            Some(id) => {
                let name = &content.faiths.get(id).id;
                let side = content
                    .faiths
                    .get(id)
                    .side
                    .unwrap_or(crate::alignment::Alignment::Neutral);
                let kind = super::Altar {
                    side,
                    faith: Some(id),
                    home: false,
                }
                .kind();
                if altars.of(kind) == 0 {
                    return Err(format!(
                        "`altar_faith = \"{name}\"`: no altar of its kind is drawn here"
                    ));
                }
                Some(id)
            }
            None => None,
        };
        let (danger, spawning) = match spawning {
            Some((rule, s)) => (Some(rule), Some(s)),
            None => (None, None),
        };
        let generator = generator.resolve(generators, at.place);
        generator.check()?;
        Ok(LevelPlan {
            generator,
            map: self.map.clone(),
            width: size[0],
            height: size[1],
            chunk: Chunk::new(x, y),
            z: self.z,
            temperature: self.temperature.map(|c| Temperature::degrees(c.into())),
            ambient: self.ambient.unwrap_or_default(),
            creatures,
            traps,
            traps_per_level,
            secret_doors,
            hidden_danger_percent: self.hidden_danger_percent.unwrap_or(0),
            locks_danger_percent: self.locks_danger_percent.unwrap_or(0),
            walls: self.walls.map(Ref::id),
            no_teleport: self.no_teleport.unwrap_or(false),
            ground_noise_pct: super::level::ground_noise_pct(self.ground_noise)?,
            seals: self.seals.unwrap_or_default(),
            loot,
            purse: self.purse,
            chests,
            key,
            danger,
            spawning,
            room_odds,
            shop_odds,
            altars,
            altar_faith,
            music: self.music.clone(),
            vaults: self.vaults.clone().unwrap_or_default(),
            hidden,
        })
    }
}

impl DungeonFile {
    /// Validates every branch against `content`: its creatures, keys, traps, hidden locations,
    /// faiths, and the shared tables (room effects, shops, odds, generators, altars).
    pub(super) fn resolve(
        self,
        file: &str,
        content: &Content,
    ) -> Result<Vec<DungeonDef>, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let generators = &content.generators;
        let mut defs: Vec<DungeonDef> = Vec::new();
        for mut spec in self.dungeon {
            let id = spec.id;
            let at = |m: String| err(format!("dungeon `{id}`: {m}"));
            if id.is_empty() || id.contains([':', '@']) || id.chars().any(char::is_whitespace) {
                return Err(err(format!(
                    "dungeon id `{id}` must be non-empty, without `:`, `@`, or spaces"
                )));
            }
            let template =
                (spec.level.take()).ok_or_else(|| at("needs a `[dungeon.level]`".into()))?;
            let fields = (spec.floors, spec.clearing.take(), spec.top.take());
            let tower = tower::resolve(spec.kind, fields).map_err(at)?;
            if tower.is_some() {
                let refused = [
                    ("depth", spec.depth.is_some()),
                    ("bottom", spec.bottom.is_some()),
                    ("below", spec.below.is_some()),
                    ("above", spec.above.is_some()),
                    ("endless", spec.endless.is_some()),
                    ("portal", spec.portal.is_some()),
                ];
                if let Some((field, _)) = refused.iter().find(|(_, given)| *given) {
                    return Err(at(format!("a tower has no `{field}`")));
                }
            }
            // A castle climbs from its gate to its roof: no other branch, nothing below it.
            let climbing = [
                ("kind = \"tower\"", tower.is_some()),
                ("endless", spec.endless.is_some()),
                ("portal", spec.portal.is_some()),
                ("below", spec.below.is_some()),
                ("bottom", spec.bottom.is_some()),
            ];
            if spec.climbs
                && let Some((field, _)) = climbing.iter().find(|(_, given)| *given)
            {
                return Err(at(format!("`climbs` has no `{field}` beside it")));
            }
            if spec.roof_weather.is_some() && !spec.climbs {
                return Err(at("`roof_weather` belongs to a castle that `climbs`".into()));
            }
            let elsewhere = [
                ("kind = \"tower\"", tower.is_some()),
                ("climbs", spec.climbs),
                ("portal", spec.portal.is_some()),
                ("above", spec.above.is_some()),
            ];
            if spec.entrance.is_some()
                && let Some((field, _)) = elsewhere.iter().find(|(_, given)| *given)
            {
                return Err(at(format!(
                    "`[dungeon.entrance]` has no `{field}` beside it"
                )));
            }
            let depth_of = match (spec.depth, &spec.endless, &tower) {
                (None, None, Some(t)) => t.depth(),
                (Some(depth), None, None) => depth,
                // One plan: every floor's.
                (None, Some(_), None) => 1,
                _ => return Err(at("give `depth` or `endless`, one of them".into())),
            };
            if spec.bottom.is_some() && (spec.below.is_some() || spec.endless.is_some()) {
                return Err(at(
                    "`bottom` has neither `below` nor `endless` beside it".into()
                ));
            }
            // A floor's own `<` leads where its branch says, and only a bounded one's.
            if spec.above.is_some() && (spec.endless.is_some() || spec.portal.is_some()) {
                return Err(err(format!(
                    "dungeon `{id}`: `above` has neither `endless` nor `portal` beside it"
                )));
            }
            if spec.below.is_some() && spec.endless.is_some() {
                return Err(at(
                    "an endless branch has no deepest level for `below`".into()
                ));
            }
            // Nothing leads out of a Pit but its own `<`, and it ends.
            if spec.portal.is_some()
                && (spec.endless.is_some() || spec.below.is_some() || spec.bottom.is_some())
            {
                return Err(at(
                    "a portal branch has neither `endless`, `below`, nor `bottom`".into(),
                ));
            }
            // An endless branch's rows pin single floors, any depth down.
            let last = match spec.endless {
                Some(_) => u32::MAX,
                None => depth_of,
            };
            let range = match spec.endless {
                Some(_) => "1..".to_string(),
                None => format!("1..={depth_of}"),
            };
            for l in &spec.levels {
                let to = l.to.unwrap_or(l.from);
                if l.from < 1 || to < l.from || to > last {
                    return Err(at(format!("levels {}..={to} are outside {range}", l.from)));
                }
            }
            // Each depth's fields: its row's over the template's. An endless branch's: the
            // template's, then each row's over it, read at the row's depths.
            let layered: Vec<LevelSpec> = match spec.endless {
                Some(_) => std::iter::once(template.clone())
                    .chain(spec.levels.iter().map(|l| l.level.over(&template)))
                    .collect(),
                None => (1..=depth_of)
                    .map(|depth| {
                        let row = (spec.levels.iter())
                            .find(|l| (l.from..=l.to.unwrap_or(l.from)).contains(&depth));
                        row.map_or_else(|| template.clone(), |l| l.level.over(&template))
                    })
                    .collect(),
            };
            let pinned: Vec<(u32, u32)> = match spec.endless {
                Some(_) => (spec.levels.iter())
                    .map(|l| (l.from, l.to.unwrap_or(l.from)))
                    .collect(),
                None => Vec::new(),
            };
            let caves_spec = (spec.endless.as_ref())
                .and_then(|e| e.caves_level.as_ref())
                .map(|c| c.over(&template));
            // A ramp runs from the branch's first floor of its generator's kind to its last.
            let kinds: Vec<Option<GeneratorKind>> = layered
                .iter()
                .map(|l| l.generator.as_ref().map(GeneratorSpec::kind))
                .collect();
            let place = |depth: u32| {
                // An endless branch's plans are no ramp.
                if spec.endless.is_some() {
                    return (0, 0);
                }
                let kind = kinds[depth as usize - 1];
                let mine = |d: &u32| kinds[*d as usize - 1] == kind;
                let first = (1..=depth_of).find(mine).unwrap_or(depth);
                let last = (1..=depth_of).rev().find(mine).unwrap_or(depth);
                (depth - first, last - first)
            };
            // Which floors plan `i` is, for an error: an endless branch's plans are its template
            // and then its rows.
            let floors = |i: usize| match (spec.endless.is_some(), i.checked_sub(1)) {
                (false, _) => format!("depth {}", i + 1),
                (true, None) => "the template".to_string(),
                (true, Some(r)) => {
                    let row = &spec.levels[r];
                    match row.to.filter(|to| *to != row.from) {
                        Some(to) => format!("depths {}..={to}", row.from),
                        None => format!("depth {}", row.from),
                    }
                }
            };
            let mut plans = Vec::new();
            for (i, level) in layered.iter().enumerate() {
                let depth = i as u32 + 1;
                let where_ = Place {
                    place: place(depth),
                    tower: tower.is_some(),
                };
                let plan = level
                    .resolve(where_, content, generators)
                    .map_err(|m| at(format!("{}: {m}", floors(i))))?;
                // A floor's danger is its loot's item level, which never falls back to the depth.
                if plan.danger.is_none() {
                    return Err(at(format!(
                        "{}: needs a `danger` (it is the item level of its loot)",
                        floors(i)
                    )));
                }
                plans.push(plan);
            }
            if spec.climbs
                && let Some(i) =
                    (plans.iter()).position(|p| p.generator.kind() != GeneratorKind::Castle)
            {
                return Err(at(format!(
                    "{}: a branch that `climbs` is a castle on every floor",
                    floors(i)
                )));
            }
            if plans.iter().any(|p| p.map.is_some()) {
                return Err(at("only `[dungeon.entrance]` has a `map`".into()));
            }
            // The land's floor, on no ramp.
            if let Some(entrance) = &spec.entrance {
                if let Some(field) = entrance.map.as_ref().and(entrance.map_refuses()) {
                    return Err(at(format!("entrance: one with a `map` has no `{field}`")));
                }
                let plan = (entrance.over(&template))
                    .resolve(
                        Place {
                            place: (0, 0),
                            tower: false,
                        },
                        content,
                        generators,
                    )
                    .map_err(|m| at(format!("entrance: {m}")))?;
                if !matches!(plan.z, None | Some(0)) || plan.chunk != Chunk::new(0, 0) {
                    return Err(at("entrance: lies on the land, no `chunk` or `z`".into()));
                }
                plans.insert(0, plan);
            }
            let caves_plan = match &caves_spec {
                Some(c) => Some(
                    c.resolve(
                        Place {
                            place: (0, 0),
                            tower: false,
                        },
                        content,
                        generators,
                    )
                    .map_err(|m| at(format!("caves_level: {m}")))?,
                ),
                None => None,
            };
            // What the resolved plans must agree on.
            if let Some(h) = plans.iter().filter_map(|p| p.hidden.as_ref()).next()
                && (plans
                    .iter()
                    .filter(|p| p.hidden.as_ref() == Some(h))
                    .count()
                    > 1
                    || spec.portal.is_some()
                    || spec.endless.is_some())
            {
                return Err(at(
                    "`hidden` belongs on a row of one level, not of a portal or an endless branch"
                        .into(),
                ));
            }
            if (spec.endless.is_some() || spec.portal.is_some())
                && (plans.iter().chain(&caves_plan))
                    .any(|p| p.z.is_some() || p.chunk != Chunk::new(0, 0))
            {
                return Err(at(
                    "an endless or a portal branch lies outside the world: no `chunk` or `z`"
                        .into(),
                ));
            }
            if spec.endless.is_some()
                && (plans.iter().chain(&caves_plan)).any(|p| !p.vaults.is_empty())
            {
                return Err(at("an endless branch names no `vaults`".into()));
            }
            if spec.endless.is_some()
                && (plans.iter().chain(&caves_plan)).any(|p| p.danger.is_none_or(|r| r.scales()))
            {
                return Err(at(
                    "an endless branch needs a `danger`, without `player`".into()
                ));
            }
            let rows = match (&spec.endless, &spec.portal) {
                (Some(e), _) => e.boss.as_slice(),
                (None, Some(p)) => p.boss.as_slice(),
                (None, None) => &[],
            };
            let deepest = spec.endless.is_none().then_some(depth_of);
            let (bosses, unplaced_bosses) = resolve_bosses(&id, rows, deepest).map_err(err)?;
            let dread = (spec.endless.as_mut())
                .and_then(|e| e.dread.take())
                .map(DreadCurveSpec::resolve)
                .transpose()
                .map_err(at)?;
            // The template's own folk: what the branch's floors have unless a row says otherwise.
            let spawning = match spec.endless {
                Some(_) => plans[usize::from(spec.entrance.is_some())].spawning.clone(),
                None => {
                    template
                        .resolve(
                            Place {
                                place: (0, 0),
                                tower: tower.is_some(),
                            },
                            content,
                            generators,
                        )
                        .map_err(|m| at(format!("[dungeon.level]: {m}")))?
                        .spawning
                }
            };
            defs.push(DungeonDef {
                name: spec.name.unwrap_or_else(|| id.clone()),
                arrival: spec.arrival,
                id,
                depth: depth_of,
                bosses,
                unplaced_bosses,
                dread,
                above: spec.above,
                below: spec.below,
                bottom: spec.bottom,
                endless: spec.endless.map(|e| Endless {
                    caves: e.caves,
                    roster_depth: u32::MAX,
                }),
                portal: spec.portal.map(|_| Portal),
                tower,
                climbs: spec.climbs,
                entrance: spec.entrance.is_some(),
                roof_weather: spec.roof_weather,
                spawning,
                plans,
                rows: pinned,
                caves_plan,
                campaign: None,
            });
        }
        Ok(defs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{builtin, refused_by};

    fn resolve(text: &str) -> Result<Vec<DungeonDef>, ContentError> {
        let file: DungeonFile = super::super::table::tests::in_builtin(|| toml::from_str(text))
            .map_err(|e| ContentError::new("d", e.to_string()))?;
        file.resolve("d", &builtin())
    }

    /// Room effect `id` of the built-in content.
    fn effect(id: &str) -> RoomEffectId {
        builtin().room_effects().id(id).expect(id)
    }

    fn rat() -> CreatureId {
        builtin().creature_id("rat").expect("rat")
    }

    /// A branch of `depth` floors with `more` fields; danger 1 with rats unless `more` gives a
    /// danger (every floor needs one).
    fn branch(id: &str, depth: u32, more: &str) -> String {
        let danger = match more.contains("danger") {
            true => "",
            false => "danger = 1\npopulation = [\"rat\"]\n",
        };
        format!(
            "[[dungeon]]\nid = \"{id}\"\ndepth = {depth}\n[dungeon.level]\n\
             generator = {{ kind = \"voronoi\" }}\nsize = [80, 21]\n{danger}{more}"
        )
    }

    #[test]
    fn branches_and_depths_set_their_special_room_odds() {
        let shared = resolve(&branch("a", 4, "")).unwrap();
        for depth in 1..=4 {
            assert_eq!(
                shared[0].room_odds(depth),
                Some(&RoomOdds::shared(builtin().room_effects())),
                "no table: the shared odds"
            );
        }
        assert_eq!(shared[0].room_odds(5), None);
        let own = resolve(&branch(
            "a",
            4,
            "room_effects = { chance = 25, per_level = 2, favoured = { spring = 40 }, \
             banned = [\"hearth\"] }\n\
             [[dungeon.levels]]\nfrom = 3\nto = 4\nroom_effects = { favoured = { altar = 30, \
             hearth = 20 }, banned = [] }\n",
        ))
        .unwrap();
        let odds = |depth| own[0].room_odds(depth).cloned().unwrap();
        assert_eq!(
            odds(1),
            RoomOdds {
                chance: 25,
                per_level: 2,
                favoured: vec![(effect("spring"), 40)],
                banned: vec![effect("hearth")],
            }
        );
        // A depth's table overrides the template's field by field; favoured in effect order.
        assert_eq!(
            odds(3),
            RoomOdds {
                chance: 25,
                per_level: 2,
                favoured: {
                    let mut both = vec![(effect("hearth"), 20), (effect("altar"), 30)];
                    both.sort();
                    both
                },
                banned: vec![],
            }
        );
        assert_eq!(odds(3).share(effect("altar")), Some(30));
        assert!(odds(1).bans(effect("hearth")) && !odds(1).bans(effect("spring")));
        let only_chance = resolve(&branch("a", 4, "room_effects = { chance = 40 }\n")).unwrap();
        let odds = only_chance[0].room_odds(2).unwrap();
        assert_eq!((odds.chance, odds.per_level), (40, 1));
        assert!(odds.favoured.is_empty() && odds.banned.is_empty());
        refused_by(
            |more| resolve(&branch("a", 4, more)),
            &[
                (
                    "room_effects = { favoured = { lava = 10 } }\n",
                    "unknown effect `lava`",
                ),
                (
                    "room_effects = { banned = [\"lava\"] }\n",
                    "unknown effect `lava`",
                ),
            ],
        );
    }

    #[test]
    fn branches_say_how_often_their_floors_get_chests() {
        let odds =
            |text: &str| resolve(&branch("a", 2, text)).map(|d| d[0].plan(1).unwrap().chests);
        let default = ChestOdds {
            chance: 20,
            count: [1, 1],
        };
        assert_eq!(odds("").unwrap(), default, "one floor in five");
        assert_eq!(
            odds("chests = { chance = 50, count = [1, 3] }\n").unwrap(),
            ChestOdds {
                chance: 50,
                count: [1, 3]
            }
        );
        assert_eq!(odds("chests = { chance = 0 }\n").unwrap().count, [1, 1]);
        refused_by(
            odds,
            &[("chests = { count = [2, 1] }\n", "`chests.count` is")],
        );
        // A row's table layers over the template's field by field.
        let rows = resolve(&branch(
            "a",
            2,
            "chests = { chance = 50, count = [1, 3] }\n[[dungeon.levels]]\nfrom = 2\n\
             chests = { chance = 0 }\n",
        ))
        .unwrap();
        assert_eq!(
            rows[0].plan(2).unwrap().chests,
            ChestOdds {
                chance: 0,
                count: [1, 3]
            }
        );
    }

    #[test]
    fn branches_name_the_traps_their_levels_hide() {
        let none = resolve(&branch("a", 2, "")).unwrap();
        assert!(none[0].plan(1).unwrap().traps.is_empty());
        let pits = resolve(&branch("a", 2, "traps = [\"pit\"]\n")).unwrap();
        let plan = pits[0].plan(2).unwrap();
        assert_eq!(
            (plan.traps.as_slice(), plan.traps_per_level),
            ([builtin().trap_id("pit").expect("pit")].as_slice(), [2, 4])
        );
        let more = resolve(&branch(
            "a",
            2,
            "traps = [\"pit\"]\ntraps_per_level = [5, 5]\n",
        ));
        assert_eq!(more.unwrap()[0].plan(1).unwrap().traps_per_level, [5, 5]);
        refused_by(
            |more| resolve(&branch("a", 2, more)),
            &[
                ("traps = [\"dragon_trap\"]\n", "unknown trap `dragon_trap`"),
                (
                    "traps = [\"pit\"]\ntraps_per_level = [3, 1]\n",
                    "traps_per_level is [least, most]",
                ),
                ("traps_per_level = [1, 2]\n", "but no `traps`"),
            ],
        );
        // Any level field may vary by depth: the traps too.
        let deeper = resolve(&branch(
            "a",
            3,
            "traps = [\"pit\"]\n[[dungeon.levels]]\nfrom = 3\ntraps_per_level = [6, 6]\n",
        ))
        .unwrap();
        let per = |depth| deeper[0].plan(depth).unwrap().traps_per_level;
        assert_eq!((per(2), per(3)), ([2, 4], [6, 6]));
    }

    #[test]
    fn an_endless_branch_s_entrance_is_its_one_floor_in_the_world() {
        let text = "loot = [1, 2]\n[dungeon.endless]\ncaves = 100\n\
                    [dungeon.entrance]\nloot = [3, 3]\n\
                    [[dungeon.levels]]\nfrom = 3\nloot = [4, 4]\n";
        let text = branch("a", 1, text).replacen("depth = 1\n", "", 1);
        let defs = resolve(&text).unwrap();
        let loot = |depth| defs[0].plan(depth).unwrap().loot[0];
        assert_eq!([0, 1, 2, 3, 4].map(loot), [3, 1, 1, 4, 1]);
        assert_eq!([0, 1, 3].map(|d| defs[0].pinned(d)), [true, false, true]);
        assert_eq!(defs[0].depths_in_world().collect::<Vec<_>>(), [0]);
    }

    #[test]
    fn an_entrance_is_a_level_before_the_first_with_fields_of_its_own() {
        let own = branch("a", 2, "loot = [1, 2]\n[dungeon.entrance]\nloot = [3, 3]\n");
        let defs = resolve(&own).unwrap();
        let def = &defs[0];
        assert_eq!((def.first_id(), def.depth), ("a:0".to_string(), 2));
        assert_eq!(
            def.depths().map(|d| def.z(d)).collect::<Vec<_>>(),
            [0, 2, 4]
        );
        assert_eq!(
            def.depths()
                .map(|d| def.plan(d).unwrap().loot[0])
                .collect::<Vec<_>>(),
            [3, 1, 1]
        );
        assert_eq!([0, 1].map(|d| def.level_name(d)), ["a", "a 1"]);
        assert_eq!(def.down_to("a:0", 0).as_deref(), Some("a:1"));
        assert!(def.plan(3).is_none());
        assert!(resolve(&branch("a", 2, "")).unwrap()[0].plan(0).is_none());
        let with = |fields: &str| {
            let text = branch("a", 2, "[dungeon.entrance]\n");
            resolve(&text.replacen("depth = 2\n", fields, 1))
        };
        refused_by(
            with,
            &[
                ("depth = 2\nabove = \"b:1\"\n", "no `above` beside it"),
                ("depth = 2\nclimbs = true\n", "no `climbs` beside it"),
                ("depth = 2\nportal = {}\n", "no `portal` beside it"),
            ],
        );
        refused_by(
            |fields| resolve(&branch("a", 2, &format!("[dungeon.entrance]\n{fields}"))),
            &[
                ("z = 2\n", "entrance: lies on the land"),
                ("chunk = [1, 0]\n", "entrance: lies on the land"),
                ("size = [5, 5]\n", "entrance: "),
                ("map = \"nowhere\"\n", "`map` names no hand-made level"),
            ],
        );
        // What its map says, or only a generator makes.
        for row in [
            "generator = { kind = \"caves\" }",
            "size = [60, 30]",
            "temperature = 5",
            "walls = \"adamant\"",
            "seals = [1, 1]",
            "vaults = []",
            "hidden = { id = \"h\", name = \"H\", terrain = \"stairs_down\" }",
            "creatures = []",
            "key = \"iron_key\"",
            "secret_doors = [1, 1]",
            "chests = {}",
            "room_effects = {}",
            "shops = {}",
            "altars = { good = 1 }",
            "altar_faith = \"mynster\"",
            "ambient = [1, 2, 3, 4]",
            "ground_noise = 2",
            "no_teleport = true",
        ] {
            let (field, _) = row.split_once(' ').expect("a field");
            refused_by(
                |fields| resolve(&branch("a", 2, &format!("[dungeon.entrance]\n{fields}"))),
                &[(
                    &format!("map = \"holtwic\"\n{row}\n"),
                    &format!("one with a `map` has no `{field}`"),
                )],
            );
        }
        refused_by(
            |fields| resolve(&branch("a", 2, fields)),
            &[(
                "map = \"holtwic\"\n",
                "only `[dungeon.entrance]` has a `map`",
            )],
        );
    }

    #[test]
    fn a_portal_branch_ends_and_leads_nowhere_else() {
        let base = "[[dungeon]]\nid = \"p\"\n";
        let pits = resolve(&format!("{base}depth = 5\n[dungeon.portal]\n{LEVEL}")).unwrap();
        assert_eq!((pits[0].portal, pits[0].depth), (Some(Portal), 5));
        assert_eq!(
            resolve(&format!("{base}depth = 5\n{LEVEL}")).unwrap()[0].portal,
            None
        );
        let neither = "a portal branch has neither `endless`, `below`, nor `bottom`";
        refused_by(
            |fields| resolve(&format!("{base}{fields}{LEVEL}")),
            &[
                ("depth = 5\nbelow = \"d:3\"\n[dungeon.portal]\n", neither),
                ("[dungeon.endless]\ncaves = 0\n[dungeon.portal]\n", neither),
            ],
        );
        let at = format!("[[dungeon]]\nid = \"p@1\"\ndepth = 1\n{LEVEL}");
        refused_by(resolve, &[(at, "without `:`, `@`")]);
    }

    #[test]
    fn only_a_castle_climbs_to_its_roof() {
        let castle = "[dungeon.level]\ngenerator = { kind = \"castle\" }\nsize = [120, 48]\ndanger = 1\npopulation = [\"rat\"]\n";
        let base = "[[dungeon]]\nid = \"c\"\n";
        let up = "depth = 3\nclimbs = true\nroof_weather = \"heavy_rain\"\n";
        let c = resolve(&format!("{base}{up}{castle}")).unwrap();
        let c = &c[0];
        assert!(c.climbs);
        assert_eq!(c.roof_weather, Some(Weather::HeavyRain));
        assert_eq!((c.is_roof(2), c.is_roof(3)), (false, true));
        let down = resolve(&format!("{base}depth = 3\n{castle}")).unwrap();
        assert!(!down[0].climbs && !down[0].is_roof(3));
        let row =
            "[[dungeon.levels]]\nfrom = 2\ngenerator = { kind = \"voronoi\" }\nsize = [80, 21]\n";
        let every = "is a castle on every floor";
        refused_by(
            |rest| resolve(&format!("{base}{rest}")),
            &[
                (format!("{up}{LEVEL}"), every),
                (format!("{up}{castle}{row}"), every),
                (
                    format!("{up}below = \"e:2\"\n{castle}"),
                    "`climbs` has no `below`",
                ),
                (
                    format!("{up}bottom = \"town\"\n{castle}"),
                    "`climbs` has no `bottom`",
                ),
                (
                    format!("{up}[dungeon.portal]\n{castle}"),
                    "`climbs` has no `portal`",
                ),
                (
                    format!("depth = 3\nroof_weather = \"rain\"\n{castle}"),
                    "`roof_weather` belongs to a castle",
                ),
            ],
        );
    }

    #[test]
    fn a_bottom_is_where_the_deepest_level_leads_and_stands_alone() {
        let base = "[[dungeon]]\nid = \"d\"\n";
        let d = resolve(&format!("{base}depth = 3\nbottom = \"town\"\n{LEVEL}")).unwrap();
        let d = &d[0];
        assert_eq!(d.bottom.as_deref(), Some("town"));
        assert!(d.leads_down(3));
        assert_eq!(d.down_to("d:3", 3).as_deref(), Some("town"));
        assert_eq!(d.down_to("d:2", 2).as_deref(), Some("d:3"));
    }

    /// A floor's template, for a branch of any fields.
    const LEVEL: &str = "[dungeon.level]\ngenerator = { kind = \"voronoi\" }\nsize = [80, 21]\n\
                         danger = 1\npopulation = [\"rat\"]\n";

    #[test]
    fn a_way_on_needs_one_deepest_floor_and_a_hidden_one_a_floor_of_its_own() {
        let endless = "[dungeon.endless]\ncaves = 0\n";
        let portal = "depth = 3\n[dungeon.portal]\n";
        let above = "`above` has neither `endless` nor `portal`";
        let hidden = "hidden = { id = \"way\", terrain = \"stairs_down\", to = \"town\", \
                      name = \"The Way\" }\n";
        refused_by(
            |fields| resolve(&format!("[[dungeon]]\nid = \"d\"\n{fields}")),
            &[
                (
                    format!("depth = 3\nbottom = \"town\"\nbelow = \"e:2\"\n{LEVEL}"),
                    "`bottom` has neither `below` nor `endless`",
                ),
                (
                    format!("bottom = \"town\"\n{endless}{LEVEL}"),
                    "`bottom` has neither `below` nor `endless`",
                ),
                (
                    format!("bottom = \"town\"\n{portal}{LEVEL}"),
                    "a portal branch has neither",
                ),
                (format!("above = \"e:2\"\n{endless}{LEVEL}"), above),
                (format!("above = \"e:2\"\n{portal}{LEVEL}"), above),
                (
                    format!("below = \"e:2\"\n{endless}{LEVEL}"),
                    "an endless branch has no deepest level for `below`",
                ),
                (
                    format!("depth = 3\n{LEVEL}[[dungeon.levels]]\nfrom = 2\nto = 3\n{hidden}"),
                    "`hidden` belongs on a row of one level",
                ),
            ],
        );
    }

    #[test]
    fn a_pits_floors_are_siblings_and_its_integer_is_written_one_way() {
        assert_eq!(sibling("depths:3", 4), "depths:4");
        assert_eq!(sibling("hellegeat@7:3", 2), "hellegeat@7:2");
        assert_eq!(parse_instance("hellegeat@7"), Some(("hellegeat", 7)));
        assert_eq!(
            parse_instance("hellegeat@4294967295"),
            Some(("hellegeat", u32::MAX))
        );
        for bad in [
            "hellegeat",
            "hellegeat@",
            "@7",
            "hellegeat@0",
            "hellegeat@07",
            "hellegeat@+7",
            "hellegeat@4294967296",
        ] {
            assert_eq!(parse_instance(bad), None, "{bad}");
        }
    }

    #[test]
    fn parses_branch_level_ids() {
        assert_eq!(parse_branch_level("depths:3"), Some(("depths", 3)));
        assert_eq!(parse_branch_level("depths:0"), Some(("depths", 0)));
        assert_eq!(parse_branch_level("depths:"), None);
        assert_eq!(parse_branch_level(":3"), None);
        assert_eq!(parse_branch_level("depths:+3"), None);
        assert_eq!(parse_branch_level("hub"), None);
    }

    #[test]
    fn per_depth_rows_pick_generator_and_size() {
        let defs = resolve(&branch(
            "d",
            4,
            "creatures = [\"rat\"]\n\
             [[dungeon.levels]]\nfrom = 2\nto = 3\ngenerator = { kind = \"caves\", cover = 40 }\n\
             size = [120, 60]\n",
        ))
        .unwrap();
        let d = &defs[0];
        assert_eq!(d.name, "d");
        assert_eq!(
            d.plan(1).map(|p| p.generator.kind()),
            Some(GeneratorKind::Voronoi)
        );
        let caves = d.plan(3).unwrap();
        assert_eq!(
            (caves.width, caves.height, caves.temperature),
            (120, 60, None)
        );
        // The row's parameter over the kind's defaults, the rest the defaults'.
        let Generator::Caves(p) = &caves.generator else {
            panic!("{:?}", caves.generator);
        };
        assert_eq!((p.cover, p.pull), (40, builtin().generators.caves.pull));
        assert_eq!(d.plan(4).map(|p| p.width), Some(80));
        assert!(d.plan(5).is_none() && d.plan(0).is_none());
        assert_eq!(d.level_id(2), "d:2");
        assert_eq!(d.plan(1).unwrap().creatures, [rat()], "the template's");
        assert_eq!(d.plan(3).unwrap().creatures, [rat()], "layered");
    }

    #[test]
    fn a_rows_generator_of_the_templates_kind_layers_over_it() {
        let defs = resolve(
            "[[dungeon]]\nid = \"d\"\ndepth = 3\n[dungeon.level]\nsize = [80, 21]\ndanger = 1\npopulation = [\"rat\"]\n\
             generator = { kind = \"voronoi\", fill = 30, lit_chance = 50 }\n\
             [[dungeon.levels]]\nfrom = 2\ngenerator = { kind = \"voronoi\", lit_chance = 10 }\n\
             [[dungeon.levels]]\nfrom = 3\ngenerator = { kind = \"caves\" }\nsize = [80, 30]\n",
        )
        .unwrap();
        let rooms = |depth| match &defs[0].plan(depth).unwrap().generator {
            Generator::Voronoi(p) => (p.fill, p.lit_chance),
            g => panic!("{g:?}"),
        };
        assert_eq!(rooms(1), (30, 50));
        assert_eq!(rooms(2), (30, 10), "the row's field over the template's");
        // Another kind starts from its own defaults.
        assert!(matches!(
            &defs[0].plan(3).unwrap().generator,
            Generator::Caves(p) if *p == builtin().generators.caves
        ));
    }

    #[test]
    fn ramps_run_over_the_branchs_floors_of_their_kind_and_a_row_pins_one() {
        let text = "[[dungeon]]\nid = \"m\"\ndepth = 6\n[dungeon.level]\n\
                    generator = { kind = \"voronoi\" }\nsize = [100, 40]\ndanger = 1\npopulation = [\"rat\"]\n\
                    [[dungeon.levels]]\nfrom = 5\ngenerator = { kind = \"mines\", lava = 7 }\n\
                    [[dungeon.levels]]\nfrom = 3\nto = 6\n\
                    generator = { kind = \"mines\", openness = [0, 99], lava = [0, 30] }\n";
        let defs = resolve(text).unwrap();
        let mines = |depth| match &defs[0].plan(depth).unwrap().generator {
            Generator::Mines(p) => (p.openness, p.lava),
            g => panic!("{g:?}"),
        };
        // Depths 3 to 6 are the mines floors.
        assert_eq!(
            [3, 4, 5, 6].map(mines),
            [(0, 0), (33, 10), (66, 7), (99, 30)],
            "the row of depth 5 pins the lava"
        );
    }

    #[test]
    fn branches_and_depths_set_the_temperature() {
        let defs = resolve(&branch(
            "d",
            4,
            "temperature = 9\n[[dungeon.levels]]\nfrom = 3\nto = 4\ntemperature = -2\n",
        ))
        .unwrap();
        let t = |depth| defs[0].plan(depth).and_then(|p| p.temperature);
        assert_eq!(t(1), Some(Temperature::degrees(9)));
        assert_eq!(t(3), Some(Temperature::degrees(-2)));
        // The row keeps the template's generator and size.
        assert_eq!(
            defs[0].plan(4).map(|p| p.generator.kind()),
            Some(GeneratorKind::Voronoi)
        );
        assert_eq!(
            resolve(&branch("d", 1, "")).unwrap()[0]
                .plan(1)
                .unwrap()
                .temperature,
            None
        );
    }

    #[test]
    fn a_depths_dread_one_in_wins_over_the_branchs_over_the_defaults() {
        let base = "creatures = [\"rat\"]\ndanger = 2\n";
        let odds = |text: &str| {
            let defs = resolve(&branch("d", 3, &format!("{base}{text}"))).unwrap();
            [1, 2, 3].map(|depth| defs[0].dread_one_in(depth).unwrap())
        };
        let shipped = builtin().draw_odds.expect("the defaults").dread_one_in;
        assert_eq!(odds(""), [shipped; 3], "the defaults'");
        assert_eq!(odds("dread_one_in = 60\n"), [60, 60, 60], "the template's");
        assert_eq!(
            odds("dread_one_in = 60\n[[dungeon.levels]]\nfrom = 2\nto = 3\ndread_one_in = 20\n"),
            [60, 20, 20],
            "the depths' own"
        );
        assert_eq!(
            odds("[[dungeon.levels]]\nfrom = 3\ndread_one_in = 20\n"),
            [shipped, shipped, 20]
        );
    }

    #[test]
    fn every_floor_needs_a_danger_its_item_level() {
        // Refused at the first depth without one, never that depth instead.
        let bare = "[[dungeon]]\nid = \"d\"\ndepth = 3\n[dungeon.level]\n\
                    generator = { kind = \"voronoi\" }\nsize = [80, 21]\ncreatures = [\"rat\"]\n";
        let message = "depth 1: needs a `danger`";
        let below = "[[dungeon.levels]]\nfrom = 3\ndanger = 4\n";
        refused_by(
            resolve,
            &[
                (bare.to_string(), message),
                (format!("{bare}{below}"), message),
            ],
        );
        // A danger on the template reaches every depth.
        let defs = resolve(&branch("d", 2, "creatures = [\"rat\"]\ndanger = 3\n")).unwrap();
        assert!((1..=2).all(|depth| defs[0].plan(depth).unwrap().danger.is_some()));
    }

    #[test]
    fn an_endless_branch_reads_its_dread_curve_at_the_true_depth() {
        let text = "[[dungeon]]\nid = \"g\"\n\
                    [dungeon.level]\ngenerator = { kind = \"voronoi\" }\nsize = [80, 21]\n\
                    creatures = [\"rat\"]\ndanger = 1\n\
                    [dungeon.endless]\ncaves = 20\n\
                    caves_level = { generator = { kind = \"caves\" }, size = [100, 40] }\n\
                    dread = { steps = [[30, 80], [70, 40]], halves = 10, least = 5 }\n";
        let defs = resolve(text).unwrap();
        let at = |depth| defs[0].dread_one_in(depth);
        let shipped = builtin().draw_odds.expect("the defaults").dread_one_in;
        assert_eq!(at(1), Some(shipped), "above the first step: the plan's");
        assert_eq!((at(30), at(69)), (Some(80), Some(80)));
        assert_eq!(
            (at(70), at(80), at(90), at(100), at(500)),
            (Some(40), Some(20), Some(10), Some(5), Some(5))
        );
        // The caves plan: the template with the table's fields over it.
        let caves = defs[0].caves_plan().unwrap();
        assert_eq!(
            (caves.generator.kind(), caves.width, caves.height),
            (GeneratorKind::Caves, 100, 40)
        );
        assert_eq!(caves.creatures, [rat()]);
        assert_eq!(defs[0].endless.map(|e| e.caves), Some(20));
        let danger = "an endless branch needs a `danger`, without `player`";
        refused_by(
            resolve,
            &[
                (
                    text.replace("halves = 10", "halves = 0"),
                    "`dread.halves` is 1 or more",
                ),
                (text.replace("danger = 1\n", ""), "needs a `danger`"),
                (
                    text.replace(
                        "danger = 1\n",
                        "danger = { base = 1, player = { percent = 50, from = 1, max = 9 } }\n",
                    ),
                    danger,
                ),
                (
                    text.replace(
                        "creatures = [\"rat\"]\n",
                        "creatures = [\"rat\"]\nvaults = [\"shrine\"]\n",
                    ),
                    "an endless branch names no `vaults`",
                ),
            ],
        );
    }

    #[test]
    fn floors_take_the_templates_danger_or_their_own() {
        let base = "creatures = [\"rat\"]\n";
        let defs = resolve(&branch(
            "d",
            3,
            &format!("{base}danger = 2\n[[dungeon.levels]]\nfrom = 3\ndanger = {{ base = 9, per_depth = 0 }}\n"),
        ))
        .unwrap();
        let at = |depth| defs[0].plan(depth).unwrap().danger.unwrap().at(depth, 1);
        assert_eq!((at(1), at(2), at(3)), (2, 3, 9));
        // The population defaults to the patrols.
        assert_eq!(defs[0].spawning.as_ref().unwrap().population, [rat()]);
        // A row's population is its depths' own; the template's stays the branch's.
        let own = resolve(&branch(
            "d",
            3,
            &format!("{base}danger = 2\n[[dungeon.levels]]\nfrom = 3\npopulation = [\"rat\"]\nstray = 0\n"),
        ))
        .unwrap();
        let stray = |depth| {
            own[0]
                .plan(depth)
                .unwrap()
                .spawning
                .as_ref()
                .unwrap()
                .odds
                .stray
        };
        let shipped = builtin().draw_odds.expect("the defaults").stray;
        assert!(shipped > 0);
        assert_eq!((stray(1), stray(3)), (shipped, 0));
        assert_eq!(own[0].spawning.as_ref().unwrap().odds.stray, shipped);
        // A row's danger is its depths' own, whole.
        let row = resolve(&branch(
            "d",
            3,
            &format!("{base}danger = 2\n[[dungeon.levels]]\nfrom = 3\ndanger = 4\n"),
        ))
        .unwrap();
        assert_eq!(row[0].plan(2).unwrap().danger.unwrap().at(2, 1), 3);
        assert_eq!(row[0].plan(3).unwrap().danger.unwrap().at(3, 1), 6);
    }

    #[test]
    fn rejects_bad_branches() {
        let keyed = resolve(&branch("a", 2, "key = \"iron_key\"\n")).unwrap();
        assert_eq!(
            keyed[0].plan(1).unwrap().key,
            builtin().object_id("iron_key")
        );
        let tiny = "[[dungeon]]\nid = \"a\"\ndepth = 2\n[dungeon.level]\n\
                    generator = { kind = \"caves\" }\nsize = [80, 21]\n";
        // The last rows: a branch field on the template, a level field on the branch, a row
        // without `from`.
        refused_by(
            resolve,
            &[
                (branch("a:b", 2, ""), "without `:`, `@`"),
                (
                    branch("a", 2, "creatures = [\"dragon\"]\n"),
                    "unknown creature `dragon`",
                ),
                (
                    branch("a", 2, "key = \"dagger\"\n"),
                    "`key = \"dagger\"` is no key",
                ),
                (tiny.into(), "outside"),
                (
                    branch("a", 2, "[[dungeon.levels]]\nfrom = 2\nto = 3\n"),
                    "levels 2..=3 are outside 1..=2",
                ),
                (
                    "[[dungeon]]\nid = \"a\"\ndepth = 2\n".into(),
                    "needs a `[dungeon.level]`",
                ),
                (branch("a", 2, "depth = 3\n"), "unknown field"),
                (
                    "[[dungeon]]\nid = \"a\"\ndepth = 2\nsize = [80, 21]\n".into(),
                    "unknown field",
                ),
                (
                    branch("a", 2, "[[dungeon.levels]]\nto = 2\n"),
                    "missing field `from`",
                ),
            ],
        );
    }
}
