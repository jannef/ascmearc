//! The icon's numbers, as `assets/icon.toml` writes them (the file's comments say what
//! each is). Colours are `#rrggbb` in the file and linear RGB here.

use serde::Deserialize;

/// A colour in linear RGB.
pub type Rgb = [f32; 3];

/// A place in the square: x to the right, y down, each a share of the side.
pub type Point = [f32; 2];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub grid: Vec<Grid>,
    pub view: View,
    pub shape: ShapeSpec,
    pub glow: Glow,
    pub sky: Sky,
    pub cone: Cone,
    pub crater: Crater,
    pub lava: Lava,
    pub plume: Plume,
    pub ramps: Ramps,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grid {
    pub from: u32,
    pub across: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub near_below: u32,
    pub nearest: u32,
    pub zoom: f32,
    pub fatten: f32,
    pub background: [f32; 2],
    pub background_sizes: [u32; 2],
    pub no_lava: u32,
    pub coarse_across: u32,
    pub stars_across: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeSpec {
    pub radius: f32,
    pub mac_body: f32,
    #[serde(deserialize_with = "hex")]
    pub rim: Rgb,
    pub rim_alpha: f32,
    pub rim_width: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Glow {
    pub radius: f32,
    pub strength: f32,
    pub coarse: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sky {
    #[serde(deserialize_with = "hex")]
    pub top: Rgb,
    #[serde(deserialize_with = "hex")]
    pub bottom: Rgb,
    #[serde(deserialize_with = "hex")]
    pub wash: Rgb,
    pub wash_reach: f32,
    pub wash_strength: f32,
    #[serde(deserialize_with = "hex")]
    pub dots: Rgb,
    pub stars: f32,
    #[serde(deserialize_with = "hex")]
    pub star: Rgb,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cone {
    pub rim: Point,
    pub rim_half: f32,
    pub slope: [f32; 2],
    pub curve: f32,
    #[serde(deserialize_with = "hex")]
    pub near: Rgb,
    #[serde(deserialize_with = "hex")]
    pub far: Rgb,
    pub light_reach: f32,
    pub grain: f32,
    pub level: [f32; 2],
    pub light_level: f32,
    pub ground_light: f32,
    #[serde(deserialize_with = "hex")]
    pub edge: Rgb,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crater {
    pub depth: f32,
    pub half: [f32; 2],
    #[serde(deserialize_with = "hex")]
    pub core: Rgb,
    #[serde(deserialize_with = "hex")]
    pub edge: Rgb,
    pub glow: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lava {
    #[serde(deserialize_with = "hex")]
    pub hot: Rgb,
    #[serde(deserialize_with = "hex")]
    pub cool: Rgb,
    pub glow: f32,
    pub ground: f32,
    pub stream: Vec<Stream>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    pub start: f32,
    pub drift: f32,
    pub length: f32,
    pub width: f32,
    pub wobble: f32,
    pub waves: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plume {
    /// Each `[x, y, radius]`.
    pub path: Vec<[f32; 3]>,
    pub hot: f32,
    #[serde(deserialize_with = "hex")]
    pub fire: Rgb,
    #[serde(deserialize_with = "hex")]
    pub grey: Rgb,
    pub rough: f32,
    pub grain: f32,
    pub glow: f32,
    pub ground: f32,
    pub thin: f32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ramps {
    pub sky: String,
    pub rock: String,
    pub smoke: String,
    pub lava: String,
    pub crater: String,
    pub left: String,
    pub right: String,
    pub left_block: String,
    pub right_block: String,
}

impl Spec {
    /// Reads an `icon.toml`. An error names what is wrong with it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let spec: Spec = toml::from_str(text).map_err(|e| format!("icon.toml: {e}"))?;
        let ramps = &spec.ramps;
        let texts = [
            &ramps.sky,
            &ramps.rock,
            &ramps.smoke,
            &ramps.lava,
            &ramps.crater,
            &ramps.left,
            &ramps.right,
            &ramps.left_block,
            &ramps.right_block,
        ];
        if texts.iter().any(|ramp| ramp.is_empty()) {
            return Err("icon.toml: a ramp is empty".into());
        }
        let grids = &spec.grid;
        if grids.last().is_none_or(|g| g.from != 0)
            || grids.windows(2).any(|w| w[0].from <= w[1].from)
            || (grids.iter()).any(|g| g.across < 2 || g.across % 2 != 0 || g.across > 256)
        {
            return Err(
                "icon.toml: the grids go from the largest size down to `from = 0`, each an even \
                 `across` from 2 to 256"
                    .into(),
            );
        }
        if spec.plume.path.len() < 2 {
            return Err("icon.toml: the plume's path has at least two points".into());
        }
        Ok(spec)
    }

    /// The glyphs across a picture `size` pixels wide.
    pub fn across(&self, size: u32) -> u32 {
        (self.grid.iter())
            .find(|g| g.from <= size)
            .map_or(8, |g| g.across)
    }
}

/// `#rrggbb` as linear RGB.
fn hex<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Rgb, D::Error> {
    let text = String::deserialize(de)?;
    parse_hex(&text).ok_or_else(|| serde::de::Error::custom(format!("`{text}` is not #rrggbb")))
}

fn parse_hex(text: &str) -> Option<Rgb> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    let channel = |i: usize| {
        let byte = u8::from_str_radix(digits.get(i..i + 2)?, 16).ok()?;
        Some(crate::color::to_linear(f32::from(byte) / 255.0))
    };
    Some([channel(0)?, channel(2)?, channel(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_read_as_linear_light() {
        assert_eq!(parse_hex("#000000"), Some([0.0; 3]));
        let white = parse_hex("#ffffff").expect("a colour");
        assert!(white.iter().all(|c| (c - 1.0).abs() < 1e-6));
        let grey = parse_hex("#808080").expect("a colour");
        assert!((grey[0] - 0.2159).abs() < 1e-3);
        assert_eq!(parse_hex("808080"), None);
        assert_eq!(parse_hex("#80808"), None);
        assert_eq!(parse_hex("#80808g"), None);
    }

    #[test]
    fn the_grid_is_the_first_row_at_most_the_size() {
        let spec = Spec::parse(crate::SPEC).expect("the built-in icon");
        let across = [1024, 512, 256, 180, 128, 64, 48, 32, 24, 16, 1].map(|s| spec.across(s));
        assert_eq!(across, [64, 64, 40, 28, 28, 20, 16, 12, 10, 8, 8]);
    }

    #[test]
    fn a_file_with_a_wrong_grid_or_an_unknown_key_is_refused() {
        let odd = crate::SPEC.replace("across = 40", "across = 41");
        assert!(Spec::parse(&odd).is_err());
        let unordered = crate::SPEC.replace("from = 512", "from = 100");
        assert!(Spec::parse(&unordered).is_err());
        let unknown = crate::SPEC.replace("[glow]", "[glow]\nmystery = 1");
        assert!(Spec::parse(&unknown).is_err());
    }
}
