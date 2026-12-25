//! The per-turn perception snapshot.
//!
//! Everything the player can know — and therefore everything rendering, UI, and dumps may show —
//! goes through [`PerceptionView`]. It exposes currently visible cells, creatures (what they
//! wear and wield, how hurt they look, in words, and the status effects that show on them, such
//! as bleeding), objects, and light, remembered terrain and objects, and what the player carries,
//! wears, weighs, and scores in each stat, their trained skills' values, their burden and
//! carrying limit, their hit points and Defence, their own status effects by name, and how
//! hungry they are; it never exposes unseen terrain or objects, hidden creatures, what else
//! creatures carry, their burden, their skills, or their hit points, any stat's modifier or
//! potential, a skill's marks or benefits, an untrained skill, a creature's stats, a to-hit, how
//! severe a status effect is or how long it lasts, the nutrition counter, a corpse's age, or
//! light the player's eyes cannot perceive.
//!
//! **Memory**: terrain, piles of objects, and blood as last seen. Objects are seen where
//! creatures are (cells in line of sight, never completed walls); a pile seen gone is forgotten,
//! and one that changed out of sight is remembered as it was. Known traps are
//! seen and remembered the same way; hidden ones never show.
//!
//! **Blood** ([`crate::blood`]): a stain on an open cell is seen where objects
//! are; one on a wall only when a stained face is seen (a visible open cell next to the wall on
//! that side), so blood on the far side of a wall stays hidden. Blood is remembered like piles.
//! Char ([`crate::scorch`]) is seen and remembered by the same rules.
//!
//! **Fire** (`world/levels/fire.rs`): a burning cell in sight shows what it was and when it
//! caught ([`PerceptionView::blaze`]); a remembered one is only its burning terrain, as last seen.
//!
//! A cell is **visible** iff it is in line of sight within [`VIEW_RADIUS`] **and** its perceived
//! light is at least the vision profile's threshold or it lies within the darkvision radius. The
//! player's own cell is always visible. The profile is the player's **eyes**: their vision
//! profile as their talents change it ([`crate::world::WorldState::eyes`]: Night eyes, Dark
//! adaptation, Rune sight). Blood scent sees a bleeding creature's cell in line of
//! sight within its radius as darkvision would. A **light-blind** player (their race's
//! [`LightBlind`](crate::content::LightBlind): drow) whose own cell is lit at least to its
//! `glare` is dazzled: they see nothing farther than its `sight`.
//!
//! A **blind** player (Blind prophet, `SensesEffect::Blind`) sees nothing, no light either: they
//! feel the cells beside them, and every living creature within the talent's reach shows, through
//! any wall, but not what lies on its cell nor what it wears. What is not alive shows only as it
//! touches them.
//!
//! **The unseen** (`world/creatures/unseen.rs`): a shadowy creature on a cell dim to the player's eyes
//! (not beside them) and an invisible one anywhere are left out of the actors, and their cells
//! show no one ([`Perception::sees_actors_at`]), unless Seeing, Blood scent, the companion's nose,
//! or a blow that just found it shows them; their cells count as hidden to the player's hearing,
//! so what they make is heard there.
//!
//! **Hunter's bond** (`TalentMods::shared_sight`): with the player's companion
//! on their level, a **second viewpoint** ([`seeing::BondView`]): the cells the companion sees by
//! its own line of sight and eyes ([`crate::sight::sees`], creature sight's rule) are seen,
//! with wall completion around them, and so are the cells of the hostiles its nose finds
//! ([`crate::world::smelt_within`]: within its `nose`, through the dark and closed doors). The
//! light grid covers its line of sight too, perceived by the player's eye. Dazzle does not touch
//! it. A **greater familiar** (a tier with `senses`, `world::familiar_powers`) opens the same
//! viewpoint on the player's familiar, its nose reaching at least `familiars.toml`'s `nose`.
//!
//! The overworld is seen at map scale instead: a cell is visible iff it is in line of sight
//! within the daylight sight radius ([`crate::daylight::overworld_sight`]: day 9, falling through
//! twilight to night's 2, more under a bright moon, less in rain; a sight gift adds its cells,
//! [`crate::daylight::gift_sight`]), whatever its light; eyes and darkvision do not change that.
//!
//! **Weather** ([`crate::weather`]) is known only under the open sky: on such a level the sky
//! carries it ([`PerceptionView::weather`]), and its clouds dim the sun, the moons, and the sky.
//!
//! Light on a transparent cell is the ambient light of the place the viewer is in (the level's;
//! on a chunked level the viewer's chunk's), plus the light of every source that reaches it
//! (light does not bounce). On a level under the open sky ([`Sky`]) the **sun** by day and
//! the **moons** by night are more sources (directional, shaded by tall terrain; see
//! [`crate::light::Sun`] and [`crate::light::Moon`]), and the **sky** lights every cell that is
//! not roofed. Ambient plus sky (plus a sanctuary's glow, below) is the cell's *base light*:
//! steady, and not tied to one source.
//!
//! A **darkness** leaves no light on its cells (base light and every source's alike), and a
//! **sanctuary's** glow adds to the base light like ambient light. Creature sight finds the same
//! light.
//!
//! Opaque cells follow extra rules:
//! - **Walls carry no light**: drawing lights a seen wall from the open cells seen beside it
//!   (the client's compose pass, and the terminal host's on the CPU), so light never leaks
//!   through a wall to a viewer on its dark side. A wall not seen by wall completion is seen by
//!   the brightest of those cells' light, or the ambient light, or darkvision.
//! - **A light in a wall**: a source on an opaque cell (a wall torch set in its wall) shines from
//!   its cell into the open cells beside it, as its shadowcast starts there, and never through
//!   the cell: the cell stops sight and other lights as its wall does.
//! - **Wall completion**: an opaque cell within view range that bounds a transparent cell seen by
//!   light or darkvision is visible even outside line of sight (symmetric shadowcasting can show
//!   floor through a narrow gap without the walls around it). Such a cell shows only its terrain:
//!   never creatures, and nothing beyond it.
//!
//! **Hearing** ([`crate::noise`]): sounds the player heard during the last turn whose source cell
//! is not visible are perceived with their kind, volume, and a rough place (a cell the player
//! does not see, near the source); never with who made them. The music a performer plays is
//! heard by the same loudness rules, but placed at its instrument's own cell, a fixed piece of
//! scenery, seen or not, and with the performer's type, by which the client finds the piece: it
//! is never shown or named to the player (`played.rs`).
//!
//! **The below view** (`below.rs`, docs/dev/world.md): on a floor above the ground, a seen cell
//! of open air shows the cell of the level below at the same coordinates, and looking down
//! writes that level's memory.
//!
//! **Layout.** This module holds the snapshot ([`Perception`]), its computation, and what the
//! rules ask of it; `seeing.rs` the bond's viewpoint, `actors.rs` how a seen creature looks,
//! `below.rs` the level below as the air shows it;
//! `own.rs` and `seen.rs` the types the view hands out (what the player knows of themselves, and
//! of the world); `view.rs` [`PerceptionView`] and its accessors that read only the snapshot,
//! `truth.rs` those that read ground truth (with its review note), and `shop.rs` shops.

