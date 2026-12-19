//! Special rooms (`assets/data/room_effects/`): a room of a generated level, or an area a
//! hand-made level marks, that asks the player for a choice or holds a rare reward.
//!
//! An effect ([`RoomEffectDef`]) may add a glow ([`RoomEffectDef::glow`]: a sanctuary's), speed
//! up regeneration ([`RoomEffectDef::regen`]) and mana's ([`RoomEffectDef::mana_regen`]), keep
//! creatures hostile to the player out ([`RoomEffectDef::shunned`]), fill itself with sleepers
//! ([`RoomEffectDef::swarm`]), hold a tempting hoard ([`RoomEffectDef::hoard`]), raise the dead
//! killed inside ([`RoomEffectDef::rise`]; Consecrate lifts an [`RoomEffectDef::unholy`] one),
//! offer something beside its feature ([`RoomEffectDef::offers`]), lay items on its floor
//! ([`RoomEffectDef::loot`]), or hide treasure ([`RoomEffectDef::treasure`]). A level file (or
//! Defile) may cover a whole level with one. The rules ask one question,
//! [`crate::World::effects_at`] (inside the core, the level state's `effects_at`), and fold what
//! it returns, a [`Here`]: the room's effect and the level's.
//!
//! Which effect a generated floor gets is drawn by the effects' own `weight`s (a dungeon may
//! favour some with fixed shares and ban others: `content/dungeon.rs`), then tried in its rooms
//! until one is eligible ([`RoomEffectDef::eligible`]; `mapgen/special.rs`).
//!
//! Where a special room lies is a [`SpecialRoom`]: a rectangle (a room of the rooms generator, an
//! area of a level file) or a blob of cells (a cave's), kept in the level's state with whether
//! the player has been inside yet.
//!
//! Without the file there are no special rooms.

use super::room_cave::{Cave, Dwellers, DwellersSpec};
use super::room_lore::{LootSpec, RoomLoot};
use super::room_treasury::{Sealed, SecretDoors, Treasury};
use super::{ContentError, ItemClassId, LightId, OutcomeTables, TerrainDef, TerrainId};
use crate::alignment::Alignment;
use crate::geom::Pos;
use crate::light::Light;
use crate::temperature::Temperature;
use crate::time::Duration;
use crate::wealth::Purse;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Index of an effect in [`RoomEffects::defs`]; assigned in file order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RoomEffectId(pub u8);

/// The most effects there can be: [`RoomEffectId`] is a `u8`.
pub const MAX_EFFECTS: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomEffectFile {
    /// Percent per room (or cave chamber) of a generated level (default 0); set in at most one
    /// file of the table.
    chance: Option<u8>,
    /// At most this many special rooms a generated level (default 1); the same.
    per_level: Option<u8>,
    #[serde(default)]
    effect: Vec<RoomEffectSpec>,
}

fn one() -> u8 {
    1
}

fn hundred() -> u16 {
    100
}

fn ten() -> u8 {
    10
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomEffectSpec {
    id: String,
    name: String,
    mark: char,
    enter: String,
    #[serde(default = "ten")]
    weight: u8,
    near: Option<String>,
    pervade: Option<String>,
    #[serde(default)]
    min_cells: u16,
    max_cells: Option<u16>,
    #[serde(default)]
    glow: Light,
    #[serde(default = "hundred")]
    regen: u16,
    #[serde(default = "hundred")]
    mana_regen: u16,
    #[serde(default)]
    shunned: bool,
    swarm: Option<Swarm>,
    #[serde(default)]
    temperature: i8,
    hoard: Option<Treasure>,
    rise: Option<RiseSpec>,
    #[serde(default)]
    unholy: bool,
    feature: Option<String>,
    sides: Option<BTreeMap<Alignment, String>>,
    offers: Option<OffersSpec>,
    dressing: Option<DressingSpec>,
    loot: Option<LootSpec>,
    secret_doors: Option<SecretDoors>,
    sealed: Option<Sealed>,
    treasure: Option<Treasury>,
    arrive: Option<String>,
    cave: Option<Cave>,
    dwellers: Option<DwellersSpec>,
}

/// `dressing = { terrain = "weapon_rack", per_cells = 10, most = 4 }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DressingSpec {
    terrain: String,
    per_cells: u16,
    most: u8,
}

/// A room's dressing (an armoury's weapon racks, a workshop's
/// benches): pieces of terrain generators stand along its walls (`mapgen/dress.rs`), one per
/// `per_cells` floor cells, at least one and at most `most`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dressing {
    /// Transparent and not walkable, not stairs or a door (as a feature).
    pub terrain: TerrainId,
    pub per_cells: u16,
    pub most: u8,
}

