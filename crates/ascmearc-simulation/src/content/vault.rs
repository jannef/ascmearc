//! Vaults (`assets/vaults/*.toml`): hand-made map pieces in the level-file format that generators
//! stamp into generated levels where they fit.
//!
//! A vault is a rectangle copied verbatim: terrain, placed lights, objects, traps, chests, and
//! creatures with their patrols. A dungeon vault's chests are of the floor's item level (no
//! `chest` level or band of their own, no mimic), and one given no `objects` is filled by its
//! band's loot table when the level is made (`mapgen/chest.rs::fill_vaults`). Its outer edge must be solid (non-walkable terrain such as walls) except for its
//! **entrances**: doors on the edge, never on a corner. Generators join every entrance to the rest
//! of the level. A vault has no stairs and no player start. The one exception is a layer boss's lair: one `>`, its
//! [`Vault::down`], which the stamp lays as plain floor and the level keeps hidden until the boss
//! dies (`world/levels/layer_boss.rs`); only a vault an endless branch's boss row names may have it.
//! Its author places the keys to its locks. A legend's `loot` is
//! rolled when it is stamped: a grade, or a grade among item classes (`magic/loot.rs`, [`LootCell`]),
//! at the floor's item level. A legend's `monsters` draws creatures at the floor's danger
//! ([`VaultMonsters`], `mapgen/population.rs`), on top of its population and outside the cap.
//!
//! [`LootCell`]: crate::magic::LootCell
//! [`VaultMonsters`]: super::VaultMonsters
//!
//! A vault of kind `outdoor` (ruins for the local areas of the overworld) is stamped onto open
//! ground instead of into rock: its `void` cells (the default legend's space) are the local
//! area's own ground, and every open cell on its edge (walkable, a door, or void) is an entrance.
//! Dungeon generators use only dungeon vaults, local areas only outdoor ones.
//!
//! Where a dungeon vault stamps ([`Vault::stamps_on`]): a shared one (`assets/vaults/`) in every
//! branch, a campaign's (`campaigns/<id>/vaults/`) only in that campaign's branches, and one whose
//! file names `dungeons` (branch ids, or branch levels such as `"cealdhlaw:2"`) only there.
//! A branch level may name vaults (`vaults` in `[[dungeon.levels]]`): each is stamped on that
//! level for certain, and a vault so named ([`Vault::pinned`]) is never drawn at random.
//!
//! A vault file's `danger = { from = 8 }`, `{ to = 6 }`, or both ([`DangerRange`]) keeps it to the
//! floors whose danger lies in that range (the danger the floor's pools draw at; see
//! [`Vault::suits`]): a deep vault stays deep and a shallow one shallow. It is for vaults drawn at
//! random: refused on an outdoor vault (a local area has no danger) and on one a branch level names.
//!
//! A vault drawn at random lies any of eight ways, rotated or mirrored (`vault_turn.rs`), unless
//! its file says `turns = false`, for text that depends on direction or a layout that must not
//! turn. A vault a branch level names keeps the way its file draws it.
//!
//! It is also told its size and its doors. A file's `[grow]` ([`Grow`]) names a run of columns, of
//! rows, or both, that repeats: the drawing is the smallest room, and every larger one is read from
//! the file as if it were drawn so ([`Vault::grown`]). Its `doors = 1` says how many of the doors
//! drawn it gets at any size, the rest wall ([`Vault::with_doors`]); without it, all drawn. The
//! loader refuses one with a size at which some door does not lead to all of its inside, so
//! none fails on a floor. **More room is no more loot for free** ([`Vault::shared_out`]): a pool's
//! `count` is the drawing's, and as large a share of the cells it marks in a larger room; finds
//! may not grow faster than those cells. A level that names the vault gets it as drawn.

use super::campaign::ours;
use super::dungeon::{DungeonDef, parse_branch_level};
use super::level::{LevelKind, LevelTemplate};
use super::{Content, TerrainId};
use crate::geom::{Dir, Pos};
use ascmearc_floors::{Strip, search};
use serde::Deserialize;

