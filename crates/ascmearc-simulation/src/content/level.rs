//! Hand-authored level files (`levels/*.toml` of each campaign, `assets/campaigns/<id>/levels/`).
//!
//! A level is a multiline ASCII `map` plus a `legend` mapping characters to terrain and to things
//! placed on that terrain (player start, creatures with patrol routes, what they carry, and what
//! of that they wield and wear (`wield = "spear"`, `wear = ["leather_jerkin"]`), the faction they
//! are placed in, and the unique character they are (`npc = "hermit"`, whose dialogue they
//! speak), stair links, lights, the flow of running water, objects, locks on closed doors:
//! `lock = "pantry"`, a lock its keys open, or `locked = true`, one only a skeleton key opens,
//! and `lock_difficulty = N`, how hard it is to pick (default 14), chests on
//! the shut chest terrain: `chest = "kist"` (a band, its least level) or `chest = 7` (default
//! the level's `item_level`), locked as a door, its `objects` what it holds,
//! and `mimic = true` beside `chest` on the floor a mimic stands on: the chest is a mimic of its
//! level, disguised, carrying the `objects`,
//! traps: `trap = "fireball"`, hidden unless `known = true`, a bolt trap's
//! direction with `dir`, and secret doors: `secret = true` or `secret = N` (a
//! difficulty) on a closed door, which looks like the wall around it until it is found, seal
//! gates and seal-stones of a mark of the run: `mark = "crown"` on `seal_gate` or `seal_stone`
//! (`seal_run.rs`, which finds each gate's inner side and checks that it holds), and on the
//! overworld hidden locations: `hidden = { id, terrain, to, name }` on a plain cell, which shows
//! that cell until a quest reveals it). Characters not in the level's legend fall back to the
//! shared default legend (`assets/data/legend.toml`, which has arrows for running water). Objects
//! may also be placed without a legend character: `[[pile]]` tables with `at = [x, y]` and
//! `objects`. Objects are written as ids with an optional count, top of the pile first:
//! `objects = ["dagger", "arrow*12"]`. An optional
//! `ambient = [r, g, b, uv]` lights the whole level. `kind` (`dungeon`, the default, `outdoor`,
//! or `overworld`) decides what a step there takes; outdoor levels and the
//! overworld are lit by the sun and the sky by day. Optional
//! `[[region]]` tables name areas of the level (`name`, `area = [x0, y0, x1, y1]`, inclusive; the
//! first match wins; its `music`), shown in the status bar. Optional `[[room]]` tables mark special rooms:
//! `effect` (an id in `data/room_effects/`) over `area = [x0, y0, x1, y1]` (inclusive, walls and
//! doors included); rooms do not overlap; a top-level `effect` (one that can, never on the
//! overworld) covers the whole level. Optional `[[shop]]` tables mark shops: `kind` (an id in
//! `data/shops.toml`), the `keeper`'s name, the shop floor's `area` (inclusive: everything lying
//! there is for sale), and the keeper's `post` on it, where the keeper (`data/shops.toml`'s
//! `[keeper]`) is spawned, and optionally the unique character the keeper is (`npc`, whose dialogue
//! it speaks) and its creature type (`creature`, default the `[keeper]`'s).
//! Optional `danger = N` (0 to 99, or `{ base, player }`) with
//! `population` (creature ids), `population_count`, `stray`, `stray_pool`, `above_danger`,
//! `deeper`, `dread_one_in`, `neutral`, and `spawn`, as a dungeon branch gives them
//! (`super::danger`): creatures of about that danger keep coming while the player is there; none on
//! the overworld.

use super::altar::{Altar, SideSpec};
use super::creature::CreatureId;
use super::danger::{
    CountSpec, DangerRule, DangerSpec, DangerTable, OddsSpec, SpawnSpec, Spawning, SpawningSpec,
    StrayPool,
};
use super::de::OneOrMany;
use super::faction::FactionId;
use super::flow::Flow;
use super::light::LightId;
use super::monster_pool::{MonsterPoolSpec, VaultMonsters};
use super::music::Music;
use super::object::parse_stacks;
use super::room_effect::{RoomEffectId, SpecialRoom};
use super::search::{Secret, SecretSpec, secret_look};
use super::shop::ShopPlan;
use super::table::Ref;
use super::terrain::{StairsDir, TerrainDef, TerrainId};
use super::trap::{Trap, TrapEffect};
use super::unique::UNIQUE;
use super::vault::{DangerRange, Grow, VaultFields};
use super::{Content, ContentError, Cutting, Rarity, Speaker, StatusId};
use super::{
    CreatureDef, FactionDef, FaithDef, FaithId, LightPreset, ObjectDef, RoomEffectDef, ShopDef,
    TrapDef,
};
use crate::alignment::Alignment;
use crate::chest::Chest;
use crate::door::{Lock, check_lock_id};
use crate::equipment::{self, Equipment};
use crate::geom::{Dir, Pos};
use crate::grid::Grid;
use crate::ident::Ident;
use crate::item_parts::{self, ItemPart};
use crate::lang::Arg;
use crate::light::Light;
use crate::magic::{Affix, LootCell, LootGrade, Magic, Quality};
use crate::object::{Stack, add_to_pile};
use crate::temperature::Temperature;
use serde::{Deserialize, Serialize};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

/// What kind of place a level is. It decides what a step there takes and
/// whether the sun shines on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelKind {
    /// Underground or indoors.
    #[default]
    Dungeon,
    /// Under the open sky.
    Outdoor,
    /// The map of the land at large: a step is a journey across a square of the walk (the
    /// terrain's `map_step`), sight reaches as far as daylight allows, and cells that are not
    /// locations lead into outdoor local areas.
    Overworld,
}

impl LevelKind {
    /// Whether the level lies under the open sky, lit by the sun and the sky by day: outdoor levels
    /// and the overworld; never dungeons. Terrain with `roofed` is covered even here.
    pub const fn is_sky_exposed(self) -> bool {
        match self {
            LevelKind::Dungeon => false,
            LevelKind::Outdoor | LevelKind::Overworld => true,
        }
    }
}

