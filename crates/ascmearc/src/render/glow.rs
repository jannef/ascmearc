//! The glow layer (docs/dev/rendering.md "The glow layer"): a glyph on the map glowing in a
//! colour, its halo about it and its glints on it. It draws the **spell glow**
//! (`ui/spell_glow.rs`: a buffed or hexed actor's glyph, in its first effect's school's colour)
//! and the **altar halos** (`ui/altar_halo.rs`: an own halo, about an altar's ink alone, no
//! glints).
//!
//! **The draw**: the emitters push a [`GlowInstance`] per glowing glyph each frame; [`compose`]
//! turns them into the frame's quads (`Frame::glow`: one quad each, a glyph's square, every vertex
//! carrying the instance as flat values; the time is in the parameters, so the quads cross only
//! when the glows change), which the host draws with `glow.wgsl` (the glyph's halo
//! from [`GlyphGlow`]) in one draw call, over the map grid and under the free-glyph layer; and
//! again over the free-glyph layer for the glints on the glyph. The map's light
//! flags keep a halo to seen floor with no other glyph on it.

use super::glyph_glow::{self, GlyphGlow};
use crate::frontend::{self, GlowVertex, NO_GLYPH};
use crate::render::Rect;
use glam::{IVec2, Vec2, Vec4};

/// Seconds between one glint of a glyph and its next, for its first and its second glint (the
/// glow atlas's blue and alpha), and how sharp a glint is: the share of its beat it shows grows
/// smaller as this grows (`motion` on; none without it). The shader's (the tests check them).
#[cfg(test)]
pub const GLINT_PERIODS: [f32; 2] = [5.3, 7.1];
#[cfg(test)]
pub const GLINT_SHARP: f32 = 24.0;

/// A glint's phase (0 to 1): of the actor's `seed` and the glint `g` (0 or 1), so two actors'
/// glyphs never glint in step. The shader's `glint_phase`.
#[cfg(test)]
pub fn glint_phase(seed: u32, g: u32) -> f32 {
    let x = (seed & 0xffff) as f32 * 0.137_036 + g as f32 * 0.5;
    x - x.floor()
}

/// A glint's brightness at `time` (0 to 1): the top of a sine of its period, sharpened, so it
/// shows for a moment and is gone. The shader's `glint`.
#[cfg(test)]
pub fn glint(time: f32, phase: f32, g: usize) -> f32 {
    let s = (std::f32::consts::TAU * (time / GLINT_PERIODS[g] + phase)).sin();
    s.max(0.0).powf(GLINT_SHARP)
}

/// One glowing glyph this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowInstance {
    /// The glyph's drawn centre (its ink's), in framebuffer pixels.
    pub center: Vec2,
    /// The glow's colour, linear RGB, and its strength (a spell glow's fade, 0 to 1; an altar's
    /// own).
    pub color: Vec4,
    /// An own halo (an altar's, drawn about a map glyph the layer lies over): about the glyph's
    /// ink only, never over it, with no glints.
    pub own: bool,
    /// A spell effect's darkening (`VisualLight::keep`): 1 none.
    pub keep: f32,
    /// The map grid cell the glyph stands in (console coordinates): its own glyph never hides
    /// its halo (the shader's mask of occupied cells leaves it out).
    pub cell: IVec2,
    /// The glyph that glows and glints (`None`: no glow).
    pub glyph: Option<char>,
    /// A number of the actor's own (its id), for its glints' beats: two actors' never in step.
    pub seed: u32,
}

/// The glows to draw this frame, and where they may appear.
#[derive(Debug, Default)]
pub struct Glows {
    instances: Vec<GlowInstance>,
    /// Framebuffer rectangle outside of which nothing is drawn (the map viewport).
    pub clip: Rect,
    /// The cell height in pixels (the font size): a glyph's square.
    pub cell_height: f32,
    /// Framebuffer position of the map grid's cell (0, 0) and the cell size: where the shader
    /// finds a pixel's cell in the map's `light_flags` (`lighting.rs`).
    pub grid_origin: Vec2,
    pub cell: Vec2,
    /// The map font's size in pixels: the glowing glyphs are rasterised at it.
    pub glyph_px: f32,
    /// Visual time, for the glints.
    pub time: f32,
    /// Whether the glints move (`motion`), and whether they bloom (the `glow` switch).
    pub motion: bool,
    pub bloom: bool,
}

impl Glows {
    /// Empties the layer for a new frame's glows; what the map's layout set stays.
    pub fn clear(&mut self) {
        self.instances.clear();
    }