/// A validated vault.
#[derive(Clone, Debug)]
pub struct Vault {
    pub template: LevelTemplate,
    /// Entrance doors on the edge (outdoor vaults: every open edge cell), each with the
    /// direction leading out of the vault.
    pub entrances: Vec<(Pos, Dir)>,
    /// How many of its entrances a stamp gets (a file's `doors`; default all).
    pub doors: usize,
    /// The larger rooms it may be; none for one of a single size.
    pub grown: Vec<Vault>,
    /// The campaign whose `vaults/` it is in; `None` for a shared one.
    pub campaign: Option<String>,
    /// The branches (`"cealdhlaw"`) and branch levels (`"cealdhlaw:2"`) it stamps in; empty:
    /// every branch it may (its campaign's, or all of them for a shared vault).
    pub dungeons: Vec<String>,
    /// Named by a branch level's `vaults` ([`DungeonDef::vaults`]): stamped there for certain
    /// and never drawn at random.
    ///
    /// [`DungeonDef::vaults`]: super::DungeonDef::vaults
    pub pinned: bool,
    /// Whether a random stamp may rotate or mirror it (a file's `turns`, default true; see
    /// [`Vault::may_turn`]).
    pub turns: bool,
    /// The dangers it stamps at (a file's `danger`; default: every danger).
    pub danger: DangerRange,
    /// The lands an outdoor vault keeps to (a file's `lands`; default none, every land that
    /// names no vault of its own): a land some vault names stamps only those (farmland's barns
    /// and byres; `mapgen/local/mod.rs`'s `ruins_of`).
    pub lands: Vec<super::Landscape>,
    /// The part of a steading an outdoor vault may be (a file's `steading`; default none):
    /// `mapgen/local/steading.rs` builds its farms of them.
    pub steading: Option<SteadingPart>,
    /// Whether it is stamped as ruins in the lands (a file's `ruin`, default true): `false` keeps
    /// a steading's intact farmhouse to the steadings.
    pub ruin: bool,
    /// A lair's hidden way down: the cell of its one `>`, with the stairs' terrain (a layer
    /// boss's vault only, checked by `Content::load_dungeons`).
    pub down: Option<(Pos, TerrainId)>,
}

/// The dangers a vault drawn at random stamps at: `danger = { from = 8 }`, `{ to = 6 }`, or both,
/// each end included; neither: every danger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DangerRange {
    pub from: Option<u8>,
    pub to: Option<u8>,
}

impl DangerRange {
    /// Whether it holds `danger`.
    pub fn holds(&self, danger: u8) -> bool {
        self.from.is_none_or(|f| danger >= f) && self.to.is_none_or(|t| danger <= t)
    }

    /// Whether it narrows the dangers at all (a file gave `from` or `to`).
    pub fn is_given(&self) -> bool {
        self.from.is_some() || self.to.is_some()
    }
}

/// What part of a steading (a lone farm, `mapgen/local/steading.rs`) an outdoor vault may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SteadingPart {
    /// The farmhouse, on one side of the yard.
    House,
    /// A barn, a byre, a shed: across the yard from the house.
    Outbuilding,
}

/// The vault-only fields of a level-format file, as `level::parse_level` reads them: refused on
/// a level (`Content::load_files`), copied onto a [`Vault`].
#[derive(Debug, Default)]
pub(super) struct VaultFields {
    pub dungeons: Vec<String>,
    pub lands: Vec<super::Landscape>,
    pub steading: Option<SteadingPart>,
    pub ruin: Option<bool>,
    pub turns: Option<bool>,
    pub doors: Option<usize>,
    pub grow: Grow,
    /// A given `danger = { from, to }`; `None` for none or for a level's danger rule.
    pub danger: Option<DangerRange>,
}

/// How a vault grows (a file's `[grow]`): the columns and the rows of its map that repeat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Grow {
    columns: Option<Strip>,
    rows: Option<Strip>,
}

/// The longest side of a room that grows: more would stand on few floors, or a wrong `most` would
/// read thousands of rooms.
const LONGEST: usize = 19;

