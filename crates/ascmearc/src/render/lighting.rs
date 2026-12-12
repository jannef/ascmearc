//! Visual lighting: the light the map is drawn with, derived every frame from the
//! perceived gameplay light plus visual-only modulation. Gameplay never reads any of it.
//!
//! [`VisualLight::composite`] covers the map grid's cells plus a one-cell margin ([`MARGIN`]). For
//! each visible cell it sums its base light (ambient + bounce, steady) and every source's
//! contribution, and folds in the presentation rules: UV light as a violet tint (perception
//! reports UV only to eyes that see it) and the [`darkvision`] fade. Each source is modulated by
//! its preset's stability ([`super::modulation`]: keyed by the source, driven by [`VisualTime`];
//! steady with the `flicker` effect off): its hue tints its contributions here, exactly,
//! and its intensity becomes a per-cell brightness gain, the mean of the intensity of the sources
//! lighting the cell weighted by their drawn light, applied after shading so it reads the same in
//! dim and in overbright light. The result is one [`CellLight`] per cell, sent to the host
//! in the frame when it changed ([`VisualLight::take_texels`], `Frame::light`) as two
//! textures aligned with the map grid:
//! - `light` (`Rgba32Float`): red, green, and blue light (1.0 = fully lit, more = overbright)
//!   and color saturation;
//! - `light_flags` (`Rgba8Uint`): [`LIT`] on visible cells, [`OPAQUE`] on walls ([`IN_WALL`] on
//!   a wall torch in one), [`OCCUPIED`] on cells with a glyph of their own (red, [`cell_flags`];
//!   the glow layer's shader reads it too), and [`MARKED`] on cells out of sight a running
//!   effect was seen over (the LOS mask's, [`VisualLight::mark`]), the intensity gain (green, see [`gain_byte`]), and the field light
//!   (blue and alpha, [`frontend::field_light_bytes`]): the level a particle field's light range
//!   is tested against, the brightest channel of the snapshot's steady light (below) before it
//!   eases, so a field never pops with a flash, a spell's or a missile's light, flicker, a
//!   shadow, the spells' darkening, or the eyes.
//!
//! Transient lights ([`Transients`], visual only too) add light that is in no snapshot: a burning
//! missile lights its surroundings as it flies (point light falloff from its fractional
//! position, over the cells in its line of sight), and the light of a burning missile that has
//! landed in the rules but is still flying on screen is held back until it arrives.
//!
//! Spell effects ([`SpellLights`]) light the scene the same way, in
//! any color, and may darken it: while a bright effect peaks, everything but its own light (base
//! light, every source, transient lights, darkvision's glow) is scaled down by
//! [`SpellLights::dim`], and so is the readability floor (here for free glyphs,
//! [`VisualLight::keep`]; in the shader for the map, which also dims the cells it draws unlit,
//! through the map's `dim` parameter). The effect's own light is left out of the dimming, so it
//! dominates the view. So is a spell's flash (a snapshot source that [`SeenLight::is_flash`]),
//! drawn by its visual fade ([`SpellLights::flash`]): only ever on the cells the snapshot lit.
//!
//! [`SeenLight::is_flash`]: ascmearc_core::perception::SeenLight::is_flash
//!
//! Cloud shadows ([`super::clouds`], visual only) scale the sun's contribution under the open sky.
//!
//! Creature shadows ([`super::shadows`], visual only as well) take part of each source's
//! contribution away behind the creatures it lights. The shaded light is left out of what is
//! drawn but not out of what darkvision measures, so darkvision's glow never brightens a shadow.
//!
//! Light that grows eases in ([`super::rising_light`], visual only, behind `motion`): the
//! snapshot's steady light (base light and sources but flashes, before modulation and shadows)
//! of a cell whose light rose is drawn at the share it has eased to; light that falls is at once.
//!
//! [`update`] skips a frame whose composite would repeat the last one: `Game` and `Shadows`
//! unchanged, no transient or spell light live (now or then), the same origin, size, and flicker
//! switch, the same cloud shadows' clock, and no flickering source lighting the grid or the same
//! visual time ([`VisualLight::would_repeat`]). The composite's visual-only inputs are one [`LightInputs`],
//! which [`LightInputs::still`] destructures without `..`: a new input fails to compile until it
//! joins the conditions there.
//!
//! The console shader (`lighting.wgsl`) lights terrain per pixel, interpolating between cell
//! centers ([`interpolation_weights`]). A neighbor only contributes if it is lit and transparent,
//! so light never bleeds across walls or into unseen or remembered cells, and walls show their own
//! wall-face light, flat. Unlit cells (remembered terrain, the UI console) are drawn as they are.
//! Free glyphs are lit by the same functions in `free_glyph.wgsl` (#2544); the death scene's
//! sheet lights them on the CPU by [`VisualLight::sample`] and [`shade`]
//! (`FreeGlyph::resolved`), which mirror the shader: change both together.

use super::grid::MapGrid;
use super::light_sources::{Collector, SourceLight};
use super::modulation::{Modulation, modulation};
use super::rising_light::Easing;
use super::shadows::Shadows;
use super::{Effects, VisualTime};
use crate::client::watch::{Seen, Tracked};
use crate::frontend;
use crate::game::Game;
use ascmearc_core::Pos;
use ascmearc_core::content::{LightId, MAX_DARKEN};
use ascmearc_core::fov::radius2;
use ascmearc_core::light::Light;
use ascmearc_core::perception::{CellView, Emitter, PerceptionView};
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
    /// The cells the playing effects were seen on, sorted: open, so their light shines through
    /// them even where the player saw them only by that light (unknown, dark cells).
    pub open: Vec<Pos>,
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
    /// Whether no effect plays: no light, darkening, or open cell (flash shares may stay, still,
    /// until the player acts).
    fn is_idle(&self) -> bool {
        self.lights.is_empty() && self.dim == 0.0 && self.open.is_empty()
    }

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

/// The composite's visual-only inputs beyond the snapshot and the creature shadows. A new one is
/// a field here, and [`LightInputs::still`] decides how it takes part in the frame skip.
#[derive(Clone, Copy, Debug)]
pub struct LightInputs<'a> {
    /// Moving lights, and snapshot sources held back until what gives them arrives.
    pub transients: &'a Transients,
    /// Spell effects' lights, their darkening, and the flashes' fades.
    pub spells: &'a SpellLights,
    /// Slow eyes (`ui/slow_eyes.rs`): a factor on all of the light, 1 for none; below 1 it
    /// darkens the readability floor too, as a spell effect's darkening does.
    pub eyes: f32,
    /// The visual time light that grows eases by ([`super::rising_light`]); `None` with the
    /// `motion` effect off (light takes its value at once).
    pub ease: Option<&'a VisualTime>,
    /// The cloud shadows ([`super::clouds::clock`]); `None` where they don't show.
    pub clouds: Option<super::clouds::Clouds>,
}

impl<'a> LightInputs<'a> {
    /// What of these inputs a later composite must read the same to repeat this one: the flashes'
    /// shares and the cloud shadows' clock; `None` while an input is live (a composite with it is
    /// never repeated, nor the next one).
    fn still(self) -> Option<(&'a [(LightId, f32)], Option<super::clouds::Clouds>)> {
        // No `..`: a new input fails to compile until it is decided here.
        // `ease` takes part through the composite: while light eases, it records nothing to
        // repeat (`VisualLight::easing`), and once it has eased the switch changes nothing.
        let LightInputs {
            transients,
            spells,
            eyes,
            ease: _,
            clouds,
        } = self;
        (*transients == Transients::default() && spells.is_idle() && eyes == 1.0)
            .then_some((&spells.flash[..], clouds))
    }
}

/// Visual light for the map grid, recomposited every frame something it reads changed.
#[derive(Debug)]
pub struct VisualLight {
    /// Level position of the first cell: [`MARGIN`] cells up and left of the map grid's (0, 0).
    origin: IVec2,
    /// Size in cells.
    size: UVec2,
    /// Row-major; [`CellLight::DARK`] where not [`LIT`].
    cells: Vec<CellLight>,
    flags: Vec<u8>,
    /// Each cell's field light (0 where not [`LIT`]).
    fields: Vec<f32>,
    /// The share of light other than spell effects' kept while they or slow eyes darken the view.
    keep: f32,
    /// Set when the light changed; cleared when the frame takes it.
    dirty: bool,
    /// What the last composite read beyond `Game` and `Shadows`; `None` when a live input took
    /// part ([`LightInputs::still`]) or light was still easing (the next composite is never
    /// skipped).
    last: Option<Inputs>,
    /// Light that grows, eased in ([`super::rising_light`]).
    easing: Easing,
    /// Dynamic light's point sources ([`super::light_sources`]); `None` in basic light.
    sources: Option<SourceLight>,
}

