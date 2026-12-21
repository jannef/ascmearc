//! The ground's colour variation over the land (`data/ground_noise.toml`; docs/dev/rendering.md
//! "The effects, one line each"): the profiles as the map shader's table
//! (`ConsoleParams::ground`), which varies the colours per pixel by level position, and each
//! terrain's entry in it.

use crate::frontend::GROUND_PROFILES;
use ascmearc_core::content::{Content, TerrainId};

/// The shader's table: two rows a profile, in the file's order.
pub(super) fn rows(content: &Content) -> [[f32; 4]; 2 * GROUND_PROFILES] {
    let mut rows = [[0.0; 4]; 2 * GROUND_PROFILES];
    for (k, n) in content
        .ground_noise()
        .iter()
        .take(GROUND_PROFILES)
        .enumerate()
    {
        let ([r, g, b], [r2, g2, b2]) = (n.low, n.high);
        (rows[2 * k], rows[2 * k + 1]) = ([r, g, b, n.fine], [r2, g2, b2, 0.0]);
    }
    rows
}

/// Terrain `t`'s entry plus one, 0 for none (and past a full table, a mod's many profiles).
pub(super) fn of(content: &Content, t: TerrainId) -> u8 {
    match content.terrain(t).noise {
        Some(n) if n.id() < GROUND_PROFILES => n.id() as u8 + 1,
        _ => 0,
    }
}