/// A level's `danger` rule, or a vault's range of floors: any other table, read as a
/// [`DangerRange`] apart so a bad one is refused with why.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum DangerField {
    Rule(DangerSpec),
    Range(toml::Table),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelFile {
    name: String,
    /// A line said on arriving on the level (`World::arrival_lines`); default none.
    arrival: Option<String>,
    /// Light everywhere on the level, `[r, g, b, uv]`; default none.
    #[serde(default)]
    ambient: Light,
    #[serde(default)]
    kind: LevelKind,
    /// The temperature underground, in °C; default the dungeon default.
    /// Under the open sky it follows the weather, so outdoor levels have none.
    temperature: Option<i8>,
    map: String,
    /// Its floor: the plain ground every feature and door on it stands on unless its legend
    /// entry names another (`ground`); default each feature's own (`data/terrain/`).
    ground: Option<Ref<TerrainDef>>,
    #[serde(default)]
    legend: BTreeMap<String, LegendEntry>,
    #[serde(default)]
    region: Vec<RegionSpec>,
    /// Special rooms.
    #[serde(default)]
    room: Vec<RoomSpec>,
    /// A special room's effect covering the whole level; default none.
    effect: Option<Ref<RoomEffectDef>>,
    /// Objects placed by position rather than by a legend character.
    #[serde(default)]
    pile: Vec<PileSpec>,
    /// Magic and rare items placed by position, each with its affixes.
    #[serde(default)]
    item: Vec<ItemSpec>,
    /// The item level of the creatures' drops here (default 1).
    item_level: Option<u8>,
    /// Shops.
    #[serde(default)]
    shop: Vec<ShopSpec>,
    /// How dangerous it is; none: 0, nothing comes. A vault's is a
    /// range of floors instead (refused on a level).
    danger: Option<DangerField>,
    /// The creature types that live there (needed with a `danger`).
    population: Option<Vec<Ref<CreatureDef>>>,
    population_count: Option<CountSpec>,
    stray: Option<u8>,
    /// Where its strays come from; default: every type that may stray.
    stray_pool: Option<StrayPool>,
    above_danger: Option<u8>,
    deeper: Option<u8>,
    dread_one_in: Option<u16>,
    neutral: Option<u8>,
    spawn: Option<SpawnSpec>,
    /// A vault's fields ([`VaultFields`]; refused on a level).
    #[serde(default)]
    dungeons: Vec<String>,
    turns: Option<bool>,
    #[serde(default)]
    lands: Vec<super::Landscape>,
    steading: Option<super::SteadingPart>,
    ruin: Option<bool>,
    doors: Option<usize>,
    #[serde(default)]
    grow: Grow,
    /// Its place in a burial chain (`burial.rs`); default none.
    burial: Option<super::burial::BurialSpec>,
    /// A floor above the ground (docs/dev/world.md): the level its `air` cells show, at the
    /// same coordinates; default none.
    below: Option<String>,
    /// How many storeys above `below` it is; default 0, and refused without `below`.
    #[serde(default)]
    storey: u8,
    /// How strongly the ground's colours vary over the land (presentation-only), scaling every
    /// `data/ground_noise.toml` profile's lean from 1: 0 flat, 1 the default, up to 10.
    ground_noise: Option<f32>,
    /// What plays there (`content/music.rs`); default its region's on the overworld.
    music: Option<Music>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShopSpec {
    /// A kind of shop in `data/shops.toml`.
    kind: Ref<ShopDef>,
    /// The keeper's name.
    keeper: String,
    /// `[x0, y0, x1, y1]`, inclusive: the shop floor, where everything lying is for sale.
    area: [i32; 4],
    /// `[x, y]`: where the keeper stands, on the shop floor beside the way in.
    post: [i32; 2],
    /// The unique character the keeper is (`npc = "eadric"`): it speaks that npc's
    /// dialogue, not the shopkeepers'; default none.
    npc: Option<String>,
    /// The keeper's creature type, carrying `data/shops.toml`'s `[keeper]` kit (Gimmwīc's deep
    /// gnomes); default the `[keeper]`'s own.
    creature: Option<Ref<CreatureDef>>,
    /// The keeper's faction instead of its creature type's (a town's folk, `faction =
    /// "ceaptun"`); an id in `data/factions/`.
    faction: Option<Ref<FactionDef>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PileSpec {
    at: [i32; 2],
    /// Top first, e.g. `["dagger", "arrow*12"]`.
    objects: Vec<String>,
}

/// An item placed by hand: a magic or rare one, `[[item]] at = [x, y] object = "long_sword"
/// affixes = ["sharp:2", "of_the_bear"]`, each affix an id with an optional tier (default 1)
/// whose value is the top of the tier's range, or with its value, `"sharp=3"`, `"heavy=1d6"`
/// ([`magic_of`]) (a rare one has a `name`); and an item set with a
/// gem or a loose gem, `parts = [{ part = "pommel", of = "emerald", size = "small", cut = "fine"
/// }]` (a loose gem's gem is its main part, no `part`), or made of another
/// material, `parts = [{ of = "bronze" }]` (a variant: no size or cut), with affixes or
/// without; of a `quality` (`"masterwork"`) or plain. Trimmed to its capacity at load like any
/// item made ([`hand_made`]).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemSpec {
    at: [i32; 2],
    object: Ref<ObjectDef>,
    #[serde(default)]
    affixes: Vec<String>,
    /// Its gems, each in place of its base item's part of that name or besides its parts, and
    /// other materials in place of its base item's parts.
    #[serde(default)]
    parts: Vec<ItemPartSpec>,
    /// A rare item's name; with a name it is rare, without magic.
    name: Option<String>,
    /// Whether the player knows its affixes from the start (default false).
    #[serde(default)]
    identified: bool,
    /// Its item level (default: that of its highest tier).
    level: Option<u8>,
    /// How many (ammunition), default 1.
    count: Option<u32>,
    /// Its make, as the forge's grades give it (`"fine"`, `"marvellous"`, `"masterwork"`), so its
    /// capacity holds its affixes (docs/dev/items.md); none: plain.
    quality: Option<Quality>,
}

/// A gem an `[[item]]` is made with: the part it is (none: the main part, a loose gem's), the gem,
/// and its size and cut (the plain ones if not given).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ItemPartSpec {
    part: Option<Ref<super::PartDef>>,
    of: Ref<super::MaterialDef>,
    size: Option<Ref<super::GemSize>>,
    cut: Option<Ref<super::Cut>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionSpec {
    name: String,
    /// `[x0, y0, x1, y1]`, inclusive.
    area: [i32; 4],
    music: Option<Music>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomSpec {
    /// An effect id in `data/room_effects/`.
    effect: Ref<RoomEffectDef>,
    /// `[x0, y0, x1, y1]`, inclusive: the room with its walls.
    area: [i32; 4],
    /// Its side, for an effect with `sides`: an altar room's altar's (default neutral, an old
    /// altar).
    side: Option<crate::alignment::Alignment>,
    /// An altar room's: the church its altar is named for (`data/faiths/`); its side is the
    /// faith's.
    faith: Option<Ref<FaithDef>>,
    /// `[x, y]`: the wall that opens a sealed room (`sealed = "dig"`, a greater treasure room),
    /// which it needs; on its rim, beside a cell reached from the start and floor of the room.
    breach: Option<[i32; 2]>,
}

/// A named area of a level, e.g. a forest or a range of hills on the overworld.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub name: String,
    /// Corners, inclusive.
    pub min: Pos,
    pub max: Pos,
    /// What plays there, where no level in it says its own.
    pub music: Option<Music>,
}

impl Region {
    pub fn contains(&self, p: Pos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }
}

/// What a map character stands for: a terrain id, or a table.
#[derive(Clone, Debug)]
pub(super) enum LegendEntry {
    /// Just a terrain id.
    Terrain(Ref<TerrainDef>),
    /// Terrain plus something placed on it (boxed: it is much larger).
    Detailed(Box<LegendDetail>),
}

/// Read by its shape, not untagged: a bad name in either form is refused where it is written.
impl<'de> Deserialize<'de> for LegendEntry {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::{self, IntoDeserializer, MapAccess, value::MapAccessDeserializer};
        struct Entry;
        impl<'de> de::Visitor<'de> for Entry {
            type Value = LegendEntry;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a terrain id or a table")
            }
            fn visit_str<E: de::Error>(self, name: &str) -> Result<LegendEntry, E> {
                Ref::deserialize(name.into_deserializer()).map(LegendEntry::Terrain)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<LegendEntry, A::Error> {
                let detail = LegendDetail::deserialize(MapAccessDeserializer::new(map))?;
                Ok(LegendEntry::Detailed(Box::new(detail)))
            }
        }
        d.deserialize_any(Entry)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LegendDetail {
    terrain: Ref<TerrainDef>,
    /// The plain ground the feature or door on this cell stands on (`ground = "plank_floor"`);
    /// default the level's `ground`.
    ground: Option<Ref<TerrainDef>>,
    spawn: Option<Spawn>,
    creature: Option<Ref<CreatureDef>>,
    /// Faction the creature on this cell belongs to instead of its type's (`faction =
    /// "peaceful"`); an id in `data/factions/`.
    faction: Option<Ref<FactionDef>>,
    /// Where the creature on this cell stands between good and evil instead of its type's
    /// (`alignment = "good"`).
    alignment: Option<Alignment>,
    /// The unique character the creature on this cell is (`npc = "hermit"`): it says what the
    /// npc's dialogue in `data/dialogue.toml` says, not its type's.
    npc: Option<String>,
    /// Patrol route, e.g. `"E4 S2 W4 N2"`; must return to its start.
    route: Option<String>,
    /// Level id the stairs on this cell lead to.
    to: Option<String>,
    /// Light preset placed on this cell (overrides the terrain's own light, and an altar's glow).
    light: Option<Ref<LightPreset>>,
    /// The altar on this cell (`altar` or `spent_altar`; `content/altar.rs`): its side, `good`,
    /// `unaligned`, or `evil`.
    side: Option<SideSpec>,
    /// The altar on this cell is named for this church (`data/faiths/`): its side is the
    /// faith's.
    faith: Option<Ref<FaithDef>>,
    /// The altar on this cell is its church's own (only with `faith`).
    home: Option<bool>,
    /// Which way running water on this cell flows; required on terrain that `flows`
    /// and allowed nowhere else.
    flow: Option<Dir>,
    /// Flow speed in percent of the terrain's (default 100).
    flow_speed: Option<u16>,
    /// Ice on the water of this cell, in mm; only on water that freezes.
    ice: Option<u16>,
    /// Objects lying on this cell, top first, e.g. `["dagger", "arrow*12"]`.
    objects: Option<Vec<String>>,
    /// Vaults only: an item of loot rolled here when a level is generated: at least of a grade
    /// (`any`, `magic`, `rare`), or among item classes ([`LootCell`]).
    loot: Option<LootSpec>,
    /// Vaults only: a cell of a pool of monsters drawn when a level is generated
    /// (`monsters = { pool = "level", count = 20 }`, [`MonsterPoolSpec`]).
    monsters: Option<MonsterPoolSpec>,
    /// Objects the creature on this cell carries.
    carry: Option<Vec<String>>,
    /// Objects of what it carries that it wields (weapons, shields, missile weapons and
    /// missiles), by object id: `wield = "spear"` or a list.
    wield: Option<OneOrMany<String>>,
    /// Objects of what it carries that it wears (armor, rings, amulets), by object id.
    wear: Option<OneOrMany<String>>,
    /// Statuses the creature on this cell is placed with, by status id, `*N` for N degrees
    /// (`status = ["blessed", "weakened*2"]`; default one).
    status: Option<Vec<String>>,
    /// An animated household thing's body: `animated = { material =
    /// "silver" }` makes the animated candlestick on this cell of silver (else of its object's
    /// own material); it carries its body from the start, nothing drawn.
    animated: Option<AnimatedPlacement>,
    /// A trap on this cell: an id in `data/traps.toml`.
    trap: Option<Ref<TrapDef>>,
    /// Whether the player knows the trap from the start (default: hidden).
    known: Option<bool>,
    /// The way a bolt trap's bolt runs (default: along the longest clear line from it).
    dir: Option<Dir>,
    /// The chest on this cell (only on a shut chest's terrain): its band by
    /// id (`chest = "kist"`: that band's least level) or its level (`chest = 7`); default the
    /// level's `item_level`. Its `objects` are what it holds.
    chest: Option<ChestSpec>,
    /// The chest on this cell is a mimic: with `chest` (its level) on the
    /// walkable terrain it stands on, the family's member of the chest's level is placed there
    /// disguised, carrying the entry's `objects`; never locked, trapped, or with a creature.
    mimic: Option<bool>,
    /// The closed door (or shut chest) on this cell is locked (only a skeleton key opens it
    /// unless it has a `lock` id).
    locked: Option<bool>,
    /// The closed door on this cell is locked, with this lock id: keys of that id open it.
    lock: Option<String>,
    /// How hard the lock on this cell is to pick (default
    /// [`crate::door::LOCK_DIFFICULTY`]); only with `lock` or `locked = true`.
    lock_difficulty: Option<u8>,
    /// The closed door on this cell is secret: `true` (the default
    /// difficulty) or its difficulty. It looks like the wall around it until it is found.
    secret: Option<SecretSpec>,
    /// A location hidden on this cell (of the overworld or a hand-made level) until a quest
    /// reveals it: `hidden = { id, terrain, to, name, opens }`.
    /// Until then the cell is the plain terrain it shows, in every way.
    hidden: Option<HiddenSpec>,
    /// The household of the steading on this cell (`super::folk`), placed in its square.
    folk: Option<Vec<super::folk::FolkSpec>>,
    /// The name of the place on this cell (`name = "Beorggeat"`): a location's, or a landmark's;
    /// look mode names it, and a way in on this cell goes by it.
    name: Option<String>,
    /// A sentence look mode adds about the named place on this cell; only with `name`.
    note: Option<String>,
    /// What the grave on this cell says (a burial ground's fixed grave, one
    /// of the town's own dead): only on a `grave` terrain, with `[burial]`.
    epitaph: Option<String>,
    /// This cell is kept for a statue (a burial ground's; nothing is placed yet).
    statue_place: Option<bool>,
    /// This cell is the burial ground's way down: the stairs terrain it becomes once every
    /// place is filled (`burial_stairs = "stairs_down"`).
    burial_stairs: Option<Ref<TerrainDef>>,
    /// This cell is the pedestal of the first winner ever (`first = true`): a victors'
    /// pedestal at the head of a burial chain.
    first: Option<bool>,
    /// The mark of the run the seal gate or seal-stone on this cell bears (`mark = "crown"`, a
    /// `run` mark of `data/seals.toml`; `seal_run.rs`).
    mark: Option<String>,
}

/// A legend entry's chest: its level, or its band by id.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum ChestSpec {
    Level(u8),
    Band(String),
}

impl ChestSpec {
    /// The level it gives: its own, or its band's least.
    fn level(&self, content: &Content) -> Result<u8, String> {
        match self {
            ChestSpec::Level(level) => Ok(*level),
            ChestSpec::Band(id) => (content.chests().band(id))
                .map(|b| b.from)
                .ok_or_else(|| format!("`chest`: no band `{id}` in data/chests.toml")),
        }
    }
}

/// A legend entry's animated body: its material, if not its object's own.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AnimatedPlacement {
    material: Option<String>,
}

/// A legend entry's hidden location: the location's `id` (what quests' `reveals` name), the
/// `terrain` the cell becomes (stairs), the level `to` it leads, its `name`, and what the
/// player is told as a quest opens it (`opens`; default: the giver marks it on their map).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HiddenSpec {
    id: String,
    terrain: Ref<TerrainDef>,
    /// None: it leads nowhere yet (its level is not built), like stairs without a `to`.
    #[serde(default)]
    to: Option<String>,
    name: String,
    #[serde(default)]
    opens: Option<String>,
}

/// A legend's `loot`: a grade, or a grade among classes.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
enum LootSpec {
    Grade(LootGrade),
    Classes(LootCellSpec),
}

