//! The frame pace (`assets/data/pace.toml`, #2538, #2574): how often a window draws, by the
//! graphics quality, while anything on the screen moves, and while nothing does. The title
//! scene, the death scene, and a run all follow it (docs/dev/client.md, `wait`). Without the
//! file a run draws every frame the display takes, and the title scene at its dabs' pace.
//! Presentation only: no rule reads it, so it is not in the content fingerprint.
//!
//! Load-time checks: `still` 1 to 240, each quality's `frames` 20 to 240.

use super::{ContentError, GraphicsQuality};
use serde::Deserialize;

/// How many times a second a window draws.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FramePace {
    /// While nothing on the screen moves.
    pub still: f32,
    /// At most, while anything moves, by the graphics quality.
    frames: ByQuality,
}

impl FramePace {
    /// The frames a second at most at `quality` while anything moves.
    pub fn frames(&self, quality: GraphicsQuality) -> f32 {
        self.frames.at(quality)
    }
}

/// A number for each graphics quality.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByQuality {
    low: f32,
    medium: f32,
    max: f32,
}

impl ByQuality {
    /// The number at `quality`.
    pub fn at(&self, quality: GraphicsQuality) -> f32 {
        match quality {
            GraphicsQuality::Low => self.low,
            GraphicsQuality::Medium => self.medium,
            GraphicsQuality::Max => self.max,
        }
    }
}

/// Parses and checks `data/pace.toml`.
pub(super) fn parse(path: &str, text: &str) -> Result<FramePace, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let pace: FramePace = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let within = |name: &str, v: f32, lo: f32, hi: f32| {
        if (lo..=hi).contains(&v) {
            Ok(())
        } else {
            Err(err(format!("{name} is {v}: it must be {lo} to {hi}")))
        }
    };
    within("still", pace.still, 1.0, 240.0)?;
    for quality in GraphicsQuality::ALL {
        let name = format!("frames.{}", quality.name());
        within(&name, pace.frames(quality), 20.0, 240.0)?;
    }
    Ok(pace)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIPPED: &str = include_str!("../../../../assets/data/pace.toml");

    // The shipped pace: as many frames or more at each quality up, and a still screen drawn
    // no oftener than a moving one.
    #[test]
    fn the_shipped_pace_rises_with_the_quality() {
        let pace = parse("data/pace.toml", SHIPPED).expect("the shipped pace");
        let frames = GraphicsQuality::ALL.map(|q| pace.frames(q));
        assert!(
            frames[0] <= frames[1] && frames[1] <= frames[2],
            "{frames:?}"
        );
        assert!(pace.still <= frames[0], "{}", pace.still);
    }

    // A number out of its range is refused at load, with its name.
    #[test]
    fn a_number_out_of_range_is_refused() {
        for (text, why) in [
            (SHIPPED.replace("max = 60", "max = 9"), "frames.max is 9"),
            (SHIPPED.replace("still = 20", "still = 0"), "still is 0"),
            (
                SHIPPED.replace("low = 40", "low = 400"),
                "frames.low is 400",
            ),
        ] {
            let e = parse("data/pace.toml", &text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }
}