mod actors;
mod below;
mod casters;
mod lighting;
#[cfg(test)]
mod make_tests;
#[cfg(test)]
mod near_solid_tests;
mod own;
mod places;
#[cfg(test)]
mod places_tests;
mod played;
mod score;
mod seeing;
mod seen;
pub(crate) mod sensed;
mod shop;
pub(crate) mod snow;
mod truth;
mod view;
mod wronged;

pub use below::{BelowActor, BelowCell, BelowView};
pub use casters::{HiddenAir, HiddenCaster, UnseenCaster};
pub use own::OwnGathered;
pub use own::{
    Freshness, NeedView, OwnResource, OwnScribe, OwnSkill, OwnStudy, OwnTalent, OwnWeaponSkill,
    Progress, TalentView,
};
pub use places::Destination;
pub use played::Played;
pub use seen::{
    AllyView, CellView, Emitter, PerceivedLight, SeenActor, SeenBlaze, SeenGear, SeenLight, Shape,
};
pub use sensed::Sensed;
pub use shop::{Barter, ShopView};
pub use view::PerceptionView;

pub(crate) use seeing::Found;
use seeing::{Los, Seeing};
use seen::allies_of;

use crate::blood::Stain;
use crate::content::{
    Content, LevelKind, StatusId, TerrainDef, TerrainId, VisionProfile, ZoneKind,
};
use crate::geom::{Dir, Pos};
use crate::grid::Window;
use crate::light::{Light, LightCache, Sky};
use crate::noise::{self, PerceivedSound};
use crate::talent::TalentMods;
use crate::temperature::Temperature;
use crate::weather::Weather;
use crate::world::{ActorId, LevelState, WorldState};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// Maximum sight distance, however bright the light.
pub const VIEW_RADIUS: i32 = 40;

