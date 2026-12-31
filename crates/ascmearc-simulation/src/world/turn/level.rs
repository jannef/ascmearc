//! Per-level mutable state: terrain, locks, secret doors, piles of objects, traps, and blood as
//! they are now, and what the player remembers of them; fires, and the walls dug into; the
//! level's special rooms and whether the player has been inside each;
//! its shops.

use super::record::{ChunkRecord, OwnRecord};
use crate::blood::{Spatter, Stain};
use crate::chest::Chest;
use crate::chunk::Chunk;
use crate::color::Rgb;
use crate::content::{
    Altar, CharColors, Content, Flow, Here, HiddenLocation, LevelTemplate, LightId, Place,
    RoomEffectId, SURFACE, Secret, SpecialRoom, StairsLink, TerrainDef, TerrainId, Trap, TrapId,
};
use crate::door::Lock;
use crate::geom::Pos;
use crate::ice::Ice;
use crate::ident::{Ident, Name};
use crate::lang::Phrase;
use crate::level_grid::LevelGrid;
use crate::light::{Area, Light};
use crate::object::Stack;
use crate::scorch::{self, Burn};
use crate::temperature::{self, Temperature};
use crate::time::GameTime;
use crate::world::fixtures::curse::Rising;
use crate::world::people::shop::Shop;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Something burning on a cell: a burning object landed there (a
/// flaming arrow), giving light until it burns out and is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fire {
    /// The light it gives, a preset.
    pub light: LightId,
    /// When it has burned out: it gives light while the clock is before this.
    pub until: GameTime,
}

