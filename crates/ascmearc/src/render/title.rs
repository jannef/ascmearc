//! The title scene's land and light (`assets/data/title.toml`, `TitleScene`), composed for a
//! window of any size: pure functions of the scene, the window, and the time.
//!
//! Places in the data are shares of the window (`[0.5, 0.5]` its middle), so the composition
//! keeps its shape in a small window and a large one; the land between them is noise in cell
//! heights about the window's middle, so its folds keep their size and a larger window simply
//! shows more of it. `ui/title_scene.rs` writes the result into the map's layers.

use super::anim::scramble;
use super::lighting::{CellLight, MARGIN};
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{TerrainId, TitleLight, TitleScene};
use glam::{IVec2, UVec2, Vec2, Vec3};
use std::f32::consts::TAU;

/// Salts of the land's noises (its height, its woods, a course's wandering), the clouds', and
/// a light's own beat.
const WOOD: u64 = 0x9e37_79b9_7f4a_7c15;
const STRAY: u64 = 0xc2b2_ae3d_27d4_eb4f;
const CLOUD: u64 = 0x1656_67b1_9e37_79f9;
const BEAT: u64 = 0x27d4_eb2f_1656_67c5;

/// The woods' against the land's.
const WOOD_GRAIN: f32 = 0.7;

/// Where the scene's cells lie about the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The cells drawn: the window's and a margin, so its edges are always covered.
    pub size: UVec2,
    /// The window's top-left corner and its size, in cells of the grid (fractional).
    pub first: Vec2,
    pub window: Vec2,
    /// A cell's width over its height.
    pub aspect: f32,
}

impl Frame {
    /// The frame of a window of `window` pixels whose console of `cell`-pixel cells begins at
    /// `origin`: the console's cells and one more on every side (the grid's cell (0, 0) is
    /// one up and left of the console's).
    pub fn new(window: Vec2, origin: Vec2, cell: Vec2, console: UVec2) -> Self {
        Self {
            size: console + 2,
            first: Vec2::ONE - origin / cell,
            window: window / cell,
            aspect: cell.x / cell.y,
        }
    }

    /// The point of the grid, in cells, at `share` of the window.
    pub fn at(&self, share: [f32; 2]) -> Vec2 {
        self.first + Vec2::from(share) * self.window
    }

    /// `cell` in cell heights from the window's middle: the land's own measure.
    fn heights(&self, cell: Vec2) -> Vec2 {
        (cell - self.at([0.5, 0.5])) * Vec2::new(self.aspect, 1.0)
    }

    fn cells(&self) -> impl Iterator<Item = IVec2> + use<> {
        let size = self.size.as_ivec2();
        (0..size.y).flat_map(move |y| (0..size.x).map(move |x| IVec2::new(x, y)))
    }
}

/// A random value in 0 to 1 at a lattice point.
fn lattice(seed: u64, p: IVec2) -> f32 {
    let h =
        scramble(p.x as u32 ^ scramble(p.y as u32 ^ scramble(seed as u32 ^ (seed >> 32) as u32)));
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Value noise in 0 to 1: random values at whole points, eased in between.
fn value(seed: u64, p: Vec2) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let c = cell.as_ivec2();
    let at = |dx, dy| lattice(seed, c + IVec2::new(dx, dy));
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * f.x;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * f.x;
    top + (bottom - top) * f.y
}

/// Three octaves of [`value`], in 0 to 1: about 0.5, seldom below 0.2 or above 0.8, so the
/// land's extremes (a sea, a mountain range) are where a `[[rise]]` puts them.
fn folds(seed: u64, p: Vec2) -> f32 {
    let sum = value(seed, p)
        + 0.5 * value(seed ^ WOOD, p * 2.03 + 17.0)
        + 0.25 * value(seed ^ STRAY, p * 4.01 + 43.0);
    sum / 1.75
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A cell's two numbers (`TitleGround`): how high it lies and how wooded it is.
fn ground(scene: &TitleScene, frame: &Frame, cell: Vec2) -> [f32; 2] {
    let p = frame.heights(cell) / scene.grain;
    let rise: f32 = (scene.rises.iter())
        .map(|r| {
            let d = (frame.heights(cell) - frame.heights(frame.at(r.at))) / Vec2::from(r.reach);
            r.by * smooth(1.0 - d.length())
        })
        .sum();
    let elevation = (folds(scene.seed, p) + rise).clamp(0.0, 1.0);
    let wood = folds(scene.seed ^ WOOD, p / WOOD_GRAIN + 91.0);
    [elevation, wood]
}

/// The distance from `p` to the segment from `a` to `b`.
fn distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + along * t)).length()
}