/// How the player sees a cell this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sight {
    Hidden,
    /// In line of sight and visible.
    Seen,
    /// An opaque cell outside line of sight, visible by wall completion: terrain only.
    Edge,
    /// Where a blind player senses someone: who stands there, and the terrain under them while
    /// they do; nothing that lies there, and nothing to remember.
    Sensed,
}

impl Sight {
    /// Whether who stands on the cell shows.
    fn shows_actors(self) -> bool {
        matches!(self, Sight::Seen | Sight::Sensed)
    }
}

/// Derived each turn from world state; not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Perception {
    viewer: Pos,
    /// The player's eyes: their vision profile as their talents change it
    /// ([`crate::world::WorldState::eyes`]).
    eye: VisionProfile,
    /// The sun, the moons, and the sky over a level under the open sky.
    sky: Option<Sky>,
    /// The temperature of the air where the player is.
    temperature: Temperature,
    /// Ambient plus sky light plus a room's glow; meaningful on visible cells only.
    base: Window<Light>,
    sight: Window<Sight>,
    /// Visible cells in the order they were found.
    visible_cells: Vec<Pos>,
    /// The creatures not shown whose shadows may fall on a cell seen, in position order
    /// ([`UnseenCaster`]).
    unseen_casters: Vec<UnseenCaster>,
    /// Perceived light; meaningful on visible cells only.
    light: Window<Light>,
    sources: Vec<SeenLight>,
    actors: Vec<SeenActor>,
    /// What the seen creatures (not the player) wear and wield, by actor, in slot order.
    gear: Vec<SeenGear>,
    /// The status effects that show on the seen creatures (not the player), by actor, the most
    /// important first.
    effects: Vec<(ActorId, StatusId)>,
    /// Sounds heard during the last turn from sources the player does not see.
    sounds: Vec<PerceivedSound>,
    /// The music the player hears played in the world (`played.rs`), the loudest first.
    played: Vec<Played>,
    /// Cells whose blood the player sees, in position order (none the snow buried).
    blood: Vec<Pos>,
    /// The snow the player perceives, under the open sky (`snow.rs`).
    snow: Option<snow::SeenSnow>,
    /// The leaves' prototypes this hour, on a level under the open sky (`crate::leaves::Seen`):
    /// a deciduous plant's colour.
    leaves: Option<crate::leaves::Seen>,
    /// Cells whose char the player sees, in position order (as blood).
    scorch: Vec<Pos>,
    /// Whether strong light dazzles the player's light-blind eyes (their race's `light_blind`).
    dazzled: bool,
    /// Whether the player averts their eyes from a gaze marked `averted` they see
    /// (`world/creatures/avert.rs`): derived here, never saved.
    averted: bool,
    /// The disguised mimics of the level (`world/creatures/mimic.rs`), by position: each is a shut chest to
    /// the player, never an actor, but those Chest-wise sees through.
    disguises: Vec<Disguise>,
    /// Those on the level the player does not see for being unseen (`world/creatures/unseen.rs`), in
    /// actor id order.
    concealed: Vec<crate::world::Concealed>,
    /// The actors the player's own eyes reach, noticed or not, in actor id order: whom their
    /// look is at (`world/combat/notice.rs`, `World::player_looks`).
    reached: Vec<ActorId>,
    /// An unseen shadowy creature is within the `[unseen]` draught of `data/rules/tuning.toml`
    /// of the player: they feel
    /// its cold.
    draught: bool,
    /// The zones on the cells the player sees (`world/magic/zone.rs`), by position, and the near
    /// face of smoke seen from outside ([`PerceptionView::smoke_face`]).
    zones: BTreeMap<Pos, ZoneKind>,
    /// The player's allies, wherever they are (`world/allies/ally.rs`), in actor id order: the player
    /// knows their own.
    allies: Vec<AllyView>,
    /// What the player may treat on their allies beside them (`world/health/heal.rs`): they know their
    /// own allies' hurts.
    ally_ailments: Vec<crate::heal::OwnAilment>,
    /// The ways to the player's kept beasts and escorts beside them (`world/health/heal.rs`,
    /// `world/people/escort.rs`), in direction order: those who take what the player gives.
    kept_beside: Vec<crate::geom::Dir>,
    /// An escort of the player's stands beside them (`world/people/escort.rs`): the Give list holds
    /// anything one could put on.
    escort_beside: bool,
    /// The level below as the air cells in sight show it (`below.rs`): on a floor above the
    /// ground whose level below exists.
    below: Option<below::Below>,
    /// What the player senses on cells they do not see (the Fyrwit's Sense power, `sensed.rs`),
    /// in position order.
    sensed: Vec<Sensed>,
}