impl Dressing {
    /// How many pieces a room of `cells` floor cells gets.
    pub fn pieces(&self, cells: usize) -> usize {
        (cells / usize::from(self.per_cells)).clamp(1, usize::from(self.most))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OffersSpec {
    pray: Option<String>,
    temper: Option<bool>,
    drink: Option<String>,
}

/// An ability a place offers beside its feature (the abilities menu's
/// *Here* group, [`crate::ability::Ability::Pray`], [`crate::ability::Ability::Drink`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Offer {
    /// Pray at an old altar.
    Pray,
    /// Work a carried metal weapon or armour at a forge's anvil.
    Temper,
    /// Drink at a healing spring.
    Drink,
}

impl Offer {
    /// Its id in data (`offers = { pray = "..." }`).
    pub const fn id(self) -> &'static str {
        match self {
            Offer::Pray => "pray",
            Offer::Temper => "temper",
            Offer::Drink => "drink",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RiseSpec {
    faction: String,
    after: String,
}

/// A cursed room's risings (`rise = { faction = "undead", after = "2m" }`;
/// `world/fixtures/curse.rs`): a creature not of `faction` that dies inside and leaves a corpse
/// rises from it as a creature of `faction` `after` its death.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rise {
    /// The faction (an id in `data/factions/`) the dead rise as, and that never rises
    /// (checked once the factions load, [`RoomEffects::check_factions`]).
    pub faction: String,
    /// How long after the death.
    pub after: Duration,
}

/// A tempting hoard's numbers (`hoard = { items = 3, ... }`): the
/// generator lays `items` items on the room's floor (`mapgen/hoard.rs`); the first lifted seals the
/// room, locking its doors and bringing guardians (`world/fixtures/hoard.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Treasure {
    /// How many items lie in it...
    pub items: u8,
    /// ...this many item levels above the floor's.
    pub loot_level: u8,
    /// The fewest and the most guardians that come when it seals.
    pub guardians: [u8; 2],
    /// The guardians are of the level's danger plus this.
    pub danger: u8,
    /// Its coins and loose gems, rolled after its items (the purse table's `hoard` row,
    /// `data/purses.toml`); none: none.
    #[serde(default)]
    pub purse: Option<Purse>,
}

impl Treasure {
    /// The fault in these numbers, if any.
    fn check(&self) -> Result<(), String> {
        // A draw is made in the range: never empty.
        let [least, most] = self.guardians;
        if least > most {
            return Err("hoard: guardians are [least, most]".into());
        }
        if let Some(Err(m)) = self.purse.map(|p| p.check()) {
            return Err(format!("hoard.purse: {m}"));
        }
        Ok(())
    }
}

/// A teeming den's numbers (`swarm = { per_cells = 4, ... }`): the
/// generator fills such a room with sleepers of the floor's danger and their hoard
/// (`mapgen/den.rs`); they wake by noise, a blow, or a cry (`world/creatures/den.rs`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Swarm {
    /// One sleeper for this many floor cells of the room...
    pub per_cells: u16,
    /// ...but at least this many...
    pub min: u16,
    /// ...and at most this many.
    pub max: u16,
    /// A noise wakes a sleeper when it hears it at this stage or louder (`"loud"`).
    pub wake: crate::noise::Volume,
    /// How loud a waking sleeper's cry is where it lies.
    pub cry: u16,
    /// The hoard's items are this many item levels above the floor's.
    pub loot_level: u8,
    /// Percent chances that a den is themed: all of one creature type, or all of one faction.
    #[serde(default)]
    pub themes: Themes,
    /// Its hoard holds one thing for this many sleepers, at least one.
    pub per_sleepers: u16,
    /// Its hoard's coins and loose gems, rolled after its items (the purse table's `den` row,
    /// `data/purses.toml`); none: none.
    #[serde(default)]
    pub purse: Option<Purse>,
    /// The den's own population (creature ids, families by their own id: an armoury's
    /// `animated_blade`): its sleepers are drawn only among these, whatever the branch's
    /// population, hostile or not, and no stray; empty: the branch's. Resolved once the
    /// creatures load ([`RoomEffects::resolve_populations`]) into [`Swarm::kinds`].
    #[serde(default)]
    pub population: Vec<String>,
    /// `population` resolved.
    #[serde(skip)]
    pub kinds: Vec<super::CreatureId>,
    /// Its sleepers are drawn this many dangers deeper than the floor's (0 to
    /// [`MAX_DEN_DANGER`]).
    #[serde(default)]
    pub danger: u8,
}

/// A den's themes (`themes = { kind = 10, faction = 20 }`): percents, at most 100 together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Themes {
    /// A warren: every sleeper of one type.
    #[serde(default)]
    pub kind: u8,
    /// A tribe: every sleeper of one faction.
    #[serde(default)]
    pub faction: u8,
}