/// A level that has been visited. Levels persist when the player leaves them.
///
/// Everything the rules need is kept here rather than looked up in the level's template, because
/// generated levels have no template in [`Content`] once they are instantiated.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelState {
    /// What it knows of itself as a whole (`world/turn/record.rs`): its id, name, kind, light,
    /// floor, seals, stairs, ...; a world's, while its chunks have their own. Read by the place
    /// ([`LevelState::record_at`]) or a named question of the whole level.
    pub(crate) record: OwnRecord,
    /// A world's chunks made so far, each with its record (`world/turn/record.rs`); none on a
    /// dense level.
    #[serde(with = "by_chunk")]
    pub(crate) chunks: BTreeMap<Chunk, ChunkRecord>,
    /// A world's anchor, the chunk focus is around (`world/turn/focus.rs`): what bounds its
    /// floods and scans. `None` on a dense level, whose bound is the whole level.
    pub(crate) anchor: Option<Chunk>,
    /// Its terrain and what the player remembers of it (`terrain.rs`): read freely, changed
    /// only through [`LevelState::set_terrain`] and the few writers named there.
    pub(crate) terrain: super::terrain::Terrain,
    /// The ground under features and doors, by position, where it is not the level's `floor`
    /// (`crate::ground`): what the map draws a feature over. Kept through every terrain change.
    #[serde(with = "by_pos")]
    pub(crate) ground: BTreeMap<Pos, TerrainId>,
    /// The ground under each feature as last seen by the player, by position.
    #[serde(with = "by_pos")]
    pub(crate) ground_memory: BTreeMap<Pos, TerrainId>,
    /// Where the player arrives when no staircase leads back to where they came from.
    pub(crate) start: Option<Pos>,
    /// Lights placed on cells (overriding the terrain's own light), by position.
    #[serde(with = "by_pos")]
    pub(crate) lights: BTreeMap<Pos, LightId>,
    /// Altars, by position (`content/altar.rs`): on the altar terrain or a spent one, each its
    /// side and the church it is named for. What the player sees: an altar's kind is its glow.
    #[serde(with = "by_pos")]
    pub(crate) altars: BTreeMap<Pos, Altar>,
    /// Flow of running water, by position. Presentation-only: no rule reads it.
    #[serde(with = "by_pos")]
    pub(crate) flow: BTreeMap<Pos, Flow>,
    /// Piles of objects lying on cells, by position, each top first and never empty.
    #[serde(with = "by_pos")]
    pub(crate) objects: BTreeMap<Pos, Vec<Stack>>,
    /// Piles as the player last saw them, by position: a pile seen taken
    /// away is forgotten, one that changed out of sight is remembered as it was.
    #[serde(with = "by_pos")]
    pub(crate) object_memory: BTreeMap<Pos, Vec<Stack>>,
    /// Burning objects lying on cells, by position: light sources until they burn out. The
    /// burning objects themselves lie in the pile there.
    #[serde(with = "by_pos")]
    pub(crate) fires: BTreeMap<Pos, Fire>,
    /// The cells a spell's flash lights, by position, each with its light preset
    /// (`world/magic/flash.rs`): light sources from the cast until the player's next action.
    /// Saved, so a load in between perceives what the save saw.
    #[serde(with = "by_pos")]
    pub(crate) flashes: BTreeMap<Pos, LightId>,
    /// Locks on closed doors, by position: gone once the door is unlocked or
    /// broken. Ground truth: a locked door looks like any closed door.
    #[serde(with = "by_pos")]
    pub(crate) locks: BTreeMap<Pos, Lock>,
    /// Doors wedged shut, by position: the points the wedger's Woodcraft adds
    /// to the door's sturdiness against a kick. A creature that opens doors kicks one in instead;
    /// the player pulls it free as they open it. Gone with the closed door. Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) wedged: BTreeMap<Pos, u8>,
    /// Chests, by position: on every chest terrain cell, shut, open, or
    /// smashed, its level (its band follows) and, while shut, what it holds. Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) chests: BTreeMap<Pos, Chest>,
    /// Statues of the stoned, by position (`world/creatures/statue.rs`): on every cell
    /// of the statue terrain a stoned creature left, what it was and what it held. Gone (what it
    /// held spilt) once the statue breaks. Ground truth but for what it was, which the player
    /// sees.
    #[serde(with = "by_pos")]
    pub(crate) statues: BTreeMap<Pos, crate::world::creatures::statue::Statue>,
    /// What is cut in its graves, by position, by its key (`world/fixtures/graves.rs`): a burial
    /// ground's fixed graves and the run's dead laid there. Decoration, read by no rule and left
    /// out of the state hash; the player reads one in look mode.
    #[serde(
        default,
        skip_serializing_if = "crate::unhashed::unhashed",
        with = "by_pos"
    )]
    pub(crate) graves: BTreeMap<Pos, crate::lang::Arg>,
    /// The cells the run's dead changed (`world/fixtures/graves.rs`): each place
    /// filled and the way down opened, with the terrain it had before. Decoration like
    /// `graves`: the state hash sees the level as without them ([`LevelState::unburied`]).
    #[serde(
        default,
        skip_serializing_if = "crate::unhashed::unhashed",
        with = "by_pos"
    )]
    pub(crate) buried: BTreeMap<Pos, TerrainId>,
    /// Secret doors not yet found, by position: the cell's terrain is the
    /// wall each looks like; found, it becomes its door and is gone from here. Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) secrets: BTreeMap<Pos, Secret>,
    /// Hidden locations not yet revealed, by position (the
    /// overworld only): the cell's terrain is the plain terrain each shows; revealed, it becomes
    /// its entrance and is gone from here. Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) hidden: BTreeMap<Pos, HiddenLocation>,
    /// A generated level's named places, by position: its vaults' (an inscribed statue's note).
    /// A hand-made level's stay in its template ([`Self::place`] reads both).
    #[serde(with = "by_pos")]
    pub(crate) places: BTreeMap<Pos, Place>,
    /// The breaches of sealed rooms the player has found (a greater
    /// treasure room's), by position: walls that sound hollow, which look mode names. Gone once
    /// the wall is broken.
    pub(crate) hollows: BTreeSet<Pos>,
    /// Blood on cells, by position. Presentation-only: no rule reads it.
    #[serde(with = "by_pos")]
    pub(crate) blood: BTreeMap<Pos, Stain>,
    /// Blood as the player last saw it, by position (like remembered piles).
    #[serde(with = "by_pos")]
    pub(crate) blood_memory: BTreeMap<Pos, Stain>,
    /// Char on cells, by position ([`crate::scorch`]). Presentation-only: no
    /// rule reads it.
    #[serde(with = "by_pos")]
    pub(crate) scorch: BTreeMap<Pos, Stain>,
    /// Char as the player last saw it, by position (as blood's).
    #[serde(with = "by_pos")]
    pub(crate) scorch_memory: BTreeMap<Pos, Stain>,
    /// Walls dug into and still standing, by position: the work done on each,
    /// in [`crate::world::fixtures::dig::WORK_SCALE`]ths of the work its hardness counts.
    #[serde(with = "by_pos")]
    pub(crate) dug: BTreeMap<Pos, u32>,
    /// Special rooms, none overlapping another, each with whether the
    /// player has been inside it. Added and removed only by [`Self::add_room`] and
    /// [`Self::remove_room`], which keep `room_index`.
    pub(super) rooms: Vec<SpecialRoom>,
    /// Which room holds each cell (`room_index.rs`): derived from `rooms`, never saved.
    #[serde(skip)]
    pub(super) room_index: super::room_index::RoomIndex,
    /// The dead due to rise from their corpses (a cursed room;
    /// `world/fixtures/curse.rs`), in the order they died.
    pub(crate) risings: Vec<Rising>,
    /// The zones spells laid here (`world/magic/zone.rs`), in the order laid, their cells never shared;
    /// one past its end is dropped at the end of a turn.
    pub(crate) zones: Vec<crate::world::Zone>,
    /// The zones as the player last saw them, by position: a cell seen clear is forgotten.
    #[serde(with = "by_pos")]
    pub(crate) zone_memory: BTreeMap<Pos, crate::content::ZoneKind>,
    /// What web cells keep beyond their terrain, by position (`world/levels/web.rs`): the ground
    /// a laid web covers. Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) webs: BTreeMap<Pos, crate::world::Web>,
    /// The cells on fire, by position (`world/levels/fire.rs`): what each was and when it
    /// caught. Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) burning: BTreeMap<Pos, crate::world::Blaze>,
    /// The cells beside fire waiting to catch, by position: when each will, if fire stays
    /// beside it until then (`world/levels/fire.rs`). Ground truth.
    #[serde(with = "by_pos")]
    pub(crate) catching: BTreeMap<Pos, GameTime>,
    /// The event of each burning cell (its burn-out) and of each catching cell (its catch), by
    /// when it is due, then by position (`world/levels/fire.rs`).
    pub(crate) burn_due: BTreeSet<(GameTime, Pos)>,
    /// Traps, by position, hidden or known; a spent one is gone.
    #[serde(with = "by_pos")]
    pub(crate) traps: BTreeMap<Pos, Trap>,
    /// Known traps as the player last saw them, by position: a trap seen gone is forgotten.
    #[serde(with = "by_pos")]
    pub(crate) trap_memory: BTreeMap<Pos, TrapId>,
    /// Ice on water, by position ([`crate::ice`]): its thickness and the water
    /// beneath. A cell shows the ice terrain its thickness reaches, else the water.
    #[serde(with = "by_pos")]
    pub(crate) ice: BTreeMap<Pos, Ice>,
    /// The cells whose snow a step packed or fire, heat, or digging cleared
    /// (`world/levels/snow.rs`). Kept for loaded chunks only.
    #[serde(with = "by_pos")]
    pub(crate) snow_marks: BTreeMap<Pos, crate::snow::Mark>,
    /// Shops, none overlapping another: who keeps each and how its keeper stands toward them.
    pub(crate) shops: Vec<Shop>,
    /// A floor above the ground (docs/dev/world.md): the level its `air` cells show at the same
    /// coordinates, once that level exists. `None`: the air shows nothing.
    pub(crate) below: Option<Ident>,
    /// How many storeys above `below` it stands; 0 without one.
    pub(crate) storey: u8,
    /// The caves in the rock of the land that branches' entrances are (`mapgen/mouth.rs`): each
    /// all under a roof, its ways and its rock alike, its outermost cells left out.
    pub(crate) caves: Vec<Cave>,
}

