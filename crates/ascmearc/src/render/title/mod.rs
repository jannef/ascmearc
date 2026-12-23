//! The title scene as a painting (`data/looks/title.toml`, `TitleScene`): a night skyline seen
//! from the side, made of small dabs, each one glyph. Pure functions of the scene, the window,
//! and the time; `ui/title_scene.rs` puts the result on the layers.
//!
//! **The dabs** are free glyphs much smaller than the UI's cells ([`Easel`]), set on a loose
//! lattice: each strays from its place, has its own size and turn, and its own shift of
//! colour, so tone is built as a painter builds it, from many marks no two alike. Tone is also
//! *which* glyph (the lists in the data run from light marks to heavy ones) and *how many*
//! (a cloud's edge has few dabs, its heart all of them).
//!
//! **What is made when**: [`Painting::new`] paints everything for a window once (the land,
//! `land.rs`; the lattice and the wash, `paint.rs`; the sky, `heavens.rs`; the water,
//! `water.rs`; the features, `features.rs`; the clouds in their own space, `sky.rs`).
//! [`Painting::draw`] then only moves and lights it for a moment: the clouds' places on the
//! wind and their colours under the lights, the twinkle of a star, the glitter of the water,
//! the swell of the fire.

mod easel;
mod features;
mod heavens;
mod land;
pub(crate) mod noise;
mod paint;
mod sky;
mod water;

pub use easel::{Easel, lin, nth};

use crate::looks::TitleScene;
use crate::render::color::LinearRgba;
use crate::render::free_glyph::{FreeGlyph, SkyMask};
use glam::{IVec2, UVec2, Vec2, Vec3};
use land::{Land, glare, lights};
use noise::smooth;
use paint::{Dab, Painter, Under, Waver};
use sky::{Lamp, Layer, Puff};
use std::f32::consts::TAU;
use water::Glint;

/// How much of a star or the moon the thickest cloud before it hides.
const VEILED: f32 = 0.8;

/// How much of a flash's light the air about it takes.
const FLASH_AIR: f32 = 0.12;

/// How much of the moon's light its path on the water carries.
const MOON_PATH: f32 = 0.35;

/// The night's own light on a particle, before the lights'.
const NIGHT: f32 = 0.3;

/// The most cells of the sky mask across or down: past it, a cell is more than a pixel.
const SKY_CELLS: f32 = 2048.0;

/// One glyph to draw this frame: [`Painting::draw`] makes them, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec2,
    pub ch: char,
    /// Linear light; over 1 it blooms.
    pub rgb: Vec3,
    pub alpha: f32,
    pub scale: f32,
    pub turn: f32,
    /// Drawn only over the open sky ([`Painting::sky`]): a cloud's dab, which the land hides
    /// pixel by pixel as it drifts behind a crest.
    pub behind: bool,
}

impl Mark {
    /// Its free glyph, no brighter than `most` (1 without bloom), a glyph's cell `cell` pixels.
    pub fn glyph(self, cell: Vec2, most: f32) -> FreeGlyph {
        let rgb = self.rgb.max(Vec3::ZERO).min(Vec3::splat(most));
        let color = LinearRgba::new(rgb.x, rgb.y, rgb.z, self.alpha);
        FreeGlyph {
            scale: self.scale,
            turn: self.turn,
            under_sky: self.behind,
            ..FreeGlyph::upright(self.at - cell / 2.0, self.ch, color)
        }
    }
}

/// Which of the scene's motions are on (the effect switches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves {
    /// The clouds drift, the flashes come (`motion`).
    pub drift: bool,
    /// Stars twinkle, windows and lava waver, the fire breathes (`flicker`).
    pub flicker: bool,
    /// The water glitters (`glyph_animation`).
    pub glitter: bool,
}

/// A scene painted for a window.
pub struct Painting {
    pub easel: Easel,
    /// Behind the clouds: the sky's dabs, the stars, the moon.
    back: Vec<Dab>,
    layers: Vec<Layer>,
    puffs: Vec<Puff>,
    /// Before the clouds: the land, what stands on it, the water.
    front: Vec<Dab>,
    /// The highest land at each pixel column, in pixels down the window.
    skyline: Vec<f32>,
    /// The wash, a cell of `grid` at a time (row-major), and the grid's cell (0, 0)'s corner.
    under: Vec<Under>,
    grid: (IVec2, Vec2),
}

