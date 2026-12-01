//! The free-glyph layer (layer 2): glyph quads at arbitrary sub-pixel positions with
//! color, alpha, and scale, for anything that moves between cells or grows beyond its cell.
//!
//! Producers push [`FreeGlyph`]s into [`FreeGlyphs`] each frame (it is emptied as the frame
//! begins, `MapPresentation::begin`).
//! [`compose`] turns them into the frame's quads (`Frame::glyphs`: four vertices a glyph, as the
//! shader takes them), which the host draws in one call, above the map grid and below the UI
//! console. Glyphs are drawn in push order.
//!
//! A glyph may **morph** into another ([`FreeGlyphs::push_morph`], [`Morph`]): the host draws
//! a shape between the two from the atlas's distance field (`render/sdf.rs`,
//! `free_glyph.wgsl`), so one glyph's strokes flow into the other's.

use super::atlas::{self, GlyphAtlas};
use crate::frontend::{self, GLYPH_CRISP, GLYPH_MORPH, GLYPH_SKY, GlyphVertex};
use crate::render::Rect;
use crate::render::color::LinearRgba;
use glam::{UVec2, Vec2};

/// One glyph on the free-glyph layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeGlyph {
    /// Framebuffer position (physical pixels) of the top-left corner of the glyph's cell at
    /// scale 1.
    pub pos: Vec2,
    pub ch: char,
    /// Linear color; alpha fades the glyph.
    pub color: LinearRgba,
    /// Scale about the cell center.
    pub scale: f32,
    /// Shear about the cell center: pixels to the right per pixel down (0 upright), so a
    /// vertical stroke leans along a slanted motion (falling rain).
    pub slant: f32,
    /// Rotation about the cell center, in radians, clockwise on screen (y down): a missile's
    /// glyph turned along its flight.
    pub turn: f32,
}

impl FreeGlyph {
    /// Whether the glyph sits exactly on the pixel grid, unscaled and upright, so it can be drawn
    /// 1:1.
    pub fn is_crisp(&self) -> bool {
        self.scale == 1.0 && self.slant == 0.0 && self.turn == 0.0 && self.pos == self.pos.round()
    }
}

/// A glyph drawn in horizontal colour bands, top first (a composite animated thing): the glyph's
/// own colour is the first band, `more` the next `count - 1`. The bands lie over the rows a capital
/// letter covers; `drift` (in band heights) moves the borders between them up or down, never past
/// the glyph's top or bottom band.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bands {
    pub more: [LinearRgba; 3],
    /// How many bands, the first included: fewer than 2 draws the glyph in one colour.
    pub count: u8,
    pub drift: f32,
}

impl Bands {
    /// One colour: the glyph's.
    pub const NONE: Bands = Bands {
        more: [LinearRgba::NONE; 3],
        count: 0,
        drift: 0.0,
    };
}

/// A glyph on its way to being another: the shape between [`FreeGlyph::ch`] and `into`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Morph {
    /// The glyph it becomes.
    pub into: char,
    /// How far it is: 0 draws the glyph itself, exactly as [`FreeGlyphs::push`] does, 1 draws
    /// `into` as exactly; outside that it is clamped. The colour does not morph: the caller
    /// blends [`FreeGlyph::color`] as it likes.
    pub t: f32,
}

/// One pushed glyph: how it is coloured, where it may show, and what it morphs into.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pushed {
    glyph: FreeGlyph,
    bands: Bands,
    under_sky: bool,
    morph: Option<Morph>,
}

impl Pushed {
    fn plain(glyph: FreeGlyph) -> Self {
        Self {
            glyph,
            bands: Bands::NONE,
            under_sky: false,
            morph: None,
        }
    }
}

/// The cells under the open sky, for glyphs drawn only there ([`FreeGlyphs::push_under_sky`]):
/// the title scene's clouds, cut off pixel by pixel where they drift behind the land
/// (`render/title/`, a mask of a cell a pixel).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyMask {
    /// Framebuffer position (physical pixels) of the top-left corner of cell (0, 0).
    pub origin: Vec2,
    /// Cell size in physical pixels.
    pub cell: Vec2,
    /// Columns and rows of `open`.
    pub size: UVec2,
    /// Row-major: whether the cell is under the open sky. Everything outside is not.
    pub open: Vec<bool>,
}