/// A disguised mimic as the snapshot hides it: a shut chest of its level's band at its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Disguise {
    pos: Pos,
    /// The shut chest terrain it shows.
    terrain: TerrainId,
    /// Its level, which names the chest's band (the floor's, as a chest's).
    level: u8,
}

/// What every step of [`Perception::compute`] reads: the world, the player's level and cell,
/// their talents and eyes, and the sky over them.
struct Viewing<'a> {
    state: &'a WorldState,
    content: &'a Content,
    level: &'a LevelState,
    viewer: Pos,
    talents: &'a TalentMods,
    /// The player's eyes: their vision profile as their talents change it.
    eye: VisionProfile,
    /// The sun, the moons, and the sky over a level under the open sky.
    sky: Option<Sky>,
    /// Whether the level is the overworld, seen at map scale (the module docs).
    overworld: bool,
}

impl Viewing<'_> {
    fn is_opaque(&self, p: Pos) -> bool {
        self.level.is_opaque(self.content, p)
    }

    /// The terrain at `p`, if on the level.
    fn terrain(&self, p: Pos) -> Option<&TerrainDef> {
        self.level.terrain.get(p).map(|t| self.content.terrain(*t))
    }

    /// Whether `p` is under the open sky (no roof).
    fn exposed(&self, p: Pos) -> bool {
        self.level.terrain.get(p).is_some() && !self.level.roofed_at(self.content, p)
    }

    /// What a darkness leaves of `light` at `p`: none of it. To the blind it is all darkness.
    fn shade(&self, p: Pos, light: Light) -> Light {
        if self.talents.senses.blind.is_some() {
            return Light::DARK;
        }
        self.level.shade(p, light, self.state.time)
    }
}

/// The zones on the cells the player sees, by position: smoke is seen where sight stops at it, if
/// the `light` there shows it, though what is in it is not.
fn zones_seen(
    v: &Viewing,
    los: &Los,
    seeing: &Seeing,
    light: &Window<Light>,
) -> BTreeMap<Pos, ZoneKind> {
    let (level, now) = (v.level, v.state.time);
    if level.zones.is_empty() {
        return BTreeMap::new();
    }
    let smoke = (los.cells.iter())
        .filter(|&&p| level.smoky(p, now) && seeing.sees(v, light[p], p.dist2(v.viewer)));
    (seeing.visible_cells.iter().chain(smoke))
        .filter_map(|&p| Some((p, level.zone_at(p, now)?.kind())))
        .collect()
}

