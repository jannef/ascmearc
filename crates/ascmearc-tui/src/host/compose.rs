//! The terminal's picture: what the host keeps of the frames,
//! composed into a grid of terminal cells back to front. The map console under its flat light;
//! the free glyphs snapped to the cells under their centres; the tints and the frosts' tints;
//! the UI console over all. What only a GPU draws (glow, particles, bloom, the burn, the warp,
//! the occlusion, the air, the highlights, animation) is not drawn. Behind the death screen the
//! run's last map stands still as ink on the paper it turned to.

use super::chars;
use super::light::MapLight;
use super::screen::Cell;
use super::shade::{LUMA, TERRAIN_FLOOR, shade};
use super::snow::snowed;
use ascmearc_engine::{
    BurnField, Cells, ConsoleParams, Frame, FreeGlyphParams, GLYPH_GLOW, GLYPH_LIGHT, GLYPH_LIT,
    GLYPH_MORPH, GlyphInstance, HIDDEN, LightParams, PictureParams, Post,
};
use glam::Vec3;

/// The least height of a free glyph drawn, in cells: smaller ones are marks and dabs.
const LEAST_GLYPH: f32 = 0.75;

/// What the host keeps of the frames: what changes rarely as last sent, the rest as the last
/// frame said it.
#[derive(Debug, Default)]
pub struct Picture {
    chars: Vec<char>,
    map: (ConsoleParams, Cells),
    light: MapLight,
    light_params: LightParams,
    glyphs: (FreeGlyphParams, Vec<GlyphInstance>),
    post: Post,
    ui: (ConsoleParams, Cells),
    /// The run's kept picture, when the last frame showed one, and its paper.
    kept: Option<PictureParams>,
    paper: BurnField,
}

/// A cell being composed: colours linear.
#[derive(Clone, Copy, Debug)]
struct Lit {
    ch: char,
    fg: Vec3,
    bg: Vec3,
}

const BLACK: Lit = Lit {
    ch: ' ',
    fg: Vec3::ZERO,
    bg: Vec3::ZERO,
};

impl Picture {
    /// Takes what a frame carries.
    pub fn take(&mut self, frame: Frame) {
        if let Some(atlas) = frame.atlas {
            self.chars = atlas.chars;
        }
        self.post = frame.post;
        self.ui.0 = frame.ui.params;
        if let Some(cells) = frame.ui.cells {
            self.ui.1 = cells;
        }
        self.kept = frame.picture.as_ref().map(|picture| picture.params);
        if let Some(picture) = frame.picture {
            // The map stays the one the picture is of, the last taken before it.
            self.paper = picture.field.unwrap_or(std::mem::take(&mut self.paper));
            return;
        }
        self.map.0 = frame.map.params;
        if let Some(cells) = frame.map.cells {
            self.map.1 = cells;
        }
        if let Some(light) = frame.light {
            self.light.take(light);
        }
        self.light_params = frame.light_params;
        self.glyphs.0 = frame.glyphs.params;
        if let Some(instances) = frame.glyphs.instances {
            self.glyphs.1 = instances;
        }
    }

    /// The picture as `size` terminal cells (columns, rows), each character as `--ascii` asks
    /// ([`chars::shown`]).
    pub fn compose(&self, size: [u16; 2], ascii: bool) -> Vec<Cell> {
        let mut grid = Grid {
            size: size.map(usize::from),
            cell: self.ui.0.cell_size.map(|side| side.max(1.0)),
            cells: vec![BLACK; usize::from(size[0]) * usize::from(size[1])],
        };
        self.map(&mut grid);
        self.glyphs(&mut grid);
        if let Some(picture) = &self.kept {
            self.ink(&mut grid, picture);
        }
        for tint in &self.post.tints {
            let rgb = Vec3::from_slice(&tint.color);
            grid.over(tint.clip.min, tint.clip.max, |at| (rgb, tint.opacity(at)));
        }
        for frost in &self.post.frosts {
            let rgb = Vec3::from_slice(&frost.tint);
            grid.over(frost.clip.min, frost.clip.max, |_| (rgb, frost.tint[3]));
        }
        self.ui(&mut grid);
        (grid.cells.iter())
            .map(|lit| Cell {
                ch: chars::shown(lit.ch, ascii),
                fg: lit.fg.to_array().map(srgb),
                bg: lit.bg.to_array().map(srgb),
            })
            .collect()
    }

