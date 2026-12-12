//! Visual lighting: the game's light as the map is drawn with it. The client packs the
//! perceived light when the snapshot changes, about once a turn ([`VisualLight::pack`]), and the
//! GPU makes the picture's light from it every frame something in it moves (the engine's compose
//! pass, `compose_light.wgsl`; #2544): flicker, cloud shadows, creature shadows, light easing in,
//! the spells' flashes and darkening, slow eyes, and the client's own moving lights. Nothing here
//! runs per frame but [`VisualLight::params`], a few numbers. Gameplay never reads any of it.
//!
//! [`VisualLight::pack`] covers the map grid's cells plus a one-cell margin ([`MARGIN`]). For
//! each visible cell it takes the base light (ambient + bounce, steady) and every source's
//! contribution, and folds in the presentation rules: UV light as a violet tint (perception
//! reports UV only to eyes that see it) and the [`darkvision`] fade. The frame carries it when
//! it changed ([`VisualLight::take`], `Frame::light`), as textures aligned with the map grid:
//! - the base light: what is steady and no light of the table's (ambient, bounce, the moons',
//!   darkvision's glow, the lights past the slots);
//! - the flags: [`LIT`] on visible cells, [`OPAQUE`] on walls ([`IN_WALL`] on a wall torch in
//!   one), [`OCCUPIED`] on cells with a glyph of their own (the glow layer's shader reads it
//!   too), [`CASTER`] on the cells of the creatures the player has noticed, and [`MARKED`] on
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
//!   shadows ([`super::clouds`]) and the creatures' shadow lines scale;
//! - the spells' flashes' bounce light apart, which fades with them;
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
//! Only noticed creatures cast shadows (the snapshot's actors, never the world's), and none
//! with reduced effects. The lowest graphics quality draws the game's light flat and steady:
//! no flicker, clouds, shadows, ease, or lights of the client's own (`LightMode::Flat`).
//!
//! The console shader (`lighting.wgsl`) lights terrain per pixel, interpolating between cell
//! centers ([`interpolation_weights`]). A neighbor only contributes if it is lit and transparent,
//! so light never bleeds across walls or into unseen or remembered cells. Unlit cells
//! (remembered terrain, the UI console) are drawn as they are. Free glyphs are lit by the same
//! functions in `free_glyph.wgsl`; the death scene's sheet lights them on the CPU by
//! [`VisualLight::sample`] (the snapshot's steady light) and [`shade`] (`FreeGlyph::resolved`),
//! which mirror the shader's shading: change both together.

use super::grid::MapGrid;
use super::light_sources::{CREATURE_HEIGHT, Collected, Collector, KEEP, REACH, share_byte};
use super::rising_light::{EASE_SECONDS, Easing};
use super::VisualTime;
use crate::client::watch::{Seen, Tracked};
use crate::frontend::{
    self, CloudShadows, CreatureShadows, Flicker, LightEase, LightMode, LightParams, PointLight,
};
use crate::game::Game;
use ascmearc_core::content::{Content, LightId, MAX_DARKEN, Stability};
use ascmearc_core::fov::radius2;
use ascmearc_core::light::Light;
use ascmearc_core::perception::{CellView, Emitter, PerceptionView, SeenLight};
use ascmearc_core::Pos;
use glam::{IVec2, UVec2, Vec2, Vec3, Vec4};

/// Cells of light around the map grid on each side, so interpolation at the edges of the
/// viewport sees the cells just outside it. Mirrored in `lighting.wgsl`.
pub const MARGIN: i32 = 1;

/// Cell flag: visible, so lit by current light. Cells without it are drawn as they are.
pub const LIT: u8 = 1;
/// Cell flag: opaque. Walls show their own (wall-face) light and never take or give
/// interpolated light.
pub const OPAQUE: u8 = 2;
/// Cell flag: a visible cell drawn with a glyph of its own over the floor: a creature, an object
/// or a chest, a known trap, or terrain that stands in the way (a wall torch). Lighting ignores
/// it; a glow's halo fades over it (`glow.wgsl`), so it never lies over another glyph.
pub const OCCUPIED: u8 = 4;
/// Cell flag: terrain the player knows to stop light (seen or remembered): dynamic light's
/// shadows stop at it (`lighting.wgsl`'s `shadowed`, [`super::light_sources::shadowed`]).
pub const BLOCKS: u8 = 8;
/// Cell flag: a solid feature set in a wall the player sees or remembers (a wall torch,
/// [`PerceptionView::wall_of`]): in basic light its background is lit as that wall's is, on its
/// open faces with the body dim (`lighting.wgsl::wall_light`), and its glyph flat, so the cell
/// is no brighter box in its wall line (#2508).
pub const IN_WALL: u8 = 16;