impl Swarm {
    /// The fault in these numbers, if any.
    fn check(&self) -> Result<(), String> {
        if self.per_cells == 0 {
            return Err("swarm: per_cells must be at least 1".into());
        }
        if self.per_sleepers == 0 {
            return Err("swarm: per_sleepers must be at least 1".into());
        }
        // `sleepers` clamps to the range: never empty.
        if self.min > self.max {
            return Err("swarm: min is at most max".into());
        }
        // Sound carries no farther than the loudest noise's reach (`noise::MAX_REACH`).
        if self.cry > crate::noise::MAX_LOUDNESS {
            return Err(format!(
                "swarm: cry is at most {}",
                crate::noise::MAX_LOUDNESS
            ));
        }
        if let Some(Err(m)) = self.purse.map(|p| p.check()) {
            return Err(format!("swarm.purse: {m}"));
        }
        Ok(())
    }

    /// How many sleepers a den of `cells` free floor cells holds: one per `per_cells`, within
    /// `min` and `max`, and never more than the cells.
    pub fn sleepers(&self, cells: usize) -> usize {
        let wanted = cells / usize::from(self.per_cells);
        wanted
            .clamp(usize::from(self.min), usize::from(self.max))
            .min(cells)
    }

    /// How many things the hoard of `sleepers` sleepers holds: one per `per_sleepers`, at
    /// least one.
    pub fn hoard(&self, sleepers: usize) -> usize {
        (sleepers / usize::from(self.per_sleepers)).max(1)
    }
}

/// What a special room does while one is inside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomEffectDef {
    pub id: String,
    /// What it is called, without an article: "echoing hall" (look mode: "in an echoing hall").
    pub name: String,
    /// Marks its cells in the `rooms` dev dump layer.
    pub mark: char,
    /// Said the first time the player enters such a room.
    pub enter: String,
    /// How often generated levels draw it against the others, where no dungeon says otherwise
    /// (1 to 100).
    pub weight: u8,
    /// Said the first time a cell of such a room comes into the player's view from outside it.
    pub near: Option<String>,
    /// Said each time the player arrives on a level it covers whole.
    pub pervade: Option<String>,
    /// Drawn only for a room of at least this many floor cells.
    pub min_cells: u16,
    /// Drawn only for a room of at most this many floor cells.
    pub max_cells: Option<u16>,
    /// Light added over the room, like ambient light (a sanctuary's warm glow).
    pub glow: Light,
    /// Percent of the usual pace at which hit points come back inside.
    pub regen: u16,
    /// Percent of the usual pace at which mana comes back inside.
    pub mana_regen: u16,
    /// Creatures hostile to the player do not step into it.
    pub shunned: bool,
    /// A teeming den's numbers: generators fill such a room with sleepers and their hoard.
    pub swarm: Option<Swarm>,
    /// Degrees Celsius added to the level's temperature inside (a hearth-warmed room's +12);
    /// `WorldState::temperature_at` is the one place it is read.
    pub temperature: i8,
    /// A tempting hoard's numbers: generators lay its items, and lifting them seals the room.
    pub hoard: Option<Treasure>,
    /// The one cell of terrain generators place in such a room (an old altar), at the free
    /// floor cell nearest its middle; not walkable.
    pub feature: Option<TerrainId>,
    /// Whether such a room has a hidden side (good, neutral, or evil; drawn at generation), and
    /// the light its feature gives for each (`None`: the feature terrain's own). Resolved after
    /// the lights ([`RoomEffects::resolve_places`]).
    pub sides: Option<[Option<LightId>; 3]>,
    /// What it offers beside its feature, and the outcome table that draws it (an id in
    /// `data/outcomes/`, checked once those are loaded; none for Temper, which has its own rules,
    /// `data/rules/temper.toml`).
    pub offers: Option<(Offer, Option<String>)>,
    /// The `sides` lights as data names them, until resolved.
    side_lights: BTreeMap<Alignment, String>,
    /// The dead killed inside rise (a cursed room's).
    pub rise: Option<Rise>,
    /// Terrain generators stand along its walls (an armoury's racks).
    pub dressing: Option<Dressing>,
    /// Consecrate lifts it for good (a cursed room).
    pub unholy: bool,
    /// The items generators lay on its floor (a scriptorium's scrolls; `mapgen/room_loot.rs`).
    /// Resolved after the objects ([`RoomEffects::resolve_loot`]).
    pub loot: Option<RoomLoot>,
    /// `loot` as data names it, until resolved.
    loot_spec: Option<LootSpec>,
    /// How its doors are hidden (a treasure room's: all of them secret; `mapgen/treasury.rs`).
    pub secret_doors: Option<SecretDoors>,
    /// Whether it has no door at all (a greater treasure room's `sealed = "dig"`: a box in the
    /// rock with its breach; `mapgen/treasury.rs`).
    pub sealed: Option<Sealed>,
    /// What generators lay inside a treasure room: chests, heaps of gold, gems.
    pub treasure: Option<Treasury>,
    /// Said on every arrival on a level with such a room the player has not entered yet (one
    /// line per effect; `world/fixtures/treasury.rs`).
    pub arrive: Option<String>,
    /// A hidden cave's: what the hidden cave step lays inside (`mapgen/hidden_cave.rs`). No
    /// generator draws such an effect for a room.
    pub cave: Option<Cave>,
    /// A hidden cave's dead (`content/room_cave.rs`).
    pub dwellers: Option<Dwellers>,
}

