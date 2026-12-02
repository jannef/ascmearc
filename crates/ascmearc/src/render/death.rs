//! The death scene's sheet (`[death]` in `assets/data/title.toml`, #2391; docs/dev/rendering.md
//! "The death scene"): what the map showed when the run ended, copied once, and how each of its
//! cells looks at a moment as it drains of colour, turns to ink on parchment, and burns away.
//! Pure functions of the scene, the sheet, and the time; `ui/death_scene.rs` puts them on the
//! layers.

use super::console::Cell;
use super::free_glyph::FreeGlyph;
use super::grid::MapGrid;
use super::lighting::{CellLight, TERRAIN_FLOOR, VisualLight, exposure};
use super::title::noise::{folds, hash, smooth, unit};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::DeathScene;
use glam::{IVec2, Vec2, Vec3};

/// Salts that keep the noises apart.
const TURN: u64 = 0x2f0e_1c3a_0000_0001;
const FIRE: u64 = 0x2f0e_1c3a_0000_0002;
const MOTTLE: u64 = 0x2f0e_1c3a_0000_0003;
const BLOTCH: u64 = 0x2f0e_1c3a_0000_0004;
const HOLES: u64 = 0x2f0e_1c3a_0000_0005;
const FLAME: u64 = 0x2f0e_1c3a_0000_0006;

/// How many times a second a flame changes its glyph (with `flicker` on).
const FLICKER: f32 = 9.0;

/// How much of `heat` a burning cell's light takes at its hottest, and a browning one's.
const HEAT: f32 = 1.6;
const WARM: f32 = 0.5;

/// What the map showed when the run ended, on the title's grid.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// What its chance is drawn from.
    seed: u64,
    /// The title's grid: its cell (0, 0)'s corner, and a cell, in pixels.
    origin: Vec2,
    cell: Vec2,
    /// Its first cell on the title's grid, and its size in cells.
    pub at: IVec2,
    pub size: IVec2,
    /// Each cell as the map drew it, row-major.
    cells: Vec<Cell>,
    /// Each cell's light, as the console shader shaded it (the readability floor in it).
    light: Vec<CellLight>,
    /// The free glyphs over it (the creatures, the dying), moved with it onto the grid.
    glyphs: Vec<FreeGlyph>,
    /// Each cell on paper: its glyph's ink and its parchment, linear; and the light on it, the
    /// parchment's mottling and browning (in the light, so the shader eases it from cell to
    /// cell).
    paper: Vec<(Vec3, Vec3)>,
    tone: Vec<Vec3>,
    /// How strong each cell's ink is (0 to 1), for the free glyphs over it.
    ink: Vec<f32>,
    /// When each cell starts to turn to paper, and when it catches fire.
    turns: Vec<f32>,
    catches: Vec<f32>,
}

/// How a cell of the title's grid looks at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// The sheet: the cell, its glow (0 to 255), and its light.
    Paper(Cell, u8, CellLight),
    /// No paper: the night shows, this much of it.
    Night(f32),
}

impl Look {
    /// The light on the cell, `wash` being the night's there.
    pub fn light(self, wash: CellLight) -> CellLight {
        match self {
            Look::Paper(_, _, light) => light,
            Look::Night(a) => CellLight {
                rgb: wash.rgb * a,
                ..wash
            },
        }
    }
}

/// The scene's shares at time `t`: the colour drained, the night come up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub t: f32,
    pub drain: f32,
    pub night: f32,
    pub flicker: bool,
}

impl Moment {
    pub fn at(scene: &DeathScene, t: f32, flicker: bool) -> Self {
        Self {
            t,
            drain: share(scene.drain, t),
            night: share(scene.night, t),
            flicker,
        }
    }
}

/// How far `t` is through `[from, to]`, eased: 0 before, 1 after.
fn share([from, to]: [f32; 2], t: f32) -> f32 {
    if to <= from {
        return if t >= from { 1.0 } else { 0.0 };
    }
    smooth((t - from) / (to - from))
}

/// A colour as linear light.
fn lin(c: Rgb) -> Vec3 {
    super::title::lin(c)
}

