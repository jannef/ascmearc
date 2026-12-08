//! The multisampling (`multisampling` in the settings file; `docs/dev/settings.md`,
//! "Multisampling"; #3296): the samples a pixel the scene is drawn with, Off, 2× or 4×, of
//! those the host's adapter offers ([`GpuInfo::multisampling`](crate::frontend::GpuInfo)).
//!
//! Until the player chooses, the game picks it with the graphics quality's detection
//! (`graphics_quality.rs`: the GPU's kind, or the host's measure) and keeps the pick the same
//! way, in `[multisampling_detect]` with the adapter's name and the measure's version; the
//! quality it detects gives the multisampling ([`for_quality`]), each kept apart from the other
//! after that. The player's choice is never overwritten.

pub use crate::frontend::Multisampling;
use crate::ui::text::{UiText, settings_screen as T};
use ascmearc_core::content::GraphicsQuality;

/// The row's value.
pub fn label(multisampling: Multisampling) -> UiText {
    match multisampling {
        Multisampling::Off => T::OFF,
        Multisampling::Two => T::MULTISAMPLING_2X,
        Multisampling::Four => T::MULTISAMPLING_4X,
    }
}

/// As the settings file writes it.
pub fn id(multisampling: Multisampling) -> &'static str {
    match multisampling {
        Multisampling::Off => "off",
        Multisampling::Two => "2x",
        Multisampling::Four => "4x",
    }
}

/// The multisampling the settings file names `id`.
pub fn from_id(id: &str) -> Option<Multisampling> {
    Multisampling::ALL.into_iter().find(|m| self::id(*m) == id)
}

/// What the row offers: what the host's adapter can draw (`gpu`), or every one until the host
/// has said.
pub fn offered(gpu: &[Multisampling]) -> &[Multisampling] {
    if gpu.is_empty() {
        &Multisampling::ALL
    } else {
        gpu
    }
}

/// The multisampling the game picks with the graphics quality it detected: Off for Low, 2× for
/// Medium, 4× for Max (then the most `offered` that is no more).
pub fn for_quality(quality: GraphicsQuality) -> Multisampling {
    match quality {
        GraphicsQuality::Low => Multisampling::Off,
        GraphicsQuality::Medium => Multisampling::Two,
        GraphicsQuality::Max => Multisampling::Four,
    }
}

/// The row's step from `multisampling` (as drawn: the most `offered` that is no more) to the
/// next of `offered` or, `back`, the one before, wrapping.
pub fn next(multisampling: Multisampling, offered: &[Multisampling], back: bool) -> Multisampling {
    let offered = self::offered(offered);
    let shown = multisampling.within(offered);
    let at = offered.iter().position(|m| *m == shown).unwrap_or(0);
    let n = offered.len();
    offered[if back { (at + n - 1) % n } else { (at + 1) % n }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use Multisampling::{Four, Off, Two};

    #[test]
    fn the_row_steps_through_what_the_adapter_offers_alone_wrapping() {
        let web = [Off, Four];
        assert_eq!(next(Four, &web, false), Off);
        assert_eq!(next(Off, &web, false), Four);
        assert_eq!(next(Four, &web, true), Off);
        // A 2× chosen elsewhere is drawn Off here, and steps on from Off.
        assert_eq!(next(Two, &web, false), Four);
        // Before the host has said: every one.
        assert_eq!(next(Four, &[], true), Two);
        assert_eq!(next(Two, &[], true), Off);
        assert_eq!(next(Off, &[], true), Four);
    }

    #[test]
    fn the_detected_quality_gives_the_multisampling() {
        let picked = GraphicsQuality::ALL.map(for_quality);
        assert_eq!(picked, [Off, Two, Four]);
    }

    #[test]
    fn the_file_names_each_one() {
        for multisampling in Multisampling::ALL {
            assert_eq!(from_id(id(multisampling)), Some(multisampling));
        }
        assert_eq!(from_id("8x"), None);
    }
}
