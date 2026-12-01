//! The title scene as a painting (`assets/data/title.toml`, `TitleScene`): a night skyline seen
//! from the side, made of small dabs, each one glyph. Pure functions of the scene, the window,
//! and the time; `ui/title_scene.rs` puts the result on the layers.
//!
//! **The dabs** are free glyphs much smaller than the UI's cells ([`Easel`]), set on a loose
//! lattice: each strays from its place, has its own size and turn, and its own shift of
//! colour, so tone is built as a painter builds it, from many marks no two alike. Tone is also
//! *which* glyph (the lists in the data run from light marks to heavy ones) and *how many*
//! (a cloud's edge has few dabs, its heart all of them).
//!
//! **What is made when**: [`Painting::new`] paints everything for a window once (the land, the
//! water, the stars, the clouds in their own space). [`Painting::draw`] then only moves and
//! lights it for a moment: the clouds' places on the wind and their colours under the lights,
//! the twinkle of a star, the glitter of the water, the swell of the fire.

mod land;
mod noise;
mod sky;

use ascmearc_core::color::Rgb;
use ascmearc_core::content::{TitleCanvas as Canvas, TitleScene};
use glam::{IVec2, Vec2, Vec3};
use land::{Land, Tint, falloff, glare, lava_color, lights};
use noise::{draw, draw3, folds, hash, smooth, unit};
use sky::{Lamp, Layer, Puff};
use std::f32::consts::TAU;

/// Salts of the dabs' own draws: the lattice's, a feature's, the moon's face.
const DAB: u64 = 0x2545_f491_4f6c_dd1d;
const FEATURE: u64 = 0x9fb2_1c65_1e98_df25;
const FACE: u64 = 0xd6e8_feb8_6659_fd93;

/// How much darker the wash under the land's dabs is than the dabs.
const UNDER: f32 = 0.5;

/// How much of a star or the moon the thickest cloud before it hides.
const VEILED: f32 = 0.8;

/// How much of a flash's light the air about it takes.
const FLASH_AIR: f32 = 0.12;

/// How far from the moon's rim the sky's strokes still ring it, in its radii.
const RINGS: f32 = 5.0;

/// How much of the moon's light its path on the water carries.
const MOON_PATH: f32 = 0.35;

/// The night's own light on a particle, before the lights'.
const NIGHT: f32 = 0.3;

/// The glyph of `glyphs` at `t` of the way through them (0 the first, 1 the last).
fn nth(glyphs: &str, t: f32) -> char {
    let n = glyphs.chars().count();
    let i = ((t.clamp(0.0, 1.0) * n as f32) as usize).min(n.saturating_sub(1));
    glyphs.chars().nth(i).unwrap_or(' ')
}

/// A content colour as linear light.
pub fn lin(c: Rgb) -> Vec3 {
    let c = crate::render::color::LinearRgba::from_srgb_u8(c.r, c.g, c.b);
    Vec3::new(c.red, c.green, c.blue)
}

/// The measures of a painting on a window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Easel {
    /// The window, in pixels.
    pub window: Vec2,
    /// A cell of the UI, in pixels: a free glyph at scale 1.
    pub cell: Vec2,
    /// A dab's size against that cell.
    pub scale: f32,
    /// From one dab to the next, in pixels.
    pub pitch: Vec2,
    /// The span: what heights and sizes are measured in, in pixels.
    pub span: f32,
}

impl Easel {
    pub fn new(canvas: &Canvas, window: Vec2, cell: Vec2) -> Self {
        let window = window.max(Vec2::ONE);
        let cell = cell.max(Vec2::ONE);
        let scale = (window.x / canvas.columns / cell.x).clamp(canvas.scale[0], canvas.scale[1]);
        Self {
            window,
            cell,
            scale,
            pitch: cell * scale * Vec2::from(canvas.pitch),
            span: window.x.min(window.y * canvas.widest),
        }
    }

