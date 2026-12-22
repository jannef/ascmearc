//! The particle limits (`[limits]`, `assets/data/looks/particles/limits.toml`; docs/design/particles.md
//! §4.4): what the content may ask for, what one frame may hold, and what each choice of the
//! player's graphics quality does to those and to the costly passes it draws. Every number is
//! data; what is fixed here is only the ceilings a limits file may not pass, so a typing mistake
//! cannot ask the GPU for gigabytes.

use serde::Deserialize;

/// The ceilings of the limits file (§4.4, "Ceilings").
const KINDS: u32 = 4096;
const EMITTER: u32 = 65_536;
const FIELD_SLOTS: u32 = 64;
const MARGIN: u32 = 16;
const CHAIN_DEPTH: u32 = 6;
const EMITTERS: u32 = 65_536;
const INSTANCES: f64 = 16_777_216.0;
const FILL: f64 = 64.0;
const CUSTOM: u32 = 4096;
const SCALE: (f32, f32) = (0.01, 16.0);
const FRAME_MS: f32 = 1000.0;

/// The player's graphics quality (the settings' `graphics_quality`): what the graphics may cost.
/// The particles read it here for their budgets; the client's other costs may read it too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GraphicsQuality {
    Low,
    Medium,
    Max,
}

impl GraphicsQuality {
    pub const ALL: [GraphicsQuality; 3] = [
        GraphicsQuality::Low,
        GraphicsQuality::Medium,
        GraphicsQuality::Max,
    ];

    /// The quality as the limits file and the settings file write it.
    pub const fn name(self) -> &'static str {
        match self {
            GraphicsQuality::Low => "low",
            GraphicsQuality::Medium => "medium",
            GraphicsQuality::Max => "max",
        }
    }

    /// The quality the limits file and the settings file name `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.name() == name)
    }
}

/// What one choice of the graphics quality does to the particles, and which costly passes it
/// draws: the player's own switches may turn one off where it is drawn, never on where it is not.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QualityLimits {
    /// Multiplies the frame's four budgets.
    pub scale: f32,
    /// The deepest level of a `then` chain drawn at this quality; `None` is the content's.
    #[serde(default)]
    pub chain_depth: Option<u32>,
    /// Bloom and glyph glow (the `glow` effect).
    #[serde(default = "drawn")]
    pub glow: bool,
    /// Heat haze, warp, and frost (the `distortion` effect).
    #[serde(default = "drawn")]
    pub distortion: bool,
    /// The frosted glass of the menus over the title scene, alone.
    #[serde(default = "drawn")]
    pub frost: bool,
    /// The most light drawn.
    #[serde(default)]
    pub light: DrawnLight,
}

const fn drawn() -> bool {
    true
}

/// The most light a graphics quality draws, least first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawnLight {
    /// The game's light as it is, one read a pixel, with no shadows.
    Flat,
    /// Light per cell, smoothed.
    Basic,
    /// As the player's lighting setting says.
    #[default]
    Dynamic,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Qualities {
    low: QualityLimits,
    medium: QualityLimits,
    max: QualityLimits,
}

/// How the first launch picks the graphics quality from the GPU's measured fill
/// (`[limits.detect]`): the highest quality whose fill budget the GPU blends within `frame_ms ×
/// margin` ([`ParticleLimits::quality_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectLimits {
    /// Milliseconds of a frame the particles' whole fill budget may take.
    pub frame_ms: f32,
    /// The share of `frame_ms` a quality may plan for: room for what the measure misses.
    pub margin: f32,
}

/// The limits file. Every number is required: the content is never checked against a number
/// in the code.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticleLimits {
    /// Kinds in the content.
    pub kinds: u32,
    /// Live particles of one emitter (`rate × life` + 1, or `count`), with its whole `then`
    /// chain.
    pub emitter: u32,
    /// Time slots of one cell of a field (`rate × life` + 1).
    pub field_slots: u32,
    /// Cells of mask round the map, and the farthest a field kind's particle may be from its
    /// cell.
    pub margin: u32,
    /// `then` steps below the emitted kind: the deepest chain the content may write.
    pub chain_depth: u32,
    /// A frame's emitter rows.
    pub emitters: u32,
    /// A frame's instances, live or not.
    pub instances: u32,
    /// A frame's particle area, in areas of the view.
    pub fill: f32,
    /// A frame's particles of the CPU path.
    pub custom: u32,
    quality: Qualities,
    /// The first launch's choice of the quality.
    pub detect: DetectLimits,
}

