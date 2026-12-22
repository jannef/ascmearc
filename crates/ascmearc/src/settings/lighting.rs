//! The lighting setting: how the map's light is drawn. Presentation only: the game's
//! light (sight, stealth) is the same either way.

use super::table::Choice;
use crate::ui::text::{settings_screen as T, ui};

/// Basic light (one value a cell, smoothed between cells; the default, and what reduced
/// effects forces) or dynamic light (point lights drawn per pixel: `render/light_sources.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum)]
pub enum Lighting {
    #[default]
    Basic,
    Dynamic,
}

impl Choice for Lighting {
    const ALL: &'static [Self] = &[Lighting::Basic, Lighting::Dynamic];

    /// The name on the command line too (`--lighting`).
    fn id(self) -> &'static str {
        match self {
            Lighting::Basic => "basic",
            Lighting::Dynamic => "dynamic",
        }
    }

    fn label(self) -> String {
        ui(match self {
            Lighting::Basic => T::LIGHTING_BASIC,
            Lighting::Dynamic => T::LIGHTING_DYNAMIC,
        })
    }
}

impl Lighting {
    /// The mode drawn: as set, but basic with reduced effects (`reduced`).
    pub fn effective(self, reduced: bool) -> Self {
        if reduced { Lighting::Basic } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_effects_forces_basic() {
        for &mode in Lighting::ALL {
            assert_eq!(mode.effective(true), Lighting::Basic);
            assert_eq!(mode.effective(false), mode);
        }
        assert_eq!(Lighting::default(), Lighting::Basic);
    }
}