/// `loot = { pool = "jewellery", grade = "magic" }`: item class ids and class groups
/// (`data/item_classes.toml`), and the least it may be (default `any`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LootCellSpec {
    pool: OneOrMany<String>,
    #[serde(default)]
    grade: LootGrade,
}

impl LootSpec {
    fn resolve(&self, content: &Content) -> Result<LootCell, String> {
        match self {
            LootSpec::Grade(grade) => Ok((*grade).into()),
            LootSpec::Classes(spec) => LootCell::named(content, spec.pool.as_slice(), spec.grade),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Spawn {
    Player,
}

impl LegendEntry {
    fn terrain(&self) -> TerrainId {
        match self {
            LegendEntry::Terrain(t) => t.id(),
            LegendEntry::Detailed(d) => d.terrain.id(),
        }
    }

    fn detail(&self) -> Option<&LegendDetail> {
        match self {
            LegendEntry::Terrain(_) => None,
            LegendEntry::Detailed(d) => Some(&**d),
        }
    }
}

/// A creature placed by a level file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreatureSpawn {
    pub creature: CreatureId,
    /// The faction it is placed in when not its type's.
    pub faction: Option<FactionId>,
    /// Where it stands between good and evil when not where its type does.
    pub alignment: Option<Alignment>,
    /// The unique character it is (an npc id of `data/dialogue.toml`), if any.
    pub npc: Option<String>,
    pub pos: Pos,
    /// Looping patrol route; empty means the creature stays put.
    pub route: Vec<Dir>,
    /// What it carries.
    pub carry: Vec<Stack>,
    /// What of that it wears and wields.
    pub equipment: Equipment,
    /// Whether its gear is still to be rolled by its type's table:
    /// true for a creature placed without a fixed kit (`carry`, `wield`, or `wear`), until a
    /// generated level rolls it ([`crate::gear::arm`]) or the creature is placed in play.
    pub rolls_gear: bool,
    /// Whether it is placed asleep (a teeming den's sleeper: the
    /// `asleep` status).
    pub asleep: bool,
    /// The statuses it is placed with, at their degrees (`status = ["blessed", "weakened*2"]`;
    /// a test world's fixture: the `glow` hall's buffed and hexed kobolds).
    pub status: Vec<(StatusId, u16)>,
}

impl CreatureSpawn {
    /// A creature as its type is, at `pos`: awake, on no round, with nothing on it (and no gear
    /// to roll).
    pub fn bare(creature: CreatureId, pos: Pos) -> Self {
        Self {
            creature,
            faction: None,
            alignment: None,
            npc: None,
            pos,
            route: Vec::new(),
            carry: Vec::new(),
            equipment: Equipment::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        }
    }
}

/// A staircase cell and where it leads.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct StairsLink {
    pub pos: Pos,
    pub dir: StairsDir,
    /// Target level id; `None` for stairs that lead nowhere yet.
    pub to: Option<Ident>,
    /// What the place it leads to is called, when not its level's name: a legend's named
    /// place's, a revealed hidden location's (lines of data), the Pit's.
    #[serde(default)]
    pub name: Option<Arg>,
}

/// A location hidden on a cell of the overworld or a hand-made level until a quest reveals it:
/// until then the cell is the plain terrain it shows. Ground truth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenLocation {
    /// The location's id: what a quest's `reveals` names.
    pub id: String,
    /// The terrain the cell becomes when revealed: an entrance, stairs down; or, walked through
    /// (Gimmwīc's slab), what opens a passage (`mapgen/passage.rs`) and leads to no other level.
    pub terrain: TerrainId,
    /// The level it leads to; `None`: nowhere yet.
    pub to: Option<Ident>,
    /// What it is called once known.
    pub name: String,
    /// What the player is told as a quest reveals it, instead of "`<Giver>` marks `<name>` on your
    /// map." (a way that opens before their eyes: Gimmwīc's crystal portal).
    #[serde(default)]
    pub opens: Option<String>,
}

/// A named place on a cell of a hand-made level or a vault (a legend's `name`): a location, a
/// landmark, an inscribed statue. Look mode names it on a cell the player sees or remembers; it
/// is no secret. The game says its name and note by their keys ([`Self::name_arg`],
/// [`Self::note_arg`]), lines of data; the text is the data's English, which a quest's `waits`
/// names it by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// Its legend entry: `level:<id>.legend.<char>` or `vault:<id>.legend.<char>`.
    pub key: String,
    pub name: String,
    /// A sentence look mode adds about it (and the line an announced terrain's arrival says
    /// after its description, `world/fixtures/feature.rs`).
    #[serde(default)]
    pub note: Option<String>,
}

impl Place {
    /// The key of its note, a line of data.
    pub fn note_key(&self) -> String {
        format!("{}.note", self.key)
    }

    /// Its name, a lexicon word (`place:<key>`, [`super::place_word`]).
    pub fn name_arg(&self) -> Arg {
        super::place_word::of_place(self).into()
    }

    /// Its note, said by its key, if it has one.
    pub fn note_arg(&self) -> Option<Arg> {
        self.note.as_ref().map(|_| Arg::said(self.note_key()))
    }
}

/// A parsed, validated level ready to instantiate: from a level file, or generated (see
/// [`crate::mapgen`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelTemplate {
    pub id: String,
    pub name: String,
    /// A message said when the player arrives on the level (hand-made levels only).
    pub arrival: Option<String>,
    /// Light everywhere on the level.
    pub ambient: Light,
    pub kind: LevelKind,
    pub terrain: Grid<TerrainId>,
    /// The ground under features and doors, by position, where a legend names it or a
    /// generator laid one on other ground than `floor` (`crate::ground`).
    pub ground: BTreeMap<Pos, TerrainId>,
    /// Its floor, the ground of every other feature and door on it: a level file's `ground`,
    /// a generated level's palette floor; `None`: each feature's own default.
    pub floor: Option<TerrainId>,
    pub player_start: Option<Pos>,
    pub creatures: Vec<CreatureSpawn>,
    pub stairs: Vec<StairsLink>,
    /// Lights placed by the legend, by position.
    pub lights: BTreeMap<Pos, LightId>,
    /// Altars, by position (`content/altar.rs`): placed by the legend or an altar room, or a
    /// generator's; only on the altar terrain or a spent one.
    pub altars: BTreeMap<Pos, Altar>,
    /// Flow of every running-water cell, by position: how it is drawn, and on a placed level's
    /// edge which way its watercourse runs (`world_data.rs`, `Watercourse`).
    pub flow: BTreeMap<Pos, Flow>,
    /// Piles of objects, by position, each top first; only on walkable terrain.
    pub objects: BTreeMap<Pos, Vec<Stack>>,
    /// Traps, by position; only on walkable terrain that is not stairs.
    pub traps: BTreeMap<Pos, Trap>,
    /// Locks, by position: only on closed doors and shut chests.
    pub locks: BTreeMap<Pos, Lock>,
    /// Chests, by position: one on every chest terrain cell, its level and
    /// what it holds.
    pub chests: BTreeMap<Pos, Chest>,
    /// Statues of the stoned, by position: one on every statue terrain cell
    /// the generator laid as a leaving (`mapgen/leavings.rs`); none in a level file.
    pub statues: BTreeMap<Pos, crate::statue::Statue>,
    /// Secret doors, by position: the terrain there is the wall each
    /// looks like until it is found.
    pub secrets: BTreeMap<Pos, Secret>,
    /// Hidden locations, by position (the overworld only): the
    /// terrain there is the plain terrain each shows until a quest reveals it.
    pub hidden: BTreeMap<Pos, HiddenLocation>,
    /// Named places, by position (a legend's `name`); a way in on such a cell goes by its name.
    /// A generated level's are its vaults', stamped with them (`mapgen/vault.rs`).
    pub places: BTreeMap<Pos, Place>,
    /// The overworld only: each steading's household (a legend's `folk`), by its cell, placed
    /// in its square when that is made (`mapgen/local/steading.rs`).
    pub folk: BTreeMap<Pos, Vec<super::Folk>>,
    /// Named areas, first match wins.
    pub regions: Vec<Region>,
    /// Special rooms, none overlapping another.
    pub rooms: Vec<SpecialRoom>,
    /// The effect covering the whole level, if one does.
    pub pervading: Option<RoomEffectId>,
    /// Shops, none overlapping another; each keeper is among `creatures`, at
    /// the shop's post.
    pub shops: Vec<ShopPlan>,
    /// The item level of loot here: a hand-made level's `item_level`
    /// (default 1), a branch level's danger (`Content::item_level`).
    pub item_level: u8,
    /// Vaults: cells where loot is rolled when they are stamped into a generated level, each
    /// with what it may be. Empty on levels.
    pub loot: Vec<(Pos, LootCell)>,
    /// Vaults: the monster pools its legend names, each with its cells; a generated level: its
    /// vaults' until they are drawn (`mapgen/population.rs`). Empty on levels.
    pub monsters: Vec<VaultMonsters>,
    /// A generated level: the cells of the creatures the spawner's cap does not count (those of
    /// its vaults' monster pools, `world/creatures/spawn.rs`).
    pub outside_cap: BTreeSet<Pos>,
    /// The temperature underground; `None`: the dungeon default (or,
    /// under the open sky, the weather's).
    pub temperature: Option<Temperature>,
    /// Ice on water, by position, in µm; only on water that freezes.
    pub ice: BTreeMap<Pos, u32>,
    /// A hand-made level's danger and what lives there; `None`:
    /// danger 0, nothing comes. A generated level's is its branch's
    /// ([`Content::spawning`]).
    pub spawning: Option<(DangerRule, Spawning)>,
    /// A hand-made level's burial ground (`burial.rs`); `None`: none.
    pub burial: Option<super::burial::Burial>,
    /// A floor above the ground (docs/dev/world.md): the level its `air` cells show at the
    /// same coordinates, a hand-made outdoor level of its size and campaign
    /// (`Content::validate`); `None`: the air shows nothing.
    pub below: Option<String>,
    /// How many storeys above `below` it stands (the blur's strength); 0 without a `below`.
    pub storey: u8,
    /// How strongly the ground's colours vary over it, in hundredths (100: the profiles as
    /// written): presentation only, no rule reads it.
    pub ground_noise_pct: u16,
    /// What plays there, for the client.
    pub music: Option<Music>,
    /// Its seal gates and seal-stones (`world/fixtures/seal.rs`): a generated floor's planned
    /// (`mapgen/seals.rs`) and its vaults', a level file's or a vault file's of the run, by their
    /// legends' `mark` (`seal_run.rs`).
    pub seals: super::Seals,
    /// Whether everyone here holds the teleport anchor (a branch plan's `no_teleport`,
    /// `world/magic/teleport.rs`); `false` in a level file.
    pub no_teleport: bool,
}

