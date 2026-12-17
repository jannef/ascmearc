//! The map grid layer (layer 1): a console the map is drawn into, shown behind a clip
//! rectangle (the map viewport) with a sub-cell pixel offset, so the camera can scroll smoothly.
//!
//! The grid is one cell larger than the viewport in each direction: whatever the offset, the
//! viewport is fully covered and its edges never show gaps.

use super::console::Console;
use crate::render::Rect;
use ascmearc_core::Pos;
use ascmearc_core::content::TerrainId;
use glam::{IVec2, Vec2};

/// The map grid and where it sits on screen.
#[derive(Debug, Default)]
pub struct MapGrid {
    /// Terrain cells; cell (0, 0) shows level position [`MapGrid::level_origin`].
    pub console: Console,
    /// Level position drawn in console cell (0, 0).
    pub level_origin: IVec2,
    /// Framebuffer position (physical pixels) of console cell (0, 0)'s top-left corner.
    pub origin: Vec2,
    /// Cell size in physical pixels.
    pub cell: Vec2,
    /// The map viewport in framebuffer pixels; nothing of the map is drawn outside it.
    pub clip: Rect,
    /// Visible terrain drawn on the free-glyph layer instead of the grid (it outgrows its cell).
    pub free_terrain: Vec<(Pos, TerrainId)>,
    /// The solid cells of the grid and a margin as the player knows them, and the air on them,
    /// for the shader's shadowed corners and fog (`ui::draw_map`); `None` with both off.
    pub solid: Option<crate::frontend::Solid>,
    /// [`MapGrid::solid`] changed since it was last packed for the host.
    pub solid_changed: bool,
    /// Whether the shadowed corners are on: the solid cells are sent for the air too.
    pub shadows: bool,
    /// Whether the creatures cast shadows (on the overworld too, where [`MapGrid::shadows`] is
    /// off): their places and glyphs go in [`MapGrid::solid`].
    pub casters: bool,
    /// The air's look for the shader's fog (`ConsoleParams::air_*`: how it dims, how it glows,
    /// its linear colour), with the air on the cells in [`MapGrid::solid`]; `None` with it off.
    pub air: Option<([f32; 2], [f32; 3])>,
    /// The snow's linear colours for the shader, in full light and in shade
    /// (`ConsoleParams::snow_*`; `[snow]` in `data/weather.toml`), with the snow on the cells
    /// (`Console::set_snow`).
    pub snow: [[f32; 3]; 2],
}

impl MapGrid {
    /// Framebuffer position of the top-left corner of level position `p` (may be fractional).
    pub fn to_screen(&self, p: Vec2) -> Vec2 {
        self.origin + (p - self.level_origin.as_vec2()) * self.cell
    }

    /// Console coordinates of level position `p`.
    pub fn to_console(&self, p: Pos) -> IVec2 {
        IVec2::new(p.x, p.y) - self.level_origin
    }

    /// Forgets the run's solid field and the effects drawn over it (corner shadows, wall edges,
    /// drop shadows, the air, the snow), as on a fresh start: the empty field is sent again.
    pub fn forget_run(&mut self) {
        (self.solid, self.solid_changed, self.shadows) = (None, true, false);
        self.casters = false;
        (self.air, self.snow) = (None, Default::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_level_positions_to_pixels_and_cells() {
        let grid = MapGrid {
            level_origin: IVec2::new(10, 5),
            origin: Vec2::new(4.0, 40.0),
            cell: Vec2::new(11.0, 22.0),
            ..Default::default()
        };
        assert_eq!(grid.to_screen(Vec2::new(10.0, 5.0)), Vec2::new(4.0, 40.0));
        assert_eq!(grid.to_screen(Vec2::new(12.5, 6.0)), Vec2::new(31.5, 62.0));
        assert_eq!(grid.to_console(Pos::new(13, 5)), IVec2::new(3, 0));
    }
}