    /// The character of a cell's slot, a space past the atlas.
    fn char_of(&self, slot: usize) -> char {
        self.chars.get(slot).copied().unwrap_or(' ')
    }

    /// The map console: each cell on the terminal's column and row nearest to it (the camera's
    /// slide snaps), inside its clip, under its snow ([`snowed`]) and its flat light
    /// ([`MapLight::at`]) or, remembered, darkened with the view.
    fn map(&self, grid: &mut Grid) {
        let (params, cells) = &self.map;
        if params.cell_size.contains(&0.0) {
            return;
        }
        let dim = 1.0 - params.dim;
        let [w, h] = cells.size.map(|side| side as usize);
        for (row, col) in (0..h).flat_map(|row| (0..w).map(move |col| (row, col))) {
            let place = [col, row].map(|i| i as f32);
            let at: [f32; 2] = std::array::from_fn(|k| {
                ((params.origin[k] / params.cell_size[k]).round() + place[k] + 0.5) * grid.cell[k]
            });
            let inside = (0..2).all(|k| params.clip_min[k] <= at[k] && at[k] < params.clip_max[k]);
            let i = (row * w + col) * 4;
            let (fg, bg) = (&cells.fg[i..i + 4], &cells.bg[i..i + 4]);
            let Some(k) = grid.index(at).filter(|_| inside && (fg[3] | bg[3]) != 0) else {
                continue;
            };
            let slot = usize::from(u16::from_le_bytes([cells.glyphs[i], cells.glyphs[i + 1]]));
            let light = (self.light).at(&self.light_params, [col, row].map(|v| v as i32));
            let (mut fg, mut bg) = (linear(fg), linear(bg));
            if let Some(&[depth, glyph, _, _, trodden, _, _, _, ref stain @ ..]) =
                cells.ground.get(3 * i..3 * i + 12)
                && (depth > 0 || stain[3] > 0)
            {
                let white = [params.snow_color, params.snow_shade].map(Vec3::from);
                (fg, bg) = snowed(fg, bg, [depth, glyph, trodden], stain, light, white);
            }
            let (fg, bg) = match light {
                Some(light) => {
                    let floor = TERRAIN_FLOOR * dim;
                    (shade(fg, light, floor), shade(bg, light, floor))
                }
                None => (fg * dim, bg * dim),
            };
            let hidden = (cells.anims.get(i + 3)).is_some_and(|&b| b & HIDDEN != 0);
            let ch = if cells.fg[i + 3] == 0 || hidden {
                ' '
            } else {
                self.char_of(slot)
            };
            grid.cells[k] = Lit { ch, fg, bg };
        }
    }

    /// The free glyphs at least [`LEAST_GLYPH`] of a cell high, in order, each on the cell under
    /// its centre, at rest (the nearer of a morph's two), lit as the GPU lights it but flat,
    /// over the cell's background by its alpha.
    fn glyphs(&self, grid: &mut Grid) {
        let (params, glyphs) = &self.glyphs;
        let map = &self.map.0;
        for g in glyphs {
            if g.max[1] - g.min[1] < LEAST_GLYPH * map.cell_size[1] {
                continue;
            }
            let centre = [0, 1].map(|k| (g.min[k] + g.max[k]) * 0.5);
            let inside =
                (0..2).all(|k| map.clip_min[k] <= centre[k] && centre[k] < map.clip_max[k]);
            let flags = g.glyph[1];
            let morphed = flags & GLYPH_MORPH != 0 && f32::from_bits(g.morph[1]) > 0.5;
            let ch = self.char_of(if morphed { g.morph[0] } else { g.glyph[0] } as usize);
            let Some(k) = grid.index(centre).filter(|_| inside && ch != ' ') else {
                continue;
            };
            let mut rgb = Vec3::from_slice(&g.color);
            if flags & GLYPH_LIT != 0 {
                let cell = |x: f32, y: f32| [x.floor() as i32, y.floor() as i32];
                let light = (self
                    .light
                    .at(&self.light_params, cell(g.light[0], g.light[1])))
                .or_else(|| {
                    self.light
                        .at(&self.light_params, cell(g.light[2], g.light[3]))
                });
                rgb = match light {
                    Some(light) => shade(rgb, light, g.shade[0] * params.keep),
                    None => rgb * params.keep,
                };
            } else if flags & GLYPH_LIGHT != 0 {
                rgb *= params.keep;
            }
            if flags & GLYPH_GLOW != 0 {
                rgb = rgb.min(Vec3::ONE);
            }
            let under = &mut grid.cells[k];
            let alpha = g.color[3].clamp(0.0, 1.0);
            if ch == '█' {
                // A full block is a wash over the cell and what it shows.
                (under.fg, under.bg) = (under.fg.lerp(rgb, alpha), under.bg.lerp(rgb, alpha));
            } else {
                (under.ch, under.fg) = (ch, under.bg.lerp(rgb, alpha));
            }
        }
    }

