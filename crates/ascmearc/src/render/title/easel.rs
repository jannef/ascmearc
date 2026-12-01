//! The measures of a painting on a window, and the small helpers every part of it uses.

use ascmearc_core::color::Rgb;
use ascmearc_core::content::TitleCanvas as Canvas;
use glam::{IVec2, Vec2, Vec3};

/// The glyph of `glyphs` at `t` of the way through them (0 the first, 1 the last).
pub fn nth(glyphs: &str, t: f32) -> char {
    let n = glyphs.chars().count();
    let i = ((t.clamp(0.0, 1.0) * n as f32) as usize).min(n.saturating_sub(1));
    glyphs.chars().nth(i).unwrap_or(' ')
}

/// A content colour as linear light.
pub fn lin(c: Rgb) -> Vec3 {
    let c = crate::render::color::LinearRgba::from_srgb_u8(c.r, c.g, c.b);
    Vec3::new(c.red, c.green, c.blue)
}

/// The measures of a painting on a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Easel {
    /// The window, in pixels.
    pub window: Vec2,
    /// A cell of the UI, in pixels: a free glyph at scale 1.
    pub cell: Vec2,
    /// A dab's size against that cell.
    pub scale: f32,
    /// From one dab to the next, in pixels.
    pub pitch: Vec2,
    /// The span: what heights and sizes are measured in, in pixels.
    pub span: f32,
}

impl Easel {
    pub fn new(canvas: &Canvas, window: Vec2, cell: Vec2) -> Self {
        let window = window.max(Vec2::ONE);
        let cell = cell.max(Vec2::ONE);
        let scale = (window.x / canvas.columns / cell.x).clamp(canvas.scale[0], canvas.scale[1]);
        Self {
            window,
            cell,
            scale,
            pitch: cell * scale * Vec2::from(canvas.pitch),
            span: window.x.min(window.y * canvas.widest),
        }
    }

    /// The pixel at `at`: across as a share of the width, up from the bottom in spans.
    pub fn place(&self, at: [f32; 2]) -> Vec2 {
        Vec2::new(at[0] * self.window.x, self.window.y - at[1] * self.span)
    }

    /// How high the pixel row `y` is, in spans.
    pub fn up(&self, y: f32) -> f32 {
        (self.window.y - y) / self.span
    }

    /// The lattice's columns and rows: the window and a dab more on every side.
    pub fn lattice(&self) -> IVec2 {
        (self.window / self.pitch).ceil().as_ivec2() + 2
    }
}