/// Cell flag: a cell out of sight that a running spell effect or a burning missile was seen
/// over this frame, in the dark ([`VisualLight::mark`]): the LOS mask (the engine's
/// `sight.wgsl`) lets bloom's halos and the glow over it as over a [`LIT`] cell.
pub const MARKED: u8 = 32;
/// Cell flag: a creature the player has noticed stands there, and shades the light behind it
/// (`light_table.wgsl`'s `CASTER`). Never set with reduced effects.
pub const CASTER: u8 = 64;

/// The flags of level cell `p` as the player perceives it: [`LIT`] if visible, with [`OPAQUE`]
/// for a wall ([`IN_WALL`] too for a wall torch in it) and [`OCCUPIED`] for another glyph on
/// it; [`BLOCKS`] on a wall seen or remembered; nothing else if unseen or remembered.
pub fn cell_flags(view: &PerceptionView<'_>, p: Pos) -> u8 {
    let t = match view.cell(p) {
        CellView::Visible(t) => t,
        CellView::Remembered(t) if !view.content().terrain(t).transparent => return BLOCKS,
        _ => return 0,
    };
    let terrain = view.content().terrain(t);
    if !terrain.transparent {
        let in_wall = view.wall_of(p, t).map_or(0, |_| IN_WALL);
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
/// Lowest exposure of creatures: they stand out more than the terrain they stand on.
pub const ACTOR_FLOOR: f32 = 0.3;
/// Overbright light brightens a surface by at most this fraction of its base color, approached
/// smoothly. Mirrored in `lighting.wgsl`.
pub const OVERBRIGHT: f32 = 0.6;
/// Overbright light also shows as a faint glow of its own color on the surface, at most this much
/// (linear), so strongly lit floors pool with the light's color where surfaces are already at
/// their brightest. Mirrored in `lighting.wgsl`.
pub const GLOW: f32 = 0.03;
/// The violet UV light tints with, per unit of perceived UV.
pub const UV_TINT: Vec3 = Vec3::new(0.5, 0.15, 1.0);
/// Linear-light luma weights (Rec. 709). Mirrored in `lighting.wgsl`.
pub const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// Darkvision glow (as light, 1.0 = fully lit) in total darkness next to the viewer and at the
/// edge of the darkvision radius.
const DARKVISION_NEAR: f32 = 0.4;
const DARKVISION_EDGE: f32 = 0.15;
/// Saturation darkvision keeps in total darkness next to the viewer (none at the edge).
const DARKVISION_COLOR: f32 = 0.3;

/// The light one cell is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellLight {
    /// Red, green, blue light: 1.0 = fully lit (the base color), more = overbright.
    pub rgb: Vec3,
    /// Color saturation: 1 = full color, 0 = monochrome.
    pub saturation: f32,
    /// Brightness multiplier of the lit color: the intensity modulation of the light.
    pub gain: f32,
}

impl CellLight {
    pub const DARK: CellLight = CellLight {
        rgb: Vec3::ZERO,
        saturation: 1.0,
        gain: 1.0,
    };
}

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
    /// [`SeenLight::is_flash`]: ascmearc_core::perception::SeenLight::is_flash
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
    /// Noticed creatures shade the light behind them (never with reduced effects).
    pub shadows: bool,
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
    };
}

/// A light of the table that is a source of the snapshot: what its fade is told by.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slot {
    pos: Pos,
    preset: LightId,
    flash: bool,
}