/// The cells of `stains` (blood or char) the player sees: on an open cell in sight; on a wall,
/// where a stained face is seen.
fn stained(v: &Viewing, seeing: &Seeing, stains: &BTreeMap<Pos, Stain>) -> Vec<Pos> {
    let sight = &seeing.sight;
    (stains.iter())
        .filter(|(p, stain)| {
            let p = **p;
            if !v.is_opaque(p) {
                return sight.get(p) == Some(&Sight::Seen);
            }
            let faces = |d: Dir| stain.faces == 0 || stain.on_face(d);
            sight.get(p).is_some_and(|s| *s != Sight::Hidden)
                && Dir::ALL.into_iter().filter(|d| faces(*d)).any(|d| {
                    let q = p.step(d);
                    sight.get(q) == Some(&Sight::Seen) && !v.is_opaque(q)
                })
        })
        .map(|(p, _)| *p)
        .collect()
}

/// How far from an open cell seen a solid cell not seen still shades it, in cells each way.
pub const SHADE_REACH: i32 = 2;

/// Sounds the player heard whose source they do not see, each on the cell their hearing check
/// placed it (`world/turn/hearing.rs`).
fn heard(
    v: &Viewing,
    sight: &Window<Sight>,
    concealed: &[crate::world::Concealed],
) -> Vec<PerceivedSound> {
    let viewer = v.viewer;
    let hidden = |p: Pos| {
        p != viewer
            && (sight.get(p) == Some(&Sight::Hidden) || concealed.iter().any(|c| c.pos == p))
    };
    noise::perceive(&v.state.player().heard, hidden)
}

/// What every step reads, made for the player of `state` with `talents`, `eye`, and `sky`.
fn viewing<'a>(
    state: &'a WorldState,
    content: &'a Content,
    talents: &'a TalentMods,
    eye: VisionProfile,
    sky: Option<Sky>,
) -> Viewing<'a> {
    let level = state.current();
    Viewing {
        state,
        content,
        level,
        viewer: state.player().pos,
        talents,
        eye,
        sky,
        // On the overworld, daylight (and moonlight, and rain) sets how far one sees; light
        // does not matter.
        overworld: level.kind() == LevelKind::Overworld,
    }
}

/// The snapshot's parts that depend on the actors (the noticed set among them).
struct Actors {
    seen: actors::Seen,
    sounds: Vec<PerceivedSound>,
    sensed: Vec<Sensed>,
    allies: Vec<AllyView>,
    ally_ailments: Vec<crate::heal::OwnAilment>,
    kept_beside: Vec<Dir>,
    escort_beside: bool,
}

/// The steps that depend on the actors, over the cells `sight` shows by `light` and what else
/// the cells seen `found`: the creatures seen (`actors.rs`), the sounds placed on the cells of
/// the unseen, what Sense finds, and the player's allies.
fn see_actors(
    v: &Viewing,
    sight: &Window<Sight>,
    found: &Found,
    light: &Window<Light>,
    lights: &mut LightCache,
) -> Actors {
    let (state, content) = (v.state, v.content);
    let seen = actors::seen(v, sight, found, light, lights);
    let sounds = heard(v, sight, &seen.concealed);
    let sensed = sensed::sensed(v, sight, &seen.disguises);
    let beside = crate::world::allies_beside(state);
    Actors {
        sounds,
        sensed,
        seen,
        allies: allies_of(state, content),
        ally_ailments: crate::heal::of_allies(&beside, content),
        kept_beside: (beside.iter())
            .filter(|(_, a)| a.kept().is_some() || a.escorting().is_some())
            .map(|(d, _)| *d)
            .collect(),
        escort_beside: beside.iter().any(|(_, a)| a.escorting().is_some()),
    }
}