    pub fn push(&mut self, instance: GlowInstance) {
        self.instances.push(instance);
    }
}

/// What [`compose`] remembers of what it sent: the glows and the cell height they were sent at
/// (its bits), and the revision of the consoles' atlas it was sent at.
#[derive(Debug, Default)]
pub struct Sent {
    quads: Option<(Vec<GlowInstance>, u32)>,
    built: u32,
}

/// A glyph's slot in the [`GlyphGlow`] atlas (`None`: no glow, [`NO_GLYPH`]) and its seed's low
/// sixteen bits as one `f32` (exact: under 2²⁴), `slot << 16 | seed`:
/// [`GlowVertex::glyph`].
fn pack_glyph(slot: Option<u32>, seed: u32) -> f32 {
    let slot = slot.filter(|&s| s < NO_GLYPH).unwrap_or(NO_GLYPH);
    (slot << 16 | (seed & 0xffff)) as f32
}

/// The glyphs `glows` needs that `glow` lacks, with the ones it has (a new atlas is due), or
/// `None` when it holds them all.
fn glyphs_wanted(glows: &[GlowInstance], glow: &GlyphGlow) -> Option<Vec<char>> {
    let mut chars = glow.chars.clone();
    for c in glows.iter().filter_map(|c| c.glyph) {
        if !chars.contains(&c) {
            chars.push(c);
        }
    }
    // A full atlas stays as it is: a glyph beyond it only goes without its glow.
    (chars.len() > glow.chars.len() && glow.chars.len() < glyph_glow::MAX_GLYPHS).then_some(chars)
}

/// Packs the layer for the frame (`Frame::glow`): the shader parameters, the quads when the
/// glows changed, and the glyph atlas when it was made again (a new glyph glows, or the cell
/// height changed), or all of it when the host asked again (`resend`) or the consoles' atlas was
/// rebuilt (#2237: the glowing glyphs are of the same font and content, so nothing made of them
/// is older than it). A step of `Client::frame`, after the map's presentation has pushed its
/// glows.
pub(crate) fn compose(
    resend: bool,
    glows: &Glows,
    glow: &mut GlyphGlow,
    font: &super::atlas::Font,
    atlas: &super::atlas::GlyphAtlas,
    sent: &mut Sent,
) -> frontend::Glow {
    let Sent { quads: sent, built } = sent;
    let rebuilt = std::mem::replace(built, atlas.revision()) != atlas.revision();
    let resend = resend || rebuilt;
    let (h, px) = (glows.cell_height, glows.glyph_px);
    if h > 0.0 && px > 0.0 {
        let remake = resend || (h, px) != (glow.cell_height, glow.px);
        let wanted = glyphs_wanted(&glows.instances, glow);
        if let Some(chars) = wanted.or_else(|| remake.then(|| glow.chars.clone())) {
            *glow = GlyphGlow::new(&font.0, chars, px, h);
        }
    }
    let params = frontend::GlowParams {
        clip_min: glows.clip.min.to_array(),
        clip_max: glows.clip.max.to_array(),
        grid_origin: glows.grid_origin.to_array(),
        cell_size: glows.cell.to_array(),
        glyph_slot: glow.slot,
        glyph_pad: glow.pad,
        columns: glyph_glow::COLUMNS,
        glyph_square: glow.cell_height.ceil(),
        bloom: if glows.bloom { 1.0 } else { 0.0 },
        time: if glows.motion { glows.time } else { 0.0 },
        motion: if glows.motion { 1.0 } else { 0.0 },
    };
    let key = h.to_bits();
    let same = (sent.as_ref()).is_some_and(|(c, k)| *c == glows.instances && *k == key);
    let vertices = (resend || !same).then(|| {
        let (instances, k) = sent.get_or_insert_default();
        instances.clone_from(&glows.instances);
        *k = key;
        glow_vertices(&glows.instances, h, &|c| glow.slot_of(c))
    });
    frontend::Glow {
        params,
        vertices,
        atlas: glow.take_bitmap(),
    }
}