/// A composite's grid, visual time, whether a flickering source lit the grid, the flashes'
/// shares, the cloud shadows' clock, and whether the light was dynamic.
#[derive(Clone, Debug, PartialEq)]
struct Inputs {
    origin: IVec2,
    size: UVec2,
    time: Option<f32>,
    unsteady: bool,
    flash: Vec<(LightId, f32)>,
    clouds: Option<super::clouds::Clouds>,
    dynamic: bool,
}

impl Default for VisualLight {
    fn default() -> Self {
        Self {
            origin: IVec2::ZERO,
            size: UVec2::ZERO,
            cells: Vec::new(),
            flags: Vec::new(),
            fields: Vec::new(),
            keep: 1.0,
            dirty: false,
            last: None,
            easing: Easing::default(),
            sources: None,
        }
    }
}

impl VisualLight {
    /// Recomputes the light of the `size` cells from level position `origin` on, with creature
    /// `shadows` (computed from the same `view`). `time` is the visual time for the sources'
    /// modulation, `None` for steady light (the `flicker` effect off).
    #[cfg(test)]
    pub fn composite(
        &mut self,
        view: &PerceptionView<'_>,
        shadows: &Shadows,
        origin: IVec2,
        size: UVec2,
        time: Option<f32>,
    ) {
        let inputs = LightInputs {
            transients: &Transients::default(),
            spells: &SpellLights::default(),
            eyes: 1.0,
            ease: None,
            clouds: None,
        };
        self.composite_with(view, shadows, inputs, origin, size, time, false);
    }