impl Grow {
    /// How many times over its strips may stand, `[across, down]`: the drawing's `[1, 1]` first.
    pub fn sizes(self) -> impl Iterator<Item = [usize; 2]> {
        let [across, down] = [self.columns, self.rows].map(|s| s.map_or(1, |s| s.most));
        (1..=down).flat_map(move |d| (1..=across).map(move |a| [a, d]))
    }

    /// The map `rows` with the strips `times` over.
    pub fn drawn(
        self,
        mut rows: Vec<Vec<char>>,
        [across, down]: [usize; 2],
    ) -> Result<Vec<Vec<char>>, String> {
        let width = rows.iter().map(Vec::len).max().unwrap_or(0);
        for (what, strip, size) in [
            ("columns", self.columns, width),
            ("rows", self.rows, rows.len()),
        ] {
            if strip.is_some_and(|s| !s.fits(size)) {
                return Err(format!(
                    "`grow`: `{what}` go `from` one `to` another, 1 to {} (inside the map's outer \
                     wall; the first is 0), and stand 2 times or more at `most`",
                    size.saturating_sub(2)
                ));
            }
            let Some(s) = strip else { continue };
            let more = (s.to - s.from + 1).saturating_mul(s.most - 1);
            let long = size.saturating_add(more);
            if long > LONGEST {
                return Err(format!(
                    "`grow`: `{what}` {} times over make it {long} long, and a room grows to \
                     {LONGEST} at most",
                    s.most
                ));
            }
        }
        if let Some(strip) = self.columns {
            for row in &mut rows {
                row.resize(width, ' ');
                *row = strip.repeat(row, across);
            }
        }
        Ok(self.rows.map_or(rows.clone(), |s| s.repeat(&rows, down)))
    }
}

impl super::table::Record for Vault {
    type Id = usize;
    const KIND: &'static str = "vault";
    fn id(&self) -> &str {
        &self.template.id
    }
}

impl Vault {
    /// Checks the vault rules for a parsed vault file.
    pub(super) fn new(mut template: LevelTemplate, content: &Content) -> Result<Self, String> {
        // A lair's one `>` (module docs); any other staircase is refused.
        let down = match template.stairs.as_slice() {
            [] => None,
            [s] if s.dir == super::terrain::StairsDir::Down
                && template.kind == LevelKind::Dungeon =>
            {
                Some((s.pos, template.terrain[s.pos]))
            }
            [s, ..] => return Err(format!("a vault cannot have stairs (at {})", s.pos)),
        };
        template.stairs.clear();
        let terrain = &template.terrain;
        let (w, h) = (terrain.width(), terrain.height());
        if w < 3 || h < 3 {
            return Err(format!("a vault must be at least 3x3, not {w}x{h}"));
        }
        if template.player_start.is_some() {
            return Err("a vault cannot have a player start".into());
        }
        if !template.rooms.is_empty() {
            return Err("a vault cannot mark special rooms".into());
        }
        if let Some(at) = template.hidden.keys().next() {
            return Err(format!("a vault cannot hide a location (at {at})"));
        }
        // A vault's chests are of the floor it is stamped on: no level or
        // band of their own, and no mimic (its type is its level).
        if let (LevelKind::Outdoor, Some(at)) = (template.kind, template.chests.keys().next()) {
            return Err(format!("an outdoor vault cannot hold chests (at {at})"));
        }
        let own_level = |c: &&crate::chest::Chest| c.level != template.item_level;
        if let Some((at, _)) = template.chests.iter().find(|(_, c)| own_level(c)) {
            return Err(format!(
                "a vault's chest is of the floor's level: no `chest` level or band (at {at})"
            ));
        }
        if let Some(spawn) = (template.creatures.iter()).find(|c| content.is_mimic(c.creature)) {
            return Err(format!(
                "a vault cannot place a mimic: its level is the floor's (at {})",
                spawn.pos
            ));
        }
        if let (LevelKind::Outdoor, Some(at)) = (template.kind, template.traps.keys().next()) {
            return Err(format!("an outdoor vault cannot have traps (at {at})"));
        }
        if let (LevelKind::Outdoor, Some(at)) = (template.kind, template.secrets.keys().next()) {
            return Err(format!(
                "an outdoor vault cannot have secret doors (at {at})"
            ));
        }
        // A monster pool is drawn at the floor's danger; a local area has none.
        if let (LevelKind::Outdoor, Some(group)) = (template.kind, template.monsters.first()) {
            return Err(format!(
                "an outdoor vault cannot draw monsters: a local area has no danger (at {})",
                group.cells[0]
            ));
        }
        // The level it is stamped into decides its temperature, and so its ice.
        if let Some(at) = template.ice.keys().next() {
            return Err(format!("a vault cannot lay ice (at {at})"));
        }
        if template.temperature.is_some() {
            return Err("a vault has no temperature of its own".into());
        }
        if !template.shops.is_empty() {
            return Err("a vault cannot have shops".into());
        }
        // It draws at the floor's danger; its own `danger` says which floors (`DangerRange`).
        if template.spawning.is_some() {
            return Err(
                "a vault has no danger rule of its own: its `danger` is `{ from, to }`, the floors it stamps on"
                    .into(),
            );
        }
        let entrances = match template.kind {
            LevelKind::Dungeon => door_entrances(&template, content)?,
            LevelKind::Outdoor => open_edges(&template, content)?,
            LevelKind::Overworld => return Err("a vault cannot be of kind `overworld`".into()),
        };
        Ok(Self {
            template,
            doors: entrances.len(),
            entrances,
            grown: Vec::new(),
            campaign: None,
            dungeons: Vec::new(),
            pinned: false,
            turns: true,
            danger: DangerRange::default(),
            lands: Vec::new(),
            steading: None,
            ruin: true,
            down,
        })
    }