/// A cave in the rock of the land ([`LevelState::caves`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Cave {
    pub(crate) area: Area,
    /// Where `>` on the map comes down, before its mouth ([`crate::World::own_landing`]).
    pub(crate) landing: Pos,
    /// The temperature it keeps, its floor's.
    pub(crate) temperature: Temperature,
}

impl LevelState {
    /// The level as it starts at `now`, a level of campaign `campaign`: its template's terrain,
    /// things, and ice.
    pub(crate) fn from_template(
        template: &LevelTemplate,
        content: &Content,
        (campaign, now): (&str, GameTime),
    ) -> Self {
        // Its ice shown as thick as it is (`world/levels/ice.rs`).
        let mut grid = template.terrain.clone();
        let ice: BTreeMap<Pos, Ice> = (template.ice.iter())
            .map(|(&p, &um)| (p, Ice { water: grid[p], um }))
            .collect();
        for (&p, ice) in &ice {
            grid[p] = content.ice_look(ice.um).unwrap_or(ice.water);
        }
        let size = (grid.width(), grid.height());
        // Made now: nobody has seen it.
        let terrain = super::terrain::Terrain::generated(LevelGrid::from(grid));
        let record = ChunkRecord {
            id: Ident::new(&template.id),
            name: Name::new(
                (content.said_level_name(campaign, &template.id))
                    .unwrap_or_else(|| Phrase::literal(&template.name).into()),
            ),
            ambient: template.ambient,
            statics: Default::default(),
            kind: template.kind,
            roofed: content.is_under_a_storey(&template.id),
            floor: template.floor,
            stairs: template.stairs.clone(),
            seals: super::record::box_seals(template.seals.clone()),
            no_teleport: template.no_teleport,
            item_level: template.item_level,
            ground_noise_pct: template.ground_noise_pct,
            pervading: template.pervading,
            temperature: (!template.kind.is_sky_exposed()).then(|| {
                (template.temperature)
                    .unwrap_or(Temperature::degrees(temperature::UNDERGROUND.into()))
            }),
            ice_until: crate::ice::tick_floor(now),
            spawner: None,
            frozen_at: None,
            stored: None,
        };
        let mut level = Self {
            ground: template.ground.clone(),
            start: template.player_start,
            lights: template.lights.clone(),
            altars: template.altars.clone(),
            flow: template.flow.clone(),
            objects: template.objects.clone(),
            locks: template.locks.clone(),
            chests: template.chests.clone(),
            statues: template.statues.clone(),
            secrets: template.secrets.clone(),
            hidden: template.hidden.clone(),
            // A hand-made level's places are read from its template in `Content`.
            places: match content.level(&template.id) {
                Some(_) => BTreeMap::new(),
                None => template.places.clone(),
            },
            rooms: template.rooms.clone(),
            traps: template.traps.clone(),
            ice,
            below: template.below.as_deref().map(Ident::new),
            storey: template.storey,
            caves: (content
                .cave_of((campaign, &template.id), size)
                .zip(template.player_start))
            .map(|((area, temperature), landing)| Cave {
                area,
                landing,
                temperature,
            })
            .into_iter()
            .collect(),
            ..Self::empty(record, terrain)
        };
        level.index_rooms();
        level
    }

