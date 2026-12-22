//! The kept picture ([`Frame::keep`](super::Frame::keep)): the scene as one frame drew it, which
//! later frames show drained of its colour, as ink on paper, and burning away as paper burns
//! ([`Frame::picture`](super::Frame::picture)).

use super::BurnField;

/// How many colours the paper chars through ([`PictureParams::tints`]).
pub const PICTURE_TINTS: usize = 4;

/// The kept picture over the scene. Each pixel's moment is the field's, read between its texels'
/// centres and put off either way by up to `fray` seconds by a noise, so the front is ragged
/// within a texel. From the time since it the pixel picks its stage: the paper with the picture's
/// ink; for `scorch` seconds before it, charring; for `flame` seconds, burning; for `cooling`, char;
/// then for `ash` seconds it crumbles away and the scene shows through. A renderer that kept no
/// picture (its graphics were lost) shows bare paper.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub params: PictureParams,
    /// The paper's colour and when it catches ([`BurnField::paper`]), when it changed.
    pub field: Option<BurnField>,
}

/// Times in seconds, colours linear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureParams {
    /// A texel of the field in framebuffer pixels, the first at the corner, and how many (a
    /// fraction too) the picture covers: a window resized since stretches the picture.
    pub texel: [f32; 2],
    pub span: [f32; 2],
    /// Now, on the field's clock.
    pub time: f32,
    /// How far the colour has drained (0 to 1).
    pub drain: f32,
    /// From when to when it turns to ink on paper, and the share of that by which patches of it
    /// lag the first.
    pub paper: [f32; 2],
    pub patchy: f32,
    /// The ink; how much of the picture's own colour it keeps; the power of the picture's
    /// brightness that gives its strength (less than 1: the dim shows too); how unevenly it lies.
    pub ink: [f32; 3],
    pub hue: f32,
    pub faint: f32,
    pub vary: f32,
    /// The most the noise puts a pixel's moment off, and how large its pieces are, in pixels.
    pub fray: f32,
    pub grain: f32,
    /// The stages.
    pub scorch: f32,
    pub flame: f32,
    pub cooling: f32,
    pub ash: f32,
    /// What the charring paper's colour is multiplied by, evenly from its start to the moment, and
    /// what is added at the very front.
    pub tints: [[f32; 3]; PICTURE_TINTS],
    pub heat: [f32; 3],
    /// The char, the glow added to it at the flames' hottest, and the share of the glow left as
    /// they go out.
    pub charcoal: [f32; 3],
    pub glow: [f32; 3],
    pub embers: f32,
}
