//! A colour under the map's light, on the CPU. Mirrored on the
//! GPU in `lighting.wgsl`: change both together.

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
/// Linear-light luma weights (Rec. 709). Mirrored in `light_table.wgsl`.
pub const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);

/// The light one cell is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellLight {
    /// Red, green, blue light: 1.0 = fully lit (the base color), more = overbright.
    pub rgb: Vec3,
    /// Color saturation: 1 = full color, 0 = monochrome.
    pub saturation: f32,
}

impl CellLight {
    pub const DARK: CellLight = CellLight {
        rgb: Vec3::ZERO,
        saturation: 1.0,
    };
}

/// The sky's diffuse light on open ground against the direct beam's. Mirrored in
/// `compose_light.wgsl`.
pub const DIFFUSE: f32 = 0.1;

/// The light of a solid cell, which has none of its own: the brightest open cell's seen before the
/// faces it shows the viewer, who is `toward` it; with none, no light, in its `own` saturation.
/// `open` is the light of the open cell in sight that many cells from it, and `blocks` whether
/// that one stops light. Mirrored in `compose_light.wgsl`'s `compose` and `faces`.
pub fn solid_light(
    own: f32,
    toward: IVec2,
    open: impl Fn(IVec2) -> Option<CellLight>,
    blocks: impl Fn(IVec2) -> bool,
) -> CellLight {
    let faces = |d: IVec2| {
        let (x, y) = (blocks(d.with_y(0)), blocks(d.with_x(0)));
        d * IVec2::new((!x || y).into(), (!y || x).into())
    };
    let dark = CellLight {
        saturation: own,
        ..CellLight::DARK
    };
    (0..9)
        .map(|k| IVec2::new(k % 3 - 1, k / 3 - 1))
        .filter(|&d| toward.signum().dot(faces(d)) > 0)
        .filter_map(open)
        .fold(dark, |best, near| {
            if near.rgb.dot(LUMA) > best.rgb.dot(LUMA) {
                near
            } else {
                best
            }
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
/// channel, plus the overbright [`GLOW`] in the light's hue, desaturated. Mirrored in
/// `lighting.wgsl`.
pub fn shade(color: Vec3, light: CellLight, floor: f32) -> Vec3 {
    let [r, g, b] = light.rgb.to_array();
    let peak = light.rgb.max_element();
    let glow = if peak > 1.0 {
        light.rgb / peak * (GLOW * knee(peak))
    } else {
        Vec3::ZERO
    };
    let lit = color * Vec3::new(exposure(r, floor), exposure(g, floor), exposure(b, floor)) + glow;
    Vec3::splat(lit.dot(LUMA)).lerp(lit, light.saturation)
}

#[cfg(test)]
mod tests {
    use super::super::light::{HALF_UP, TIP_STEPS};
    use super::*;

    #[test]
    fn shader_constants_match() {
        let lighting = include_str!("../../../ascmearc-render/src/lighting.wgsl");
        let table = include_str!("../../../ascmearc-render/src/light_table.wgsl");
        let compose = include_str!("../../../ascmearc-render/src/compose_light.wgsl");
        let bytes = include_str!("../../../ascmearc-render/src/bytes.rs");
        let [r, g, b] = LUMA.to_array();
        for (src, line) in [
            (
                lighting,
                format!("const TERRAIN_FLOOR: f32 = {TERRAIN_FLOOR:?};"),
            ),
            (lighting, format!("const OVERBRIGHT: f32 = {OVERBRIGHT:?};")),
            (lighting, format!("const GLOW: f32 = {GLOW:?};")),
            (bytes, format!("const TIP_STEPS: f32 = {TIP_STEPS}.0;")),
            (compose, format!("const HALF_UP: f32 = {HALF_UP:?};")),
            (
                table,
                format!("const LUMA: vec3<f32> = vec3({r}, {g}, {b});"),
            ),
            (compose, format!("const DIFFUSE: f32 = {DIFFUSE:?};")),
        ] {
            assert!(src.lines().any(|l| l == line), "the shader has no `{line}`");
        }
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
    }
}