    pub fn width(&self) -> i32 {
        self.terrain.width()
    }

    pub fn height(&self) -> i32 {
        self.terrain.height()
    }

    /// The named place at `p` (a legend's `name` and `note`): a generated level's from its
    /// vaults, a hand-made level's from its template.
    pub fn place<'a>(&'a self, content: &'a Content, p: Pos) -> Option<&'a Place> {
        (self.places.get(&p)).or_else(|| content.level(self.id())?.places.get(&p))
    }

    /// The energy price of stepping onto `terrain` here for an actor whose step costs `step`
    /// (its cost of [`crate::content::ActionKind::Step`]). This is how the rules decide movement
    /// time ([`TerrainDef::step_price`]): on local levels a step is the step's
    /// cost scaled by the terrain's `move_cost` percent over the 6-second base; on the overworld
    /// it is the step's cost over the terrain's `map_step`, walking its square slowed by the map's
    /// percent (content validation guarantees walkable overworld terrain has a `walk_percent`).
    /// The actor's speed then decides how long it takes.
    pub fn step_price(&self, terrain: &TerrainDef, step: u32) -> i64 {
        terrain.step_price(step, self.kind())
    }

    /// The terrain at `p` as it is now (ground truth, `None` out of bounds). Only reachable
    /// through [`crate::World::ground_truth`], **for developer tools only**.
    pub fn terrain_at(&self, p: Pos) -> Option<TerrainId> {
        self.terrain.get(p).copied()
    }

    /// The ground under the terrain at `p` as it is now (`crate::ground::under`; ground truth):
    /// plain ground is its own, a feature stands on what its cell knows, else the level's
    /// floor; `None` where nothing says, and out of bounds.
    pub(crate) fn ground_at(&self, content: &Content, p: Pos) -> Option<TerrainId> {
        let terrain = *self.terrain.get(p)?;
        let named = || self.ground.get(&p).copied();
        crate::ground::under(content, terrain, named, || self.record_at(p).floor)
    }