/// Linear light as a colour.
fn srgb(c: Vec3) -> Rgb {
    let byte = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let s = if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    };
    Rgb::new(byte(c.x), byte(c.y), byte(c.z))
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

/// The run's light at a cell as an unfloored light gives it: the floor the console shader
/// lays under lit cells is in it, and a cell not lit (remembered, its colour already dimmed by
/// the map's draw) is fully lit.
fn floored(light: Option<CellLight>) -> CellLight {
    let full = CellLight {
        rgb: Vec3::ONE,
        saturation: 1.0,
        gain: 1.0,
    };
    let Some(l) = light else { return full };
    let channel = |c: f32| {
        if c <= 1.0 {
            exposure(c, TERRAIN_FLOOR)
        } else {
            c
        }
    };
    CellLight {
        rgb: Vec3::new(channel(l.rgb.x), channel(l.rgb.y), channel(l.rgb.z)),
        ..l
    }
}

impl Sheet {
    /// Copies the map as the run last drew it: the cells of `grid` in its viewport, their light
    /// in `light`, and the free glyphs over them in `glyphs`, onto the title's grid, whose cell
    /// (0, 0) has its corner at `origin`; and works out each cell's paper and fire.
    pub fn take(
        scene: &DeathScene,
        seed: u64,
        grid: &MapGrid,
        light: &VisualLight,
        glyphs: &[FreeGlyph],
        origin: Vec2,
    ) -> Option<Self> {
        let cell = grid.cell;
        if cell.min_element() <= 0.0 || (grid.clip.max - grid.clip.min).min_element() <= 0.0 {
            return None;
        }
        let on = |px: Vec2| ((px - origin) / cell).round().as_ivec2();
        let (at, end) = (on(grid.clip.min), on(grid.clip.max));
        let size = end - at;
        if size.min_element() <= 0 {
            return None;
        }
        // The run's grid cell on the title's cell (0, 0).
        let shift = on(grid.origin);
        let moved = (shift.as_vec2() * cell + origin) - grid.origin;
        let n = (size.x * size.y) as usize;
        let (mut cells, mut lights) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for y in at.y..end.y {
            for x in at.x..end.x {
                let s = IVec2::new(x, y) - shift;
                cells.push(grid.console.get(s.x, s.y).unwrap_or(Cell::BLANK));
                let level = (grid.level_origin + s).as_vec2() + 0.5;
                lights.push(floored(light.sample(level)));
            }
        }
        let glyphs = (glyphs.iter())
            .map(|g| FreeGlyph {
                pos: g.pos + moved,
                ..*g
            })
            .filter(|g| {
                let c = on(g.pos);
                c.cmpge(at).all() && c.cmplt(end).all()
            })
            .collect();
        let mut sheet = Self {
            seed,
            origin,
            cell,
            at,
            size,
            cells,
            light: lights,
            glyphs,
            paper: Vec::new(),
            ink: Vec::new(),
            tone: Vec::new(),
            turns: Vec::new(),
            catches: Vec::new(),
        };
        sheet.paint(scene, cell.y / cell.x);
        Some(sheet)
    }