/// The game's light for the map grid, packed for the GPU when the snapshot changes
/// ([`VisualLight::pack`]), and the frame's few numbers beside it ([`VisualLight::params`]).
#[derive(Debug, Default)]
pub struct VisualLight {
    /// Level position of the first cell: [`MARGIN`] cells up and left of the map grid's (0, 0).
    origin: IVec2,
    /// Size in cells.
    size: UVec2,
    /// Row-major: the steady light of each cell (the snapshot's, with darkvision's glow and
    /// saturation), [`CellLight::DARK`] where not [`LIT`]. What [`VisualLight::sample`] reads.
    cells: Vec<CellLight>,
    flags: Vec<u8>,
    /// Each cell's field light (0 where not [`LIT`]).
    fields: Vec<f32>,
    /// The packed textures, as last made.
    packed: frontend::LightCells,
    /// The table's lights that are the snapshot's sources, and what each one is.
    lights: Vec<PointLight>,
    slots: Vec<Slot>,
    /// The sky's shadow line, from the packed sky light's emitter.
    sky_shadow: ([f32; 2], u32),
    /// The running ease of the packed light.
    ease: Option<LightEase>,
    /// A light made elsewhere is shown ([`VisualLight::show`]): no table, nothing of a run.
    shown: bool,
    /// What the last pack was made for; `None` when the next must be made whatever it reads
    /// ([`VisualLight::invalidate`]).
    made: Option<(IVec2, UVec2, bool, bool)>,
    /// Set when the cells or the flags changed; cleared when the frame takes them.
    dirty: (bool, bool),
    /// Light that grows, eased in ([`super::rising_light`]).
    easing: Easing,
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
    /// for each visible cell its base light (ambient and bounce, with darkvision's glow, the
    /// moons', and the lights past the table's `slots`), the sky's light apart, and the reach
    /// and share of the table's lights, so that at a cell's centre the GPU's sum is the game's
    /// light exactly. Nothing here moves with time: the GPU adds that ([`VisualLight::params`]).
    pub fn pack(&mut self, view: &PerceptionView<'_>, origin: IVec2, size: UVec2, setup: Setup) {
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

        // `sums` is the perceived light, which darkvision measures and the death sheet takes;
        // `base` what of it is drawn steady and is no light of the table; `steady` what rising
        // light eases: all of it but the flashes and their bounce.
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
        if setup.shadows {
            for actor in view.actors() {
                if let Some(i) = index(actor.pos) {
                    flags[i] |= CASTER;
                }
            }
        }
        // The flashes' bounce light (part of the base light) fades with their own light.
        let mut bounce = vec![Vec4::ZERO; n];
        let mut bounced = false;
        for &(p, light) in view.flash_bounce() {
            if let Some(i) = index(p)
                && flags[i] & LIT != 0
            {
                let light = light_vec(light).min(base[i]);
                base[i] -= light;
                steady[i] -= light;
                bounce[i] += light;
                bounced = true;
            }
        }

        // The sky's light apart: the sun's, or by night the brighter moon's.
        let total = |s: &SeenLight| -> u64 {
            (s.contributions.iter())
                .map(|&(_, l)| <[u16; 4]>::from(l).iter().map(|&c| u64::from(c)).sum::<u64>())
                .sum()
        };
        let sky_source = (view.light_sources().iter())
            .filter(|s| s.pos().is_none())
            .max_by_key(|s| (matches!(s.emitter, Emitter::Sun(_)), total(s)));
        let mut sky = vec![Vec4::ZERO; n];
        let mut points = Collector::new(size, content.light_slots());
        let mut slots = Vec::new();
        for source in view.light_sources() {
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
                            at: (Vec2::new(pos.x as f32, pos.y as f32) + 0.5 - origin.as_vec2())
                                .to_array(),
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
        let mut cells = vec![CellLight::DARK; n];
        let mut base_rgb = vec![[0.0; 4]; n];
        for i in (0..n).filter(|&i| flags[i] & LIT != 0) {
            // A shadowed room keeps only part of the client's own lights' light too.
            let kept = f32::from(view.light_kept(at(i)).unwrap_or(100)) / 100.0;
            share[i][3] = share_byte(kept);
            let mut rgb = folded(base[i]) + back[i];
            let mut cell = CellLight {
                rgb: folded(sums[i]),
                ..CellLight::DARK
            };
            if let Some(seen) = view.light(at(i)).filter(|l| l.darkvision) {
                // Brightness relative to the eye's threshold, as gameplay measures it.
                let sum = sums[i];
                let lit = (sum.truncate().dot(Vec3::new(54.0, 183.0, 19.0) / 256.0) + sum.w)
                    * 255.0
                    / threshold.max(1.0);
                let far = (seen.dist2 as f32 / reach2).sqrt();
                let glowing = darkvision(cell.rgb, lit, far);
                rgb += glowing.rgb - cell.rgb;
                cell = glowing;
            }
            cells[i] = cell;
            base_rgb[i] = rgb.extend(0.0).to_array();
        }

        // Light that grew eases in from the share it had.
        let lit_steady: Vec<_> = (0..n)
            .map(|i| (flags[i] & LIT != 0).then(|| folded(steady[i]).extend(0.0)))
            .collect();
        let fields = (lit_steady.iter())
            .map(|s| s.map_or(0.0, |s| s.max_element()))
            .collect();
        let from =
            (self.easing).update(view.level_id(), view.turn(), origin, size, &lit_steady, setup.ease);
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

        let layer = |cells: &[Vec4]| f32_bytes(cells.iter().map(|&c| folded(c).extend(0.0).to_array()));
        let packed = frontend::LightCells {
            base: f32_bytes(base_rgb),
            reach: (reach.iter().zip(&share))
                .flat_map(|(r, s)| [r[0], r[1], r[2], u32::from_le_bytes(*s)])
                .flat_map(u32::to_ne_bytes)
                .collect(),
            sky: sky_source.is_some().then(|| layer(&sky)),
            bounce: bounced.then(|| layer(&bounce)),
            ease,
        };
        self.sky_shadow = sky_source
            .and_then(|s| s.emitter.shadow_steps(CREATURE_HEIGHT))
            .and_then(|steps| {
                let count = steps.len() as u32;
                let (dx, dy) = steps.last()?;
                Some(([dx as f32 / count as f32, dy as f32 / count as f32], count))
            })
            .unwrap_or_default();
        (self.lights, self.slots, self.shown) = (lights, slots, false);
        self.store(origin, size, cells, flags, fields, packed);
        self.made = Some((origin, size, setup.shadows, setup.ease.is_some()));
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
            lights.truncate(content.light_slots().max(reached as usize));
        }
        LightParams {
            mode: setup.mode,
            lights,
            reached,
            flicker: setup.flicker,
            keep: spells.keep(),
            eyes,
            // By the share of the slowest-fading flash, in full while none fades.
            bounce_fade: (spells.flash.iter())
                .map(|&(_, share)| share)
                .reduce(f32::max)
                .unwrap_or(1.0),
            ease: self.ease,
            clouds: setup.clouds,
            shadows: setup.shadows.then_some(CreatureShadows {
                keep: KEEP,
                reach: REACH,
                sky_step: self.sky_shadow.0,
                sky_steps: self.sky_shadow.1,
            }),
            origin: self.origin.to_array(),
        }
    }

