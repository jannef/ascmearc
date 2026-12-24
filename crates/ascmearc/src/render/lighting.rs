//! Visual lighting: the game's light as the map is drawn with it. The client packs the
//! perceived light when the snapshot changes, about once a turn ([`VisualLight::pack`]), and the
//! GPU makes the picture's light from it every frame something in it moves (the engine's compose
//! pass, `compose_light.wgsl`): flicker, cloud shadows, creature shadows, light easing in,
//! the spells' flashes and darkening, slow eyes, and the client's own moving lights. Nothing here
//! runs per frame but [`VisualLight::params`], a few numbers. Gameplay never reads any of it.
//!
//! [`VisualLight::pack`] covers the map grid's cells plus a margin ([`margin`]). For
//! each visible cell it takes the base light (ambient + sky, steady) and every source's
//! contribution, and folds in the presentation rules: UV light as a violet tint (perception
//! reports UV only to eyes that see it) and the [`darkvision`] fade. The frame carries it when
//! it changed ([`VisualLight::take`], `Frame::light`), as textures aligned with the map grid:
//! - the base light: what is steady and no light of the table's (ambient, the moons',
//!   darkvision's glow, the lights past the slots);
//! - the flags: [`LIT`] on visible cells, [`OPAQUE`] on walls ([`IN_WALL`] on a wall torch in
//!   one), [`OCCUPIED`] on cells with a glyph of their own (the glow layer's shader reads it
//!   too), [`CASTER`] on the creatures' cells, those not shown too, and [`MARKED`] on
//!   cells out of sight a running effect was seen over (the LOS mask's, [`VisualLight::mark`]);
//!   the colour saturation (green, [`saturation_byte`]); and the field light (blue and alpha,
//!   [`frontend::field_light_bytes`]): the level a particle field's light range is tested
//!   against, the brightest channel of the snapshot's steady light, so a field never pops with a
//!   flash, a spell's or a missile's light, flicker, a shadow, the spells' darkening, or the
//!   eyes;
//! - each cell's reach and share of the table's point lights ([`super::light_sources`]), which
//!   the GPU sums from each light's place, so that at a cell's centre the sum is the game's
//!   light;
//! - the sky's light apart (the sun's, or by night the brighter moon's), which the cloud
//!   shadows ([`super::clouds`]) scale;
//! - where light rose, the share it eases in from ([`super::rising_light`], behind `motion`).
//!
//! The frame's own part ([`VisualLight::params`], [`Moment`]): moving lights ([`Transients`]: a
//! burning missile lights its surroundings as it flies, and the light of one that has landed
//! in the rules but is still flying on screen is held back until it arrives), the spell effects'
//! lights ([`SpellLights`], in any color), their darkening (everything but their own light and
//! the flashes is scaled down, and so is the readability floor: [`Moment::keep`]), the flashes'
//! visual fades, and slow eyes. A light of the client's own lights every lit cell it has a
//! straight way to past the walls the player knows.
//!
//! Every creature but the invisible casts shadows, shown or not
//! (`PerceptionView::unseen_casters`), and none with reduced effects. The lowest graphics quality
//! draws the game's light flat and steady: no flicker, clouds, shadows, ease, or lights of the
//! client's own (`LightMode::Flat`).
//!
//! The console shader (`lighting.wgsl`) lights terrain per pixel, interpolating between cell
//! centers (`light_table.wgsl`). A neighbor only contributes if it is lit and transparent,
//! so light never bleeds across walls or into unseen or remembered cells. Unlit cells
//! (remembered terrain, the UI console) are drawn as they are. Free glyphs are lit by the same
//! functions in `free_glyph.wgsl`.

use super::VisualTime;
use super::casts;
use super::grid::{MapGrid, point};
use super::light_sources::{Collected, Collector, KEEP, REACH};
use super::rising_light::{EASE_SECONDS, Easing};
use crate::frontend::{
    self, CloudShadows, CreatureShadows, Flicker, LightEase, LightMode, LightParams, PointLight,
    SkyShadow,
};
use crate::game::Game;
use crate::looks::MAX_DARKEN;
use crate::ui::held::Held;
use ascmearc_simulation::Pos;
use ascmearc_simulation::content::{Content, Form, LightId, Stability, ZoneKind};
use ascmearc_simulation::fov::{compute_fov, radius2};
use ascmearc_simulation::light::{Light, SHADOW_ONE, ShadowSteps, falloff};
use ascmearc_simulation::perception::{CellView, Emitter, HiddenCaster, PerceptionView, SeenLight};
use glam::{IVec2, UVec2, Vec2, Vec3, Vec4};

/// The fewest cells of light around the map grid on each side, and of the solid cells ([`margin`]).
pub const MARGIN: i32 = 8;

/// Cells of light around the grid of `size` cells from `origin` on, and of the solid cells: the
/// longest shadow a lamp off the grid throws onto it starts within them, from a thing nearer than
/// the lamp, so as many as the farthest-reaching such lamp's radius.
pub fn margin(view: &PerceptionView<'_>, origin: IVec2, size: UVec2) -> i32 {
    let off = |p: Pos| cell_index(origin, size, IVec2::new(p.x, p.y)).is_none();
    (view.light_sources().iter())
        .filter(|s| s.pos().is_some_and(off))
        .filter_map(|s| Some(view.content().light(s.preset()?).radius))
        .fold(MARGIN, i32::max)
}

/// Cell flag: visible, so lit by current light. Cells without it are drawn as they are.
pub const LIT: u8 = 1;
/// Cell flag: opaque. Walls are lit flat (in the game by the open cells seen beside them, the
/// compose pass) and never take or give interpolated light.
pub const OPAQUE: u8 = 2;
/// Cell flag: a visible cell drawn with a glyph of its own over the floor: a creature, an object
/// or a chest, a known trap, or terrain that stands in the way (a wall torch). Lighting ignores
/// it; a glow's halo fades over it (`glow.wgsl`), so it never lies over another glyph.
pub const OCCUPIED: u8 = 4;
/// Cell flag: terrain the player knows to stop light (seen or remembered): dynamic light's
/// shadows stop at it (`lighting.wgsl`'s `shadowed`).
pub const BLOCKS: u8 = 8;
/// Cell flag: a solid feature set in a wall the player sees or remembers (a wall torch,
/// [`crate::ui::cell_colour::wall_of`]): in basic light its background is lit as that wall's
/// is, on its open faces with the body dim (`lighting.wgsl::wall_light`), and its glyph flat, so
/// the cell is no brighter box in its wall line.
pub const IN_WALL: u8 = 16;

/// An open cell out of sight that the player remembers: [`IN_WALL`] without [`LIT`]. The ground in
/// sight fades toward it (`light_table.wgsl`'s `is_past`).
const REMEMBERED: u8 = IN_WALL;

/// Cell flag: a cell out of sight that a running spell effect or a burning missile was seen
/// over this frame, in the dark ([`VisualLight::mark`]): the LOS mask (the engine's
/// `sight.wgsl`) lets bloom's halos and the glow over it as over a [`LIT`] cell.
pub const MARKED: u8 = 32;
/// Cell flag: a creature stands there, shown or not (`PerceptionView::unseen_casters`), and shades the light behind it
/// (`light_table.wgsl`'s `light_way`). Never set with reduced effects.
pub const CASTER: u8 = 64;
/// Cell flag: a thing the player sees or remembers stands there whose glyph's ink casts its shadow
/// ([`casts::shaped`]): in dynamic light the lights shine past it by its shape (`shape.wgsl`'s
/// `ink_kept`), also where it stops them in the game ([`BLOCKS`]).
pub const FOOTPRINT: u8 = 128;
/// The near face of smoke, [`LIT`] though its cell is out of sight, so what stood there was not
/// seen ([`VisualLight::lit`]).
const SMOKE_FACE: u8 = LIT | MARKED;

/// The sky's light the shadows fall from: the sun's, or by night the brighter moon's.
fn sky_source<'a>(view: &PerceptionView<'a>) -> Option<&'a SeenLight> {
    let total = |s: &SeenLight| -> u64 {
        let channels = |l| <[u16; 4]>::from(l).map(u64::from);
        (s.contributions.iter())
            .flat_map(|&(_, l)| channels(l))
            .sum()
    };
    (view.light_sources().iter())
        .filter(|s| s.pos().is_none())
        .max_by_key(|s| (matches!(s.emitter, Emitter::Sun(_)), total(s)))
}

/// How far the longest shadow falls from what casts it, in cells each way, from a body whose
/// shadow per unit of height is `shadow`.
fn shadow_reach(content: &Content, shadow: [i16; 2]) -> IVec2 {
    let tallest = (content.terrain_defs().iter()).map(|t| t.height.max(t.tallest_drawn()));
    let steps = ShadowSteps::new(shadow, tallest.max().unwrap_or(0));
    steps.last().map_or(IVec2::ZERO, IVec2::from)
}

/// How far the sky's shadows fall now ([`shadow_reach`]): what casts them onto the grid stands
/// within as much of it, on the side toward the body.
pub fn sky_reach(view: &PerceptionView<'_>) -> IVec2 {
    let shadow = sky_source(view).and_then(|s| match s.emitter {
        Emitter::Sun(sun) => Some(sun.shadow),
        Emitter::Moon(moon) => Some(moon.shadow),
        Emitter::Point { .. } => None,
    });
    shadow.map_or(IVec2::ZERO, |s| shadow_reach(view.content(), s))
}

/// `flags` without this frame's marks ([`VisualLight::mark`]).
fn unmarked(flags: u8) -> u8 {
    if flags & LIT == 0 {
        flags & !MARKED
    } else {
        flags
    }
}

/// The flags of level cell `p` as the player perceives it: [`LIT`] if visible, with [`OPAQUE`]
/// for a wall ([`IN_WALL`] too for a wall torch in it) and [`OCCUPIED`] for another glyph on
/// it; [`BLOCKS`] on a wall seen or remembered; [`REMEMBERED`] on other cells
/// remembered; [`SMOKE_FACE`] on the face of smoke; nothing if unseen.
pub fn cell_flags(view: &PerceptionView<'_>, p: Pos) -> u8 {
    let t = match view.cell(p) {
        CellView::Visible(t) => t,
        _ if view.smoke_face(p) => return SMOKE_FACE,
        CellView::Remembered(t) if !view.content().terrain(t).transparent => return BLOCKS,
        CellView::Remembered(_) => return REMEMBERED,
        _ => return 0,
    };
    let terrain = view.content().terrain(t);
    if !terrain.transparent {
        let in_wall = crate::ui::cell_colour::wall_of(view, p, t).map_or(0, |_| IN_WALL);
        // Only a wall, or what is set in one, is lit as a wall: anything else that stops light
        // (a standing stone, a tree, a mountain) is lit as the ground about it.
        if terrain.form != Form::Wall && in_wall == 0 {
            return LIT | OCCUPIED | BLOCKS;
        }
        return LIT | OPAQUE | BLOCKS | in_wall;
    }
    let occupied = !terrain.walkable
        || view.actor_at(p).is_some()
        || !view.objects(p).is_empty()
        || view.chest_at(p).is_some()
        || view.trap(p).is_some();
    if occupied { LIT | OCCUPIED } else { LIT }
}