/// Whether a key that opens `lock` lies in a pile, or is carried by a creature placed, on a cell
/// `within` accepts, or by a monster pool's draw when `within` accepts every cell it marks: a
/// level's, or a generator's canvas's before it is one (`mapgen/treasury.rs`).
pub(crate) fn has_key_for(
    content: &Content,
    lock: &Lock,
    (objects, monsters, creatures): (
        &BTreeMap<Pos, Vec<Stack>>,
        &[VaultMonsters],
        &[CreatureSpawn],
    ),
    within: impl Fn(Pos) -> bool,
) -> bool {
    let fits = |s: &Stack| (content.object(s.object).key.as_ref()).is_some_and(|k| k.opens(lock));
    let lying = (objects.iter()).any(|(p, pile)| within(*p) && pile.iter().any(fits));
    // A monster pool's draw carries it on one of the cells the pool marks.
    let pooled =
        (monsters.iter()).any(|m| m.carry.iter().any(fits) && m.cells.iter().all(|p| within(*p)));
    lying || pooled || (creatures.iter()).any(|c| within(c.pos) && c.carry.iter().any(fits))
}

super::table::record!(LevelTemplate = "level");

/// A `ground_noise` key in hundredths: 100 when absent, refused outside 0 to 10.
pub(super) fn ground_noise_pct(key: Option<f32>) -> Result<u16, String> {
    match key {
        None => Ok(100),
        Some(v) if (0.0..=10.0).contains(&v) => Ok((v * 100.0).round() as u16),
        Some(_) => Err("`ground_noise` must be between 0 and 10".into()),
    }
}

impl LevelTemplate {
    /// The cell of its stairs `dir` to level `to`, a burial ground's way down with them.
    pub(crate) fn way(&self, dir: StairsDir, to: &str) -> Option<Pos> {
        let opened = self.burial.as_ref().and_then(super::Burial::opened);
        (self.stairs.iter().chain(&opened))
            .find(|s| s.dir == dir && s.to.as_deref() == Some(to))
            .map(|s| s.pos)
    }

    /// A level `id` of `kind` that is `terrain` and nothing else: no creatures, things, or start.
    pub(crate) fn bare(
        content: &Content,
        id: &str,
        kind: LevelKind,
        terrain: Grid<TerrainId>,
    ) -> Self {
        Self {
            id: id.to_string(),
            name: String::new(),
            arrival: None,
            ambient: crate::light::Light::DARK,
            kind,
            terrain,
            ground: Default::default(),
            floor: None,
            player_start: None,
            creatures: Vec::new(),
            stairs: Vec::new(),
            lights: Default::default(),
            altars: Default::default(),
            flow: Default::default(),
            objects: Default::default(),
            traps: Default::default(),
            locks: Default::default(),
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
            item_level: content.item_level(id, 0),
            loot: Vec::new(),
            monsters: Vec::new(),
            outside_cap: Default::default(),
            // Under the open sky the weather's; underground the fixed default.
            temperature: None,
            ice: Default::default(),
            spawning: None,
            burial: None,
            below: None,
            storey: 0,
            ground_noise_pct: 100,
            music: None,
            seals: Default::default(),
            no_teleport: false,
        }
    }

    /// Whether a key that opens `lock` is held within `within` ([`has_key_for`]).
    pub fn has_key_for(
        &self,
        content: &Content,
        lock: &Lock,
        within: impl Fn(Pos) -> bool,
    ) -> bool {
        let holders = (&self.objects, &self.monsters[..], &self.creatures[..]);
        has_key_for(content, lock, holders, within)
    }

    /// The first region containing `p`.
    pub fn region(&self, p: Pos) -> Option<&Region> {
        self.regions.iter().find(|r| r.contains(p))
    }

    /// Its name.
    pub fn region_at(&self, p: Pos) -> Option<&str> {
        Some(&self.region(p)?.name)
    }
}

/// Parses a single-character legend key.
pub(super) fn legend_char(file: &str, key: &str) -> Result<char, ContentError> {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Ok(c),
        _ => Err(ContentError::new(
            file,
            format!("legend key `{key}` must be exactly one character"),
        )),
    }
}