    /// The flags of cell `cell` of the grid, 0 outside it.
    #[cfg(test)]
    pub fn flags_of(&self, cell: IVec2) -> u8 {
        self.flags_at(cell)
    }

    fn flags_at(&self, cell: IVec2) -> u8 {
        cell_index(IVec2::ZERO, self.size, cell).map_or(0, |i| self.flags[i])
    }

    fn is_open(&self, cell: IVec2) -> bool {
        self.flags_at(cell) & (LIT | OPAQUE) == LIT
    }

    /// The steady light at level position `at` (fractional; cell `p` spans `p` to `p + 1`):
    /// the snapshot's, as the game has it, read between the cells' centres as the console
    /// shader reads the grid (`grid_light_at`); `None` if that cell is not lit. Nothing of what
    /// the GPU adds is in it (flicker, shadows, the client's own lights): the death scene's
    /// sheet takes it once, when the player dies.
    pub fn sample(&self, at: Vec2) -> Option<CellLight> {
        let pos = at - self.origin.as_vec2();
        let cell = pos.floor().as_ivec2();
        let flags = self.flags_at(cell);
        if flags & LIT == 0 {
            return None;
        }
        let light = |c: IVec2| cell_index(IVec2::ZERO, self.size, c).map(|i| self.cells[i]);
        if flags & OPAQUE != 0 {
            return light(cell);
        }
        let mut out = CellLight {
            rgb: Vec3::ZERO,
            saturation: 0.0,
            gain: 0.0,
        };
        for (offset, weight) in
            interpolation_weights(pos - cell.as_vec2(), |d| self.is_open(cell + d))
        {
            if weight > 0.0
                && let Some(c) = light(cell + offset)
            {
                out.rgb += c.rgb * weight;
                out.saturation += c.saturation * weight;
                out.gain += c.gain * weight;
            }
        }
        Some(out)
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

pub fn darkvision(rgb: Vec3, lit: f32, far: f32) -> CellLight {
    let dark = 1.0 - lit.clamp(0.0, 1.0);
    let far = far.clamp(0.0, 1.0);
    let glow = DARKVISION_NEAR + (DARKVISION_EDGE - DARKVISION_NEAR) * far;
    CellLight {
        rgb: rgb + Vec3::splat(glow * dark),
        saturation: darkvision_saturation(lit, far),
        gain: 1.0,
    }
}

/// Saturation of a darkvision cell (see [`darkvision`]): 1 at the eye's threshold, falling the
/// darker and farther it is, to none in total darkness at the edge of the radius.
pub fn darkvision_saturation(lit: f32, far: f32) -> f32 {
    let dark = 1.0 - lit.clamp(0.0, 1.0);
    1.0 - dark * (1.0 - DARKVISION_COLOR * (1.0 - far.clamp(0.0, 1.0)))
}

/// Weights for lighting a point at `frac` (its position inside its cell, 0 to 1 on each axis)
/// from the light at the centers of its cell and of the three neighbors nearest to it, as
/// `(cell offset, weight)` summing to 1. Bilinear, except that neighbors that are not `open`
/// (lit and transparent) get no weight, and neither does the diagonal unless an orthogonal
/// neighbor next to it is open, so light never crosses a wall or a wall corner. The point's own
/// cell always has weight. Mirrored in `lighting.wgsl`.
pub fn interpolation_weights(frac: Vec2, open: impl Fn(IVec2) -> bool) -> [(IVec2, f32); 4] {
    let f = frac - Vec2::splat(0.5);
    let step = IVec2::new(
        if f.x < 0.0 { -1 } else { 1 },
        if f.y < 0.0 { -1 } else { 1 },
    );
    let a = f.abs();
    let (dx, dy) = (IVec2::new(step.x, 0), IVec2::new(0, step.y));
    let (open_x, open_y) = (open(dx), open(dy));
    let open_d = (open_x || open_y) && open(step);
    let weights = [
        (IVec2::ZERO, (1.0 - a.x) * (1.0 - a.y)),
        (dx, if open_x { a.x * (1.0 - a.y) } else { 0.0 }),
        (dy, if open_y { (1.0 - a.x) * a.y } else { 0.0 }),
        (step, if open_d { a.x * a.y } else { 0.0 }),
    ];
    let total: f32 = weights.iter().map(|(_, w)| w).sum();
    weights.map(|(d, w)| (d, w / total))
}

/// How bright a surface under light `light` (one channel; 1.0 = fully lit) is relative to its
/// base color: never below `floor`, so it stays readable, linear up to 1, then overbright,
/// approaching `1 + OVERBRIGHT`. Mirrored in `lighting.wgsl`.
pub fn exposure(light: f32, floor: f32) -> f32 {
    if light <= 1.0 {
        floor + (1.0 - floor) * light.max(0.0)
    } else {
        1.0 + OVERBRIGHT * knee(light)
    }
}

/// How overbright `light` is, from 0 at full light approaching 1.
fn knee(light: f32) -> f32 {
    let over = (light - 1.0).max(0.0);
    over / (1.0 + over)
}

/// A linear color under `light`, with exposure floor `floor`: scaled by [`exposure`] per
/// channel, plus the overbright [`GLOW`] in the light's hue, desaturated, and scaled by the
/// intensity gain. Mirrored in `lighting.wgsl`.
pub fn shade(color: Vec3, light: CellLight, floor: f32) -> Vec3 {
    let [r, g, b] = light.rgb.to_array();
    let peak = light.rgb.max_element();
    let glow = if peak > 1.0 {
        light.rgb / peak * (GLOW * knee(peak))
    } else {
        Vec3::ZERO
    };
    let lit = color * Vec3::new(exposure(r, floor), exposure(g, floor), exposure(b, floor)) + glow;
    Vec3::splat(lit.dot(LUMA)).lerp(lit, light.saturation) * light.gain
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
    game: &Tracked<Game>,
    grid: &MapGrid,
    setup: Setup,
    light: &mut VisualLight,
    watch: &mut Seen,
) {
    let run_changed = watch.changed(game.revision());
    let size = UVec2::new(grid.console.cols(), grid.console.rows()) + 2 * MARGIN as u32;
    let origin = grid.level_origin - MARGIN;
    if run_changed || light.made != Some((origin, size, setup.shadows, setup.ease.is_some())) {
        light.pack(&game.world.perception(), origin, size, setup);
    }
}

impl VisualLight {
    /// Shows a light made elsewhere (the title scene's wash, `render/title/`): `cells`, row-major,
    /// are the light of the `size` cells from level position `origin` on, every one of them
    /// lit, and open but where `walls` (row-major too, or empty) says: a wall takes its own
    /// light flat, and its neighbours' light does not ease into it nor its into theirs (the
    /// death scene's night against the paper, `ui/death_scene.rs`). It is the base light of a
    /// light with no table: the GPU draws it as it is.
    pub fn show(&mut self, origin: IVec2, size: UVec2, cells: &[CellLight], walls: &[bool]) {
        debug_assert_eq!(cells.len(), (size.x * size.y) as usize);
        let fields = cells.iter().map(|c| c.rgb.max_element()).collect();
        let flags = (0..cells.len())
            .map(|i| {
                if walls.get(i) == Some(&true) {
                    LIT | OPAQUE
                } else {
                    LIT
                }
            })
            .collect();
        let packed = frontend::LightCells {
            base: f32_bytes(cells.iter().map(|c| c.rgb.extend(0.0).to_array())),
            reach: vec![0; cells.len() * 16],
            ..frontend::LightCells::default()
        };
        self.lights.clear();
        self.slots.clear();
        (self.shown, self.ease, self.made) = (true, None, None);
        self.easing.clear();
        self.store(origin, size, cells.to_vec(), flags, fields, packed);
    }

    /// Keeps the light of the `size` cells from `origin` on, marked changed only where it is:
    /// the packed light, and the flags' texture (the flags, the saturation, the field light).
    fn store(
        &mut self,
        origin: IVec2,
        size: UVec2,
        cells: Vec<CellLight>,
        flags: Vec<u8>,
        fields: Vec<f32>,
        packed: frontend::LightCells,
    ) {
        let moved = (origin, size) != (self.origin, self.size);
        let saturation = |cells: &[CellLight]| -> Vec<u8> {
            cells.iter().map(|c| saturation_byte(c.saturation)).collect()
        };
        self.dirty.0 |= moved || packed != self.packed;
        self.dirty.1 |= moved
            || flags != self.flags
            || fields != self.fields
            || saturation(&cells) != saturation(&self.cells);
        (self.origin, self.size, self.cells) = (origin, size, cells);
        (self.flags, self.fields, self.packed) = (flags, fields, packed);
    }

    /// Marks the cells of `marked` that are out of sight [`MARKED`], and no other: this frame's
    /// cells a running spell effect or a burning missile was seen over (the particles' marks,
    /// `ui/particle_mask.rs`). Changed only if they did.
    pub fn mark(&mut self, marked: &[Pos]) {
        let mut on: Vec<usize> = (marked.iter())
            .filter_map(|p| cell_index(self.origin, self.size, IVec2::new(p.x, p.y)))
            .filter(|&i| self.flags[i] & LIT == 0)
            .collect();
        on.sort_unstable();
        for (i, flag) in self.flags.iter_mut().enumerate() {
            let want = if on.binary_search(&i).is_ok() {
                *flag | MARKED
            } else {
                *flag & !MARKED
            };
            if want != *flag {
                *flag = want;
                self.dirty.1 = true;
            }
        }
    }

    /// Forgets what the last pack was made for, so the next frame packs anew and nothing eases:
    /// the light was another's meanwhile (the map's layers changed hands, `ui/presentation.rs`).
    pub fn invalidate(&mut self) {
        self.made = None;
        self.easing.clear();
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
        let mut bytes: Vec<u8> = (self.flags.iter().zip(&self.cells).zip(&self.fields))
            .flat_map(|((&f, c), &field)| {
                let [low, high] = frontend::field_light_bytes(field);
                [f, saturation_byte(c.saturation), low, high]
            })
            .collect();
        bytes.resize(texels * 4, 0);
        let cells = (cells || resend).then(|| {
            let mut cells = self.packed.clone();
            cells.base.resize(texels * 16, 0);
            cells.reach.resize(texels * 16, 0);
            cells
        });
        Some(frontend::Light {
            size,
            flags: bytes,
            cells,
        })
    }
}