/// The glyphs to draw this frame, in order, and where they may appear.
#[derive(Debug, Default)]
pub struct FreeGlyphs {
    glyphs: Vec<Pushed>,
    /// How many glyphs are of the first part ([`FreeGlyphs::split`]); `None`: all of them.
    first: Option<usize>,
    /// Framebuffer rectangle outside of which nothing is drawn.
    pub clip: Rect,
    /// Where glyphs drawn only under the sky may appear (the title scene's).
    pub sky: SkyMask,
}

impl FreeGlyphs {
    /// Empties the layer for a new frame's glyphs; the clip and the sky stay.
    pub fn clear(&mut self) {
        self.glyphs.clear();
        self.first = None;
    }

    /// Ends the first part: the glyphs pushed so far are drawn under the particles of the
    /// layer `over`, the ones pushed from here on over them (the standing flames and the spell
    /// effects' own glyphs; docs/design/particles.md, 9.1).
    pub fn split(&mut self) {
        self.first = Some(self.glyphs.len());
    }

    pub fn push(&mut self, glyph: FreeGlyph) {
        self.glyphs.push(Pushed::plain(glyph));
    }

    /// Pushes `glyph` drawn only over the cells [`FreeGlyphs::sky`] has open, pixel by pixel.
    pub fn push_under_sky(&mut self, glyph: FreeGlyph) {
        self.glyphs.push(Pushed {
            under_sky: true,
            ..Pushed::plain(glyph)
        });
    }

    /// Pushes `glyph` drawn in `bands`.
    pub fn push_banded(&mut self, glyph: FreeGlyph, bands: Bands) {
        self.glyphs.push(Pushed {
            bands,
            ..Pushed::plain(glyph)
        });
    }

    /// Pushes `glyph` as the shape between it and another glyph (`morph`).
    pub fn push_morph(&mut self, glyph: FreeGlyph, morph: Morph) {
        self.glyphs.push(Pushed {
            morph: Some(morph),
            ..Pushed::plain(glyph)
        });
    }
}

/// What [`compose`] last put in a frame, so the next carries only what differs.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    /// The glyphs of the last quads, and the atlas they were made for (its revision: the
    /// quads name its slots and are as large as its cell).
    glyphs: Option<(Vec<Pushed>, u32)>,
    /// The last sky mask's size and cells.
    sky: (UVec2, Vec<bool>),
}

/// Packs the layer for the frame (`Frame::glyphs`): the shader parameters, and the quads and
/// the sky mask when they changed, or all of it when the host asked again (`resend`). The
/// quads cross again when the atlas was rebuilt too, whatever its cell size: they name its
/// slots (#2237). A step of `Client::frame`, after the map's presentation has pushed its glyphs.
pub(crate) fn compose(
    resend: bool,
    free: &FreeGlyphs,
    atlas: &GlyphAtlas,
    sent: &mut Sent,
) -> frontend::FreeGlyphs {
    let params = frontend::FreeGlyphParams {
        clip_min: free.clip.min.to_array(),
        clip_max: free.clip.max.to_array(),
        cell_size: atlas.cell.as_vec2().to_array(),
        atlas_columns: atlas.columns,
        supersample: atlas::SUPERSAMPLE,
        ink: atlas.cap.to_array(),
        sky_origin: free.sky.origin.to_array(),
        sky_cell: free.sky.cell.max(Vec2::ONE).to_array(),
        sdf_cell: atlas.sdf_cell.as_vec2().to_array(),
        sdf_scale: atlas.sdf_scale,
    };
    let sky = (resend || sent.sky.0 != free.sky.size || sent.sky.1 != free.sky.open).then(|| {
        sent.sky.0 = free.sky.size;
        sent.sky.1.clone_from(&free.sky.open);
        let size = [free.sky.size.x.max(1), free.sky.size.y.max(1)];
        let mut pixels: Vec<u8> = (free.sky.open.iter())
            .map(|&open| if open { 255 } else { 0 })
            .collect();
        pixels.resize((size[0] * size[1]) as usize, 0);
        frontend::Bitmap { size, pixels }
    });
    let built = atlas.revision();
    let same = (sent.glyphs.as_ref()).is_some_and(|(g, of)| *g == free.glyphs && *of == built);
    let vertices = (resend || !same).then(|| {
        let (glyphs, of) = sent.glyphs.get_or_insert_default();
        glyphs.clone_from(&free.glyphs);
        *of = built;
        glyph_vertices(&free.glyphs, atlas.cell.as_vec2(), |c| atlas.glyph(c))
    });
    frontend::FreeGlyphs {
        params,
        vertices,
        split: free.first.unwrap_or(free.glyphs.len()) as u32,
        sky,
    }
}