/// Parses level or vault `id` (`kind`: `level`, `vault`; what its named places are keyed by,
/// [`Place::key`]) from `file`, with the vault's own fields; its strips ([`Grow`]) stand `times`
/// over, `[across, down]`.
pub(super) fn parse_level(
    file: &str,
    kind: &str,
    id: &str,
    text: &str,
    content: &Content,
    default_legend: &BTreeMap<char, LegendEntry>,
    times: [usize; 2],
) -> Result<(LevelTemplate, VaultFields), ContentError> {
    let err = |msg: String| ContentError::new(file, msg);
    let parsed: LevelFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let (danger, range) = match parsed.danger {
        Some(DangerField::Rule(rule)) => (Some(rule), None),
        Some(DangerField::Range(table)) => {
            let message = |e: toml::de::Error| err(format!("`danger`: {}", e.message()));
            // A rule's keys alone: a bad rule, refused with the rule's error, not a range's.
            let rule =
                (table.keys()).all(|k| ["base", "per_depth", "player"].contains(&k.as_str()));
            let value = toml::Value::Table(table);
            if rule && let Err(e) = DangerTable::deserialize(value.clone()) {
                return Err(message(e));
            }
            let range = DangerRange::deserialize(value).map_err(message)?;
            (None, Some(range).filter(DangerRange::is_given))
        }
        None => (None, None),
    };
    let vault = VaultFields {
        dungeons: parsed.dungeons,
        lands: parsed.lands,
        steading: parsed.steading,
        ruin: parsed.ruin,
        turns: parsed.turns,
        doors: parsed.doors,
        grow: parsed.grow,
        danger: range,
    };

    let mut legend = default_legend.clone();
    for (key, entry) in parsed.legend {
        legend.insert(legend_char(file, &key)?, entry);
    }

    let mut rows: Vec<Vec<char>> = parsed.map.lines().map(|l| l.chars().collect()).collect();
    while rows
        .last()
        .is_some_and(|r| r.iter().all(|c| c.is_whitespace()))
    {
        rows.pop();
    }
    if parsed.grow != Grow::default() {
        if !(parsed.pile.is_empty() && parsed.item.is_empty() && parsed.region.is_empty()) {
            return Err(err(
                "`grow`: a room that grows places everything by its legend".into(),
            ));
        }
        rows = parsed.grow.drawn(rows, times).map_err(err)?;
    }
    let height = rows.len() as i32;
    let width = rows.iter().map(Vec::len).max().unwrap_or(0) as i32;
    if width == 0 || height == 0 {
        return Err(err("map is empty".into()));
    }

    let plain_ground = |what: &str, ground: Ref<TerrainDef>| -> Result<TerrainId, ContentError> {
        let def = content.terrain(ground.id());
        (def.is_ground().then_some(ground.id())).ok_or_else(|| {
            err(format!(
                "{what}: `ground` names no plain ground: `{}`",
                def.id
            ))
        })
    };
    let floor = (parsed.ground)
        .map(|name| plain_ground("the level", name))
        .transpose()?;
    let mut cells = Vec::with_capacity((width * height) as usize);
    let mut ground = BTreeMap::new();
    let mut player_start = None;
    let mut creatures = Vec::new();
    let mut stairs = Vec::new();
    let mut lights = BTreeMap::new();
    let mut altars: BTreeMap<Pos, Altar> = BTreeMap::new();
    let mut flow = BTreeMap::new();
    let mut ice = BTreeMap::new();
    let mut objects: BTreeMap<Pos, Vec<Stack>> = BTreeMap::new();
    let mut traps = BTreeMap::new();
    let mut loot = Vec::new();
    let mut monsters: BTreeMap<char, VaultMonsters> = BTreeMap::new();
    let mut locks = BTreeMap::new();
    // Chests: the level a legend gives each, and what each holds.
    let mut chest_levels: BTreeMap<Pos, u8> = BTreeMap::new();
    let mut chest_holds: BTreeMap<Pos, Vec<Stack>> = BTreeMap::new();
    let mut secret_doors: Vec<(Pos, TerrainId, u8)> = Vec::new();
    let mut hidden = BTreeMap::new();
    let mut places = BTreeMap::new();
    let mut folk = BTreeMap::new();
    let mut marks = super::burial::Marks::default();
    // The seal gates and stones placed, with their marks (`seal_run.rs`).
    let mut sealed: Vec<(Pos, String)> = Vec::new();

    for (y, row) in rows.iter().enumerate() {
        for x in 0..width as usize {
            let pos = Pos::new(x as i32, y as i32);
            let ch = row.get(x).copied().unwrap_or(' ');
            let entry = legend
                .get(&ch)
                .ok_or_else(|| err(format!("character `{ch}` at {pos} is not in the legend")))?;
            let terrain = entry.terrain();
            let named = &content.terrain(terrain).id;
            cells.push(terrain);

            let detail = entry.detail();
            if let Some(name) = detail.and_then(|d| d.ground) {
                if !content.terrain(terrain).stands_on_ground() {
                    return Err(err(format!(
                        "legend `{ch}` has `ground` but terrain `{named}` is no feature or door"
                    )));
                }
                ground.insert(pos, plain_ground(&format!("legend `{ch}`"), name)?);
            }
            let mark = detail.and_then(|d| d.mark.as_deref());
            if let Some(mark) = super::seal_run::legend_mark(content, terrain, mark)
                .map_err(|m| err(format!("legend `{ch}`: {m}")))?
            {
                sealed.push((pos, mark));
            }
            if let Some(f) = parse_flow(ch, entry, content.terrain(terrain), pos).map_err(err)? {
                flow.insert(pos, f);
            }
            if let Some(um) = parse_ice(ch, entry, content.terrain(terrain)).map_err(err)? {
                ice.insert(pos, um);
            }
            // Its key is made only for a named place.
            let key = || format!("{kind}:{id}.legend.{ch}");
            let place = detail
                .and_then(|d| parse_place(key, d).transpose())
                .transpose()
                .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
            if let Some(dir) = content.terrain(terrain).stairs {
                stairs.push(StairsLink {
                    pos,
                    dir,
                    to: detail.and_then(|d| d.to.as_deref()).map(Ident::new),
                    name: place.as_ref().map(Place::name_arg),
                });
            } else if detail.is_some_and(|d| d.to.is_some()) {
                return Err(err(format!(
                    "legend `{ch}` has `to` but terrain `{named}` is not stairs"
                )));
            }
            let Some(detail) = detail else { continue };
            if let Some(altar) = parse_altar(detail, terrain, content)
                .map_err(|m| err(format!("legend `{ch}`: {m}")))?
            {
                altars.insert(pos, altar);
            }
            if let Some(place) = place {
                places.insert(pos, place);
            }
            if let Some(specs) = &detail.folk {
                let household = super::folk::parse(content, content.terrain(terrain), specs)
                    .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
                folk.insert(pos, household);
            }
            if let Some(words) = &detail.epitaph {
                marks.epitaphs.insert(pos, (ch, words.clone()));
            }
            if detail.statue_place == Some(true) {
                marks.statue_places.push(pos);
            }
            if detail.first == Some(true) {
                marks.first.push(pos);
            }
            if let Some(stairs) = detail.burial_stairs {
                marks.stairs.push((pos, stairs.id()));
            }
            if let Some(spec) = &detail.hidden {
                let location = parse_hidden(spec, terrain, content)
                    .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
                if hidden
                    .values()
                    .any(|h: &HiddenLocation| h.id == location.id)
                {
                    return Err(err(format!(
                        "legend `{ch}`: hidden location `{}` is placed twice",
                        location.id
                    )));
                }
                hidden.insert(pos, location);
            }
            if let Some(lock) =
                parse_lock(detail).map_err(|m| err(format!("legend `{ch}`: {m}")))?
            {
                let def = content.terrain(terrain);
                if !def.is_closed_door() && !def.is_shut_chest() {
                    return Err(err(format!(
                        "legend `{ch}` locks terrain `{named}`, which is no closed door or shut \
                         chest"
                    )));
                }
                locks.insert(pos, lock);
            }
            let mimic = detail.mimic == Some(true);
            if mimic {
                let at = parse_mimic(detail, terrain, content)
                    .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
                let pack = match &detail.objects {
                    Some(specs) => parse_stacks(specs, content)
                        .map_err(|m| err(format!("legend `{ch}`: objects: {m}")))?,
                    None => Vec::new(),
                };
                creatures.push(CreatureSpawn {
                    creature: at,
                    faction: None,
                    alignment: None,
                    npc: None,
                    pos,
                    route: Vec::new(),
                    carry: pack,
                    equipment: Equipment::default(),
                    rolls_gear: false,
                    asleep: false,
                    status: Vec::new(),
                });
            }
            if let Some(spec) = detail.chest.as_ref().filter(|_| !mimic) {
                if !content.terrain(terrain).is_shut_chest() {
                    return Err(err(format!(
                        "legend `{ch}` places a chest on terrain `{named}`, which is no shut chest"
                    )));
                }
                let level = spec
                    .level(content)
                    .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
                chest_levels.insert(pos, level);
            }
            if let Some(difficulty) = detail.secret.and_then(|s| s.difficulty(content.search())) {
                if !content.terrain(terrain).is_closed_door() || locks.contains_key(&pos) {
                    return Err(err(format!(
                        "legend `{ch}` makes terrain `{named}` secret: only an unlocked closed \
                         door can be"
                    )));
                }
                secret_doors.push((pos, terrain, difficulty));
            }
            if let Some(light) = detail.light {
                lights.insert(pos, light.id());
            }
            if let Some(Spawn::Player) = detail.spawn
                && player_start.replace(pos).is_some()
            {
                return Err(err("more than one player start".into()));
            }
            if let Some(specs) = detail.objects.as_ref().filter(|_| !mimic) {
                let pile = parse_stacks(specs, content)
                    .map_err(|m| err(format!("legend `{ch}`: objects: {m}")))?;
                // A shut chest holds them.
                let into = match content.terrain(terrain).is_shut_chest() {
                    true => &mut chest_holds,
                    false => &mut objects,
                };
                if !pile.is_empty() {
                    into.insert(pos, pile);
                }
            }
            if let Some(trap) = parse_trap(detail, terrain, content)
                .map_err(|m| err(format!("legend `{ch}`: {m}")))?
            {
                traps.insert(pos, trap);
            }
            if let Some(spec) = &detail.loot {
                let cell = spec
                    .resolve(content)
                    .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
                loot.push((pos, cell));
            }
            if let Some(spec) = &detail.monsters {
                if detail.creature.is_some() || detail.trap.is_some() {
                    return Err(err(format!(
                        "legend `{ch}`: a cell of `monsters` holds no `creature` or `trap` too"
                    )));
                }
                let group = match monsters.entry(ch) {
                    Entry::Occupied(known) => known.into_mut(),
                    Entry::Vacant(new) => new.insert(
                        pool_cell(detail, spec, content)
                            .map_err(|m| err(format!("legend `{ch}`: {m}")))?,
                    ),
                };
                group.cells.push(pos);
            }
            if let Some(creature) = detail.creature {
                let id = creature.id();
                let faction = detail.faction.map(Ref::id);
                let route = match &detail.route {
                    Some(r) => parse_route(r).map_err(|m| err(format!("legend `{ch}`: {m}")))?,
                    None => Vec::new(),
                };
                if let Some(npc) = &detail.npc
                    && !speaks(content, npc)
                {
                    return Err(err(format!(
                        "legend `{ch}`: npc `{npc}` has no dialogue in data/dialogue.toml"
                    )));
                }
                let mut carry = match &detail.carry {
                    Some(specs) => parse_stacks(specs, content)
                        .map_err(|m| err(format!("legend `{ch}`: carry: {m}")))?,
                    None => Vec::new(),
                };
                let equipment = equip(detail, &carry, content)
                    .map_err(|m| err(format!("legend `{ch}`: {m}")))?;
                if let Some(placed) = &detail.animated {
                    let body = animated_body(placed, id, content)
                        .map_err(|m| err(format!("legend `{ch}`: animated: {m}")))?;
                    carry.push(body);
                }
                let fixed = detail.carry.is_some()
                    || detail.wield.is_some()
                    || detail.wear.is_some()
                    || detail.animated.is_some();
                let status = match &detail.status {
                    Some(specs) => parse_statuses(specs, content)
                        .map_err(|m| err(format!("legend `{ch}`: status: {m}")))?,
                    None => Vec::new(),
                };
                creatures.push(CreatureSpawn {
                    creature: id,
                    faction,
                    alignment: detail.alignment,
                    npc: detail.npc.clone(),
                    pos,
                    route,
                    carry,
                    equipment,
                    rolls_gear: !fixed,
                    asleep: false,
                    status,
                });
            } else if detail.monsters.is_some() {
                if detail.animated.is_some()
                    || detail.faction.is_some()
                    || detail.alignment.is_some()
                    || detail.npc.is_some()
                    || detail.wield.is_some()
                    || detail.wear.is_some()
                {
                    return Err(err(format!(
                        "legend `{ch}`: a cell of `monsters` may have a status, carry, or route, \
                         not a faction, alignment, npc, animated, wield, or wear"
                    )));
                }
            } else if detail.route.is_some()
                || detail.animated.is_some()
                || detail.faction.is_some()
                || detail.alignment.is_some()
                || detail.npc.is_some()
                || detail.carry.is_some()
                || detail.wield.is_some()
                || detail.wear.is_some()
                || detail.status.is_some()
            {
                return Err(err(format!(
                    "legend `{ch}` has a faction, alignment, npc, route, animated, carry, wield, \
                     wear, or status but no creature"
                )));
            }
        }
    }

    let monsters: Vec<VaultMonsters> = (monsters.into_values())
        .map(VaultMonsters::counted)
        .collect();

    let mut regions = Vec::with_capacity(parsed.region.len());
    for spec in parsed.region {
        let [x0, y0, x1, y1] = spec.area;
        if !(0 <= x0 && x0 <= x1 && x1 < width && 0 <= y0 && y0 <= y1 && y1 < height) {
            return Err(err(format!(
                "region `{}` area {:?} is not a rectangle inside the {width}x{height} map",
                spec.name, spec.area
            )));
        }
        regions.push(Region {
            name: spec.name,
            min: Pos::new(x0, y0),
            max: Pos::new(x1, y1),
            music: spec.music,
        });
    }

    let mut rooms: Vec<SpecialRoom> = Vec::with_capacity(parsed.room.len());
    for spec in parsed.room {
        let effect = spec.effect.id();
        let [x0, y0, x1, y1] = spec.area;
        let mut room = SpecialRoom::rect(effect, Pos::new(x0, y0), Pos::new(x1, y1));
        let def = content.room_effect(effect);
        let name = &def.id;
        // An altar room's side is its altar's record's, not the room's.
        let altar_room = def.feature.is_some() && def.feature == content.altars().terrain;
        match (spec.side, def.sides.is_some()) {
            (Some(_), false) => {
                return Err(err(format!(
                    "room `{name}` has a `side`, but its effect has no `sides`"
                )));
            }
            (_, true) if altar_room => {}
            (side, true) => room.side = Some(side.unwrap_or_default()),
            (None, false) => {}
        }
        let room_altar = match (spec.faith, altar_room) {
            (Some(_), false) => {
                return Err(err(format!(
                    "room `{name}` has a `faith`, but it is no altar room"
                )));
            }
            (faith, true) => Some(
                room_altar(content, faith.map(Ref::id), spec.side)
                    .map_err(|m| err(format!("room `{name}`: {m}")))?,
            ),
            (None, false) => None,
        };
        match (spec.breach, def.sealed.is_some()) {
            (Some(_), false) => {
                return Err(err(format!(
                    "room `{name}` has a `breach`, but its effect is not `sealed`"
                )));
            }
            (None, true) => {
                return Err(err(format!(
                    "room `{name}` is sealed: it needs a `breach`, the wall that opens it"
                )));
            }
            (breach, _) => room.breach = breach.map(|[x, y]| Pos::new(x, y)),
        }
        if !room.is_valid_within(width, height) {
            return Err(err(format!(
                "room `{name}` area {:?} is not a rectangle inside the {width}x{height} map",
                spec.area
            )));
        }
        if rooms.iter().any(|r| r.overlaps(&room)) {
            return Err(err(format!(
                "room `{name}` area {:?} overlaps another room",
                spec.area
            )));
        }
        // Its feature, drawn by the level, shows its side by a light of its own; an altar
        // room's altars take its side (a cell the legend gave one keeps the legend's).
        let light = room.side.and_then(|side| def.side_light(side));
        if let Some(feature) = def.feature {
            for p in room.cells() {
                let i = usize::try_from(p.y * width + p.x).unwrap_or(usize::MAX);
                if cells.get(i) != Some(&feature) {
                    continue;
                }
                if let Some(light) = light {
                    lights.entry(p).or_insert(light);
                }
                if let Some(altar) = room_altar {
                    altars.entry(p).or_insert(altar);
                }
            }
        }
        rooms.push(room);
    }
    // Every altar glows as its kind, or its church, unless the legend lit it otherwise; a spent
    // one gives no light.
    for (&p, altar) in &altars {
        let i = usize::try_from(p.y * width + p.x).unwrap_or(usize::MAX);
        let lit = cells
            .get(i)
            .is_some_and(|&t| Some(t) == content.altars().terrain);
        if let Some(glow) = content.altar_glow(altar).filter(|_| lit) {
            lights.entry(p).or_insert(glow);
        }
    }

    let pervading = match &parsed.effect {
        Some(_) if parsed.kind == LevelKind::Overworld => {
            return Err(err("the overworld has no `effect`".into()));
        }
        Some(effect) => {
            let def = content.room_effect(effect.id());
            if !def.can_pervade() {
                return Err(err(format!(
                    "effect `{}` cannot cover a whole level: it needs a `pervade` line, and none \
                     that creatures shun or that lays something in one room can",
                    def.id
                )));
            }
            Some(effect.id())
        }
        None => None,
    };

    let mut terrain = Grid::from_vec(width, height, cells);
    let secrets = hide_secret_doors(&mut terrain, &secret_doors, content).map_err(err)?;
    for spec in parsed.pile {
        let at = Pos::new(spec.at[0], spec.at[1]);
        if !terrain.in_bounds(at) {
            return Err(err(format!(
                "pile at {at} is outside the {width}x{height} map"
            )));
        }
        let stacks =
            parse_stacks(&spec.objects, content).map_err(|m| err(format!("pile at {at}: {m}")))?;
        add_to_pile(objects.entry(at).or_default(), &stacks, content);
    }
    for spec in &parsed.item {
        let at = Pos::new(spec.at[0], spec.at[1]);
        if !terrain.in_bounds(at) {
            return Err(err(format!(
                "item at {at} is outside the {width}x{height} map"
            )));
        }
        let stack = parse_item(spec, content).map_err(|m| err(format!("item at {at}: {m}")))?;
        add_to_pile(objects.entry(at).or_default(), &[stack], content);
    }
    let item_level = parsed.item_level.unwrap_or(1);
    // A chest on every chest cell, of the level its legend gives, else the level's own.
    let chests: BTreeMap<Pos, Chest> = (terrain.iter())
        .filter(|(_, t)| content.terrain(**t).chest.is_some())
        .map(|(p, _)| {
            let level = chest_levels.get(&p).copied().unwrap_or(item_level);
            let holds = chest_holds.remove(&p).unwrap_or_default();
            (p, Chest { level, holds })
        })
        .collect();
    let shops =
        parse_shops(parsed.shop, &terrain, player_start, &mut creatures, content).map_err(err)?;

    let temperature = match parsed.temperature {
        Some(_) if parsed.kind.is_sky_exposed() => {
            return Err(err(
                "only levels under no sky have a `temperature`: under the open sky it follows \
                 the weather"
                    .into(),
            ));
        }
        c => c.map(|c| Temperature::degrees(c.into())),
    };
    let spawning = SpawningSpec {
        danger,
        population: parsed.population,
        population_count: parsed.population_count,
        odds: OddsSpec {
            stray: parsed.stray,
            above_danger: parsed.above_danger,
            deeper: parsed.deeper,
            dread_one_in: parsed.dread_one_in,
            neutral: parsed.neutral,
        },
        stray_pool: parsed.stray_pool,
        spawn: parsed.spawn,
    }
    .resolve(false, &[], content.draw_odds)
    .map_err(err)?;
    if spawning.is_some() && parsed.kind == LevelKind::Overworld {
        return Err(err("the overworld has no `danger`".into()));
    }
    let burial = super::burial::resolve(parsed.burial, marks, &terrain, content).map_err(err)?;
    if parsed.storey > 0 && parsed.below.is_none() {
        return Err(err(
            "`storey` counts the floors above the level `below`: it needs a `below`".into(),
        ));
    }
    if parsed.below.as_deref() == Some(id) {
        return Err(err("`below` names the level itself".into()));
    }
    let ground_noise_pct = ground_noise_pct(parsed.ground_noise).map_err(err)?;
    // A feature its legend names no ground for stands on the ground beside it.
    crate::ground::beside(content, &terrain, &mut ground, floor);
    let mut template = LevelTemplate {
        id: id.to_string(),
        name: parsed.name,
        arrival: parsed.arrival,
        ambient: parsed.ambient,
        kind: parsed.kind,
        terrain,
        ground,
        floor,
        player_start,
        creatures,
        stairs,
        lights,
        altars,
        flow,
        objects,
        traps,
        locks,
        chests,
        statues: BTreeMap::new(),
        secrets,
        hidden,
        places,
        folk,
        regions,
        rooms,
        pervading,
        shops,
        item_level,
        loot,
        monsters,
        outside_cap: Default::default(),
        temperature,
        ice,
        spawning,
        burial,
        below: parsed.below,
        storey: parsed.storey,
        ground_noise_pct,
        music: parsed.music,
        seals: Default::default(),
        no_teleport: false,
    };
    template.seals =
        super::seal_run::place(&template, content, kind == "vault", &sealed).map_err(err)?;
    if kind != "vault" {
        check_ways_out(&template, content).map_err(err)?;
    }
    for spawn in &template.creatures {
        validate_route(&template, content, spawn).map_err(err)?;
    }
    for group in &template.monsters {
        for &cell in &group.cells {
            validate_walk(&template, content, cell, &group.route).map_err(err)?;
        }
    }
    if template.kind == LevelKind::Overworld {
        let untimed = template.terrain.cells().iter().find(|t| {
            let def = content.terrain(**t);
            def.walkable && def.walk_percent.is_none()
        });
        if let Some(t) = untimed {
            return Err(err(format!(
                "overworld terrain `{}` is walkable but has no walk_percent",
                content.terrain(*t).id
            )));
        }
    }
    Ok((template, vault))
}

