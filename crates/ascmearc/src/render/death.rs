//! The death scene's sheet (`[death]` in `assets/data/title.toml`, #2391; docs/dev/rendering.md
//! "The death scene"): what the map showed when the run ended, copied once, and how each of its
//! cells looks at a moment as it drains of colour, turns to ink on parchment, and burns away as
//! real paper burns: charring ahead of a flame front that spreads at paper's speed from where
//! the player died (and from fires lit on the window's edge), then ash, then the night.
//! Pure functions of the scene, the sheet, and the time; `ui/death_scene.rs` puts them on the
//! layers.

use super::console::Cell;
use super::free_glyph::FreeGlyph;
use super::grid::MapGrid;
use super::lighting::{CellLight, TERRAIN_FLOOR, VisualLight, exposure};
use super::title::noise::{folds, hash, smooth};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::DeathScene;
use glam::{IVec2, Vec2, Vec3};

/// Salts that keep the noises apart.
const TURN: u64 = 0x2f0e_1c3a_0000_0001;
const FIRE: u64 = 0x2f0e_1c3a_0000_0002;
const MOTTLE: u64 = 0x2f0e_1c3a_0000_0003;
const BLOTCH: u64 = 0x2f0e_1c3a_0000_0004;
const FLAME: u64 = 0x2f0e_1c3a_0000_0006;
const EDGE: u64 = 0x2f0e_1c3a_0000_0007;
const ASH: u64 = 0x2f0e_1c3a_0000_0008;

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
    /// Seconds a cell chars before it catches, and burns before it is ash: the bands in cm
    /// over the front's speed.
    pub scorching: f32,
    pub burning: f32,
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
    /// (0, 0) has its corner at `origin` and which is `extent` cells; and works out each cell's
    /// paper and fire. The sheet is the whole of the title's grid: its cells off the viewport
    /// (where the message line and the status bar were) are blank, bare parchment once turned,
    /// so only the fire shows the night. The fire starts where the player died (`spot`, a level
    /// position: the perception's viewer) and spreads outwards from there; from the sheet's
    /// middle if that is not on it.
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        scene: &DeathScene,
        seed: u64,
        grid: &MapGrid,
        light: &VisualLight,
        glyphs: &[FreeGlyph],
        (origin, extent): (Vec2, IVec2),
        spot: IVec2,
    ) -> Option<Self> {
        let cell = grid.cell;
        if cell.min_element() <= 0.0 || (grid.clip.max - grid.clip.min).min_element() <= 0.0 {
            return None;
        }
        let on = |px: Vec2| ((px - origin) / cell).round().as_ivec2();
        // The viewport on the title's grid.
        let (at, end) = (on(grid.clip.min), on(grid.clip.max));
        if (end - at).min_element() <= 0 || extent.min_element() <= 0 {
            return None;
        }
        let viewport = |c: IVec2| c.cmpge(at).all() && c.cmplt(end).all();
        // The run's grid cell on the title's cell (0, 0).
        let shift = on(grid.origin);
        let moved = (shift.as_vec2() * cell + origin) - grid.origin;
        let n = (extent.x * extent.y) as usize;
        let (mut cells, mut lights) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for y in 0..extent.y {
            for x in 0..extent.x {
                let c = IVec2::new(x, y);
                if !viewport(c) {
                    cells.push(Cell::BLANK);
                    lights.push(floored(None));
                    continue;
                }
                let s = c - shift;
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
            .filter(|g| viewport(on(g.pos)))
            .collect();
        let mut sheet = Self {
            seed,
            origin,
            cell,
            at: IVec2::ZERO,
            size: extent,
            cells,
            light: lights,
            glyphs,
            paper: Vec::new(),
            ink: Vec::new(),
            tone: Vec::new(),
            turns: Vec::new(),
            catches: Vec::new(),
            scorching: 0.0,
            burning: 0.0,
        };
        // The edge's fires are chosen anew for each death: by where in the level it was.
        let death = hash(seed ^ EDGE, spot);
        let spot = spot - grid.level_origin + shift;
        let spot = (spot.cmpge(IVec2::ZERO).all() && spot.cmplt(extent).all()).then_some(spot);
        sheet.paint(scene, cell.y / cell.x, spot, death);
        Some(sheet)
    }

    /// Works out each cell's paper, when it turns, and when it catches; `tall` is a cell's
    /// height over its width, `spot` the cell the fire starts in, `death` what the edge's fires
    /// are placed by.
    fn paint(&mut self, scene: &DeathScene, tall: f32, spot: Option<IVec2>, death: u32) {
        let seed = self.seed;
        let size = self.size;
        let (ink, parchment, stain) = (lin(scene.ink), lin(scene.parchment), lin(scene.stain));
        // Distances in cell widths, so the fire runs as fast across as down.
        let edge = |c: IVec2| {
            let near = c.min(size - 1 - c).as_vec2() + 0.5;
            (near.x).min(near.y * tall)
        };
        // The first fire's start, and distances from it in cell widths.
        let start = spot.map_or(size.as_vec2() / 2.0, |c| c.as_vec2() + 0.5);
        let away = |p: Vec2| ((p - start) * Vec2::new(1.0, tall)).length();
        // The window as a sheet `sheet_width` cm wide: cell widths in a cm.
        let per_cm = size.x as f32 / scene.sheet_width;
        // The fires: where the player died, and `edge_fires` on the window's edge a while
        // later, each somewhere far enough from the death (chosen anew for each death).
        let mut fires = vec![(start, 0.0)];
        let rim: Vec<Vec2> = (0..size.x)
            .flat_map(|x| [IVec2::new(x, 0), IVec2::new(x, size.y - 1)])
            .chain((1..size.y - 1).flat_map(|y| [IVec2::new(0, y), IVec2::new(size.x - 1, y)]))
            .map(|c| c.as_vec2() + 0.5)
            .collect();
        let far = rim.iter().map(|&p| away(p)).fold(0.0, f32::max);
        let candidates: Vec<Vec2> = (rim.iter())
            .copied()
            .filter(|&p| away(p) >= scene.edge_far * far)
            .collect();
        for k in 0..scene.edge_fires {
            if candidates.is_empty() {
                break;
            }
            let h = hash(u64::from(death), IVec2::new(k as i32, 0));
            fires.push((candidates[h as usize % candidates.len()], scene.edge_fire));
        }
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
            // The fire: in cm, the nearest front's ring (a later fire as far behind as its
            // front would have run meanwhile), made ragged by noise.
            let fire = (fires.iter())
                .map(|&(at, after)| {
                    let d = ((p + 0.5 - at) * Vec2::new(1.0, tall)).length();
                    d / per_cm + after * scene.spread
                })
                .fold(f32::MAX, f32::min);
            let noise = folds(seed ^ FIRE, p * Vec2::new(0.2, 0.4), 3, None);
            let f = fire + scene.ragged * (noise - 0.5) * 2.0;
            least = least.min(f);
            most = most.max(f);
            order.push(f);
        }
        // At paper's speed, unless that would take longer than `burn_most`.
        let reach = (most - least).max(0.0);
        let room = (scene.burn_most - scene.ash).max(1.0);
        let speed = scene.spread.max((reach + scene.flame_band) / room);
        self.scorching = scene.scorch / speed;
        self.burning = scene.flame_band / speed;
        self.catches = (order.iter())
            .map(|f| scene.burn + (f - least) / speed)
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
        if t >= self.gone(scene, i) {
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
        if since >= self.burning {
            // Ash: a flake of it on the char, fading to dark before the night shows.
            let k = ((since - self.burning) / scene.ash.max(1e-3)).min(1.0);
            let h = hash(self.seed ^ ASH, IVec2::new(i as i32, 0));
            ch = pick(&scene.ash_glyphs, h).unwrap_or(' ');
            fg = lin(scene.ash_color) * (1.0 - k);
            bg = char;
            light = CellLight {
                rgb: Vec3::splat(1.0 - k),
                saturation: 1.0,
                gain: 1.0,
            };
        } else if since >= 0.0 {
            // Burning: a flame glyph, hot to cooling, over char, glowing less as it cools.
            let k = since / self.burning;
            let beat = if m.flicker {
                (t * scene.flicker) as i32
            } else {
                0
            };
            let h = hash(self.seed ^ FLAME, IVec2::new(i as i32, beat));
            ch = pick(&scene.flame_glyphs, h).unwrap_or(ch);
            fg = gradient(&scene.flame, k);
            bg = char;
            glow = ((1.0 - k) * scene.glow * 255.0).round() as u8;
            light = CellLight {
                rgb: Vec3::ONE + heat * HEAT * (1.0 - k),
                saturation: 1.0,
                gain: 1.0,
            };
        } else if since > -self.scorching {
            // Charring ahead of the flames: the paper browns, then darkens to scorched black
            // (in its light, so the shader eases it from cell to cell), the ink sinks into it,
            // and only at the very front does the fire's light reach it.
            let k = 1.0 + since / self.scorching;
            let mut stops = [scene.parchment; 5];
            let n = scene.scorched.len().min(4);
            stops[1..=n].copy_from_slice(&scene.scorched[..n]);
            let tint = gradient(&stops[..=n], k) / lin(scene.parchment).max(Vec3::splat(1e-3));
            let front = ((k - 0.75) / 0.25).max(0.0);
            light.rgb = light.rgb * tint + heat * WARM * front * front;
            fg = fg.lerp(bg, k * 0.9);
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
            let fade = if since > -self.scorching {
                -since / self.scorching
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

    /// The burn mask's field (#2400; `ui/death_scene.rs` gives it to the engine): each cell's
    /// moment, row-major, when its flames have passed and its ash starts to crumble away. The
    /// mask reads it between the cells' centres and crumbles each pixel over the `ash` seconds
    /// after, in pieces of [`Sheet::piece`] pixels.
    pub fn crumbles(&self) -> impl Iterator<Item = f32> + '_ {
        self.catches.iter().map(|c| c + self.burning)
    }

    /// The size of the pieces the ash crumbles away in (`pieces` cm), in pixels.
    pub fn piece(&self, scene: &DeathScene) -> f32 {
        scene.pieces * self.size.x as f32 / scene.sheet_width * self.cell.x
    }

    /// When the last pixel of cell `i` has crumbled away: the mask reads its moment between
    /// the cells' centres, so the latest of the cell and its neighbours, and all the ash's time.
    fn gone(&self, scene: &DeathScene, i: usize) -> f32 {
        let c = IVec2::new(i as i32 % self.size.x, i as i32 / self.size.x);
        let latest = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| c + IVec2::new(dx, dy)))
            .filter_map(|n| self.index(n))
            .fold(f32::MIN, |a, j| a.max(self.catches[j]));
        latest + self.burning + scene.ash
    }

    /// When the last cell is gone.
    pub fn burnt(&self, scene: &DeathScene) -> f32 {
        self.catches.iter().fold(0.0, |a: f32, &b| a.max(b)) + self.burning + scene.ash
    }

    /// The cells from `after` seconds after they caught to `lasting` seconds later at `t`
    /// (their index on the sheet, the moment they caught, and their cell on the title's grid).
    pub fn alight(
        &self,
        t: f32,
        after: f32,
        lasting: f32,
    ) -> impl Iterator<Item = (usize, f32, IVec2)> + '_ {
        (self.catches.iter().enumerate())
            .filter(move |&(_, &c)| t >= c + after && t < c + after + lasting)
            .map(move |(i, &c)| {
                let at = self.at + IVec2::new(i as i32 % self.size.x, i as i32 / self.size.x);
                (i, c, at)
            })
    }
}

