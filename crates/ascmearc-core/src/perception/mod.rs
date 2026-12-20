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
//! **The unseen** (`world/creatures/unseen.rs`): a shadowy creature on a cell dim to the player's eyes
//! (not beside them) and an invisible one anywhere are left out of the actors, and their cells
//! show no one ([`Perception::sees_actors_at`]), unless Seeing, Blood scent, the companion's nose,
//! or a blow that just found it shows them; their cells count as hidden to the player's hearing,
//! so what they make is heard there.
//!
//! **Hunter's bond** (`TalentMods::shared_sight`): with the player's companion
//! on their level, a **second viewpoint** ([`seeing::BondView`]): the cells the companion sees by
//! its own line of sight and eyes ([`crate::sight::sees_by`], creature sight's rule) are seen,
//! with wall completion around them, and so are the cells of the hostiles its nose finds
//! ([`crate::world::smelt`]: within its `nose`, through the dark and closed doors). The light grid
//! covers its line of sight too, perceived by the player's eye. Dazzle does not touch it.
//! A **greater familiar** (a tier with `senses`, `world::familiar_powers`) opens the same
//! viewpoint on the player's familiar, its nose reaching at least `familiars.toml`'s `nose`.
//!
//! The overworld is seen at map scale instead: a cell is visible iff it is in line of sight
//! within the daylight sight radius ([`daylight::overworld_sight`]: day 9, twilight 5, night 2,
//! more under a bright moon, less in rain; Moon-eyed adds its cells at night), whatever its
//! light; eyes and darkvision do not change that.
//!
//! **Weather** ([`crate::weather`]) is known only under the open sky: on such a level the sky
//! carries it ([`PerceptionView::weather`]), and its clouds dim the sun, the moons, and the sky.
//!
//! Light on a transparent cell is the ambient light of the place the viewer is in (the level's;
//! on a chunked level the viewer's chunk's), plus the light of every source that reaches it
//! (light does not bounce, #3373). On a level under the open sky ([`Sky`]) the **sun** by day and
//! the **moons** by night are more sources (directional, shaded by tall terrain; see
//! [`crate::light::Sun`] and [`crate::light::Moon`]), and the **sky** lights every cell that is
//! not roofed. Ambient plus sky (plus a sanctuary's glow, below) is the cell's *base light*:
//! steady, and not tied to one source.
//!
//! A **special room** changes the light inside it: a shadowed room
//! keeps only part of every bit of it (base light and each source's contribution alike, so they
//! still add up), and a sanctuary's glow adds to the base light like ambient light (on walls
//! through the wall-face rule, from the room's side only). Creature sight finds the same light.
//!
//! Opaque cells follow two extra rules:
//! - **Wall faces**: an opaque cell is lit by a source as a transparent cell at its own distance
//!   would be, but only if the viewer sees a face the source lights (an adjacent visible
//!   transparent cell receives the same source), so light never leaks through a wall to a viewer
//!   on its dark side. Its sky light and glow are the brightest of its visible transparent
//!   neighbors'.
//! - **A light in a wall**: a source on an opaque cell (a wall torch set in its wall) shines from
//!   its cell into the open cells beside it, as its shadowcast starts there, and never through
//!   the cell: the cell stops sight and other lights as its wall does, and shows its own light
//!   by the wall-face rule.
//! - **Wall completion**: an opaque cell within view range that bounds a transparent cell seen by
//!   light or darkvision is visible even outside line of sight (symmetric shadowcasting can show
//!   floor through a narrow gap without the walls around it). Such a cell shows only its terrain
//!   and wall-face light: never creatures, and nothing beyond it.
//!
//! **Hearing** ([`crate::noise`]): sounds the player heard during the last turn whose source cell
//! is not visible are perceived with their kind, volume, and a rough place (a cell the player
//! does not see, near the source); never with who made them. The music a performer plays is
//! heard by the same loudness rules, but placed at its instrument's own cell, a fixed piece of
//! scenery, seen or not (`played.rs`, #2457).
//!
//! **The below view** (`below.rs`, docs/dev/towers.md): on a floor above the ground, a seen cell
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
mod played;
mod score;
mod seeing;
mod seen;
pub(crate) mod sensed;
mod shop;
pub(crate) mod snow;
mod truth;
mod view;

pub use below::{BelowActor, BelowCell, BelowView};
pub use casters::HiddenCaster;
pub use own::OwnGathered;
pub use own::{
    Freshness, NeedView, OwnResource, OwnScribe, OwnSkill, OwnStudy, OwnTalent, OwnWeaponSkill,
    Progress, TalentView,
};
pub use played::Played;
pub use seen::{
    AllyView, CellView, Emitter, PerceivedLight, SeenActor, SeenBlaze, SeenGear, SeenLight, Shape,
};
pub use sensed::Sensed;
pub use shop::{Sale, ShopView};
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
}