    /// [`VisualLight::composite`] with this frame's visual-only `inputs`: transient lights (moving
    /// lights added, held sources left out), spell effects' lights (added, and everything else
    /// dimmed by their darkening), the snapshot's light that grew, eased in, the sun's light
    /// under the cloud shadows ([`super::clouds`]), and slow eyes (all of it scaled).
    /// `dynamic`: dynamic light, whose point lights are drawn per pixel
    /// ([`super::light_sources`]).
    #[expect(
        clippy::too_many_arguments,
        reason = "the composite's inputs, each its own"
    )]
    pub fn composite_with(
        &mut self,
        view: &PerceptionView<'_>,
        shadows: &Shadows,
        inputs: LightInputs<'_>,
        origin: IVec2,
        size: UVec2,
        time: Option<f32>,
        dynamic: bool,
    ) {
        let LightInputs {
            transients,
            spells,
            eyes,
            ease,
            clouds,
        } = inputs;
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

        // Base light on every visible cell, then each source. `sums` is the perceived light,
        // which darkvision measures; `drawn` is what is drawn: modulated in hue, less what
        // creature shadows take away (darkvision's glow would otherwise brighten shadows).
        // `gains` sums each source's intensity weighted by how much light it draws (x), and
        // those weights (y); the base light is steady.
        let mut flags = vec![0; n];
        let mut sums = vec![Vec4::ZERO; n];
        let mut drawn = vec![Vec4::ZERO; n];
        let mut gains = vec![Vec2::ZERO; n];
        // The snapshot's steady light, what rising light eases: the base light without the
        // flashes' bounce, and the sources' contributions but the flashes', unmodulated.
        let mut steady = vec![Vec4::ZERO; n];
        for (i, flag) in flags.iter_mut().enumerate() {
            *flag = cell_flags(view, at(i));
            if *flag & LIT != 0 {
                let base = light_vec(view.base_light(at(i)).unwrap_or_default());
                sums[i] = base;
                drawn[i] = base;
                steady[i] = base;
            }
        }
        // The flashes' bounce light (part of the base light) fades with their own light: by the
        // share of the slowest-fading flash, in full while none fades.
        let flash_bounce = view.flash_bounce();
        if !flash_bounce.is_empty() {
            let share = (spells.flash.iter())
                .map(|&(_, share)| share)
                .reduce(f32::max)
                .unwrap_or(1.0);
            for &(p, light) in flash_bounce {
                if let Some(i) = index(p)
                    && flags[i] & LIT != 0
                {
                    let gone = light_vec(light) * (1.0 - share);
                    sums[i] = (sums[i] - gone).max(Vec4::ZERO);
                    drawn[i] = sums[i];
                    steady[i] = (steady[i] - light_vec(light)).max(Vec4::ZERO);
                }
            }
        }
        for i in 0..n {
            if flags[i] & LIT != 0 {
                gains[i] = Vec2::splat(drawn[i].element_sum());
            }
        }
        // Spell effects' light (and their flashes): never dimmed by their darkening.
        let mut bright = vec![Vec3::ZERO; n];
        let mut unsteady = false;
        // Dynamic light: the point lights, drawn per pixel. Their colours carry what scales all
        // of their light alike.
        let keep = spells.keep();
        let mut points = dynamic.then(|| Collector::new(origin, size));
        for source in view.light_sources() {
            if let (Some(pos), Some(preset)) = (source.pos(), source.preset())
                && transients.held.contains(&(pos, preset))
            {
                continue;
            }
            let flickers = time.is_some()
                && (source.preset()).is_some_and(|p| !content.light(p).stability.is_stable());
            // The sun and the moons have no preset: they are never modulated.
            let modulation = match (time, source.preset()) {
                (Some(time), Some(preset)) => modulation(source.key, content.light(preset), time),
                _ => Modulation::STEADY,
            };
            let shadows = shadows.of(source.key);
            let clouds = clouds.filter(|_| matches!(source.emitter, Emitter::Sun(_)));
            if source.is_flash() {
                // A spell's flash is the spell's light: drawn by its visual fade, and measured so
                // by darkvision, so a faded flash looks as the cell did before it.
                let share = spells.flash_share(source.preset());
                for &(p, light) in &source.contributions {
                    if let Some(i) = index(p)
                        && flags[i] & LIT != 0
                    {
                        let light = light_vec(light) * share;
                        sums[i] += light;
                        bright[i] += (light.truncate() + UV_TINT * light.w) * shadows.keep(p);
                    }
                }
                continue;
            }
            // Only a light on an open cell of the grid takes one of the shader's slots: one that
            // lights nothing on screen (or only walls, lit flat) would crowd out one that does.
            let on_grid = || {
                (source.contributions.iter())
                    .any(|&(p, _)| index(p).is_some_and(|i| flags[i] & (LIT | OPAQUE) == LIT))
            };
            let point = match (&mut points, source.pos(), source.preset()) {
                (Some(points), Some(pos), Some(preset)) if on_grid() => {
                    let preset = content.light(preset);
                    points.light(
                        Vec2::new(pos.x as f32, pos.y as f32) + 0.5,
                        radius2(preset.radius) as f32,
                        false,
                        modulation.color(light_vec(preset.color)),
                        modulation.gain * keep * eyes,
                    )
                }
                _ => None,
            };
            for &(p, light) in &source.contributions {
                if let Some(i) = index(p)
                    && flags[i] & LIT != 0
                {
                    let light = light_vec(light);
                    let at = Vec2::new(p.x as f32, p.y as f32) + 0.5;
                    let cloud = clouds.map_or(1.0, |c| c.shade(at));
                    let draw = modulation.color(light) * shadows.keep(p) * cloud;
                    unsteady |= flickers;
                    steady[i] += light;
                    sums[i] += light;
                    if let (Some(points), Some(point)) = (&mut points, &point)
                        && points.cell(point, i, flags[i], draw)
                    {
                        continue;
                    }
                    drawn[i] += draw;
                    gains[i] += Vec2::new(modulation.gain, 1.0) * draw.element_sum();
                }
            }
        }

        // Light that grew is drawn (and measured by darkvision) at the share it has eased to.
        let steady = (0..n).map(|i| (flags[i] & LIT != 0).then_some(steady[i]));
        let steady: Vec<_> = steady.collect();
        let fields = (steady.iter())
            .map(|s| s.map_or(0.0, |s| (s.truncate() + UV_TINT * s.w).max_element()));
        let fields: Vec<_> = fields.collect();
        let shares = self
            .easing
            .update(view.level_id(), view.turn(), origin, size, &steady, ease);
        for (i, share) in shares.iter().flatten().enumerate() {
            let (Some(light), true) = (steady[i], *share != Vec4::ONE) else {
                continue;
            };
            let before = drawn[i].element_sum();
            drawn[i] *= *share;
            if let Some(points) = &mut points {
                points.scale(i, *share);
            }
            sums[i] = (sums[i] - light * (Vec4::ONE - *share)).max(Vec4::ZERO);
            if before > 0.0 {
                gains[i] *= drawn[i].element_sum() / before;
            }
        }

        for light in &transients.lights {
            let preset = content.light(light.preset);
            let modulation = match time {
                Some(time) => modulation(light.key, preset, time),
                None => Modulation::STEADY,
            };
            let color = light_vec(preset.color);
            let point = points.as_mut().and_then(|points| {
                let reach2 = radius2(preset.radius) as f32;
                let factor = modulation.gain * keep * eyes;
                points.light(light.at, reach2, false, modulation.color(color), factor)
            });
            for (p, share) in transient_cells(view, light.at, preset.radius, &[]) {
                if let Some(i) = index(p)
                    && flags[i] & LIT != 0
                {
                    // A shadowed room keeps only part of this light too, as of all gameplay light.
                    let kept = f32::from(view.light_kept(p).unwrap_or(100)) / 100.0;
                    let light = color * share * kept;
                    let draw = modulation.color(light);
                    sums[i] += light;
                    if let (Some(points), Some(point)) = (&mut points, &point)
                        && points.cell(point, i, flags[i], draw)
                    {
                        continue;
                    }
                    drawn[i] += draw;
                    gains[i] += Vec2::new(modulation.gain, 1.0) * draw.element_sum();
                }
            }
        }

        // Spell effects' light: steady, and never dimmed by their darkening. It is far brighter
        // than any lamp, so it falls off more softly (the square of the gameplay falloff), or its
        // reach would show as an edge.
        for light in &spells.lights {
            let point = points.as_mut().and_then(|points| {
                let reach2 = radius2(light.radius) as f32;
                points.light(light.at, reach2, true, light.rgb.extend(0.0), eyes)
            });
            for (p, share) in transient_cells(view, light.at, light.radius, &spells.open) {
                if let Some(i) = index(p)
                    && flags[i] & LIT != 0
                {
                    let light = light.rgb * share * share;
                    sums[i] += light.extend(0.0);
                    if let (Some(points), Some(point)) = (&mut points, &point)
                        && points.cell(point, i, flags[i], light.extend(0.0))
                    {
                        continue;
                    }
                    bright[i] += light;
                }
            }
        }
        // What the point lights leave to the cells after all ([`Collector::finish`]).
        let (sources, back) = match points.map(Collector::finish) {
            Some((sources, back)) => (Some(sources), back),
            None => (None, Vec::new()),
        };

        let vision = view.vision();
        let reach2 = radius2(vision.darkvision).max(1) as f32;
        let threshold = f32::from(vision.threshold);
        let cells: Vec<_> = (0..n)
            .map(|i| {
                if flags[i] & LIT == 0 {
                    return CellLight::DARK;
                }
                let sum = sums[i];
                let rgb = drawn[i].truncate() + UV_TINT * drawn[i].w;
                // Darkened light weighs less; a spell's light counts as steady.
                let weight = gains[i] * keep + Vec2::splat(bright[i].element_sum());
                let gain = if weight.y > 0.0 {
                    weight.x / weight.y
                } else {
                    1.0
                };
                let light = match view.light(at(i)).filter(|l| l.darkvision) {
                    Some(seen) => {
                        // Brightness relative to the eye's threshold, as gameplay measures it.
                        let lit = (sum.truncate().dot(Vec3::new(54.0, 183.0, 19.0) / 256.0)
                            + sum.w)
                            * 255.0
                            / threshold.max(1.0);
                        let far = (seen.dist2 as f32 / reach2).sqrt();
                        darkvision(rgb, lit, far)
                    }
                    None => CellLight {
                        rgb,
                        ..CellLight::DARK
                    },
                };
                let back = back
                    .get(i)
                    .map_or(Vec3::ZERO, |b| b.truncate() + UV_TINT * b.w);
                CellLight {
                    rgb: (light.rgb * keep + bright[i]) * eyes + back,
                    gain,
                    ..light
                }
            })
            .collect();
        // Eyes getting used to the light never lift the floor: a dark cell never looks lit.
        let keep = keep * eyes.min(1.0);
        self.store(origin, size, (cells, flags, fields), keep, sources);
        let easing = ease.is_some_and(|clock| self.easing.runs(clock.seconds));
        self.last = (inputs.still())
            .filter(|_| !easing)
            .map(|(flash, clouds)| Inputs {
                origin,
                size,
                time,
                unsteady,
                flash: flash.to_vec(),
                clouds,
                dynamic,
            });
    }

    /// Whether compositing at `origin`, `size`, and `time` with `inputs` would repeat the last
    /// composite, given `Game` and `Shadows` unchanged: no input is live now or was then
    /// ([`LightInputs::still`]), it read the same grid, flicker switch, and still inputs, and no
    /// flickering source lit it or `time` is the same.
    fn would_repeat(
        &self,
        origin: IVec2,
        size: UVec2,
        time: Option<f32>,
        inputs: LightInputs<'_>,
        dynamic: bool,
    ) -> bool {
        inputs.still().is_some_and(|(flash, clouds)| {
            self.last.as_ref().is_some_and(|last| {
                (last.origin, last.size, last.time.is_some()) == (origin, size, time.is_some())
                    && (!last.unsteady || last.time == time)
                    && last.flash == flash
                    && last.clouds == clouds
                    && last.dynamic == dynamic
            })
        })
    }

    /// Dynamic light's point sources, as last composited; `None` in basic light.
    #[cfg(test)]
    pub fn sources(&self) -> Option<&SourceLight> {
        self.sources.as_ref()
    }

    /// The flags of cell `cell` of the grid, 0 outside it.
    #[cfg(test)]
    pub fn flags_of(&self, cell: IVec2) -> u8 {
        self.flags_at(cell)
    }

    /// The share of light (and of the readability floor) kept while spell effects or slow eyes
    /// darken the view; 1 when they do not. Free glyphs are lit with their floor scaled by it, as
    /// the map shader does.
    pub fn keep(&self) -> f32 {
        self.keep
    }

    fn flags_at(&self, cell: IVec2) -> u8 {
        cell_index(IVec2::ZERO, self.size, cell).map_or(0, |i| self.flags[i])
    }

    fn is_open(&self, cell: IVec2) -> bool {
        self.flags_at(cell) & (LIT | OPAQUE) == LIT
    }

    /// The light at level position `at` (fractional; cell `p` spans `p` to `p + 1`) as the
    /// console shader computes it: the grid's, interpolated, and dynamic light's point sources;
    /// `None` if that cell is not lit.
    pub fn sample(&self, at: Vec2) -> Option<CellLight> {
        let mut light = self.grid_sample(at)?;
        let pos = at - self.origin.as_vec2();
        let cell = pos.floor().as_ivec2();
        if let Some(sources) = &self.sources
            && self.flags_at(cell) & OPAQUE == 0
        {
            let blocks = |c: IVec2| self.flags_at(c) & BLOCKS != 0;
            let mut sum = Vec4::ZERO;
            for (offset, weight) in
                interpolation_weights(pos - cell.as_vec2(), |d| self.is_open(cell + d))
            {
                if weight > 0.0
                    && let Some(i) = cell_index(IVec2::ZERO, self.size, cell + offset)
                {
                    sum += sources.of_cell(i, pos, blocks) * weight;
                }
            }
            light.rgb += sum.truncate() + UV_TINT * sum.w;
        }
        Some(light)
    }

    /// The grid's light at level position `at`, interpolated like the console shader does
    /// (`grid_light_at`); `None` if that cell is not lit.
    fn grid_sample(&self, at: Vec2) -> Option<CellLight> {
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

/// The cells a light at `at` (level cells, fractional) of `radius` reaches, each with its share
/// of the light: the gameplay falloff, `(R² − d²) / R²` with `R² = radius² + radius`, from the
/// light to the cell's center, over the cells it has a line of sight to through terrain the
/// player knows to be transparent (an opaque cell takes the light of its face, like a wall), or
/// that is among the `open` cells (sorted): cells the player saw a spell effect on, in the dark
/// too, which are open by the rules.
fn transient_cells(
    view: &PerceptionView<'_>,
    at: Vec2,
    radius: i32,
    open: &[Pos],
) -> Vec<(Pos, f32)> {
    let content = view.content();
    let home = Pos::new(at.x.floor() as i32, at.y.floor() as i32);
    let r2 = radius2(radius) as f32;
    let clear = |p: Pos| match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => content.terrain(t).transparent,
        CellView::Unknown => open.binary_search(&p).is_ok(),
    };
    let mut cells = Vec::new();
    for y in home.y - radius..=home.y + radius {
        for x in home.x - radius..=home.x + radius {
            let p = Pos::new(x, y);
            let d2 = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - at).length_squared();
            if d2 >= r2 || !home.line_between(p).all(clear) || (p != home && !clear(home)) {
                continue;
            }
            cells.push((p, (r2 - d2) / r2));
        }
    }
    cells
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

/// An intensity gain as stored in the light flags texture: 128 is 1, in steps of 1/256 (0.5 to
/// about 1.5). Decoded in `lighting.wgsl`.
pub fn gain_byte(gain: f32) -> u8 {
    (128.0 + (gain - 1.0) * 256.0).round().clamp(0.0, 255.0) as u8
}