/// Every way out of a hand-made level is reached on foot from where it is entered, its first `<`,
/// else its start, else its first staircase (spec 01: while the character lives, the
/// victory stays reachable): its stairs, its start, its burial ground's way down, and a cell
/// beside each hidden location (one may show as ground no one walks on until a quest reveals it).
/// Reached through the level's ways (`mapgen::connect::Ways`).
fn check_ways_out(template: &LevelTemplate, content: &Content) -> Result<(), String> {
    let up = (template.stairs.iter()).find(|s| s.dir == StairsDir::Up);
    let first = template.stairs.first();
    let Some(from) = (up.map(|s| s.pos).or(template.player_start)).or(first.map(|s| s.pos)) else {
        return Ok(());
    };
    let reached = template.ways(content).walked(from);
    let at = |p: Pos| reached.get(p) == Some(&true);
    let burial = (template.burial.as_ref()).and_then(|b| b.stairs.as_ref().map(|s| s.pos));
    let mut needed = (template.stairs.iter().map(|s| s.pos))
        .chain(template.player_start)
        .chain(burial);
    let cut = needed.find(|p| !at(*p)).or_else(|| {
        (template.hidden.keys().copied())
            .find(|p| !at(*p) && !Dir::ALL.iter().any(|d| at(p.step(*d))))
    });
    match cut {
        Some(p) => Err(format!("{p} is a way out not reached from {from}")),
        None => Ok(()),
    }
}

/// A legend entry's altar (`side`, `faith`, `home`), if it gives one: only on the altar
/// terrain or a spent one, of the side of the faith it names, and `home` only with a faith.
fn parse_altar(
    detail: &LegendDetail,
    terrain: TerrainId,
    content: &Content,
) -> Result<Option<Altar>, String> {
    if detail.side.is_none() && detail.faith.is_none() && detail.home.is_none() {
        return Ok(None);
    }
    if !content.altars().holds(terrain) {
        return Err("`side`, `faith`, and `home` are an altar's (`altar`, `spent_altar`)".into());
    }
    let mut altar = room_altar(
        content,
        detail.faith.map(Ref::id),
        detail.side.map(SideSpec::side),
    )?;
    altar.home = detail.home.unwrap_or(false);
    if altar.home && altar.faith.is_none() {
        return Err("`home` needs a `faith`".into());
    }
    Ok(Some(altar))
}

/// The altar of `faith` (an id) and of `side`: a faith's side is the altar's (a faith of no
/// side's is unaligned, a crude altar), and a `side` given beside it must be the same; with
/// neither, or `side = "unaligned"` alone, an old altar. A hallowed or unhallowed altar names its
/// faith (every living altar but an old one is a faith's).
fn room_altar(
    content: &Content,
    faith: Option<FaithId>,
    side: Option<Alignment>,
) -> Result<Altar, String> {
    let Some(id) = faith else {
        return match side.unwrap_or_default() {
            Alignment::Neutral => Ok(Altar::of(Alignment::Neutral)),
            _ if content.faiths().is_empty() => Ok(Altar::of(side.unwrap_or_default())),
            _ => Err("a hallowed or unhallowed altar names its `faith`".into()),
        };
    };
    let altar = content.faith_altar(id);
    if side.is_some_and(|s| s != altar.side) {
        let name = &content.faith(id).id;
        return Err(format!("faith `{name}` is not of the `side` given"));
    }
    Ok(altar)
}

/// A legend entry's named place (`name`, and `note` with it), if it has one; `key` is the
/// entry's ([`Place::key`]).
fn parse_place(
    key: impl FnOnce() -> String,
    detail: &LegendDetail,
) -> Result<Option<Place>, String> {
    let Some(name) = &detail.name else {
        return match detail.note {
            Some(_) => Err("a `note` needs a `name`".into()),
            None => Ok(None),
        };
    };
    Ok(Some(Place {
        key: key(),
        name: name.clone(),
        note: detail.note.clone(),
    }))
}

/// A legend entry's hidden location on a cell of `terrain`: on the overworld or a hand-made level
/// (never a vault: `Vault::new`), on a walkable cell that is no location already, or in a wall that
/// breaks (Gimmwīc's slab). Where it leads is checked with the other stairs' targets.
fn parse_hidden(
    spec: &HiddenSpec,
    terrain: TerrainId,
    content: &Content,
) -> Result<HiddenLocation, String> {
    let shown = content.terrain(terrain);
    if !(shown.walkable || shown.breaks.is_some()) || shown.stairs.is_some() {
        return Err(format!(
            "hidden location `{}` lies on terrain `{}`: only on walkable terrain that is no \
             location already, or in a wall that breaks",
            spec.id, shown.id
        ));
    }
    parse_hidden_way(spec, content, !shown.walkable)
}

/// A `[[dungeon.levels]]` row's `hidden` (`content/dungeon.rs`): a generated level's hidden
/// location, on a cell of plain floor its generator picks (`mapgen/hidden.rs`). It is the far
/// end of a hand-made level's hidden way (`Content::validate`), whose `opens` is the one said,
/// so it has none of its own.
pub(super) fn parse_generated_hidden(
    spec: &HiddenSpec,
    content: &Content,
) -> Result<HiddenLocation, String> {
    if spec.opens.is_some() {
        return Err(format!(
            "hidden location `{}`: a generated level's has no `opens` (its hand-made end's is \
             said)",
            spec.id
        ));
    }
    parse_hidden_way(spec, content, false)
}

/// What a hidden location is, wherever it lies: an id, and stairs (up or down) it becomes, or in
/// a `wall` the open way into a passage.
fn parse_hidden_way(
    spec: &HiddenSpec,
    content: &Content,
    wall: bool,
) -> Result<HiddenLocation, String> {
    let id = &spec.id;
    if !super::dialogue::is_id(id) {
        return Err(format!(
            "hidden location `{id}`: {}",
            super::dialogue::ID_SHAPE
        ));
    }
    let entrance = spec.terrain.id();
    let shown = content.terrain(entrance);
    if shown.stairs.is_none() && !(wall && shown.walkable) {
        return Err(format!(
            "hidden location `{id}`: terrain `{}` is no way up or down",
            shown.id
        ));
    }
    Ok(HiddenLocation {
        id: id.clone(),
        terrain: entrance,
        to: spec.to.as_deref().map(Ident::new),
        name: spec.name.clone(),
        opens: spec.opens.clone(),
    })
}