impl Perception {
    /// Computes what the player perceives on their current level: line of sight, light, and
    /// visibility. Light masks come from (and are added to) `lights`.
    pub(crate) fn compute(
        state: &WorldState,
        content: &Content,
        lights: &mut LightCache,
        cover: &crate::snow::Cover<'_>,
        leaves: Option<crate::leaves::Seen>,
    ) -> Self {
        Self::look(state, content, lights, cover, leaves).0
    }

    /// [`Perception::compute`], and what its creatures step read of the cells seen, for
    /// [`Perception::see_actors_again`].
    ///
    /// The steps, in order: line of sight (`seeing.rs`), light on the cells in it
    /// (`lighting.rs`), the cells seen by that light, the walls seen by the light beside them, the zones, blood, snow, char, music, and the level below; then what depends
    /// on the actors ([`see_actors`]).
    pub(crate) fn look(
        state: &WorldState,
        content: &Content,
        lights: &mut LightCache,
        cover: &crate::snow::Cover<'_>,
        leaves: Option<crate::leaves::Seen>,
    ) -> (Self, Found) {
        let level = state.current();
        let talents = state.player().talent_mods(content);
        let v = viewing(
            state,
            content,
            talents,
            state.eyes(content),
            state.sky(content),
        );
        let los = seeing::line_of_sight(&v);
        let mut lighting = lighting::light(&v, &los, lights);
        let mut seeing = Seeing::see(&v, &los, &lighting.light, lights);
        seeing.see_walls(&v, &los, &lighting.light, lighting.ambient);
        let zones = zones_seen(&v, &los, &seeing, &lighting.light);
        let sources = lighting.sources(|p| seeing.is_visible(p) || zones.contains_key(&p));
        // Blood and char: on an open cell in sight; on a wall, where a stained face is seen.
        let blood = snow::unburied(&v, cover, stained(&v, &seeing, &level.blood));
        let snow = snow::seen(&v, &seeing, cover);
        let scorch = stained(&v, &seeing, &level.scorch);
        let played = played::played(&v, &seeing);
        let below = below::see(&v, &seeing);
        // The player feels the air where they stand: fixed underground, the weather's under the
        // open sky, and what a hot or a cold room adds.
        let temperature = state.temperature_at(level, content, state.time, v.viewer);
        let Seeing {
            sight,
            visible_cells,
            dazzled,
            scented,
            by_eye,
            bond_known,
            ..
        } = seeing;
        let found = Found {
            scented,
            by_eye,
            bond_known,
        };
        let light = lighting.light;
        let actors = see_actors(&v, &sight, &found, &light, lights);
        let mut perception = Self {
            viewer: v.viewer,
            eye: v.eye,
            sky: v.sky,
            temperature,
            base: lighting.base,
            sight,
            visible_cells,
            unseen_casters: Vec::new(),
            light,
            sources,
            actors: Vec::new(),
            gear: Vec::new(),
            effects: Vec::new(),
            sounds: Vec::new(),
            played,
            blood,
            snow,
            leaves,
            scorch,
            dazzled,
            averted: false,
            disguises: Vec::new(),
            concealed: Vec::new(),
            reached: Vec::new(),
            draught: false,
            zones,
            allies: Vec::new(),
            ally_ailments: Vec::new(),
            kept_beside: Vec::new(),
            escort_beside: false,
            below,
            sensed: Vec::new(),
        };
        perception.set_actors(actors);
        (perception, found)
    }

    /// The second pass of a turn's snapshot, after the player's look changed whom they have
    /// noticed (`World::look_round`): the creatures seen and all that depends on them made
    /// again, over the cells, light, and the rest the first pass (`found`) found, which the
    /// look does not change.
    pub(crate) fn see_actors_again(
        &mut self,
        state: &WorldState,
        content: &Content,
        lights: &mut LightCache,
        found: &Found,
    ) {
        let talents = state.player().talent_mods(content);
        let v = viewing(state, content, talents, self.eye.clone(), self.sky.clone());
        let actors = see_actors(&v, &self.sight, found, &self.light, lights);
        self.set_actors(actors);
    }