impl Default for ParticleLimits {
    /// Content with no particles has no limits file: the numbers the file held when it was made
    /// (docs/dev/content.md). Kinds are never checked against these: content that has a kind
    /// must have the file.
    fn default() -> Self {
        let quality = |scale, chain_depth, (glow, frost), light| QualityLimits {
            scale,
            chain_depth,
            glow,
            distortion: glow,
            frost,
            light,
        };
        Self {
            kinds: 1024,
            emitter: 1024,
            field_slots: 4,
            margin: 4,
            chain_depth: 3,
            emitters: 16_384,
            instances: 2_000_000,
            fill: 4.0,
            custom: 256,
            quality: Qualities {
                low: quality(0.25, Some(1), (false, true), DrawnLight::Flat),
                medium: quality(1.0, Some(2), (true, false), DrawnLight::Basic),
                max: quality(4.0, None, (true, true), DrawnLight::Dynamic),
            },
            detect: DetectLimits {
                frame_ms: 4.0,
                margin: 0.85,
            },
        }
    }
}

impl ParticleLimits {
    /// What the graphics quality `quality` does to the particles.
    pub fn quality(&self, quality: GraphicsQuality) -> QualityLimits {
        match quality {
            GraphicsQuality::Low => self.quality.low,
            GraphicsQuality::Medium => self.quality.medium,
            GraphicsQuality::Max => self.quality.max,
        }
    }

    /// The deepest chain level drawn at `quality`: the smaller of the content's `chain_depth` and
    /// the quality's (one that gives none, or more, takes the content's).
    pub fn chain_depth_at(&self, quality: GraphicsQuality) -> u32 {
        let own = self.quality(quality).chain_depth;
        own.map_or(self.chain_depth, |depth| depth.min(self.chain_depth))
    }

    /// The quality for a GPU that blends a pixel of particle in `ns_per_px` nanoseconds, over a
    /// view of `view_px` pixels: the highest whose fill budget (`fill × scale` areas of the
    /// view) it draws within `detect.frame_ms × detect.margin`; Low when none fits.
    pub fn quality_for(&self, ns_per_px: f32, view_px: f32) -> GraphicsQuality {
        let most = f64::from(self.detect.frame_ms) * 1e6 * f64::from(self.detect.margin);
        let layer = f64::from(ns_per_px) * f64::from(view_px);
        let cost =
            |a: GraphicsQuality| f64::from(self.fill) * f64::from(self.quality(a).scale) * layer;
        (GraphicsQuality::ALL.into_iter().rev())
            .find(|&a| cost(a) <= most)
            .unwrap_or(GraphicsQuality::Low)
    }

