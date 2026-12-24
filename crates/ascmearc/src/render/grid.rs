//! The map grid layer (layer 1): a console the map is drawn into, shown behind a clip
//! rectangle (the map viewport) with a sub-cell pixel offset, so the camera can scroll smoothly.
//!
//! The grid is one cell larger than the viewport in each direction: whatever the offset, the
//! viewport is fully covered and its edges never show gaps.

use super::console::Console;
use crate::render::Rect;
use ascmearc_simulation::Pos;
use ascmearc_simulation::content::TerrainId;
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
    /// What is drawn as it was until an effect strikes (`ui/held.rs`).
    pub held: crate::ui::held::Held,
    /// Where the terrain's glyph gives way to one over it ([`MapGrid::hide`]), sorted.
    pub gives_way: Vec<Pos>,
    /// The solid cells of the grid and a margin as the player knows them, and the air on them,
    /// for the shader's shadowed corners and fog (`ui::draw_map`); `None` with both off.
    pub solid: Option<crate::frontend::Solid>,
    /// [`MapGrid::solid`] was packed for the host since it last changed; at a start it was not,
    /// so the empty field replaces whatever the host held.
    pub solid_sent: bool,
    /// Whether the shadowed corners are on: the solid cells are sent for the air too.
    pub shadows: bool,
    /// The casters out of sight whose sky shadows fall in sight, from the last draw
    /// (`PerceptionView::hidden_casters`): each frame places their glyphs for their shadows'
    /// shapes (`ui::place_creature_shadows`).
    pub hidden_casters: Vec<ascmearc_simulation::perception::HiddenCaster>,
    /// The things the player knows past the console's edge whose glyph's ink may cast onto it,
    /// with that glyph, from the last draw; those out of sight are in `hidden_casters`.
    pub off_grid: Vec<(Pos, char)>,
    /// Cells of light round the grid, from the last draw (`lighting::margin`).
    pub margin: i32,
    /// The air's look for the shader's fog (`ConsoleParams::air_*`: how it dims, how it glows,
    /// its linear colour), with the air on the cells in [`MapGrid::solid`]; all 0 with it off.
    pub air: ([f32; 2], [f32; 3]),
    /// The snow's linear colours for the shader, in full light and in shade
    /// (`ConsoleParams::snow_*`; `[snow]` in `data/weather.toml`), with the snow on the cells
    /// (`Console::set_ground`).
    pub snow: [[f32; 3]; 2],
    /// The ground's noise profiles for the shader (`ConsoleParams::ground`), which the cells
    /// name (`Console::set_ground`).
    pub ground: [[f32; 4]; 2 * crate::frontend::GROUND_PROFILES],
}

/// Level position `p` as a point: its cell's top-left corner, in cells.
pub fn point(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

impl MapGrid {
    /// Framebuffer position of the top-left corner of level position `p` (may be fractional).
    pub fn to_screen(&self, p: Vec2) -> Vec2 {
        self.origin + (p - self.level_origin.as_vec2()) * self.cell
    }

    /// The level position drawn at `at` (framebuffer pixels), which may lie off the level; none
    /// outside the viewport. The other way round from [`MapGrid::to_screen`].
    pub fn pos_at(&self, at: Vec2) -> Option<Pos> {
        let (clip, cell) = (self.clip, (at - self.origin) / self.cell);
        let inside = at.cmpge(clip.min).all() && at.cmplt(clip.max).all();
        let p = self.level_origin + cell.floor().as_ivec2();
        inside.then_some(Pos::new(p.x, p.y))
    }

    /// Console coordinates of level position `p`.
    pub fn to_console(&self, p: Pos) -> IVec2 {
        IVec2::new(p.x, p.y) - self.level_origin
    }

    /// Hides the glyphs of the cells `gives_way` (sorted), and of the terrain the free-glyph
    /// layer draws; every other glyph shows.
    pub fn hide(&mut self, gives_way: Vec<Pos>) {
        let hidden: Vec<IVec2> = (gives_way.iter())
            .chain(self.free_terrain.iter().map(|(p, _)| p))
            .map(|&p| self.to_console(p))
            .collect();
        self.console.hide(&hidden);
        self.gives_way = gives_way;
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