impl RoomEffectDef {
    /// Its name with an article: "an armoury", "a sanctuary".
    pub fn with_article(&self) -> String {
        format!("{} {}", crate::text::article(&self.name), self.name)
    }

    /// Whether a room of `cells` floor cells may get it. Every generated floor has a danger
    /// (#2067), which what a room draws reads.
    pub fn eligible(&self, cells: usize) -> bool {
        cells >= usize::from(self.min_cells)
            && self.max_cells.is_none_or(|most| cells <= usize::from(most))
    }

    /// Whether it may cover a whole level (a level file's `effect`, Defile's): it has its
    /// `pervade` line, creatures do not shun it (a level hostiles shun is broken), and nothing of
    /// it is laid in one room.
    pub fn can_pervade(&self) -> bool {
        !self.shunned
            && self.swarm.is_none()
            && self.hoard.is_none()
            && self.feature.is_none()
            && self.dressing.is_none()
            && self.loot_spec.is_none()
            && self.secret_doors.is_none()
            && self.sealed.is_none()
            && self.treasure.is_none()
            && self.arrive.is_none()
            && self.cave.is_none()
            && self.pervade.is_some()
    }

    /// The light the feature of a room of side `side` gives in place of its terrain's own, if
    /// it has one of its own.
    pub fn side_light(&self, side: Alignment) -> Option<LightId> {
        let i = Alignment::ALL.iter().position(|&a| a == side)?;
        self.sides.and_then(|lights| lights[i])
    }
}

/// What the special rooms at a cell do: the effect of the room there,
/// then the one that covers the level, folded the same way by every reader: percents multiply,
/// light added adds up, flags hold if either holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Here<'c> {
    /// The effect of the special room at the cell.
    pub room: Option<&'c RoomEffectDef>,
    /// The effect that covers the whole level.
    pub level: Option<&'c RoomEffectDef>,
}

impl<'c> Here<'c> {
    /// Each effect, the room's first.
    pub fn each(&self) -> impl Iterator<Item = &'c RoomEffectDef> {
        self.room.into_iter().chain(self.level)
    }

    /// Whether no effect holds here.
    pub fn is_none(&self) -> bool {
        self.room.is_none() && self.level.is_none()
    }

    /// The product of the effects' percents `of` (100: none).
    fn percent(&self, of: impl Fn(&RoomEffectDef) -> u16) -> u32 {
        self.each().fold(100, |p, e| p * u32::from(of(e)) / 100)
    }

    /// The light the effects add here, like ambient light.
    pub fn glow(&self) -> Light {
        self.each()
            .fold(Light::DARK, |sum, e| sum.saturating_add(e.glow))
    }

    /// Percent of the usual pace at which hit points come back here.
    pub fn regen(&self) -> u32 {
        self.percent(|e| e.regen)
    }

    /// Percent of the usual pace at which mana comes back here.
    pub fn mana_regen(&self) -> u32 {
        self.percent(|e| e.mana_regen)
    }

    /// Whether creatures hostile to the player keep out.
    pub fn shunned(&self) -> bool {
        self.each().any(|e| e.shunned)
    }

    /// The den's numbers here, if a teeming den is here (the room's, never a whole level's).
    pub fn swarm(&self) -> Option<&'c Swarm> {
        self.room.and_then(|e| e.swarm.as_ref())
    }

    /// What the effects here add to the level's temperature: their degrees, added up.
    pub fn warmth(&self) -> Temperature {
        Temperature::degrees(self.each().map(|e| i32::from(e.temperature)).sum())
    }

    /// The risings here, if the dead rise here: the room's, else the level's.
    pub fn rise(&self) -> Option<&'c Rise> {
        self.each().find_map(|e| e.rise.as_ref())
    }
}

/// The effects of `data/room_effects/` and how often generated levels get them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomEffects {
    /// Percent per room of a generated level (each of a cave's chambers) to be special.
    pub chance: u8,
    /// At most this many special rooms a generated level.
    pub per_level: u8,
    defs: Vec<RoomEffectDef>,
}

impl RoomEffects {
    /// Every effect, in file order (by [`RoomEffectId`]).
    pub fn defs(&self) -> &[RoomEffectDef] {
        &self.defs
    }

    pub fn get(&self, id: RoomEffectId) -> &RoomEffectDef {
        &self.defs[usize::from(id.0)]
    }

    pub fn id(&self, name: &str) -> Option<RoomEffectId> {
        let i = self.defs.iter().position(|d| d.id == name)?;
        Some(RoomEffectId(u8::try_from(i).ok()?))
    }

