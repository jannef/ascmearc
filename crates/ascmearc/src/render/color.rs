//! The client's colour: linear RGB with alpha, as the frame carries colours and the shaders
//! take them (`docs/dev/client.md`). Content colours are sRGB bytes (`ascmearc_core::Rgb`) and
//! become linear here, on the way to a layer.

/// A colour in linear RGB with straight alpha. A channel may be over 1: an emissive colour,
/// which bloom spreads (`render/post.rs`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearRgba {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
}

impl LinearRgba {
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    /// Transparent black: nothing.
    pub const NONE: Self = Self::new(0.0, 0.0, 0.0, 0.0);

    pub const fn new(red: f32, green: f32, blue: f32, alpha: f32) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    /// An opaque colour.
    pub const fn rgb(red: f32, green: f32, blue: f32) -> Self {
        Self::new(red, green, blue, 1.0)
    }

    /// The opaque colour of sRGB channels in 0..=1.
    pub fn from_srgb(red: f32, green: f32, blue: f32) -> Self {
        Self::rgb(linear(red), linear(green), linear(blue))
    }

    /// The opaque colour of sRGB bytes.
    pub fn from_srgb_u8(red: u8, green: u8, blue: u8) -> Self {
        let channel = |byte: u8| byte as f32 / 255.0;
        Self::from_srgb(channel(red), channel(green), channel(blue))
    }

    pub const fn with_alpha(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }

    pub const fn to_f32_array(self) -> [f32; 4] {
        [self.red, self.green, self.blue, self.alpha]
    }
}

/// One sRGB channel as linear light: the sRGB transfer function, as the Bevy host's colour
/// type had it, so every colour is the number it was.
fn linear(value: f32) -> f32 {
    if value <= 0.0 {
        value
    } else if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_bytes_become_linear_light() {
        assert_eq!(LinearRgba::from_srgb_u8(0, 0, 0), LinearRgba::BLACK);
        assert_eq!(LinearRgba::from_srgb_u8(255, 255, 255), LinearRgba::WHITE);
        // The line below the knee, and the curve above it.
        let c = LinearRgba::from_srgb_u8(10, 128, 255);
        assert!((c.red - 10.0 / 255.0 / 12.92).abs() < 1e-7);
        assert!((c.green - 0.2158605).abs() < 1e-6 && c.alpha == 1.0);
        assert_eq!(c.with_alpha(0.5).to_f32_array(), [c.red, c.green, 1.0, 0.5]);
    }
}