    /// `larger`, a size of this drawing, with as many doors as it, and its creatures counted: as
    /// large a share of the cells that hold them, rounded down. Refuses finds that grow faster.
    pub(super) fn shared_out(&self, mut larger: Vault) -> Result<Vault, String> {
        let guards = |v: &Vault| {
            let pools = v.template.monsters.iter().map(|m| m.cells.len());
            pools.sum::<usize>() + v.template.creatures.len()
        };
        let finds = |v: &Vault| {
            let t = &v.template;
            t.loot.len() + t.objects.len() + t.chests.len()
        };
        let share = finds(self) * guards(&larger) / guards(self).max(1);
        let (found, paid) = (finds(&larger), share.max(finds(self)));
        if found > paid {
            return Err(format!(
                "`grow`: {found} finds, where its creatures' cells pay for {paid}: a strip with a \
                 find needs a creature's cell too"
            ));
        }
        let drawn = self.template.monsters.iter();
        larger.doors = self.doors;
        for (pool, drawn) in larger.template.monsters.iter_mut().zip(drawn) {
            pool.count = drawn.count * pool.cells.len() as u32 / drawn.cells.len() as u32;
        }
        Ok(larger)
    }

    /// The vault with only its entrances `kept` as doors: the others are the wall of its corner.
    pub fn with_doors(&self, kept: &[(Pos, Dir)]) -> Vault {
        let mut vault = self.clone();
        let wall = vault.template.terrain[Pos::new(0, 0)];
        vault.entrances.retain(|e| kept.contains(e));
        for (p, _) in self.entrances.iter().filter(|e| !kept.contains(e)) {
            vault.template.terrain.set(*p, wall);
        }
        vault
    }

