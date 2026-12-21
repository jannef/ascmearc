//! The accessors of [`PerceptionView`] that read **ground truth**: each reads the live level
//! (`self.level`) or the player's actor (`self.player`), not only the snapshot.
//!
//! **Review note.** Rendering, UI, and dumps read the perception snapshot only (CLAUDE.md "Hard
//! rules"), and nothing in these types enforces it: a `Stack` or a cell handed out here is safe
//! because `Stack`'s sensitive fields are `pub(crate)` and each accessor checks what the player
//! sees, remembers, or holds before it reads. A change here is a change to what the player may
//! know, so review each one for that: the player's own actor gives what they carry, wear, and know
//! of themselves (never a modifier, a potential, or a mark), and the level only cells the snapshot
//! shows or memory keeps. A new accessor that reads `self.level` or
//! `self.player` goes in this file, so `view.rs` and `shop.rs` keep to the snapshot. Features
//! that extend the view in their own modules and read ground truth too: `casters.rs` (what cells
//! not seen give the drawing of the cells seen), `beside.rs` (`ways`),
//! `world/crafting/rig.rs` (`rigged`, `rigs`), `world/crafting/patron.rs` (`commission`), `world/classes/rite.rs`
//! (`rite_turns_town`), and `world/people/quest.rs` (`quests`).

use super::{
    BelowView, CellView, Freshness, NeedView, OwnResource, OwnScribe, OwnSkill, OwnStudy,
    OwnTalent, OwnWeaponSkill, PerceivedLight, PerceptionView, Sale, SeenActor, SeenBlaze,
    ShopView, TalentView,
};
use crate::ability::{Ability, OwnAbility};
use crate::action::Positions;
use crate::blood::Stain;
use crate::burden::{self, Load};
use crate::chest::{ChestLook, ChestState};
use crate::color::Rgb;
use crate::content::{
    CombatStance, DamageTypeId, DiseaseId, Flow, LevelKind, ObjectId, Place, RoomEffectDef,
    StairsDir, Stance, StatusId, TerrainId, TrapId, WeaponSkillId, ZoneKind,
};
use crate::equipment::Equipment;
use crate::geom::Pos;
use crate::hunger::Hunger;
use crate::lang::Arg;
use crate::object::{Stack, Weight};
use crate::skills::{self, SkillId};
use crate::stats::PerStat;
use crate::talent::{self, Candidate};
use crate::weapon_skills::WeaponSkills;
use crate::world::{
    self, ActorKind, RollCount, SkillRoll, count_of, favour, part_of, unpaid_parts,
};

/// What Pray is at the altar the player is on or beside, as they see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AltarPrayer {
    /// A spent altar: refused when used.
    Spent,
    /// An old altar: the gamble, open to anyone.
    Gamble,
    /// A living altar: theirs, the other side's (heresy), or another faith's (refused).
    Living(crate::content::Relation),
}