    /// The pixel at `at`: across as a share of the width, up from the bottom in spans.
    pub fn place(&self, at: [f32; 2]) -> Vec2 {
        Vec2::new(at[0] * self.window.x, self.window.y - at[1] * self.span)
    }

    /// How high the pixel row `y` is, in spans.
    pub fn up(&self, y: f32) -> f32 {
        (self.window.y - y) / self.span
    }

    /// The lattice's columns and rows: the window and a dab more on every side.
    fn lattice(&self) -> IVec2 {
        (self.window / self.pitch).ceil().as_ivec2() + 2
    }
}

/// What makes a dab's light come and go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waver {
    Still,
    /// A star's twinkle, a window's candle, lava: the `flicker` switch.
    Flicker,
    /// Water's glitter: the `glyph_animation` switch.
    Glitter,
}

/// One dab that stays where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dab {
    /// Its middle, in pixels.
    pub at: Vec2,
    pub ch: char,
    pub tint: Tint,
    pub alpha: f32,
    pub scale: f32,
    pub turn: f32,
    /// How much of its light it loses at the low point of its beat, the beats a second, and
    /// where in its beat it is at time 0.
    pub waver: (Waver, f32),
    pub rate: f32,
    pub phase: f32,
    /// A cloud before it hides it (a star, the moon).
    pub veiled: bool,
}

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