/// One quad per glow (four vertices, clockwise from the top left): the glyph's square about its
/// centre (the cell height `h`, rounded up, and a pixel more; its halo and glints inside).
/// `glyphs` gives a glyph's slot in the [`GlyphGlow`] atlas.
fn glow_vertices(
    instances: &[GlowInstance],
    h: f32,
    glyphs: &dyn Fn(char) -> Option<u32>,
) -> Vec<GlowVertex> {
    let half = h.ceil() + 1.0;
    let mut vertices = Vec::with_capacity(instances.len() * 4);
    for c in instances {
        let glyph = pack_glyph(c.glyph.and_then(glyphs), c.seed);
        let own = if c.own { 1.0 } else { 0.0 };
        for corner in [
            Vec2::new(-half, -half),
            Vec2::new(half, -half),
            Vec2::new(half, half),
            Vec2::new(-half, half),
        ] {
            vertices.push(GlowVertex {
                position: (c.center + corner).to_array(),
                local: corner.to_array(),
                cell: [c.cell.x as f32, c.cell.y as f32, c.keep, own],
                color: c.color.to_array(),
                glyph,
            });
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::atlas::{Font, GlyphAtlas};

    #[test]
    fn shader_constants_match() {
        use crate::render::lighting::{LIT, MARGIN, OCCUPIED, OPAQUE};
        let src = crate::render::shader_source!("glow");
        for (name, value) in [
            ("GLINT_PERIOD_A", GLINT_PERIODS[0]),
            ("GLINT_PERIOD_B", GLINT_PERIODS[1]),
            ("GLINT_SHARP", GLINT_SHARP),
            ("NO_GLYPH", NO_GLYPH as f32),
            ("LIT", f32::from(LIT)),
            ("OPAQUE", f32::from(OPAQUE)),
            ("OCCUPIED", f32::from(OCCUPIED)),
            ("MARGIN", MARGIN as f32),
        ] {
            assert_eq!(crate::render::shader_const(src, name), value, "{name}");
        }
        // `glint_phase`'s step per seed, the one number of the glint's math not a constant.
        assert!(src.contains("f32(seed) * 0.137036"));
    }

    fn at(center: Vec2) -> GlowInstance {
        GlowInstance {
            center,
            color: Vec4::new(1.0, 0.5, 0.25, 1.0),
            own: false,
            keep: 1.0,
            cell: IVec2::ZERO,
            glyph: None,
            seed: 0,
        }
    }

    #[test]
    fn each_glow_is_one_quad_of_its_glyphs_square() {
        let one = GlowInstance {
            cell: IVec2::new(3, 4),
            glyph: Some('k'),
            seed: 0x1_beef,
            ..at(Vec2::new(100.0, 50.0))
        };
        let altar = GlowInstance {
            own: true,
            keep: 0.5,
            ..one
        };
        let v = glow_vertices(&[one, altar], 18.0, &|_| Some(3));
        assert_eq!(v.len(), 8);
        // The glyph's square, a cell height and a pixel more: all the shader reads.
        assert_eq!(v[0].local, [-19.0, -19.0]);
        assert_eq!(v[2].position, [119.0, 69.0]);
        // Its halo and glints fit.
        let glyph_reach = 0.5 + (3.0 * glyph_glow::GLOW_SIGMA).max(glyph_glow::GLINT_RAY);
        assert!(19.0 > glyph_reach * 18.0);
        assert_eq!(v[0].cell, [3.0, 4.0, 1.0, 0.0], "the glyph's own cell");
        assert_eq!(v[4].cell, [3.0, 4.0, 0.5, 1.0], "an own halo, darkened");
        assert_eq!(v[3].color, [1.0, 0.5, 0.25, 1.0]);
        // The glyph's slot and the actor's seed, exactly.
        assert_eq!(v[0].glyph as u32, 3 << 16 | 0xbeef);
        assert_eq!(pack_glyph(None, 7) as u32, NO_GLYPH << 16 | 7);
        assert!(glow_vertices(&[], 18.0, &|_| None).is_empty());
    }

    // The glints: a moment's sparkle now and then (most of the time none), each actor's on its
    // own beat, the same at the same moment (a frozen capture).
    #[test]
    fn glints_come_and_go_out_of_step() {
        for (g, period) in GLINT_PERIODS.iter().enumerate() {
            let samples: Vec<f32> = (0..2000)
                .map(|i| glint(i as f32 * 0.01 * period, 0.3, g))
                .collect();
            let shown = samples.iter().filter(|&&v| v > 0.1).count() as f32 / 2000.0;
            assert!((0.04..0.15).contains(&shown), "glint {g} shows {shown}");
            assert!(samples.iter().any(|&v| v > 0.99), "glint {g} peaks");
            assert!(samples.iter().all(|&v| (0.0..=1.0).contains(&v)));
        }
        assert_eq!(glint(1.7, 0.4, 0), glint(1.7, 0.4, 0));
        let d = (glint_phase(1, 0) - glint_phase(2, 0)).abs();
        assert!(d.min(1.0 - d) > 0.1, "two actors out of step");
        let d = (glint_phase(1, 0) - glint_phase(1, 1)).abs();
        assert!(d.min(1.0 - d) > 0.1, "an actor's two glints out of step");
    }

    /// The layer's state, as the client holds it.
    struct Layer {
        glows: Glows,
        glow: GlyphGlow,
        font: Font,
        atlas: GlyphAtlas,
        sent: Sent,
    }

    impl Layer {
        fn new(glows: Glows) -> Self {
            Self {
                glows,
                glow: GlyphGlow::default(),
                font: Font::load().unwrap(),
                atlas: GlyphAtlas::default(),
                sent: Sent::default(),
            }
        }
    }

    /// A 22 px cell, an 18 px font, one glowing `k`.
    fn world() -> Layer {
        let mut glows = Glows {
            cell_height: 22.0,
            glyph_px: 18.0,
            ..Glows::default()
        };
        glows.push(GlowInstance {
            glyph: Some('k'),
            ..at(Vec2::new(50.0, 50.0))
        });
        Layer::new(glows)
    }

    fn packed(l: &mut Layer, resend: bool) -> frontend::Glow {
        compose(
            resend,
            &l.glows,
            &mut l.glow,
            &l.font,
            &l.atlas,
            &mut l.sent,
        )
    }

    // The glyph atlas is made when there is a cell height to make it for, never before, and
    // again only for a new glyph or a new size.
    #[test]
    fn the_glow_atlas_crosses_when_it_was_made() {
        let mut world = Layer::new(Glows::default());
        let before = packed(&mut world, false);
        assert_eq!(before.atlas, None, "no map yet: nothing rasterized");
        assert_eq!(before.vertices, Some(Vec::new()));

        let mut world = self::world();
        let first = packed(&mut world, false);
        let glow = first.atlas.expect("the atlas, with the new glyph");
        let slot = first.params.glyph_slot;
        assert!(slot > 22 * glyph_glow::SUPERSAMPLE);
        assert_eq!(glow.size, [glyph_glow::COLUMNS * slot, slot]);
        assert_eq!(glow.pixels.len() as u32, glow.size[0] * glow.size[1] * 4);
        assert_eq!(world.glow.chars, ['@', 'k']);
        let v = first.vertices.expect("the glow's quad");
        assert_eq!(v[0].glyph as u32, 1 << 16, "`k` is in the second slot");

        let idle = packed(&mut world, false);
        assert_eq!((idle.atlas, idle.vertices), (None, None));
        assert_eq!(idle.params, first.params);

        world.glows.cell_height = 44.0;
        let resized = packed(&mut world, false);
        assert!(resized.atlas.is_some() && resized.vertices.is_some());
        assert!(resized.params.glyph_slot > slot);
    }

    // #2542: the time is the parameters', so glows that stay as they were are not sent again
    // while their glints move.
    #[test]
    fn the_quads_stay_while_the_time_moves() {
        let mut world = world();
        world.glows.motion = true;
        world.glows.time = 1.0;
        let first = packed(&mut world, false);
        assert!(first.vertices.is_some());
        assert_eq!((first.params.time, first.params.motion), (1.0, 1.0));
        world.glows.time = 1.25;
        let later = packed(&mut world, false);
        assert_eq!(later.vertices, None, "the quads stay");
        assert_eq!(later.params.time, 1.25);
        world.glows.motion = false;
        let still = packed(&mut world, false);
        assert_eq!((still.params.time, still.params.motion), (0.0, 0.0));
    }

    // #2237: nothing made of the glyphs is older than the consoles' atlas.
    #[test]
    fn everything_crosses_again_when_the_atlas_was_rebuilt() {
        let mut world = world();
        let first = packed(&mut world, false);
        assert_eq!(packed(&mut world, false).atlas, None);

        (world.atlas).rebuild(&world.font.0, 18.0, &[' ', '@']);
        let again = packed(&mut world, false);
        assert!(again.atlas.is_some() && again.atlas == first.atlas);
        assert!(again.vertices.is_some() && again.vertices == first.vertices);
        let idle = packed(&mut world, false);
        assert_eq!((idle.atlas, idle.vertices), (None, None));
    }

    #[test]
    fn everything_crosses_again_when_asked() {
        let mut world = world();
        let first = packed(&mut world, false);
        let again = packed(&mut world, true);
        assert_eq!(again.atlas, first.atlas, "rasterized anew, the same");
        assert!(again.atlas.is_some());
        assert_eq!(again.vertices, first.vertices);
        let idle = packed(&mut world, false);
        assert_eq!((idle.atlas, idle.vertices), (None, None));
    }
}