/// Derived each turn from world state; not saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Perception {
    viewer: Pos,
    /// The player's eyes: their vision profile as their talents change it
    /// ([`crate::world::WorldState::eyes`]).
    eye: VisionProfile,
    /// Perceived ambient light.
    ambient: Light,
    /// The sun, the moons, and the sky over a level under the open sky.
    sky: Option<Sky>,
    /// The temperature of the air where the player is.
    temperature: Temperature,
    /// Ambient plus sky light plus a room's glow; meaningful on visible cells only.
    base: Window<Light>,
    sight: Window<Sight>,
    /// Visible cells in the order they were found.
    visible_cells: Vec<Pos>,
    /// The solid cells not seen within [`SHADE_REACH`] of an open cell seen, in position order
    /// (`near_solid`): seen floor shades by walls the player has not seen (spec/04-perception.md
    /// "The perception snapshot"), never drawn themselves.
    near_solid: Vec<Pos>,
    /// The cells not seen whose sky shadow, drawn by their glyph, falls on open ground seen, in
    /// position order ([`casters::hidden`]).
    hidden_casters: Vec<HiddenCaster>,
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
    /// Cells where the player sees an image of a hall of mirrors (shown among `actors`).
    images: Vec<Pos>,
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
    /// The zones on the cells the player sees (`world/magic/zone.rs`), by position.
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
        self.terrain(p).is_some_and(|t| !t.roofed)
    }

    /// A shadowed room keeps only part of every bit of a cell's light: its base light and each
    /// source's contribution alike, so they still add up to the whole.
    fn shade(&self, p: Pos, light: Light) -> Light {
        self.level.shade(self.content, p, light, self.state.time)
    }
}