    /// Whether the cell at `p` is under a roof now (`crate::ground::roofed`; ground truth, `false`
    /// out of bounds).
    pub(crate) fn roofed_at(&self, content: &Content, p: Pos) -> bool {
        (self.terrain.get(p)).is_some_and(|&t| {
            crate::ground::roofed(content, (self, p), t, || self.ground_at(content, p))
        })
    }

    /// Whether the cell at `p` is in one of [`LevelState::caves`].
    pub(crate) fn in_cave(&self, p: Pos) -> bool {
        self.caves.iter().any(|cave| cave.area.contains(p))
    }

    /// Whether the cell at `p`, of place `place` of the level `on` it lies on, is one what comes to
    /// that place comes to, and its cap is counted by (`world/creatures/spawn.rs`): on a branch's
    /// floor that stands on the land (a castle's gate, an entrance), one under its roof or paved
    /// ([`Content::is_paved`]); any other anywhere (a storey has nothing to stand on outside its
    /// walls).
    pub(crate) fn comes_to(&self, content: &Content, (on, place): (&str, &str), p: Pos) -> bool {
        on != SURFACE
            || content.branch_level(place).is_none()
            || self.roofed_at(content, p)
            || content.is_paved(place, p)
    }

    /// The background of the cell at `p` as it is now, fully lit: its terrain's, or under a
    /// feature its ground's (ground truth, `None` out of bounds). Only reachable through
    /// [`crate::World::ground_truth`], **for developer tools only**.
    pub fn bg_at(&self, content: &Content, p: Pos) -> Option<crate::color::Rgb> {
        let terrain = *self.terrain.get(p)?;
        let at = |q| self.terrain.get(q).copied();
        if let Some(wall) = crate::ground::wall_beside(content, terrain, p, at) {
            return Some(content.terrain(wall).bg);
        }
        let def = content.terrain(terrain);
        let ground = def.ground.and(self.ground_at(content, p));
        Some(ground.map_or(def.bg, |g| content.terrain(g).bg))
    }

    /// The altars on the level, by position (`content/altar.rs`).
    pub fn altars(&self) -> &BTreeMap<Pos, Altar> {
        &self.altars
    }

    /// The altar at `p`, if one stands there (or stood, spent): its side and its church. Not
    /// hidden: its kind is its glow, and look mode names it.
    pub fn altar_at(&self, p: Pos) -> Option<&Altar> {
        self.altars.get(&p)
    }

    /// What the feature at `p` offers beside it ([`Content::offer`]): an altar only while it
    /// has a record (Pray, `world/faith/altar.rs`; one without a record is a prop, and a spent
    /// one another terrain, which offers nothing).
    pub fn offer_at(&self, content: &Content, p: Pos) -> Option<crate::content::Offer> {
        let terrain = self.terrain_at(p)?;
        if Some(terrain) == content.altars().terrain && self.altar_at(p).is_none() {
            return None;
        }
        content.offer(terrain)
    }

    /// The pile at `p` as it is now, top first (ground truth, empty where nothing lies). Only
    /// reachable through [`crate::World::ground_truth`], **for developer tools only**.
    pub fn objects_at(&self, p: Pos) -> &[Stack] {
        self.objects.get(&p).map_or(&[], Vec::as_slice)
    }

    /// The trap at `p` as it is now, hidden or known (ground truth). Only reachable through
    /// [`crate::World::ground_truth`], **for developer tools only**.
    pub fn trap_at(&self, p: Pos) -> Option<&Trap> {
        self.traps.get(&p)
    }

    /// The lock on the door at `p`, if it is locked (ground truth, `None` for any other cell).
    /// Only reachable through [`crate::World::ground_truth`] outside the rules, **for developer
    /// tools only**: the player learns a door is locked by trying it.
    pub fn lock_at(&self, p: Pos) -> Option<&Lock> {
        self.locks.get(&p)
    }

    /// The chests on the level, by position (ground truth: what each holds). Only reachable
    /// through [`crate::World::ground_truth`] outside the rules, **for developer tools only**.
    pub fn chests(&self) -> &BTreeMap<Pos, Chest> {
        &self.chests
    }

