//! The death scene's sheet (`[death]` in `assets/data/title.toml`, #2391; docs/dev/rendering.md
//! "The death scene"): what the map showed when the run ended, copied once, and how each of its
//! cells looks at a moment as it drains of colour, turns to ink on parchment, and burns away as
//! real paper burns: charring ahead of a flame front that spreads at paper's speed from where
//! the player died (and from fires lit on the window's edge), then char, then ash, then the
//! night.
//!
//! The paper's grain and the fire are drawn as the title scene paints (#2399, #2408): in
//! *dabs*, free glyphs smaller than a cell set on the title's loose lattice ([`Easel`]), each
//! with its own moment on the fire's front, so the charring, the flames, the char, and the ash
//! come and go finer than the cells, as the night they reveal is painted.
//!
//! Pure functions of the scene, the sheet, and the time; `ui/death_scene.rs` puts them on the
//! layers.

use super::console::Cell;
use super::free_glyph::FreeGlyph;
use super::grid::MapGrid;
use super::lighting::VisualLight;
use super::title::Easel;
use super::title::noise::{folds, hash, smooth, unit};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{DeathScene, TitleBrush};
use ascmearc_shade::{CellLight, TERRAIN_FLOOR, exposure};
use dabs::Dab;
use glam::{IVec2, Vec2, Vec3};

mod dabs;
#[cfg(test)]
mod tests;

/// Salts that keep the noises apart.
const TURN: u64 = 0x2f0e_1c3a_0000_0001;
const FIRE: u64 = 0x2f0e_1c3a_0000_0002;
const MOTTLE: u64 = 0x2f0e_1c3a_0000_0003;
const BLOTCH: u64 = 0x2f0e_1c3a_0000_0004;
const EDGE: u64 = 0x2f0e_1c3a_0000_0007;
const FRAY: u64 = 0x2f0e_1c3a_0000_0009;
const WARMTH: u64 = 0x2f0e_1c3a_0000_000c;
const INK: u64 = 0x2f0e_1c3a_0000_000d;

/// How much of `heat` a burning cell's light takes at its hottest, and a browning one's; and
/// the share of the first left as the flames go out.
const HEAT: f32 = 1.6;
const WARM: f32 = 0.5;
const EMBERS: f32 = 0.25;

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
    /// When each cell has caught all over: the burn mask's front reaches a pixel between the
    /// cells' middles, so a cell is paper until the latest of its neighbours' has caught
    /// (frayed too).
    holds: Vec<f32>,
    /// The fire's fronts, and when the earliest reaches a place.
    front: Front,
    /// The dabs on the sheet, in the order they catch.
    dabs: Vec<Dab>,
    /// Seconds a place chars before it catches, burns before it is char, and lies as char
    /// before it is ash: the bands in cm over the front's speed. And the most the burn mask's
    /// noise puts a pixel's moment off, either way: `fray` over the front's speed.
    pub scorching: f32,
    pub burning: f32,
    pub charring: f32,
    pub fraying: f32,
}

/// How the burn mask draws the fire (#2421; `ui/death_burn.rs` sends it): every stage of a
/// pixel from the moment the front reaches it. Seconds, and linear colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Fire {
    /// The stages: charring ahead of the front, burning, char, and ash.
    pub scorch: f32,
    pub flame: f32,
    pub cooling: f32,
    pub ash: f32,
    /// How far the front's noise puts a pixel off, either way, and its pieces in pixels.
    pub fray: f32,
    pub grain: f32,
    /// The charring paper's colour over the parchment's, evenly from its start to the front;
    /// the fire's light added to it at the very front.
    pub tints: Vec<Vec3>,
    pub heat: Vec3,
    /// The char, the flames' light added to it at their hottest, and the share of that light
    /// left as they go out.
    pub charcoal: Vec3,
    pub glow: Vec3,
    pub embers: f32,
}