/// A level file's shops: each of a kind `data/shops.toml` has, over an area
/// inside the map that overlaps no other shop, with a named keeper, spawned into `creatures` at
/// its post (walkable, on the shop floor, where no other creature, nor the player, starts).
fn parse_shops(
    specs: Vec<ShopSpec>,
    terrain: &Grid<TerrainId>,
    player_start: Option<Pos>,
    creatures: &mut Vec<CreatureSpawn>,
    content: &Content,
) -> Result<Vec<ShopPlan>, String> {
    let mut plans: Vec<ShopPlan> = Vec::new();
    for spec in specs {
        let (shops, kind) = (content.shops(), spec.kind.id());
        let bad = |m: &str| format!("shop `{}` at {:?}: {m}", shops.get(kind).id, spec.area);
        let [x0, y0, x1, y1] = spec.area;
        let plan = ShopPlan {
            kind,
            keeper: spec.keeper.clone(),
            min: Pos::new(x0, y0),
            max: Pos::new(x1, y1),
            post: Pos::new(spec.post[0], spec.post[1]),
        };
        if !(x0 <= x1 && y0 <= y1 && terrain.in_bounds(plan.min) && terrain.in_bounds(plan.max)) {
            return Err(bad("the area is not a rectangle inside the map"));
        }
        if plans.iter().any(|p| p.overlaps(&plan)) {
            return Err(bad("it overlaps another shop"));
        }
        let walkable = content.terrain(terrain[plan.post]).walkable;
        let taken = player_start == Some(plan.post) || creatures.iter().any(|c| c.pos == plan.post);
        if !plan.contains(plan.post) || !walkable || taken {
            return Err(bad(
                "the keeper's `post` must be walkable, on the shop floor, and free",
            ));
        }
        if let Some(npc) = &spec.npc
            && !speaks(content, npc)
        {
            return Err(bad(&format!("npc `{npc}` has no dialogue")));
        }
        let mut keeper = shops.keeper_spawn(plan.kind, plan.post);
        keeper.npc = spec.npc.clone();
        if let Some(creature) = spec.creature {
            keeper.creature = creature.id();
        }
        keeper.faction = spec.faction.map(Ref::id);
        creatures.push(keeper);
        plans.push(plan);
    }
    Ok(plans)
}

/// Whether unique character `npc` has a dialogue of its own (a legend's or a shop keeper's
/// `npc`).
fn speaks(content: &Content, npc: &str) -> bool {
    (content.dialogues().iter()).any(|d| d.speaker == Speaker::Npc(npc.to_string()))
}

/// The trap a legend entry places on a cell of `terrain` (`trap = "fireball"`, optionally `known
/// = true` and, for a bolt, `dir = "E"`): only on walkable terrain that is not stairs, on a
/// door, closed or open (any trap but a pit), but never on a secret one,
/// or on a shut chest (the same traps), never on an open or smashed one.
fn parse_trap(
    detail: &LegendDetail,
    terrain: TerrainId,
    content: &Content,
) -> Result<Option<Trap>, String> {
    let Some(trap) = detail.trap else {
        if detail.known.is_some() || detail.dir.is_some() {
            return Err("has `known` or `dir` but no `trap`".into());
        }
        return Ok(None);
    };
    let kind = trap.id();
    let def = content.trap(kind);
    let id = &def.id;
    let ground = content.terrain(terrain);
    if ground.is_door() || ground.is_shut_chest() {
        if !def.effect.fits_fixture() {
            let what = if ground.is_door() { "door" } else { "chest" };
            return Err(format!(
                "places a {} on terrain `{}`: a {what}'s trap goes off at whoever opens it, and no \
                 one can fall into a pit there",
                def.effect.kind(),
                ground.id
            ));
        }
    } else if ground.chest.is_some() {
        // An open or smashed chest's trap went with its lid.
        return Err(format!(
            "places a trap on terrain `{}`: only a shut chest is trapped",
            ground.id
        ));
    } else if !ground.walkable {
        // Nothing steps on it there.
        return Err(format!(
            "places a trap on terrain `{}`, which is not walkable",
            ground.id
        ));
    }
    if detail.dir.is_some() && !matches!(def.effect, TrapEffect::Bolt { .. }) {
        return Err(format!("`dir` is only for bolt traps, not `{id}`"));
    }
    Ok(Some(Trap::new(
        kind,
        def,
        detail.known.unwrap_or(false),
        detail.dir,
    )))
}

/// The flow a legend entry gives the cell at `pos`: required on running water, an error anywhere
/// else.
fn parse_flow(
    ch: char,
    entry: &LegendEntry,
    terrain: &TerrainDef,
    pos: Pos,
) -> Result<Option<Flow>, String> {
    let (detail, running, named) = (entry.detail(), terrain.flows(), &terrain.id);
    let dir = detail.and_then(|d| d.flow);
    let speed = detail.and_then(|d| d.flow_speed);
    match (dir, running) {
        (None, true) => Err(format!(
            "running water `{named}` at {pos} needs a flow direction (`flow` in legend `{ch}`)"
        )),
        (Some(_), false) => Err(format!(
            "legend `{ch}` has `flow` but terrain `{named}` is not running water"
        )),
        (None, false) if speed.is_some() => {
            Err(format!("legend `{ch}` has `flow_speed` but no `flow`"))
        }
        (None, false) => Ok(None),
        (Some(dir), true) => Ok(Some(Flow::new(dir, speed.unwrap_or(100)))),
    }
}

/// The item an `[[item]]` table places: magic with affixes (rare with a `name`), each affix's
/// value the top of its tier's range, its item level that of its highest tier unless given; it
/// must be an item its affixes may roll on. Its `parts` are gems
/// ([`item_parts`]) it is set with, a loose gem's gem, or other materials it is made of.
fn parse_item(spec: &ItemSpec, content: &Content) -> Result<Stack, String> {
    let object = spec.object.id();
    let def = content.object(object);
    let count = spec.count.unwrap_or(1);
    if count == 0 || (count > 1 && !def.stackable) {
        return Err(format!(
            "`count` {count} of `{}`, which does not stack",
            def.id
        ));
    }
    let magic = !spec.affixes.is_empty();
    if !magic && (spec.name.is_some() || spec.identified || spec.level.is_some()) {
        return Err("`name`, `identified`, and `level` are for magic items (`affixes`)".into());
    }
    let stack = if magic {
        Stack::with_magic(object, count, parse_magic(spec, content)?)
    } else {
        Stack::new(object, count)
    };
    let stack = if spec.parts.is_empty() {
        stack
    } else {
        let own = (spec.parts.iter())
            .map(|p| item_part(p, content))
            .collect::<Result<Vec<_>, _>>()?;
        item_parts::check(def, &own, content)?;
        stack.with_parts(own)
    };
    let [x, y] = spec.at;
    hand_made(stack, spec.quality, &format!("{}@{x},{y}", def.id), content)
}

/// A hand-made item (a level's `[[item]]`, a unique item) finished as every item made is: of
/// `quality` if given (refused for an item with no aspect to better, a ring), then trimmed to its
/// capacity (docs/dev/items.md) from the stream `trim/<key>` of seed 0. The shipped ones are
/// given the make their affixes need, so the trim never fires on them (a test holds it). A
/// unique item is never trimmed: it holds what its table sets.
pub(super) fn hand_made(
    mut stack: Stack,
    quality: Option<Quality>,
    key: &str,
    content: &Content,
) -> Result<Stack, String> {
    let def = content.object(stack.object);
    if let Some(quality) = quality {
        let worked = (quality.worked(def))
            .ok_or_else(|| format!("`quality`: {} have nothing to better", def.plural))?;
        stack.set_worked(worked);
    }
    // A unique holds every affix its table sets: no trim, whatever its capacity.
    if stack.is_unique() {
        return Ok(stack);
    }
    let mut rng = crate::rng::Rng::stream(0, &format!("trim/{key}"));
    Ok(crate::magic::loot::finished(content, &mut rng, stack))
}

/// What a magic or rare `[[item]]` rolled: rare with a `name`, else magic.
fn parse_magic(spec: &ItemSpec, content: &Content) -> Result<Magic, String> {
    let def = content.object(spec.object.id());
    let mut magic = magic_of(
        def,
        &spec.affixes,
        spec.name.clone(),
        spec.level,
        false,
        content,
    )?;
    magic.identified = spec.identified;
    Ok(magic)
}