    /// Resolves what effects with a feature need of content loaded after them: the lights of
    /// their `sides` (by `light`), and the outcome tables they `offer` (in `outcomes`).
    pub(super) fn resolve_places(
        &mut self,
        outcomes: &OutcomeTables,
        light: impl Fn(&str) -> Option<LightId>,
    ) -> Result<(), ContentError> {
        let err = |m: String| ContentError::new("data/room_effects/", m);
        for def in &mut self.defs {
            if let Some((offer, Some(table))) = &def.offers
                && outcomes.get(table).is_none()
            {
                return Err(err(format!(
                    "effect `{}`: `offers.{}` names no outcome table `{table}` (data/outcomes/)",
                    def.id,
                    offer.id()
                )));
            }
            if let Some(lights) = &mut def.sides {
                for (side, name) in &def.side_lights {
                    let id = light(name).ok_or_else(|| {
                        err(format!("effect `{}`: unknown light `{name}`", def.id))
                    })?;
                    let i = Alignment::ALL.iter().position(|a| a == side).unwrap_or(0);
                    lights[i] = Some(id);
                }
            }
        }
        Ok(())
    }

    /// Resolves the effects' `loot` (`room_lore.rs`): `class` gives an item class by name.
    pub(super) fn resolve_loot(
        &mut self,
        class: impl Fn(&str) -> Option<ItemClassId>,
    ) -> Result<(), ContentError> {
        for def in &mut self.defs {
            let Some(spec) = &def.loot_spec else { continue };
            def.loot = Some(spec.resolve(&class).map_err(|m| {
                ContentError::new("data/room_effects/", format!("effect `{}`: {m}", def.id))
            })?);
        }
        Ok(())
    }

    /// Whether generated levels get special rooms at all.
    pub fn generated(&self) -> bool {
        self.chance > 0 && self.per_level > 0 && !self.defs.is_empty()
    }

    /// Checks the cursed rooms' `rise` factions against the factions loaded: each must be one.
    pub(super) fn check_factions(&self, factions: &super::Factions) -> Result<(), ContentError> {
        for def in &self.defs {
            if let Some(rise) = &def.rise
                && factions.id(&rise.faction).is_none()
            {
                return Err(ContentError::new(
                    "data/room_effects/",
                    format!(
                        "effect `{}`: rise faction `{}` is unknown",
                        def.id, rise.faction
                    ),
                ));
            }
        }
        Ok(())
    }

    /// Resolves the dens' own `swarm.population` once the creatures load: `creature` gives a
    /// name's type (a family's by its own id) and whether it is unique. Each must be a type.
    pub(super) fn resolve_populations(
        &mut self,
        creature: impl Fn(&str) -> Option<(super::CreatureId, bool)>,
    ) -> Result<(), ContentError> {
        for def in &mut self.defs {
            if let Some(dwellers) = &mut def.dwellers {
                let mut types = Vec::new();
                for (name, weight) in &dwellers.names {
                    let (id, _) = creature(name).ok_or_else(|| {
                        ContentError::new(
                            "data/room_effects/",
                            format!("effect `{}`: dweller `{name}` is unknown", def.id),
                        )
                    })?;
                    types.push((id, *weight));
                }
                dwellers.types = types;
            }
            let Some(swarm) = &mut def.swarm else {
                continue;
            };
            let mut kinds = Vec::new();
            for name in &swarm.population {
                let (id, _) = creature(name).ok_or_else(|| {
                    ContentError::new(
                        "data/room_effects/",
                        format!("effect `{}`: swarm population `{name}` is unknown", def.id),
                    )
                })?;
                kinds.push(id);
            }
            swarm.kinds = kinds;
        }
        Ok(())
    }

    /// Parses one file's `text` as the whole table (tests); `terrain` resolves a terrain's id
    /// and definition.
    #[cfg(test)]
    pub(super) fn parse<'t>(
        file: &str,
        text: &str,
        terrain: impl Fn(&str) -> Option<(TerrainId, &'t TerrainDef)>,
    ) -> Result<Self, ContentError> {
        Self::parse_table([(file, text)], terrain)
    }

