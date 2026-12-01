//! [`Frame`]: what the client asks its host to show and do after one frame.
//!
//! The layers, bottom to top: [`Frame::map`] (lit by [`Frame::light`]), the glow's halos
//! ([`Frame::glow`]), the particles ([`Frame::particles`]) about the free glyphs
//! ([`Frame::glyphs`]), the glow's glints, the
//! tint ([`Post::tint`]), and [`Frame::ui`]; bloom over them all ([`Post::bloom`]).
//!
//! It grows field by field as the layers move across the seam (`docs/dev/client.md`, "The
//! plan"): a field is added in the change that makes the host read it from here, never before.
//! Positions and sizes are in framebuffer pixels, colours linear RGBA, as the shaders take them.

use super::layers::{Atlas, Console, GridAnims, Light};
use super::particles::Particles;
use super::quads::{FreeGlyphs, Glow};
use std::path::PathBuf;

/// One frame of the client, for the host to present.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// The glyph atlas both consoles read, when it changed (a new font size, display scale, or
    /// glyph set).
    pub atlas: Option<Atlas>,
    /// The animation table both consoles read, when it changed.
    pub anims: Option<Box<GridAnims>>,
    /// The map grid: the bottom layer, lit by [`Frame::light`].
    pub map: Console,
    /// The map's visual light, when it changed.
    pub light: Option<Light>,
    /// The glow: the glowing glyphs' halos over the map, and their glints over
    /// [`Frame::glyphs`].
    pub glow: Glow,
    /// The particles: over the glow's halos, about the free glyphs' first part (those of the
    /// layer `under` beneath it, those of `over` above it).
    pub particles: Particles,
    /// The free glyphs: over the map and the glow's halos, under the tint.
    pub glyphs: FreeGlyphs,
    /// The UI console: the top layer, over the tint.
    pub ui: Console,
    /// The post-processing over the layers.
    pub post: Post,
    /// The client is done (the player quit, or the host asked with
    /// [`InputEvent::CloseRequested`](super::InputEvent::CloseRequested)): the host closes the
    /// window and ends the process. The client has saved what it had to.
    pub quit: bool,
    /// Asked in a frame to be saved: the host writes that frame's picture to the path, and
    /// ends the process after the last one (`--capture`'s one picture, `--clip`'s frames).
    pub capture: Option<CaptureRequest>,
    /// Asks the host to measure how fast its GPU blends particles. It answers in a later
    /// frame's input with [`InputEvent::FillMeasured`](super::InputEvent::FillMeasured),
    /// within a few seconds, having measured over several frames without holding any back; a
    /// host that lost its graphics meanwhile never answers (it sends
    /// [`InputEvent::Gpu`](super::InputEvent::Gpu) again).
    pub measure_fill: bool,
}

/// Post-processing settings for a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Post {
    /// Bloom (on an HDR target) for colours brighter than 1: the `glow` effect switch.
    pub bloom: bool,
    /// The screen tint over the map, under the UI console; `None` when nothing shows.
    pub tint: Option<Tint>,
}

/// A colour laid over a rectangle of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    /// Where it shows: the map viewport.
    pub clip: Rect,
    /// Linear RGBA, not premultiplied; alpha above 0.
    pub color: [f32; 4],
}

/// A rectangle in framebuffer pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

/// A request to save the frame's picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureRequest {
    /// The PNG file to write.
    pub path: PathBuf,
    /// The last picture asked for: the run ends once it is saved.
    pub last: bool,
}