/// One quad per glyph: four vertices, clockwise from the top left.
fn glyph_vertices(glyphs: &[Pushed], cell: Vec2, slot: impl Fn(char) -> u16) -> Vec<GlyphVertex> {
    let mut vertices = Vec::with_capacity(glyphs.len() * 4);
    for pushed in glyphs {
        let (g, b) = (&pushed.glyph, &pushed.bands);
        let size = cell * g.scale;
        let min = g.pos + (cell - size) * 0.5;
        let max = min + size;
        let middle = (min.y + max.y) * 0.5;
        let center = (min + max) * 0.5;
        let turn = Vec2::from_angle(g.turn);
        // A morph at an end is the glyph at that end, drawn as any other.
        let (ch, morph) = match pushed.morph {
            Some(m) if m.t >= 1.0 => (m.into, None),
            Some(m) if m.t > 0.0 => (g.ch, Some(m)),
            _ => (g.ch, None),
        };
        let flags = if g.is_crisp() { GLYPH_CRISP } else { 0 }
            | if pushed.under_sky { GLYPH_SKY } else { 0 }
            | if morph.is_some() { GLYPH_MORPH } else { 0 };
        let count = u32::from(b.count.min(4));
        let glyph = [u32::from(slot(ch)), flags, count, b.drift.to_bits()];
        let morph = morph.map_or([0; 2], |m| [u32::from(slot(m.into)), m.t.to_bits()]);
        for (corner, local) in [
            (Vec2::new(min.x, min.y), Vec2::ZERO),
            (Vec2::new(max.x, min.y), Vec2::new(cell.x, 0.0)),
            (Vec2::new(max.x, max.y), cell),
            (Vec2::new(min.x, max.y), Vec2::new(0.0, cell.y)),
        ] {
            let x = corner.x + g.slant * (corner.y - middle);
            let at = center + turn.rotate(Vec2::new(x, corner.y) - center);
            vertices.push(GlyphVertex {
                position: at.to_array(),
                local: local.to_array(),
                color: g.color.to_f32_array(),
                glyph,
                bands: b.more.map(|color| color.to_f32_array()),
                morph,
            });
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_constants_match() {
        let src = crate::render::shader_source!("free_glyph");
        assert_eq!(
            crate::render::shader_const(src, "CRISP"),
            GLYPH_CRISP as f32
        );
        assert_eq!(crate::render::shader_const(src, "SKY"), GLYPH_SKY as f32);
        assert_eq!(
            crate::render::shader_const(src, "MORPH"),
            GLYPH_MORPH as f32
        );
        // The distance field's encoding, as `render/sdf.rs` writes it (the engine's `sdf.wgsl`,
        // which the free glyphs and the console share).
        let sdf = crate::render::shader_source!("sdf");
        assert_eq!(
            crate::render::shader_const(sdf, "SDF_EDGE"),
            frontend::SDF_EDGE
        );
        assert_eq!(
            crate::render::shader_const(sdf, "SDF_RANGE"),
            frontend::SDF_RANGE
        );
    }

    #[test]
    fn a_morph_carries_its_second_slot_and_its_ends_are_plain_glyphs() {
        let slot = |c: char| if c == '%' { 7 } else { 3 };
        let quad = |t: f32| {
            let pushed = Pushed {
                morph: Some(Morph { into: '%', t }),
                ..Pushed::plain(glyph(Vec2::ZERO, 1.0))
            };
            let v = glyph_vertices(&[pushed], Vec2::new(10.0, 20.0), slot);
            assert!(
                v.iter()
                    .all(|c| (c.glyph, c.morph) == (v[0].glyph, v[0].morph))
            );
            (v[0].glyph, v[0].morph)
        };
        let flags = GLYPH_CRISP | GLYPH_MORPH;
        assert_eq!(quad(0.25), ([3, flags, 0, 0], [7, 0.25f32.to_bits()]));
        // At its ends, and past them, it is the one glyph or the other, with no morph.
        assert_eq!(quad(0.0), ([3, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(quad(-1.0), ([3, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(quad(1.0), ([7, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(quad(f32::NAN), ([3, GLYPH_CRISP, 0, 0], [0, 0]));
        assert_eq!(
            glyph_vertices(&[Pushed::plain(glyph(Vec2::ZERO, 1.0))], Vec2::ONE, slot)[0].morph,
            [0; 2]
        );
    }

    fn glyph(pos: Vec2, scale: f32) -> FreeGlyph {
        FreeGlyph {
            pos,
            ch: '@',
            color: LinearRgba::WHITE,
            scale,
            slant: 0.0,
            turn: 0.0,
        }
    }

    #[test]
    fn crisp_only_on_whole_pixels_at_scale_one() {
        assert!(glyph(Vec2::new(10.0, 20.0), 1.0).is_crisp());
        assert!(!glyph(Vec2::new(10.5, 20.0), 1.0).is_crisp());
        assert!(!glyph(Vec2::new(10.0, 20.0), 1.1).is_crisp());
        let turned = FreeGlyph {
            turn: 0.5,
            ..glyph(Vec2::new(10.0, 20.0), 1.0)
        };
        assert!(!turned.is_crisp());
    }

    #[test]
    fn turned_quads_rotate_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let g = FreeGlyph {
            turn: std::f32::consts::FRAC_PI_2,
            ..glyph(Vec2::new(100.0, 40.0), 1.0)
        };
        let v = glyph_vertices(&[Pushed::plain(g)], cell, |_| 3);
        // A quarter turn clockwise (y down): the top-left corner swings to the top right.
        let near =
            |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3;
        assert!(near(v[0].position, [115.0, 45.0]), "{:?}", v[0]);
        assert!(near(v[2].position, [95.0, 55.0]), "{:?}", v[2]);
    }

    #[test]
    fn scaled_quads_grow_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let v = glyph_vertices(
            &[Pushed::plain(glyph(Vec2::new(100.0, 40.0), 1.5))],
            cell,
            |_| 3,
        );
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].position, [97.5, 35.0]);
        assert_eq!(v[2].position, [112.5, 65.0]);
        // The corners' places in the cell are the cell's, whatever the scale.
        assert_eq!((v[0].local, v[2].local), ([0.0, 0.0], [10.0, 20.0]));
        assert_eq!(v[0].glyph, [3, 0, 0, 0]);
    }

    #[test]
    fn slanted_quads_lean_about_the_cell_center() {
        let cell = Vec2::new(10.0, 20.0);
        let g = FreeGlyph {
            slant: -0.25,
            ..glyph(Vec2::new(100.0, 40.0), 1.0)
        };
        assert!(!g.is_crisp());
        let v = glyph_vertices(&[Pushed::plain(g)], cell, |_| 3);
        // The top leans right, the bottom left: a stroke falling down and to the left.
        assert_eq!(v[0].position, [102.5, 40.0]);
        assert_eq!(v[1].position, [112.5, 40.0]);
        assert_eq!(v[2].position, [107.5, 60.0]);
        assert_eq!(v[3].position, [97.5, 60.0]);
    }

    #[test]
    fn banded_glyphs_carry_their_colours_on_every_vertex() {
        let red = LinearRgba::rgb(1.0, 0.0, 0.0);
        let bands = Bands {
            more: [red, LinearRgba::rgb(0.0, 0.0, 1.0), LinearRgba::NONE],
            count: 3,
            drift: 0.25,
        };
        let plain = glyph(Vec2::ZERO, 1.0);
        let v = glyph_vertices(
            &[
                Pushed::plain(plain),
                Pushed {
                    bands,
                    under_sky: true,
                    ..Pushed::plain(plain)
                },
            ],
            Vec2::new(10.0, 20.0),
            |_| 3,
        );
        assert_eq!(v.len(), 8);
        assert_eq!(v[0].glyph[2], 0, "one colour");
        let flags = GLYPH_CRISP | GLYPH_SKY;
        assert_eq!(v[7].glyph, [3, flags, 3, 0.25f32.to_bits()]);
        assert_eq!(v[4].bands[1], LinearRgba::rgb(0.0, 0.0, 1.0).to_f32_array());
    }

    /// The layer's state, as the client holds it.
    #[derive(Default)]
    struct Layer {
        free: FreeGlyphs,
        atlas: GlyphAtlas,
        sent: Sent,
    }

    /// The layer with one glyph pushed.
    fn world() -> Layer {
        let mut layer = Layer::default();
        layer.free.push(glyph(Vec2::ZERO, 1.0));
        layer
    }

    fn packed(layer: &mut Layer, resend: bool) -> frontend::FreeGlyphs {
        compose(resend, &layer.free, &layer.atlas, &mut layer.sent)
    }

    #[test]
    fn the_quads_and_the_sky_cross_when_they_changed() {
        let mut world = world();
        let first = packed(&mut world, false);
        assert_eq!(first.vertices.map(|v| v.len()), Some(4));
        // The host starts with one closed cell, which is what no rain leaves.
        assert_eq!(first.sky, None);
        let idle = packed(&mut world, false);
        assert_eq!((idle.vertices, idle.sky), (None, None));

        let free = &mut world.free;
        free.sky.size = UVec2::new(2, 1);
        free.sky.open = vec![true, false];
        free.glyphs.clear();
        let next = packed(&mut world, false);
        assert_eq!(next.vertices, Some(Vec::new()), "an empty layer says so");
        let sky = next.sky.expect("the new mask");
        assert_eq!((sky.size, sky.pixels), ([2, 1], vec![255, 0]));
    }

    #[test]
    fn the_split_is_where_the_first_part_ended() {
        let mut world = world();
        assert_eq!(packed(&mut world, false).split, 1, "unsplit: every glyph");
        world.free.split();
        world.free.push(glyph(Vec2::ONE, 1.0));
        assert_eq!(packed(&mut world, false).split, 1);
        // An idle frame says it again, and a new frame starts unsplit.
        let idle = packed(&mut world, false);
        assert_eq!((idle.vertices, idle.split), (None, 1));
        world.free.clear();
        assert_eq!(packed(&mut world, false).split, 0);
    }

    // #2237: an atlas built again may have every glyph in another slot, though its cells are
    // as large as they were (the Mods screen's Apply: other content, other glyphs).
    #[test]
    fn the_quads_cross_again_when_the_atlas_was_rebuilt() {
        let font = atlas::Font::load().unwrap();
        let mut world = world();
        let build = |world: &mut Layer, chars: &[char]| {
            world.atlas.rebuild(&font.0, 18.0, chars);
            (world.atlas.cell, world.atlas.glyph('@'))
        };
        let (cell, slot) = build(&mut world, &[' ', '@']);
        let first = packed(&mut world, false).vertices.expect("the first quads");
        assert_eq!(first[0].glyph[0], u32::from(slot));
        assert_eq!(packed(&mut world, false).vertices, None);

        let (same_cell, moved) = build(&mut world, &[' ', '#', '@']);
        assert_eq!(same_cell, cell);
        assert_ne!(moved, slot);
        let again = packed(&mut world, false)
            .vertices
            .expect("the quads, for the new slots");
        assert_eq!(again[0].glyph[0], u32::from(moved));
        assert_eq!(packed(&mut world, false).vertices, None);
    }

    #[test]
    fn everything_crosses_again_when_asked() {
        let mut world = world();
        packed(&mut world, false);
        let again = packed(&mut world, true);
        assert_eq!(again.vertices.map(|v| v.len()), Some(4));
        let sky = again.sky.expect("the mask, though it is as it was");
        assert_eq!((sky.size, sky.pixels), ([1, 1], vec![0]));
        let idle = packed(&mut world, false);
        assert_eq!((idle.vertices, idle.sky), (None, None));
    }
}