/// Darkvision for a cell seen only through it, with light `rgb`, brightness `lit`
/// relative to the eye's threshold (1 = just visible without darkvision) and distance `far`
/// relative to the darkvision radius (1 = at its edge). The darker the cell, the more a
/// monochrome glow lights it, fading toward the edge; its color fades toward monochrome the
/// darker it is and the farther from the viewer.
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

/// Composites this frame's visual light for the map grid. Runs after the map grid is placed and
/// before free glyphs are lit.
pub fn update(
    game: &Tracked<Game>,
    grid: &MapGrid,
    visual: &VisualTime,
    effects: &Effects,
    shadows: &Tracked<Shadows>,
    inputs: LightInputs<'_>,
    dynamic: bool,
    light: &mut VisualLight,
    watch: &mut [Seen; 2],
) {
    let run_changed = watch[0].changed(game.revision());
    let shadows_changed = watch[1].changed(shadows.revision());
    let view = game.world.perception();
    let size = UVec2::new(grid.console.cols(), grid.console.rows()) + 2 * MARGIN as u32;
    let time = effects.flicker.then_some(visual.seconds);
    let origin = grid.level_origin - MARGIN;
    if !run_changed && !shadows_changed && light.would_repeat(origin, size, time, inputs, dynamic) {
        return;
    }
    light.composite_with(&view, shadows, inputs, origin, size, time, dynamic);
}