    /// Checks what it says of its doors and its sizes, once the levels that name vaults are read:
    /// whichever doors a size of it gets, each leads to every cell inside.
    pub(super) fn check_doors(&self, content: &Content) -> Result<(), String> {
        if self.doors == self.entrances.len() && self.grown.is_empty() {
            return Ok(());
        }
        if self.is_outdoor() {
            return Err("`doors` and `grow`: an outdoor vault takes neither".into());
        }
        if !(1..=self.entrances.len()).contains(&self.doors) {
            return Err(format!(
                "`doors` is 1 to {}, the doors on the map's edge",
                self.entrances.len()
            ));
        }
        if self.pinned && self.doors < self.entrances.len() {
            return Err(
                "`doors`: a level names this vault, which then stands as drawn: draw only the \
                 doors it has"
                    .into(),
            );
        }
        for v in std::iter::once(self).chain(&self.grown) {
            let t = &v.template;
            let odd = (v.entrances.iter())
                .find(|(p, _)| t.locks.contains_key(p) || t.ground.contains_key(p));
            if let Some((p, _)) = odd.filter(|_| v.doors < v.entrances.len()) {
                return Err(format!(
                    "`doors`: the door at {p} may become wall, so it has no lock \
                     and no `ground`"
                ));
            }
            let terrain = &v.template.terrain;
            let (w, h) = (terrain.width(), terrain.height());
            let open = |p: Pos| {
                let inside = outward(p, w, h).is_none();
                inside && terrain.get(p).is_some_and(|t| content.terrain(*t).is_way())
            };
            let fronts: Vec<Pos> = (v.entrances.iter())
                .map(|(p, out)| p.step(out.opposite()))
                .collect();
            let first = fronts.iter().copied().take(1).filter(|p| open(*p));
            let joined = search::flood(w, h, first, open);
            let inside = terrain.iter().map(|(p, _)| p).filter(|p| open(*p));
            if let Some(p) = fronts.iter().copied().chain(inside).find(|p| !joined[*p]) {
                let door = v.entrances[0].0;
                return Err(format!(
                    "at {w}x{h} no way leads from the door at {door} to {p}: each door must lead \
                     to all of the inside, at every size"
                ));
            }
        }
        Ok(())
    }

    /// Whether the vault may be stamped on branch `def`'s level at `depth`: one that stamps in the
    /// branch ([`Vault::stamps_in`]), on the branch or level its `dungeons` name, if any.
    pub fn stamps_on(&self, def: &DungeonDef, depth: u32) -> bool {
        let named = |d: &String| *d == def.id || *d == def.level_id(depth);
        self.stamps_in(def) && (self.dungeons.is_empty() || self.dungeons.iter().any(named))
    }

    /// Whether the vault may be stamped on some level of branch `def`: a dungeon vault, shared or
    /// of the branch's campaign, its `dungeons` naming the branch or a level of it, if any.
    pub fn stamps_in(&self, def: &DungeonDef) -> bool {
        let named = |d: &String| d.split(':').next() == Some(&def.id);
        !self.is_outdoor()
            && ours(self.campaign.as_deref(), def.campaign.as_deref())
            && (self.dungeons.is_empty() || self.dungeons.iter().any(named))
    }

    /// Whether a floor of `danger` may draw it at random (its file's `danger`). The danger is the
    /// one the floor's pools draw at (`Content::spawning`; 0 on a floor with none), so on an
    /// endless branch past its roster's top it stays at the top's, as the draws do.
    pub fn suits(&self, danger: u8) -> bool {
        self.danger.holds(danger)
    }

    /// Checks its `dungeons` once the branches are loaded: each a branch or one of its levels,
    /// of the vault's own campaign, and never on an outdoor vault; and its `lands`, each a land,
    /// only on an outdoor vault.
    pub(super) fn check_dungeons(&self, content: &Content) -> Result<(), String> {
        if self.is_outdoor() && !self.dungeons.is_empty() {
            return Err(
                "an outdoor vault stamps in no dungeon: `dungeons` is for dungeon vaults".into(),
            );
        }
        if !self.is_outdoor() && !self.lands.is_empty() {
            return Err("`lands`: only an outdoor vault keeps to lands".into());
        }
        if let Some(not) = self
            .lands
            .iter()
            .find(|l| content.lands().get(**l).is_none())
        {
            return Err(format!("`lands`: `{}` is not a land", not.id()));
        }
        if !self.is_outdoor() && self.steading.is_some() {
            return Err("`steading`: only an outdoor vault is part of a steading".into());
        }
        if !self.ruin && self.steading.is_none() {
            return Err("`ruin = false`: only a steading's part is kept out of the ruins".into());
        }
        if self.is_outdoor() && self.danger.is_given() {
            return Err("an outdoor vault has no `danger`: a local area has none".into());
        }
        for name in &self.dungeons {
            let def = match parse_branch_level(name) {
                Some(_) => content.branch_level(name).map(|(def, _)| def),
                None => content.dungeon(name),
            }
            .ok_or_else(|| format!("`dungeons`: unknown branch or branch level `{name}`"))?;
            if def.campaign != self.campaign {
                let theirs = def.campaign.as_deref().unwrap_or("no campaign");
                return Err(format!(
                    "`dungeons`: `{name}` is {theirs}'s; a vault stamps only in its own campaign's branches"
                ));
            }
        }
        Ok(())
    }