/// The fire's fronts over the sheet, and when they reach a place.
#[derive(Clone, Debug, Default)]
struct Front {
    seed: u64,
    /// Where each fire is lit, in cells of the sheet, and how many seconds after the first.
    fires: Vec<(Vec2, f32)>,
    /// Cell widths in a cm, and a cell's height over its width.
    per_cm: f32,
    tall: f32,
    /// The noises that make it ragged, in cm: across the cells and within one.
    ragged: f32,
    fray: f32,
    /// The front's own speed (cm a second), how far it runs while a later fire waits, and the
    /// earliest of its values over the cells.
    spread: f32,
    speed: f32,
    least: f32,
    /// When the first cell catches.
    burn: f32,
}

impl Front {
    /// The nearest front's ring at `q` (in cells of the sheet), in cm: a later fire as far
    /// behind as its front would have run meanwhile; made ragged by noise.
    fn reach(&self, q: Vec2) -> f32 {
        let fire = (self.fires.iter())
            .map(|&(at, after)| {
                let d = ((q - at) * Vec2::new(1.0, self.tall)).length();
                d / self.per_cm + after * self.spread
            })
            .fold(f32::MAX, f32::min);
        let coarse = folds(self.seed ^ FIRE, (q - 0.5) * Vec2::new(0.2, 0.4), 3, None);
        let fine = folds(self.seed ^ FRAY, q * Vec2::new(1.5, 3.0), 2, None);
        fire + self.ragged * (coarse - 0.5) * 2.0 + self.fray * (fine - 0.5) * 2.0
    }

    /// When the place `q` catches.
    fn catches(&self, q: Vec2) -> f32 {
        (self.burn + (self.reach(q) - self.least) / self.speed).max(self.burn)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// The sheet: the cell, its glow (0 to 255), and its light.
    Paper(Cell, u8, CellLight),
    /// Burnt paper under the fire's dabs: the night's white cell under the char's light, and
    /// how far the night has come up through it (0 to 1: its ash crumbling away). Like the
    /// night, it is walled off from the paper beside it, so the paper's light does not ease
    /// into it.
    Burnt(CellLight, f32),
    /// No paper: the night shows, this much of it.
    Night(f32),
}

impl Look {
    /// The light on the cell, `wash` being the night's there.
    pub fn light(self, wash: CellLight) -> CellLight {
        match self {
            Look::Paper(_, _, light) => light,
            Look::Burnt(light, gone) => CellLight {
                rgb: light.rgb.lerp(wash.rgb, gone),
                saturation: mix(light.saturation, wash.saturation, gone),
                gain: mix(light.gain, wash.gain, gone),
            },
            Look::Night(a) => CellLight {
                rgb: wash.rgb * a,
                ..wash
            },
        }
    }