    /// Puts what [`see_actors`] made in the snapshot.
    fn set_actors(&mut self, actors: Actors) {
        let Actors {
            seen,
            sounds,
            sensed,
            allies,
            ally_ailments,
            kept_beside,
            escort_beside,
        } = actors;
        self.actors = seen.actors;
        self.gear = seen.gear;
        self.effects = seen.effects;
        self.averted = seen.averted;
        self.disguises = seen.disguises;
        self.concealed = seen.concealed;
        self.unseen_casters = seen.casters;
        self.reached = seen.reached;
        self.draught = seen.draught;
        self.sounds = sounds;
        self.sensed = sensed;
        self.allies = allies;
        self.ally_ailments = ally_ailments;
        self.kept_beside = kept_beside;
        self.escort_beside = escort_beside;
    }

    /// The level below as the air shows it, if the player stands on a floor above the ground
    /// whose level below exists.
    pub(crate) fn below(&self) -> Option<&below::Below> {
        self.below.as_ref()
    }

    /// Writes what the player sees into memory: the current level's ([`Perception::remember`])
    /// and, from a floor above the ground, the level below's ([`below::Below::remember`]).
    pub(crate) fn remember_in(&self, state: &mut WorldState, content: &Content) {
        let current = state.current_level.clone();
        if let Some(level) = state.levels.get_mut(&current) {
            self.remember(level, content);
        }
        if let Some(below) = &self.below
            && let Some(under) = state.levels.get_mut(&below.level)
        {
            below.remember(under);
        }
    }

    /// The disguised mimic at `p` as the snapshot hides it, if one stands there.
    fn disguise_at(&self, p: Pos) -> Option<&Disguise> {
        self.disguises.iter().find(|d| d.pos == p)
    }

    /// Whether the player sees the cell `p` itself (in line of sight, not a completed wall),
    /// whatever stands there.
    pub(crate) fn in_sight(&self, p: Pos) -> bool {
        self.sight.get(p) == Some(&Sight::Seen)
    }

    /// Whether strong light dazzles the player's light-blind eyes.
    pub(crate) fn dazzled(&self) -> bool {
        self.dazzled
    }

    /// Whether the player averts their eyes from a gaze marked `averted` (`world/creatures/avert.rs`).
    pub(crate) fn averted(&self) -> bool {
        self.averted
    }

    /// Sounds heard during the last turn from sources the player does not see.
    pub(crate) fn sounds(&self) -> &[PerceivedSound] {
        &self.sounds
    }

    /// The weather, under the open sky.
    pub(crate) fn weather(&self) -> Option<Weather> {
        self.sky.as_ref().map(|s| s.conditions.weather)
    }

    /// Whether it snows, under the open sky.
    pub(crate) fn snows(&self) -> bool {
        self.snow.as_ref().is_some_and(|s| s.snows)
    }

    /// Whether the cell's terrain is visible (in sight, or a completed wall).
    pub(crate) fn is_visible(&self, p: Pos) -> bool {
        self.sight.get(p).is_some_and(|s| *s != Sight::Hidden)
    }

    /// The one the player does not see for being unseen at `p`, if any.
    fn concealed_at(&self, p: Pos) -> Option<&crate::world::Concealed> {
        self.concealed.iter().find(|c| c.pos == p)
    }

    /// Whether actor `id` is one the player does not see for being unseen (`world/creatures/unseen.rs`).
    pub(crate) fn conceals(&self, id: ActorId) -> bool {
        self.concealed.iter().any(|c| c.id == id)
    }

    /// The actors the player's own eyes reach, noticed or not (`world/combat/notice.rs`).
    pub(crate) fn reached(&self) -> &[ActorId] {
        &self.reached
    }

    /// Whether an unseen shadowy creature is near enough for the player to feel its draught.
    pub(crate) fn draught(&self) -> bool {
        self.draught
    }

    /// Whether actor `id` is among those the player sees (a disguised mimic is not, unless
    /// Chest-wise sees through it).
    pub(crate) fn shows(&self, id: ActorId) -> bool {
        self.actors.iter().any(|a| a.id == id)
    }