    /// What is wrong with the file, if anything: every number positive and under its ceiling
    /// (a quality's `chain_depth` may be 0).
    pub(super) fn check(&self) -> Result<(), String> {
        for (name, value, ceiling) in [
            ("kinds", self.kinds, KINDS),
            ("emitter", self.emitter, EMITTER),
            ("field_slots", self.field_slots, FIELD_SLOTS),
            ("margin", self.margin, MARGIN),
            ("chain_depth", self.chain_depth, CHAIN_DEPTH),
            ("emitters", self.emitters, EMITTERS),
            ("instances", self.instances, u32::MAX),
            ("custom", self.custom, CUSTOM),
        ] {
            if value == 0 {
                return Err(format!("`{name}` is 0: it must be 1 or more"));
            }
            if value > ceiling {
                return Err(format!("`{name}` is {value}: its ceiling is {ceiling}"));
            }
        }
        if !(self.fill.is_finite() && self.fill > 0.0) {
            return Err(format!("`fill` is {}: it must be above 0", self.fill));
        }
        let DetectLimits { frame_ms, margin } = self.detect;
        if !(frame_ms.is_finite() && frame_ms > 0.0 && frame_ms <= FRAME_MS) {
            return Err(format!(
                "`detect.frame_ms` is {frame_ms}: it goes above 0 to {FRAME_MS}"
            ));
        }
        if !(margin.is_finite() && margin > 0.0 && margin <= 1.0) {
            return Err(format!("`detect.margin` is {margin}: it goes above 0 to 1"));
        }
        for which in GraphicsQuality::ALL {
            let quality = self.quality(which);
            let err = |m: String| Err(format!("quality `{}`: {m}", which.name()));
            let scale = quality.scale;
            if !(scale.is_finite() && (SCALE.0..=SCALE.1).contains(&scale)) {
                return err(format!(
                    "`scale` is {scale}: it goes from {} to {}",
                    SCALE.0, SCALE.1
                ));
            }
            if let Some(depth) = quality.chain_depth.filter(|d| *d > CHAIN_DEPTH) {
                return err(format!(
                    "`chain_depth` is {depth}: its ceiling is {CHAIN_DEPTH}"
                ));
            }
            let instances = f64::from(self.instances) * f64::from(scale);
            if instances > INSTANCES {
                return err(format!(
                    "`instances` × `scale` is {instances}: its ceiling is {INSTANCES}"
                ));
            }
            let fill = f64::from(self.fill) * f64::from(scale);
            if fill > FILL {
                return err(format!("`fill` × `scale` is {fill}: its ceiling is {FILL}"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// A limits file as the game ships it, for tests that change a line.
    pub(in crate::looks::particles) const SHIPPED: &str = "\
kinds = 1024
emitter = 1024
field_slots = 4
margin = 4
chain_depth = 3
emitters = 16384
instances = 2000000
fill = 4.0
custom = 256
[quality.low]
scale = 0.25
chain_depth = 1
glow = false
distortion = false
light = \"flat\"
[quality.medium]
scale = 1.0
chain_depth = 2
frost = false
light = \"basic\"
[quality.max]
scale = 4.0
[detect]
frame_ms = 4.0
margin = 0.85
";

    fn parse(text: &str) -> Result<ParticleLimits, String> {
        let limits: ParticleLimits = toml::from_str(text).map_err(|e| e.message().to_string())?;
        limits.check().map(|()| limits)
    }

    fn with(from: &str, to: &str) -> String {
        assert!(SHIPPED.contains(from), "{from}");
        parse(&SHIPPED.replacen(from, to, 1)).unwrap_err()
    }

    #[test]
    fn the_shipped_limits_load_and_each_quality_cuts_chains_at_its_depth() {
        let limits = parse(SHIPPED).expect("valid");
        assert_eq!(
            limits,
            ParticleLimits::default(),
            "the default repeats the file"
        );
        assert_eq!(
            (limits.kinds, limits.emitter, limits.field_slots),
            (1024, 1024, 4)
        );
        assert_eq!((limits.margin, limits.chain_depth), (4, 3));
        assert_eq!(limits.quality(GraphicsQuality::Low).scale, 0.25);
        assert_eq!(limits.quality(GraphicsQuality::Max).chain_depth, None);
        let depths = GraphicsQuality::ALL.map(|a| limits.chain_depth_at(a));
        assert_eq!(depths, [1, 2, 3], "max takes the content's");
        // A quality's depth above the content's means the content's; 0 draws no follow-up.
        let deep = SHIPPED.replacen("chain_depth = 2", "chain_depth = 4", 1);
        let limits = parse(&deep).expect("one above the content's is allowed");
        assert_eq!(limits.chain_depth_at(GraphicsQuality::Medium), 3);
        let none = SHIPPED.replacen("chain_depth = 1", "chain_depth = 0", 1);
        let limits = parse(&none).expect("0 is allowed on a quality");
        assert_eq!(limits.chain_depth_at(GraphicsQuality::Low), 0);
    }

    #[test]
    fn every_number_is_present() {
        for line in [
            "kinds = 1024\n",
            "emitter = 1024\n",
            "field_slots = 4\n",
            "margin = 4\n",
            "chain_depth = 3\n",
            "emitters = 16384\n",
            "instances = 2000000\n",
            "fill = 4.0\n",
            "custom = 256\n",
        ] {
            let name = line.split(' ').next().unwrap();
            assert_eq!(with(line, ""), format!("missing field `{name}`"));
        }
        assert_eq!(with("scale = 1.0\n", ""), "missing field `scale`");
        let medium =
            "[quality.medium]\nscale = 1.0\nchain_depth = 2\nfrost = false\nlight = \"basic\"\n";
        let no_medium = with(medium, "");
        assert_eq!(no_medium, "missing field `medium`");
        assert!(with("custom = 256", "custom = 256\nrows = 3").contains("unknown field `rows`"));
    }

    #[test]
    fn every_number_is_positive_and_under_its_ceiling() {
        for (from, to, why) in [
            (
                "kinds = 1024",
                "kinds = 0",
                "`kinds` is 0: it must be 1 or more",
            ),
            (
                "kinds = 1024",
                "kinds = 4097",
                "`kinds` is 4097: its ceiling is 4096",
            ),
            (
                "emitter = 1024",
                "emitter = 65537",
                "`emitter` is 65537: its ceiling is 65536",
            ),
            (
                "field_slots = 4",
                "field_slots = 65",
                "`field_slots` is 65: its ceiling is 64",
            ),
            (
                "margin = 4",
                "margin = 17",
                "`margin` is 17: its ceiling is 16",
            ),
            (
                "margin = 4",
                "margin = 0",
                "`margin` is 0: it must be 1 or more",
            ),
            (
                "chain_depth = 3",
                "chain_depth = 7",
                "`chain_depth` is 7: its ceiling is 6",
            ),
            (
                "chain_depth = 3",
                "chain_depth = 0",
                "`chain_depth` is 0: it must be 1 or more",
            ),
            (
                "emitters = 16384",
                "emitters = 65537",
                "`emitters` is 65537: its ceiling is 65536",
            ),
            (
                "custom = 256",
                "custom = 4097",
                "`custom` is 4097: its ceiling is 4096",
            ),
            (
                "fill = 4.0",
                "fill = 0.0",
                "`fill` is 0: it must be above 0",
            ),
            (
                "fill = 4.0",
                "fill = nan",
                "`fill` is NaN: it must be above 0",
            ),
            (
                "scale = 0.25",
                "scale = 0.001",
                "quality `low`: `scale` is 0.001: it goes from 0.01 to 16",
            ),
            (
                "scale = 4.0",
                "scale = 17",
                "quality `max`: `scale` is 17: it goes from 0.01 to 16",
            ),
            (
                "chain_depth = 2",
                "chain_depth = 7",
                "quality `medium`: `chain_depth` is 7: its ceiling is 6",
            ),
            (
                "instances = 2000000",
                "instances = 5000000",
                "quality `max`: `instances` × `scale` is 20000000: its ceiling is 16777216",
            ),
            (
                "fill = 4.0",
                "fill = 20.0",
                "quality `max`: `fill` × `scale` is 80: its ceiling is 64",
            ),
        ] {
            assert_eq!(with(from, to), why);
        }
        assert!(with("kinds = 1024", "kinds = -1").contains("invalid value"));
        for (from, to, why) in [
            (
                "frame_ms = 4.0",
                "frame_ms = 0.0",
                "`detect.frame_ms` is 0: it goes above 0 to 1000",
            ),
            (
                "frame_ms = 4.0",
                "frame_ms = 1001.0",
                "`detect.frame_ms` is 1001: it goes above 0 to 1000",
            ),
            (
                "margin = 0.85",
                "margin = 1.5",
                "`detect.margin` is 1.5: it goes above 0 to 1",
            ),
        ] {
            assert_eq!(with(from, to), why);
        }
    }

    #[test]
    fn the_quality_for_a_measured_gpu_is_the_highest_whose_fill_fits() {
        let limits = parse(SHIPPED).expect("valid");
        let view = 1920.0 * 1080.0;
        // 4 ms × 0.85 = 3.4 ms. Max's fill is 16 views, Medium's 4, Low's 1.
        let fits = |ns: f32, layers: f32| f64::from(ns * view * layers) <= 3.4e6;
        let ns = 0.05;
        assert!(fits(ns, 16.0));
        assert_eq!(limits.quality_for(ns, view), GraphicsQuality::Max);
        let ns = 0.2;
        assert!(!fits(ns, 16.0) && fits(ns, 4.0));
        assert_eq!(limits.quality_for(ns, view), GraphicsQuality::Medium);
        let ns = 1.0;
        assert!(!fits(ns, 4.0) && fits(ns, 1.0));
        assert_eq!(limits.quality_for(ns, view), GraphicsQuality::Low);
        // Too slow for any: Low, the least there is.
        assert_eq!(limits.quality_for(100.0, view), GraphicsQuality::Low);
        // A larger view costs more of the same GPU.
        assert_eq!(
            limits.quality_for(0.05, 4.0 * view),
            GraphicsQuality::Medium
        );
        let names = GraphicsQuality::ALL.map(|a| GraphicsQuality::from_name(a.name()));
        assert_eq!(names, GraphicsQuality::ALL.map(Some));
        assert_eq!(GraphicsQuality::from_name("high"), None);
    }
}
