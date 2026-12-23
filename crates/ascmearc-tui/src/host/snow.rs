//! The snow on the terminal's map: flat, where `console.wgsl` draws it per pixel.

use super::compose::linear;
use super::shade::{CellLight, LUMA};
use glam::Vec3;

/// Snow lies whole from this deep, in cm; thinner, it lies in patches. Mirrored in
/// `console.wgsl`, which draws the patches.
const SNOW_WHOLE: f32 = 4.0;
/// What of a buried glyph's own colour the deepest snow leaves. Mirrored in `console.wgsl`.
const SNOW_TRACE: f32 = 0.3;
/// A glyph the snow leaves whole turns dark when its luminance passes this share of the snow's
/// (from 0.8 of that, smoothly), to [`SNOW_INK`] of the snow's. Mirrored in `console.wgsl`.
const SNOW_CONTRAST: f32 = 0.4;
const SNOW_INK: f32 = 0.12;
/// Snow trodden firm takes its colour times this, greyer, a little bluer, and darker, as it
/// packs; and it covers the ground as its water would fresh, up to this many times its depth.
/// Mirrored in `console.wgsl`.
const TRODDEN_TINT: [f32; 3] = [0.70, 0.74, 0.82];
const TRODDEN_COVER: f32 = 4.5;

/// The snow on a cell, flat (the shader draws it per pixel, in `console.wgsl`'s fragment): the
/// linear `fg` and `bg` under `snow`, the cell's bytes of it (`Cells::ground`: depth in 2 mm;
/// 0 for a glyph standing out of it, 1 to 254 how deeply it is buried, 255 left whole; how far
/// it is packed, which buries a glyph as deep and covers as its water would fresh), and under
/// `stain`, its last four bytes (the blood and char over all: their sRGB colour and the share they
/// hide), lit by `light` (`None`: remembered), with the snow's colour in full light and in shade
/// `white`.
pub fn snowed(
    fg: Vec3,
    bg: Vec3,
    snow: [u8; 3],
    stain: &[u8],
    light: Option<CellLight>,
    white: [Vec3; 2],
) -> (Vec3, Vec3) {
    let [color, shade] = white;
    let trodden = f32::from(snow[2]) / 255.0;
    let (over, share) = (linear(stain).map(f32::sqrt), f32::from(stain[3]) / 255.0);
    let stained = |c: Vec3| c.map(f32::sqrt).lerp(over, share).map(|c| c * c);
    let snow_white = match light {
        Some(light) => shade.lerp(color, smooth(light.rgb.dot(LUMA) / 0.25)),
        None => Vec3::splat(shade.dot(LUMA)).lerp(shade, 0.5) * 0.1,
    } * Vec3::ONE.lerp(Vec3::from(TRODDEN_TINT), trodden);
    let snow_white = stained(snow_white);
    let cover = 1.0 + (TRODDEN_COVER - 1.0) * trodden;
    let lies = (f32::from(snow[0]) * 0.2 * cover / SNOW_WHOLE).min(1.0);
    let fg = match snow[1] {
        0 | 255 => {
            let ink = fg.dot(LUMA).max(1e-4);
            let luma = snow_white.dot(LUMA);
            let dark = smooth((ink / (SNOW_CONTRAST * luma) - 0.8) / 0.2);
            fg.lerp(fg * (SNOW_INK * luma / ink), dark * lies)
        }
        buried => {
            let under = if light.is_some() {
                stained(shade)
            } else {
                snow_white
            };
            let buried = (f32::from(buried - 1) / 253.0).max(trodden);
            fg.lerp(under, buried * (1.0 - SNOW_TRACE) * lies)
        }
    };
    (fg, stained(bg).lerp(snow_white, lies))
}

/// WGSL's `smoothstep(0.0, 1.0, x)`.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_constants_match() {
        let src = include_str!("../../../ascmearc-render/src/console.wgsl");
        let [r, g, b] = TRODDEN_TINT;
        for line in [
            format!("const SNOW_WHOLE: f32 = {SNOW_WHOLE:?};"),
            format!("const SNOW_TRACE: f32 = {SNOW_TRACE:?};"),
            format!("const SNOW_CONTRAST: f32 = {SNOW_CONTRAST:?};"),
            format!("const SNOW_INK: f32 = {SNOW_INK:?};"),
            format!("const TRODDEN_TINT: vec3<f32> = vec3({r:.2}, {g:.2}, {b:.2});"),
            format!("const TRODDEN_COVER: f32 = {TRODDEN_COVER:?};"),
        ] {
            assert!(src.lines().any(|l| l == line), "the shader has no `{line}`");
        }
    }
}