/// Lowest exposure (linear) of visible terrain, so dim cells stay readable and a little brighter
/// than remembered terrain. Mirrored in `lighting.wgsl`.
pub const TERRAIN_FLOOR: f32 = 0.12;
/// Linear-light luma weights (Rec. 709). Mirrored in `light_table.wgsl`.
const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
/// Lowest exposure of creatures: they stand out more than the terrain they stand on.
pub const ACTOR_FLOOR: f32 = 0.3;
/// The violet UV light tints with, per unit of perceived UV.
pub const UV_TINT: Vec3 = Vec3::new(0.5, 0.15, 1.0);
/// Darkvision glow (as light, 1.0 = fully lit) in total darkness next to the viewer and at the
/// edge of the darkvision radius.
const DARKVISION_NEAR: f32 = 0.4;
const DARKVISION_EDGE: f32 = 0.15;
/// Saturation darkvision keeps in total darkness next to the viewer (none at the edge).
const DARKVISION_COLOR: f32 = 0.3;

/// A light that moves between cells (a burning missile in flight): visual only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientLight {
    /// Where it is, in level cells: a cell's center is its position plus one half.
    pub at: Vec2,
    /// Its light preset: color, radius, and stability (flicker).
    pub preset: LightId,
    /// Stable for its whole flight: seeds its flicker.
    pub key: u64,
}

/// Visual-only light for this frame beyond the perception snapshot: moving lights,
/// and point sources of the snapshot held back (by position and preset) until what gives them
/// arrives on screen. Written by the missiles (`ui::missiles`) every frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Transients {
    pub lights: Vec<TransientLight>,
    pub held: Vec<(Pos, LightId)>,
}

/// A spell effect's light this frame: a point light of any color. Visual only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpellLight {
    /// Where it is, in level cells: a cell's center is its position plus one half.
    pub at: Vec2,
    /// Red, green, blue at full strength there: 1.0 = fully lit, more = overbright.
    pub rgb: Vec3,
    /// Reach in cells; it falls off like gameplay light.
    pub radius: i32,
}

/// Spell effects' light this frame and how much they darken everything else: `dim` 0 is none; 0.6
/// makes the rest of the view look 60 % darker. Written by the spell effects (`ui::spells`) every
/// frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SpellLights {
    pub lights: Vec<SpellLight>,
    pub dim: f32,
    /// The share of each flash preset's light drawn this frame (its visual fade), by preset,
    /// sorted: the light of the snapshot's flash sources ([`SeenLight::is_flash`]); a preset not
    /// listed is drawn in full.
    ///
    /// [`SeenLight::is_flash`]: ascmearc_simulation::perception::SeenLight::is_flash
    pub flash: Vec<(LightId, f32)>,
}

/// The gamma darkening works in: `dim` is how much darker things look on screen (sRGB-like), so
/// the share of linear light kept is `(1 − dim)^DIM_GAMMA`.
const DIM_GAMMA: f32 = 2.2;

impl SpellLights {
    /// The share of flash preset `preset`'s light drawn this frame (1 when it does not fade).
    pub fn flash_share(&self, preset: Option<LightId>) -> f32 {
        preset
            .and_then(|p| self.flash.binary_search_by_key(&p, |f| f.0).ok())
            .map_or(1.0, |i| self.flash[i].1)
    }

    /// The share of every other light (linear) kept: `(1 − dim)^2.2`, `dim` at most
    /// [`MAX_DARKEN`].
    pub fn keep(&self) -> f32 {
        (1.0 - self.dim.clamp(0.0, MAX_DARKEN)).powf(DIM_GAMMA)
    }
}

/// What of the light is the frame's own, beyond the game's: the client's lights and what
/// scales the view. A few numbers a frame ([`VisualLight::params`]); none of it is packed.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    /// Moving lights, and snapshot sources held back until what gives them arrives.
    pub transients: &'a Transients,
    /// Spell effects' lights, their darkening, and the flashes' fades.
    pub spells: &'a SpellLights,
    /// Slow eyes (`ui/slow_eyes.rs`): a factor on all of the light, 1 for none; below 1 it
    /// darkens the readability floor too, as a spell effect's darkening does.
    pub eyes: f32,
}

impl Moment<'_> {
    /// The share of light (and of the readability floor) kept while spell effects or slow eyes
    /// darken the view; 1 when they do not. Free glyphs are lit with their floor scaled by it,
    /// as the map shader does. Eyes getting used to the light never lift the floor: a dark cell
    /// never looks lit.
    pub fn keep(&self) -> f32 {
        self.spells.keep() * self.eyes.min(1.0)
    }
}

/// How the light is made: the settings' part of it.
#[derive(Clone, Copy, Debug)]
pub struct Setup<'a> {
    pub mode: LightMode,
    /// The lights flicker (the `flicker` effect).
    pub flicker: bool,
    /// The visual time light that grows eases by ([`super::rising_light`]); `None` with the
    /// `motion` effect off (light takes its value at once).
    pub ease: Option<&'a VisualTime>,
    /// The cloud shadows ([`super::clouds::shadows`]); `None` where they don't show.
    pub clouds: Option<CloudShadows>,
    /// Creatures shade the light behind them (never with reduced effects).
    pub shadows: bool,
    /// The shader casts the glyphs' shadows from the sky (`render/casts.rs`; with the corner
    /// shadows, `MapGrid::shadows`): the game's shadows only they cast are left to it.
    pub glyph_shadows: bool,
    /// The painted highlights' numbers (`Highlights::numbers`).
    pub sheen: [f32; 32],
    /// What is lit as it was for now (`MapGrid::held`); `None`: nothing.
    pub held: Option<&'a Held>,
}

impl Setup<'_> {
    /// Steady basic light with nothing of the effects.
    #[cfg(test)]
    pub const PLAIN: Setup<'static> = Setup {
        mode: LightMode::Basic,
        flicker: false,
        ease: None,
        clouds: None,
        shadows: false,
        glyph_shadows: false,
        sheen: [0.0; 32],
        held: None,
    };
}

/// A light of the table that is a source of the snapshot: what its fade is told by.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    pos: Pos,
    preset: LightId,
    flash: bool,
}

/// How a cell was lit, for as long as it is held as it was (`ui/held.rs`).
#[derive(Clone, Copy, Debug)]
pub struct WasLit {
    flags: u8,
    light: Vec3,
    /// Its colour saturation, as packed ([`saturation_byte`]).
    saturation: u8,
    /// Its steady light: the packed base, with as much of the table's lights as showed over it.
    base: Vec3,
    /// The sky's light apart, as packed.
    sky: Vec4,
    /// The light it eases from, without the flashes.
    steady: Option<Vec4>,
}

/// The game's light for the map grid, packed for the GPU when the snapshot changes
/// ([`VisualLight::pack`]), and the frame's few numbers beside it ([`VisualLight::params`]).
#[derive(Debug, Default)]
pub struct VisualLight {
    /// Level position of the first cell: `margin` cells up and left of the map grid's (0, 0).
    origin: IVec2,
    margin: i32,
    /// Size in cells.
    size: UVec2,
    /// Row-major: the steady light of each cell (the snapshot's, with darkvision's glow), none
    /// where not [`LIT`].
    cells: Vec<Vec3>,
    /// Each cell's colour saturation ([`saturation_byte`]), full where not [`LIT`].
    saturation: Vec<u8>,
    flags: Vec<u8>,
    /// Each cell's field light (0 where not [`LIT`]).
    fields: Vec<f32>,
    /// The packed textures, as last made.
    packed: frontend::LightCells,
    /// The table's lights that are the snapshot's sources, and what each one is.
    lights: Vec<PointLight>,
    slots: Vec<Slot>,
    /// The packed sky light's emitter: its shadow line and height.
    sky_shadow: SkyShadow,
    /// The packed light's viewer, a level position.
    viewer: Pos,
    /// The running ease of the packed light.
    ease: Option<LightEase>,
    /// A light made elsewhere is shown ([`VisualLight::show`]): no table, nothing of a run.
    shown: bool,
    /// What the last pack was made for; `None` before the first.
    made: Option<Made>,
    /// The run changed since the last pack: its light waits ([`Held::light_until`]).
    stale: bool,
    /// Set when the cells or the flags changed; cleared when the frame takes them.
    dirty: (bool, bool),
    /// Light that grows, eased in ([`super::rising_light`]).
    easing: Easing,
}

/// What a pack is made for beside the snapshot: the grid's cells, and all [`VisualLight::pack`]
/// reads of the settings, and how much is held ([`Held::count`]).
type Made = (IVec2, UVec2, (LightMode, [bool; 3]), usize);

fn made_for(origin: IVec2, size: UVec2, setup: &Setup) -> Made {
    let eases = setup.ease.is_some();
    let reads = (setup.mode, [setup.shadows, setup.glyph_shadows, eases]);
    (origin, size, reads, setup.held.map_or(0, Held::count))
}

/// Red, green, and blue with the UV channel folded in ([`UV_TINT`]).
fn folded(light: Vec4) -> Vec3 {
    light.truncate() + UV_TINT * light.w
}

/// A source's stable key as the shader's 32 bits.
fn key32(key: u64) -> u32 {
    (key ^ (key >> 32)) as u32
}

/// A preset's stability as the engine's flicker.
fn flicker(stability: &Stability) -> Flicker {
    let (i, h, d) = (stability.intensity, stability.hue, stability.dips);
    Flicker {
        amount: i.map_or(0.0, |i| i.amount),
        speed: i.map_or(0.0, |i| i.speed),
        degrees: h.map_or(0.0, |h| h.degrees),
        hue_speed: h.map_or(0.0, |h| h.speed),
        dip_depth: d.map_or(0.0, |d| d.depth),
        dip_every: d.map_or(1.0, |d| d.every),
        dip_length: d.map_or(1.0, |d| d.length),
    }
}

fn f32_bytes(values: impl IntoIterator<Item = [f32; 4]>) -> Vec<u8> {
    (values.into_iter().flatten())
        .flat_map(f32::to_ne_bytes)
        .collect()
}

