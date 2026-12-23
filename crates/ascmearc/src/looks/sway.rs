//! The world sways (`assets/data/looks/sway.toml`): the numbers of the whole map view's slow waver
//! while the player reels (some of their statuses) or is in deep water, drawn by `ui/sway.rs`
//! (docs/dev/rendering.md "The world sways").
//!
//! Load-time checks: every status exists, once; sizes and times are finite numbers, times above
//! 0 (`ease` may be 0: at once), and the water's wavelength above 0.

use ascmearc_simulation::content::{ContentError, Ref, StatusDef, StatusId};
use serde::Deserialize;

/// The whole view's sway, by what makes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewSway {
    /// A reeling head's sway: the view moves as one around an ellipse.
    pub reel: Option<Reel>,
    /// Under water: a travelling wave, rows and columns apart.
    pub water: Option<Waver>,
}

/// The sway while the player has one of [`Reel::statuses`].
#[derive(Clone, Debug, PartialEq)]
pub struct Reel {
    pub statuses: Vec<StatusId>,
    pub motion: SwayMotion,
}

/// The waver while the player is in deep water (`swim` terrain).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Waver {
    pub motion: SwayMotion,
    /// The wave's length, in logical pixels.
    pub wavelength: f32,
}

/// How a sway moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwayMotion {
    /// The largest displacement across and down, in logical pixels.
    pub pixels: [f32; 2],
    /// One cycle, in seconds.
    pub seconds: f32,
    /// Seconds it takes to come in as the state begins, and to go as it ends.
    pub ease: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    reel: Option<ReelRow>,
    water: Option<WaterRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReelRow {
    #[serde(deserialize_with = "Ref::<StatusDef>::once")]
    statuses: Vec<StatusId>,
    pixels: [f32; 2],
    seconds: f32,
    ease: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaterRow {
    pixels: [f32; 2],
    seconds: f32,
    ease: f32,
    wavelength: f32,
}

fn check(table: &str, m: &SwayMotion) -> Result<(), String> {
    let finite = m.pixels.iter().all(|p| p.is_finite() && *p >= 0.0);
    if !finite || !(m.seconds.is_finite() && m.seconds > 0.0) {
        return Err(format!(
            "[{table}]: `pixels` are 0 or more and `seconds` above 0"
        ));
    }
    if !(m.ease.is_finite() && m.ease >= 0.0) {
        return Err(format!("[{table}]: `ease` is seconds, 0 or more"));
    }
    Ok(())
}

/// Parses and checks `data/looks/sway.toml` against the loaded statuses.
pub(super) fn parse(path: &str, text: &str) -> Result<ViewSway, ContentError> {
    let err = |m: String| ContentError::new(path, m);
    let file: File = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    let reel = match file.reel {
        None => None,
        Some(row) => {
            let motion = SwayMotion {
                pixels: row.pixels,
                seconds: row.seconds,
                ease: row.ease,
            };
            check("reel", &motion).map_err(err)?;
            Some(Reel {
                statuses: row.statuses,
                motion,
            })
        }
    };
    let water = match file.water {
        None => None,
        Some(row) => {
            let motion = SwayMotion {
                pixels: row.pixels,
                seconds: row.seconds,
                ease: row.ease,
            };
            check("water", &motion).map_err(err)?;
            if !(row.wavelength.is_finite() && row.wavelength > 0.0) {
                return Err(err("[water]: `wavelength` is above 0".into()));
            }
            Some(Waver {
                motion,
                wavelength: row.wavelength,
            })
        }
    };
    Ok(ViewSway { reel, water })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;

    const SWAY: &str = "[reel]\nstatuses = [\"stunned\"]\npixels = [1.5, 1]\nseconds = 3.5\n\
                        ease = 1\n\n[water]\npixels = [1, 1]\nseconds = 5\nease = 1.5\n\
                        wavelength = 240\n";

    #[test]
    fn reads_both_sways_and_names_their_statuses() {
        let sway = CONTENT.naming(|| parse("sway.toml", SWAY)).expect("parses");
        let reel = sway.reel.expect("a reel");
        assert_eq!(reel.statuses, vec![CONTENT.status_id("stunned").unwrap()]);
        assert_eq!(reel.motion.pixels, [1.5, 1.0]);
        let water = sway.water.expect("a waver");
        assert_eq!((water.wavelength, water.motion.ease), (240.0, 1.5));
        assert_eq!(
            CONTENT.naming(|| parse("sway.toml", "")),
            Ok(ViewSway::default())
        );
    }

    #[test]
    fn refuses_unknown_statuses_and_bad_numbers() {
        for (from, to, why) in [
            ("\"stunned\"", "\"giddy\"", "unknown status `giddy`"),
            (
                "\"stunned\"",
                "\"stunned\", \"stunned\"",
                "`stunned` is listed twice",
            ),
            (
                "seconds = 3.5",
                "seconds = 0",
                "[reel]: `pixels` are 0 or more and `seconds` above 0",
            ),
            (
                "pixels = [1.5, 1]",
                "pixels = [-1, 1]",
                "[reel]: `pixels` are 0 or more and `seconds` above 0",
            ),
            (
                "ease = 1\n",
                "ease = -1\n",
                "[reel]: `ease` is seconds, 0 or more",
            ),
            (
                "wavelength = 240",
                "wavelength = 0",
                "[water]: `wavelength` is above 0",
            ),
        ] {
            assert!(SWAY.contains(from), "{from}");
            let bad = SWAY.replacen(from, to, 1);
            let err = CONTENT.naming(|| parse("sway.toml", &bad)).expect_err(to);
            assert!(err.message.contains(why), "{to}: {err}");
        }
    }
}