    /// The kept picture's cells as ink on its paper, a glyph as strong as it was bright.
    fn ink(&self, grid: &mut Grid, picture: &PictureParams) {
        let [w, h] = self.paper.size.map(|side| side as usize);
        for (k, cell) in grid.cells.iter_mut().enumerate() {
            // Stretched over a terminal resized since.
            let (col, row) = (k % grid.size[0], k / grid.size[0]);
            let i = 16 * (row * h / grid.size[1] * w + col * w / grid.size[0]);
            let texel = self.paper.texels[i..i + 12].as_chunks().0;
            cell.bg = Vec3::from_array([0, 1, 2].map(|c| f32::from_ne_bytes(texel[c])));
            let bright = (2.0 * cell.fg.dot(LUMA)).min(1.0);
            let strength = picture.faint + (1.0 - picture.faint) * bright;
            cell.fg = cell.bg.lerp(Vec3::from(picture.ink), strength);
        }
    }

    /// The UI console: a cell's background over what is under it by its alpha, and its glyph
    /// over that; where it has no glyph, what is under it shows through the background.
    fn ui(&self, grid: &mut Grid) {
        let cells = &self.ui.1;
        let [w, h] = cells.size.map(|side| side as usize);
        for row in 0..grid.size[1].min(h) {
            for col in 0..grid.size[0].min(w) {
                let i = (row * w + col) * 4;
                let (fg, bg) = (&cells.fg[i..i + 4], &cells.bg[i..i + 4]);
                let slot = usize::from(u16::from_le_bytes([cells.glyphs[i], cells.glyphs[i + 1]]));
                let ch = if fg[3] == 0 { ' ' } else { self.char_of(slot) };
                let under = &mut grid.cells[row * grid.size[0] + col];
                let alpha = |a: u8| f32::from(a) / 255.0;
                under.bg = under.bg.lerp(linear(bg), alpha(bg[3]));
                if ch != ' ' {
                    (under.ch, under.fg) = (ch, under.bg.lerp(linear(fg), alpha(fg[3])));
                } else if bg[3] == 255 {
                    (under.ch, under.fg) = (' ', under.bg);
                } else {
                    under.fg = under.fg.lerp(linear(bg), alpha(bg[3]));
                }
            }
        }
    }
}

/// The grid being composed, and the terminal's cell in the client's pixels.
struct Grid {
    size: [usize; 2],
    cell: [f32; 2],
    cells: Vec<Lit>,
}

impl Grid {
    /// The terminal cell at the pixel `at`, if on the screen.
    fn index(&self, at: [f32; 2]) -> Option<usize> {
        let [col, row] = [0, 1].map(|k| (at[k] / self.cell[k]).floor());
        let fits = |v: f32, n: usize| v >= 0.0 && (v as usize) < n;
        (fits(col, self.size[0]) && fits(row, self.size[1]))
            .then(|| row as usize * self.size[0] + col as usize)
    }

    /// A colour over the cells whose centres lie in `min`..`max`, by the share `over` gives at
    /// the centre.
    fn over(&mut self, min: [f32; 2], max: [f32; 2], over: impl Fn([f32; 2]) -> (Vec3, f32)) {
        for (k, cell) in self.cells.iter_mut().enumerate() {
            let place = [k % self.size[0], k / self.size[0]];
            let at: [f32; 2] = std::array::from_fn(|i| (place[i] as f32 + 0.5) * self.cell[i]);
            if (0..2).all(|i| min[i] <= at[i] && at[i] < max[i]) {
                let (rgb, share) = over(at);
                let share = share.clamp(0.0, 1.0);
                (cell.fg, cell.bg) = (cell.fg.lerp(rgb, share), cell.bg.lerp(rgb, share));
            }
        }
    }
}