    /// Works out each cell's paper, when it turns, and when it catches; `tall` is a cell's
    /// height over its width.
    fn paint(&mut self, scene: &DeathScene, tall: f32) {
        let seed = self.seed;
        let size = self.size;
        let (ink, parchment, stain) = (lin(scene.ink), lin(scene.parchment), lin(scene.stain));
        // Distances in cell widths, so the fire runs as fast across as down.
        let edge = |c: IVec2| {
            let near = c.min(size - 1 - c).as_vec2() + 0.5;
            (near.x).min(near.y * tall)
        };
        let deepest = (size.as_vec2() / 2.0 * Vec2::new(1.0, tall))
            .min_element()
            .max(1.0);
        // The fires inside: each somewhere in the sheet's middle, lit a while after the edges.
        let holes: Vec<(Vec2, f32)> = (0..scene.holes)
            .map(|k| {
                let h = |n: i32| unit(hash(seed ^ HOLES, IVec2::new(k as i32, n)));
                let place = Vec2::new(0.2 + 0.6 * h(0), 0.2 + 0.6 * h(1)) * size.as_vec2();
                (place, 0.25 + 0.35 * h(2))
            })
            .collect();
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        let mut order = Vec::with_capacity(self.cells.len());
        for (i, cell) in self.cells.iter().enumerate() {
            let c = IVec2::new(i as i32 % size.x, i as i32 / size.x);
            let p = c.as_vec2();
            // The parchment: mottled, browned towards the edges and in blotches.
            let mottle = folds(seed ^ MOTTLE, p * Vec2::new(0.35, 0.7), 3, None);
            let blotch =
                smooth((folds(seed ^ BLOTCH, p * Vec2::new(0.09, 0.18), 2, None) - 0.6) / 0.15);
            let rim = if scene.stain_reach > 0.0 {
                (1.0 - edge(c) / scene.stain_reach).clamp(0.0, 1.0).powi(2)
            } else {
                0.0
            };
            let bg = lin(cell.bg);
            let sheet = parchment.lerp(stain, 0.3 * luma(bg).min(1.0));
            let browned = Vec3::ONE.lerp(
                stain / parchment.max(Vec3::splat(1e-3)),
                rim.max(blotch * 0.6),
            );
            self.tone
                .push(browned * (1.0 + scene.grain * (mottle - 0.5) * 2.0));
            // The ink: stronger for a brighter glyph, with a touch of its own colour.
            let fg = lin(cell.fg);
            let strength = if cell.ch == ' ' {
                0.0
            } else {
                scene.faint + (1.0 - scene.faint) * (luma(fg) / 0.5).min(1.0)
            };
            let inked = sheet.lerp(ink, strength);
            let tinted = inked + (fg - Vec3::splat(luma(fg))) * scene.hue;
            self.paper.push((tinted.max(Vec3::ZERO), sheet));
            self.ink.push(strength);
            // Large soft patches, so neighbours turn nearly together.
            let n = folds(seed ^ TURN, p * Vec2::new(0.05, 0.1), 2, None);
            self.turns.push(((n - 0.2) / 0.6).clamp(0.0, 1.0));
            // The fire: from the nearest edge, or from the nearest fire inside.
            let mut fire = edge(c) / deepest;
            for &(place, lit) in &holes {
                let d = (p + 0.5 - place) * Vec2::new(1.0, tall);
                fire = fire.min(lit + d.length() / deepest);
            }
            let noise = folds(seed ^ FIRE, p * Vec2::new(0.2, 0.4), 3, None);
            let f = fire * (1.0 - scene.ragged) + noise * scene.ragged;
            least = least.min(f);
            most = most.max(f);
            order.push(f);
        }
        let [from, to] = scene.burn;
        let room = (to - from - scene.burning).max(0.0);
        let spread = (most - least).max(f32::EPSILON);
        self.catches = (order.iter())
            .map(|f| from + (f - least) / spread * room)
            .collect();
    }

    /// How far cell `i` has turned to paper at `t`.
    fn papered(&self, scene: &DeathScene, i: usize, t: f32) -> f32 {
        let [from, to] = scene.paper;
        let len = (to - from).max(0.0);
        let start = from + len * scene.patchy * self.turns[i];
        share([start, start + len * (1.0 - scene.patchy)], t)
    }

    /// The sheet's cell `c` (its own coordinates), if it has one.
    fn index(&self, c: IVec2) -> Option<usize> {
        (c.cmpge(IVec2::ZERO).all() && c.cmplt(self.size).all())
            .then(|| (c.y * self.size.x + c.x) as usize)
    }