/// A cell of the wash under the dabs: its still colour, what the breathing lights add, and
/// how open to the sky it is (1 open sky, where a cloud veils it and a flash lights it; 0
/// land or water; between the two just under a crest).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Under {
    tint: Tint,
    sky: f32,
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
    /// The highest land at each pixel column, in pixels down the window: a cloud dab under it
    /// is behind the land.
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
        if let Some(moon) = &scene.moon {
            glints.push(Glint {
                at: easel.place(moon.at),
                rgb: lin(moon.color) * moon.glow * MOON_PATH,
                width: moon.radius * easel.span,
            });
        }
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

    /// How much of the light the calm behind the menu's window leaves at the pixel `at`.
    fn calm(scene: &TitleScene, easel: &Easel, at: Vec2) -> f32 {
        scene.calm.map_or(1.0, |calm| {
            let d = (at - easel.window / 2.0) / (Vec2::from(calm.reach) * easel.cell);
            calm.keep + (1.0 - calm.keep) * smooth(d.length())
        })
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
            let column = (at.x.max(0.0) as usize).min(self.skyline.len() - 1);
            if at.y > self.skyline[column] {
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

/// A light a feature holds up (a lit window): the water under it carries a streak of it.
struct Glint {
    at: Vec2,
    rgb: Vec3,
    /// Its streak's width at the surface, in pixels.
    width: f32,
}

/// Paints the still parts of a scene.
struct Painter<'a> {
    land: &'a Land<'a>,
}

impl Painter<'_> {
    fn scene(&self) -> &TitleScene {
        self.land.scene
    }

    fn easel(&self) -> &Easel {
        &self.land.easel
    }

    fn calm(&self, at: Vec2) -> f32 {
        Painting::calm(self.scene(), self.easel(), at)
    }

    /// The open sky's colour at the pixel `at`: the wash from the horizon up, and the air
    /// each light lights about it.
    fn air(&self, at: Vec2) -> Tint {
        let (scene, easel) = (self.scene(), self.easel());
        let sky = &scene.sky;
        let t = smooth(easel.up(at.y) / sky.height);
        let mut tint = Tint {
            base: lin(sky.horizon).lerp(lin(sky.zenith), t),
            warm: Vec3::ZERO,
        };
        for light in &scene.lights {
            let near = falloff(at - easel.place(light.at), light.reach * easel.span);
            let halo = lin(light.color) * light.halo * near;
            if light.breathe.is_some() {
                tint.warm += halo;
            } else {
                tint.base += halo;
            }
        }
        tint
    }

    /// What is seen at the pixel `at`, the water aside: the land's colour, or the open sky's.
    fn seen(&self, at: Vec2) -> Tint {
        let up = self.easel().up(at.y);
        match self.land.front(at.x, up) {
            Some(r) => {
                let ground = self.land.ground(r, at.x, up);
                match ground.lava {
                    Some((i, heat)) => Tint {
                        base: lava_color(&self.scene().ridges[r].lava[i], heat),
                        warm: Vec3::ZERO,
                    },
                    None => ground.tint,
                }
            }
            None => self.air(at),
        }
    }

    /// The water's own colour at the pixel `at` under its surface, and what it mirrors there.
    fn mirrored(&self, at: Vec2, h: u32) -> Option<Tint> {
        let (scene, easel) = (self.scene(), self.easel());
        let water = scene.water.as_ref()?;
        let depth = water.level - easel.up(at.y);
        if depth < 0.0 {
            return None;
        }
        let own = lin(water.far).lerp(lin(water.near), smooth(depth / water.level.max(1e-3)));
        // The picture stands on its head under the surface, taller, broken sideways by the
        // ripples, the more the nearer.
        let shift =
            (draw(h, 20) - 0.5) * 2.0 * water.ripple * (0.3 + depth / water.level.max(1e-3));
        let above = easel.place([0.0, water.level + depth / water.stretch]);
        let seen = self.seen(Vec2::new(at.x + shift * easel.span, above.y));
        Some(Tint {
            base: own + seen.base * water.mirror,
            warm: seen.warm * water.mirror,
        })
    }

    /// The wash under the dabs at the pixel `at`.
    fn under(&self, at: Vec2) -> Under {
        let up = self.easel().up(at.y);
        let dim = |tint: Tint, by: f32| Tint {
            base: tint.base * by,
            warm: tint.warm * by,
        };
        if let Some(tint) = self.mirrored(at, 0) {
            // Mostly the water's own dark: the picture in it is the dabs' to draw.
            let water = self
                .scene()
                .water
                .as_ref()
                .map_or(Vec3::ZERO, |w| lin(w.far));
            let own = Tint {
                base: water.lerp(tint.base, UNDER),
                warm: tint.warm * UNDER,
            };
            return Under {
                tint: dim(own, UNDER * self.calm(at)),
                sky: 0.0,
            };
        }
        match self.land.front(at.x, up) {
            // From the air's colour at the crest down into the land's dark: the crest itself
            // is the dabs' to draw, finer than the wash's cells.
            Some(r) => {
                let ground = self.land.ground(r, at.x, up);
                let deep = smooth(ground.depth * self.easel().span / (self.easel().cell.y * 1.5));
                let (air, land) = (self.air(at), dim(ground.tint, UNDER));
                let by = self.calm(at);
                Under {
                    tint: Tint {
                        base: air.base.lerp(land.base, deep) * by,
                        warm: air.warm.lerp(land.warm, deep) * by,
                    },
                    sky: 1.0 - deep,
                }
            }
            None => Under {
                tint: dim(self.air(at), self.calm(at)),
                sky: 1.0,
            },
        }
    }

    /// A dab's own shift of `tint`, and the calm on it.
    fn broken(&self, tint: Tint, at: Vec2, h: u32) -> Tint {
        let hue = (Vec3::ONE + draw3(h, 4) * self.scene().brush.color) * self.calm(at);
        Tint {
            base: tint.base * hue,
            warm: tint.warm * hue,
        }
    }

    /// Every place of the lattice: a dab of the land, the water, the moon, a star, or the sky,
    /// or nothing.
    fn lattice(
        &self,
        glints: &[Glint],
        back: &mut Vec<Dab>,
        land: &mut Vec<Dab>,
        water: &mut Vec<Dab>,
    ) {
        let (scene, easel) = (self.scene(), self.easel());
        let brush = scene.brush;
        let size = easel.lattice();
        for j in 0..size.y {
            for i in 0..size.x {
                let h = hash(scene.seed ^ DAB, IVec2::new(i, j));
                let stray = (Vec2::new(draw(h, 1), draw(h, 2)) - 0.5) * 2.0 * brush.place;
                let at = (Vec2::new(i as f32, j as f32) - 0.5 + stray) * easel.pitch;
                let dab = Dab {
                    at,
                    ch: ' ',
                    tint: Tint::default(),
                    alpha: 1.0,
                    scale: easel.scale * (1.0 + (draw(h, 8) - 0.5) * 2.0 * brush.size),
                    turn: (draw(h, 9) - 0.5) * 2.0 * brush.turn,
                    waver: (Waver::Still, 0.0),
                    rate: 0.0,
                    phase: draw(h, 10),
                    veiled: false,
                };
                let up = easel.up(at.y);
                if let Some(tint) = self.mirrored(at, h) {
                    water.extend(self.water(dab, tint, glints, h));
                } else if let Some(r) = self.land.front(at.x, up) {
                    land.extend(self.ground(dab, r, h));
                } else {
                    back.extend(self.heavens(dab, h));
                }
            }
        }
    }

    /// A dab of ridge `r`.
    fn ground(&self, dab: Dab, r: usize, h: u32) -> Option<Dab> {
        let (scene, easel) = (self.scene(), self.easel());
        let ridge = &scene.ridges[r];
        let ground = self.land.ground(r, dab.at.x, easel.up(dab.at.y));
        let pick = |glyphs: &str, tone: f32| nth(glyphs, tone + (draw(h, 3) - 0.5) * 0.3);
        if let Some((i, heat)) = ground.lava {
            let lava = &ridge.lava[i];
            let tint = Tint {
                base: lava_color(lava, heat),
                warm: Vec3::ZERO,
            };
            return Some(Dab {
                ch: pick(&lava.glyphs, heat),
                tint: self.broken(tint, dab.at, h),
                waver: (Waver::Flicker, lava.flicker * (0.4 + 0.6 * draw(h, 11))),
                rate: 0.25 + 0.5 * draw(h, 12),
                turn: dab.turn * 0.3,
                ..dab
            });
        }
        // The crest is drawn whole, so the land's edge is a line; the body thins out.
        let crest = ground.depth * easel.span < easel.pitch.y * 1.6;
        if !crest && unit(h) > ridge.density {
            return None;
        }
        let stroke = (crest && !ridge.slopes.is_empty())
            .then(|| Land::steep(&ground))
            .flatten();
        let (ch, turn) = match stroke {
            Some(climbs) => (
                ridge
                    .slopes
                    .chars()
                    .nth(usize::from(!climbs))
                    .unwrap_or(' '),
                0.0,
            ),
            None => (pick(&ridge.glyphs, ground.tone), dab.turn),
        };
        Some(Dab {
            ch,
            turn,
            tint: self.broken(ground.tint, dab.at, h),
            ..dab
        })
    }

    /// A dab of the sky: the moon's, a star, or one of the sky's own thin marks.
    fn heavens(&self, dab: Dab, h: u32) -> Option<Dab> {
        let (scene, easel) = (self.scene(), self.easel());
        let up = easel.up(dab.at.y);
        let near = self.moonward(dab.at);
        if near.is_some_and(|(d, _)| d < 1.0) {
            return None;
        }
        if let Some(stars) = &scene.stars {
            let haze = smooth(up / stars.above.max(1e-3));
            if unit(h) < stars.density * haze {
                let bright = draw(h, 13).powi(3);
                let color = stars.colors
                    [(draw(h, 14) * stars.colors.len() as f32) as usize % stars.colors.len()];
                let [least, most] = stars.period;
                let tint = Tint {
                    base: lin(color) * (0.2 + bright * (stars.glow - 0.2)) * haze,
                    warm: Vec3::ZERO,
                };
                return Some(Dab {
                    ch: nth(&stars.glyphs, bright),
                    tint: self.broken(tint, dab.at, h),
                    scale: easel.scale * (0.8 + 0.5 * bright),
                    turn: 0.0,
                    waver: (Waver::Flicker, stars.twinkle * (0.3 + 0.7 * draw(h, 15))),
                    rate: 1.0 / (least + (most - least) * draw(h, 16)),
                    veiled: true,
                    ..dab
                });
            }
        }
        let sky = &scene.sky;
        if draw(h, 17) >= sky.density {
            return None;
        }
        let air = self.air(dab.at);
        let lift = 1.0 + sky.lift * (0.4 + 0.6 * draw(h, 19));
        let tint = Tint {
            base: air.base * lift,
            warm: air.warm * lift,
        };
        // A stroke along the sky's slow eddies, and about the moon in rings.
        let eddy = folds(scene.seed ^ FACE, dab.at / (sky.eddy * easel.span), 2, None);
        let mut turn = (eddy - 0.5) * 2.0 * sky.swirl;
        if let Some((d, ring)) = near {
            turn += (ring - turn) * smooth(1.0 - (d - 1.0) / RINGS);
        }
        Some(Dab {
            ch: nth(&sky.glyphs, draw(h, 18)),
            tint: self.broken(tint, dab.at, h),
            turn: turn + dab.turn,
            ..dab
        })
    }

    /// How far the pixel `at` is from the moon's middle, in its radii, and the turn of a
    /// stroke that lies along a ring about it there.
    fn moonward(&self, at: Vec2) -> Option<(f32, f32)> {
        let moon = self.scene().moon.as_ref()?;
        let d = at - self.easel().place(moon.at);
        let ring = (-d.x / d.y.abs().max(1e-3)).atan() * d.y.signum();
        Some((d.length() / (moon.radius * self.easel().span), ring))
    }

    /// The moon: its lit part, in dabs set closer than the lattice's.
    fn moon(&self, out: &mut Vec<Dab>) {
        let (scene, easel) = (self.scene(), self.easel());
        let Some(moon) = &scene.moon else {
            return;
        };
        let radius = moon.radius * easel.span;
        let middle = easel.place(moon.at);
        let pitch = easel.pitch * 0.6;
        let reach = (Vec2::splat(radius) / pitch).ceil().as_ivec2();
        let shadow = middle - Vec2::new(2.0 * radius * (1.0 - moon.phase), 0.0);
        for j in -reach.y..=reach.y {
            for i in -reach.x..=reach.x {
                let h = hash(scene.seed ^ FACE, IVec2::new(i, j));
                let stray = (Vec2::new(draw(h, 1), draw(h, 2)) - 0.5) * 0.6;
                let at = middle + (Vec2::new(i as f32, j as f32) + stray) * pitch;
                let d = (at - middle).length() / radius;
                let up = easel.up(at.y);
                if d >= 1.0
                    || (at - shadow).length() < radius
                    || self.land.front(at.x, up).is_some()
                {
                    continue;
                }
                // Its seas: a slow noise over its face.
                let face = folds(scene.seed ^ FACE, (at - middle) / radius * 1.7, 2, None);
                let tint = Tint {
                    base: lin(moon.color) * moon.glow * (0.55 + 0.75 * face),
                    warm: Vec3::ZERO,
                };
                out.push(Dab {
                    at,
                    ch: nth(&moon.glyphs, 1.0 - d),
                    tint: self.broken(tint, at, h),
                    alpha: 1.0,
                    scale: easel.scale,
                    turn: 0.0,
                    waver: (Waver::Still, 0.0),
                    rate: 0.0,
                    phase: 0.0,
                    veiled: true,
                });
            }
        }
    }

    /// A dab of the water: its own colour and the picture it mirrors, a streak of each light
    /// held over it, and the glitter.
    fn water(&self, dab: Dab, mirrored: Tint, glints: &[Glint], h: u32) -> Option<Dab> {
        let (scene, easel) = (self.scene(), self.easel());
        let water = scene.water.as_ref()?;
        if unit(h) > water.density {
            return None;
        }
        let surface = easel.place([0.0, water.level]).y;
        let depth = (dab.at.y - surface).max(0.0);
        let mut tint = mirrored;
        // A light's streak: straight down from it, widening and fading, in broken pieces.
        for glint in glints {
            let width = glint.width + depth * 0.1;
            let off = (dab.at.x - glint.at.x) / width;
            let length = (surface - glint.at.y).max(easel.pitch.y) * 4.0 + easel.span * 0.03;
            if off.abs() < 2.0 && depth < length {
                let piece = if draw(h, 21) < 0.55 { 1.0 } else { 0.15 };
                let fade = 1.0 - depth / length;
                tint.base += glint.rgb * (-off * off).exp() * fade * fade * piece * water.mirror;
            }
        }
        let bright = (tint.base + tint.warm).max_element();
        let tone = bright * 2.5 + (draw(h, 3) - 0.5) * 0.3;
        let [least, most] = water.period;
        Some(Dab {
            ch: nth(&water.glyphs, tone),
            tint: self.broken(tint, dab.at, h),
            turn: dab.turn * 0.25,
            waver: (Waver::Glitter, water.glitter * (0.3 + 0.7 * draw(h, 22))),
            rate: 1.0 / (least + (most - least) * draw(h, 23)),
            ..dab
        })
    }

    /// The features' dabs: each character of a feature's rows on a lattice of its own, its
    /// bottom row on its ridge. The lit ones are also `glints` for the water.
    fn features(&self, out: &mut Vec<Dab>, glints: &mut Vec<Glint>) {
        let (scene, easel) = (self.scene(), self.easel());
        for (f, feature) in scene.features.iter().enumerate() {
            let middle = feature.at * easel.window.x;
            let foot = easel.place([0.0, self.land.crest(feature.ridge, middle)]).y
                + feature.sink * easel.pitch.y;
            let width = feature.rows[0].len() as f32;
            let rows = feature.rows.len() as f32;
            for (r, row) in feature.rows.iter().enumerate() {
                for (c, &ch) in row.iter().enumerate() {
                    if ch == ' ' {
                        continue;
                    }
                    let cell = Vec2::new(c as f32 + 0.5 - width / 2.0, r as f32 + 0.5 - rows);
                    let at = Vec2::new(middle, foot) + cell * easel.pitch;
                    let h = hash(
                        scene.seed ^ FEATURE.wrapping_mul(f as u64 + 1),
                        IVec2::new(c as i32, r as i32),
                    );
                    let lit = lights(scene, easel, at);
                    let mut dab = Dab {
                        at,
                        ch,
                        tint: Tint {
                            base: lin(feature.color) + lit.base * feature.lit,
                            warm: lit.warm * feature.lit,
                        },
                        alpha: 1.0,
                        scale: easel.scale,
                        turn: 0.0,
                        waver: (Waver::Still, 0.0),
                        rate: 0.0,
                        phase: draw(h, 10),
                        veiled: false,
                    };
                    match feature.inks.get(&ch) {
                        Some(ink) if draw(h, 24) >= ink.dark => {
                            let rgb = lin(ink.color) * ink.glow * (0.7 + 0.3 * draw(h, 25));
                            dab.tint = Tint {
                                base: rgb * self.calm(at),
                                warm: Vec3::ZERO,
                            };
                            dab.waver = (Waver::Flicker, ink.flicker * (0.3 + 0.7 * draw(h, 11)));
                            dab.rate = 0.3 + 1.2 * draw(h, 12);
                            glints.push(Glint {
                                at,
                                rgb,
                                width: easel.pitch.x * 1.2,
                            });
                        }
                        _ => dab.tint = self.broken(dab.tint, at, h),
                    }
                    out.push(dab);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