impl VisualLight {
    /// Packs the light of the `size` cells from level position `origin` on from the snapshot:
    /// for each visible cell its base light (ambient, with darkvision's glow, the
    /// moons', and the lights past the table's `slots`), the sky's light apart, and the reach
    /// and share of the table's lights, so that at a cell's centre the GPU's sum is the game's
    /// light exactly. Nothing here moves with time: the GPU adds that ([`VisualLight::params`]).
    /// `hidden` are the casters out of sight the glyph shadows draw (`MapGrid::hidden_casters`).
    /// A new source `setup.held` holds back gives none yet, and a cell of its whose light changed
    /// keeps what it had, steady.
    pub fn pack(
        &mut self,
        view: &PerceptionView<'_>,
        hidden: &[HiddenCaster],
        origin: IVec2,
        size: UVec2,
        setup: Setup,
    ) {
        let content = view.content();
        let n = (size.x * size.y) as usize;
        let index = |p: Pos| cell_index(origin, size, IVec2::new(p.x, p.y));
        let at = |i: usize| {
            let i = i as u32;
            Pos::new(
                origin.x + (i % size.x) as i32,
                origin.y + (i / size.x) as i32,
            )
        };

        // `sums` is the perceived light, which darkvision measures;
        // `base` what of it is drawn steady and is no light of the table; `steady` what rising
        // light eases: all of it but the flashes.
        let mut flags = vec![0; n];
        let mut sums = vec![Vec4::ZERO; n];
        let mut base = vec![Vec4::ZERO; n];
        let mut steady = vec![Vec4::ZERO; n];
        for (i, flag) in flags.iter_mut().enumerate() {
            *flag = cell_flags(view, at(i));
            if *flag & LIT != 0 {
                let light = light_vec(view.base_light(at(i)).unwrap_or_default());
                (sums[i], base[i], steady[i]) = (light, light, light);
            }
        }
        let shapes = setup.glyph_shadows && setup.mode == LightMode::Dynamic;
        for i in (0..n).filter(|&i| shapes && casts::shaped(view, at(i))) {
            flags[i] |= FOOTPRINT;
        }
        if setup.shadows {
            let unseen = view.unseen_casters().iter().map(|c| c.pos);
            for p in view.actors().iter().map(|a| a.pos).chain(unseen) {
                if let Some(i) = index(p) {
                    flags[i] |= CASTER;
                }
            }
        }

        // The sky's light apart.
        let sky_source = sky_source(view);
        let mut sky = vec![Vec4::ZERO; n];
        let mut points = Collector::new(size, content.light_slots());
        let mut slots = Vec::new();
        let dark = |s: &SeenLight| setup.held.is_some_and(|h| h.is_dark(s.key));
        for source in view.light_sources().iter().filter(|s| !dark(s)) {
            let lit = |i: usize| flags[i] & LIT != 0;
            let cells = (source.contributions.iter())
                .filter_map(|&(p, light)| Some((index(p).filter(|&i| lit(i))?, light_vec(light))));
            let is_sky = sky_source.is_some_and(|s| std::ptr::eq(s, source));
            // Only a light that lights a cell of the grid takes one of the table's slots.
            let point = match (source.pos(), source.preset()) {
                (Some(pos), Some(preset)) if cells.clone().next().is_some() => {
                    let light = content.light(preset);
                    let slot = Slot {
                        pos,
                        preset,
                        flash: source.is_flash(),
                    };
                    points
                        .light(PointLight {
                            at: (point(pos) + 0.5 - origin.as_vec2()).to_array(),
                            reach2: radius2(light.radius) as f32,
                            soft: false,
                            rgb: folded(light_vec(light.color)).to_array(),
                            bright: slot.flash,
                            fade: 1.0,
                            key: key32(source.key),
                            flicker: flicker(&light.stability),
                        })
                        .inspect(|_| slots.push(slot))
                }
                _ => None,
            };
            for (i, light) in cells {
                sums[i] += light;
                if !source.is_flash() {
                    steady[i] += light;
                }
                match point {
                    Some(point) => points.cell(point, i, folded(light)),
                    None if is_sky => sky[i] += light,
                    None => base[i] += light,
                }
            }
        }
        // On open ground the game shades from the sky's light, the light that would reach it,
        // marked: the GPU draws the shadow (`compose_light.wgsl::sky_hidden`) by what casts on each
        // cell. Marked too is what the game may light for standing taller than a wall's shadow on
        // its ground. Flat light draws the game's light as it is; magical darkness is no shadow of
        // the terrain's.
        let sky_def = content.sky();
        let body = sky_source.and_then(|s| match s.emitter {
            Emitter::Sun(sun) => Some((sun.light, sun.shadow, sun.elevation, sky_def.sun_diameter)),
            Emitter::Moon(moon) => {
                let disc = content.moons()[usize::from(moon.index)].diameter(sky_def);
                Some((moon.light, moon.shadow, moon.elevation, disc))
            }
            Emitter::Point { .. } => None,
        });
        self.sky_shadow = (body.map(|(_, [x, y], elevation, disc)| {
            let major = f32::from(x.abs().max(y.abs())).max(1.0);
            SkyShadow {
                step: [f32::from(x) / major, f32::from(y) / major],
                length: major / SHADOW_ONE as f32,
                elevation: f32::from(elevation) / 10.0,
                disc: disc as f32,
                direct: view
                    .sky()
                    .map_or(1.0, |s| f32::from(s.conditions.clouds.direct) / 1000.0),
            }
        }))
        .unwrap_or_default();
        let mut shade = vec![0.0; n];
        let mut casters = frontend::Casters::default();
        if let Some((light, shadow, ..)) = body.filter(|_| setup.mode != LightMode::Flat) {
            let light = light_vec(view.vision().perceive(light));
            let past = shadow_reach(content, shadow);
            let (first, all) = (origin - past.max(IVec2::ZERO), size + past.abs().as_uvec2());
            let end = first + all.as_ivec2();
            let cells = (first.y..end.y).flat_map(|y| (first.x..end.x).map(move |x| (x, y)));
            casters = frontend::Casters {
                size: all.to_array(),
                quarters: cells
                    .map(|(x, y)| {
                        casts::shade_height(view, hidden, Pos::new(x, y), setup.glyph_shadows)
                    })
                    .collect(),
            };
            for i in 0..n {
                let p = at(i);
                let CellView::Visible(terrain) = view.cell(p) else {
                    continue;
                };
                let open = !view.roofed_at(p) && view.zone_at(p) != Some(ZoneKind::Dark);
                if open && flags[i] & (LIT | OPAQUE) == LIT {
                    if sky[i] == Vec4::ZERO {
                        (sky[i], shade[i]) = (light, 1.0);
                    } else if content.terrain(terrain).stands_up() {
                        shade[i] = -1.0;
                    }
                }
            }
        }
        // The cells in sight a light would reach but for the shaped things in its way: the GPU
        // draws their shadows. What is out of sight stops it.
        let open = |p: Pos| {
            let flags = index(p).map_or(0, |i| flags[i]);
            flags & SMOKE_FACE == LIT && flags & (BLOCKS | FOOTPRINT) != BLOCKS
        };
        let shaped = BLOCKS | FOOTPRINT;
        let stopped = flags.iter().any(|f| f & shaped == shaped);
        for (point, slot) in slots.iter().enumerate().filter(|_| stopped) {
            let light = content.light(slot.preset);
            compute_fov(
                slot.pos,
                light.radius,
                |p| !open(p),
                |p| {
                    let Some(i) = index(p).filter(|_| open(p) && p != slot.pos) else {
                        return;
                    };
                    if !points.reaches(point, i) && view.zone_at(p) != Some(ZoneKind::Dark) {
                        let given = falloff(light.color, light.radius, slot.pos.dist2(p));
                        points.cell(point, i, folded(light_vec(view.vision().perceive(given))));
                    }
                },
            );
        }
        // What the point lights leave to the cells after all ([`Collector::finish`]).
        let Collected {
            lights,
            reach,
            mut share,
            back,
        } = points.finish();

        let vision = view.vision();
        let reach2 = radius2(vision.darkvision).max(1) as f32;
        let threshold = f32::from(vision.threshold);
        let mut cells = vec![Vec3::ZERO; n];
        let mut saturation = vec![u8::MAX; n];
        let mut base_rgb = vec![Vec3::ZERO; n];
        for i in (0..n).filter(|&i| flags[i] & LIT != 0) {
            let mut rgb = folded(base[i]) + back[i];
            cells[i] = folded(sums[i]);
            if let Some(seen) = view.light(at(i)).filter(|l| l.darkvision) {
                // Brightness relative to the eye's threshold, as gameplay measures it.
                let sum = sums[i];
                let lit = (sum.truncate().dot(Vec3::new(54.0, 183.0, 19.0) / 256.0) + sum.w)
                    * 255.0
                    / threshold.max(1.0);
                let far = (seen.dist2 as f32 / reach2).sqrt();
                let glowing = darkvision(cells[i], lit, far);
                rgb += glowing - cells[i];
                cells[i] = glowing;
                saturation[i] = saturation_byte(darkvision_saturation(lit, far));
            }
            base_rgb[i] = rgb;
        }

        // Light that grew eases in from the share it had.
        let mut lit_steady: Vec<_> = (0..n)
            .map(|i| (flags[i] & LIT != 0).then(|| folded(steady[i]).extend(0.0)))
            .collect();
        for cell in setup.held.iter().flat_map(|h| &h.cells) {
            let Some(i) = index(cell.at) else { continue };
            let was = cell.light;
            if (was.flags ^ flags[i]) & (LIT | OPAQUE | BLOCKS) != 0 || was.steady != lit_steady[i]
            {
                (flags[i], lit_steady[i]) = (was.flags, was.steady);
                (cells[i], saturation[i]) = (was.light, was.saturation);
                (base_rgb[i], share[i]) = (was.base, Default::default());
                (sky[i], shade[i]) = (was.sky.with_w(0.0), was.sky.w);
            }
        }
        let fields = (lit_steady.iter())
            .map(|s| s.map_or(0.0, |s| s.max_element()))
            .collect();
        let from = (self.easing).update(
            view.level_id(),
            view.turn(),
            origin,
            size,
            &lit_steady,
            setup.ease,
        );
        self.ease = from.is_some().then(|| LightEase {
            start: self.easing.start(),
            seconds: EASE_SECONDS,
        });
        let unorm = |x: f32| (x.clamp(0.0, 1.0) * 255.0).floor() as u8;
        let ease = from.map(|from| {
            (from.iter())
                .flat_map(|s| [unorm(s.x), unorm(s.y), unorm(s.z), 255])
                .collect()
        });

        let packed = frontend::LightCells {
            base: f32_bytes(base_rgb.iter().map(|c| c.extend(0.0).to_array())),
            reach: Some(
                (reach.iter().zip(&share))
                    .flat_map(|(r, s)| [r[0], r[1], r[2], u32::from_le_bytes(*s)])
                    .flat_map(u32::to_ne_bytes)
                    .collect(),
            ),
            sky: sky_source.is_some().then(|| {
                f32_bytes((sky.iter().zip(&shade)).map(|(&c, &s)| folded(c).extend(s).to_array()))
            }),
            ease,
            casters,
        };
        (self.lights, self.slots, self.shown) = (lights, slots, false);
        self.viewer = view.viewer();
        self.store(origin, size, (cells, saturation), flags, fields, packed);
        (self.made, self.stale) = (Some(made_for(origin, size, &setup)), false);
    }

