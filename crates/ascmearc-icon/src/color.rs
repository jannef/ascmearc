//! Colour arithmetic in linear light, and the sRGB curve at the two ends.

use crate::spec::Rgb;

/// An sRGB channel (0 to 1) as linear light.
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light (clamped to 0..1) as an sRGB byte.
pub fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// `a` at `t = 0`, `b` at `t = 1`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn scale(a: Rgb, k: f32) -> Rgb {
    a.map(|c| c * k)
}

pub fn add(a: Rgb, b: Rgb) -> Rgb {
    [0, 1, 2].map(|i| a[i] + b[i])
}

/// `a` at `t = 0`, `b` at `t = 1`, for plain numbers.
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_goes_there_and_back() {
        for byte in 0..=255u8 {
            assert_eq!(to_srgb(to_linear(f32::from(byte) / 255.0)), byte);
        }
        assert_eq!(to_srgb(7.0), 255);
        assert_eq!(to_srgb(-1.0), 0);
    }
}