impl Painting {
    /// Paints `scene` for a window of `window` pixels with UI cells of `cell` pixels. The wash
    /// is laid on a grid of `grid` such cells whose first has its corner at `origin`.
    pub fn new(scene: &TitleScene, window: Vec2, cell: Vec2, grid: IVec2, origin: Vec2) -> Self {
        let easel = Easel::new(&scene.canvas, window, cell);
        let land = Land::new(scene, easel);
        let layers: Vec<Layer> = (scene.clouds.iter().enumerate())
            .map(|(i, cloud)| Layer::new(scene.seed, i, cloud, &easel))
            .collect();
        let mut puffs = Vec::new();
        sky::paint(scene, &easel, &layers, &mut puffs);
        let skyline = (0..=easel.window.x.ceil() as usize)
            .map(|x| easel.window.y - land.skyline(x as f32) * easel.span)
            .collect();
        let painter = Painter { land: &land };
        let (mut back, mut front, mut water) = (Vec::new(), Vec::new(), Vec::new());
        let mut glints = Vec::new();
        let mut features = Vec::new();
        painter.features(&mut features, &mut glints);
        let moon = &scene.moon;
        glints.push(Glint {
            at: easel.place(moon.at),
            rgb: lin(moon.color) * moon.glow * MOON_PATH,
            width: moon.radius * easel.span,
        });
        painter.lattice(&glints, &mut back, &mut front, &mut water);
        painter.moon(&mut back);
        front.extend(features);
        front.extend(water);
        let under = (0..grid.y)
            .flat_map(|y| (0..grid.x).map(move |x| IVec2::new(x, y)))
            .map(|c| painter.under(origin + (c.as_vec2() + 0.5) * cell))
            .collect();
        Self {
            easel,
            back,
            layers,
            puffs,
            front,
            skyline,
            under,
            grid: (grid, origin),
        }
    }

    /// How many dabs the painting has.
    #[cfg(test)]
    pub fn dabs(&self) -> usize {
        self.back.len() + self.puffs.len() + self.front.len()
    }

    /// The bytes the painting holds on the heap.
    #[cfg(test)]
    pub fn held(&self) -> usize {
        heap(&self.back)
            + heap(&self.layers)
            + heap(&self.puffs)
            + heap(&self.front)
            + heap(&self.skyline)
            + heap(&self.under)
    }

    /// How much of the light the calm behind the menu's window leaves at the pixel `at`.
    fn calm(scene: &TitleScene, easel: &Easel, at: Vec2) -> f32 {
        let calm = &scene.calm;
        let d = (at - easel.window / 2.0) / (Vec2::from(calm.reach) * easel.cell);
        calm.keep + (1.0 - calm.keep) * smooth(d.length())
    }

    /// How much each breathing light has swollen at `time`: one factor for them all, the
    /// first's (the scene has one fire).
    fn swell(scene: &TitleScene, time: f32, moves: Moves) -> f32 {
        (scene.lights.iter())
            .find_map(|l| l.breathe)
            .filter(|_| moves.flicker)
            .map_or(1.0, |b| 1.0 + b.amount * (TAU * time / b.period).sin())
    }

