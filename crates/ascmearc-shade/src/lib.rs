// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! A colour under the map's light on the CPU: the one shading the client (the death scene's
//! sheet, `FreeGlyph::resolved`) and the terminal host (`crates/ascmearc-tui`) both use, kept
//! out of the engine's seam (docs/design/tui-client.md §4), and the snow over it ([`snowed`]).
//! Mirrored on the GPU in `lighting.wgsl` and `console.wgsl`: change both together.

use glam::{IVec2, Vec3};

/// Lowest exposure (linear) of visible terrain, so dim cells stay readable and a little brighter
/// than remembered terrain. Mirrored in `lighting.wgsl`.
pub const TERRAIN_FLOOR: f32 = 0.12;
/// Overbright light brightens a surface by at most this fraction of its base color, approached
/// smoothly. Mirrored in `lighting.wgsl`.
pub const OVERBRIGHT: f32 = 0.6;
/// Overbright light also shows as a faint glow of its own color on the surface, at most this much
/// (linear), so strongly lit floors pool with the light's color where surfaces are already at
/// their brightest. Mirrored in `lighting.wgsl`.
pub const GLOW: f32 = 0.03;
/// Linear-light luma weights (Rec. 709). Mirrored in `lighting.wgsl`.
pub const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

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

/// The sky's diffuse light on open ground against the direct beam's. Mirrored in
/// `compose_light.wgsl`.
pub const DIFFUSE: f32 = 0.1;

/// The light of a solid cell, which has none of its own: the brightest open cell's seen beside a
/// face it shows the viewer, who is `toward` it, or, with no such face, beyond the corner of the
/// room they stand in; with none, no light, in its `own` saturation. `open` is the light of the
/// open cell in sight that many cells from it. Mirrored in `compose_light.wgsl`'s `compose`.
pub fn solid_light(
    own: f32,
    toward: IVec2,
    open: impl Fn(IVec2) -> Option<CellLight>,
) -> CellLight {
    let toward = toward.signum();
    let (dx, dy) = (toward.with_y(0), toward.with_x(0));
    let (x, y) = (open(dx).is_some(), open(dy).is_some());
    let beside = (-1..=1).flat_map(|k| [(x, dx.with_y(k)), (y, dy.with_x(k))]);
    (beside.chain([(!x && !y, toward)]))
        .filter_map(|(shown, d)| open(d).filter(|_| shown))
        .max_by(|a, b| a.rgb.dot(LUMA).total_cmp(&b.rgb.dot(LUMA)))
        .unwrap_or(CellLight {
            saturation: own,
            ..CellLight::DARK
        })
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

/// Snow lies whole from this deep, in cm; thinner, it lies in patches. Mirrored in
/// `console.wgsl`, which draws the patches.
pub const SNOW_WHOLE: f32 = 4.0;
/// What of a buried glyph's own colour the deepest snow leaves. Mirrored in `console.wgsl`.
pub const SNOW_TRACE: f32 = 0.3;
/// A glyph the snow leaves whole turns dark when its luminance passes this share of the snow's
/// (from 0.8 of that, smoothly), to [`SNOW_INK`] of the snow's. Mirrored in `console.wgsl`.
pub const SNOW_CONTRAST: f32 = 0.4;
pub const SNOW_INK: f32 = 0.12;
/// Snow trodden firm takes its colour times this, greyer, a little bluer, and darker, as it
/// packs; and it covers the ground as its water would fresh, up to this many times its depth.
/// Mirrored in `console.wgsl`.
pub const TRODDEN_TINT: [f32; 3] = [0.70, 0.74, 0.82];
pub const TRODDEN_COVER: f32 = 4.5;

/// The snow on a cell, flat (the shader draws it per pixel, in `console.wgsl`'s fragment): the
/// linear `fg` and `bg` under `snow`, the cell's bytes of it (`Cells::ground`: depth in 2 mm;
/// 0 for a glyph standing out of it, 1 to 254 how deeply it is buried, 255 left whole; how far
/// it is packed, which buries a glyph as deep and covers as its water would fresh), lit by
/// `light` (`None`: remembered), with the snow's colour in full light and in shade `white`.
pub fn snowed(
    fg: Vec3,
    bg: Vec3,
    snow: [u8; 3],
    light: Option<CellLight>,
    white: [Vec3; 2],
) -> (Vec3, Vec3) {
    let [color, shade] = white;
    let trodden = f32::from(snow[2]) / 255.0;
    let snow_white = match light {
        Some(light) => shade.lerp(color, smooth(light.rgb.dot(LUMA) / 0.25)),
        None => Vec3::splat(shade.dot(LUMA)).lerp(shade, 0.5) * 0.1,
    } * Vec3::ONE.lerp(Vec3::from(TRODDEN_TINT), trodden);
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
            let under = if light.is_some() { shade } else { snow_white };
            let buried = (f32::from(buried - 1) / 253.0).max(trodden);
            fg.lerp(under, buried * (1.0 - SNOW_TRACE) * lies)
        }
    };
    (fg, bg.lerp(snow_white, lies))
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
}