    /// The statues of the stoned on the level, by position (ground truth: what each holds). Only
    /// reachable through [`crate::World::ground_truth`] outside the rules, **for developer tools
    /// only**.
    pub fn statues(&self) -> &BTreeMap<Pos, crate::world::Statue> {
        &self.statues
    }

    /// What is cut in its gravestones, by position (`world/fixtures/graves.rs`).
    pub fn graves(&self) -> &BTreeMap<Pos, crate::lang::Arg> {
        &self.graves
    }

    /// The secret door at `p`, if one is there and not yet found (ground truth: it looks like
    /// the wall around it). Only reachable through [`crate::World::ground_truth`] outside the
    /// rules, **for developer tools only**.
    pub fn secret_at(&self, p: Pos) -> Option<&Secret> {
        self.secrets.get(&p)
    }

    /// Whether `p` is a sealed room's breach still standing: the wall a
    /// greater treasure room is guaranteed to open by, found or not. Ground truth.
    pub fn breach_at(&self, content: &Content, p: Pos) -> bool {
        self.rooms.iter().any(|r| r.breach == Some(p)) && !self.is_walkable(content, p)
    }

    /// The sealed rooms' breaches the player has found on this level, by position.
    pub fn hollows(&self) -> &BTreeSet<Pos> {
        &self.hollows
    }

    /// The hidden location at `p`, if one is there and not yet revealed (ground truth: the cell
    /// is the plain terrain it shows). Only reachable through [`crate::World::ground_truth`]
    /// outside the rules, **for developer tools only**.
    pub fn hidden_at(&self, p: Pos) -> Option<&HiddenLocation> {
        self.hidden.get(&p)
    }

    /// Blood of `color` lands here at `now`: on a cell whose terrain holds it, it adds to the
    /// stain there; water, lava, and the like take none.
    pub(crate) fn stain(&mut self, content: &Content, spatter: Spatter, color: Rgb, now: GameTime) {
        let holds = (self.terrain.get(spatter.at)).is_some_and(|t| content.terrain(*t).stains);
        // No blood lands on a frozen chunk of a world (`docs/design/continuous-world.md` §5.4).
        if !holds || spatter.amount == 0 || !self.in_focus(spatter.at) {
            return;
        }
        let Spatter { at, amount, face } = spatter;
        self.blood
            .entry(at)
            .and_modify(|s| s.add(amount, color, now, face))
            .or_insert_with(|| Stain::new(amount, color, now, face));
    }

    /// Char of `colors` lands here at `now` ([`crate::scorch`]): on a cell whose
    /// terrain holds stains, it adds to the char there; water, lava, and the like take none.
    pub(crate) fn char(
        &mut self,
        content: &Content,
        burn: Burn,
        colors: CharColors,
        now: GameTime,
    ) {
        let holds = (self.terrain.get(burn.at)).is_some_and(|t| content.terrain(*t).stains);
        // No char lands on a frozen chunk of a world (`docs/design/continuous-world.md` §5.4).
        if !holds || burn.amount == 0 || !self.in_focus(burn.at) {
            return;
        }
        let old = self.scorch.get(&burn.at).copied();
        self.scorch
            .insert(burn.at, scorch::add(old, burn, colors, now));
    }

    /// Replaces the pile at `p`; an empty pile removes it. Never where the chunk is not loaded:
    /// the pile stored there would replace it.
    pub(crate) fn set_pile(&mut self, p: Pos, pile: Vec<Stack>) {
        let loaded = self.chunks.is_empty() || self.terrain.get(p).is_some();
        debug_assert!(pile.is_empty() || loaded, "not loaded: {p:?}");
        if pile.is_empty() {
            self.objects.remove(&p);
        } else {
            self.objects.insert(p, pile);
        }
    }

    /// The special rooms of the level as they are now (ground truth: whether the player has been
    /// inside each). Only reachable through [`crate::World::ground_truth`], **for developer tools
    /// only**; the player knows the rooms they have entered
    /// ([`crate::perception::PerceptionView::room`]).
    pub fn rooms(&self) -> &[SpecialRoom] {
        &self.rooms
    }

    /// The shops of the level as they are now (ground truth: how each keeper stands). Only
    /// reachable through [`crate::World::ground_truth`], **for developer tools only**; the player knows a shop by what they see of it
    /// ([`crate::perception::PerceptionView::shop_at`]).
    pub fn shops(&self) -> &[Shop] {
        &self.shops
    }