    /// Parses the room effect table (`data/room_effects.toml`, `chance` and `per_level`, then a
    /// file per effect in `data/room_effects/`; `ContentFiles::table`), the effects in the
    /// table's order; `terrain` resolves a terrain's id and definition.
    pub(super) fn parse_table<'a, 't>(
        files: impl IntoIterator<Item = (&'a str, &'a str)>,
        terrain: impl Fn(&str) -> Option<(TerrainId, &'t TerrainDef)>,
    ) -> Result<Self, ContentError> {
        let mut chance: Option<(&str, u8)> = None;
        let mut per_level: Option<(&str, u8)> = None;
        let mut specs: Vec<(&str, RoomEffectSpec)> = Vec::new();
        for (file, text) in files {
            let err = |m: String| ContentError::new(file, m);
            let parsed: RoomEffectFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
            for (key, value, set) in [
                ("chance", parsed.chance, &mut chance),
                ("per_level", parsed.per_level, &mut per_level),
            ] {
                let Some(value) = value else { continue };
                if let Some((first, _)) = set {
                    return Err(err(format!("`{key}` is set in {first} too")));
                }
                *set = Some((file, value));
            }
            specs.extend(parsed.effect.into_iter().map(|spec| (file, spec)));
        }
        if specs.len() > MAX_EFFECTS {
            return Err(ContentError::new(
                "data/room_effects/",
                format!("at most {MAX_EFFECTS} effects"),
            ));
        }
        let mut defs: Vec<RoomEffectDef> = Vec::new();
        let mut paths: Vec<&str> = Vec::new();
        for (file, spec) in specs {
            let err = |m: String| ContentError::new(file, m);
            let bad = |m: String| err(format!("effect `{}`: {m}", spec.id));
            if let Some(at) = defs.iter().position(|d| d.id == spec.id) {
                return Err(super::duplicate_id("effect", &spec.id, file, paths[at]));
            }
            if spec.max_cells.is_some_and(|most| most < spec.min_cells) {
                return Err(bad("max_cells is below min_cells".into()));
            }
            if let Some(treasure) = &spec.treasure {
                treasure.check().map_err(bad)?;
            }
            if let Some(cave) = &spec.cave {
                cave.check().map_err(bad)?;
            }
            if spec.cave.is_some() != spec.dwellers.is_some()
                || (spec.cave.is_some() && spec.sealed.is_none())
            {
                return Err(bad(
                    "a hidden cave has `cave`, `dwellers`, and `sealed = \"dig\"`, all three"
                        .into(),
                ));
            }
            let dwellers = spec
                .dwellers
                .map(DwellersSpec::resolve)
                .transpose()
                .map_err(bad)?;
            if spec.sealed.is_some() && spec.secret_doors.is_some() {
                return Err(bad(
                    "a `sealed` room has no door to hide: not both `sealed` and `secret_doors`"
                        .into(),
                ));
            }
            let rise = match &spec.rise {
                Some(r) => {
                    let after: Duration = r.after.parse().map_err(|e: String| bad(e))?;
                    Some(Rise {
                        faction: r.faction.clone(),
                        after,
                    })
                }
                None => None,
            };
            let feature = match &spec.feature {
                Some(name) => {
                    let (id, _) =
                        terrain(name).ok_or_else(|| bad(format!("unknown terrain `{name}`")))?;
                    Some(id)
                }
                None => None,
            };
            let dressing = match &spec.dressing {
                Some(d) => {
                    let (id, _) = terrain(&d.terrain)
                        .ok_or_else(|| bad(format!("unknown terrain `{}`", d.terrain)))?;
                    // `Dressing::pieces` divides by `per_cells` and clamps from 1 to `most`.
                    if d.per_cells == 0 || d.most == 0 {
                        return Err(bad("dressing: per_cells and most are at least 1".into()));
                    }
                    Some(Dressing {
                        terrain: id,
                        per_cells: d.per_cells,
                        most: d.most,
                    })
                }
                None => None,
            };
            let offers = match &spec.offers {
                Some(OffersSpec {
                    pray,
                    temper,
                    drink,
                }) => {
                    let tables = [(Offer::Pray, pray), (Offer::Drink, drink)];
                    let named: Vec<(Offer, Option<String>)> = (tables.into_iter())
                        .filter_map(|(offer, table)| Some((offer, Some(table.clone()?))))
                        .chain((*temper == Some(true)).then_some((Offer::Temper, None)))
                        .collect();
                    match <[_; 1]>::try_from(named) {
                        Ok([one]) => Some(one),
                        Err(named) if named.is_empty() => {
                            return Err(bad("`offers` names nothing".into()));
                        }
                        Err(_) => return Err(bad("`offers` names one thing".into())),
                    }
                }
                None => None,
            };
            if (offers.is_some() || spec.sides.is_some()) && feature.is_none() {
                return Err(bad("`offers` and `sides` need a `feature`".into()));
            }
            if let Some(swarm) = &spec.swarm {
                swarm.check().map_err(bad)?;
            }
            if let Some(loot) = &spec.loot {
                loot.check().map_err(bad)?;
            }
            if let Some(hoard) = &spec.hoard {
                hoard.check().map_err(bad)?;
            }
            let def = RoomEffectDef {
                id: spec.id,
                name: spec.name,
                mark: spec.mark,
                enter: spec.enter,
                weight: spec.weight,
                near: spec.near,
                pervade: spec.pervade,
                min_cells: spec.min_cells,
                max_cells: spec.max_cells,
                glow: spec.glow,
                regen: spec.regen,
                mana_regen: spec.mana_regen,
                shunned: spec.shunned,
                swarm: spec.swarm,
                temperature: spec.temperature,
                hoard: spec.hoard,
                feature,
                sides: spec.sides.as_ref().map(|_| [None; 3]),
                offers,
                side_lights: spec.sides.unwrap_or_default(),
                rise,
                unholy: spec.unholy,
                dressing,
                loot: None,
                loot_spec: spec.loot,
                secret_doors: spec.secret_doors,
                sealed: spec.sealed,
                treasure: spec.treasure,
                arrive: spec.arrive,
                cave: spec.cave,
                dwellers,
            };
            defs.push(def);
            paths.push(file);
        }
        Ok(Self {
            chance: chance.map_or(0, |(_, c)| c),
            per_level: per_level.map_or_else(one, |(_, p)| p),
            defs,
        })
    }
}

/// Where a special room lies on a level, and whether the player has been inside it: a rectangle
/// (a room of the rooms generator with its walls and doors, an area of a level file), or a blob of
/// cells (a cave chamber with the rock around it). Kept in the level's state (saved).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialRoom {
    pub effect: RoomEffectId,
    /// Corners of the box around it, inclusive.
    pub min: Pos,
    pub max: Pos,
    /// Its cells, sorted; empty when it is the whole box.
    #[serde(default)]
    cells: Vec<Pos>,
    /// Whether the player has been inside it: they were told what it is, and look mode names it.
    #[serde(default)]
    pub entered: bool,
    /// Whether the player has seen a cell of it (its `near` line was said, if it has one).
    #[serde(default)]
    pub glimpsed: bool,
    /// Whether a tempting hoard has sealed it: its doors locked, its guardians come.
    #[serde(default)]
    pub sealed: bool,
    /// Its hidden side, for a room whose effect has `sides` (an old altar's): good,
    /// neutral, or evil. Never told in words.
    #[serde(default)]
    pub side: Option<Alignment>,
    /// The wall cell of a room with no door (a greater treasure room's, `sealed = "dig"`) that is
    /// guaranteed to open it when broken: on its rim, beside a cell reached from the up staircase
    /// and a walkable cell of the room. Found by searching (a hollow wall). Ground truth.
    #[serde(default)]
    pub breach: Option<Pos>,
}