    /// Whether creatures at `p` can be seen: only in line of sight, never on completed walls.
    /// A disguised mimic's cell shows a chest, and no one in it.
    pub(crate) fn sees_actors_at(&self, p: Pos) -> bool {
        self.sight.get(p).is_some_and(|s| s.shows_actors())
            && self.disguise_at(p).is_none()
            && self.concealed_at(p).is_none()
    }

    /// Whether what lies at `p` can be seen: where creatures can, but for one only sensed there.
    pub(crate) fn sees_things_at(&self, p: Pos) -> bool {
        self.in_sight(p) && self.sees_actors_at(p)
    }

    /// Whether the player sees the blood at `p` (module docs).
    pub(crate) fn sees_blood_at(&self, p: Pos) -> bool {
        self.blood.binary_search(&p).is_ok()
    }

    /// Whether the player sees the char at `p` (as blood).
    pub(crate) fn sees_scorch_at(&self, p: Pos) -> bool {
        self.scorch.binary_search(&p).is_ok()
    }

    /// Writes currently visible terrain, the piles and known traps on cells in sight, and the
    /// blood seen into the level's memory. Blood on a wall seen only from its clean side is
    /// remembered as it was.
    pub(crate) fn remember(&self, level: &mut LevelState, content: &Content) {
        let mut grounds = BTreeMap::new();
        let seen = |p: &Pos| self.is_visible(*p) && self.sight[*p] != Sight::Sensed;
        for &p in self.visible_cells.iter().filter(|p| seen(p)) {
            let terrain = self.disguise_at(p).map_or(level.terrain[p], |d| d.terrain);
            level.terrain.remember(p, terrain);
            // The ground a feature, a door, or a fire is seen on.
            if content.terrain(terrain).on_ground()
                && let Some(ground) = level.ground_at(content, p)
            {
                grounds.insert(p, ground);
            }
        }
        let view = self.sight.columns();
        let bare = |p: &Pos| seen(p) && !grounds.contains_key(p);
        recall(&mut level.ground_memory, &view, bare, &grounds);
        for (shown, lying, memory) in [
            (&self.blood, &level.blood, &mut level.blood_memory),
            (&self.scorch, &level.scorch, &mut level.scorch_memory),
        ] {
            let clean = |p: &Pos| seen(p) && !lying.contains_key(p);
            let now = shown.iter().filter_map(|p| lying.get_key_value(p));
            recall(memory, &view, clean, now);
        }
        // Smoke is seen from outside it too, on cells not seen.
        let clear = |p: &Pos| seen(p) && !self.zones.contains_key(p);
        recall(&mut level.zone_memory, &view, clear, &self.zones);

        let open = |p: &Pos| self.sees_things_at(*p);
        let traps = (level.traps.range(view.clone()))
            .filter(|(p, trap)| trap.known && open(p))
            .map(|(p, trap)| (p, &trap.kind));
        let none = |p: &Pos| open(p) && level.traps.get(p).is_none_or(|t| !t.known);
        recall(&mut level.trap_memory, &view, none, traps);
        let piles = level.objects.range(view.clone()).filter(|(p, _)| open(p));
        let empty = |p: &Pos| open(p) && !level.objects.contains_key(p);
        recall(&mut level.object_memory, &view, empty, piles);
    }
}

/// Brings what is remembered of one layer up to what is seen: forgotten on the cells of `view`
/// seen to hold nothing (`empty`), and as it is `now` on the cells seen to hold something.
fn recall<'a, T: Clone + PartialEq + 'a>(
    memory: &mut BTreeMap<Pos, T>,
    view: &RangeInclusive<Pos>,
    empty: impl Fn(&Pos) -> bool,
    now: impl IntoIterator<Item = (&'a Pos, &'a T)>,
) {
    memory
        .extract_if(view.clone(), |p, _| empty(p))
        .for_each(drop);
    for (p, thing) in now {
        if memory.get(p) != Some(thing) {
            memory.insert(*p, thing.clone());
        }
    }
}