    /// The special rooms, to change what is kept of each (entered, glimpsed, a hoard's count):
    /// never where one lies, which only [`Self::add_room`] and [`Self::remove_room`] change.
    pub(crate) fn rooms_mut(&mut self) -> &mut [SpecialRoom] {
        &mut self.rooms
    }

    /// Adds `room`, which overlaps none of the level's.
    pub(crate) fn add_room(&mut self, room: SpecialRoom) {
        (self.room_index).add(&self.terrain, self.rooms.len(), &room);
        self.rooms.push(room);
    }

    /// Removes the `i`th room.
    pub(crate) fn remove_room(&mut self, i: usize) -> SpecialRoom {
        let room = self.rooms.remove(i);
        self.index_rooms();
        room
    }

    /// Makes the room index afresh from the rooms: as the level is made or read back.
    pub(crate) fn index_rooms(&mut self) {
        self.room_index = super::room_index::RoomIndex::of(&self.terrain, &self.rooms);
    }

    /// Whether the room index is the one the rooms make afresh (debug builds' check).
    #[cfg(any(debug_assertions, test))]
    pub(crate) fn rooms_indexed(&self) -> bool {
        self.room_index.matches(&self.terrain, &self.rooms)
    }

    /// The special room at `p`, if any.
    #[inline]
    pub(crate) fn room_at(&self, p: Pos) -> Option<&SpecialRoom> {
        self.room_index.at(p).map(|i| &self.rooms[i])
    }

    /// The effect that covers the whole place `p` is in, if one does (ground truth; the player is
    /// told of it on arrival).
    pub fn pervading_at(&self, p: Pos) -> Option<RoomEffectId> {
        self.record_at(p).pervading
    }