/// The magic of an item of `def` placed by hand with `written` affixes: rare with a `name`, else
/// magic; of item level `level`, or that of its highest tier; unidentified; checked against `def`
/// ([`Magic::check`]). An `[[item]]` and a unique item (`super::unique`) are made so.
///
/// An affix is written with its value, `"mystic=30"`, `"heavy=1d8"`, `"of_light=item_glow"`
/// ([`super::affix_value`]), or, an `[[item]]`'s alone, as an id with an optional tier
/// (default 1) whose value is the top of the tier's range. A `unique` item's are always written
/// with their values and follow no rule but that each affix exists: [`Magic::check_set`]
/// asks no more of them.
pub(super) fn magic_of(
    def: &super::ObjectDef,
    written: &[String],
    name: Option<String>,
    level: Option<u8>,
    unique: bool,
    content: &Content,
) -> Result<Magic, String> {
    let mut affixes = Vec::new();
    let mut highest = 1;
    for text in written {
        if let Some((id, value)) = text.split_once('=') {
            let (affix, level) = super::affix_value::valued(id, value, unique, content)?;
            highest = highest.max(level);
            affixes.push(affix);
            continue;
        }
        let (id, tier) = match text.split_once(':') {
            Some((id, tier)) => {
                let tier = tier
                    .parse::<u8>()
                    .map_err(|_| format!("`{text}`: the tier must be a number, e.g. `sharp:2`"))?;
                (id, tier)
            }
            None => (text.as_str(), 1),
        };
        if unique {
            return Err(format!(
                "`{text}`: a unique item's affix is written with its value (`{id}=3`), not a tier"
            ));
        }
        let a = (content.affixes().get(id)).ok_or_else(|| format!("unknown affix `{id}`"))?;
        let t = a
            .tier(tier)
            .ok_or_else(|| format!("`{id}` has no tier {tier}"))?;
        highest = highest.max(t.level);
        affixes.push(Affix {
            id: id.into(),
            tier,
            value: t.max,
        });
    }
    let rarity = if name.is_some() {
        Rarity::Rare
    } else {
        Rarity::Magic
    };
    let magic = Magic {
        rarity,
        level: level.unwrap_or(highest),
        affixes,
        name: name.as_deref().map(Ident::new),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    magic.check_set(def, content, unique)?;
    Ok(magic)
}

/// A part an `[[item]]` names: a gem, of the plain size and cut unless it says otherwise, or
/// another material in place of one of its base item's parts (a variant; no size or cut).
pub(super) fn item_part(spec: &ItemPartSpec, content: &Content) -> Result<ItemPart, String> {
    let (gem, part) = (spec.of.id(), spec.part.map(Ref::id));
    if content.material(gem).gem.is_none() {
        if spec.size.is_some() || spec.cut.is_some() {
            let of = &content.material(gem).id;
            return Err(format!(
                "`of = \"{of}\"`: only a gem has a `size` and a `cut`"
            ));
        }
        return Ok(ItemPart::material(content, part, gem));
    }
    let plain = content.gems().plain();
    let size = spec.size.map_or(plain.size, Ref::id);
    let cut = spec.cut.map_or(plain.cut, Ref::id);
    Ok(ItemPart::gem(content, part, gem, Cutting { size, cut }))
}

/// The ice a legend entry lays on the water of its cell, in µm (`ice = mm`): only on water that
/// freezes. Ice terrain is never placed by itself: it lies on water, which it needs to thaw back
/// into.
fn parse_ice(ch: char, entry: &LegendEntry, terrain: &TerrainDef) -> Result<Option<u32>, String> {
    if terrain.ice.is_some() {
        return Err(format!(
            "legend `{ch}` places ice (`{}`) itself; lay it on water instead: \
             `{{ terrain = \"water\", ice = MM }}`",
            terrain.id
        ));
    }
    let Some(mm) = entry.detail().and_then(|d| d.ice) else {
        return Ok(None);
    };
    if terrain.freeze.is_none() {
        return Err(format!(
            "legend `{ch}` has `ice` but terrain `{}` is not water that freezes",
            terrain.id
        ));
    }
    // The ice the simulation keeps is never thicker (`crate::ice::MAX`).
    if mm > crate::ice::MAX_MM {
        return Err(format!(
            "legend `{ch}` has `ice` {mm}; at most {} (mm)",
            crate::ice::MAX_MM
        ));
    }
    Ok(Some(u32::from(mm) * 1000))
}

/// The lock a legend entry puts on its cell: `lock = "id"` (a lock of that id) or `locked =
/// true` (a lock only a skeleton key opens), with its `lock_difficulty` if it gives one; none for
/// neither or `locked = false` alone.
/// The mimic a legend entry with `mimic = true` places: the family's member of
/// its `chest`'s level, on walkable terrain that is no chest, with no lock,
/// trap, or creature beside it.
fn parse_mimic(
    detail: &LegendDetail,
    terrain: TerrainId,
    content: &Content,
) -> Result<CreatureId, String> {
    let Some(spec) = &detail.chest else {
        return Err("`mimic` needs a `chest` (its level)".into());
    };
    let ground = content.terrain(terrain);
    if !ground.walkable || ground.chest.is_some() {
        return Err(format!(
            "a mimic stands on walkable terrain that is no chest, not `{}`",
            ground.id
        ));
    }
    if detail.locked.is_some() || detail.lock.is_some() || detail.trap.is_some() {
        return Err("a mimic is never locked or trapped".into());
    }
    if detail.creature.is_some() || detail.carry.is_some() {
        return Err(
            "a mimic is the creature: no `creature` or `carry` beside it (it carries its \
             `objects`)"
                .into(),
        );
    }
    let level = spec.level(content)?;
    content
        .mimic_at(level)
        .ok_or_else(|| "no mimics (data/mimics.toml)".into())
}

fn parse_lock(detail: &LegendDetail) -> Result<Option<Lock>, String> {
    let lock = match (detail.locked, &detail.lock) {
        (Some(false), Some(_)) => return Err("has a `lock` but `locked = false`".into()),
        (_, Some(id)) => {
            check_lock_id(id)?;
            Lock::new(Some(id))
        }
        (Some(true), None) => Lock::new(None),
        (Some(false) | None, None) if detail.lock_difficulty.is_some() => {
            return Err("has a `lock_difficulty` but no lock (`lock` or `locked = true`)".into());
        }
        (Some(false) | None, None) => return Ok(None),
    };
    Ok(Some(Lock {
        difficulty: detail.lock_difficulty,
        ..lock
    }))
}

/// Hides the secret doors a legend placed: each cell's terrain becomes the
/// wall around it ([`secret_look`], read before any of them changes), and the door it is goes
/// into the secrets. A secret door with no wall beside it is refused.
fn hide_secret_doors(
    terrain: &mut Grid<TerrainId>,
    doors: &[(Pos, TerrainId, u8)],
    content: &Content,
) -> Result<BTreeMap<Pos, Secret>, String> {
    let mut looks = Vec::with_capacity(doors.len());
    for &(pos, door, difficulty) in doors {
        let look = secret_look(terrain, content, pos).ok_or_else(|| {
            format!("the secret door at {pos} has no wall beside it to look like")
        })?;
        looks.push((pos, look, Secret { door, difficulty }));
    }
    let mut secrets = BTreeMap::new();
    for (pos, look, secret) in looks {
        terrain.set(pos, look);
        secrets.insert(pos, secret);
    }
    Ok(secrets)
}

/// A legend entry's monster pool with what its draws are given: its `status`, `carry`, and
/// `route`.
fn pool_cell(
    detail: &LegendDetail,
    spec: &MonsterPoolSpec,
    content: &Content,
) -> Result<VaultMonsters, String> {
    let mut group = spec.resolve().map_err(|m| format!("monsters: {m}"))?;
    if let Some(specs) = &detail.status {
        group.status = parse_statuses(specs, content).map_err(|m| format!("status: {m}"))?;
    }
    if let Some(specs) = &detail.carry {
        group.carry = parse_stacks(specs, content).map_err(|m| format!("carry: {m}"))?;
    }
    if let Some(route) = &detail.route {
        group.route = parse_route(route)?;
    }
    Ok(group)
}

/// Parses a route like `"E4 S2 W4 N2"` (count defaults to 1).
pub fn parse_route(route: &str) -> Result<Vec<Dir>, String> {
    let mut steps = Vec::new();
    for token in route.split_whitespace() {
        let split = token
            .find(|c: char| c.is_ascii_digit())
            .unwrap_or(token.len());
        let (dir, count) = token.split_at(split);
        let dir: Dir = dir.parse()?;
        let count: usize = if count.is_empty() {
            1
        } else {
            count
                .parse()
                .map_err(|_| format!("bad step count in `{token}`"))?
        };
        steps.extend(std::iter::repeat_n(dir, count));
    }
    if steps.is_empty() {
        return Err("route is empty".into());
    }
    Ok(steps)
}

/// The body a legend gives animated household type `creature` (`animated = { material }`): its
/// body's object, as many as the least of its count, of that material (else its own).
fn animated_body(
    placed: &AnimatedPlacement,
    creature: CreatureId,
    content: &Content,
) -> Result<Stack, String> {
    let body = (content.animated_body(creature))
        .ok_or("only an animated household type has a body to place")?;
    let object = &content.object(body.object).id;
    let spec = match &placed.material {
        Some(material) => format!("{object}:{material}*{}", body.count.0),
        None => format!("{object}*{}", body.count.0),
    };
    let mut stacks = parse_stacks(&[spec], content)?;
    stacks.pop().ok_or_else(|| "no body".into())
}

/// The statuses a legend places a creature with (`["blessed", "weakened*2"]`): each a status id,
/// `*N` for N degrees (default one, at most the status's `max`), each once.
fn parse_statuses(specs: &[String], content: &Content) -> Result<Vec<(StatusId, u16)>, String> {
    let mut statuses: Vec<(StatusId, u16)> = Vec::new();
    for spec in specs {
        let (name, degrees) = match spec.split_once('*') {
            Some((name, n)) => {
                let n = (n.trim().parse::<u16>().ok()).filter(|&n| n >= 1);
                let n = n.ok_or_else(|| format!("`{spec}`: the count must be a number from 1"))?;
                (name.trim(), n)
            }
            None => (spec.trim(), 1),
        };
        let id = (content.status_id(name)).ok_or_else(|| format!("unknown status `{name}`"))?;
        let max = content.status(id).max;
        if degrees > max {
            return Err(format!("`{spec}`: more than its {max} degrees"));
        }
        statuses.push((id, degrees));
    }
    Ok(statuses)
}

/// What a creature spawned carrying `carry` wears and wields: its `wield` objects, then its
/// `wear` ones, each the first carried stack of it not yet equipped, in the first free slot it
/// fits (a second ring on the other hand).
fn equip(detail: &LegendDetail, carry: &[Stack], content: &Content) -> Result<Equipment, String> {
    let ids = |list: &Option<OneOrMany<String>>| {
        list.as_ref().map_or(&[][..], OneOrMany::as_slice).to_vec()
    };
    equip_ids(&ids(&detail.wield), &ids(&detail.wear), carry, content)
}

/// What a creature spawned carrying `carry` wears and wields, by object id: the `wield` objects,
/// then the `wear` ones (see `equip`). Shopkeepers (`data/shops.toml`) are equipped the same way.
pub(super) fn equip_ids(
    wield: &[String],
    wear: &[String],
    carry: &[Stack],
    content: &Content,
) -> Result<Equipment, String> {
    let mut equipment = Equipment::default();
    for (wields, list) in [(true, wield), (false, wear)] {
        let verb = if wields { "wield" } else { "wear" };
        for id in list {
            // A unique item (`unique:widowmaker`) is the one carried, not another placement.
            let (object, item) = match id.strip_prefix(UNIQUE) {
                Some(unique) => {
                    let is =
                        |s: &Stack| s.magic().and_then(|m| m.unique.as_deref()) == Some(unique);
                    let item = (0..carry.len())
                        .find(|&i| is(&carry[i]) && !equipment.holds(i))
                        .ok_or_else(|| format!("{verb}s `{id}`, which it does not carry"))?;
                    (carry[item].object, item)
                }
                None => {
                    let object = content
                        .object_id(id)
                        .ok_or_else(|| format!("{verb}: unknown object `{id}`"))?;
                    let item = (0..carry.len())
                        .find(|&i| carry[i].object == object && !equipment.holds(i))
                        .ok_or_else(|| format!("{verb}s `{id}`, which it does not carry"))?;
                    (object, item)
                }
            };
            let slot = equipment::free_slot(content, &equipment, object)
                .ok_or_else(|| format!("cannot {verb} `{id}`: no free slot fits it"))?;
            equipment.put(&equipment::slots_taken(content, object, slot), item);
        }
    }
    Ok(equipment)
}

/// A patrol must stay on walkable terrain and loop back to its start.
pub(crate) fn validate_route(
    level: &LevelTemplate,
    content: &Content,
    spawn: &CreatureSpawn,
) -> Result<(), String> {
    validate_walk(level, content, spawn.pos, &spawn.route)
}

/// [`validate_route`] for patrol `route` from `start` (a placed creature's, or a monster pool's
/// from each cell it marks).
fn validate_walk(
    level: &LevelTemplate,
    content: &Content,
    start: Pos,
    route: &[Dir],
) -> Result<(), String> {
    if route.is_empty() {
        return Ok(());
    }
    let mut pos = start;
    for (i, dir) in route.iter().enumerate() {
        pos = pos.step(*dir);
        let walkable = level
            .terrain
            .get(pos)
            .is_some_and(|t| content.terrain(*t).walkable);
        if !walkable {
            return Err(format!(
                "patrol from {start} leaves walkable terrain at step {} ({pos})",
                i + 1
            ));
        }
    }
    if pos != start {
        return Err(format!(
            "patrol from {start} ends at {pos}; routes must loop back to their start"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_routes() {
        assert_eq!(
            parse_route("E2 n SW3").unwrap(),
            vec![Dir::E, Dir::E, Dir::N, Dir::SW, Dir::SW, Dir::SW]
        );
        assert!(parse_route("").is_err());
        assert!(parse_route("X2").is_err());
    }
}