    /// How much of the night shows in the cell.
    pub fn night(self) -> f32 {
        match self {
            Look::Paper(..) => 0.0,
            Look::Burnt(_, gone) => gone,
            Look::Night(a) => a,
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

/// The glyph of `glyphs` at `t` of the way through them (0 the first, 1 the last).
fn nth(glyphs: &str, t: f32) -> char {
    let n = glyphs.chars().count();
    let i = ((t.clamp(0.0, 1.0) * n as f32) as usize).min(n.saturating_sub(1));
    glyphs.chars().nth(i).unwrap_or(' ')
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

/// How the dabs are set: the title's easel (their lattice and size) and its brush (how they
/// stray, and how much their sizes and turns differ).
#[derive(Clone, Copy, Debug)]
pub struct Brushwork<'a> {
    pub easel: Easel,
    pub brush: &'a TitleBrush,
}

impl Sheet {
    /// Copies the map as the run last drew it: the cells of `grid` in its viewport, their light
    /// in `light`, and the free glyphs over them in `glyphs`, onto the title's grid, whose cell
    /// (0, 0) has its corner at `origin` and which is `extent` cells; and works out each cell's
    /// paper and fire, and the dabs `work` sets on it. The sheet is the whole of the title's
    /// grid: its cells off the viewport (where the message line and the status bar were) are
    /// blank, bare parchment once turned, so only the fire shows the night. The fire starts
    /// where the player died (`spot`, a level position: the perception's viewer) and spreads
    /// outwards from there; from the sheet's middle if that is not on it.
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        scene: &DeathScene,
        seed: u64,
        grid: &MapGrid,
        light: &VisualLight,
        glyphs: &[FreeGlyph],
        (origin, extent): (Vec2, IVec2),
        spot: IVec2,
        work: Brushwork,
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
            holds: Vec::new(),
            front: Front::default(),
            dabs: Vec::new(),
            scorching: 0.0,
            burning: 0.0,
            charring: 0.0,
            fraying: 0.0,
        };
        // The edge's fires are chosen anew for each death: by where in the level it was.
        let death = hash(seed ^ EDGE, spot);
        let spot = spot - grid.level_origin + shift;
        let spot = (spot.cmpge(IVec2::ZERO).all() && spot.cmplt(extent).all()).then_some(spot);
        sheet.paint(scene, cell.y / cell.x, spot, death);
        sheet.lay(scene, work);
        Some(sheet)
    }

    /// How near the sheet's edge the place `q` (in cells) is, in cell widths.
    fn edge(&self, q: Vec2, tall: f32) -> f32 {
        let near = q.min(self.size.as_vec2() - q).max(Vec2::ZERO);
        near.x.min(near.y * tall)
    }

    /// How browned the sheet's rim is at the place `q`: 1 at the very edge, 0 from
    /// `stain_reach` cells in.
    fn rim(&self, scene: &DeathScene, q: Vec2) -> f32 {
        if scene.stain_reach <= 0.0 {
            return 0.0;
        }
        let tall = self.cell.y / self.cell.x;
        (1.0 - self.edge(q, tall) / scene.stain_reach)
            .clamp(0.0, 1.0)
            .powi(2)
    }

    /// Works out each cell's paper, when it turns, and when it catches; `tall` is a cell's
    /// height over its width, `spot` the cell the fire starts in, `death` what the edge's fires
    /// are placed by.
    fn paint(&mut self, scene: &DeathScene, tall: f32, spot: Option<IVec2>, death: u32) {
        let seed = self.seed;
        let size = self.size;
        let (ink, parchment, stain) = (lin(scene.ink), lin(scene.parchment), lin(scene.stain));
        // The first fire's start, and distances from it in cell widths.
        let start = spot.map_or(size.as_vec2() / 2.0, |c| c.as_vec2() + 0.5);
        let away = |p: Vec2| ((p - start) * Vec2::new(1.0, tall)).length();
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
        // The window as a sheet `sheet_width` cm wide: cell widths in a cm.
        self.front = Front {
            seed,
            fires,
            per_cm: size.x as f32 / scene.sheet_width,
            tall,
            ragged: scene.ragged,
            fray: scene.fray,
            spread: scene.spread,
            speed: scene.spread,
            least: 0.0,
            burn: scene.burn,
        };
        let (mut least, mut most) = (f32::MAX, f32::MIN);
        let mut order = Vec::with_capacity(self.cells.len());
        for i in 0..self.cells.len() {
            let cell = self.cells[i];
            let c = IVec2::new(i as i32 % size.x, i as i32 / size.x);
            let p = c.as_vec2();
            // The parchment: mottled, browned towards the edges (darkest at the very edge) and
            // in blotches, its tone wandering from warm to cool.
            let mottle = folds(seed ^ MOTTLE, p * Vec2::new(0.35, 0.7), 3, None);
            let blotch =
                smooth((folds(seed ^ BLOTCH, p * Vec2::new(0.09, 0.18), 2, None) - 0.6) / 0.15);
            let rim = self.rim(scene, p + 0.5);
            let bg = lin(cell.bg);
            let sheet = parchment.lerp(stain, 0.3 * luma(bg).min(1.0));
            let browned = Vec3::ONE.lerp(
                stain / parchment.max(Vec3::splat(1e-3)),
                rim.max(blotch * 0.6),
            );
            let warm = (folds(seed ^ WARMTH, p * Vec2::new(0.06, 0.12), 2, None) - 0.5) * 2.0;
            let warm = warm * scene.warmth;
            let hue = Vec3::new(1.0 + 0.5 * warm, 1.0, 1.0 - 0.7 * warm);
            let edge = 1.0 - scene.edge_dark * rim;
            self.tone
                .push(browned * hue * edge * (1.0 + scene.grain * (mottle - 0.5) * 2.0));
            // The ink: stronger for a brighter glyph, with a touch of its own colour, and
            // uneven, as a pen lays it.
            let fg = lin(cell.fg);
            let uneven = (folds(seed ^ INK, p * Vec2::new(0.25, 0.5), 2, None) - 0.5) * 2.0
                + (unit(hash(seed ^ INK, c)) - 0.5);
            let strength = if cell.ch == ' ' {
                0.0
            } else {
                let s = scene.faint + (1.0 - scene.faint) * (luma(fg) / 0.5).min(1.0);
                (s * (1.0 + scene.ink_vary * uneven)).clamp(scene.faint * 0.5, 1.0)
            };
            let inked = sheet.lerp(ink, strength);
            let tinted = inked + (fg - Vec3::splat(luma(fg))) * scene.hue;
            self.paper.push((tinted.max(Vec3::ZERO), sheet));
            self.ink.push(strength);
            // Large soft patches, so neighbours turn nearly together.
            let n = folds(seed ^ TURN, p * Vec2::new(0.05, 0.1), 2, None);
            self.turns.push(((n - 0.2) / 0.6).clamp(0.0, 1.0));
            let f = self.front.reach(p + 0.5);
            least = least.min(f);
            most = most.max(f);
            order.push(f);
        }
        // At paper's speed, unless that would take longer than `burn_most`.
        let reach = (most - least).max(0.0);
        let room = (scene.burn_most - scene.ash).max(1.0);
        // The bands, and the pixels the noise frays latest.
        let bands = scene.flame_band + scene.char_band + scene.fray;
        let speed = scene.spread.max((reach + bands) / room);
        self.front.speed = speed;
        self.front.least = least;
        self.scorching = scene.scorch / speed;
        self.burning = scene.flame_band / speed;
        self.charring = scene.char_band / speed;
        self.fraying = scene.fray / speed;
        self.catches = (order.iter())
            .map(|f| scene.burn + (f - least) / speed)
            .collect();
        self.holds = (0..self.catches.len())
            .map(|i| {
                let c = IVec2::new(i as i32 % size.x, i as i32 / size.x);
                let near = (-1..=1).flat_map(|y| (-1..=1).map(move |x| c + IVec2::new(x, y)));
                let latest = (near.filter_map(|n| self.index(n)))
                    .map(|n| self.catches[n])
                    .fold(f32::MIN, f32::max);
                latest + self.fraying
            })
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

    /// How long after it catches a place is gone: flames, char, ash.
    fn gone(&self, scene: &DeathScene) -> f32 {
        self.burning + self.charring + scene.ash
    }

    /// How the title's cell `g` looks at moment `m`: the paper until it has caught all over
    /// (the burn mask draws the charring ahead of the flames on it, and the fire over it,
    /// pixel by pixel: [`Sheet::stages`]), then what lies under the fire's dabs
    /// ([`Sheet::marks`]): char, and the night coming up through the ash. (With the mask off
    /// the moment stands still before the fire.)
    pub fn look(&self, scene: &DeathScene, g: IVec2, m: Moment) -> Look {
        let Some(i) = self.index(g - self.at) else {
            return Look::Night(m.night);
        };
        let t = m.t;
        let since = t - self.catches[i];
        if t >= self.holds[i] {
            if since >= self.gone(scene) {
                return Look::Night(1.0);
            }
            // Burnt: the night's white cell under the char's colour as light, so it eases
            // straight into the night's wash. Burning, the flames light it, less as they cool;
            // charred, the last of their light; then as ash it crumbles, and the night comes
            // up through it.
            let (burnt, charred) = (since - self.burning, since - self.burning - self.charring);
            let (warm, gone) = if charred >= 0.0 {
                (0.0, smooth(charred / scene.ash.max(1e-3)))
            } else if burnt >= 0.0 {
                (EMBERS * (1.0 - burnt / self.charring.max(1e-3)), 0.0)
            } else {
                (mix(1.0, EMBERS, since / self.burning.max(1e-3)), 0.0)
            };
            let light = CellLight {
                rgb: lin(scene.char) * (Vec3::ONE + lin(scene.heat) * HEAT * warm),
                saturation: 1.0,
                gain: 1.0,
            };
            return Look::Burnt(light, gone);
        }
        let cell = self.cells[i];
        let run = self.light[i];
        let p = self.papered(scene, i, t);
        let (ink, sheet) = self.paper[i];
        let fg = lin(cell.fg).lerp(ink, p);
        let bg = lin(cell.bg).lerp(sheet, p);
        let light = CellLight {
            rgb: run.rgb.lerp(self.tone[i], p),
            saturation: mix(run.saturation * (1.0 - m.drain), 1.0, p),
            gain: mix(run.gain, 1.0, p),
        };
        Look::Paper(
            Cell {
                ch: cell.ch,
                fg: srgb(fg),
                bg: srgb(bg),
            },
            0,
            light,
        )
    }

    /// How the burn mask draws the fire on the sheet ([`Fire`]): the stages and colours of
    /// [`Sheet::look`]'s burnt cells; the charring ahead of the flames as the paper's colour
    /// through `scorched` over the parchment's, with the fire's light at the very front; and
    /// the front frayed by `fray` cm, in pieces of `pieces`.
    pub fn stages(&self, scene: &DeathScene) -> Fire {
        let parchment = lin(scene.parchment).max(Vec3::splat(1e-3));
        let n = scene.scorched.len().min(4);
        let char = lin(scene.char);
        Fire {
            scorch: self.scorching,
            flame: self.burning,
            cooling: self.charring,
            ash: scene.ash,
            fray: self.fraying,
            grain: self.piece(scene),
            tints: (0..=n)
                .map(|k| self.scorch(scene, k as f32 / n.max(1) as f32) / parchment)
                .collect(),
            heat: lin(scene.heat) * WARM,
            charcoal: char,
            glow: char * lin(scene.heat) * HEAT,
            embers: EMBERS,
        }
    }

    /// The paper's colour `k` (0 to 1) through the charring: the parchment, then `scorched`.
    fn scorch(&self, scene: &DeathScene, k: f32) -> Vec3 {
        let mut stops = [scene.parchment; 5];
        let n = scene.scorched.len().min(4);
        stops[1..=n].copy_from_slice(&scene.scorched[..n]);
        gradient(&stops[..=n], k)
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
            glyph.color.alpha *= self.unscorched(since);
            Some(glyph)
        })
    }

    /// The burn mask's field (#2400, #2421; `ui/death_burn.rs` gives it to the engine): the
    /// moment each cell catches, row-major. The mask reads it between the cells' middles,
    /// frays it by up to `fraying` either way, and draws each pixel's stage from it
    /// ([`Sheet::stages`]); the last pixel has crumbled away by [`Sheet::burnt`].
    pub fn catches(&self) -> &[f32] {
        &self.catches
    }

    /// The size of the pieces the front frays and the ash crumbles away in (`pieces` cm), in
    /// pixels.
    pub fn piece(&self, scene: &DeathScene) -> f32 {
        scene.pieces * self.size.x as f32 / scene.sheet_width * self.cell.x
    }

    /// When the last cell is gone, its last pixel frayed late.
    pub fn burnt(&self, scene: &DeathScene) -> f32 {
        self.catches.iter().fold(0.0, |a: f32, &b| a.max(b)) + self.gone(scene) + self.fraying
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