    /// What of the light this frame says anew ([`LightParams`]): the table's lights with their
    /// fades (a flash's, a source held back until what gives it arrives), the client's own
    /// lights after them (moving lights, the spell effects'), and what scales the view.
    pub fn params(&self, content: &Content, moment: Moment<'_>, setup: Setup) -> LightParams {
        if self.shown {
            return LightParams::default();
        }
        let Moment {
            transients,
            spells,
            eyes,
        } = moment;
        let mut lights = self.lights.clone();
        for (light, slot) in lights.iter_mut().zip(&self.slots) {
            if transients.held.contains(&(slot.pos, slot.preset)) {
                light.fade = 0.0;
            } else if slot.flash && self.stale {
                // The turn before's, over with it.
                light.fade = 0.0;
            } else if slot.flash {
                light.fade = spells.flash_share(Some(slot.preset));
            }
        }
        let reached = lights.len() as u32;
        // The lowest quality draws the game's light and no more.
        if setup.mode != LightMode::Flat {
            let origin = self.origin.as_vec2();
            lights.extend(transients.lights.iter().map(|light| {
                let preset = content.light(light.preset);
                PointLight {
                    at: (light.at - origin).to_array(),
                    reach2: radius2(preset.radius) as f32,
                    soft: false,
                    rgb: folded(light_vec(preset.color)).to_array(),
                    bright: false,
                    fade: 1.0,
                    key: key32(light.key),
                    flicker: flicker(&preset.stability),
                }
            }));
            // Spell effects' light: steady, and never dimmed by their darkening. It is far
            // brighter than any lamp, so it falls off more softly, or its reach would show as
            // an edge.
            lights.extend(spells.lights.iter().map(|light| PointLight {
                at: (light.at - origin).to_array(),
                reach2: radius2(light.radius) as f32,
                soft: true,
                rgb: light.rgb.to_array(),
                bright: true,
                fade: 1.0,
                ..PointLight::default()
            }));
            // The slots cap the table alone: these need no reach bit, so they take the
            // renderer's room past it.
            lights.truncate(frontend::MAX_LIGHTS);
        }
        LightParams {
            mode: setup.mode,
            lights,
            reached,
            flicker: setup.flicker,
            keep: spells.keep(),
            eyes,
            ease: self.ease,
            clouds: setup.clouds,
            shadows: setup.shadows.then_some(CreatureShadows {
                keep: KEEP,
                reach: REACH,
            }),
            sky: self.sky_shadow,
            sheen: setup.sheen,
            origin: self.origin.to_array(),
            viewer: [self.viewer.x, self.viewer.y],
        }
    }

    /// Whether the player saw the cell at `p`, as last packed.
    pub fn lit(&self, p: Pos) -> bool {
        self.flags_at(IVec2::new(p.x, p.y) - self.origin) & SMOKE_FACE == LIT
    }

    /// Whether the source of `key` is a light of the table, as last packed.
    pub fn has(&self, key: u64) -> bool {
        self.lights.iter().any(|l| l.key == key32(key))
    }

    /// How the cell at `p` is lit, as last packed; `None` outside the grid.
    pub fn was(&self, p: Pos) -> Option<WasLit> {
        let p = IVec2::new(p.x, p.y);
        let i = cell_index(self.origin, self.size, p)?;
        let texel = |bytes: &[u8]| {
            let mut floats = bytes[16 * i..].chunks(4);
            let next = |_| floats.next().and_then(|b| b.try_into().ok());
            Vec4::from_array(
                std::array::from_fn(next).map(|b| f32::from_ne_bytes(b.unwrap_or_default())),
            )
        };
        let light = self.cells[i];
        let base = texel(&self.packed.base).truncate();
        let sky = (self.packed.sky.as_deref()).map_or(Vec4::ZERO, texel);
        // A shaded cell's light is without the sky's. What is left are the table's lights: they
        // show over the rest as the GPU has it (`light_table.wgsl::adapted`).
        let day = base
            + if sky.w > 0.0 {
                Vec3::ZERO
            } else {
                sky.truncate()
            };
        let room = (1.0 - (base + sky.truncate()).dot(LUMA)).max(0.0);
        Some(WasLit {
            flags: unmarked(self.flags[i]),
            light,
            saturation: self.saturation[i],
            base: base + (light - day).max(Vec3::ZERO) * room * room,
            sky,
            steady: self.easing.at(p).map(|(_, to)| to),
        })
    }

    /// The flags of cell `cell` of the grid, 0 outside it.
    #[cfg(test)]
    pub fn flags_of(&self, cell: IVec2) -> u8 {
        self.flags_at(cell)
    }

    fn flags_at(&self, cell: IVec2) -> u8 {
        cell_index(IVec2::ZERO, self.size, cell).map_or(0, |i| self.flags[i])
    }
}

fn cell_index(origin: IVec2, size: UVec2, p: IVec2) -> Option<usize> {
    let d = p - origin;
    (d.x >= 0 && d.y >= 0 && (d.x as u32) < size.x && (d.y as u32) < size.y)
        .then(|| (d.y as u32 * size.x + d.x as u32) as usize)
}

/// Gameplay light as red, green, blue, UV with 1.0 = fully lit.
fn light_vec(light: Light) -> Vec4 {
    let [r, g, b, uv]: [u16; 4] = light.into();
    Vec4::new(r.into(), g.into(), b.into(), uv.into()) / 255.0
}

/// The light `rgb` with darkvision's glow, by how `lit` the cell is against the eye's threshold
/// and how `far` it is in the radius.
pub fn darkvision(rgb: Vec3, lit: f32, far: f32) -> Vec3 {
    let dark = 1.0 - lit.clamp(0.0, 1.0);
    let far = far.clamp(0.0, 1.0);
    let glow = DARKVISION_NEAR + (DARKVISION_EDGE - DARKVISION_NEAR) * far;
    rgb + Vec3::splat(glow * dark)
}

/// Saturation of a darkvision cell (see [`darkvision`]): 1 at the eye's threshold, falling the
/// darker and farther it is, to none in total darkness at the edge of the radius.
pub fn darkvision_saturation(lit: f32, far: f32) -> f32 {
    let dark = 1.0 - lit.clamp(0.0, 1.0);
    1.0 - dark * (1.0 - DARKVISION_COLOR * (1.0 - far.clamp(0.0, 1.0)))
}