    /// The flashes on at `time` (none with `motion` off).
    fn flashes<'a>(
        &'a self,
        scene: &'a TitleScene,
        time: f32,
        moves: Moves,
    ) -> impl Iterator<Item = Lamp> + 'a {
        (scene.flashes.iter().enumerate())
            .filter(move |_| moves.drift)
            .filter_map(move |(i, flash)| {
                let (at, strength) = sky::flash(scene.seed, i, flash, &self.easel, time)?;
                Some(Lamp {
                    at,
                    reach: flash.reach * self.easel.span,
                    color: lin(flash.color) * flash.strength * strength,
                    flash: true,
                })
            })
    }

    /// The open sky over the land, for the marks drawn [`Mark::behind`] it: open above the
    /// skyline, in cells of a pixel (or a few, in a window wider or taller than
    /// [`SKY_CELLS`]).
    pub fn sky(&self) -> SkyMask {
        let window = self.easel.window;
        let cell = (window.max_element() / SKY_CELLS).ceil().max(1.0);
        let size = (window / cell).ceil().as_uvec2().max(UVec2::ONE);
        let last = self.skyline.len() - 1;
        let open = (0..size.y)
            .flat_map(|y| (0..size.x).map(move |x| (x, y)))
            .map(|(x, y)| {
                let middle = (Vec2::new(x as f32, y as f32) + 0.5) * cell;
                middle.y < self.skyline[(middle.x as usize).min(last)]
            })
            .collect();
        SkyMask {
            origin: Vec2::ZERO,
            cell: Vec2::splat(cell),
            size,
            open,
        }
    }

    /// The painting at visual time `time`, a glyph at a time, back to front.
    pub fn draw(&self, scene: &TitleScene, time: f32, moves: Moves, mut mark: impl FnMut(Mark)) {
        let easel = &self.easel;
        let drift = if moves.drift { time } else { 0.0 };
        let swell = Self::swell(scene, time, moves);
        let still = |dab: &Dab| -> Mark {
            let on = match dab.waver.0 {
                Waver::Still => false,
                Waver::Flicker => moves.flicker,
                Waver::Glitter => moves.glitter,
            };
            let beat = if on {
                0.5 + 0.5 * (TAU * (time * dab.rate + dab.phase)).sin()
            } else {
                0.0
            };
            Mark {
                at: dab.at,
                ch: dab.ch,
                rgb: (dab.tint.base + dab.tint.warm * swell) * (1.0 - dab.waver.1 * beat),
                alpha: dab.alpha,
                scale: dab.scale,
                turn: dab.turn,
                behind: false,
            }
        };
        for dab in &self.back {
            let mut m = still(dab);
            if dab.veiled {
                let veil = (self.layers.iter())
                    .map(|layer| layer.veil(dab.at, drift))
                    .fold(0.0, f32::max);
                m.alpha *= 1.0 - VEILED * veil;
            }
            mark(m);
        }

        // The lights on the clouds this moment: the scene's, and the storm's flash.
        let mut lamps: Vec<Lamp> = (scene.lights.iter())
            .map(|l| Lamp {
                at: easel.place(l.at),
                reach: l.reach * easel.span,
                color: glare(l) * if l.breathe.is_some() { swell } else { 1.0 },
                flash: false,
            })
            .collect();
        lamps.extend(self.flashes(scene, time, moves));
        let edge = easel.cell * easel.scale;
        for puff in &self.puffs {
            let layer = &self.layers[puff.layer];
            let at = Vec2::new(layer.across(puff.home.x, drift), puff.home.y);
            if at.x < -edge.x || at.x > easel.window.x + edge.x {
                continue;
            }
            let cloud = &scene.clouds[puff.layer];
            mark(Mark {
                at,
                ch: puff.ch,
                rgb: sky::lit(cloud, puff, at, &lamps) * Self::calm(scene, easel, at),
                alpha: puff.alpha,
                scale: puff.scale,
                turn: puff.turn,
                behind: true,
            });
        }
        for dab in &self.front {
            mark(still(dab));
        }
    }

    /// The light on a particle at the pixel `at`: the night's own and the scene's lights.
    pub fn light_at(&self, scene: &TitleScene, at: Vec2, time: f32, moves: Moves) -> Vec3 {
        let lit = lights(scene, &self.easel, at);
        let swell = Self::swell(scene, time, moves);
        (Vec3::splat(NIGHT) + lit.base + lit.warm * swell) * Self::calm(scene, &self.easel, at)
    }

    /// The wash under the dabs at `time`, a cell of the grid at a time, row-major: the sky's
    /// colour and the air the lights light, a cloud's veil, the land's and the water's dark.
    pub fn wash(&self, scene: &TitleScene, time: f32, moves: Moves, out: &mut Vec<Vec3>) {
        let drift = if moves.drift { time } else { 0.0 };
        let swell = Self::swell(scene, time, moves);
        let flashes: Vec<Lamp> = self.flashes(scene, time, moves).collect();
        let (grid, origin) = self.grid;
        out.clear();
        for (i, under) in self.under.iter().enumerate() {
            let cell = IVec2::new(i as i32 % grid.x, i as i32 / grid.x);
            let at = origin + (cell.as_vec2() + 0.5) * self.easel.cell;
            let mut rgb = under.tint.base + under.tint.warm * swell;
            if under.sky > 0.0 {
                let calm = Self::calm(scene, &self.easel, at);
                for (cloud, layer) in scene.clouds.iter().zip(&self.layers) {
                    if cloud.veil > 0.0 {
                        let veil = layer.veil(at, drift) * cloud.veil * under.sky;
                        rgb = rgb.lerp(lin(cloud.color) * calm, veil);
                    }
                }
                // A flash lights the air about it, and the land stands dark before it.
                for flash in &flashes {
                    let near = flash.near(flash.at - at);
                    rgb += flash.color * near * FLASH_AIR * under.sky * calm;
                }
            }
            out.push(rgb);
        }
    }
}

/// The bytes `list` holds on the heap: its capacity.
#[cfg(test)]
pub fn heap<T>(list: &Vec<T>) -> usize {
    list.capacity() * std::mem::size_of::<T>()
}

#[cfg(test)]
mod tests;