/// The glyph of `glyphs` that `h` picks.
fn pick(glyphs: &str, h: u32) -> Option<char> {
    let n = glyphs.chars().count();
    (n > 0).then(|| glyphs.chars().nth(h as usize % n))?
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
    /// The title's grid: its cell (0, 0) one cell up and left of the window's corner, and a
    /// window of 12 by 10 cells (the title's grid one more on every side).
    const ORIGIN: Vec2 = Vec2::new(-10.0, -20.0);
    const EXTENT: IVec2 = IVec2::new(14, 12);
    /// The viewport's first cell on the title's grid (and so on the sheet).
    const VIEW: IVec2 = IVec2::new(1, 3);
    /// Where the player died, a level position: the map's cell (6, 4), the title's (7, 7).
    const SPOT: IVec2 = IVec2::new(11, 7);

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
        let on = (ORIGIN, EXTENT);
        Sheet::take(scene, 7, &grid, &light, &glyphs, on, SPOT).expect("a sheet")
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
    fn the_sheet_is_the_whole_title_grid_with_the_viewport_on_its_cells() {
        let scene = scene();
        let sheet = sheet(&scene);
        assert_eq!((sheet.at, sheet.size), (IVec2::ZERO, EXTENT));
        // The creature, on the map's cell (3, 1), stays where it was on the screen.
        let [rat] = sheet.glyphs.as_slice() else {
            panic!("one glyph: {:?}", sheet.glyphs);
        };
        assert_eq!(rat.pos, Vec2::new(30.0, 60.0));
        // Before anything happens, each cell is as the map drew it, fully lit (a cell the run
        // did not light keeps the colour it was drawn in).
        let (wall, glow, light) = paper(sheet.look(&scene, VIEW, at(&scene, 0.0)));
        assert_eq!(wall.ch, '#');
        assert_eq!(wall.fg, Rgb::new(0xc0, 0x80, 0x40));
        assert_eq!(wall.bg, Rgb::new(0x30, 0x20, 0x10));
        assert_eq!((glow, light.rgb, light.saturation), (0, Vec3::ONE, 1.0));
        // Off the viewport (where the message line was) the sheet is blank, so dark at first.
        let (blank, _, _) = paper(sheet.look(&scene, IVec2::new(5, 1), at(&scene, 0.0)));
        assert_eq!(blank, Cell::BLANK);
        // Off the sheet (the light's margin, outside the window) the night shows, as much of it
        // as has come up.
        let (early, late) = (at(&scene, 0.0), at(&scene, scene.night[1]));
        assert_eq!(sheet.look(&scene, -IVec2::ONE, early), Look::Night(0.0));
        assert_eq!(sheet.look(&scene, -IVec2::ONE, late), Look::Night(1.0));
    }

    #[test]
    fn no_cell_of_the_window_shows_the_night_before_the_burn() {
        let scene = scene();
        let sheet = sheet(&scene);
        let first = sheet.catches.iter().fold(f32::MAX, |a, &b| a.min(b));
        assert!(first >= scene.burn - 1e-4);
        let mut t = 0.0;
        while t < first {
            let m = at(&scene, t);
            for y in 0..EXTENT.y {
                for x in 0..EXTENT.x {
                    let g = IVec2::new(x, y);
                    let look = sheet.look(&scene, g, m);
                    assert!(matches!(look, Look::Paper(..)), "{g} at {t}: {look:?}");
                }
            }
            t += 0.25;
        }
        // Once turned, the rows the message line and the status bar had are bare parchment.
        let turned = at(&scene, scene.paper[1].min(first - 1e-3));
        for g in [IVec2::new(5, 1), IVec2::new(5, 11)] {
            let (cell, _, _) = paper(sheet.look(&scene, g, turned));
            assert_eq!((cell.ch, cell.bg), (' ', scene.parchment), "{g}");
        }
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
        let (_, _, light) = paper(sheet.look(&scene, VIEW, drained));
        assert!(light.saturation < 0.1, "{light:?}");
        // Turned well before the fire comes near.
        let scene = DeathScene {
            paper: [1.0, 2.0],
            ..scene
        };
        let sheet = self::sheet(&scene);
        // Once turned, the never seen last row is bare parchment, and the wall is in ink.
        let turned = at(&scene, scene.paper[1]);
        let (blank, _, light) = paper(sheet.look(&scene, VIEW + IVec2::new(5, 6), turned));
        assert_eq!((blank.ch, blank.bg), (' ', scene.parchment));
        assert!((light.saturation - 1.0).abs() < 1e-6);
        let (wall, _, _) = paper(sheet.look(&scene, VIEW, turned));
        assert!(luma(lin(wall.fg)) < luma(lin(wall.bg)), "{wall:?}");
    }

    #[test]
    fn the_fire_spreads_from_where_the_player_died_and_leaves_the_night() {
        let scene = DeathScene {
            ragged: 0.0,
            edge_fires: 0,
            ..scene()
        };
        let sheet = sheet(&scene);
        let catches = |c: IVec2| sheet.catches[(c.y * sheet.size.x + c.x) as usize];
        // It starts at the death and grows outwards: nearer cells first, the corners last.
        let death = IVec2::new(7, 7);
        let first = sheet.catches.iter().fold(f32::MAX, |a, &b| a.min(b));
        assert_eq!(catches(death), first);
        assert!((first - scene.burn).abs() < 1e-4);
        let (near, far) = (death + IVec2::new(2, 0), death + IVec2::new(5, 0));
        assert!(catches(death) < catches(near) && catches(near) < catches(far));
        let corner = IVec2::ZERO;
        assert!(catches(far) < catches(corner));
        assert!(sheet.burnt(&scene) <= scene.burn + scene.burn_most + 1e-3);
        // Burning: a flame glyph that glows; then a hole.
        let burning = at(&scene, catches(corner) + 0.01);
        let (cell, glow, _) = paper(sheet.look(&scene, sheet.at, burning));
        assert!(
            scene.flame_glyphs.contains(cell.ch) && glow > 0,
            "{cell:?} {glow}"
        );
        // Then ash, fading; then a hole.
        let ash = at(&scene, catches(corner) + sheet.burning + scene.ash / 2.0);
        let (cell, glow, _) = paper(sheet.look(&scene, sheet.at, ash));
        assert!(scene.ash_glyphs.contains(cell.ch) && glow == 0, "{cell:?}");
        let gone = at(&scene, catches(corner) + sheet.burning + scene.ash + 1e-3);
        assert_eq!(sheet.look(&scene, sheet.at, gone), Look::Night(1.0));
        // The creature goes as its cell catches.
        let rat = catches(VIEW + IVec2::new(3, 1));
        assert_eq!(sheet.glyphs(&scene, at(&scene, rat)).count(), 0);
        let before = at(&scene, rat - sheet.scorching - 0.01);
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

    #[test]
    fn it_burns_at_papers_speed_and_chars_ahead_of_the_flames() {
        let scene = DeathScene {
            ragged: 0.0,
            edge_fires: 0,
            ..scene()
        };
        let sheet = sheet(&scene);
        // The window is `sheet_width` cm across its 14 cells: the front runs `spread` cm a
        // second, so a cell 5 cells along the row from the death catches 5 / 14 of the width
        // over `spread` later.
        let catches = |c: IVec2| sheet.catches[(c.y * sheet.size.x + c.x) as usize];
        let death = IVec2::new(7, 7);
        let cm = 5.0 * scene.sheet_width / EXTENT.x as f32;
        let late = catches(death + IVec2::new(5, 0)) - catches(death);
        assert!((late - cm / scene.spread).abs() < 1e-3, "{late}");
        assert!((sheet.burning - scene.flame_band / scene.spread).abs() < 1e-6);
        assert!((sheet.scorching - scene.scorch / scene.spread).abs() < 1e-6);
        // Charring: darker the nearer the flames, and darker than the paper was.
        let c = death + IVec2::new(5, 0);
        let light = |t: f32| paper(sheet.look(&scene, c, at(&scene, t))).2.rgb;
        let (paper_, early, front) = (
            light(catches(c) - sheet.scorching - 0.01),
            light(catches(c) - sheet.scorching * 0.6),
            light(catches(c) - sheet.scorching * 0.3),
        );
        assert!(luma(early) < luma(paper_), "{early} {paper_}");
        assert!(luma(front) < luma(early), "{front} {early}");
    }

    #[test]
    fn a_second_fire_is_lit_on_the_edge() {
        let scene = DeathScene {
            ragged: 0.0,
            ..scene()
        };
        assert!(scene.edge_fires > 0);
        let sheet = sheet(&scene);
        let single = self::sheet(&DeathScene {
            edge_fires: 0,
            ..scene.clone()
        });
        // Some cell of the edge catches sooner than the death's front alone would reach it,
        // `edge_fire` seconds after the first.
        let first = scene.burn + scene.edge_fire;
        let lit = (sheet.catches.iter().zip(&single.catches))
            .any(|(&both, &alone)| both < alone - 1e-3 && (both - first).abs() < 1e-3);
        assert!(lit);
        assert!(sheet.burnt(&scene) <= single.burnt(&scene));
    }

    /// The burn mask (#2400) reads a cell's moment between the cells' centres: a cell stays
    /// (as ash gone dark) until the last of its neighbours has crumbled too, then is a hole.
    #[test]
    fn a_cell_crumbles_away_until_its_latest_neighbour_has() {
        let scene = DeathScene {
            ragged: 0.0,
            edge_fires: 0,
            ..scene()
        };
        let sheet = sheet(&scene);
        let catches = |c: IVec2| sheet.catches[(c.y * sheet.size.x + c.x) as usize];
        let death = IVec2::new(7, 7);
        let latest = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| death + IVec2::new(dx, dy)))
            .map(catches)
            .fold(f32::MIN, f32::max);
        assert!(latest > catches(death));
        let gone = |caught: f32| caught + sheet.burning + scene.ash;
        let between = at(&scene, (gone(catches(death)) + gone(latest)) / 2.0);
        let (cell, _, light) = paper(sheet.look(&scene, death, between));
        assert!(scene.ash_glyphs.contains(cell.ch), "{cell:?}");
        assert_eq!(light.rgb, Vec3::ZERO);
        let after = at(&scene, gone(latest) + 1e-3);
        assert_eq!(sheet.look(&scene, death, after), Look::Night(1.0));
        // The field: when each cell's flames have passed; its pieces, `pieces` cm of a sheet
        // `sheet_width` cm over 14 cells of 10 pixels.
        let field: Vec<f32> = sheet.crumbles().collect();
        assert_eq!(field.len(), sheet.catches.len());
        assert_eq!(field[0], sheet.catches[0] + sheet.burning);
        let piece = scene.pieces * 14.0 / scene.sheet_width * 10.0;
        assert!((sheet.piece(&scene) - piece).abs() < 1e-4);
    }

    #[test]
    fn a_long_burn_is_sped_up_to_end_in_time() {
        let scene = DeathScene {
            spread: 0.1,
            ..scene()
        };
        let sheet = sheet(&scene);
        assert!(sheet.burnt(&scene) <= scene.burn + scene.burn_most + 1e-3);
    }
}