/// The zones on the cells the player sees, by position: smoke is seen where sight stops at it,
/// though what is in it is not.
fn zones_seen(v: &Viewing, los: &Los, seeing: &Seeing) -> BTreeMap<Pos, ZoneKind> {
    let (level, now) = (v.level, v.state.time);
    if level.zones.is_empty() {
        return BTreeMap::new();
    }
    let smoke = (los.cells.iter()).filter(|&&p| level.smoky(p, now));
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

/// The solid cells (neither walkable nor see-through) on the level that are not seen but lie
/// within [`SHADE_REACH`] of an open cell seen, from the true map, in position order: what the
/// shade on the cells seen is drawn from. An object standing in the open (a tree, a stone: what
/// stands up on its ground, set in no wall) is none, as it is none in sight. Each cell of the open cells' box is looked at once
/// (#3601: a town's open view looked at each 25 times, into a set): the reach is marked down
/// each column, then read across the columns, in position order (by x, then y).
fn near_solid(v: &Viewing, seeing: &Seeing) -> Vec<Pos> {
    let seen = |p: Pos| seeing.sight.get(p).is_some_and(|s| *s != Sight::Hidden);
    let terrain = |p: Pos| v.level.terrain.get(p).copied();
    let solid = |p: Pos| {
        terrain(p).is_some_and(|t| {
            let def = v.content.terrain(t);
            let object =
                def.stands_up() && crate::ground::wall_beside(v.content, t, p, terrain).is_none();
            !def.walkable && !def.transparent && !object
        })
    };
    let open: Vec<Pos> = (seeing.visible_cells.iter().copied())
        .filter(|&p| !v.is_opaque(p))
        .collect();
    let Some(&first) = open.first() else {
        return Vec::new();
    };
    let r = SHADE_REACH;
    let (lo, hi) = open.iter().fold((first, first), |(lo, hi), p| {
        let lo = Pos::new(lo.x.min(p.x), lo.y.min(p.y));
        (lo, Pos::new(hi.x.max(p.x), hi.y.max(p.y)))
    });
    let (x0, y0, x1) = (lo.x - r, lo.y - r, hi.x + r);
    let h = hi.y + r - y0 + 1;
    let at = |x: i32, y: i32| ((x - x0) * h + (y - y0)) as usize;
    // Within the reach down its column of an open cell seen (the box pads every column).
    let mut column = vec![false; at(x1 + 1, y0)];
    for p in &open {
        let i = at(p.x, p.y);
        column[i - r as usize..=i + r as usize].fill(true);
    }
    let mut cells = Vec::new();
    for x in x0..=x1 {
        let across = (x - r).max(x0)..=(x + r).min(x1);
        for y in y0..y0 + h {
            let p = Pos::new(x, y);
            if across.clone().any(|c| column[at(c, y)]) && !seen(p) && solid(p) {
                cells.push(p);
            }
        }
    }
    cells
}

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
        overworld: level.record.kind == LevelKind::Overworld,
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
    /// (`lighting.rs`), the cells seen by that light, light on the wall faces seen, the walls
    /// seen by it, the zones, blood, snow, char, music, and the level below; then what depends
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
            &talents,
            state.eyes(content),
            state.sky(content),
        );
        let los = seeing::line_of_sight(&v);
        let mut lighting = lighting::light(&v, &los, lights);
        let mut seeing = Seeing::see(
            &v,
            &los,
            &lighting.light,
            lighting.unnoticed.as_ref(),
            lights,
        );
        lighting.light_faces(&v, &los, &seeing);
        seeing.see_walls(&v, &los, &lighting.light);
        let sources = lighting.sources(&seeing);
        let near_solid = near_solid(&v, &seeing);
        let hidden_casters = casters::hidden(&v, &seeing);
        let zones = zones_seen(&v, &los, &seeing);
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
            unnoticed: lighting.unnoticed,
            bond_known,
        };
        let light = lighting.light;
        let actors = see_actors(&v, &sight, &found, &light, lights);
        let mut perception = Self {
            viewer: v.viewer,
            eye: v.eye,
            ambient: lighting.ambient,
            sky: v.sky,
            temperature,
            base: lighting.base,
            sight,
            visible_cells,
            near_solid,
            hidden_casters,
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
            images: Vec::new(),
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
        let v = viewing(state, content, &talents, self.eye.clone(), self.sky.clone());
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
        self.images = seen.images;
        self.averted = seen.averted;
        self.disguises = seen.disguises;
        self.concealed = seen.concealed;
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

    /// Whether the player sees an image of a hall of mirrors at `p` (`world/fixtures/mirrors.rs`): a
    /// step or a blow there meets only glass.
    pub(crate) fn shows_image_at(&self, p: Pos) -> bool {
        self.images.contains(&p)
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

    /// Whether `p` is a solid cell not seen within [`SHADE_REACH`] of an open cell seen.
    pub(crate) fn is_near_solid(&self, p: Pos) -> bool {
        self.near_solid.binary_search(&p).is_ok()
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
        self.sight.get(p) == Some(&Sight::Seen)
            && self.disguise_at(p).is_none()
            && self.concealed_at(p).is_none()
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
        for &p in &self.blood {
            if let Some(stain) = level.blood.get(&p)
                && level.blood_memory.get(&p) != Some(stain)
            {
                level.blood_memory.insert(p, *stain);
            }
        }
        for &p in &self.scorch {
            if let Some(stain) = level.scorch.get(&p)
                && level.scorch_memory.get(&p) != Some(stain)
            {
                level.scorch_memory.insert(p, *stain);
            }
        }
        // The zones seen; with none seen and none remembered, nothing to look at.
        if !self.zones.is_empty() || !level.zone_memory.is_empty() {
            for &p in &self.visible_cells {
                match self.zones.get(&p) {
                    Some(&kind) => {
                        level.zone_memory.insert(p, kind);
                    }
                    None => {
                        level.zone_memory.remove(&p);
                    }
                }
            }
            // Smoke seen from outside it, on cells not seen.
            for (&p, &kind) in &self.zones {
                level.zone_memory.insert(p, kind);
            }
        }
        for &p in &self.visible_cells {
            let terrain = self.disguise_at(p).map_or(level.terrain[p], |d| d.terrain);
            level.terrain.remember(p, terrain);
            // The ground a feature is seen standing on.
            let feature = content.terrain(terrain).ground.is_some();
            match level.ground_at(content, p).filter(|_| feature) {
                Some(ground) if level.ground_memory.get(&p) != Some(&ground) => {
                    level.ground_memory.insert(p, ground);
                }
                Some(_) => {}
                None => {
                    level.ground_memory.remove(&p);
                }
            }
            if !level.blood.contains_key(&p) {
                level.blood_memory.remove(&p);
            }
            if !level.scorch.contains_key(&p) {
                level.scorch_memory.remove(&p);
            }
            if !self.sees_actors_at(p) {
                continue;
            }
            match level.traps.get(&p).filter(|t| t.known) {
                Some(trap) => {
                    level.trap_memory.insert(p, trap.kind);
                }
                None => {
                    level.trap_memory.remove(&p);
                }
            }
            match level.objects.get(&p) {
                Some(pile) if level.object_memory.get(&p) != Some(pile) => {
                    level.object_memory.insert(p, pile.clone());
                }
                Some(_) => {}
                None => {
                    level.object_memory.remove(&p);
                }
            }
        }
    }
}
