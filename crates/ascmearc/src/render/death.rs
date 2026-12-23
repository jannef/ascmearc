//! The death scene's sheet (`[death]` in `assets/data/looks/title.toml`; docs/dev/rendering.md
//! "The death scene"): the paper that the picture of the run's last frame turns to, and how the
//! fire goes over it as real paper burns: from where the player died (and from fires lit on the
//! window's edge), at paper's speed. The host draws the picture and each pixel's stage of the fire
//! (`frontend/picture.rs`), from the paper's tone and the moment the fire comes that each cell of
//! the sheet has here.
//!
//! The paper's grain and the fire's glyphs over it are drawn as the title scene paints: in
//! *dabs*, free glyphs smaller than a cell set on the title's loose lattice ([`Easel`]), each
//! with its own moment on the fire's front.
//!
//! Pure functions of the scene, the sheet, and the time; `ui/death_scene.rs` puts them on the
//! layers. Places are in the sheet's cells, so a window resized since stretches it.

use super::title::Easel;
use super::title::noise::{folds, hash, smooth};
use crate::frontend::{PICTURE_TINTS, PictureParams};
use crate::looks::{DeathScene, TitleBrush};
use ascmearc_simulation::color::Rgb;
use dabs::Dab;
use glam::{IVec2, Vec2, Vec3};

mod dabs;
#[cfg(test)]
mod tests;

/// Salts that keep the noises apart.
const FIRE: u64 = 0x2f0e_1c3a_0000_0002;
const MOTTLE: u64 = 0x2f0e_1c3a_0000_0003;
const BLOTCH: u64 = 0x2f0e_1c3a_0000_0004;
const EDGE: u64 = 0x2f0e_1c3a_0000_0007;
const FRAY: u64 = 0x2f0e_1c3a_0000_0009;
const WARMTH: u64 = 0x2f0e_1c3a_0000_000c;

/// How much of `heat` a burning pixel's light takes at its hottest, and a browning one's; and
/// the share of the first left as the flames go out.
const HEAT: f32 = 1.6;
const WARM: f32 = 0.5;
const EMBERS: f32 = 0.25;

/// The sheet: the window, in cells.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// What its chance is drawn from.
    seed: u64,
    /// A cell's height over its width.
    tall: f32,
    /// The window in cells, and the cells that cover it.
    pub span: Vec2,
    pub size: IVec2,
    /// Each cell's parchment, mottled and browned, linear; row-major.
    paper: Vec<Vec3>,
    /// When each cell catches fire.
    catches: Vec<f32>,
    /// The fire's fronts, and when the earliest reaches a place.
    front: Front,
    /// The dabs on the sheet, in the order they catch.
    dabs: Vec<Dab>,
    /// Seconds a place chars before it catches, burns before it is char, and lies as char
    /// before it is ash: the bands in cm over the front's speed. And the most the picture's
    /// noise puts a pixel's moment off, either way: `fray` over the front's speed.
    pub scorching: f32,
    pub burning: f32,
    pub charring: f32,
    pub fraying: f32,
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

/// How the dabs are set: the title's easel (their lattice and size) and its brush (how they
/// stray, and how much their sizes and turns differ).
#[derive(Clone, Copy, Debug)]
pub struct Brushwork<'a> {
    pub easel: Easel,
    pub brush: &'a TitleBrush,
}

impl Sheet {
    /// The sheet over the `work`'s window: each cell's paper and when it catches, and the dabs
    /// `work` sets on it. The fire starts at the pixel where the player `died`, from the sheet's
    /// middle if that is not on it, and spreads outwards; the edge's fires are chosen anew for each
    /// `death`.
    pub fn new(scene: &DeathScene, seed: u64, died: Vec2, death: IVec2, work: Brushwork) -> Self {
        let Easel { window, cell, .. } = work.easel;
        let span = window / cell;
        let mut sheet = Self {
            seed,
            tall: cell.y / cell.x,
            span,
            size: span.ceil().as_ivec2(),
            paper: Vec::new(),
            catches: Vec::new(),
            front: Front::default(),
            dabs: Vec::new(),
            scorching: 0.0,
            burning: 0.0,
            charring: 0.0,
            fraying: 0.0,
        };
        let start = died / cell;
        let on = start.cmpge(Vec2::ZERO).all() && start.cmplt(span).all();
        let start = if on { start } else { span / 2.0 };
        sheet.paint(scene, start, hash(seed ^ EDGE, death));
        sheet.lay(scene, work);
        sheet
    }

    /// How browned the sheet's rim is at the place `q`: 1 at its very edge, a cell beyond the
    /// window's, 0 from `stain_reach` cells in.
    fn rim(&self, scene: &DeathScene, q: Vec2) -> f32 {
        if scene.stain_reach <= 0.0 {
            return 0.0;
        }
        let near = q.min(self.span - q) + 1.0;
        let edge = near.x.min(near.y * self.tall);
        (1.0 - edge / scene.stain_reach).clamp(0.0, 1.0).powi(2)
    }