impl SpecialRoom {
    /// The rectangle from `min` to `max`, inclusive.
    pub fn rect(effect: RoomEffectId, min: Pos, max: Pos) -> Self {
        Self {
            effect,
            min,
            max,
            cells: Vec::new(),
            entered: false,
            glimpsed: false,
            sealed: false,
            side: None,
            breach: None,
        }
    }

    /// Moves it by `by`: a level's room, stamped into its chunk of a world
    /// (`world/turn/stamp.rs`).
    pub(crate) fn shift(&mut self, by: Pos) {
        let moved = |p: Pos| Pos::new(p.x + by.x, p.y + by.y);
        self.min = moved(self.min);
        self.max = moved(self.max);
        self.cells.iter_mut().for_each(|p| *p = moved(*p));
        self.breach = self.breach.map(moved);
    }

    /// The cells `cells` (at least one).
    pub fn blob(effect: RoomEffectId, mut cells: Vec<Pos>) -> Self {
        cells.sort();
        cells.dedup();
        let (min, max) = cells.iter().fold(
            (Pos::new(i32::MAX, i32::MAX), Pos::new(i32::MIN, i32::MIN)),
            |(lo, hi), p| {
                (
                    Pos::new(lo.x.min(p.x), lo.y.min(p.y)),
                    Pos::new(hi.x.max(p.x), hi.y.max(p.y)),
                )
            },
        );
        Self {
            effect,
            min,
            max,
            cells,
            entered: false,
            glimpsed: false,
            sealed: false,
            side: None,
            breach: None,
        }
    }

    pub fn contains(&self, p: Pos) -> bool {
        let boxed =
            (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y);
        boxed && (self.cells.is_empty() || self.cells.binary_search(&p).is_ok())
    }

    /// Every cell of it, in position order.
    pub fn cells(&self) -> Vec<Pos> {
        if !self.cells.is_empty() {
            return self.cells.clone();
        }
        (self.min.x..=self.max.x)
            .flat_map(|x| (self.min.y..=self.max.y).map(move |y| Pos::new(x, y)))
            .collect()
    }