    pub fn id(&self) -> &str {
        &self.template.id
    }

    /// The file it was read from, for an error.
    pub(super) fn file(&self) -> String {
        match &self.campaign {
            Some(c) => format!(
                "{}/{c}/vaults/{}.toml",
                super::campaign::CAMPAIGNS,
                self.id()
            ),
            None => format!("vaults/{}.toml", self.id()),
        }
    }

    pub fn width(&self) -> i32 {
        self.template.terrain.width()
    }

    pub fn height(&self) -> i32 {
        self.template.terrain.height()
    }

    /// Whether the vault is for the local areas of the overworld (kind `outdoor`).
    pub fn is_outdoor(&self) -> bool {
        self.template.kind == LevelKind::Outdoor
    }
}

/// Whether a terrain is an outdoor vault's open ground: `void`, which takes the local area's own
/// ground when stamped. Never in a dungeon vault.
fn outdoor_ground(
    template: &LevelTemplate,
    content: &Content,
) -> impl Fn(TerrainId) -> bool + use<> {
    let void = content
        .terrain_id("void")
        .filter(|_| template.kind == LevelKind::Outdoor);
    move |t| Some(t) == void
}

/// The outward direction of an edge cell of a `w`×`h` vault (`None` inside).
fn outward(p: Pos, w: i32, h: i32) -> Option<Dir> {
    if p.y == 0 {
        Some(Dir::N)
    } else if p.y == h - 1 {
        Some(Dir::S)
    } else if p.x == 0 {
        Some(Dir::W)
    } else if p.x == w - 1 {
        Some(Dir::E)
    } else {
        None
    }
}

/// Outdoor vaults: every open edge cell (walkable, a door, or open ground) is an entrance.
fn open_edges(template: &LevelTemplate, content: &Content) -> Result<Vec<(Pos, Dir)>, String> {
    let terrain = &template.terrain;
    let ground = outdoor_ground(template, content);
    let entrances: Vec<(Pos, Dir)> = terrain
        .iter()
        .filter(|(_, t)| {
            let def = content.terrain(**t);
            def.walkable || def.is_closed_door() || ground(**t)
        })
        .filter_map(|(p, _)| outward(p, terrain.width(), terrain.height()).map(|d| (p, d)))
        .collect();
    if entrances.is_empty() {
        return Err("an outdoor vault needs an open cell on its edge".into());
    }
    Ok(entrances)
}

/// Dungeon vaults: the edge is solid except for entrance doors, never on a corner.
fn door_entrances(template: &LevelTemplate, content: &Content) -> Result<Vec<(Pos, Dir)>, String> {
    let terrain = &template.terrain;
    let (w, h) = (terrain.width(), terrain.height());
    let is_door = |p: Pos| {
        let def = content.terrain(terrain[p]);
        def.is_closed_door() || def.is_open_door()
    };
    let mut entrances = Vec::new();
    for (p, t) in terrain.iter() {
        let Some(out) = outward(p, w, h) else {
            continue;
        };
        let corner = (p.x == 0 || p.x == w - 1) && (p.y == 0 || p.y == h - 1);
        if is_door(p) && !corner {
            entrances.push((p, out));
        } else if content.terrain(*t).walkable || is_door(p) {
            return Err(format!(
                "edge cell {p} must be solid or an entrance door (not on a corner)"
            ));
        }
    }
    if entrances.is_empty() {
        return Err("a vault needs at least one entrance: a door on its edge".into());
    }
    Ok(entrances)
}

#[cfg(test)]
#[path = "vault_grow_tests.rs"]
mod tests;