    /// Works out each cell's paper and when it catches: `start` is the place the fire starts at,
    /// `death` what the edge's fires are placed by.
    fn paint(&mut self, scene: &DeathScene, start: Vec2, death: u32) {
        let (seed, size, tall) = (self.seed, self.size, self.tall);
        let (parchment, stain) = (lin(scene.parchment), lin(scene.stain));
        // Distances from the first fire's start in cell widths.
        let away = |p: Vec2| ((p - start) * Vec2::new(1.0, tall)).length();
        // The fires: where the player died, and `edge_fires` on the window's edge a while
        // later, each somewhere far enough from the death.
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
            per_cm: self.span.x / scene.sheet_width,
            tall,
            ragged: scene.ragged,
            fray: scene.fray,
            spread: scene.spread,
            speed: scene.spread,
            least: 0.0,
            burn: scene.burn,
        };
        let cells = (0..size.y).flat_map(|y| (0..size.x).map(move |x| IVec2::new(x, y).as_vec2()));
        let mut order = Vec::new();
        for p in cells {
            // The parchment: mottled, browned towards the edges (darkest at the very edge) and
            // in blotches, its tone wandering from warm to cool.
            let mottle = folds(seed ^ MOTTLE, p * Vec2::new(0.35, 0.7), 3, None);
            let blotch =
                smooth((folds(seed ^ BLOTCH, p * Vec2::new(0.09, 0.18), 2, None) - 0.6) / 0.15);
            let rim = self.rim(scene, p + 0.5);
            let browned = parchment.lerp(stain, rim.max(blotch * 0.6));
            let warm = (folds(seed ^ WARMTH, p * Vec2::new(0.06, 0.12), 2, None) - 0.5) * 2.0;
            let warm = warm * scene.warmth;
            let hue = Vec3::new(1.0 + 0.5 * warm, 1.0, 1.0 - 0.7 * warm);
            let edge = 1.0 - scene.edge_dark * rim;
            (self.paper).push(browned * hue * edge * (1.0 + scene.grain * (mottle - 0.5) * 2.0));
            order.push(self.front.reach(p + 0.5));
        }
        let least = order.iter().copied().fold(f32::MAX, f32::min);
        let most = order.iter().copied().fold(f32::MIN, f32::max);
        // At paper's speed, unless that would take longer than `burn_most`.
        let room = (scene.burn_most - scene.ash).max(1.0);
        // The bands, and the pixels the noise frays latest.
        let bands = scene.flame_band + scene.char_band + scene.fray;
        let speed = scene.spread.max((most - least + bands) / room);
        self.front.speed = speed;
        self.front.least = least;
        self.scorching = scene.scorch / speed;
        self.burning = scene.flame_band / speed;
        self.charring = scene.char_band / speed;
        self.fraying = scene.fray / speed;
        self.catches = (order.iter())
            .map(|f| scene.burn + (f - least) / speed)
            .collect();
    }

    /// The sheet's cell `c`, if it has one.
    fn index(&self, c: IVec2) -> Option<usize> {
        (c.cmpge(IVec2::ZERO).all() && c.cmplt(self.size).all())
            .then(|| (c.y * self.size.x + c.x) as usize)
    }

    /// How long after it catches a place is gone: flames, char, ash.
    fn gone(&self, scene: &DeathScene) -> f32 {
        self.burning + self.charring + scene.ash
    }

    /// Each cell's paper and the moment it catches, row-major: the picture's field.
    pub fn field(&self) -> impl Iterator<Item = ([f32; 3], f32)> + '_ {
        (self.paper.iter().zip(&self.catches)).map(|(paper, &at)| (paper.to_array(), at))
    }

    /// How the host draws the picture at `t`, a cell of the sheet `texel` pixels: the paper's
    /// ink, and the fire as the front reaches a pixel, the charring ahead of it the paper's
    /// colour through `scorched` over the parchment's.
    pub fn picture(&self, scene: &DeathScene, t: f32, texel: Vec2) -> PictureParams {
        let parchment = lin(scene.parchment).max(Vec3::splat(1e-3));
        let char = lin(scene.char);
        let tint = |k: usize| self.scorch(scene, k as f32 / (PICTURE_TINTS - 1) as f32);
        PictureParams {
            texel: texel.to_array(),
            span: self.span.to_array(),
            time: t,
            drain: share(scene.drain, t),
            paper: scene.paper,
            patchy: scene.patchy,
            ink: lin(scene.ink).to_array(),
            hue: scene.hue,
            faint: scene.faint,
            vary: scene.ink_vary,
            fray: self.fraying,
            grain: scene.pieces * self.front.per_cm * texel.x,
            scorch: self.scorching,
            flame: self.burning,
            cooling: self.charring,
            ash: scene.ash,
            tints: std::array::from_fn(|k| (tint(k) / parchment).to_array()),
            heat: (lin(scene.heat) * WARM).to_array(),
            charcoal: char.to_array(),
            glow: (char * lin(scene.heat) * HEAT).to_array(),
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

    /// When the last cell is gone, its last pixel frayed late.
    pub fn burnt(&self, scene: &DeathScene) -> f32 {
        self.catches.iter().fold(0.0, |a: f32, &b| a.max(b)) + self.gone(scene) + self.fraying
    }

    /// The cells from `after` seconds after they caught to `lasting` seconds later at `t`
    /// (their index on the sheet, the moment they caught, and the cell).
    pub fn alight(
        &self,
        t: f32,
        after: f32,
        lasting: f32,
    ) -> impl Iterator<Item = (usize, f32, IVec2)> + '_ {
        (self.catches.iter().enumerate())
            .filter(move |&(_, &c)| t >= c + after && t < c + after + lasting)
            .map(move |(i, &c)| {
                (
                    i,
                    c,
                    IVec2::new(i as i32 % self.size.x, i as i32 / self.size.x),
                )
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