    /// What the special rooms do at `p`: the effect of the room there,
    /// then its place's. The one question the rules ask of special rooms (light, creature sight,
    /// noise, regeneration, creatures that shun a sanctuary). [`crate::World::effects_at`] asks
    /// it of any level.
    pub(crate) fn effects_at<'c>(&self, content: &'c Content, p: Pos) -> Here<'c> {
        let level = self.pervading_at(p).map(|id| content.room_effect(id));
        if self.rooms.is_empty() {
            return Here { room: None, level };
        }
        let room = self.room_at(p).map(|r| content.room_effect(r.effect));
        Here { room, level }
    }

    /// The glow the special rooms add at `p` (a sanctuary's), lighting it like ambient light.
    pub(crate) fn room_glow(&self, content: &Content, p: Pos) -> Light {
        self.effects_at(content, p).glow()
    }

    /// Opaque cells block sight. Out-of-bounds counts as opaque.
    pub(crate) fn is_opaque(&self, content: &Content, p: Pos) -> bool {
        self.terrain
            .get(p)
            .is_none_or(|t| !content.terrain(*t).transparent)
    }

    pub(crate) fn is_walkable(&self, content: &Content, p: Pos) -> bool {
        self.terrain
            .get(p)
            .is_some_and(|t| content.terrain(*t).walkable)
    }

    /// Whether a door, closed or open, is at `p` ([`crate::content::TerrainDef::is_door`]).
    pub(crate) fn is_door(&self, content: &Content, p: Pos) -> bool {
        self.terrain
            .get(p)
            .is_some_and(|t| content.terrain(*t).is_door())
    }

    /// Whether a closed door is at `p` ([`crate::content::TerrainDef::is_closed_door`]): a
    /// companion's nose smells through one (`world/allies/companion.rs`).
    pub(crate) fn is_closed_door(&self, content: &Content, p: Pos) -> bool {
        self.terrain
            .get(p)
            .is_some_and(|t| content.terrain(*t).is_closed_door())
    }

    /// Whether a shut chest is at `p` ([`crate::content::TerrainDef::is_shut_chest`]).
    pub(crate) fn is_shut_chest(&self, content: &Content, p: Pos) -> bool {
        self.terrain
            .get(p)
            .is_some_and(|t| content.terrain(*t).is_shut_chest())
    }

    /// The stairs at `p`: on the record of the place `p` is in ([`LevelState::record_at`]: a
    /// chunk's on a world-sized level, where its square was stamped with them).
    pub(crate) fn stairs_at(&self, p: Pos) -> Option<&StairsLink> {
        self.record_at(p).stairs.iter().find(|s| s.pos == p)
    }

    /// Every staircase of the whole level ([`LevelState::records`]).
    pub(crate) fn stairs(&self) -> impl Iterator<Item = &StairsLink> {
        self.records().flat_map(|r| &r.stairs)
    }

    /// Whether every terrain, light, object, room effect, and trap id is valid for `content`,
    /// the memory is the terrain's size (checked as it is read: `terrain.rs`), and the special
    /// rooms are well formed and apart
    /// (a guard for loaded saves).
    pub(crate) fn ids_valid_for(&self, content: &Content) -> bool {
        let effects = content.room_effects().defs().len();
        let rooms_ok = self.rooms.iter().enumerate().all(|(i, r)| {
            usize::from(r.effect.0) < effects
                && r.is_valid_within(self.width(), self.height())
                && self.rooms[..i].iter().all(|o| !o.overlaps(r))
        }) && (self.records())
            .all(|r| r.pervading.is_none_or(|e| usize::from(e.0) < effects));
        let terrain = content.terrain_defs().len();
        let lights = content.light_presets().len();
        let traps = content.trap_defs().len();
        let known = |t: &TerrainId| usize::from(t.0) < terrain;
        let statues = self.statues.values().map(|s| &s.holds);
        let held = self.chests.values().map(|c| &c.holds).chain(statues);
        let piles = (self.objects.values().chain(self.object_memory.values())).chain(held);
        let mut trap_kinds =
            (self.traps.values().map(|t| t.kind)).chain(self.trap_memory.values().copied());
        let water = |t: &TerrainId| known(t) && content.terrain(*t).freeze.is_some();
        self.terrain.iter().all(|(_, t)| known(t))
            && self.terrain.outdated().all(known)
            && self.lights.values().all(|l| usize::from(l.0) < lights)
            && self.fires.values().all(|f| usize::from(f.light.0) < lights)
            && piles.flatten().all(|s| s.is_valid_for(content))
            && rooms_ok
            && trap_kinds.all(|t| usize::from(t.0) < traps)
            && (self.ice.iter()).all(|(p, i)| water(&i.water) && self.terrain.in_bounds(*p))
            && (self.shops.iter()).all(|s| s.is_valid_for(content, self.width(), self.height()))
            && (self.hidden.iter()).all(|(p, h)| known(&h.terrain) && self.terrain.in_bounds(*p))
            && (self.risings.iter()).all(|r| r.is_valid_for(content))
            && (self.zones.iter()).all(|z| {
                z.cells.iter().all(|p| self.terrain.in_bounds(*p))
                    && z.light.is_none_or(|l| usize::from(l.0) < lights)
            })
            && (self.webs.iter())
                .all(|(p, w)| self.terrain.in_bounds(*p) && w.under.is_none_or(|t| known(&t)))
            && (self.burning.iter()).all(|(p, b)| self.terrain.in_bounds(*p) && known(&b.from))
            && (self.catching.iter()).all(|(p, _)| !self.burning.contains_key(p))
            && (self.burn_due.iter())
                .all(|(_, p)| self.burning.contains_key(p) || self.catching.contains_key(p))
            && (self.chests.keys()).all(|p| self.terrain.in_bounds(*p))
            && (self.statues.iter())
                .all(|(p, s)| self.terrain.in_bounds(*p) && s.is_valid_for(content))
    }
}

/// Serde adapter: a world's chunk records as a list of `[{y, x}, record]` pairs in chunk order
/// (JSON object keys must be strings).
mod by_chunk {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        map: &BTreeMap<Chunk, ChunkRecord>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<BTreeMap<Chunk, ChunkRecord>, D::Error> {
        let pairs: Vec<(Chunk, ChunkRecord)> = Vec::deserialize(d)?;
        Ok(pairs.into_iter().collect())
    }
}

/// Serde adapter: JSON object keys must be strings, so maps by position (placed lights, flow,
/// piles) are written as a list of `[{x, y}, value]` pairs in position order.
pub(in crate::world) mod by_pos {
    use super::*;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer, V: Serialize>(
        map: &BTreeMap<Pos, V>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.collect_seq(map.iter())
    }

    pub fn deserialize<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
        d: D,
    ) -> Result<BTreeMap<Pos, V>, D::Error> {
        let pairs: Vec<(Pos, V)> = Vec::deserialize(d)?;
        Ok(pairs.into_iter().collect())
    }
}
