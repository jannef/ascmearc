//! The ground's colour variation over the land (`TerrainDef::noise`; docs/dev/rendering.md "The
//! effects, one line each"): each terrain's noise profile as an entry of the map shader's table
//! (`ConsoleParams::ground`), which varies the colours per pixel by level position. Terrains
//! with the same profile share an entry.

use crate::frontend::GROUND_PROFILES;
use ascmearc_core::content::{Content, GroundNoise, TerrainId};

/// The shader's table, and each terrain's entry in it plus one (0 none).
pub(super) struct Profiles {
    pub rows: [[f32; 4]; 2 * GROUND_PROFILES],
    terrain: Vec<u8>,
}

impl Profiles {
    pub fn new(content: &Content) -> Self {
        let mut rows = [[0.0; 4]; 2 * GROUND_PROFILES];
        let mut met: Vec<GroundNoise> = Vec::new();
        let terrain = (content.terrain_defs().iter())
            .map(|def| {
                let Some(n) = def.noise else { return 0 };
                let k = match met.iter().position(|m| *m == n) {
                    Some(k) => k,
                    // A full table (a mod's many profiles): the rest are drawn flat.
                    None if met.len() == GROUND_PROFILES => return 0,
                    None => {
                        let [r, g, b] = n.low;
                        rows[2 * met.len()] = [r, g, b, n.fine];
                        let [r, g, b] = n.high;
                        rows[2 * met.len() + 1] = [r, g, b, 0.0];
                        met.push(n);
                        met.len() - 1
                    }
                };
                k as u8 + 1
            })
            .collect();
        Self { rows, terrain }
    }

    /// Terrain `t`'s entry plus one, 0 for none.
    pub fn of(&self, t: TerrainId) -> u8 {
        self.terrain[usize::from(t.0)]
    }
}