/// A colour's sRGB bytes (its alpha unread) as linear red, green, and blue.
pub fn linear(rgba: &[u8]) -> Vec3 {
    Vec3::from_array([0, 1, 2].map(|i| {
        let c = f32::from(rgba[i]) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }))
}

/// A linear channel as an sRGB byte, clamped to the display's range.
fn srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_engine::{Frost, Light, LightCells, Rect, Tint};

    const CELL: [f32; 2] = [10.0, 20.0];

    fn params(origin: [f32; 2]) -> ConsoleParams {
        ConsoleParams {
            origin,
            cell_size: CELL,
            clip_min: [0.0; 2],
            clip_max: [1000.0; 2],
            ..ConsoleParams::default()
        }
    }

    /// A console of one row: each cell its slot and its glyph's and background's sRGB bytes.
    fn row(cells: &[(u8, [u8; 4], [u8; 4])]) -> Cells {
        Cells {
            size: [cells.len() as u32, 1],
            glyphs: cells.iter().flat_map(|c| [c.0, 0, 0, 0]).collect(),
            fg: cells.iter().flat_map(|c| c.1).collect(),
            bg: cells.iter().flat_map(|c| c.2).collect(),
            ..Cells::default()
        }
    }

    const WHITE: [u8; 4] = [255; 4];
    const NONE: [u8; 4] = [0; 4];
    const OPAQUE_BLACK: [u8; 4] = [0, 0, 0, 255];

    fn picture(map: Cells, origin: [f32; 2]) -> Picture {
        Picture {
            chars: vec![' ', 'a', 'b', 'g', 'U'],
            map: (params(origin), map),
            ui: (params([0.0; 2]), Cells::default()),
            ..Picture::default()
        }
    }

    fn cell(ch: char, fg: [u8; 3], bg: [u8; 3]) -> Cell {
        Cell { ch, fg, bg }
    }

    /// A lit cell is its colours shaded by its flat light with the floor the dimming leaves; a
    /// remembered one is darkened with the view.
    #[test]
    fn a_map_cell_takes_its_flat_light_and_a_remembered_one_the_dim() {
        let mut picture = picture(
            row(&[(1, WHITE, OPAQUE_BLACK), (2, WHITE, OPAQUE_BLACK)]),
            [0.0; 2],
        );
        picture.map.0.dim = 0.5;
        // The light grid with its margin: map cell 0 lit, at half light and full colour.
        let mut flags = vec![0; 4 * 3 * 4];
        flags[5 * 4..5 * 4 + 2].copy_from_slice(&[1, 255]);
        let base = (0..12)
            .flat_map(|_| [0.5f32, 0.5, 0.5, 0.0])
            .flat_map(f32::to_ne_bytes)
            .collect();
        picture.light.take(Light {
            size: [4, 3],
            margin: 1,
            flags,
            cells: Some(LightCells {
                base,
                ..LightCells::default()
            }),
        });
        let lit = srgb(0.12 * 0.5 + (1.0 - 0.12 * 0.5) * 0.5);
        let lit_black = srgb(0.0);
        let grid = picture.compose([2, 1], false);
        assert_eq!(grid[0], cell('a', [lit; 3], [lit_black; 3]));
        assert_eq!(grid[1], cell('b', [srgb(0.5); 3], [0; 3]));
    }

    /// Whole snow on a map cell (`Cells::ground`) in full light: the ground takes the snow's
    /// colour, a glyph it buries pales toward the snow's shade to a trace of its own, and one it
    /// leaves whole, too light to read on the snow, turns dark.
    #[test]
    fn snow_covers_the_ground_and_pales_or_darkens_the_glyph() {
        let green = [0, 128, 0, 255];
        let mut map = row(&[(1, green, OPAQUE_BLACK), (2, WHITE, OPAQUE_BLACK)]);
        map.ground = [
            [50, 254, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            [50, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ]
        .concat();
        let mut picture = picture(map, [0.0; 2]);
        (picture.map.0.snow_color, picture.map.0.snow_shade) = ([1.0; 3], [0.5; 3]);
        let mut flags = vec![0; 4 * 3 * 4];
        for i in [5, 6] {
            flags[i * 4..i * 4 + 2].copy_from_slice(&[1, 255]);
        }
        let base = (0..12)
            .flat_map(|_| [1.0f32, 1.0, 1.0, 0.0])
            .flat_map(f32::to_ne_bytes)
            .collect();
        picture.light.take(Light {
            size: [4, 3],
            margin: 1,
            flags,
            cells: Some(LightCells {
                base,
                ..LightCells::default()
            }),
        });
        let trace = |c: f32| srgb(c * 0.3 + 0.5 * 0.7);
        let grid = picture.compose([2, 1], false);
        let pale = [trace(0.0), trace(linear(&green).y), trace(0.0)];
        assert_eq!(grid[0], cell('a', pale, [255; 3]));
        assert_eq!(grid[1], cell('b', [srgb(0.12); 3], [255; 3]));
        // A centimetre trodden firm covers the ground whole, in the trodden tint, its glyph buried.
        picture.map.1.ground[..5].copy_from_slice(&[5, 1, 0, 0, 255]);
        let grid = picture.compose([2, 1], false);
        assert_eq!(grid[0], cell('a', pale, [0.70, 0.74, 0.82].map(srgb)));
        // Blood that hides all of it shows as it is on the snow.
        picture.map.1.ground[8..12].copy_from_slice(&[110, 14, 12, 255]);
        let grid = picture.compose([2, 1], false);
        assert_eq!(grid[0].bg, [110, 14, 12]);
    }

    /// A hidden glyph is not drawn, its background is.
    #[test]
    fn a_hidden_glyph_leaves_its_background() {
        let mut map = row(&[(1, WHITE, WHITE), (2, WHITE, WHITE)]);
        map.anims = vec![0, 0, 0, HIDDEN, 0, 0, 0, 0];
        let grid = picture(map, [0.0; 2]).compose([2, 1], false);
        assert_eq!(
            [0, 1].map(|i| (grid[i].ch, grid[i].bg)),
            [(' ', [255; 3]), ('b', [255; 3])]
        );
    }

    /// Behind the death screen the map is the last one before it, in ink on the paper, whatever the
    /// frames draw under the picture.
    #[test]
    fn a_kept_picture_is_the_last_map_in_ink_on_paper() {
        let mut picture = picture(row(&[(1, WHITE, OPAQUE_BLACK)]), [0.0; 2]);
        let mut frame = Frame {
            picture: Some(ascmearc_engine::Picture {
                params: PictureParams {
                    ink: [0.0, 0.0, 1.0],
                    ..PictureParams::default()
                },
                field: Some(BurnField::paper([1, 1], [([1.0; 3], 0.0)])),
            }),
            ..Frame::default()
        };
        frame.map.cells = Some(row(&[(2, WHITE, WHITE)]));
        frame.ui.params = picture.ui.0;
        picture.take(frame);
        let grid = picture.compose([2, 1], false);
        assert_eq!(grid[0], cell('a', [0, 0, 255], [255; 3]));
        assert_eq!(grid[1].bg, [255; 3], "the paper is stretched");
    }

    /// The camera's slide within a cell snaps to the nearest column.
    #[test]
    fn the_maps_slide_snaps_to_the_nearest_column() {
        let map = row(&[(1, WHITE, NONE), (2, WHITE, NONE)]);
        assert_eq!(
            picture(map.clone(), [-4.0, 0.0]).compose([1, 1], false)[0].ch,
            'a'
        );
        assert_eq!(picture(map, [-6.0, 0.0]).compose([1, 1], false)[0].ch, 'b');
    }

    fn glyph(min: [f32; 2], size: [f32; 2], slot: u32, color: [f32; 4]) -> GlyphInstance {
        GlyphInstance {
            min,
            max: [min[0] + size[0], min[1] + size[1]],
            color,
            glyph: [slot, 0, 0, 0],
            ..GlyphInstance::default()
        }
    }

    fn with_glyphs(glyphs: Vec<GlyphInstance>) -> Picture {
        let mut picture = picture(row(&[(1, WHITE, OPAQUE_BLACK); 3]), [0.0; 2]);
        picture.glyphs = (
            FreeGlyphParams {
                keep: 1.0,
                ..FreeGlyphParams::default()
            },
            glyphs,
        );
        picture
    }

    /// A creature between two cells lands on the one under its centre, its colour over the
    /// cell's background by its alpha; a mark smaller than three quarters of a cell is dropped.
    #[test]
    fn a_creature_lands_on_the_cell_under_its_centre_and_a_mark_is_dropped() {
        let creature = glyph([13.0, 2.0], CELL, 3, [1.0, 0.0, 0.0, 0.5]);
        let mark = glyph([21.0, 0.0], [10.0, 14.0], 4, [1.0; 4]);
        let grid = with_glyphs(vec![creature, mark]).compose([3, 1], false);
        assert_eq!(grid[1], cell('g', [srgb(0.5), 0, 0], [0; 3]));
        assert_eq!(grid[2].ch, 'a');
    }

    /// A lit glyph takes the light at its point with its own floor, times what the view keeps;
    /// where no light is, its colour times that.
    #[test]
    fn a_lit_glyph_is_shaded_at_its_point_with_its_floor() {
        let mut lit = glyph([0.0; 2], CELL, 3, [1.0; 4]);
        (lit.glyph[1], lit.light, lit.shade) = (GLYPH_LIT, [5.0, 5.0, 5.0, 5.0], [0.3, 0.0]);
        let mut picture = with_glyphs(vec![lit]);
        picture.glyphs.0.keep = 0.5;
        assert_eq!(picture.compose([1, 1], false)[0].fg, [srgb(0.5); 3]);
        // Its point, map cell (0, 0), lit and dark: the floor times the keep.
        let mut flags = vec![0; 9 * 4];
        flags[4 * 4..4 * 4 + 2].copy_from_slice(&[1, 255]);
        picture.light.take(Light {
            size: [3, 3],
            margin: 1,
            flags,
            cells: Some(LightCells {
                base: vec![0; 9 * 16],
                ..LightCells::default()
            }),
        });
        picture.glyphs.1[0].light = [0.5; 4];
        assert_eq!(picture.compose([1, 1], false)[0].fg, [srgb(0.15); 3]);
    }

    /// Back to front: the map, a tint over it, a frost's tint over that, and the UI over all,
    /// whose transparent cell shows what is under it.
    #[test]
    fn tints_and_frosts_lie_over_the_map_and_the_ui_over_all() {
        let mut picture = picture(row(&[(1, WHITE, OPAQUE_BLACK); 3]), [0.0; 2]);
        let all = Rect {
            min: [0.0; 2],
            max: [1000.0; 2],
        };
        picture.post.tints = vec![Tint {
            clip: all,
            color: [0.0, 0.0, 0.0, 0.5],
            falloff: None,
        }];
        picture.post.frosts = vec![Frost {
            clip: Rect {
                min: [20.0, 0.0],
                ..all
            },
            sigma: 1.0,
            tint: [0.0, 0.0, 1.0, 1.0],
            haze: Default::default(),
        }];
        picture.ui.1 = row(&[(0, NONE, NONE), (4, WHITE, OPAQUE_BLACK), (0, NONE, NONE)]);
        let grid = picture.compose([3, 1], false);
        assert_eq!(grid[0], cell('a', [srgb(0.5); 3], [0; 3]));
        assert_eq!(grid[1], cell('U', [255; 3], [0; 3]));
        assert_eq!(grid[2], cell('a', [0, 0, 255], [0, 0, 255]));
    }

    /// A UI cell's glyph over its background; a background with no glyph hides what is under it.
    #[test]
    fn a_ui_cell_shows_its_slots_character_or_hides_the_map() {
        let mut picture = picture(row(&[(1, WHITE, OPAQUE_BLACK); 2]), [0.0; 2]);
        picture.ui.1 = row(&[
            (4, [200, 100, 50, 255], NONE),
            (4, [200, 100, 50, 0], WHITE),
        ]);
        let grid = picture.compose([3, 1], true);
        assert_eq!(grid[0], cell('U', [200, 100, 50], [0; 3]));
        assert_eq!(grid[1], cell(' ', [255; 3], [255; 3]));
        assert_eq!(grid[2], cell(' ', [0; 3], [0; 3]));
    }
}