    /// How the title's cell `g` looks at moment `m`.
    pub fn look(&self, scene: &DeathScene, g: IVec2, m: Moment) -> Look {
        let Some(i) = self.index(g - self.at) else {
            return Look::Night(m.night);
        };
        let t = m.t;
        let since = t - self.catches[i];
        if since >= scene.burning {
            return Look::Night(1.0);
        }
        let cell = self.cells[i];
        let run = self.light[i];
        let p = self.papered(scene, i, t);
        let (ink, sheet) = self.paper[i];
        let mut fg = lin(cell.fg).lerp(ink, p);
        let mut bg = lin(cell.bg).lerp(sheet, p);
        let mut light = CellLight {
            rgb: run.rgb.lerp(self.tone[i], p),
            saturation: mix(run.saturation * (1.0 - m.drain), 1.0, p),
            gain: mix(run.gain, 1.0, p),
        };
        let (mut ch, mut glow) = (cell.ch, 0u8);
        let heat = lin(scene.heat);
        let char = lin(scene.char);
        if since >= 0.0 {
            // Burning: a flame glyph, hot to cooling, over char, glowing less as it cools.
            let k = since / scene.burning;
            let glyphs: Vec<char> = scene.flame_glyphs.chars().collect();
            let beat = if m.flicker { (t * FLICKER) as i32 } else { 0 };
            let h = hash(self.seed ^ FLAME, IVec2::new(i as i32, beat));
            ch = glyphs[h as usize % glyphs.len()];
            fg = gradient(&scene.flame, k);
            bg = char;
            glow = ((1.0 - k) * scene.glow * 255.0).round() as u8;
            light = CellLight {
                rgb: Vec3::ONE + heat * HEAT * (1.0 - k),
                saturation: 1.0,
                gain: 1.0,
            };
        } else if since > -scene.scorch {
            // Browning ahead of the fire: the paper darkens towards char (in its light, so
            // the shader eases it from cell to cell), the ink sinks into it, and the fire's
            // light reaches it.
            let k = 1.0 + since / scene.scorch;
            let burnt = char / lin(scene.parchment).max(Vec3::splat(1e-3));
            light.rgb = light.rgb * Vec3::ONE.lerp(burnt, k * k * 0.85) + heat * WARM * k * k;
            fg = fg.lerp(bg, k * 0.7);
        }
        Look::Paper(
            Cell {
                ch,
                fg: srgb(fg),
                bg: srgb(bg),
            },
            glow,
            light,
        )
    }

    /// The free glyphs over the sheet at moment `m`: drained, inked as the cell under each
    /// turns to paper, fading as it browns, gone once it catches.
    pub fn glyphs<'a>(
        &'a self,
        scene: &'a DeathScene,
        m: Moment,
    ) -> impl Iterator<Item = FreeGlyph> + 'a {
        let ink = lin(scene.ink);
        self.glyphs.iter().filter_map(move |g| {
            let c = ((g.pos - self.origin) / self.cell).round().as_ivec2();
            let i = self.index(c - self.at)?;
            let since = m.t - self.catches[i];
            if since >= 0.0 {
                return None;
            }
            let fade = if since > -scene.scorch {
                -since / scene.scorch
            } else {
                1.0
            };
            let rgb = Vec3::new(g.color.red, g.color.green, g.color.blue);
            let drained = rgb.lerp(Vec3::splat(luma(rgb)), m.drain);
            let strength = scene.faint + (1.0 - scene.faint) * (luma(rgb) / 0.5).min(1.0);
            let inked = self.paper[i].1.lerp(ink, strength.max(self.ink[i]));
            let tinted = inked + (rgb - Vec3::splat(luma(rgb))) * scene.hue;
            let out = drained.lerp(tinted.max(Vec3::ZERO), self.papered(scene, i, m.t));
            let mut glyph = *g;
            glyph.color.red = out.x;
            glyph.color.green = out.y;
            glyph.color.blue = out.z;
            glyph.color.alpha *= fade;
            Some(glyph)
        })
    }

    /// When the last cell is gone.
    pub fn burnt(&self, scene: &DeathScene) -> f32 {
        self.catches.iter().fold(0.0, |a: f32, &b| a.max(b)) + scene.burning
    }

    /// The cells burning at `t` (their index on the sheet, the moment they caught, and their
    /// cell on the title's grid).
    pub fn burning(
        &self,
        scene: &DeathScene,
        t: f32,
        linger: f32,
    ) -> impl Iterator<Item = (usize, f32, IVec2)> + '_ {
        let burning = scene.burning;
        (self.catches.iter().enumerate())
            .filter(move |&(_, &c)| t >= c && t < c + burning + linger)
            .map(move |(i, &c)| {
                let at = self.at + IVec2::new(i as i32 % self.size.x, i as i32 / self.size.x);
                (i, c, at)
            })
    }
}

