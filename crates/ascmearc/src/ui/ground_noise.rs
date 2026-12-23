//! The ground's colour variation over the land (`data/ground_noise.toml`; docs/dev/rendering.md
//! "The effects, one line each"): the profiles as the map shader's table
//! (`ConsoleParams::ground`), which varies the colours per pixel by level position, and each
//! terrain's entry in it.

use crate::frontend::GROUND_PROFILES;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::{Content, TerrainId};
use ascmearc_simulation::geom::{Dir, Pos};
use ascmearc_simulation::perception::{CellView, PerceptionView};

/// The shader's table: two rows a profile, in the file's order, each factor `strength` times as far
/// from 1 as the file has it (a level's `ground_noise`), never below 0.
pub(super) fn rows(content: &Content, strength: f32) -> [[f32; 4]; 2 * GROUND_PROFILES] {
    let lean = |c: f32| (1.0 + (c - 1.0) * strength).max(0.0);
    let mut rows = [[0.0; 4]; 2 * GROUND_PROFILES];
    for (k, n) in content
        .ground_noise()
        .iter()
        .take(GROUND_PROFILES)
        .enumerate()
    {
        let ([r, g, b], [r2, g2, b2]) = (n.low.map(lean), n.high.map(lean));
        (rows[2 * k], rows[2 * k + 1]) = ([r, g, b, n.fine], [r2, g2, b2, 0.0]);
    }
    rows
}

/// How ground `t` looks beside another: its background and its profile's entry ([`of`]), so grass
/// and the herbs in it are one. `None` if it blends with no other.
pub(super) fn blending(content: &Content, t: TerrainId) -> Option<(Rgb, u8)> {
    let def = content.terrain(t);
    let (profile, blends) = (
        of(content, t),
        content.ground_noise()[def.noise?.id()].blends,
    );
    (blends && profile > 0).then_some((def.bg, profile))
}

/// Whether the cell at `p`, showing `terrain`, was built, so its sides stay straight whatever its
/// ground: it is under a roof, a door or a gate, or a well: water with none, nor ice, beside it.
pub(super) fn built(view: &PerceptionView<'_>, p: Pos, terrain: TerrainId) -> bool {
    let def = view.content().terrain(terrain);
    let wet = |q| match view.cell(q) {
        CellView::Visible(t) | CellView::Remembered(t) => {
            let def = view.content().terrain(t);
            def.freeze.is_some() || def.ice.is_some()
        }
        CellView::Unknown => false,
    };
    def.opens_to.or(def.closes_to).is_some()
        || view.roofed_at(p)
        || (wet(p) && !Dir::ALL.iter().any(|&d| wet(p.step(d))))
}

/// The cells of a map `cols` wide that lie beside a ground, corners too, that theirs blends with
/// and that looks another, each with a bit for every quarter of it that touches one (left and
/// right, then the lower two): `grounds` has each cell's [`blending`], as the player knows it.
pub(super) fn meetings<T: Copy + PartialEq>(
    grounds: &[Option<T>],
    cols: usize,
) -> impl Iterator<Item = (usize, u8)> {
    let rows = grounds.len() / cols.max(1);
    let at = move |x: usize, y: usize| (x < cols && y < rows).then(|| grounds[y * cols + x])?;
    grounds.iter().enumerate().filter_map(move |(i, own)| {
        let ((x, y), own) = ((i % cols, i / cols), (*own)?);
        let other = |x, y| at(x, y).is_some_and(|g| g != own);
        let quarters = (0..4).filter(|q| {
            // Off the left or upper edge it wraps to a cell that is not there.
            let x2 = if q & 1 == 0 { x.wrapping_sub(1) } else { x + 1 };
            let y2 = if q & 2 == 0 { y.wrapping_sub(1) } else { y + 1 };
            other(x2, y) || other(x, y2) || other(x2, y2)
        });
        let bits = quarters.fold(0, |bits, q| bits | 1 << q);
        (bits > 0).then_some((i, bits))
    })
}

/// Terrain `t`'s entry plus one, 0 for none (and past a full table, a mod's many profiles).
pub(super) fn of(content: &Content, t: TerrainId) -> u8 {
    match content.terrain(t).noise {
        Some(n) if n.id() < GROUND_PROFILES => n.id() as u8 + 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both sides of a meeting are told, corners too, and neither the map's far edge nor a cell
    /// that blends with nothing is one.
    #[test]
    fn cells_beside_another_ground_meet_it() {
        let grounds: Vec<Option<char>> = "gggr.g\ngggg.g\ngggggg"
            .split('\n')
            .flat_map(|row| row.chars().map(|c| (c != '.').then_some(c)))
            .collect();
        let met: Vec<(usize, u8)> = meetings(&grounds, 6).collect();
        assert_eq!(met, [(2, 0b1010), (3, 0b1101), (8, 0b0010), (9, 0b0011)]);
    }

    /// Grass and tall grass look one, earth and water another; paving and planks blend with none.
    #[test]
    fn only_grounds_nobody_laid_blend() {
        let content = Content::load(&ascmearc_assets::files()).expect("content");
        let look = |id| blending(&content, content.terrain_id(id).expect(id));
        assert_eq!(look("grass"), look("tall_grass"));
        assert_ne!(look("grass"), look("dirt_road"));
        assert!(look("water").is_some() && look("dirt_road").is_some());
        for laid in ["flagstones", "floor", "plank_floor", "flagged_floor"] {
            assert_eq!(look(laid), None, "{laid}");
        }
    }
}