/// The terrain of every cell of `frame`, row-major: the first ground rule each cell's numbers
/// fit, then the courses through it, then the features over them.
pub fn land(scene: &TitleScene, frame: &Frame) -> Vec<TerrainId> {
    let within = |v: f32, [min, max]: [f32; 2]| (min..=max).contains(&v);
    let mut land: Vec<TerrainId> = (frame.cells())
        .map(|c| {
            let [e, w] = ground(scene, frame, c.as_vec2() + 0.5);
            (scene.ground.iter())
                .find(|g| within(e, g.elevation) && within(w, g.wood))
                .or(scene.ground.last())
                .map_or(TerrainId(0), |g| g.terrain)
        })
        .collect();
    for (i, course) in scene.courses.iter().enumerate() {
        let through: Vec<Vec2> = (course.through.iter())
            .map(|&at| frame.heights(frame.at(at)))
            .collect();
        let seed = scene.seed ^ STRAY ^ ((i as u64 + 1) << 20);
        for (cell, terrain) in frame.cells().zip(&mut land) {
            // The line is straight; the land it is measured on is pushed about by its folds.
            let p = frame.heights(cell.as_vec2() + 0.5);
            let q = p / scene.grain;
            let stray = Vec2::new(folds(seed, q), folds(seed ^ WOOD, q + 31.0)) - 0.5;
            let p = p + stray * 2.0 * course.wander;
            if (through.windows(2)).any(|s| distance(p, s[0], s[1]) < course.width / 2.0) {
                *terrain = course.terrain;
            }
        }
    }
    for feature in &scene.features {
        let size = Vec2::new(
            feature.width as f32,
            (feature.cells.len() / feature.width) as f32,
        );
        let first = (frame.at(feature.at) - size / 2.0).round().as_ivec2();
        for (i, terrain) in feature.cells.iter().enumerate() {
            let at = first + IVec2::new((i % feature.width) as i32, (i / feature.width) as i32);
            if let (Some(terrain), Some(index)) = (terrain, index(frame.size, at)) {
                land[index] = *terrain;
            }
        }
    }
    land
}

/// The index of `cell` in a row-major grid of `size`.
pub fn index(size: UVec2, cell: IVec2) -> Option<usize> {
    (cell.x >= 0 && cell.y >= 0 && (cell.x as u32) < size.x && (cell.y as u32) < size.y)
        .then(|| (cell.y as u32 * size.x + cell.x as u32) as usize)
}

/// How far a light of the scene reaches, in cell heights.
fn reach(light: &TitleLight, frame: &Frame) -> f32 {
    (light.reach * frame.window.x * frame.aspect)
        .max(light.least)
        .max(0.01)
}

/// How much of a light `reach` wide a point `d` from it takes: all of it at its middle, none
/// at its reach, falling away smoothly.
fn falloff(d: Vec2, reach: f32) -> f32 {
    let near = (1.0 - d.length_squared() / (reach * reach)).max(0.0);
    near * near
}

/// The background of every cell of `frame`, row-major, as the lights' `wash` colours it:
/// `bg(i)`, the cell's terrain's own, with each light's colour laid over it by the light's
/// wash there. Still: the light over it swells, the wash does not.
pub fn washed(scene: &TitleScene, frame: &Frame, bg: impl Fn(usize) -> Rgb) -> Vec<Rgb> {
    let lights: Vec<(Vec2, f32, &TitleLight)> = (scene.lights.iter())
        .filter(|l| l.wash > 0.0)
        .map(|l| (frame.heights(frame.at(l.at)), reach(l, frame), l))
        .collect();
    (frame.cells().enumerate())
        .map(|(i, cell)| {
            let p = frame.heights(cell.as_vec2() + 0.5);
            let base = bg(i);
            let mut rgb = Vec3::new(base.r.into(), base.g.into(), base.b.into());
            for &(at, reach, light) in &lights {
                let color = light.color;
                let color = Vec3::new(color.r.into(), color.g.into(), color.b.into());
                rgb += color * light.wash * falloff(p - at, reach);
            }
            let [r, g, b] = rgb.min(Vec3::splat(255.0)).to_array();
            Rgb::new(r as u8, g as u8, b as u8)
        })
        .collect()
}

/// A light's colour as light: 1 is fully lit.
fn light_rgb(c: Rgb) -> Vec3 {
    Vec3::new(c.r.into(), c.g.into(), c.b.into()) / 255.0
}