/// The colour `k` (0 to 1) along `colors`, linear.
fn gradient(colors: &[Rgb], k: f32) -> Vec3 {
    let last = colors.len().saturating_sub(1);
    if last == 0 {
        return colors.first().map_or(Vec3::ZERO, |&c| lin(c));
    }
    let at = k.clamp(0.0, 1.0) * last as f32;
    let i = (at.floor() as usize).min(last - 1);
    lin(colors[i]).lerp(lin(colors[i + 1]), at - i as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Rect;
    use crate::render::color::LinearRgba;

    fn scene() -> DeathScene {
        let content = ascmearc_assets::content().expect("the content");
        let title = content.title().expect("the title scene");
        title.death.clone().expect("the death scene")
    }

    const CELL: Vec2 = Vec2::new(10.0, 20.0);
    /// The title's grid: its cell (0, 0) one cell up and left of the window's corner.
    const ORIGIN: Vec2 = Vec2::new(-10.0, -20.0);

    /// A map of 12 by 7 cells under a viewport two rows down the window, a wall in its
    /// corner, a creature on it, and nothing drawn in its last row.
    fn grid() -> (MapGrid, Vec<FreeGlyph>) {
        let mut grid = MapGrid {
            cell: CELL,
            origin: Vec2::new(0.0, 40.0),
            level_origin: IVec2::new(5, 3),
            clip: Rect::from_corners(Vec2::new(0.0, 40.0), Vec2::new(120.0, 180.0)),
            ..MapGrid::default()
        };
        grid.console.resize(13, 8);
        let floor = Cell {
            ch: '.',
            fg: Rgb::new(0x80, 0x80, 0x80),
            bg: Rgb::new(0x10, 0x10, 0x10),
        };
        grid.console.fill(0, 0, 13, 6, floor);
        let wall = Cell {
            ch: '#',
            fg: Rgb::new(0xc0, 0x80, 0x40),
            bg: Rgb::new(0x30, 0x20, 0x10),
        };
        grid.console.put(0, 0, wall);
        let rat = FreeGlyph::upright(Vec2::new(30.0, 60.0), 'r', LinearRgba::rgb(0.6, 0.3, 0.2));
        (grid, vec![rat])
    }

    fn sheet(scene: &DeathScene) -> Sheet {
        let (grid, glyphs) = grid();
        let light = VisualLight::default();
        Sheet::take(scene, 7, &grid, &light, &glyphs, ORIGIN).expect("a sheet")
    }

    fn at(scene: &DeathScene, t: f32) -> Moment {
        Moment::at(scene, t, false)
    }

    fn paper(look: Look) -> (Cell, u8, CellLight) {
        match look {
            Look::Paper(cell, glow, light) => (cell, glow, light),
            Look::Night(a) => panic!("night {a}, not paper"),
        }
    }

    #[test]
    fn the_sheet_is_the_viewport_on_the_titles_cells() {
        let scene = scene();
        let sheet = sheet(&scene);
        assert_eq!(
            (sheet.at, sheet.size),
            (IVec2::new(1, 3), IVec2::new(12, 7))
        );
        // The creature, on the map's cell (3, 1), stays where it was on the screen.
        let [rat] = sheet.glyphs.as_slice() else {
            panic!("one glyph: {:?}", sheet.glyphs);
        };
        assert_eq!(rat.pos, Vec2::new(30.0, 60.0));
        // Before anything happens, each cell is as the map drew it, fully lit (a cell the run
        // did not light keeps the colour it was drawn in).
        let (wall, glow, light) = paper(sheet.look(&scene, sheet.at, at(&scene, 0.0)));
        assert_eq!(wall.ch, '#');
        assert_eq!(wall.fg, Rgb::new(0xc0, 0x80, 0x40));
        assert_eq!(wall.bg, Rgb::new(0x30, 0x20, 0x10));
        assert_eq!((glow, light.rgb, light.saturation), (0, Vec3::ONE, 1.0));
        // Off the sheet the night shows, as much of it as has come up.
        let (early, late) = (at(&scene, 0.0), at(&scene, scene.night[1]));
        assert_eq!(sheet.look(&scene, IVec2::ZERO, early), Look::Night(0.0));
        assert_eq!(sheet.look(&scene, IVec2::ZERO, late), Look::Night(1.0));
    }

    #[test]
    fn the_runs_light_keeps_its_floor() {
        let lit = Some(CellLight {
            rgb: Vec3::new(0.0, 0.5, 2.0),
            saturation: 0.8,
            gain: 1.0,
        });
        let l = floored(lit);
        assert!((l.rgb.x - TERRAIN_FLOOR).abs() < 1e-6, "{l:?}");
        assert!((l.rgb.y - exposure(0.5, TERRAIN_FLOOR)).abs() < 1e-6);
        assert_eq!((l.rgb.z, l.saturation), (2.0, 0.8));
        assert_eq!(floored(None).rgb, Vec3::ONE);
    }

    #[test]
    fn the_colour_drains_then_the_map_is_ink_on_parchment() {
        let scene = scene();
        let sheet = sheet(&scene);
        let drained = at(&scene, scene.drain[1].min(scene.paper[0]));
        let (_, _, light) = paper(sheet.look(&scene, sheet.at, drained));
        assert!(light.saturation < 0.1, "{light:?}");
        // Turned well before the fire comes near.
        let scene = DeathScene {
            paper: [1.0, 2.0],
            ..scene
        };
        let sheet = self::sheet(&scene);
        // Once turned, the never seen last row is bare parchment, and the wall is in ink.
        let turned = at(&scene, scene.paper[1]);
        let (blank, _, light) = paper(sheet.look(&scene, sheet.at + IVec2::new(5, 6), turned));
        assert_eq!((blank.ch, blank.bg), (' ', scene.parchment));
        assert!((light.saturation - 1.0).abs() < 1e-6);
        let (wall, _, _) = paper(sheet.look(&scene, sheet.at, turned));
        assert!(luma(lin(wall.fg)) < luma(lin(wall.bg)), "{wall:?}");
    }

    #[test]
    fn the_fire_eats_in_from_the_edges_and_leaves_the_night() {
        let scene = DeathScene {
            ragged: 0.0,
            holes: 0,
            ..scene()
        };
        let sheet = sheet(&scene);
        let catches = |c: IVec2| sheet.catches[(c.y * sheet.size.x + c.x) as usize];
        let (corner, middle) = (IVec2::ZERO, IVec2::new(6, 3));
        assert!(catches(corner) < catches(middle));
        assert!((catches(corner) - scene.burn[0]).abs() < 1e-4);
        assert!(sheet.burnt(&scene) <= scene.burn[1] + 1e-4);
        // Burning: a flame glyph that glows; then a hole.
        let burning = at(&scene, catches(corner) + 0.01);
        let (cell, glow, _) = paper(sheet.look(&scene, sheet.at, burning));
        assert!(
            scene.flame_glyphs.contains(cell.ch) && glow > 0,
            "{cell:?} {glow}"
        );
        let gone = at(&scene, catches(corner) + scene.burning + 1e-3);
        assert_eq!(sheet.look(&scene, sheet.at, gone), Look::Night(1.0));
        // The creature goes as its cell catches.
        let rat = catches(IVec2::new(3, 1));
        assert_eq!(sheet.glyphs(&scene, at(&scene, rat)).count(), 0);
        let before = at(&scene, rat - scene.scorch - 0.01);
        assert_eq!(sheet.glyphs(&scene, before).count(), 1);
        // At the end everything is night.
        let end = at(&scene, sheet.burnt(&scene) + 1e-3);
        for y in 0..sheet.size.y {
            for x in 0..sheet.size.x {
                let g = sheet.at + IVec2::new(x, y);
                assert_eq!(sheet.look(&scene, g, end), Look::Night(1.0), "{g}");
            }
        }
    }

    #[test]
    fn the_same_sheet_every_time() {
        let scene = scene();
        let (a, b) = (sheet(&scene), sheet(&scene));
        assert_eq!(a.catches, b.catches);
        assert_eq!(a.paper, b.paper);
        let m = at(&scene, 12.3);
        let g = a.at + IVec2::new(4, 2);
        assert_eq!(a.look(&scene, g, m), b.look(&scene, g, m));
    }
}
