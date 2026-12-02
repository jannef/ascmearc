//! The lighting setting (#2243): how the map's light is drawn. Presentation only: the game's
//! light (sight, stealth) is the same either way.

use crate::ui::text::{UiText, settings_screen as T};

/// Basic light (one value a cell, smoothed between cells; the default, and what reduced
/// effects forces) or dynamic light (point lights drawn per pixel: `render/light_sources.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Lighting {
    #[default]
    Basic,
    Dynamic,
}

impl Lighting {
    pub const ALL: [Lighting; 2] = [Lighting::Basic, Lighting::Dynamic];

    /// Name in the settings file and on the command line (`--lighting`).
    pub fn id(self) -> &'static str {
        match self {
            Lighting::Basic => "basic",
            Lighting::Dynamic => "dynamic",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.id() == id)
    }

    /// Name on the settings screen.
    pub fn label(self) -> UiText {
        match self {
            Lighting::Basic => T::LIGHTING_BASIC,
            Lighting::Dynamic => T::LIGHTING_DYNAMIC,
        }
    }

    /// The other mode (there are two).
    pub fn toggled(self) -> Self {
        match self {
            Lighting::Basic => Lighting::Dynamic,
            Lighting::Dynamic => Lighting::Basic,
        }
    }

    /// The mode drawn: as set, but basic with reduced effects (`reduced`).
    pub fn effective(self, reduced: bool) -> Self {
        if reduced { Lighting::Basic } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_reduced_effects_forces_basic() {
        for mode in Lighting::ALL {
            assert_eq!(Lighting::from_id(mode.id()), Some(mode));
            assert_eq!(mode.toggled().toggled(), mode);
            assert_eq!(mode.effective(true), Lighting::Basic);
            assert_eq!(mode.effective(false), mode);
        }
        assert_eq!(Lighting::default(), Lighting::Basic);
        assert_eq!(Lighting::from_id("fancy"), None);
    }
}