/// The scene's light at visual time `time`, for the visual light's grid: `frame`'s cells and
/// [`MARGIN`] more on every side, row-major. The night's own light, less what the clouds take
/// (`drift`: they move) and what the calm behind the menu's window takes of everything, plus
/// each light, swelling slowly with `breathe`.
pub fn light(
    scene: &TitleScene,
    frame: &Frame,
    time: f32,
    (drift, breathe): (bool, bool),
    out: &mut Vec<CellLight>,
) {
    let ambient = light_rgb(scene.ambient);
    let middle = frame.at([0.5, 0.5]);
    let lights: Vec<(Vec2, f32, Vec3)> = (scene.lights.iter().enumerate())
        .map(|(i, l)| {
            let swell = match l.breathe {
                Some(b) if breathe => {
                    let phase = lattice(scene.seed ^ BEAT, IVec2::new(i as i32, 0));
                    1.0 + b.amount * (TAU * (time / b.period + phase)).sin()
                }
                _ => 1.0,
            };
            (
                frame.heights(frame.at(l.at)),
                reach(l, frame),
                light_rgb(l.color) * l.strength * swell,
            )
        })
        .collect();
    let size = frame.size.as_ivec2() + 2 * MARGIN;
    out.clear();
    for y in 0..size.y {
        for x in 0..size.x {
            let cell = IVec2::new(x - MARGIN, y - MARGIN).as_vec2() + 0.5;
            let p = frame.heights(cell);
            let mut rgb = ambient;
            let mut fire = Vec3::ZERO;
            if let Some(clouds) = scene.clouds {
                let wind = if drift {
                    Vec2::from(clouds.wind) * time
                } else {
                    Vec2::ZERO
                };
                let cover = folds(scene.seed ^ CLOUD, (p - wind) / clouds.size);
                rgb *= 1.0 - clouds.shade * smooth((cover - 0.35) / 0.4);
            }
            for &(at, reach, color) in &lights {
                fire += color * falloff(p - at, reach);
            }
            // The night's light shows the land's colours faintly; a fire's shows them whole.
            let (cold, warm) = (rgb.max_element(), fire.max_element());
            let saturation = if cold + warm > 0.0 {
                (scene.saturation * cold + warm) / (cold + warm)
            } else {
                1.0
            };
            let mut rgb = rgb + fire;
            if let Some(calm) = scene.calm {
                let d = ((cell - middle) / Vec2::from(calm.reach)).length();
                rgb *= calm.keep + (1.0 - calm.keep) * smooth(d);
            }
            out.push(CellLight {
                rgb,
                saturation,
                gain: 1.0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::content::Content;

    fn scene() -> TitleScene {
        let content = ascmearc_assets::content().expect("the content");
        content.title().expect("the scene").clone()
    }

    fn frame(window: (u32, u32)) -> Frame {
        let cell = Vec2::new(10.0, 20.0);
        let window = Vec2::new(window.0 as f32, window.1 as f32);
        let console = (window / cell).as_uvec2().max(UVec2::ONE);
        let origin = ((window - console.as_vec2() * cell) / 2.0).max(Vec2::ZERO);
        Frame::new(window, origin, cell, console)
    }

    #[test]
    fn the_grid_covers_the_window_whatever_its_size() {
        for window in [(1, 1), (17, 9), (640, 360), (1283, 727), (3840, 2160)] {
            let f = frame(window);
            // The window lies within the grid's cells.
            assert!(f.first.min_element() >= 0.0, "{window:?}");
            let end = f.first + f.window;
            assert!(
                end.x <= f.size.x as f32 && end.y <= f.size.y as f32,
                "{window:?}"
            );
        }
    }

    #[test]
    fn every_cell_has_a_terrain_at_any_size_and_the_same_one_every_time() {
        let scene = scene();
        for window in [(1, 1), (640, 360), (1280, 720), (2560, 1440)] {
            let f = frame(window);
            let land = land(&scene, &f);
            assert_eq!(land.len(), (f.size.x * f.size.y) as usize);
            assert_eq!(land, super::land(&scene, &f));
        }
    }

    #[test]
    fn a_feature_stands_at_its_share_of_the_window() {
        let scene = scene();
        let content: Content = ascmearc_assets::content().unwrap();
        let volcano = content.terrain_id("volcano").unwrap();
        for window in [(960, 540), (1280, 720), (2560, 1440)] {
            let f = frame(window);
            let land = land(&scene, &f);
            let feature = (scene.features.iter())
                .find(|feature| feature.cells.contains(&Some(volcano)))
                .expect("Fyrbeorg");
            let at = f.at(feature.at).as_ivec2();
            let near = (-4..=4).flat_map(|dy| (-6..=6).map(move |dx| IVec2::new(dx, dy)));
            let found = near
                .filter_map(|d| index(f.size, at + d))
                .any(|i| land[i] == volcano);
            assert!(found, "{window:?}");
        }
    }

    #[test]
    fn the_light_fills_its_grid_and_stands_still_without_motion() {
        let scene = scene();
        let f = frame((1280, 720));
        let (mut a, mut b) = (Vec::new(), Vec::new());
        light(&scene, &f, 0.0, (false, false), &mut a);
        light(&scene, &f, 7.3, (false, false), &mut b);
        let size = f.size + 2 * MARGIN as u32;
        assert_eq!(a.len(), (size.x * size.y) as usize);
        assert_eq!(a, b);
        assert!(
            a.iter()
                .all(|c| c.rgb.is_finite() && c.rgb.min_element() >= 0.0)
        );
        light(&scene, &f, 7.3, (true, true), &mut b);
        assert_ne!(a, b, "clouds drift and the lights breathe");
    }

    #[test]
    fn the_window_is_calmer_behind_the_menu() {
        let scene = scene();
        let calm = scene.calm.expect("a calm");
        assert!(calm.keep < 1.0);
        let f = frame((1280, 720));
        let mut cells = Vec::new();
        let lightless = TitleScene {
            lights: Vec::new(),
            clouds: None,
            ..scene
        };
        light(&lightless, &f, 0.0, (false, false), &mut cells);
        let size = f.size + 2 * MARGIN as u32;
        let middle = cells[index(size, (size / 2).as_ivec2()).unwrap()];
        let corner = cells[0];
        assert!(middle.rgb.length() < corner.rgb.length());
    }
}