/// A colour saturation as the light flags' green byte: 255 is full colour. Decoded in
/// `lighting.wgsl`.
pub fn saturation_byte(saturation: f32) -> u8 {
    (saturation * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Packs the light for the map grid when the snapshot may have changed (a turn, a level change,
/// a new or loaded game), the grid moved, or what a pack reads of the settings did. Runs after
/// the map grid is placed.
pub fn update(
    (game, changed): (&Game, bool),
    grid: &MapGrid,
    setup: Setup,
    light: &mut VisualLight,
) {
    light.stale |= changed;
    let size = UVec2::new(grid.console.cols(), grid.console.rows()) + 2 * grid.margin as u32;
    let origin = grid.level_origin - grid.margin;
    let made = made_for(origin, size, &setup);
    let waits = grid.held.light_until.is_some()
        && (light.made).is_some_and(|was| (was.0, was.1, was.2) == (made.0, made.1, made.2));
    if !waits && (light.stale || light.made != Some(made)) {
        let view = game.world.perception();
        light.margin = grid.margin;
        light.pack(&view, &grid.hidden_casters, origin, size, setup);
    }
}

impl VisualLight {
    /// Shows a light made elsewhere (the title scene's wash, `render/title/`): `cells`, row-major,
    /// are the light of the `size` cells from level position `origin` on, every one of them
    /// lit and open. It is the base light of a light with no table: the GPU draws it as it is.
    pub fn show(&mut self, origin: IVec2, size: UVec2, cells: &[Vec3]) {
        debug_assert_eq!(cells.len(), (size.x * size.y) as usize);
        let fields = cells.iter().map(|c| c.max_element()).collect();
        let flags = vec![LIT; cells.len()];
        let packed = frontend::LightCells {
            base: f32_bytes(cells.iter().map(|c| c.extend(0.0).to_array())),
            ..frontend::LightCells::default()
        };
        self.lights.clear();
        self.slots.clear();
        (self.shown, self.ease, self.made) = (true, None, None);
        self.margin = MARGIN;
        self.easing.clear();
        let cells = (cells.to_vec(), vec![u8::MAX; cells.len()]);
        self.store(origin, size, cells, flags, fields, packed);
    }

    /// Keeps the light of the `size` cells from `origin` on, marked changed only where it is:
    /// the packed light, and the flags (the flags, the saturation, the field light).
    fn store(
        &mut self,
        origin: IVec2,
        size: UVec2,
        (cells, saturation): (Vec<Vec3>, Vec<u8>),
        flags: Vec<u8>,
        fields: Vec<f32>,
        packed: frontend::LightCells,
    ) {
        let moved = (origin, size) != (self.origin, self.size);
        self.dirty.0 |= moved || packed != self.packed;
        self.dirty.1 |=
            moved || flags != self.flags || fields != self.fields || saturation != self.saturation;
        (self.origin, self.size) = (origin, size);
        (self.cells, self.saturation) = (cells, saturation);
        (self.flags, self.fields, self.packed) = (flags, fields, packed);
    }

    /// Marks the cells of `marked` that are out of sight [`MARKED`], and no other: this frame's
    /// cells a running spell effect or a burning missile was seen over (the particles' marks,
    /// `ui/particle_mask.rs`). Changed only if they did.
    pub fn mark(&mut self, marked: &[Pos]) {
        let mut flags: Vec<u8> = self.flags.iter().map(|&f| unmarked(f)).collect();
        for p in marked {
            if let Some(i) = cell_index(self.origin, self.size, IVec2::new(p.x, p.y))
                && flags[i] & LIT == 0
            {
                flags[i] |= MARKED;
            }
        }
        self.dirty.1 |= flags != self.flags;
        self.flags = flags;
    }

    /// Whether the light changed since [`VisualLight::take`] last gave it.
    #[cfg(test)]
    pub fn is_dirty(&self) -> bool {
        self.dirty.0 || self.dirty.1
    }

    /// The light for the frame, when it changed since the last call (its cells only when they
    /// did: the flags alone change with the marks), or all of it when the host asked again
    /// (`resend`).
    pub fn take(&mut self, resend: bool) -> Option<frontend::Light> {
        let (cells, flags) = std::mem::take(&mut self.dirty);
        if !(cells || flags || resend) {
            return None;
        }
        let size = [self.size.x.max(1), self.size.y.max(1)];
        let texels = (size[0] * size[1]) as usize;
        let mut bytes: Vec<u8> = (self.flags.iter().zip(&self.saturation).zip(&self.fields))
            .flat_map(|((&f, &s), &field)| {
                let [low, high] = frontend::field_light_bytes(field);
                [f, s, low, high]
            })
            .collect();
        bytes.resize(texels * 4, 0);
        let cells = (cells || resend).then(|| {
            let mut cells = self.packed.clone();
            cells.base.resize(texels * 16, 0);
            if let Some(reach) = &mut cells.reach {
                reach.resize(texels * 16, 0);
            }
            cells
        });
        Some(frontend::Light {
            size,
            margin: self.margin as u32,
            flags: bytes,
            cells,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::World;
    use ascmearc_simulation::content::TerrainDef;

    #[test]
    fn shader_constants_match() {
        let facts = crate::render::shader_source!("cell_facts");
        let table = crate::render::shader_source!("light_table");
        let src = crate::render::shader_source!("lighting");
        for (src, name, value) in [
            (facts, "LIT", f32::from(LIT)),
            (facts, "OPAQUE", f32::from(OPAQUE)),
            (facts, "OCCUPIED", f32::from(OCCUPIED)),
            (facts, "BLOCKS", f32::from(BLOCKS)),
            (facts, "IN_WALL", f32::from(IN_WALL)),
            (facts, "MARKED", f32::from(MARKED)),
            (facts, "CASTER", f32::from(CASTER)),
            (facts, "FOOTPRINT", f32::from(FOOTPRINT)),
            (src, "TERRAIN_FLOOR", TERRAIN_FLOOR),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
        let luma = format!("vec3({}, {}, {})", LUMA.x, LUMA.y, LUMA.z);
        assert!(table.contains(&luma), "LUMA");
    }

    /// The cells a running effect was seen over (`mark`) pass the LOS mask when they are out of
    /// sight: `MARKED` on them alone, never on a lit cell or past the grid, and gone again when
    /// nothing marks them; the light is sent again only when that changed.
    #[test]
    fn marked_cells_out_of_sight_pass_the_mask() {
        let mut light = VisualLight {
            origin: IVec2::new(10, 20),
            size: UVec2::new(4, 1),
            flags: vec![LIT, 0, BLOCKS, 0],
            ..VisualLight::default()
        };
        let marked = [10, 11, 12, 14].map(|x| Pos::new(x, 20));
        light.mark(&marked);
        assert_eq!(light.flags, [LIT, MARKED, BLOCKS | MARKED, 0]);
        assert_eq!(light.dirty, (false, true), "the flags alone");
        let sent = light.take(false).expect("sent");
        assert!(sent.cells.is_none(), "and the flags alone are sent");
        light.mark(&marked);
        assert!(!light.is_dirty());
        light.mark(&[]);
        assert_eq!(light.flags, [LIT, 0, BLOCKS, 0]);
        assert!(light.is_dirty());
    }

    #[test]
    fn darkvision_greys_out_with_darkness_and_distance() {
        assert_eq!(darkvision_saturation(1.0, 0.0), 1.0);
        assert_eq!(
            darkvision_saturation(1.0, 1.0),
            1.0,
            "continuous at the threshold"
        );
        assert_eq!(darkvision_saturation(0.0, 1.0), 0.0);
        assert!((darkvision_saturation(0.0, 0.0) - DARKVISION_COLOR).abs() < 1e-6);
        for i in 0..10 {
            let x = i as f32 / 10.0;
            let y = x + 0.1;
            assert!(darkvision_saturation(x, 0.5) < darkvision_saturation(y, 0.5));
            assert!(darkvision_saturation(0.5, x) > darkvision_saturation(0.5, y));
        }
        // The glow lights darkness, dimming toward the edge, and vanishes at the threshold.
        let near = darkvision(Vec3::ZERO, 0.0, 0.0);
        let edge = darkvision(Vec3::ZERO, 0.0, 1.0);
        assert!(near.x > edge.x && edge.x > 0.0);
        assert_eq!(darkvision(Vec3::ONE, 1.0, 0.5), Vec3::ONE);
    }

    fn showcase(actions: &[ascmearc_simulation::Action]) -> World {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "showcase", None).expect("world");
        for action in actions {
            world.apply(action);
        }
        world
    }

    /// The whole level's light, packed steady with nothing of the effects.
    fn whole_level(world: &World) -> VisualLight {
        packed(world, Setup::PLAIN)
    }

    fn packed(world: &World, setup: Setup) -> VisualLight {
        let view = world.perception();
        let mut light = VisualLight::default();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        light.pack(&view, &view.hidden_casters(), IVec2::ZERO, size, setup);
        light
    }

    fn floats(bytes: &[u8], i: usize) -> Vec3 {
        let at = |k: usize| f32::from_ne_bytes(bytes[i * 16 + k * 4..][..4].try_into().unwrap());
        Vec3::new(at(0), at(1), at(2))
    }

    fn words(bytes: &[u8], i: usize) -> [u32; 4] {
        [0, 1, 2, 3].map(|k| u32::from_ne_bytes(bytes[i * 16 + k * 4..][..4].try_into().unwrap()))
    }

    /// What the compose pass sums at cell `i`'s centre with every light steady and nothing in
    /// its way (`compose_light.wgsl`): the base light, the sky's where the game lights it, and the table's lights the
    /// cell's reach names, each its colour times its falloff and the cell's share.
    fn summed(light: &VisualLight, i: usize) -> Vec3 {
        let cells = &light.packed;
        // The sky's light on a cell the game shades from it (alpha 1) is the GPU's to shade.
        let sky = (cells.sky.as_ref())
            .filter(|b| words(b, i)[3] != 1.0f32.to_bits())
            .map_or(Vec3::ZERO, |b| floats(b, i));
        let mut sum = floats(&cells.base, i) + sky;
        let [a, b, c, share] = words(cells.reach.as_ref().expect("a run's reach"), i);
        let share = Vec3::from_array([0, 1, 2].map(|k| f32::from(share.to_le_bytes()[k]) / 128.0));
        let x = i as u32 % light.size.x;
        let centre = [x as f32 + 0.5, (i as u32 / light.size.x) as f32 + 0.5];
        for (n, point) in light.lights.iter().enumerate() {
            if [a, b, c][n / 32] & (1 << (n % 32)) != 0 {
                sum += Vec3::from(point.rgb) * point.falloff(centre) * share;
            }
        }
        sum
    }

    /// The agreement with the game: at every lit cell's centre, the base light
    /// and the table's lights by the cell's reach and share add up to the perceived light, so
    /// the GPU's steady sum is the game's light; and the light kept is the perceived light itself.
    #[test]
    fn the_packed_light_is_the_perceived_light() {
        let world = showcase(&[]);
        let view = world.perception();
        let light = whole_level(&world);
        assert!(light.is_dirty());
        assert!(light.lights.len() >= 4, "the start room's four torches");
        let (mut lit, mut reached) = (0, 0);
        for y in 0..view.height() {
            for x in 0..view.width() {
                let p = Pos::new(x, y);
                let i = (y * view.width() + x) as usize;
                let Some(seen) = view.light(p) else {
                    assert_eq!(light.flags[i] & LIT, 0, "{p}");
                    continue;
                };
                let expected = Vec3::from_array(seen.rgb.map(f32::from)) / 255.0;
                assert_eq!(light.flags[i] & LIT, LIT, "{p}: visible cells are lit");
                // Solid terrain's own light is none: it takes its neighbours'.
                if light.flags[i] & BLOCKS == 0 {
                    assert!(
                        (light.cells[i] - expected).abs().max_element() < 1e-4,
                        "{p}"
                    );
                }
                // A share is a byte over 128: half a step of it at most off.
                let off = (summed(&light, i) - expected).abs();
                assert!(off.cmple(expected / 200.0 + 1e-3).all(), "{p}: {off}");
                lit += 1;
                let reach = light.packed.reach.as_ref().expect("a run's reach");
                reached += usize::from(words(reach, i)[..3] != [0; 3]);
            }
        }
        assert!(
            lit > 100 && reached > 50,
            "{lit} lit, {reached} by the table"
        );
    }

    /// A cell held as it was is as bright as it was: a lamp shows over the day only as far as
    /// the GPU lets it (`light_table.wgsl::adapted`), not whole.
    #[test]
    fn a_held_cell_is_lit_as_it_was() {
        let world = clear_skies("courtyard");
        let light = whole_level(&world);
        let (mut lamps, view) = (0, world.perception());
        for i in 0..light.cells.len() {
            let p = Pos::new(i as i32 % view.width(), i as i32 / view.width());
            let sky = light.packed.sky.as_ref().expect("the sun");
            if light.flags[i] & (LIT | BLOCKS) != LIT || words(sky, i)[3] == 1.0f32.to_bits() {
                continue;
            }
            let day = floats(&light.packed.base, i) + floats(sky, i);
            let room = (1.0 - day.dot(LUMA)).max(0.0);
            let lamp = summed(&light, i) - day;
            let was = light.was(p).expect("in the grid");
            let off = was.base + was.sky.truncate() - (day + lamp * room * room);
            assert!(off.abs().max_element() < 0.01, "{p}: {off}");
            lamps += usize::from(lamp.max_element() * (1.0 - room * room) > 0.02);
        }
        assert!(lamps > 0, "a lamp by day");
    }

    /// `scenario`'s world in clear weather.
    fn clear_skies(scenario: &str) -> World {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, scenario, None).expect("world");
        // On to midsummer's day, two hours later in the day: the sun high, short shadows.
        let actions = ascmearc_simulation::action::parse_actions("skip:5282h weather:clear");
        for action in actions.expect("actions") {
            world.apply(&action);
        }
        world
    }

    /// The sun's light is packed apart, so the GPU's cloud shadows scale it and nothing else:
    /// under the open sky by day there is a sky layer, the base light is what is left of the
    /// perceived light without it, and the clouds are a frame's parameter under their switch.
    #[test]
    fn the_suns_light_is_packed_apart_for_the_cloud_shadows() {
        use crate::render::clouds;
        // The showcase's overworld at 10:00, and Drytorr's clearing at 12:00, on midsummer's
        // day: the sun is up.
        for scenario in ["world", "drytorr"] {
            let world = clear_skies(scenario);
            let view = world.perception();
            let effects = crate::render::Effects::ALL_ON;
            let shadows = clouds::shadows(&view, &effects).expect("clouds");
            assert!(shadows.moves && shadows.depth == clouds::DEPTH);
            let mut off = effects;
            off.weather = false;
            assert_eq!(clouds::shadows(&view, &off), None);
            off = effects;
            off.motion = false;
            assert!(!clouds::shadows(&view, &off).expect("standing clouds").moves);

            let setup = Setup {
                clouds: Some(shadows),
                ..Setup::PLAIN
            };
            let light = packed(&world, setup);
            let sky = light.packed.sky.as_ref().expect("the sun's light apart");
            let sun = (view.light_sources().iter())
                .find(|s| matches!(s.emitter, Emitter::Sun(_)))
                .expect("the sun");
            let mut sunlit = 0;
            for &(p, given) in &sun.contributions {
                let i = (p.y * view.width() + p.x) as usize;
                let given = folded(light_vec(given));
                assert!((floats(sky, i) - given).abs().max_element() < 1e-5, "{p}");
                sunlit += usize::from(given.max_element() > 0.0);
            }
            assert!(sunlit > 50, "{scenario}: {sunlit} cells in the sun");
            let content = world.content();
            let moment = Moment {
                transients: &Transients::default(),
                spells: &SpellLights::default(),
                eyes: 1.0,
            };
            assert_eq!(light.params(content, moment, setup).clouds, Some(shadows));
        }
        // A dungeon has no sky: no layer, and no clouds.
        let world = showcase(&[]);
        assert_eq!(whole_level(&world).packed.sky, None);
        let effects = crate::render::Effects::ALL_ON;
        assert_eq!(clouds::shadows(&world.perception(), &effects), None);
    }

    /// Magical darkness under the sun is the game's darkness, not the terrain's shadow: a cell
    /// in a darkness zone that darkvision sees is never marked for the GPU to shade, which would
    /// light it.
    #[test]
    fn a_darkness_zone_under_the_sun_is_not_marked_as_the_terrains_shadow() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "courtyard", None).expect("world");
        let me = world.perception().viewer();
        let actions = format!(
            "skip:210m weather:clear vision:darkvision zone:dark@{},{},2",
            me.x + 3,
            me.y
        );
        for action in ascmearc_simulation::action::parse_actions(&actions).expect("ok") {
            world.apply(&action);
        }
        let view = world.perception();
        let light = packed(&world, Setup::PLAIN);
        let sky = light.packed.sky.as_ref().expect("the sun's light apart");
        let dark: Vec<Pos> = (1..=5)
            .map(|dx| Pos::new(me.x + dx, me.y))
            .filter(|&p| view.is_visible(p) && view.zone_at(p) == Some(ZoneKind::Dark))
            .collect();
        assert!(!dark.is_empty(), "darkvision sees into the darkness");
        for p in dark {
            let i = (p.y * view.width() + p.x) as usize;
            assert_eq!(words(sky, i)[3], 0, "{p:?} marked");
        }
    }

    /// The margin is as wide as a lamp off the grid reaches, the least there is for one on it.
    #[test]
    fn the_margin_is_as_wide_as_the_light_of_a_lamp_off_the_grid() {
        let mut world = low_sun("depths");
        for action in ["wish:unique:radiant", "equip:main_hand:b"] {
            world.apply(&action.parse().expect("parses"));
        }
        let (view, size) = (world.perception(), UVec2::splat(3));
        let radius = |s: &SeenLight| Some(view.content().light(s.preset()?).radius);
        let widest = view.light_sources().iter().filter_map(radius).max();
        let (me, widest) = (view.viewer(), widest.expect("the hammer's light"));
        assert!(widest > MARGIN);
        let at = |x| margin(&view, IVec2::new(me.x + x, me.y - 1), size);
        assert_eq!((at(-1), at(1)), (MARGIN, widest));
    }

    /// What casts on each cell goes to the GPU as tall as it stands: below 0 where the GPU draws the
    /// shadow's shape, a plant's; above where it shades whole cells: a wall's, a plant's with the
    /// glyphs' shadows off or an item on it.
    #[test]
    fn what_casts_goes_to_the_gpu_as_tall_as_it_stands_and_by_how_its_shadow_is_drawn() {
        // A cell in sight whose terrain is `such`, and how tall it is.
        let seen = |world: &World, such: fn(&TerrainDef) -> bool| {
            let view = world.perception();
            (0..view.height())
                .flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)))
                .find_map(|p| match view.cell(p) {
                    CellView::Visible(t) if such(view.content().terrain(t)) => {
                        Some((p, i32::from(view.content().terrain(t).height)))
                    }
                    _ => None,
                })
                .expect("one in sight")
        };
        let world = low_sun("courtyard");
        let (tree, tall) = seen(&world, |t| t.glyph_shadow_height() > 4);
        let (wall, high) = seen(&world, |t| t.form == Form::Wall && t.height > 0);
        let (shaped, whole) = (packed(&world, GLYPHS), packed(&world, Setup::PLAIN));
        assert_eq!((height(&shaped, tree), height(&whole, tree)), (-tall, tall));
        assert_eq!((height(&shaped, wall), height(&whole, wall)), (high, high));

        let mut world = low_sun("forest");
        let (bush, tall) = seen(&world, |t| t.glyph_shadow_height() > 0 && t.walkable);
        assert_eq!(height(&packed(&world, GLYPHS), bush), -tall);
        let drop = format!("goto:{},{} wish:torch drop:a", bush.x, bush.y);
        for action in ascmearc_simulation::action::parse_actions(&drop).expect("ok") {
            world.apply(&action);
        }
        assert!(!world.perception().objects(bush).is_empty());
        assert_eq!(height(&packed(&world, GLYPHS), bush), tall, "under an item");
    }

    /// A shadow is the same wherever the camera stands: every cell the game's line from a cell of
    /// the grid crosses toward the sun has its own caster, drawn by its shape past the grid too.
    #[test]
    fn what_casts_past_the_grid_stands_on_its_own_cell() {
        let world = low_sun("forest");
        let (view, mut light) = (world.perception(), VisualLight::default());
        let (hidden, size) = (view.hidden_casters(), UVec2::new(30, 12));
        let shadow = (view.light_sources().iter())
            .find_map(|s| match s.emitter {
                Emitter::Sun(sun) => Some(sun.shadow),
                _ => None,
            })
            .expect("the sun");
        let mut past = 0;
        for scrolled in 0..4 {
            let origin = IVec2::new(view.viewer().x - 15, view.viewer().y - 6 + scrolled);
            light.pack(&view, &hidden, origin, size, GLYPHS);
            for (x, y) in (0..12).flat_map(|y| (0..30).map(move |x| (x, y))) {
                for (dx, dy) in ShadowSteps::new(shadow, view.content().tallest_terrain()) {
                    let q = Pos::new(origin.x + x - dx, origin.y + y - dy);
                    let tall = casts::shade_height(&view, &hidden, q, true);
                    assert_eq!(height(&light, q), tall, "{q}");
                    let off = cell_index(origin, size, IVec2::new(q.x, q.y)).is_none();
                    past += i32::from(off && tall < 0);
                }
            }
        }
        assert!(past > 0, "nothing casts from past the grid");
    }

    /// The ground a tree stands on may lie in a wall's shadow though the game lights the tree,
    /// taller than the shadow: it is marked for the GPU to ask, its light as it was.
    #[test]
    fn the_ground_under_a_thing_the_game_lights_is_marked() {
        let world = low_sun("courtyard");
        let view = world.perception();
        let light = packed(&world, Setup::PLAIN);
        let sky = light.packed.sky.as_ref().expect("the sun's light");
        let mut marked = 0;
        for i in (0..sky.len() / 16).filter(|&i| f32::from_bits(words(sky, i)[3]) < 0.0) {
            let p = Pos::new(i as i32 % view.width(), i as i32 / view.width());
            let CellView::Visible(t) = view.cell(p) else {
                panic!("{p} is not seen");
            };
            assert!(view.content().terrain(t).stands_up(), "{p}");
            assert!(floats(sky, i) != Vec3::ZERO, "{p}");
            marked += 1;
        }
        assert!(marked > 0, "nothing stands in the sun");
    }

    const GLYPHS: Setup = Setup {
        glyph_shadows: true,
        ..Setup::PLAIN
    };

    /// How tall `light` says what casts at `p` is.
    fn height(light: &VisualLight, p: Pos) -> i32 {
        let casters = &light.packed.casters;
        let size = UVec2::from(casters.size);
        let toward = Vec2::from(light.sky_shadow.step).cmpgt(Vec2::ZERO);
        let before = IVec2::select(toward, (size - light.size).as_ivec2(), IVec2::ZERO);
        let i = cell_index(light.origin - before, size, IVec2::new(p.x, p.y));
        casters.quarters[i.expect("packed")]
    }

    /// `scenario`'s world under a clear sky, the winter's sun low.
    fn low_sun(scenario: &str) -> World {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, scenario, None).expect("world");
        for action in
            ascmearc_simulation::action::parse_actions("skip:4h weather:clear").expect("ok")
        {
            world.apply(&action);
        }
        world
    }

    /// The GPU draws the terrain's shadows from the sun: each open cell in sight the
    /// game shades from it is marked (alpha 1) with the light that would reach it, every other
    /// cell keeps the game's light unmarked, and the frame carries the sun's direction, height,
    /// disc, and the share the perceived clouds let through; flat light marks nothing, drawing
    /// the game's light as it is.
    #[test]
    fn the_cells_the_game_shades_from_the_sun_are_marked_for_the_gpu() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "courtyard", None).expect("world");
        // Noon in Darkening: a low sun and long shadows, under clouds.
        for action in
            ascmearc_simulation::action::parse_actions("skip:210m weather:overcast").expect("ok")
        {
            world.apply(&action);
        }
        let view = world.perception();
        let Emitter::Sun(sun) = (view.light_sources().iter())
            .find(|s| matches!(s.emitter, Emitter::Sun(_)))
            .expect("the sun")
            .emitter
        else {
            unreachable!()
        };
        let would = folded(light_vec(view.vision().perceive(sun.light)));
        let light = packed(&world, Setup::PLAIN);
        let sky = light.packed.sky.as_ref().expect("the sun's light apart");
        let mut shaded = 0;
        for y in 0..view.height() {
            for x in 0..view.width() {
                let i = (y * view.width() + x) as usize;
                if words(sky, i)[3] == 1.0f32.to_bits() {
                    assert!(
                        (floats(sky, i) - would).abs().max_element() < 1e-5,
                        "{x},{y}"
                    );
                    shaded += 1;
                }
            }
        }
        assert!(shaded > 20, "{shaded} cells in the terrain's shadows");
        let moment = Moment {
            transients: &Transients::default(),
            spells: &SpellLights::default(),
            eyes: 1.0,
        };
        let params = light.params(world.content(), moment, Setup::PLAIN);
        let [x, y] = sun.shadow.map(f32::from);
        let major = x.abs().max(y.abs());
        assert_eq!(params.sky.step, [x / major, y / major]);
        assert_eq!(params.sky.elevation, f32::from(sun.elevation) / 10.0);
        assert_eq!(params.sky.disc, world.content().sky().sun_diameter as f32);
        let clouds = view.sky().expect("the sky").conditions.clouds;
        assert_eq!(params.sky.direct, f32::from(clouds.direct) / 1000.0);

        let flat = Setup {
            mode: LightMode::Flat,
            ..Setup::PLAIN
        };
        let light = packed(&world, flat);
        let sky = light.packed.sky.as_ref().expect("the sun's light apart");
        let n = (view.width() * view.height()) as usize;
        assert!((0..n).all(|i| words(sky, i)[3] == 0));
    }

    /// The creatures cast shadows, those seen and those not shown alike (the snapshot's actors'
    /// and unseen casters' cells are flagged, and no other); with creature shadows off (reduced
    /// effects) none is, and the frame's parameters carry none.
    #[test]
    fn creatures_seen_or_not_cast_shadows_and_none_when_they_are_off() {
        // A rat in the room, and one out of sight behind its door.
        let rats = "goto:13,13 summon:rat@7,16 summon:rat@7,10";
        let world = showcase(&ascmearc_simulation::action::parse_actions(rats).expect("ok"));
        let view = world.perception();
        let setup = Setup {
            shadows: true,
            ..Setup::PLAIN
        };
        let light = packed(&world, setup);
        let mut casters: Vec<Pos> = (0..view.height())
            .flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)))
            .filter(|p| light.flags_of(IVec2::new(p.x, p.y)) & CASTER != 0)
            .collect();
        let unseen = view.unseen_casters().iter().map(|c| c.pos);
        let mut creatures: Vec<Pos> = view.actors().iter().map(|a| a.pos).chain(unseen).collect();
        casters.sort();
        creatures.sort();
        assert_eq!(casters, creatures);
        assert!(
            creatures.contains(&Pos::new(7, 16)),
            "the rat: {creatures:?}"
        );
        assert!(creatures.contains(&Pos::new(7, 10)), "the rat not shown");
        let moment = Moment {
            transients: &Transients::default(),
            spells: &SpellLights::default(),
            eyes: 1.0,
        };
        let content = world.content();
        let shadows = light.params(content, moment, setup).shadows.expect("on");
        assert_eq!((shadows.keep, shadows.reach), (KEEP, REACH));

        let plain = whole_level(&world);
        assert!(plain.flags.iter().all(|f| f & CASTER == 0));
        assert_eq!(plain.params(content, moment, Setup::PLAIN).shadows, None);
    }

    pub(crate) fn spark_in_the_dark() -> World {
        let content = crate::test_support::CONTENT.clone();
        let spec = "human,druid".parse().expect("a druid");
        let mut world =
            World::start_run(content, "arena", Some(1), Some(&spec), None, true).expect("a run");
        world.apply(&"use:spark:25,18".parse().expect("parses"));
        world
    }

    /// A spell's flash is a light of the table the darkening leaves alone, drawn by its visual
    /// fade; a source held back until
    /// what gives it arrives is not drawn yet. All of it by the frame's parameters: the packed
    /// light is the same.
    #[test]
    fn a_flash_fades_and_a_held_source_waits_by_the_frames_parameters() {
        let world = spark_in_the_dark();
        let light = whole_level(&world);
        let flashes: Vec<usize> = (0..light.slots.len())
            .filter(|&i| light.slots[i].flash)
            .collect();
        assert!(!flashes.is_empty(), "the spark flashed");
        assert!(flashes.iter().all(|&i| light.lights[i].bright));
        let preset = light.slots[flashes[0]].preset;
        let spells = SpellLights {
            flash: vec![(preset, 0.25)],
            dim: 0.5,
            ..SpellLights::default()
        };
        let steady = (0..light.slots.len()).find(|&i| !light.slots[i].flash);
        let held = steady.map(|i| (light.slots[i].pos, light.slots[i].preset));
        let transients = Transients {
            held: held.into_iter().collect(),
            ..Transients::default()
        };
        let moment = Moment {
            transients: &transients,
            spells: &spells,
            eyes: 1.0,
        };
        let params = light.params(world.content(), moment, Setup::PLAIN);
        assert_eq!(params.reached as usize, light.lights.len());
        assert_eq!(params.lights[flashes[0]].fade, 0.25);
        assert_eq!(params.keep, spells.keep());
        if let Some(i) = steady {
            assert_eq!(params.lights[i].fade, 0.0, "held back");
        }
        let mut light = light;
        light.stale = true;
        let params = light.params(world.content(), moment, Setup::PLAIN);
        assert_eq!(params.lights[flashes[0]].fade, 0.0, "the turn before's");
        let sent = light.take(false);
        let _ = light.params(world.content(), moment, Setup::PLAIN);
        assert!(
            sent.is_some() && !light.is_dirty(),
            "the parameters change nothing packed"
        );
    }

    /// The client's own lights (a burning missile's, a spell effect's) follow the table's in
    /// the frame's parameters, free: no reach names them. A missile's is a light of its preset
    /// that flickers by its key; a spell's is soft and bright. The lowest quality draws none.
    #[test]
    fn the_frames_own_lights_follow_the_tables_and_the_lowest_quality_has_none() {
        let world = showcase(&[]);
        let content = world.content();
        let light = whole_level(&world);
        let torch = content.light_id("torch").expect("a torch");
        let transients = Transients {
            lights: vec![TransientLight {
                at: Vec2::new(7.5, 14.5),
                preset: torch,
                key: 77,
            }],
            held: Vec::new(),
        };
        let spells = SpellLights {
            lights: vec![SpellLight {
                at: Vec2::new(8.5, 15.5),
                rgb: Vec3::new(3.0, 2.0, 1.0),
                radius: 4,
            }],
            ..SpellLights::default()
        };
        let moment = Moment {
            transients: &transients,
            spells: &spells,
            eyes: 0.9,
        };
        let params = light.params(content, moment, Setup::PLAIN);
        let reached = light.lights.len();
        assert_eq!(params.reached as usize, reached);
        let [missile, spell] = params.lights[reached..] else {
            panic!("two lights of the frame's own: {:?}", params.lights);
        };
        assert_eq!((missile.at, missile.key), ([7.5, 14.5], 77));
        assert!(!missile.soft && !missile.bright && !missile.flicker.is_steady());
        assert_eq!(missile.reach2, radius2(content.light(torch).radius) as f32);
        assert_eq!((spell.at, spell.rgb), ([8.5, 15.5], [3.0, 2.0, 1.0]));
        assert!(spell.soft && spell.bright && spell.flicker.is_steady());
        assert_eq!((params.eyes, moment.keep()), (0.9, 0.9));

        let flat = Setup {
            mode: LightMode::Flat,
            ..Setup::PLAIN
        };
        let params = light.params(content, moment, flat);
        assert_eq!(params.lights.len(), reached);
        assert_eq!(params.mode, LightMode::Flat);
    }

    /// The light slots cap only the table: when the snapshot's lights fill every slot, a
    /// burning missile's light and a spell effect's still follow them, up to the renderer's
    /// [`frontend::MAX_LIGHTS`].
    #[test]
    fn a_full_table_leaves_room_for_the_frames_own_lights() {
        let world = showcase(&[]);
        let content = world.content();
        let mut light = whole_level(&world);
        assert!(!light.lights.is_empty(), "the showcase has lights");
        // The table filled to its slots, as a view with as many lights in it would be.
        let slots = content.light_slots();
        assert!(slots < frontend::MAX_LIGHTS, "room past the slots");
        light.lights = light.lights.iter().copied().cycle().take(slots).collect();
        light.slots = light.slots.iter().copied().cycle().take(slots).collect();
        let torch = content.light_id("torch").expect("a torch");
        let transients = Transients {
            lights: vec![TransientLight {
                at: Vec2::new(7.5, 14.5),
                preset: torch,
                key: 77,
            }],
            held: Vec::new(),
        };
        let spells = SpellLights {
            lights: vec![SpellLight {
                at: Vec2::new(8.5, 15.5),
                rgb: Vec3::new(3.0, 2.0, 1.0),
                radius: 4,
            }],
            ..SpellLights::default()
        };
        let moment = Moment {
            transients: &transients,
            spells: &spells,
            eyes: 1.0,
        };
        let params = light.params(content, moment, Setup::PLAIN);
        assert_eq!(params.reached as usize, slots);
        let [missile, spell] = params.lights[slots..] else {
            panic!("a missile's and a spell's light past the full table");
        };
        assert_eq!((missile.at, missile.key), ([7.5, 14.5], 77));
        assert_eq!((spell.at, spell.rgb), ([8.5, 15.5], [3.0, 2.0, 1.0]));
    }

    fn running(seconds: f32) -> VisualTime {
        VisualTime {
            seconds,
            frozen: false,
        }
    }

    /// Light that grew is packed with the share it eases in from and the time the ease began:
    /// the GPU draws the rise. The first pack is at once; a cell whose light rose starts from
    /// what it had over what it has, per channel; with `motion` off nothing eases.
    #[test]
    fn light_that_grows_is_packed_with_the_share_it_eases_from() {
        // The light hall's door, closed and then opened.
        let walk = "move:N move:N move:N";
        let parse = |a: &str| ascmearc_simulation::action::parse_actions(a).expect("actions parse");
        let closed = showcase(&parse(walk));
        let open = showcase(&parse(&format!("{walk} open:N")));
        let (was, seen) = (closed.perception(), open.perception());
        let size = UVec2::new(seen.width() as u32, seen.height() as u32);
        let clock = running(5.0);
        let setup = Setup {
            ease: Some(&clock),
            ..Setup::PLAIN
        };
        let mut light = VisualLight::default();
        light.pack(&was, &was.hidden_casters(), IVec2::ZERO, size, setup);
        assert_eq!(
            (light.packed.ease.as_ref(), light.ease),
            (None, None),
            "at once"
        );
        light.pack(&seen, &seen.hidden_casters(), IVec2::ZERO, size, setup);
        let ease = light
            .packed
            .ease
            .clone()
            .expect("the door's light spills out");
        assert_eq!(
            light.ease,
            Some(LightEase {
                start: 5.0,
                seconds: EASE_SECONDS
            })
        );
        let steady = |view: &PerceptionView<'_>, p: Pos| {
            view.light(p)
                .map(|l| Vec3::from_array(l.rgb.map(f32::from)) / 255.0)
        };
        let mut grew = 0;
        for y in 0..seen.height() {
            for x in 0..seen.width() {
                let p = Pos::new(x, y);
                let i = (y * seen.width() + x) as usize;
                let share = Vec3::from_array([0, 1, 2].map(|k| f32::from(ease[i * 4 + k]))) / 255.0;
                match (steady(&was, p), steady(&seen, p)) {
                    (Some(a), Some(b)) if b.cmpgt(a + 1e-3).any() => {
                        // Never above what it had: easing only ever draws a cell darker.
                        let had =
                            Vec3::select(b.cmpgt(Vec3::ZERO), a / b, Vec3::ONE).min(Vec3::ONE);
                        assert!(share.cmple(had + 1e-4).all(), "{p}: {share} over {had}");
                        assert!((had - share).max_element() < 1.0 / 254.0, "{p}");
                        grew += 1;
                    }
                    _ => assert_eq!(share, Vec3::ONE, "{p}: in full"),
                }
            }
        }
        assert!(grew > 5, "{grew} cells grew");
        // Motion off: nothing eases.
        let mut still = VisualLight::default();
        still.pack(&was, &was.hidden_casters(), IVec2::ZERO, size, Setup::PLAIN);
        still.pack(
            &seen,
            &seen.hidden_casters(),
            IVec2::ZERO,
            size,
            Setup::PLAIN,
        );
        assert_eq!((still.packed.ease.as_ref(), still.ease), (None, None));
    }

    /// A light made elsewhere (the title's wash) is the base light of a light with no table,
    /// and its frames carry no parameters of a run.
    #[test]
    fn a_shown_light_is_the_base_light_with_no_table() {
        let world = showcase(&[]);
        let mut light = whole_level(&world);
        light.show(IVec2::ZERO, UVec2::new(2, 1), &[0.25, 2.0].map(Vec3::splat));
        assert_eq!(floats(&light.packed.base, 1), Vec3::splat(2.0));
        assert_eq!(light.flags, [LIT; 2]);
        assert_eq!(light.packed.reach, None);
        let moment = Moment {
            transients: &Transients::default(),
            spells: &SpellLights::default(),
            eyes: 0.5,
        };
        let params = light.params(world.content(), moment, Setup::PLAIN);
        assert_eq!(params, LightParams::default());
    }

    /// The light is packed again when a setting it reads changes, with no turn between: from
    /// basic light to flat with reduced effects on (every effect the same), the ground the sun
    /// leaves in shadow is no longer marked for the GPU to shade.
    #[test]
    fn another_light_mode_packs_the_light_again() {
        let world = clear_skies("courtyard");
        let game = Game::from_world(world, "light-1".into());
        let view = game.world.perception();
        let mut grid = MapGrid::default();
        (grid.console).resize(view.width() as u32, view.height() as u32);
        let mut light = VisualLight::default();
        let mut marked = |mode| {
            let setup = Setup {
                mode,
                ..Setup::PLAIN
            };
            update((&game, false), &grid, setup, &mut light);
            let sky = light.packed.sky.as_ref().expect("the sun's light apart");
            (0..sky.len() / 16).any(|i| words(sky, i)[3] != 0)
        };
        assert!(marked(LightMode::Basic));
        assert!(!marked(LightMode::Flat));
    }

    /// The frame carries the light only when it changed: a pack of the same snapshot sends
    /// nothing, and the host's asking sends all of it again.
    #[test]
    fn the_light_is_sent_when_it_changed_or_the_host_asks() {
        let world = showcase(&[]);
        let view = world.perception();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        let mut light = whole_level(&world);
        let first = light.take(false).expect("the first pack");
        let n = (size.x * size.y) as usize;
        let cells = first.cells.as_ref().expect("its cells");
        assert_eq!(
            (
                first.flags.len(),
                cells.base.len(),
                cells.reach.as_ref().map(Vec::len)
            ),
            (n * 4, n * 16, Some(n * 16))
        );
        assert_eq!(light.take(false), None);
        light.pack(
            &view,
            &view.hidden_casters(),
            IVec2::ZERO,
            size,
            Setup::PLAIN,
        );
        assert_eq!(light.take(false), None, "the same again");
        assert_eq!(light.take(true), Some(first));
    }

    // The per-cell mask the glow layer's shader reads: visible, opaque, occupied.
    #[test]
    fn cells_are_flagged_visible_opaque_and_occupied() {
        let content = crate::test_support::CONTENT.clone();
        let world = World::new(content, "glow", None).expect("world");
        let view = world.perception();
        let light = whole_level(&world);
        let cases = [
            ((16, 6), LIT, "plain floor in view"),
            ((17, 6), LIT | OCCUPIED, "the player"),
            ((11, 4), LIT | OCCUPIED, "a kobold"),
            ((13, 4), LIT | OCCUPIED, "a wall torch"),
            ((17, 0), LIT | OPAQUE | BLOCKS, "a wall"),
            ((3, 6), 0, "the alcove's kobold, unseen in the dark"),
            ((5, 6), 0, "the dark corridor to it"),
            ((2, 2), 0, "the room behind the wall"),
        ];
        for ((x, y), flags, what) in cases {
            let p = Pos::new(x, y);
            assert_eq!(cell_flags(&view, p), flags, "{what}");
            assert_eq!(
                light.flags_at(IVec2::new(x, y)),
                flags,
                "{what}, composited"
            );
        }
    }

    // Open cells remembered (what lay in daylight, after dark) are told from those never seen.
    #[test]
    fn open_cells_remembered_are_flagged() {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content.clone(), "ceaptun", None).expect("world");
        for action in ascmearc_simulation::action::parse_actions("skip:12h").expect("parses") {
            world.apply(&action);
        }
        let view = world.perception();
        let cells = (0..view.height()).flat_map(|y| (0..view.width()).map(move |x| Pos::new(x, y)));
        let open = cells.filter(|&p| match view.cell(p) {
            CellView::Remembered(t) => content.terrain(t).transparent,
            _ => false,
        });
        let flags: std::collections::BTreeSet<_> = open.map(|p| cell_flags(&view, p)).collect();
        assert_eq!(flags.into_iter().collect::<Vec<_>>(), [REMEMBERED]);
    }

    // A wall torch set in its wall is a wall to the shader: its shadows stop at it and
    // shape light finds no open side across it; it is lit as its wall is (`IN_WALL`).
    #[test]
    fn a_wall_torch_set_in_its_wall_is_flagged_a_wall() {
        let content = crate::test_support::CONTENT.clone();
        let world = World::new(content, "ceaptun", None).expect("world");
        let view = world.perception();
        for x in [54, 56] {
            assert_eq!(
                cell_flags(&view, Pos::new(x, 9)),
                LIT | OPAQUE | BLOCKS | IN_WALL,
                "the torch at ({x}, 9) by the inn's door"
            );
        }
    }

    /// In dynamic light a light shines on past a stone seen, on the cells in sight the game's own
    /// light leaves dark behind it; never where something out of sight stands in its way too, nor
    /// in basic light.
    #[test]
    fn a_light_passes_a_shaped_thing_only_through_cells_in_sight() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/stones.toml",
            "name = \"S\"\nambient = [99, 99, 99, 0]\nmap = '''\n\
             ############\n#..........#\n#B.O......O#\n#..........#\n#.......#..#\n\
             #..........#\n#........@.#\n############\n'''\n[legend]\n\".\" = \"floor\"\n\
             \"#\" = \"wall\"\n\"B\" = \"brazier\"\n\"O\" = \"standing_stone\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/stones.toml",
            "name = \"S\"\nstart_level = \"stones\"\n",
        );
        let content = std::sync::Arc::new(Content::load(&files).expect("content"));
        let world = World::new(content, "stones", None).expect("world");
        let view = world.perception();
        let [behind, hidden, past] = [(4, 2), (7, 2), (9, 2)].map(|(x, y)| Pos::new(x, y));
        assert!(view.is_visible(behind) && view.is_visible(past));
        assert_eq!(view.cell(hidden), CellView::Unknown);
        let mut made = Vec::new();
        for (mode, shown) in [(LightMode::Dynamic, true), (LightMode::Basic, false)] {
            let light = packed(&world, Setup { mode, ..GLYPHS });
            made.push(light.made);
            let reach = light.packed.reach.as_ref().expect("a light");
            let reached = |p: Pos| words(reach, (p.y * view.width() + p.x) as usize)[0] != 0;
            assert!(reached(Pos::new(2, 2)), "beside the light");
            assert_eq!((reached(behind), reached(past)), (shown, false), "{mode:?}");
        }
        assert_ne!(made[0], made[1], "another mode packs anew");
    }

    // What stops light but is no wall (a standing stone; a mountain) is lit as the ground
    // about it, not flat as a wall's face, whatever lies on it.
    #[test]
    fn only_a_wall_is_a_wall_to_the_light() {
        let content = crate::test_support::CONTENT.clone();
        let cases = [
            ("ceaptun", "goto:37,23", (35, 23), "a standing stone"),
            ("world", "goto:82,13", (82, 11), "a mountain"),
        ];
        for (scenario, goto, (x, y), what) in cases {
            let mut world = World::new(content.clone(), scenario, None).expect("world");
            for action in ascmearc_simulation::action::parse_actions(goto).expect("parses") {
                world.apply(&action);
            }
            let flags = cell_flags(&world.perception(), Pos::new(x, y));
            assert_eq!(flags, LIT | OCCUPIED | BLOCKS, "{what}");
        }
    }

    /// In the darkness chamber with darkvision and no lantern, at (37, 7).
    fn darkness_chamber() -> World {
        let actions = format!(
            "{} {} {} vision:darkvision",
            "move:N ".repeat(6),
            "move:E ".repeat(30),
            "move:N ".repeat(4)
        );
        let actions = ascmearc_simulation::action::parse_actions(&actions).expect("actions parse");
        showcase(&actions)
    }

    #[test]
    fn darkvision_fades_cells_seen_in_the_dark() {
        // The cells around the player are seen only through darkvision, greyer and dimmer toward
        // the edge of the radius.
        let world = darkness_chamber();
        let view = world.perception();
        assert_eq!(view.viewer(), Pos::new(37, 7));
        let light = whole_level(&world);
        let at = |p: Pos| {
            let seen = view.light(p).expect("in view");
            assert!(seen.darkvision, "{p} is seen through darkvision");
            let i = (p.y * view.width() + p.x) as usize;
            (light.cells[i], light.saturation[i])
        };
        let (near, far) = (at(Pos::new(36, 7)), at(Pos::new(33, 7)));
        assert!(near.1 < u8::MAX && far.1 < near.1);
        assert!(far.0.min_element() > 0.0, "the glow lights darkness");
        assert!(far.0.x < near.0.x, "and fades with distance");
    }
}