    /// Whether it is well formed within a `width` × `height` level: a box inside it, blob cells
    /// sorted, distinct, and inside the box (a guard for loaded saves).
    pub(crate) fn is_valid_within(&self, width: i32, height: i32) -> bool {
        let inside = |p: Pos| (0..width).contains(&p.x) && (0..height).contains(&p.y);
        let boxed = |p: &Pos| {
            (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
        };
        inside(self.min)
            && inside(self.max)
            && self.min.x <= self.max.x
            && self.min.y <= self.max.y
            && self.cells.windows(2).all(|w| w[0] < w[1])
            && self.cells.iter().all(boxed)
    }

    /// Whether it shares a cell with `other`.
    pub fn overlaps(&self, other: &SpecialRoom) -> bool {
        let boxes = self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y;
        boxes && self.cells().into_iter().any(|p| other.contains(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> TerrainDef {
        crate::content::Content::builtin()
            .expect("content")
            .terrain_defs()[1]
            .clone()
    }

    const WELL: &str = "[[effect]]\nid = \"well\"\nname = \"healing well\"\nmark = \"w\"\n\
                        enter = \"Calm.\"\nregen = 300\n";

    #[test]
    fn effects_parse_with_their_defaults() {
        let text = format!("chance = 7\n{WELL}");
        let effects = RoomEffects::parse("e.toml", &text, |_| None).expect("valid");
        assert_eq!((effects.chance, effects.per_level), (7, 1));
        let e = effects.get(RoomEffectId(0));
        assert_eq!(
            (e.regen, e.mana_regen, e.weight, e.min_cells),
            (300, 100, 10, 0)
        );
        assert_eq!((e.glow, e.shunned), (Light::DARK, false));
        assert_eq!((&e.near, &e.pervade, e.max_cells), (&None, &None, None));
        assert_eq!(effects.id("well"), Some(RoomEffectId(0)));
        assert_eq!(e.with_article(), "a healing well");
        assert!(effects.generated());
        let none = RoomEffects::parse("e.toml", WELL, |_| None).expect("valid");
        assert!(!none.generated(), "no chance, no generated rooms");
        let text = format!("{WELL}min_cells = 16\nmax_cells = 40\n");
        let sized = RoomEffects::parse("e.toml", &text, |_| None).expect("valid");
        let e = sized.get(RoomEffectId(0));
        assert!(e.eligible(16) && e.eligible(40));
        assert!(!e.eligible(15) && !e.eligible(41));
    }

    #[test]
    fn bad_effects_are_refused() {
        let def = floor();
        for (text, why) in [
            (format!("{WELL}{WELL}"), "duplicate effect id"),
            (
                format!("{WELL}feature = \"lava\"\n"),
                "unknown terrain `lava`",
            ),
            (format!("{WELL}light = 30\n"), "unknown field `light`"),
            (
                format!("{WELL}min_cells = 20\nmax_cells = 10\n"),
                "max_cells is below min_cells",
            ),
        ] {
            let terrain = |name: &str| match name {
                "floor" => Some((TerrainId(1), &def)),
                _ => None,
            };
            let e = RoomEffects::parse("e.toml", &text, terrain).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn here_folds_both_effects() {
        let text = format!(
            "{WELL}glow = [10, 0, 0, 0]\n\
             [[effect]]\nid = \"b\"\nname = \"b\"\nmark = \"b\"\nenter = \"B.\"\n\
             mana_regen = 200\nglow = [5, 5, 0, 0]\nshunned = true\n"
        );
        let effects = RoomEffects::parse("e.toml", &text, |_| None).expect("valid");
        let (a, b) = (effects.get(RoomEffectId(0)), effects.get(RoomEffectId(1)));
        let none = Here::default();
        assert!(none.is_none());
        assert_eq!((none.regen(), none.mana_regen()), (100, 100));
        let both = Here {
            room: Some(a),
            level: Some(b),
        };
        assert_eq!(both.each().count(), 2);
        assert_eq!((both.regen(), both.mana_regen()), (300, 200));
        assert_eq!(both.glow(), Light::new(15, 5, 0, 0));
        assert!(both.shunned());
        let level = Here {
            room: None,
            level: Some(a),
        };
        assert!(!level.shunned());
    }

    #[test]
    fn rooms_are_boxes_or_blobs() {
        let id = RoomEffectId(0);
        let rect = SpecialRoom::rect(id, Pos::new(2, 1), Pos::new(4, 3));
        assert!(rect.contains(Pos::new(2, 1)) && rect.contains(Pos::new(4, 3)));
        assert!(!rect.contains(Pos::new(5, 3)) && !rect.contains(Pos::new(1, 2)));
        assert_eq!(rect.cells().len(), 9);
        let blob = SpecialRoom::blob(id, vec![Pos::new(6, 2), Pos::new(5, 3), Pos::new(6, 2)]);
        assert_eq!((blob.min, blob.max), (Pos::new(5, 2), Pos::new(6, 3)));
        assert!(blob.contains(Pos::new(6, 2)) && !blob.contains(Pos::new(6, 3)));
        assert_eq!(blob.cells(), vec![Pos::new(5, 3), Pos::new(6, 2)]);
        assert!(rect.is_valid_within(10, 10) && blob.is_valid_within(10, 10));
        assert!(!rect.is_valid_within(4, 10));
        assert!(!rect.overlaps(&blob));
        let touching = SpecialRoom::rect(id, Pos::new(4, 3), Pos::new(5, 3));
        assert!(rect.overlaps(&touching) && blob.overlaps(&touching));
        let json = serde_json::to_string(&rect).expect("serializes");
        let back: SpecialRoom = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, rect);
    }
}