impl<'a> PerceptionView<'a> {
    pub fn level_id(&self) -> &'a str {
        &self.level.record.id
    }

    /// How strongly the ground's colours vary here (presentation only): a hand-made level's key,
    /// a branch floor's plan's, else 1.
    pub fn ground_noise(&self) -> f32 {
        let (content, id) = (self.content(), self.level_id());
        content.level(id).map_or_else(
            || crate::mapgen::floor_ground_noise(content, self.seed(), id),
            |level| level.ground_noise(),
        )
    }

    /// The level's name as the game says it (a line of data by its key, a phrase): the status
    /// bar shows it as a label (`lang::LABEL_FORM`).
    pub fn level_name(&self) -> &'a crate::lang::Arg {
        &self.level.record.name
    }

    pub fn level_kind(&self) -> LevelKind {
        self.level.record.kind
    }

    /// The named region the player is in: on a level with regions (the overworld), the one
    /// around the viewer; in a local area, the one around its overworld cell.
    /// The overworld encounter the player must answer now,
    /// as the one dialog asks it: its title, text, and rows; `None` while none is pending. The
    /// app opens the dialog from it after any action and on load, and it cannot be closed
    /// without an answer.
    pub fn encounter(&self) -> Option<crate::world::EncounterView> {
        let pending = self.encounter?;
        let (_, entry) = (self.content.view(self.campaign)).encounter_entry(&pending.entry)?;
        let id = crate::content::local_area_id(pending.cell);
        let area = self.content.local_area(self.campaign, &id);
        let choices = crate::world::encounter_choices(pending, entry, self.player, self.content);
        Some(crate::world::encounter_view(
            pending,
            crate::world::party_name(self.campaign, entry),
            area.map(|a| a.landscape),
            &choices,
        ))
    }

    /// The region the player is in: of the level's own, or on the walk and in a local area,
    /// of the campaign's map at the square they are in (docs/design/continuous-world.md §9.5).
    pub fn region(&self) -> Option<&'a str> {
        let map = || self.content.overworld_of(self.campaign);
        let id = self.level.record.id.as_str();
        let viewer = self.snapshot.viewer;
        if id == crate::content::SURFACE {
            let c = crate::chunk::Chunk::of(viewer);
            return map()?.region_at(Pos::new(c.x, c.y));
        }
        if let Some(cell) = crate::content::parse_local_area(id) {
            return map()?.region_at(cell);
        }
        self.content.level(id)?.region_at(viewer)
    }

    /// The effect covering the whole level, which the player was told
    /// of on arrival.
    pub fn pervading(&self) -> Option<&'a RoomEffectDef> {
        (self.level.record.pervading).map(|id| self.content.room_effect(id))
    }

    /// The special room at `p`, if the player knows it: they have been
    /// inside it, and `p` is a cell they see or remember.
    pub fn room(&self, p: Pos) -> Option<&'a RoomEffectDef> {
        if matches!(self.cell(p), CellView::Unknown) {
            return None;
        }
        let room = self.level.room_at(p)?;
        room.entered.then(|| self.content.room_effect(room.effect))
    }

    /// The zone on `p` as the player knows it (`world/magic/zone.rs`): what lies there where they see
    /// the cell, what they last saw there where they remember it, and nothing on a hidden cell.
    pub fn zone_at(&self, p: Pos) -> Option<ZoneKind> {
        match self.cell(p) {
            CellView::Unknown => None,
            CellView::Visible(_) => self.snapshot.zones.get(&p).copied(),
            CellView::Remembered(_) => self.level.zone_memory.get(&p).copied(),
        }
    }

    /// Where the stairs or location at `p` lead, by name (keys of data, `Content::level_name_arg`)
    /// — only for cells the player sees or remembers (the staircase itself is known; its
    /// destination is public knowledge).
    pub fn leads_to(&self, p: Pos) -> Option<Arg> {
        if matches!(self.cell(p), CellView::Unknown) {
            return None;
        }
        let link = self.level.stairs_at(p)?;
        // A named location (a legend's `name`, a revealed hidden location's) goes by its own
        // name, even while it leads nowhere yet.
        (link.name.clone()).or_else(|| self.content.level_name_arg(link.to.as_deref()?))
    }

    /// Whether the stairs up at `p` are the way out of the dungeon, not its way on
    /// ([`crate::content::Content::is_way_out`]) — only for cells the player sees or remembers,
    /// as [`Self::leads_to`].
    pub fn way_out(&self, p: Pos) -> bool {
        if matches!(self.cell(p), CellView::Unknown) {
            return false;
        }
        (self.level.stairs_at(p)).is_some_and(|link| {
            link.dir == StairsDir::Up
                && (link.to.as_deref())
                    .is_some_and(|to| self.content.is_way_out(&self.level.record.id, to))
        })
    }

    /// The named place at `p` (a legend's `name`: a location, a landmark), if the player sees
    /// or remembers the cell.
    pub fn place(&self, p: Pos) -> Option<&'a Place> {
        if matches!(self.cell(p), CellView::Unknown) {
            return None;
        }
        self.level.place(self.content, p)
    }

    /// The locations the player knows on the overworld, by position, each with its name: the
    /// ways into other places on cells they see or remember (a hidden location only once
    /// revealed, when it is one of them). Empty on any other level.
    pub fn known_locations(&self) -> Vec<(Pos, Arg)> {
        if self.level.kind() != LevelKind::Overworld {
            return Vec::new();
        }
        let mut known: Vec<(Pos, Arg)> = (self.level.record.stairs.iter())
            .filter_map(|s| Some((s.pos, self.leads_to(s.pos)?)))
            .collect();
        known.sort_by_key(|(p, _)| (p.y, p.x));
        known
    }

    pub fn width(&self) -> i32 {
        self.level.width()
    }

    pub fn height(&self) -> i32 {
        self.level.height()
    }

    pub fn cell(&self, p: Pos) -> CellView {
        if self.snapshot.is_visible(p) {
            // A disguised mimic shows a shut chest (`world/creatures/mimic.rs`).
            let shown = self.snapshot.disguise_at(p).map(|d| d.terrain);
            CellView::Visible(shown.unwrap_or(self.level.terrain[p]))
        } else {
            match self.level.terrain.remembered(p) {
                Some(t) => CellView::Remembered(t),
                None => CellView::Unknown,
            }
        }
    }

    /// The snow at `p` as the player knows it, in mm: on a seen cell
    /// what lies there, a footprint's or a melted patch's mark counted; on a remembered one
    /// today's snow on its remembered terrain; none where they know nothing, or are not under the
    /// open sky.
    pub fn snow(&self, p: Pos) -> u32 {
        let marked = self.snapshot.snow.as_ref().and_then(|s| s.marked_at(p));
        let t = match self.cell(p) {
            CellView::Visible(t) => match marked {
                Some(mm) => return mm,
                None => t,
            },
            CellView::Remembered(t) => t,
            CellView::Unknown => return 0,
        };
        self.pack_on(self.level, p, (t, self.ground(p)))
    }

    /// Today's pack on cell `p` of `level` showing `cell` (a terrain and its ground), in mm.
    fn pack_on(
        &self,
        level: &crate::world::LevelState,
        p: Pos,
        cell: (TerrainId, Option<TerrainId>),
    ) -> u32 {
        let Some(snow) = &self.snapshot.snow else {
            return 0;
        };
        let share = crate::snow::share(level, self.content, p, cell);
        (u64::from(snow.pack) * u64::from(share) / 100 / 1000) as u32
    }

    /// The colour of the plant at `p` with terrain `t` as the player knows it: its
    /// prototype's this hour ([`crate::content::Seasons::colour`]) where `t`, seen or
    /// remembered, is the phase that prototype is in; `None` for any other terrain, a plant
    /// remembered in another phase (it keeps its terrain's colour), and away from the open sky.
    pub fn leaf_colour(&self, p: Pos, t: crate::content::TerrainId) -> Option<crate::color::Rgb> {
        let seen = self.snapshot.leaves.as_ref()?;
        let year = self.content.terrain(t).leaves.as_ref()?;
        let leaf = seen.at(p);
        (year.look(leaf.phase) == t).then(|| year.colour(leaf))
    }

    /// The ground under the feature at `p` as the player knows it (`crate::ground`): what it
    /// stands on now on a cell in sight, as last seen on a remembered one; `None` where they
    /// know none (a feature then stands on its own default, `TerrainDef::ground`).
    pub fn ground(&self, p: Pos) -> Option<TerrainId> {
        if self.snapshot.is_visible(p) {
            self.level.ground_at(self.content, p)
        } else {
            self.level.ground_memory.get(&p).copied()
        }
    }

    /// Whether the cell at `p` is under a roof as the player knows it (`crate::ground::roofed`):
    /// seen or remembered, over the ground they know; `false` where they know nothing.
    pub fn roofed_at(&self, p: Pos) -> bool {
        let (CellView::Visible(t) | CellView::Remembered(t)) = self.cell(p) else {
            return false;
        };
        crate::ground::roofed(self.content, t, self.ground(p))
    }

    /// The wall a solid feature at `p` showing `terrain` (a wall torch) is set in, among the
    /// walls beside it the player sees or remembers (`ground::wall_beside`): its background is
    /// that wall's ([`Self::bg`]), and the client lights it as that wall is lit. `None` for any
    /// other terrain, or with no such wall known.
    pub fn wall_of(&self, p: Pos, terrain: TerrainId) -> Option<TerrainId> {
        let known = |q: Pos| match self.level.terrain.get(q).and(Some(self.cell(q))) {
            Some(CellView::Visible(t) | CellView::Remembered(t)) => Some(t),
            _ => None,
        };
        crate::ground::wall_beside(self.content, terrain, p, known)
    }

    /// The background of the cell at `p`, which shows `terrain` ([`Self::cell`]), fully lit:
    /// the terrain's own, or under a feature that of the ground it stands on
    /// ([`Self::ground`]); under a solid feature set in a wall (a wall torch), that of the wall
    /// beside it the player sees or remembers ([`Self::wall_of`]), if any.
    pub fn bg(&self, p: Pos, terrain: TerrainId) -> Rgb {
        if let Some(wall) = self.wall_of(p, terrain) {
            return self.content.terrain(wall).bg;
        }
        let def = self.content.terrain(terrain);
        match def.ground.and(self.ground(p)) {
            Some(ground) => self.content.terrain(ground).bg,
            None => def.bg,
        }
    }

    /// The ground under the feature far below the air cell at `p` ([`Self::below`]), as
    /// [`Self::ground`] by the level below's, seen now or remembered.
    pub fn below_ground(&self, p: Pos, below: BelowView<'_>) -> Option<TerrainId> {
        match below {
            BelowView::Visible(cell) => cell.ground,
            BelowView::Remembered(_) => self.below?.ground_memory.get(&p).copied(),
        }
    }

    /// The background of the ground below the air cell at `p` ([`Self::below`]), fully lit: as
    /// [`Self::bg`], by the level below's ground, seen now or remembered.
    pub fn below_bg(&self, p: Pos, below: BelowView<'_>) -> Rgb {
        let def = self.content.terrain(below.terrain());
        match def.ground.and(self.below_ground(p, below)) {
            Some(ground) => self.content.terrain(ground).bg,
            None => def.bg,
        }
    }

    /// The snow on the ground below the air cell at `p` ([`Self::below`]), in mm: as
    /// [`Self::snow`] on a remembered cell, today's pack on what lies there.
    pub fn below_snow(&self, p: Pos, below: BelowView<'_>) -> u32 {
        let cell = (below.terrain(), self.below_ground(p, below));
        self.below.map_or(0, |level| self.pack_on(level, p, cell))
    }

    /// What the player sees or remembers of the level below at `p`, an air cell of a floor above
    /// the ground (docs/dev/world.md): the cell seen through the air now; else, if they
    /// remember the air there and the level below exists, its terrain as last seen from above
    /// (the level below's memory); `None` for any other cell, and everywhere on a level with no
    /// `below` or whose level below does not exist yet.
    pub fn below(&self, p: Pos) -> Option<BelowView<'a>> {
        let below = self.snapshot.below()?;
        if let Some(cell) = below.cells.get(&p) {
            return Some(BelowView::Visible(cell));
        }
        if self.level.terrain.remembered(p) != Some(below.air) {
            return None;
        }
        self.below?.terrain.remembered(p).map(BelowView::Remembered)
    }

    /// The level this one's air cells show and how many storeys above it the player stands
    /// (the level's `below` and `storey`, docs/dev/world.md); `None` on the ground. Known
    /// whether or not that level exists yet.
    pub fn below_level(&self) -> Option<(&'a str, u8)> {
        self.level
            .below
            .as_deref()
            .map(|id| (id, self.level.storey))
    }

    /// The flow of running water at a visible cell (presentation-only); `None` for cells that are
    /// not in view or not running water.
    pub fn flow(&self, p: Pos) -> Option<Flow> {
        if !self.snapshot.is_visible(p) {
            return None;
        }
        self.level.flow.get(&p).copied()
    }

    /// The pile at `p` as the player knows it, top first: what lies there now on a cell in sight
    /// (where creatures would be seen), as last seen on any other cell; empty where nothing is
    /// known to lie.
    pub fn objects(&self, p: Pos) -> &'a [Stack] {
        let pile = if self.snapshot.sees_actors_at(p) {
            self.level.objects.get(&p)
        } else {
            self.level.object_memory.get(&p)
        };
        pile.map_or(&[], Vec::as_slice)
    }

    /// The cells where the player sees a corpse now, nearest first (ties: row order).
    pub fn corpses_in_sight(&self) -> Vec<Pos> {
        let me = self.viewer();
        let mut cells: Vec<Pos> = (self.level.objects.keys().copied())
            .filter(|&p| self.corpse_at(p))
            .collect();
        cells.sort_by_key(|p| (p.dist2(me), p.y, p.x));
        cells
    }

    /// The blood at `p` as the player knows it: what is there now where they
    /// see it (an open cell in sight, a wall's stained face), as last seen on a cell out of
    /// sight; `None` where they know of none (a visible wall seen only from its clean side
    /// shows none).
    pub fn blood(&self, p: Pos) -> Option<&'a Stain> {
        if self.snapshot.sees_blood_at(p) {
            self.level.blood.get(&p)
        } else if self.snapshot.is_visible(p) {
            None
        } else {
            self.level.blood_memory.get(&p)
        }
    }

    /// The char at `p` as the player knows it ([`crate::scorch`]): by
    /// [`Self::blood`]'s rules.
    pub fn scorch(&self, p: Pos) -> Option<&'a Stain> {
        if self.snapshot.sees_scorch_at(p) {
            self.level.scorch.get(&p)
        } else if self.snapshot.is_visible(p) {
            None
        } else {
            self.level.scorch_memory.get(&p)
        }
    }

    /// The fire at `p` as the player sees it (`world/levels/fire.rs`): what the cell was and when
    /// it caught, on a burning cell in sight; `None` elsewhere, a remembered burning cell too
    /// (memory keeps its terrain only).
    pub fn blaze(&self, p: Pos) -> Option<SeenBlaze> {
        if !self.snapshot.is_visible(p) {
            return None;
        }
        let blaze = self.level.burning.get(&p)?;
        Some(SeenBlaze {
            from: blaze.from,
            lit: blaze.lit,
        })
    }

    /// Every burning cell the player sees, as [`Self::blaze`] tells it, in position order.
    pub fn blazes(&self) -> Vec<(Pos, SeenBlaze)> {
        (self.level.burning.keys())
            .filter_map(|&p| Some((p, self.blaze(p)?)))
            .collect()
    }

    /// Every cell in sight that stands beside fire waiting to catch, and the moment it will if
    /// fire stays beside it until then (`world/levels/fire.rs`), in position order: what the
    /// fire's front is drawn to reach next. A cell out of sight: nothing.
    pub fn catches(&self) -> Vec<(Pos, crate::time::GameTime)> {
        (self.level.catching.iter())
            .filter(|&(&p, _)| self.snapshot.is_visible(p))
            .map(|(&p, &at)| (p, at))
            .collect()
    }

    /// The altar at `p` as the player sees or remembers it, on the altar terrain or a spent
    /// one (as the cell looks to them): its side, which its glow shows, and the church it is
    /// named for, which its look tells. `None` where they know no altar, or one with no record.
    pub fn altar_at(&self, p: Pos) -> Option<crate::content::Altar> {
        let terrain = match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => t,
            CellView::Unknown => return None,
        };
        (self.content.altars().holds(terrain))
            .then(|| self.level.altar_at(p).copied())
            .flatten()
    }

    /// The living altars in sight and the light each glows with (`Content::altar_glow`: its
    /// church's, else its kind's), in cell order: what the map draws as the halo about their
    /// glyphs (docs/dev/rendering.md "The effects, one line each"). The glow is what the player sees of an altar
    /// (its side, or its church); a spent altar has none, nor an altar without a record (a prop:
    /// the water garden's keeps its plain look), nor one only remembered.
    pub fn altar_glows(&self) -> Vec<(Pos, crate::content::LightId)> {
        let living = self.content.altars().terrain;
        (self.level.altars.iter())
            .filter(|(p, _)| matches!(self.cell(**p), CellView::Visible(t) if Some(t) == living))
            .filter_map(|(&p, altar)| Some((p, self.content.altar_glow(altar)?)))
            .collect()
    }

    /// What the feature at `p` offers beside it, as the player sees or remembers the cell
    /// ([`crate::world::LevelState::offer_at`]: an altar's kind is its glow); `None` where they know nothing.
    pub fn offer_at(&self, p: Pos) -> Option<crate::content::Offer> {
        let terrain = match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => t,
            CellView::Unknown => return None,
        };
        // As the cell looks to them: a remembered altar offers as one with its record.
        if Some(terrain) == self.content.altars().terrain {
            self.altar_at(p)?;
        }
        self.content.offer(terrain)
    }

    /// The chest at `p` as the player sees or remembers it: its band and
    /// whether it is shut, open, or smashed (as the cell looks to them), and, with Chest-wise,
    /// on a cell in sight, whether a shut one is locked. Never its level or what it holds.
    /// `None` where they know no chest (or without chest bands).
    pub fn chest_at(&self, p: Pos) -> Option<ChestLook> {
        let terrain = match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => t,
            CellView::Unknown => return None,
        };
        let state = self.content.terrain(terrain).chest?;
        // A disguised mimic's chest is of its level, as the chest it stands in for would be; a
        // chest remembered where none stands now (a mimic found out out of sight) is of the
        // floor's.
        let level = match (self.level.chests.get(&p), self.snapshot.disguise_at(p)) {
            (Some(chest), _) => chest.level,
            (None, Some(d)) => d.level,
            (None, None) => self.content.item_level(&self.level.record_at(p).id),
        };
        let band = self.content.chests().band_index(level)?;
        let wise = || {
            !self.player.rare().talents.is_empty()
                && self.player.talent_mods(self.content).delving.chest_wise
        };
        let locked = (state == ChestState::Shut && self.snapshot.is_visible(p) && wise())
            .then(|| self.level.locks.contains_key(&p));
        Some(ChestLook {
            band,
            state,
            locked,
        })
    }

    /// What the statue at `p` was, as the player sees or remembers it: the
    /// creature type a stoned statue shows (its shape is plain to see), never what it holds.
    /// `None` where they know no statue of the stoned.
    pub fn statue_at(&self, p: Pos) -> Option<crate::content::CreatureId> {
        let terrain = match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => t,
            CellView::Unknown => return None,
        };
        self.content.terrain(terrain).statue?;
        self.level.statues.get(&p).map(|s| s.of)
    }

    /// What is cut in the gravestone at `p` (`world/fixtures/graves.rs`), where the
    /// player sees or remembers one: "Here lies Ælfric Wudu, 1381–1427." `None` elsewhere, or
    /// on a blank stone.
    pub fn epitaph(&self, p: Pos) -> Option<&'a crate::lang::Arg> {
        let terrain = match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => t,
            CellView::Unknown => return None,
        };
        self.content
            .terrain(terrain)
            .grave
            .then(|| self.level.graves.get(&p))
            .flatten()
    }

    /// The mark of the seal gate or seal-stone at `p` (`world/fixtures/seal.rs`), where the
    /// player sees or remembers one: the sign it bears, which the map draws in its colour and
    /// look mode names. `None` elsewhere, or on one with no mark.
    pub fn seal_mark(&self, p: Pos) -> Option<&'a crate::content::SealMark> {
        let terrain = match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => t,
            CellView::Unknown => return None,
        };
        let rules = self.content.seals();
        if !rules.holds(terrain) {
            return None;
        }
        rules.mark(self.level.record.seals().mark_at(p)?)
    }

    /// What look mode says of the seal at `p` ([`Self::seal_mark`]): "It bears the sign of the
    /// hand."
    pub fn seal_sign(&self, p: Pos) -> Option<Arg> {
        let mark = self.seal_mark(p)?;
        let phrase = crate::lang::Phrase::id(format!("seal_mark:{}", mark.id));
        let line = crate::lang::Msg::new(crate::msg::fixtures::SEAL_SIGN).role("mark", phrase);
        Some(line.into())
    }

    /// Whom the statue at `p` is of, where it bears a past character's name from the graveyard
    /// (`world/fixtures/graveyard.rs`), whose name and race the look line says ("Brakka the
    /// dwarf"). `None` where they know no statue there, or it bears no name.
    pub fn statue_name(&self, p: Pos) -> Option<&'a crate::statue::Fallen> {
        self.statue_at(p)?;
        let statue = self.level.statues.get(&p)?;
        statue.name.as_ref()
    }

    /// The chests the player sees or remembers on this level ([`PerceptionView::chest_at`]), by
    /// position.
    pub fn known_chests(&self) -> Vec<(Pos, ChestLook)> {
        let mut cells: Vec<Pos> = (self.level.chests.keys().copied())
            .chain(self.snapshot.disguises.iter().map(|d| d.pos))
            .collect();
        cells.sort_unstable();
        cells.dedup();
        (cells.into_iter())
            .filter_map(|p| Some((p, self.chest_at(p)?)))
            .collect()
    }

    /// The trap the player knows at `p`: on a cell in sight, a known trap lying
    /// there now; anywhere else, the trap remembered there. Hidden traps are never here.
    pub fn trap(&self, p: Pos) -> Option<TrapId> {
        if self.snapshot.sees_actors_at(p) {
            (self.level.traps.get(&p))
                .filter(|t| t.known)
                .map(|t| t.kind)
        } else {
            self.level.trap_memory.get(&p).copied()
        }
    }

    /// Whether the wall at `p` is one the player found sounds hollow (a
    /// greater treasure room's breach, found by searching), until it is broken.
    pub fn hollow(&self, p: Pos) -> bool {
        self.level.hollows.contains(&p)
    }

    /// The hollow walls the player has found on this level ([`PerceptionView::hollow`]), by
    /// position.
    pub fn known_hollows(&self) -> Vec<Pos> {
        self.level.hollows.iter().copied().collect()
    }

    /// Every trap the player knows on this level ([`PerceptionView::trap`]), by position.
    pub fn known_traps(&self) -> Vec<(Pos, TrapId)> {
        let cells = (self.level.traps.keys()).chain(self.level.trap_memory.keys());
        let mut cells: Vec<Pos> = cells.copied().collect();
        cells.sort_unstable();
        cells.dedup();
        (cells.into_iter())
            .filter_map(|p| Some((p, self.trap(p)?)))
            .collect()
    }

    /// What the player carries, by position (0 first: the order they picked it up in).
    pub fn inventory(&self) -> &'a [Stack] {
        &self.player.inventory
    }

    /// What item descriptions show the player of worth (Gem lore) and of
    /// make (an item's capacity, to one trained in Appraise: docs/dev/items.md), by their
    /// own abilities.
    pub fn appraisal(&self) -> crate::magic::describe::Appraisal {
        let talents = self.player.talent_mods(self.content);
        let appraise = self.content.skill_id("appraise");
        let trained = appraise.and_then(|s| self.player.skills.value(s));
        crate::magic::describe::Appraisal {
            gems: talents.fortune.gem_worth,
            capacity: trained.is_some_and(|v| v > 0),
        }
    }

    /// Whether the player reads `stack`'s make: they are trained in the profession that works
    /// its main material (`data/stock.toml`; the class-craftsperson design §3).
    fn reads_make(&self, stack: &Stack) -> bool {
        let content = self.content;
        (stack.parts(content).first())
            .and_then(|p| content.stock().profession_of(content, p.material))
            .is_some_and(|p| self.player.skills.get(p.skill).is_some())
    }

    /// `stack`'s description as the player knows it:
    /// [`crate::magic::describe::appraised`] with their eye for worth, a wand whose type they
    /// know saying what it does in their hands ([`PerceptionView::wand_does`]).
    /// To one trained in its main material's profession, what they read of the item's make follows
    /// ([`crate::magic::describe::make_lines`]), after the capacity line, before a unique's
    /// power and lore.
    pub fn describe_item(&self, stack: &Stack) -> Vec<crate::magic::describe::Line> {
        use crate::magic::describe::{self, LineKind};
        let maker = self.character.map(|c| c.name.as_str());
        let mut lines =
            describe::appraised_for(stack, self.lore, self.appraisal(), Some(self.player), maker);
        // What a unique weapon keeps of the blows the player took, after its power (`tally.rs`).
        let level = self.own_experience().level;
        let kept = self.player.tally_lines(self.content, stack, level);
        if !kept.is_empty() {
            let at = (lines.iter())
                .rposition(|l| l.kind == LineKind::Power)
                .map_or(lines.len(), |i| i + 1);
            let kept = kept.into_iter().map(|msg| describe::Line {
                kind: LineKind::Power,
                msg,
            });
            lines.splice(at..at, kept);
        }
        if self.reads_make(stack) {
            let percent = crate::world::salvage_percent(self.content, self.player);
            let protected = crate::world::protected_in(self.content, self.quests, stack);
            let make = describe::make_lines(stack, self.lore, percent, protected);
            let at = (lines.iter())
                .rposition(|l| !matches!(l.kind, LineKind::Power | LineKind::Lore))
                .map_or(lines.len(), |i| i + 1);
            lines.splice(at..at, make);
        }
        // A Wakes power's rage, asleep in what the player wears, says so after its power
        // (`world/health/wakes.rs`).
        let wakes = (stack.known_magic().and_then(|m| m.unique.as_deref()))
            .and_then(|id| self.content.unique(id))
            .is_some_and(|u| matches!(u.power, Some(crate::content::Power::Wakes { .. })));
        if wakes && self.player.rage_asleep(self.content, self.time) {
            let at = (lines.iter())
                .rposition(|l| l.kind == LineKind::Power)
                .map_or(lines.len(), |i| i + 1);
            let line = describe::Line {
                kind: LineKind::Note,
                msg: crate::msg::uniques::RAGE_SLEEPS.into(),
            };
            lines.insert(at, line);
        }
        lines
    }

    /// What the wand `stack` does in the player's hands once they know its type (its rung comes
    /// with the type, the spell scaling design §7.4): `4d6 fire, radius 2`; `None` before, for
    /// anything else, and for a wand whose spell rolls nothing.
    pub fn wand_does(&self, stack: &Stack) -> Option<crate::lang::Msg> {
        crate::magic::describe::wand_does(stack, self.lore, self.player)
    }

    /// The player's own weight: their base weight plus what they carry, worn and wielded things
    /// included.
    pub fn own_weight(&self) -> Weight {
        self.player.weight(self.content)
    }

    /// What of their inventory the player wears and wields, by slot.
    pub fn equipment(&self) -> &'a Equipment {
        self.player.equipment()
    }

    /// What the player has ready to shoot: their missile weapon, where
    /// in their inventory the ammunition for it is, and how far it shoots; `None` unless they
    /// have both.
    pub fn ready_to_fire(&self) -> Option<(ObjectId, usize, i32)> {
        let (launcher, _) = self.player.launcher(self.content)?;
        let item = self.player.ammunition_item(self.content)?;
        Some((launcher, item, self.player.launcher_range(self.content)?))
    }

    /// Where in their inventory what the player has ready to throw is (a stack of rocks, or a
    /// sword in the missile weapon slot).
    pub fn ready_to_throw(&self) -> Option<usize> {
        self.player.ready_to_throw(self.content)
    }

    /// Where in their inventory the wand the player has ready is, if any.
    pub fn ready_wand(&self) -> Option<usize> {
        self.player.wand_item(self.content)
    }

    /// Where in their inventory the rod the player has ready is, if any.
    pub fn ready_rod(&self) -> Option<usize> {
        self.player.rod_item(self.content)
    }

    /// What a use of the rod in inventory stack `item` would cost the player in mana and how
    /// far it would reach for them, if it is a rod whose type they know.
    pub fn own_rod(&self, item: usize) -> Option<(i32, i32)> {
        let stack = self.player.inventory.get(item)?;
        if !self.lore.is_identified(stack.object) {
            return None;
        }
        let rod = self.content.object(stack.object).rod?;
        let effect = self.content.rod_effect(rod.effect.id());
        let cost = self.player.rod_cost(self.content, &rod);
        Some((cost, self.player.rod_reach(effect)))
    }

    /// The digging tool the player has ready, if any.
    #[cfg(test)]
    pub fn ready_to_dig(&self) -> Option<ObjectId> {
        self.player.dig_tool(self.content).map(|(tool, _)| tool)
    }

    /// Why the player cannot dig now, in the rules' words (no digging tool ready, or untrained
    /// in Mining: `world::dig_refusal`), or `None` when `u` may ask for a direction.
    pub fn dig_refusal(&self) -> Option<crate::lang::MessageId> {
        crate::world::dig_refusal(self.player, self.content)
    }

    /// The carried light the player has ready (a lantern in the Tool
    /// slot), by its inventory position, lit or not: `u` uses it at once, without a direction.
    pub fn ready_light(&self) -> Option<usize> {
        self.player.ready_light(self.content)
    }

    /// The pipe the player has ready (in the Tool slot), by its inventory position: `u` smokes
    /// it at once, without a direction (the rules refuse what they refuse).
    pub fn ready_pipe(&self) -> Option<usize> {
        self.player.ready_pipe(self.content)
    }

    /// Whether the wall at `p`, which the player sees, has been dug into and still stands.
    pub fn is_dug(&self, p: Pos) -> bool {
        self.is_visible(p) && self.level.dug.contains_key(&p)
    }

    /// How far the player throws inventory stack `item`, if it can be thrown (a throwing
    /// weapon, or another weapon, badly).
    pub fn throw_range(&self, item: usize) -> Option<i32> {
        self.player.throw_range(item, self.content)
    }

    /// Whether inventory stack `item` is made for throwing (what the throw choice lists): a
    /// throwing weapon, or a potion, which shatters where it lands.
    pub fn is_throwing_weapon(&self, item: usize) -> bool {
        (self.player.inventory.get(item)).is_some_and(|s| {
            let def = self.content.object(s.object);
            def.is_thrown() || def.shatters()
        })
    }

    /// The player's own scores, by stat, as the rules read them: raised by
    /// what they wear and wield, lowered while a status effect or stat
    /// damage lowers them and while hunger leaves them
    /// Weak or worse. That is all the player
    /// knows of stats: never their potentials or modifiers, and nothing of a creature's.
    pub fn own_scores(&self) -> PerStat<u8> {
        self.player.effective_stats().scores()
    }

    /// How hungry the player is: the state, never the nutrition counter;
    /// `None` when nobody hungers.
    pub fn own_hunger(&self) -> Option<Hunger> {
        self.player.hunger(self.content)
    }

    /// The player's scores as they are without their status effects, hunger, or stat damage
    /// (raised by what they wear and wield all the same): what [`PerceptionView::own_scores`]
    /// would be with none (the character screen marks the lowered ones).
    pub fn own_base_scores(&self) -> PerStat<u8> {
        self.player.raised_stats().scores()
    }

    /// The player's own trained skills, in skill order: each one's value and
    /// how practised it is, coarsely. Untrained skills are not here; nor is anything of a
    /// creature's skills, a mark, or a benefit.
    pub fn own_skills(&self) -> Vec<OwnSkill> {
        let ladder = self.content.ladder();
        (self.player.skills.iter())
            .map(|(skill, trained)| OwnSkill {
                skill,
                value: u16::from(trained.value),
                progress: skills::progress(trained, ladder),
            })
            .collect()
    }

    /// The player's own status effects, the most important first:
    /// what they suffer, never how badly or for how long.
    pub fn own_effects(&self) -> impl Iterator<Item = StatusId> + 'a {
        self.player.effects.iter().map(|e| e.status)
    }

    /// What the player's unique boots have gathered (Lēohtfōt's momentum, Fǣgerfōt's misses),
    /// while they wear them and it is something.
    pub fn own_gathered(&self) -> Option<super::OwnGathered> {
        use super::OwnGathered;
        match self.player.rare().gathered? {
            world::Gathered::Momentum(_) => {
                let (n, max, _) = self.player.momentum(self.content)?;
                Some(if n >= max {
                    OwnGathered::FullTilt
                } else {
                    OwnGathered::Steps(n)
                })
            }
            world::Gathered::Dodge(n) => {
                (self.player.gathered_dodge(self.content) > 0).then_some(OwnGathered::Dodge(n))
            }
        }
    }

    /// The diseases the player knows they have, in disease order: those
    /// that have progressed at least once. One that incubates, or has only just shown, is not
    /// here (a showing one makes the player Diseased, [`PerceptionView::own_effects`]).
    pub fn own_diseases(&self) -> impl Iterator<Item = DiseaseId> + 'a {
        self.player.rare().diseases.known()
    }

    /// What the player may treat now with the Heal skill, each by how they
    /// know it ("Sickness" for a disease they cannot name yet) and the action that treats it:
    /// the Heal ability's choice. Their own first, then their allies' beside them ("Your
    /// wolf's bleeding").
    pub fn own_ailments(&self) -> Vec<crate::heal::OwnAilment> {
        let mut list = crate::heal::own(self.player, self.content);
        list.extend(self.snapshot.ally_ailments.iter().cloned());
        list
    }

    /// The player's abilities, in menu order (grouped by source, [`crate::ability`]), each with
    /// why it cannot be used now, if it cannot: what the abilities menu lists. They know
    /// what they can do and what they hold.
    pub fn abilities(&self) -> Vec<OwnAbility> {
        let here = Ability::here(self.level, self.content, self.player.pos);
        let escorts = (self.snapshot.allies.iter()).any(|a| a.source.is_escort());
        let orders = Ability::orders(
            !self.snapshot.allies.is_empty(),
            self.kept().next().is_some() || escorts,
        );
        let allies_here = self.snapshot.allies.iter().any(|a| a.here);
        let companion_here = (self.snapshot.allies.iter())
            .any(|a| a.here && matches!(a.source, crate::world::AllySource::Companion(_)));
        let beside = |ability| self.ways(crate::beside::Beside::Use(ability));
        let mut had = Ability::of(self.player, self.content);
        // What a place offers that the player has already (Pray beside an altar) is
        // listed once.
        let here: Vec<Ability> = here.into_iter().filter(|a| !had.contains(a)).collect();
        had.extend(here);
        let mut own = (had.into_iter())
            .chain(orders)
            // Listen and Wedge only beside a closed door (the owner).
            .filter(|&ability| {
                !matches!(ability, Ability::Listen | Ability::Wedge)
                    || beside(ability).is_some_and(|ways| !ways.is_empty())
            })
            .map(|ability| {
                let unavailable = self.unavailable(ability, allies_here, companion_here);
                // One aimed in a direction with nothing beside it may act on.
                let no_target = (unavailable.is_none())
                    .then(|| beside(ability))
                    .flatten()
                    .is_some_and(|ways| ways.is_empty());
                let target = crate::beside::Beside::Use(ability).target(self.content);
                OwnAbility {
                    ability,
                    source: ability.source_for(self.player, self.content),
                    unavailable: unavailable.or(target
                        .filter(|_| no_target)
                        .map(crate::ability::Unavailable::NoTarget)),
                }
            })
            .collect::<Vec<_>>();
        // A profane gift's row moves to its own group (stable: the order within each kept).
        own.sort_by_key(|o| o.source);
        own
    }

    /// Why the player cannot use `ability` now, before what is beside them is asked
    /// ([`PerceptionView::abilities`]).
    fn unavailable(
        &self,
        ability: Ability,
        allies_here: bool,
        companion_here: bool,
    ) -> Option<crate::ability::Unavailable> {
        match ability {
            // An order needs someone on the level to hear it.
            Ability::Heel | Ability::Hold | Ability::SetOn if !allies_here => {
                Some(crate::ability::Unavailable::NoAllies)
            }
            // Give needs the beast at hand (`world/allies/collar.rs`).
            Ability::Give if self.snapshot.kept_beside.is_empty() => {
                Some(crate::ability::Unavailable::NotBeside)
            }
            // Decipher needs a scroll of an unidentified type (`world/magic/decipher.rs`).
            Ability::Decipher
                if !(self.player.inventory.iter())
                    .any(|stack| crate::world::undeciphered(self.content, &self.lore(), stack)) =>
            {
                Some(crate::ability::Unavailable::NoUnknownScroll)
            }
            // Make do and mend needs a damaged thing carried, not worn (`world/crafting/make_do.rs`).
            Ability::Class(crate::content::ClassActive::MakeDo)
                if !crate::world::mends_any(self.player) =>
            {
                Some(crate::ability::Unavailable::NothingToMend)
            }
            // Sic 'em needs its beast on the level (`world/allies/sic.rs`).
            Ability::Class(crate::content::ClassActive::Sic) if !companion_here => {
                Some(crate::ability::Unavailable::NoCompanion)
            }
            // Rigging is on a level, never the overworld (`world/crafting/rig.rs`).
            Ability::Class(crate::content::ClassActive::Rig) => {
                (ability.unavailable(self.player, self.content)).or_else(|| {
                    (self.level.kind() == crate::content::LevelKind::Overworld)
                        .then_some(crate::ability::Unavailable::NotHere)
                })
            }
            // A companion is one at a time (Tame).
            Ability::Tame if self.companion().is_some() => {
                Some(crate::ability::Unavailable::HaveCompanion)
            }
            Ability::Spell(spell) => {
                crate::ability::spell_unavailable(self.player, self.content, spell)
            }
            // An ally beside the player may need tending (`world/health/heal.rs`).
            Ability::Heal if !self.snapshot.ally_ailments.is_empty() => (ability
                .unavailable(self.player, self.content))
            .filter(|&why| why != crate::ability::Unavailable::NothingToTreat),
            // Field forge sets an anvil on a level, never the overworld (`world/crafting/field_forge.rs`).
            Ability::Class(crate::content::ClassActive::FieldForge)
                if self.level.kind() == crate::content::LevelKind::Overworld =>
            {
                Some(crate::ability::Unavailable::NotHere)
            }
            // On or beside an altar Pray prays at it (`world/faith/altar.rs`): an old one's gamble
            // is open to anyone, so only what blocks that prayer greys it; a living one asks a
            // faith that answers. A spent one refuses when used.
            Ability::Pray if self.prayer_altar().is_some() => match self.prayer_altar() {
                Some(AltarPrayer::Gamble) => (self.player.effects)
                    .blocking(self.content, crate::content::ActionKind::Pray)
                    .map(crate::ability::Unavailable::While),
                Some(AltarPrayer::Living(_)) => {
                    crate::world::living_refusal(self.player, self.content)
                }
                _ => None,
            },
            // Foraging asks for the wild underfoot.
            Ability::Forage
                if crate::world::forage_ground(
                    self.content,
                    (self.campaign, self.seed),
                    self.level,
                    self.player.pos,
                )
                .is_none() =>
            {
                Some(crate::ability::Unavailable::NotHere)
            }
            _ => ability.unavailable(self.player, self.content),
        }
    }

    /// The ways to the glowing fungus beside the player, in compass order (the Gather ability,
    /// `world/skills/gather.rs`): the menu gathers at once from the one, and asks the way when there
    /// are more. The player sees what stands beside them.
    pub fn gather_ways(&self) -> Vec<crate::geom::Dir> {
        crate::world::fungus_ways(self.content, self.level, self.player.pos)
    }

    /// The altar Pray prays at, as the player sees or remembers it: the one they stand on, else
    /// the first beside them in compass order (`world/faith/altar.rs`), and what a prayer there
    /// is. They see its kind and know their faith.
    fn prayer_altar(&self) -> Option<AltarPrayer> {
        self.prayer_altar_at().map(|(_, a)| a)
    }

    /// [`PerceptionView::prayer_altar`] with where the altar is.
    fn prayer_altar_at(&self) -> Option<(Pos, AltarPrayer)> {
        let here = self.player.pos;
        let spent = self.content.altars().spent;
        (std::iter::once(here).chain(crate::geom::Dir::ALL.iter().map(|&d| here.step(d)))).find_map(
            |p| {
                let altar = self.altar_at(p)?;
                let terrain = match self.cell(p) {
                    CellView::Visible(t) | CellView::Remembered(t) => t,
                    CellView::Unknown => return None,
                };
                let prayer = match self
                    .content
                    .altar_relation(self.player.rare().faith, &altar)
                {
                    _ if Some(terrain) == spent => AltarPrayer::Spent,
                    crate::content::Relation::Gamble => AltarPrayer::Gamble,
                    relation => AltarPrayer::Living(relation),
                };
                Some((p, prayer))
            },
        )
    }

    /// The name the abilities menu gives `ability`, in English (the dump's): its own, but Pray
    /// away from an old altar by its band of favour's title ([`PerceptionView::ability_phrase`]).
    pub fn ability_name(&self, ability: Ability) -> std::borrow::Cow<'a, str> {
        match self.prayer_title(ability) {
            Some((face, band)) => band.title.of(face).into(),
            None => ability.name(self.content),
        }
    }

    /// The name the abilities menu gives `ability`, as a phrase in any language: its own
    /// (`ability:<id>`), but Pray away from an old altar by the band of favour of the player's
    /// standing with their god, as their faith's face gives it (`prayer_title:<standing>.<face>`:
    /// "Bede", "Orison", "Whisper"; they know their faith and feel their standing).
    pub fn ability_phrase(&self, ability: Ability) -> crate::lang::Phrase {
        match self.prayer_title(ability) {
            Some((face, band)) => self.content.prayer_title_phrase(band.standing, face),
            None => self.content.ability_phrase(ability),
        }
    }

    /// The face and the band of favour that name `ability` in the abilities menu: Pray's away
    /// from an old altar, for a faith whose god hears it ([`crate::world::prayer_title`]).
    fn prayer_title(
        &self,
        ability: Ability,
    ) -> Option<(crate::content::Face, &'a crate::content::Favour)> {
        match ability {
            Ability::Pray if self.prayer_altar() != Some(AltarPrayer::Gamble) => {
                crate::world::prayer_title(self.content, self.player, &self.progress.piety)
            }
            _ => None,
        }
    }

    /// What the abilities menu says `ability` does, in the player's language: its own line
    /// ([`Ability::description`]), but Pray's away from an old altar that of the band of favour
    /// of the player's standing ([`PerceptionView::pray_description`]).
    pub fn ability_description(&self, ability: Ability) -> crate::lang::Msg {
        match (ability, self.pray_description()) {
            (Ability::Pray, Some(line)) => line,
            _ => ability.description(self.content),
        }
    }

    /// Pray's description as the menu says it away from an old altar, a line of data in the
    /// player's language (its band of favour's, `prayer:favour.<standing>.description`); beside
    /// an altar of the other side heresy's warning alone, for a prayer there mends nothing, and
    /// beside another faith's that it is not theirs ([`PerceptionView::pray_place`]); `None` where [`PerceptionView::ability_description`]
    /// gives Pray its own line.
    pub fn pray_description(&self) -> Option<crate::lang::Msg> {
        use crate::content::Relation;
        match self.prayer_altar() {
            Some(AltarPrayer::Gamble) => return None,
            Some(AltarPrayer::Living(Relation::Heresy | Relation::Other | Relation::Convert)) => {
                return self.pray_place();
            }
            _ => {}
        }
        let (_, band) =
            crate::world::prayer_title(self.content, self.player, &self.progress.piety)?;
        let key = crate::content::data_line::prayer_favour(band.standing);
        Some(crate::content::data_line::said(key))
    }

    /// The spells the player knows (learned, or their class gives them), in
    /// menu order.
    pub fn own_spells(&self) -> Vec<crate::content::SpellId> {
        self.player.known_spells(self.content)
    }

    /// The grimoires the player could learn from now, in pack
    /// order: those that teach a spell they do not know, and those of a spell they know below
    /// the top value (a reading would deepen it), each with its chance in words; none
    /// for a character not trained in Decipher script. What the read list tells of a grimoire.
    pub fn studies(&self) -> Vec<OwnStudy> {
        let rules = self.content.study_rules();
        (self.player.inventory.iter().enumerate())
            .filter_map(|(item, stack)| {
                let spell = self.content.object(stack.object).grimoire?;
                let odds = crate::world::study_odds(self.player, self.content, spell)?;
                Some(OwnStudy {
                    item,
                    spell,
                    deepens: odds.deepens,
                    chance: rules.words(odds.ways()),
                })
            })
            .collect()
    }

    /// How well the player knows `spell` (they know their own spells): its value and
    /// marks; `None` for a spell they do not know.
    pub fn own_spell(&self, spell: crate::content::SpellId) -> Option<skills::Trained> {
        self.player.spell_value(self.content, spell)
    }

    /// How practised the player's spell `spell` is, as [`PerceptionView::own_skills`] tells a
    /// skill's: its marks' step on the ladder in quarters; `None` for a spell they do not know.
    pub fn own_spell_progress(&self, spell: crate::content::SpellId) -> Option<u8> {
        (self.own_spell(spell)).map(|t| skills::progress(t, self.content.ladder()))
    }

    /// The spells the player could write a scroll of (Scribe), in menu
    /// order: those they know that a scroll holds, each with its price and time; empty without
    /// the study rules. What the scribe list offers.
    pub fn scribes(&self) -> Vec<OwnScribe> {
        let costs = self.content.action_costs();
        let turn = crate::content::price(
            costs.cost(crate::content::ActionKind::Scribe),
            crate::content::BASE_TURN,
        );
        (self.own_spells().into_iter())
            .filter(|&spell| self.content.scroll_of(spell).is_some())
            .filter_map(|spell| {
                let def = self.content.spell_of(spell)?;
                let mana = self.player.scribe_cost(self.content, def);
                let turns = crate::world::scribe_turns(self.content, def);
                let seconds = u64::try_from(turn).unwrap_or(0) * u64::from(turns) / 1000;
                Some(OwnScribe {
                    spell,
                    mana,
                    time: crate::time::Duration::seconds(seconds),
                })
            })
            .collect()
    }

    /// How many blank scrolls the player carries: what Scribe writes on.
    pub fn blank_scrolls(&self) -> u32 {
        let blank = self.content.blank_scroll();
        (self.player.inventory.iter())
            .filter(|s| Some(s.object) == blank)
            .map(|s| s.count)
            .sum()
    }

    /// The recipes of profession `skill` the player sees, in path order, each with what it takes
    /// and why it cannot be made now (`world/crafting/craft.rs`): what the profession's screen lists.
    pub fn recipes(&self, skill: crate::skills::SkillId) -> Vec<crate::world::RecipeRow> {
        crate::world::recipe_rows(
            self.content,
            self.lore,
            ((self.campaign, self.seed), self.level),
            self.player,
            self.own_race(),
            skill,
        )
    }

    /// The choices of generic recipe `recipe`, in order, each with the stacks carried that it may
    /// take (`world/crafting/craft_make.rs`): the forging wizard's steps. Empty for a recipe with none
    /// (or one not made yet).
    pub fn craft_steps(&self, recipe: crate::content::RecipeId) -> Vec<crate::world::CraftStep> {
        crate::world::craft_steps(
            self.content,
            self.lore,
            ((self.campaign, self.seed), self.level),
            self.player,
            recipe,
        )
    }

    /// [`Self::craft_steps`] as the picks made so far (in step order) narrow them: an
    /// Enchanting recipe's seals follow its crystals and item, its affix kept its item.
    pub fn craft_steps_given(
        &self,
        recipe: crate::content::RecipeId,
        picks: &[Option<usize>],
    ) -> Vec<crate::world::CraftStep> {
        crate::world::craft_steps_given(
            self.content,
            self.lore,
            ((self.campaign, self.seed), self.level),
            self.player,
            recipe,
            picks,
        )
    }

    /// What `recipe` made with `picks` (inventory positions in step order, `None` a skipped
    /// optional) would make and use, in words; or why it cannot, as the rules would say it.
    pub fn craft_plan(
        &self,
        recipe: crate::content::RecipeId,
        picks: &[Option<usize>],
    ) -> Result<crate::world::CraftPlan, crate::lang::Msg> {
        crate::world::craft_plan(
            self.content,
            self.lore,
            ((self.campaign, self.seed), self.level),
            self.player,
            recipe,
            picks,
        )
    }

    /// [`Self::craft_plan`] in English, the refusal too: for the tests to compare.
    #[cfg(test)]
    pub(crate) fn craft_plan_en(
        &self,
        recipe: crate::content::RecipeId,
        picks: &[Option<usize>],
    ) -> Result<crate::world::PlanEn, String> {
        (self.craft_plan(recipe, picks))
            .map(|plan| plan.en(self.content))
            .map_err(|why| crate::messages::english_msg(self.content, &why))
    }

    /// What the player's spell `spell` costs them now, in mana (they know
    /// what their own spells cost); `None` for a spell they cannot cast.
    pub fn own_spell_cost(&self, spell: crate::content::SpellId) -> Option<i32> {
        let def = self.content.spell_of(spell)?;
        Some((self.player).spell_cost(self.content, def))
    }

    /// What spell `spell` uses up as it goes off, and how many casts the player's pack holds it
    /// for (`world/magic/material.rs`): `None` for a gem while they cannot tell a gem's worth (no
    /// Gem lore). `None` for a spell with no material.
    pub fn own_spell_material(
        &self,
        spell: crate::content::SpellId,
    ) -> Option<(crate::content::SpellMaterial, Option<u32>)> {
        use crate::content::SpellMaterial;
        let material = self.content.spell_of(spell)?.material?;
        let known = !matches!(material, SpellMaterial::Gem(_)) || self.appraisal().gems;
        let casts = known.then(|| (self.player).material_casts(self.content, material));
        Some((material, casts))
    }

    /// Whether the player's Charge costs them nothing now (Onrǣs' onset worn,
    /// `world/classes/onset.rs`; they know their own costs).
    pub fn own_charge_free(&self) -> bool {
        self.player.onset(self.content).is_some()
    }

    /// What the player's weapon active `id` costs them in stamina now, their talents' discounts
    /// counted (they know their own costs, as a spell's mana).
    pub fn own_weapon_stamina(&self, id: crate::content::WeaponAbilityId) -> u16 {
        self.player.weapon_stamina(self.content, id)
    }

    /// The roll the player's spell `spell` makes now, harm or healing, as they would cast it:
    /// the rung their scores reach on its ladder, their talents' and items' hooks applied
    /// ([`crate::world::Actor::spell_roll`]), with its damage type or "healed" and the text the
    /// abilities menu shows (`4d6 fire`). They know their own spells (the owner's exception,
    /// the spell scaling design decision 11); `None` for one that rolls nothing.
    pub fn own_spell_roll(
        &self,
        spell: crate::content::SpellId,
    ) -> Option<crate::world::SpellRoll> {
        let def = self.content.spell_of(spell)?;
        (self.player).spell_roll_words(self.content, def, crate::world::CastBy::Own)
    }

    /// The faces of the player's spell `spell`'s dice that are rolled again (Sure hand: 1, so
    /// "Your 1s are rolled again."); 0 for none, and for a spell that rolls nothing.
    pub fn own_spell_reroll(&self, spell: crate::content::SpellId) -> u32 {
        let Some(def) = self.content.spell_of(spell) else {
            return 0;
        };
        if def.roll().is_none() {
            return 0;
        }
        self.player.spell_mods(self.content, def).reroll
    }

    /// How far the player's spell `spell` reaches now, its reach ladders climbed: the farthest
    /// cell it may be aimed at, and a burst's radius. They know their own spells.
    pub fn own_spell_reach(&self, spell: crate::content::SpellId) -> Option<crate::world::Reach> {
        let def = self.content.spell_of(spell)?;
        Some(self.player.spell_reach(self.content, def))
    }

    /// The player's ranks and marks in weapon skills: they know their
    /// ranks, and see their marks as a bar toward the next. Never what a rank gives.
    pub fn own_weapon_skills(&self) -> &'a WeaponSkills {
        &self.player.weapon_skills
    }

    /// The weapon skills and fighting styles the player holds, in the table's order:
    /// each one's value and how practised it is, its marks' step on the ladder
    /// ([`skills::progress`]). Those not held are not here.
    pub fn own_weapon_skills_held(&self) -> Vec<OwnWeaponSkill> {
        let table = self.content.weapon_skills();
        let ladder = self.content.ladder();
        let own = &self.player.weapon_skills;
        (table.ids())
            .filter(|&(id, _)| own.holds(id))
            .map(|(id, _)| {
                let trained = own.get(id);
                OwnWeaponSkill {
                    skill: id,
                    value: u16::from(trained.value),
                    progress: skills::progress(trained, ladder),
                }
            })
            .collect()
    }

    /// The fighting styles the player fights in now, in skill
    /// order: their hands', their readied missile weapon's, and throwing's while something is
    /// ready to throw. They know how they hold their weapons.
    pub fn own_styles_in_use(&self) -> Vec<WeaponSkillId> {
        self.player.styles_in_use(self.content)
    }

    /// The attacks the player has ready: the main hand's blow, the
    /// off hand's with two weapons, and the missile weapon's shot or throw, each with its to-hit,
    /// damage, and range, from the profile a strike would roll now in the fighting style in use.
    /// The one place the game shows a to-hit (the owner's exception to hidden numbers: the
    /// player's own attacks only); unidentified magic counts for nothing here.
    pub fn own_attacks(&self) -> Vec<crate::world::OwnAttack> {
        (self.player).known_attacks(self.content, u32::from(self.own_experience().level))
    }

    /// The player's hit points: what they have left (at most their maximum, never below 0) and
    /// their maximum.
    pub fn own_hp(&self) -> (i32, i32) {
        let max = self.player.max_hp();
        (self.player.hp.clamp(0, max), max)
    }

    /// The player's shield (`world/health/shield.rs`): the temporary hit points it has left, while
    /// one holds. Never when it ends.
    pub fn own_shield(&self) -> Option<i32> {
        self.player.shield_at(self.time).map(|s| s.hp)
    }

    /// The player's mana: what they have left (at most their maximum, never below 0) and their
    /// maximum. Never how fast it comes back.
    pub fn own_mana(&self) -> (i32, i32) {
        let max = self.player.max_mana();
        (self.player.mana.clamp(0, max), max)
    }

    /// The player's alternative resources, in resource order: each one
    /// they hold, what it holds now (at most its maximum), and its maximum. Never how fast it
    /// changes.
    pub fn own_resources(&self) -> Vec<OwnResource> {
        (self.player.rare().resources.iter())
            .map(|pool| {
                let level = self.own_experience().level;
                let max = self.player.resource_max(self.content, pool.resource, level);
                OwnResource {
                    resource: pool.resource,
                    value: pool.value.min(max),
                    max,
                }
            })
            .collect()
    }

    /// Where a level's skill rolls come from now: the level-up screen names
    /// it (the owner's call: numbers on that screen).
    pub fn roll_count(&self) -> RollCount {
        world::roll_count(self.content, self.player, self.character)
    }

    /// What a level-up roll on trained skill `skill` would be: the dice and what set them (the
    /// level-up screen shows them); `None` for a skill the player is not trained in.
    pub fn skill_roll(&self, skill: SkillId) -> Option<SkillRoll> {
        let trained = self.player.skills.get(skill)?;
        let mods = self.player.talent_mods(self.content);
        let school =
            (self.character).and_then(|c| world::class_school(self.content, c, self.player));
        Some(world::skill_roll(
            self.content,
            self.character,
            (&mods.craft.trades, &mods.growth.trains, school),
            world::SkillRef::Skill(skill),
            trained,
        ))
    }

    /// What a level-up roll on held weapon skill or style `skill` would be, as
    /// [`Self::skill_roll`] says a regular skill's; `None` for one the player does not hold.
    pub fn weapon_skill_roll(&self, skill: WeaponSkillId) -> Option<SkillRoll> {
        let own = &self.player.weapon_skills;
        own.holds(skill).then(|| {
            world::skill_roll(
                self.content,
                self.character,
                (&[], &[], None),
                world::SkillRef::Weapon(skill),
                own.get(skill),
            )
        })
    }

    /// What a level-up roll on the player's spell `spell` would be, as
    /// [`Self::skill_roll`] says a skill's; `None` for a spell they do not know.
    pub fn spell_roll(&self, spell: crate::content::SpellId) -> Option<SkillRoll> {
        let trained = self.own_spell(spell)?;
        Some(world::skill_roll(
            self.content,
            self.character,
            (&[], &[], None),
            world::SkillRef::Spell(spell),
            trained,
        ))
    }

    /// Whether the player's own bursts spare them (Scroll savant), so a
    /// scroll read close needs no warning.
    pub fn bursts_spare_me(&self) -> bool {
        self.player.talent_mods(self.content).magic.spares_self
    }

    /// The player as prerequisites see them.
    fn candidate(&self) -> Candidate<'a> {
        let level = self.own_experience().level;
        Candidate {
            stripped: &self.progress.stripped,
            eaten: self.progress.laws.eaten(),
            ..Candidate::player(self.content, self.player, self.character, level)
        }
    }

    /// The player's own talents, in the order taken: each by its name for
    /// its choice, its tree, the rank held of how many, and what it does in the game's words;
    /// never a rule's number.
    pub fn own_talents(&self) -> Vec<OwnTalent> {
        let book = self.content.talents();
        let level = self.own_experience().level;
        // The class abilities held, to the player's level.
        let class: Vec<crate::content::TalentId> = (self.character)
            .and_then(|c| {
                let class = c.spec.class(self.content).ok()?;
                let race = crate::world::table_race(self.content, c, self.player);
                Some(class.abilities_to(book, level, race))
            })
            .unwrap_or_default();
        // The rising is spent once it is used up: the first with no Second rising, else both; a
        // profane gift's (Twice-born) once its own once is.
        let risen = self.progress.happened(crate::world::RISEN);
        let twice = self.progress.happened(crate::world::RISEN_TWICE);
        let profane_risen = self.progress.happened(crate::world::PROFANE_RISEN);
        let second = (self.player.talent_mods(self.content)).vigour.second_rising;
        let spent = |gift: bool, e: &crate::content::TalentEffect| match e {
            crate::content::TalentEffect::Vigour(crate::talent::VigourEffect::RiseFromAshes {
                ..
            }) if gift => profane_risen,
            crate::content::TalentEffect::Vigour(crate::talent::VigourEffect::RiseFromAshes {
                ..
            }) => risen && (!second || twice),
            crate::content::TalentEffect::Vigour(crate::talent::VigourEffect::SecondRising) => {
                twice
            }
            _ => false,
        };
        // A talent held for the other side (Defile, Smite) is not the player's.
        (self.player.rare().talents.iter())
            .filter_map(|taken| {
                let id = book.id(&taken.id)?;
                let def = book.get(id);
                if !def.held_for(self.player) {
                    return None;
                }
                let boon = (self.player.rare().boons.iter())
                    .any(|b| b.id == taken.id && b.choice == taken.choice);
                let story = boon
                    && self.character.is_some_and(|c| {
                        let choice = taken.choice.as_deref();
                        crate::background::gave(
                            self.content.view(self.campaign),
                            c,
                            &taken.id,
                            choice,
                        )
                    });
                let profane = self.content.profane().gift(id).map(|g| g.kind);
                let craving = book.tree(def.tree).id == crate::content::CRAVING_TREE;
                let oath = book.tree(def.tree).id == crate::content::OATH_TREE;
                let template = book.tree(def.tree).id == crate::content::TEMPLATE_TREE;
                Some(OwnTalent {
                    id,
                    name: def.name_for(self.content, taken.choice.as_deref()),
                    tree: def.tree,
                    choice: taken.choice.clone(),
                    description: def.description.clone(),
                    granted: def.granted && !book.tree(def.tree).class,
                    race: def.granted && Some(def.tree) == book.tree_id("racial"),
                    flaw: def.flaw,
                    class: class.contains(&id),
                    spent: def.effects.iter().any(|e| spent(profane.is_some(), e)),
                    boon: boon && !story && profane.is_none() && !craving && !oath && !template,
                    story,
                    profane,
                    craving,
                    oath,
                    template,
                })
            })
            .collect()
    }

    /// Every talent of the game, tree by tree in display order (the Talents page and the pick
    /// list): whether the player holds it, its prerequisites with whether each holds, and the ways it may be taken now (none: not now). A birth sign's pick for another
    /// sign is left out: the stars a character was born under never change; so is one that asks for a hidden weapon skill or style (Two Shields) the player
    /// has no marks in yet.
    pub fn talents(&self) -> Vec<TalentView> {
        use crate::content::Need;
        let content = self.content;
        let who = self.candidate();
        let born_for = |def: &crate::content::TalentDef| {
            (def.needs.iter())
                .filter(|n| matches!(n, Need::Animal(_) | Need::Element(_) | Need::Lucky))
                .all(|n| who.meets(content, &n, def.choice, None))
        };
        let table = content.weapon_skills();
        let found = |def: &crate::content::TalentDef| {
            (def.needs.iter()).all(|n| match n {
                Need::WeaponSkill(id, _) => !table.skill(id).hidden || who.weapon_skills.holds(id),
                _ => true,
            })
        };
        (content.talents().by_tree())
            .filter(|(_, def)| born_for(def) && found(def))
            .map(|(id, def)| {
                let mut needs: Vec<NeedView> = (def.needs.iter())
                    .map(|need| NeedView {
                        met: who.meets(content, &need, def.choice, None),
                        words: need.message(content),
                    })
                    .collect();
                // Taken for good by the ratfolk craving: a need never met again.
                if who.stripped.contains(&def.id) {
                    needs.push(NeedView {
                        met: false,
                        words: crate::msg::character::TALENT_NEEDS_UNTAKEN.into(),
                    });
                }
                TalentView {
                    id,
                    name: def.name.clone(),
                    tree: def.tree,
                    choice: def.choice,
                    held: self.player.rare().talents.has(&def.id),
                    granted: def.granted,
                    description: def.description.clone(),
                    needs,
                    openings: talent::openings(content, &who, def),
                }
            })
            .collect()
    }

    /// The player's alignment band, which they know. Never the score.
    pub fn own_alignment(&self) -> crate::alignment::Band {
        self.player.band(self.content)
    }

    /// The faith the player professes, which they know; `None`: none (or no faiths).
    pub fn own_faith(&self) -> Option<crate::content::FaithId> {
        self.player.rare().faith
    }

    /// Where the player stands with their faith's god, which they feel: a word, never the score
    /// (`docs/dev/character.md`); `None` without a faith, or for a faith that notices nothing.
    pub fn own_standing(&self) -> Option<crate::content::Standing> {
        let faith = self.player.rare().faith?;
        self.content.piety().table(faith)?;
        let piety = &self.progress.piety;
        Some(crate::world::standing_of(self.content, piety, faith))
    }

    /// The line Pray's description ends with while the player's standing is not `heard` ("The
    /// Light is far from you."), where a prayer asks it: away from an altar, or at one of their
    /// side; `None` otherwise.
    pub fn pray_clause(&self) -> Option<crate::lang::Msg> {
        use crate::content::Relation;
        let asks = match self.prayer_altar() {
            None => true,
            Some(AltarPrayer::Living(relation)) => relation == Relation::Own,
            Some(_) => false,
        };
        let faith = self.player.rare().faith.filter(|_| asks)?;
        let key = crate::world::pray_clause(self.content, &self.progress.piety, faith)?;
        Some(crate::content::data_line::said(key))
    }

    /// The type of the ally of the player's they see standing on `at`, if one, not a summoned
    /// one, stands there: what a god that takes the living would take (`world/faith/sacrifice.rs`).
    fn altar_ally(&self, at: Pos) -> Option<crate::content::CreatureId> {
        let seen = self.actor_at(at).filter(|a| a.ally)?;
        let ally = self.allies().iter().find(|a| a.id == seen.id)?;
        let summoned = matches!(ally.source, crate::world::AllySource::Summoned { .. });
        (!summoned).then_some(seen.creature)
    }

    /// The line Pray's description ends with beside a living altar, saying what a prayer there
    /// is, which the player sees by its glow and knows by their faith: at their own faith's
    /// "Your god is near here.", at one of the other side the warning ("This is not your god's
    /// altar. To pray here is to forsake your god.", `world/faith/heresy.rs`), at another
    /// faith's that it is not theirs ("This is not your god's altar."); their faith's own
    /// words, else its face's; at their own, while their god does not hear them, what a
    /// prayer there is ("You may worship here.", `worship_here`), and before that, while they
    /// know something their god takes or is offended by to lie on it, or see an ally of theirs
    /// (not a summoned one) such a god takes stand on it, that a prayer there is a sacrifice
    /// ("Offerings lie on the altar.", `offerings_here`, `world/faith/sacrifice.rs`). To the
    /// faithless, whether a prayer there takes up its faith ("To pray here is to take up this
    /// god's faith.") or it will not take them in (`world/faith/convert.rs`). `None`
    /// elsewhere. A description, never a prompt; the menu
    /// shows the warning in place of the band's description ([`PerceptionView::pray_description`]).
    pub fn pray_place(&self) -> Option<crate::lang::Msg> {
        use crate::content::{Relation, data_line};
        let (at, prayer) = self.prayer_altar_at()?;
        if prayer == AltarPrayer::Living(Relation::Convert) {
            let altar = self.altar_at(at)?;
            let open = crate::world::takes_in(self.content, (self.character, self.player), &altar)
                .is_some();
            return Some(crate::lang::Msg::new(match open {
                true => crate::msg::fixtures::ALTAR_TAKE_UP,
                false => crate::msg::fixtures::ALTAR_CLOSED,
            }));
        }
        let faith = self.player.rare().faith?;
        let offered = || {
            let living = self.altar_ally(at);
            crate::world::offerings_lie(self.content, self.quests, faith, self.objects(at), living)
        };
        let field = match prayer {
            AltarPrayer::Living(Relation::Own) if offered() => "offerings_here",
            AltarPrayer::Living(Relation::Own) if self.worships_here(faith) => "worship_here",
            AltarPrayer::Living(Relation::Own) => "near",
            AltarPrayer::Living(Relation::Heresy) => "forsake",
            AltarPrayer::Living(Relation::Other) => {
                return Some(crate::lang::Msg::new(crate::msg::fixtures::ALTAR_NOT_YOURS));
            }
            _ => return None,
        };
        let def = self.content.faith(faith);
        let face = def.face?;
        Some(data_line::said(match def.words.get(field) {
            Some(_) => data_line::faith_words(&def.id, field),
            None => data_line::prayer_words(face, field),
        }))
    }

    /// Whether a prayer at an altar of the player's own faith is worship whatever ails them
    /// (`world/faith/worship.rs`): their god, which keeps an opinion, does not hear them, which
    /// they feel. Whether something ails them that a prayer could mend is not asked: a curse
    /// they have not found is not theirs to know.
    fn worships_here(&self, faith: crate::content::FaithId) -> bool {
        let rules = self.content.piety();
        rules.worship.is_some()
            && rules.table(faith).is_some()
            && !crate::world::standing_of(self.content, &self.progress.piety, faith).answers()
    }

    /// The line Pray's description ends with while the player's god is tired of being asked
    /// (the strain above the patience: "Your god has heard much from you of late."), which the
    /// player feels: their faith's own words, else its face's; `None` otherwise. Never the
    /// strain.
    pub fn pray_tired(&self) -> Option<crate::lang::Msg> {
        use crate::content::data_line;
        let rules = self.content.prayer();
        let strain = self.progress.prayer?.now(rules, self.time);
        if !rules.asks_too_much(strain) {
            return None;
        }
        let def = self.content.faith(self.player.rare().faith?);
        let face = def.face?;
        Some(data_line::said(match def.words.get("tired") {
            Some(_) => data_line::faith_words(&def.id, "tired"),
            None => data_line::prayer_words(face, "tired"),
        }))
    }

    /// What the player carries against what they can: their burden, and the
    /// weights at which it changes, which follow from scores they know.
    pub fn own_load(&self) -> Load {
        burden::load(self.player, self.own_race(), self.content)
    }

    /// The player's combat stance: only its name is ever shown.
    pub fn own_stance(&self) -> CombatStance {
        self.player.stance
    }

    /// The player's Defence ("Dv"): the total an attack roll must reach (their burden capping
    /// their Dexterity). Only the total: its Dexterity part would give away a modifier.
    pub fn own_defence(&self) -> i32 {
        let burden = self.own_load().penalty();
        self.player
            .defence(self.content, burden, self.own_race())
            .total()
    }

    /// The player's Protection ("Pv"): the damage what they wear soaks off every hit, the total
    /// only (never what each piece does against a kind, nor a creature's).
    pub fn own_protection(&self) -> i32 {
        self.player.protection(self.content, self.own_race()).base
    }

    /// What the player's Knowledge tells of a creature they see (Knowledge),
    /// in words only: what its kind resists, is immune to, or is vulnerable to, in damage type
    /// order; nothing while their Knowledge does not stand above its level, and never what it
    /// wears or what has been done to it.
    pub fn known_resistances(
        &self,
        actor: &SeenActor,
    ) -> Vec<(DamageTypeId, crate::damage::ResistanceWord)> {
        match actor.kind {
            ActorKind::Player => Vec::new(),
            _ => (self.player).known_resistances(self.content, actor.creature),
        }
    }

    /// How a seen creature stands toward the player: its faction's stance,
    /// which the player knows from its type; neutral for an animal a Beast-friend has not
    /// attacked one of, or a kin of a `kin_to` talent's. Nothing else about factions is perceived.
    pub fn stance(&self, actor: &SeenActor) -> Stance {
        if actor.kind == ActorKind::Creature
            && crate::world::calms(self.content, self.player, actor.creature)
            && !(self.progress.empathy_broken).contains(&self.content.creature(actor.creature).id)
        {
            return Stance::Neutral;
        }
        match self.content.ids().player {
            Some(player) => (self.progress).stance_of(
                self.content,
                self.content.creature(player).faction,
                actor.faction,
            ),
            None => Stance::Neutral,
        }
    }

    /// Whether an action of the player's may strike a seen creature: it is hostile
    /// ([`PerceptionView::stance`]), or the player is in blind fury, which they know of
    /// themselves (`World::may_strike`, the same rule on the truth: `world/combat/blind_fury.rs`).
    pub fn may_strike(&self, actor: &SeenActor) -> bool {
        actor.kind != ActorKind::Player
            && (self.stance(actor) == Stance::Hostile
                || (!self.player.rare().talents.is_empty()
                    && self.player.talent_mods(self.content).martial.blind_fury))
    }

    /// Perceived light at a visible cell (dark on a wall, which drawing lights from the open
    /// cells seen beside it); `None` for cells not in view.
    pub fn light(&self, p: Pos) -> Option<PerceivedLight> {
        if !self.snapshot.is_visible(p) {
            return None;
        }
        let light = self.snapshot.light[p];
        let vision = self.vision();
        let overworld = self.level.record.kind == LevelKind::Overworld;
        Some(PerceivedLight {
            rgb: light.rgb,
            uv: light.uv,
            darkvision: !overworld
                && vision.darkvision > 0
                && light.brightness() < vision.threshold,
            dist2: p.dist2(self.snapshot.viewer),
        })
    }

    /// How fresh `stack` smells to the player, if it is food and they can tell by smell (Hound's
    /// nose); `None` otherwise.
    pub fn smell(&self, stack: &Stack) -> Option<Freshness> {
        if self.player.rare().talents.is_empty()
            || !self.player.talent_mods(self.content).hunger.smell_rot
        {
            return None;
        }
        Some(match crate::rot::stage(self.content, stack, self.time)? {
            crate::rot::Stage::Fresh => Freshness::Fresh,
            crate::rot::Stage::Old => Freshness::Turning,
            crate::rot::Stage::Rotten | crate::rot::Stage::Gone => Freshness::Rotten,
        })
    }

    /// How fresh `stack`, a corpse or food the player has in front of them, looks to an eye
    /// trained in Appraise or Survival (`world/health/freshness.rs`): fresh, old, or rotten
    /// when their check passes (said by [`crate::rot::Stage::word`]), `None` otherwise.
    pub fn judge(&self, stack: &Stack) -> Option<crate::rot::Stage> {
        crate::world::health::freshness::judged(
            self.content,
            self.player,
            self.seed,
            stack,
            self.time,
        )
    }

    /// The open shop whose floor `p` is, if the player sees or remembers `p` (its sign and goods
    /// are in plain sight) and its keeper still trades with them.
    pub fn shop_at(&self, p: Pos) -> Option<ShopView<'a>> {
        if matches!(self.cell(p), CellView::Unknown) {
            return None;
        }
        let shops = self.content.shops();
        let shop = (self.level.shops.iter()).find(|s| s.is_open() && s.contains(p))?;
        Some(ShopView {
            shop,
            shops,
            content: self.content,
            favour: favour(self.content, shops, self.player),
            now: self.time,
        })
    }

    /// What the player has not paid for of each inventory stack, priced, in the shop they stand
    /// in (`None` for what is theirs).
    pub fn unpaid(&self) -> Vec<Option<u32>> {
        let inventory = &self.player.inventory;
        let Some(view) = self.shop_here() else {
            return vec![None; inventory.len()];
        };
        let unpaid = &view.shop.unpaid;
        let parts = unpaid_parts(inventory, unpaid);
        // Priced as the bill keeps it: as it was known when taken.
        let line = |s: &'a Stack| unpaid.iter().find(|l| s.billed_as(l)).unwrap_or(s);
        (inventory.iter().zip(parts))
            .map(|(s, n)| (n > 0).then(|| view.bill(&part_of(line(s), n))))
            .collect()
    }

    /// Whether a step onto `to` would dive into deep water (Swim): from anything
    /// else, into water the player sees or remembers where no one they see is, and open to them:
    /// a Strained player is refused by the rules, with no question to ask. Water
    /// they do not know is never stepped into: the rules stop them at it first (`world/levels/swim.rs`).
    pub fn dives_at(&self, to: Pos) -> bool {
        let swim = |p: Pos| match self.cell(p) {
            CellView::Visible(t) | CellView::Remembered(t) => self.content.terrain(t).swim,
            CellView::Unknown => false,
        };
        swim(to)
            && !swim(self.viewer())
            && self.actor_at(to).is_none()
            && crate::world::shore_refusal(self.own_load().penalty()).is_none()
    }

    /// What the shop the player stands in offers for their own things among the inventory stacks
    /// `positions` names (all of them for none), if it buys any: what dropping them there would
    /// sell ([`crate::Action::Sell`]).
    pub fn sale(&self, positions: &Positions) -> Option<Sale> {
        let view = self.shop_here()?;
        let inventory = &self.player.inventory;
        let parts = unpaid_parts(inventory, &view.shop.unpaid);
        let all = positions.is_empty();
        let mut sale = Sale {
            offer: 0,
            stacks: Vec::new(),
        };
        for (i, stack) in inventory.iter().enumerate() {
            let own = part_of(stack, stack.count - parts[i]);
            if !(all || positions.contains(i)) || own.count == 0 {
                continue;
            }
            // A quest's object is kept, never sold (`untakeable.rs`).
            if crate::world::untakeable_in(self.quests, &own) {
                continue;
            }
            if let Some(offer) = view.offer(&own) {
                sale.offer += offer;
                sale.stacks.push(own);
            }
        }
        (!sale.stacks.is_empty()).then_some(sale)
    }

    /// How much gold the player carries (the shops' currency).
    pub fn own_gold(&self) -> u32 {
        count_of(&self.player.inventory, self.content.shops().currency)
    }
}