impl VisualLight {
    /// Shows a light made elsewhere (the title scene's wash, `render/title/`): `cells`, row-major,
    /// are the light of the `size` cells from level position `origin` on, every one of them
    /// lit, and open but where `walls` (row-major too, or empty) says: a wall takes its own
    /// light flat, and its neighbours' light does not ease into it nor its into theirs (the
    /// death scene's night against the paper, `ui/death_scene.rs`).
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
        self.store(origin, size, (cells.to_vec(), flags, fields), 1.0, None);
    }

    /// Marks the cells of `marked` that are out of sight [`MARKED`], and no other: this frame's
    /// cells a running spell effect or a burning missile was seen over (the particles' marks,
    /// `ui/particle_mask.rs`), after the composite. Changed only if they did.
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
                self.dirty = true;
            }
        }
    }

    /// Keeps the light of the `size` cells from `origin` on (their light, flags, and field light),
    /// marked changed only if it is.
    fn store(
        &mut self,
        origin: IVec2,
        size: UVec2,
        (cells, flags, fields): (Vec<CellLight>, Vec<u8>, Vec<f32>),
        keep: f32,
        sources: Option<SourceLight>,
    ) {
        self.keep = keep;
        if (origin, size) != (self.origin, self.size)
            || cells != self.cells
            || flags != self.flags
            || fields != self.fields
            || sources != self.sources
        {
            (self.origin, self.size, self.cells) = (origin, size, cells);
            (self.flags, self.fields) = (flags, fields);
            self.sources = sources;
            self.dirty = true;
            self.last = None;
        }
    }

    /// Forgets what the last composite read, so the next one is never skipped: the light was
    /// another's meanwhile (the map's layers changed hands, `ui/presentation.rs`).
    pub fn invalidate(&mut self) {
        self.last = None;
        self.easing.clear();
    }

    /// Whether the light changed since [`VisualLight::take_texels`] last packed it.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The light as the map's two light textures, when it changed since the last call, or
    /// whether it did or not when the host asked again (`resend`).
    pub fn take_texels(&mut self, resend: bool) -> Option<frontend::Light> {
        if !std::mem::take(&mut self.dirty) && !resend {
            return None;
        }
        let size = [self.size.x.max(1), self.size.y.max(1)];
        let texels = (size[0] * size[1]) as usize;
        let mut light: Vec<u8> = (self.cells.iter())
            .flat_map(|c| [c.rgb.x, c.rgb.y, c.rgb.z, c.saturation])
            .flat_map(f32::to_ne_bytes)
            .collect();
        light.resize(texels * 16, 0);
        let mut flags: Vec<u8> = (self.flags.iter().zip(&self.cells).zip(&self.fields))
            .flat_map(|((&f, c), &field)| {
                let [low, high] = frontend::field_light_bytes(field);
                [f, gain_byte(c.gain), low, high]
            })
            .collect();
        flags.resize(texels * 4, 0);
        let grid = frontend::LightGrid { size, light, flags };
        let Some(sources) = &self.sources else {
            return Some(frontend::Light::Grid(grid));
        };
        let mut reach: Vec<u8> = (sources.reach.iter().zip(&sources.share))
            .flat_map(|(r, share)| [r.to_ne_bytes(), u32::from_le_bytes(*share).to_ne_bytes()])
            .flatten()
            .collect();
        reach.resize(texels * 8, 0);
        Some(frontend::Light::Sources(frontend::LightSources {
            grid,
            reach,
            uv_tint: UV_TINT.to_array(),
            lights: sources.lights.clone(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::shadows::{KEEP, REACH};
    use ascmearc_core::World;
    use std::collections::BTreeSet;
    use std::sync::Arc;

    #[test]
    fn shader_constants_match() {
        let src = crate::render::shader_source!("lighting");
        for (name, value) in [
            ("MARGIN", MARGIN as f32),
            ("LIT", f32::from(LIT)),
            ("OPAQUE", f32::from(OPAQUE)),
            ("BLOCKS", f32::from(BLOCKS)),
            ("IN_WALL", f32::from(IN_WALL)),
            ("MAX_STEPS", crate::render::light_sources::MAX_STEPS as f32),
            ("TERRAIN_FLOOR", TERRAIN_FLOOR),
            ("OVERBRIGHT", OVERBRIGHT),
            ("GLOW", GLOW),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
        let luma = format!("vec3({}, {}, {})", LUMA.x, LUMA.y, LUMA.z);
        assert!(src.contains(&luma), "LUMA");
    }

    /// The LOS mask's flags and margin (`sight.wgsl`) are the composite's.
    #[test]
    fn the_sight_constants_match() {
        let src = crate::render::shader_source!("sight");
        for (name, value) in [
            ("SIGHT_LIT", f32::from(LIT)),
            ("SIGHT_MARKED", f32::from(MARKED)),
            ("SIGHT_MARGIN", MARGIN as f32),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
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
        assert!(light.is_dirty());
        light.dirty = false;
        light.mark(&marked);
        assert!(!light.is_dirty());
        light.mark(&[]);
        assert_eq!(light.flags, [LIT, 0, BLOCKS, 0]);
        assert!(light.is_dirty());
    }

    #[test]
    fn gains_round_trip_through_a_byte() {
        assert_eq!(gain_byte(1.0), 128);
        for gain in [0.8, 0.93, 1.0, 1.07, 1.2] {
            let back = 1.0 + (f32::from(gain_byte(gain)) - 128.0) / 256.0;
            assert!((back - gain).abs() <= 0.5 / 256.0);
        }
        assert_eq!(gain_byte(9.0), 255);
        assert_eq!(gain_byte(-1.0), 0);
    }

    fn all_open(_: IVec2) -> bool {
        true
    }

    #[test]
    fn interpolation_is_bilinear_in_the_open() {
        let center = interpolation_weights(Vec2::splat(0.5), all_open);
        assert_eq!(center[0], (IVec2::ZERO, 1.0));
        let corner = interpolation_weights(Vec2::new(0.0, 0.0), all_open);
        assert_eq!(corner.map(|(_, w)| w), [0.25; 4]);
        assert_eq!(corner[3].0, IVec2::new(-1, -1));
        let side = interpolation_weights(Vec2::new(0.9, 0.5), all_open);
        assert_eq!(side[1].0, IVec2::new(1, 0));
        assert!((side[0].1 - 0.6).abs() < 1e-6 && (side[1].1 - 0.4).abs() < 1e-6);
        for frac in [
            Vec2::new(0.1, 0.8),
            Vec2::new(0.7, 0.2),
            Vec2::new(0.99, 0.01),
        ] {
            let total: f32 = interpolation_weights(frac, all_open)
                .iter()
                .map(|w| w.1)
                .sum();
            assert!((total - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn interpolation_never_crosses_walls_or_corners() {
        let wall_east = |d: IVec2| d.x != 1;
        let w = interpolation_weights(Vec2::new(0.95, 0.5), wall_east);
        assert_eq!(w[0], (IVec2::ZERO, 1.0), "nothing from behind the wall");
        // A wall corner: east and south are walls, so the south-east diagonal is cut off too.
        let corner = |d: IVec2| d == IVec2::new(1, 1);
        let w = interpolation_weights(Vec2::new(0.9, 0.9), corner);
        assert_eq!(w[0].1, 1.0);
        assert_eq!(w[3], (IVec2::new(1, 1), 0.0));
        // One open orthogonal neighbor connects the diagonal.
        let w = interpolation_weights(Vec2::new(0.9, 0.9), |d| d != IVec2::new(1, 0));
        assert!(w[3].1 > 0.0 && w[1].1 == 0.0);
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
        assert!(near.rgb.x > edge.rgb.x && edge.rgb.x > 0.0);
        assert_eq!(darkvision(Vec3::ONE, 1.0, 0.5).rgb, Vec3::ONE);
    }

    #[test]
    fn exposure_has_a_floor_and_a_soft_overbright() {
        assert_eq!(exposure(0.0, 0.1), 0.1);
        assert_eq!(exposure(-1.0, 0.1), 0.1);
        assert_eq!(exposure(1.0, 0.1), 1.0);
        assert!((exposure(0.5, 0.1) - 0.55).abs() < 1e-6);
        let mut last = 1.0;
        for l in [1.1, 1.5, 2.0, 4.0, 100.0] {
            let e = exposure(l, 0.1);
            assert!(e > last && e < 1.0 + OVERBRIGHT);
            last = e;
        }
    }

    #[test]
    fn shading_tints_and_desaturates() {
        let grey = Vec3::splat(0.5);
        let full = CellLight {
            rgb: Vec3::ONE,
            ..CellLight::DARK
        };
        assert_eq!(shade(grey, full, 0.1), grey);
        let red = shade(
            grey,
            CellLight {
                rgb: Vec3::new(1.0, 0.0, 0.0),
                ..full
            },
            0.1,
        );
        assert!(red.x > red.y && red.y == red.z);
        // Overbright light brightens a little and glows faintly in its own color, even on black.
        let warm = CellLight {
            rgb: Vec3::new(3.0, 2.0, 1.0),
            ..full
        };
        let lit = shade(grey, warm, 0.1);
        assert!(lit.x > lit.y && lit.y > lit.z && lit.z > 0.5 && lit.z < 0.5 + GLOW);
        let glow = shade(Vec3::ZERO, warm, 0.1);
        assert!(
            glow.x < GLOW && (glow / glow.x - warm.rgb / 3.0).length() < 1e-6,
            "same hue"
        );
        assert_eq!(
            shade(Vec3::ZERO, full, 0.1),
            Vec3::ZERO,
            "no glow at full light"
        );
        let mono = shade(
            Vec3::new(0.8, 0.2, 0.1),
            CellLight {
                saturation: 0.0,
                ..full
            },
            0.1,
        );
        assert!(mono.x == mono.y && mono.y == mono.z);
        let flicker = CellLight { gain: 1.1, ..full };
        assert!((shade(grey, flicker, 0.1) - grey * 1.1).length() < 1e-6);
    }

    fn showcase(actions: &[ascmearc_core::Action]) -> World {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let mut world = World::new(content, "showcase", None).expect("world");
        for action in actions {
            world.apply(action);
        }
        world
    }

    fn whole_level(world: &World, time: Option<f32>) -> VisualLight {
        let view = world.perception();
        composite_level(&view, &Shadows::compute(&view), time)
    }

    fn composite_level(
        view: &PerceptionView<'_>,
        shadows: &Shadows,
        time: Option<f32>,
    ) -> VisualLight {
        let mut light = VisualLight::default();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        light.composite(view, shadows, IVec2::ZERO, size, time);
        light
    }

    fn center(p: Pos) -> Vec2 {
        Vec2::new(p.x as f32 + 0.5, p.y as f32 + 0.5)
    }

    #[test]
    fn composited_light_is_the_perceived_light() {
        // Steady (no modulation) and without creature shadows, which are visual only. Modulated,
        // the hue drift keeps each cell's luminance.
        let world = showcase(&[]);
        let view = world.perception();
        let steady = composite_level(&view, &Shadows::default(), None);
        let modulated = composite_level(&view, &Shadows::default(), Some(1.7));
        assert!(steady.dirty);
        let luma = |c: Vec3| c.dot(LUMA);
        let mut lit = 0;
        for y in 0..view.height() {
            for x in 0..view.width() {
                let p = Pos::new(x, y);
                let cell = steady.sample(center(p));
                match view.light(p) {
                    Some(seen) => {
                        let cell = cell.expect("visible cells are lit");
                        let expected = Vec3::from_array(seen.rgb.map(f32::from)) / 255.0;
                        assert!((cell.rgb - expected).abs().max_element() < 1e-4, "{p}");
                        let turned = modulated.sample(center(p)).expect("lit").rgb;
                        assert!((luma(turned) - luma(expected)).abs() < 1e-3, "{p}");
                        lit += 1;
                    }
                    None => assert_eq!(cell, None, "{p}"),
                }
            }
        }
        assert!(lit > 100);
    }

    /// `scenario`'s world in clear weather.
    fn clear_skies(scenario: &str) -> World {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let mut world = World::new(content, scenario, None).expect("world");
        // Two hours on: the sun is up (it rises about 08:05 on the 11th of Darkening).
        let actions = ascmearc_core::action::parse_actions("skip:2h weather:clear");
        for action in actions.expect("actions") {
            world.apply(&action);
        }
        world
    }

    #[test]
    fn cloud_shadows_only_take_the_suns_light_away() {
        // The showcase's overworld at 10:00, and Drytorr's clearing at 12:00: the sun is up.
        for scenario in ["world", "drytorr"] {
            clouds_take_the_suns_light(&clear_skies(scenario));
        }
        // Under a roof of rock there are none.
        let world = clear_skies("depths");
        let view = world.perception();
        let (effects, visual) = (Effects::ALL_ON, VisualTime::default());
        assert_eq!(crate::render::clouds::clock(&view, &effects, &visual), None);
    }

    fn clouds_take_the_suns_light(world: &World) {
        let view = world.perception();
        let (effects, visual) = (Effects::ALL_ON, VisualTime::default());
        let clouds = crate::render::clouds::clock(&view, &effects, &visual).expect("clouds");
        assert_eq!(clouds.time(), 0.0);
        let off = Effects {
            weather: false,
            ..Effects::ALL_ON
        };
        assert_eq!(crate::render::clouds::clock(&view, &off, &visual), None);

        let size = UVec2::new(view.width() as u32, view.height() as u32);
        let (none, spells) = (Transients::default(), SpellLights::default());
        let composite = |clouds: Option<crate::render::clouds::Clouds>| {
            let mut light = VisualLight::default();
            let extra = LightInputs {
                transients: &none,
                spells: &spells,
                eyes: 1.0,
                ease: None,
                clouds,
            };
            let shadows = Shadows::default();
            light.composite_with(&view, &shadows, extra, IVec2::ZERO, size, None, false);
            light
        };
        // A moment when some of the level's sunlit cells are under a patch.
        let shaded_at = |t: f32| composite(Some(clouds.at(t)));
        let (clear, shaded) = (composite(None), shaded_at(4.0));
        let mut darker = 0;
        for y in 0..view.height() {
            for x in 0..view.width() {
                let at = center(Pos::new(x, y));
                match (clear.sample(at), shaded.sample(at)) {
                    (Some(a), Some(b)) => {
                        assert!(b.rgb.cmple(a.rgb + 1e-6).all(), "{at}: never lighter");
                        // The patch's depth of the sun's share at most: the rest stays.
                        let floor = a.rgb * (1.0 - crate::render::clouds::DEPTH) - 1e-6;
                        assert!(b.rgb.cmpge(floor).all(), "{at}: never darker than a patch");
                        darker += usize::from(b.rgb.x < a.rgb.x - 1e-4);
                    }
                    (a, b) => assert_eq!(a, b, "{at}: nothing unseen is lit"),
                }
            }
        }
        assert!(darker > 0, "some cell is under a cloud");
        // While the clock stands still the light is not recomposited; when it steps, it is.
        let mut light = shaded_at(4.0);
        let origin = IVec2::ZERO;
        let at = |clouds| LightInputs {
            transients: &none,
            spells: &spells,
            eyes: 1.0,
            ease: None,
            clouds,
        };
        let moment = |t| Some(clouds.at(t));
        assert!(light.would_repeat(origin, size, None, at(moment(4.0)), false));
        assert!(!light.would_repeat(origin, size, None, at(moment(4.1)), false));
        light.invalidate();
        assert!(!light.would_repeat(origin, size, None, at(moment(4.0)), false));
    }

    #[test]
    fn firelight_drifts_in_hue_and_intensity_but_not_reduced() {
        // The start room is lit by its sconces.
        let world = showcase(&[]);
        let frames = [0.3, 1.1, 2.4, 3.7].map(|t| whole_level(&world, Some(t)));
        let rgb = |l: &VisualLight| l.cells.iter().map(|c| c.rgb).collect::<Vec<_>>();
        let gains = |l: &VisualLight| l.cells.iter().map(|c| c.gain).collect::<Vec<_>>();
        for pair in frames.windows(2) {
            assert_eq!(pair[0].flags, pair[1].flags);
            assert_ne!(gains(&pair[0]), gains(&pair[1]), "torches flicker");
            assert_ne!(rgb(&pair[0]), rgb(&pair[1]), "and drift in hue");
        }
        for frame in &frames {
            assert!(frame.cells.iter().all(|c| (0.75..=1.25).contains(&c.gain)));
        }
        // A field tests the steady light, the same at every moment and with flicker off.
        let mut frames = frames;
        let fields = field_bytes(&mut whole_level(&world, None));
        assert!(
            fields.iter().any(|&f| u16::from_le_bytes(f) > 512),
            "lit rooms"
        );
        for frame in &mut frames {
            assert_eq!(field_bytes(frame), fields);
        }
        let mut steady = whole_level(&world, None);
        assert!(steady.cells.iter().all(|c| c.gain == 1.0));
        steady.dirty = false;
        let view = world.perception();
        let size = steady.size;
        steady.composite(&view, &Shadows::compute(&view), IVec2::ZERO, size, None);
        assert!(!steady.dirty, "unchanged light is not uploaded again");
    }

    /// The field light of each cell as [`VisualLight::take_texels`] packs it.
    fn field_bytes(light: &mut VisualLight) -> Vec<[u8; 2]> {
        let texels = light.take_texels(true).expect("asked again");
        (texels.grid().flags.chunks(4))
            .map(|f| [f[2], f[3]])
            .collect()
    }

    #[test]
    fn a_frame_repeats_only_while_nothing_it_reads_changes() {
        // The start room's torches flicker: a new time changes the light, the same one does not.
        let world = showcase(&[]);
        let view = world.perception();
        let shadows = Shadows::compute(&view);
        let mut light = whole_level(&world, Some(1.0));
        let (origin, size) = (IVec2::ZERO, light.size);
        let (none, calm) = (Transients::default(), SpellLights::default());
        let idle = LightInputs {
            transients: &none,
            spells: &calm,
            eyes: 1.0,
            ease: None,
            clouds: None,
        };
        assert!(light.would_repeat(origin, size, Some(1.0), idle, false));
        assert!(
            !light.would_repeat(origin, size, Some(1.5), idle, false),
            "flicker moves"
        );
        assert!(
            !light.would_repeat(origin, size, None, idle, false),
            "flicker switched off"
        );
        assert!(
            !light.would_repeat(IVec2::ONE, size, Some(1.0), idle, false),
            "scrolled"
        );
        assert!(
            !light.would_repeat(origin, size + UVec2::X, Some(1.0), idle, false),
            "resized"
        );
        // Steady light repeats at any time until the flicker switch is turned on.
        light.composite(&view, &shadows, origin, size, None);
        assert!(light.would_repeat(origin, size, None, idle, false));
        assert!(!light.would_repeat(origin, size, Some(1.0), idle, false));
        // A grid no torch lights repeats at any time, flicker on.
        light.composite(&view, &shadows, origin, UVec2::ONE, Some(1.0));
        assert!(light.would_repeat(origin, UVec2::ONE, Some(2.0), idle, false));
        // While a transient or spell light is live, and the frame after, nothing repeats.
        let missile = Transients {
            lights: vec![TransientLight {
                at: center(view.viewer()),
                preset: LightId(0),
                key: 1,
            }],
            held: Vec::new(),
        };
        let spell = SpellLights {
            dim: 0.5,
            ..SpellLights::default()
        };
        // At the full grid, so that only the live input stops a repeat.
        light.composite(&view, &shadows, origin, size, None);
        for (transients, spells, eyes) in [
            (&missile, &calm, 1.0),
            (&none, &spell, 1.0),
            (&none, &calm, 0.8),
        ] {
            let live = LightInputs {
                transients,
                spells,
                eyes,
                ease: None,
                clouds: None,
            };
            assert!(
                !light.would_repeat(origin, size, None, live, false),
                "live now"
            );
            light.composite_with(&view, &shadows, live, origin, size, None, false);
            assert!(!light.would_repeat(origin, size, None, idle, false));
            light.composite(&view, &shadows, origin, size, None);
            assert!(light.would_repeat(origin, size, None, idle, false));
        }
    }

    #[test]
    fn magical_light_is_constant() {
        // In the light hall, cells lit only by stable sources (the crystals) and the steady base
        // light look the same at every moment; light from the corridor lamps varies.
        let actions = format!(
            "{} open:N move:N move:N {} open:N move:N move:N",
            "move:N ".repeat(3),
            "move:E ".repeat(6)
        );
        let actions = ascmearc_core::action::parse_actions(&actions).expect("actions parse");
        let world = showcase(&actions);
        let view = world.perception();
        let content = view.content();
        let (mut stable, mut varying) = (BTreeSet::new(), BTreeSet::new());
        for source in view.light_sources() {
            let cells = source.contributions.iter().map(|(p, _)| *p);
            if source
                .preset()
                .is_none_or(|id| content.light(id).stability.is_stable())
            {
                stable.extend(cells);
            } else {
                varying.extend(cells);
            }
        }
        let constant: Vec<Pos> = stable.difference(&varying).copied().collect();
        assert!(constant.len() > 50, "{}", constant.len());
        let steady = whole_level(&world, None);
        for t in [0.3, 1.1, 2.4, 3.7] {
            let frame = whole_level(&world, Some(t));
            for &p in &constant {
                assert_eq!(
                    frame.sample(center(p)),
                    steady.sample(center(p)),
                    "{p} at {t}"
                );
            }
        }
    }

    #[test]
    fn creatures_shade_the_light_behind_them() {
        // The player in the start room, between its torches: cells right behind the player (seen
        // from a torch) get less light, nothing gets more, and the player's own cell keeps it all.
        let world = showcase(&[]);
        let view = world.perception();
        let player = view.viewer();
        let shaded = whole_level(&world, None);
        let plain = composite_level(&view, &Shadows::default(), None);
        let mut darker = 0;
        for &p in view
            .light_sources()
            .iter()
            .flat_map(|s| &s.contributions)
            .map(|(p, _)| p)
        {
            let (a, b) = (shaded.sample(center(p)), plain.sample(center(p)));
            let (a, b) = (a.expect("lit").rgb, b.expect("lit").rgb);
            assert!(a.cmple(b + 1e-6).all(), "{p}: {a} > {b}");
            if a.element_sum() < b.element_sum() - 1e-4 {
                assert!(
                    (p.dist2(player) as f32) < REACH * REACH,
                    "{p} is near the player"
                );
                assert!(
                    a.element_sum() >= KEEP * b.element_sum() - 1e-4,
                    "never black: {p}"
                );
                darker += 1;
            }
        }
        assert!(darker > 0, "the player casts shadows");
        assert_eq!(shaded.sample(center(player)), plain.sample(center(player)));
    }

    #[test]
    fn a_spell_lights_its_surroundings_and_darkens_everything_else() {
        // The start room, lit by its sconces; a spell's light at (11, 13), darkening the rest.
        let world = showcase(&[]);
        let view = world.perception();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        let plain = composite_level(&view, &Shadows::default(), None);
        let spells = SpellLights {
            lights: vec![SpellLight {
                at: Vec2::new(11.5, 13.5),
                rgb: Vec3::new(4.0, 2.0, 0.5),
                radius: 4,
            }],
            dim: 0.6,
            open: Vec::new(),
            flash: Vec::new(),
        };
        let keep = spells.keep();
        assert!(
            (keep - 0.4f32.powf(2.2)).abs() < 1e-6,
            "60 % darker on screen"
        );
        let mut lit = VisualLight::default();
        let extra = LightInputs {
            transients: &Transients::default(),
            spells: &spells,
            eyes: 1.0,
            ease: None,
            clouds: None,
        };
        lit.composite_with(
            &view,
            &Shadows::default(),
            extra,
            IVec2::ZERO,
            size,
            None,
            false,
        );
        assert_eq!(lit.keep(), keep);
        let at = |l: &VisualLight, x: f32, y: f32| l.sample(Vec2::new(x, y)).expect("lit").rgb;
        // Out of its reach, everything is darkened; at it, its own light dominates.
        let far = (at(&lit, 2.5, 18.5), at(&plain, 2.5, 18.5));
        assert!((far.0 - far.1 * keep).length() < 1e-4, "{far:?}");
        let near = (at(&lit, 11.5, 13.5), at(&plain, 11.5, 13.5));
        assert!(near.0.x > near.1.x * keep + 3.9, "{near:?}");
        assert!(near.0.x > near.1.x, "brighter than without it");
        // No darkening: nothing changes but where it shines.
        let mut undimmed = VisualLight::default();
        let calm = SpellLights {
            dim: 0.0,
            ..spells.clone()
        };
        let extra = LightInputs {
            transients: &Transients::default(),
            spells: &calm,
            eyes: 1.0,
            ease: None,
            clouds: None,
        };
        undimmed.composite_with(
            &view,
            &Shadows::default(),
            extra,
            IVec2::ZERO,
            size,
            None,
            false,
        );
        assert_eq!(at(&undimmed, 2.5, 18.5), at(&plain, 2.5, 18.5));
        assert_eq!(undimmed.keep(), 1.0);
    }

    /// Composites `world`'s whole level into `light` with light easing at visual time `at`
    /// (`None`: the `motion` effect off), steady and without creature shadows.
    fn ease_level(light: &mut VisualLight, world: &World, at: Option<VisualTime>) {
        let view = world.perception();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        let inputs = LightInputs {
            transients: &Transients::default(),
            spells: &SpellLights::default(),
            eyes: 1.0,
            ease: at.as_ref(),
            clouds: None,
        };
        light.composite_with(
            &view,
            &Shadows::default(),
            inputs,
            IVec2::ZERO,
            size,
            None,
            false,
        );
    }

    fn running(seconds: f32) -> Option<VisualTime> {
        Some(VisualTime {
            seconds,
            frozen: false,
        })
    }

    #[test]
    fn light_that_grows_eases_in_and_never_shows_more_than_the_light() {
        // The light hall's door, closed and then opened (`magical_light_is_constant`'s walk).
        let walk = "move:N move:N move:N";
        let parse = |a: &str| ascmearc_core::action::parse_actions(a).expect("actions parse");
        let closed = showcase(&parse(walk));
        let open = showcase(&parse(&format!("{walk} open:N")));
        let plain = |world: &World| composite_level(&world.perception(), &Shadows::default(), None);
        let (dark, lit) = (plain(&closed), plain(&open));
        let mut light = VisualLight::default();
        ease_level(&mut light, &closed, running(5.0));
        assert_eq!(light.cells, dark.cells, "the first composite is at once");
        ease_level(&mut light, &open, running(5.0));
        let (seen, was) = (open.perception(), closed.perception());
        let grew: Vec<_> = (0..light.cells.len())
            .filter(|&i| {
                let p = Pos::new(i as i32 % seen.width(), i as i32 / seen.width());
                was.is_visible(p)
                    && seen.is_visible(p)
                    && lit.cells[i].rgb.x > dark.cells[i].rgb.x + 0.01
            })
            .collect();
        assert!(
            !grew.is_empty(),
            "the hall's light reaches cells seen before"
        );
        for (i, (now, full)) in light.cells.iter().zip(&lit.cells).enumerate() {
            assert!(
                now.rgb.cmple(full.rgb + 1e-5).all(),
                "never lighter than the light: {i}"
            );
        }
        assert!(
            grew.iter()
                .all(|&i| light.cells[i].rgb.x < lit.cells[i].rgb.x - 1e-3)
        );
        let size = UVec2::new(seen.width() as u32, seen.height() as u32);
        let (none, calm) = (Transients::default(), SpellLights::default());
        let inputs = |at| LightInputs {
            transients: &none,
            spells: &calm,
            eyes: 1.0,
            ease: at,
            clouds: None,
        };
        let halfway = running(5.06);
        assert!(!light.would_repeat(IVec2::ZERO, size, None, inputs(halfway.as_ref()), false));
        ease_level(&mut light, &open, running(5.06));
        assert!(
            grew.iter()
                .all(|&i| light.cells[i].rgb.x > dark.cells[i].rgb.x)
        );
        assert!(
            grew.iter()
                .all(|&i| light.cells[i].rgb.x < lit.cells[i].rgb.x)
        );
        ease_level(&mut light, &open, running(5.2));
        assert_eq!(
            light.cells, lit.cells,
            "eased in, the light is the rules' light"
        );
        let later = running(6.0);
        assert!(light.would_repeat(IVec2::ZERO, size, None, inputs(later.as_ref()), false));
        // Light that falls is at once: the door shut again (the door's own cell, lit as a wall
        // face when shut, grows and eases).
        ease_level(&mut light, &closed, running(7.0));
        for ((now, shut), open) in light.cells.iter().zip(&dark.cells).zip(&lit.cells) {
            assert!(now.rgb.cmple(shut.rgb + 1e-5).all());
            if shut.rgb.cmple(open.rgb).all() {
                assert_eq!(now, shut);
            }
        }
        // With the `motion` effect off, or at a frozen moment past the ease, light is at once.
        let frozen = VisualTime {
            seconds: 1.0,
            frozen: true,
        };
        for at in [None, Some(frozen)] {
            let mut light = VisualLight::default();
            ease_level(
                &mut light,
                &closed,
                at.as_ref().map(|t| VisualTime { ..*t }),
            );
            ease_level(&mut light, &open, at);
            assert_eq!(light.cells, lit.cells);
        }
    }

    #[test]
    fn a_new_turn_finishes_the_ease_so_a_carried_light_is_never_left_behind() {
        // The player's lantern carried east down the corridor with a move key held, a step every
        // 33 ms (`darkness_chamber`'s walk): each step finishes the last one's ease, so every
        // cell shows at least the lesser of its light before and after the step.
        let parse = |a: &str| ascmearc_core::action::parse_actions(a).expect("actions parse");
        let mut world = showcase(&parse(&"move:N ".repeat(6)));
        let plain = |world: &World| composite_level(&world.perception(), &Shadows::default(), None);
        let mut light = VisualLight::default();
        ease_level(&mut light, &world, running(5.0));
        let mut before = plain(&world);
        let mut easing = 0;
        for step in 1..=6 {
            let turn = world.turn();
            world.apply(&parse("move:E")[0]);
            assert_ne!(world.turn(), turn, "a step is a new turn");
            let full = plain(&world);
            ease_level(&mut light, &world, running(5.0 + 0.033 * step as f32));
            for (i, now) in light.cells.iter().enumerate() {
                let floor = before.cells[i].rgb.min(full.cells[i].rgb);
                assert!(
                    now.rgb.cmpge(floor - 1e-5).all(),
                    "step {step}, cell {i}: {} below {floor}",
                    now.rgb
                );
                assert!(now.rgb.cmple(full.cells[i].rgb + 1e-5).all());
            }
            let rising = light.cells.iter().zip(&full.cells);
            easing += rising
                .filter(|(now, full)| now.rgb.x < full.rgb.x - 1e-3)
                .count();
            before = full;
        }
        assert!(easing > 0, "the light ahead of each step eases in");
    }

    #[test]
    fn slow_eyes_scale_all_light_and_darken_but_never_lift_the_floor() {
        let world = showcase(&[]);
        let view = world.perception();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        let plain = composite_level(&view, &Shadows::default(), None);
        let spells = SpellLights {
            lights: vec![SpellLight {
                at: Vec2::new(11.5, 13.5),
                rgb: Vec3::new(4.0, 2.0, 0.5),
                radius: 4,
            }],
            ..SpellLights::default()
        };
        let with = |eyes: f32, spells: &SpellLights| {
            let mut light = VisualLight::default();
            let inputs = LightInputs {
                transients: &Transients::default(),
                spells,
                eyes,
                ease: None,
                clouds: None,
            };
            light.composite_with(
                &view,
                &Shadows::default(),
                inputs,
                IVec2::ZERO,
                size,
                None,
                false,
            );
            light
        };
        let at = |l: &VisualLight, x: f32, y: f32| l.sample(Vec2::new(x, y)).expect("lit").rgb;
        for eyes in [0.6, 1.2] {
            let adapted = with(eyes, &SpellLights::default());
            let (a, b) = (at(&adapted, 2.5, 18.5), at(&plain, 2.5, 18.5));
            assert!((a - b * eyes).length() < 1e-4, "{eyes}: {a} {b}");
            // The floor (and what is drawn unlit) darkens with the eyes, never brightens.
            assert_eq!(adapted.keep(), eyes.min(1.0));
            // A spell's own light is seen with the same eyes.
            let lit = (with(eyes, &spells), with(1.0, &spells));
            let (a, b) = (at(&lit.0, 11.5, 13.5), at(&lit.1, 11.5, 13.5));
            assert!((a - b * eyes).length() < 1e-4, "{eyes}: {a} {b}");
        }
    }

    #[test]
    fn light_does_not_bleed_into_walls_or_out_of_view() {
        let world = showcase(&[]);
        let light = whole_level(&world, None);
        let view = world.perception();
        // The start room's west wall at (0, 15) is lit flat by its own face light; the floor next
        // to it does not take the wall's light, and the unseen corridor beyond the room is dark.
        let wall = light.sample(Vec2::new(0.5, 15.5)).expect("wall in view");
        assert_eq!(light.sample(Vec2::new(0.99, 15.01)), Some(wall));
        let floor = light.sample(Vec2::new(1.5, 15.5)).expect("floor in view");
        assert_eq!(light.sample(Vec2::new(1.01, 15.5)), Some(floor));
        assert!(!view.is_visible(Pos::new(5, 10)));
        assert_eq!(light.sample(Vec2::new(5.5, 10.5)), None);
    }

    /// A druid in the arena's dark corner who just cast Spark east: its flash lights the path and
    /// the caster for the turn (#2281).
    pub(crate) fn spark_in_the_dark() -> World {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let spec = "human,female,druid".parse().expect("a druid");
        let mut world =
            World::start_run(content, "arena", Some(1), Some(&spec), None, true).expect("a run");
        world.apply(&"use:spark:25,18".parse().expect("parses"));
        world
    }

    #[test]
    fn a_flash_fades_on_screen_but_never_lights_a_dark_cell() {
        let world = spark_in_the_dark();
        let view = world.perception();
        let flashes: Vec<_> = (view.light_sources().iter())
            .filter(|s| s.is_flash())
            .collect();
        assert!(!flashes.is_empty(), "the spark flashed");
        let mut presets: Vec<_> = flashes.iter().filter_map(|s| s.preset()).collect();
        presets.sort();
        presets.dedup();
        let size = UVec2::new(view.width() as u32, view.height() as u32);
        let at = |share: f32, dim: f32| {
            let spells = SpellLights {
                flash: presets.iter().map(|&p| (p, share)).collect(),
                dim,
                ..SpellLights::default()
            };
            let mut light = VisualLight::default();
            let extra = LightInputs {
                transients: &Transients::default(),
                spells: &spells,
                eyes: 1.0,
                ease: None,
                clouds: None,
            };
            light.composite_with(
                &view,
                &Shadows::default(),
                extra,
                IVec2::ZERO,
                size,
                None,
                false,
            );
            light
        };
        let (full, half, out) = (at(1.0, 0.0), at(0.5, 0.0), at(0.0, 0.0));
        let plain = composite_level(&view, &Shadows::default(), None);
        assert_eq!(
            plain.cells, full.cells,
            "unfaded, the flash is the rules' light"
        );

        // The caster stands in the dark: lit by the flash, and dimming as it fades.
        let me = view.viewer();
        let rgb = |l: &VisualLight| l.sample(center(me)).expect("in view").rgb.element_sum();
        let rgbs = [rgb(&full), rgb(&half), rgb(&out)];
        assert!(rgbs[0] > rgbs[1] && rgbs[1] > rgbs[2], "{rgbs:?}");
        assert!(rgb(&full) > 0.5, "{}", rgb(&full));
        // Faded out, only the steady base light is left: the flash's bounce light fades with it.
        let bounce = |p: Pos| {
            let found = view.flash_bounce().iter().find(|(q, _)| *q == p);
            light_vec(found.map_or(Light::DARK, |(_, l)| *l)).truncate()
        };
        assert!(!view.flash_bounce().is_empty(), "the flash bounced");
        let base = light_vec(view.base_light(me).expect("in view")).truncate();
        let steady = (base - bounce(me)).max(Vec3::ZERO).element_sum();
        assert!((rgb(&out) - steady).abs() < 1e-4, "{rgbs:?}");
        // Halfway, half of the bounce is left.
        let (&(p, _), lit) = (view.flash_bounce().iter())
            .map(|b| (b, view.base_light(b.0)))
            .find(|(b, _)| {
                !view
                    .light_sources()
                    .iter()
                    .any(|s| s.contributions.iter().any(|c| c.0 == b.0))
            })
            .map(|(b, l)| (b, l.expect("in view")))
            .expect("a cell lit by the flash's bounce alone");
        let at_p = |l: &VisualLight| l.sample(center(p)).expect("in view").rgb.element_sum();
        let lit = light_vec(lit).truncate();
        assert!((at_p(&full) - lit.element_sum()).abs() < 1e-4);
        let half_left = (lit - bounce(p) * 0.5).element_sum();
        assert!(
            (at_p(&half) - half_left).abs() < 1e-4,
            "{} {half_left}",
            at_p(&half)
        );
        assert!(rgb(&out) < 0.4 * rgb(&full), "{rgbs:?}");

        // The fade changes how bright, never what is visible: a cell the snapshot shows stays
        // lit (drawn at the readability floor at worst), and a dark one is never lit.
        for light in [&half, &out] {
            assert_eq!(light.flags, full.flags);
        }
        for (i, &flags) in full.flags.iter().enumerate() {
            if flags & LIT == 0 {
                for light in [&full, &half, &out] {
                    assert_eq!(light.cells[i], CellLight::DARK);
                }
            }
        }
        assert!(
            full.flags.iter().any(|f| f & LIT == 0),
            "the arena has dark cells"
        );

        // A field tests the same light under the flash and after it: the steady light.
        let (mut full, mut out) = (full, out);
        assert_ne!(rgb(&full), rgb(&out));
        assert_eq!(field_bytes(&mut full), field_bytes(&mut out));
        // The caster's is its base light without the flash's bounce, as faded out.
        let i = cell_index(IVec2::ZERO, size, IVec2::new(me.x, me.y)).expect("on the level");
        let unflashed = (base - bounce(me)).max(Vec3::ZERO).max_element();
        assert!(
            (full.fields[i] - unflashed).abs() < 1e-6,
            "{}",
            full.fields[i]
        );

        // The flash is the spell's own light: its darkening leaves it be.
        let dimmed = at(1.0, 0.6);
        assert!(
            rgb(&dimmed) > 0.9 * rgb(&full),
            "{} {}",
            rgb(&dimmed),
            rgb(&full)
        );
    }

    // The per-cell mask the glow layer's shader reads (#786): visible, opaque, occupied.
    #[test]
    fn cells_are_flagged_visible_opaque_and_occupied() {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let world = World::new(content, "glow", None).expect("world");
        let view = world.perception();
        let light = composite_level(&view, &Shadows::default(), None);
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

    // A wall torch set in its wall is a wall to the shader (#2492): its shadows stop at it and
    // shape light finds no open side across it; it is lit as its wall is (`IN_WALL`, #2508).
    #[test]
    fn a_wall_torch_set_in_its_wall_is_flagged_a_wall() {
        let content = Arc::new(ascmearc_assets::content().expect("builtin content"));
        let world = World::new(content, "ceaptun", None).expect("world");
        let view = world.perception();
        for x in [44, 46] {
            assert_eq!(
                cell_flags(&view, Pos::new(x, 22)),
                LIT | OPAQUE | BLOCKS | IN_WALL,
                "the torch at ({x}, 22) by the inn's door"
            );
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
        let actions = ascmearc_core::action::parse_actions(&actions).expect("actions parse");
        showcase(&actions)
    }

    #[test]
    fn darkvision_fades_cells_seen_in_the_dark() {
        // The cells around the player are seen only through darkvision, greyer and dimmer toward
        // the edge of the radius.
        let world = darkness_chamber();
        let view = world.perception();
        assert_eq!(view.viewer(), Pos::new(37, 7));
        let light = whole_level(&world, None);
        let at = |p: Pos| {
            let seen = view.light(p).expect("in view");
            assert!(seen.darkvision, "{p} is seen through darkvision");
            light
                .sample(Vec2::new(p.x as f32 + 0.5, p.y as f32 + 0.5))
                .expect("darkvision cells are lit")
        };
        let (near, far) = (at(Pos::new(36, 7)), at(Pos::new(33, 7)));
        assert!(near.saturation < 1.0 && far.saturation < near.saturation);
        assert!(far.rgb.min_element() > 0.0, "the glow lights darkness");
        assert!(far.rgb.x < near.rgb.x, "and fades with distance");
    }

    #[test]
    fn shadows_darken_cells_seen_through_darkvision() {
        // Darkvision's glow follows the perceived light, not the shadows, so shading the faint
        // fungus light around the player never makes a cell brighter.
        let world = darkness_chamber();
        let view = world.perception();
        let everywhere = Shadows::from_cells(view.light_sources().iter().map(|s| {
            let cells = s.contributions.iter().map(|(p, _)| (*p, KEEP)).collect();
            (s.key, cells)
        }));
        let plain = composite_level(&view, &Shadows::default(), None);
        let shaded = composite_level(&view, &everywhere, None);
        let mut darker = 0;
        for &(p, _) in view.light_sources().iter().flat_map(|s| &s.contributions) {
            if !view.light(p).is_some_and(|l| l.darkvision) {
                continue;
            }
            let a = shaded.sample(center(p)).expect("lit").rgb;
            let b = plain.sample(center(p)).expect("lit").rgb;
            assert!(a.cmple(b + 1e-6).all(), "{p}: {a} > {b}");
            darker += usize::from(a.element_sum() < b.element_sum() - 1e-6);
        }
        assert!(darker > 0);
    }
}
