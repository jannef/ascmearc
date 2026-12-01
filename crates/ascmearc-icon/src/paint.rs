//! The painting: what is at a place in the square, as a material, a colour, and how dense and
//! how hot it is. A pure function of the place and the numbers in the spec; the mosaic
//! (`mosaic.rs`) samples it once a cell.

use crate::color::{add, lerp, mix, scale};
use crate::spec::{Point, Rgb, Spec};

/// What a place holds. Each has its own glyph ramp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    Sky,
    Smoke,
    Rock,
    Lava,
    Crater,
}

/// The painting at one place.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub material: Material,
    /// The material's colour here: the glyph's.
    pub color: Rgb,
    /// The sky behind it: the cell's background where the material is thin.
    pub under: Rgb,
    /// How much of the sky the material hides, 0 to 1 (the sky itself: 0).
    pub cover: f32,
    /// Where on the material's ramp, 0 (faintest) to 1 (densest).
    pub level: f32,
    /// How much of its colour glows.
    pub glow: f32,
    /// How many times the usual share of its colour the cell's background keeps.
    pub ground: f32,
}

/// The painting as one output size sees it.
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    pub spec: &'a Spec,
    /// How much wider than drawn the crater, the lava, and the plume are (1 in the full view).
    pub fat: f32,
    pub lava: bool,
    pub stars: bool,
}

impl Scene<'_> {
    /// The cone's left and right edge at height `y`; `None` above the rim.
    pub fn flanks(&self, y: f32) -> Option<(f32, f32)> {
        let cone = &self.spec.cone;
        let d = y - cone.rim[1];
        (d >= 0.0).then(|| {
            let half = |slope: f32| cone.rim_half + slope * d + cone.curve * d * d;
            (
                cone.rim[0] - half(cone.slope[0]),
                cone.rim[0] + half(cone.slope[1]),
            )
        })
    }

    /// How much of the fire's light reaches `p`, 1 at the crater, falling off over `reach`.
    pub fn light(&self, p: Point, reach: f32) -> f32 {
        let rim = self.spec.cone.rim;
        let d = (p[0] - rim[0]).hypot(p[1] - rim[1]) / reach;
        1.0 / (1.0 + d * d)
    }

    /// The sky's colour at `p`, the fire's wash on it.
    fn sky(&self, p: Point) -> (Rgb, f32) {
        let sky = &self.spec.sky;
        let base = mix(sky.top, sky.bottom, p[1] * p[1]);
        let wash = self.light(p, sky.wash_reach).powi(2);
        (add(base, scale(sky.wash, wash * sky.wash_strength)), wash)
    }

    pub fn sample(&self, p: Point) -> Sample {
        let (under, wash) = self.sky(p);
        if let Some((left, right)) = self.flanks(p[1])
            && (left..right).contains(&p[0])
        {
            return self.cone(p, under);
        }
        if let Some(smoke) = self.smoke(p, under) {
            return smoke;
        }
        let sky = &self.spec.sky;
        let star = self.stars && wash < 0.08 && {
            let cell = [(p[0] * 64.0).floor() as i32, (p[1] * 32.0).floor() as i32];
            hash(cell[0], cell[1], 7) < sky.stars
        };
        let (color, level) = if star {
            (sky.star, 0.55)
        } else {
            let speck = noise([p[0] * 64.0 - 0.5, p[1] * 32.0 - 0.5], 3);
            let level = 0.12 + 0.8 * wash.sqrt() + (speck - 0.5) * 0.2;
            (
                add(under, scale(sky.dots, 0.015 + 0.3 * wash.sqrt())),
                level,
            )
        };
        Sample {
            material: Material::Sky,
            color,
            under,
            cover: 0.0,
            level: level.clamp(0.0, 1.0),
            glow: 0.0,
            ground: 1.0,
        }
    }

    /// Inside the cone: the crater's mouth, a lava stream, or rock.
    fn cone(&self, p: Point, under: Rgb) -> Sample {
        let spec = self.spec;
        let (cone, crater, lava) = (&spec.cone, &spec.crater, &spec.lava);
        let [dx, d] = [p[0] - cone.rim[0], p[1] - cone.rim[1]];
        let solid = |material, color, level: f32, glow, ground| Sample {
            material,
            color,
            under,
            cover: 1.0,
            level: level.clamp(0.0, 1.0),
            glow,
            ground,
        };
        let t = d / (crater.depth * self.fat.sqrt());
        if t < 1.0 {
            let half = lerp(crater.half[0], crater.half[1], t) * self.fat;
            let k = dx.abs() / half;
            if k < 1.0 {
                let color = mix(crater.core, crater.edge, (k * k).max(t));
                let glow = crater.glow * (1.0 - 0.6 * t);
                return solid(Material::Crater, color, 1.0, glow, lava.ground);
            }
        }
        let speck = noise([p[0] * cone.grain - 0.5, p[1] * cone.grain / 2.0 - 0.5], 1);
        for stream in lava.stream.iter().filter(|_| self.lava) {
            let t = d / stream.length;
            if t >= 1.0 {
                continue;
            }
            let wave = (stream.waves * std::f32::consts::TAU * t).sin() * (t * 4.0).min(1.0);
            let middle = stream.start + stream.drift * t + stream.wobble * wave;
            if (dx - middle).abs() < stream.width * self.fat * (1.0 - 0.35 * t) {
                let heat = 1.0 - t;
                let color = mix(
                    scale(lava.cool, lerp(0.55, 1.0, heat)),
                    lava.hot,
                    heat * heat,
                );
                let level = 0.25 + 0.75 * heat + (speck - 0.5) * 0.3;
                let glow = lava.glow * (0.35 + 0.65 * heat);
                return solid(Material::Lava, color, level, glow, lava.ground);
            }
        }
        let light = self.light(p, cone.light_reach);
        let level = (cone.level[0] + cone.level[1] * (speck - 0.5) + cone.light_level * light)
            .clamp(0.0, 1.0);
        let color = scale(
            mix(cone.far, cone.near, light.sqrt()),
            0.25 + 0.65 * level + 0.3 * light,
        );
        let ground = 1.0 + cone.ground_light * light;
        solid(Material::Rock, color, level, 0.0, ground)
    }

    /// The plume at `p`, if it reaches there: the nearest blob of its path.
    fn smoke(&self, p: Point, under: Rgb) -> Option<Sample> {
        let plume = &self.spec.plume;
        let last = (plume.path.len() - 1) as f32;
        // The least distance to the path in blob radii, and how far along the path that is.
        let mut nearest = (f32::MAX, 0.0);
        for (i, pair) in plume.path.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let along = [b[0] - a[0], b[1] - a[1]];
            let length = along[0] * along[0] + along[1] * along[1];
            let t = if length > 0.0 {
                (((p[0] - a[0]) * along[0] + (p[1] - a[1]) * along[1]) / length).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let at = [a[0] + along[0] * t, a[1] + along[1] * t];
            let radius = lerp(a[2], b[2], t) * self.fat;
            let q = (p[0] - at[0]).hypot(p[1] - at[1]) / radius;
            if q < nearest.0 {
                nearest = (q, (i as f32 + t) / last);
            }
        }
        let (q, along) = nearest;
        let ragged = noise([p[0] * plume.grain, p[1] * plume.grain], 5)
            + 0.5 * noise([p[0] * plume.grain * 2.7, p[1] * plume.grain * 2.7], 6)
            - 0.75;
        let density = 1.0 - q + ragged * plume.rough;
        if density <= 0.0 {
            return None;
        }
        // Thinner the farther it has drifted.
        let level = (density * 1.25 * lerp(1.0, plume.thin, along)).clamp(0.0, 1.0);
        let heat = (1.0 - along / plume.hot).clamp(0.0, 1.0).powf(1.3);
        let grey = scale(plume.grey, 0.3 + 0.7 * level);
        let fire = scale(plume.fire, 0.6 + 0.7 * level);
        Some(Sample {
            material: Material::Smoke,
            color: mix(grey, fire, heat),
            under,
            cover: (density * 3.0).clamp(0.0, 1.0),
            level,
            glow: heat * plume.glow,
            ground: plume.ground,
        })
    }
}

/// A number in 0..1 from a lattice point: the same everywhere, every run.
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x85eb_ca6b)
        ^ (y as u32).wrapping_mul(0xc2b2_ae35)
        ^ seed.wrapping_mul(0x27d4_eb2f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// Value noise in 0..1: [`hash`] at the lattice points, smooth between them.
fn noise(p: Point, seed: u32) -> f32 {
    let cell = [p[0].floor(), p[1].floor()];
    let f = [p[0] - cell[0], p[1] - cell[1]].map(|t| t * t * (3.0 - 2.0 * t));
    let at = |dx: i32, dy: i32| hash(cell[0] as i32 + dx, cell[1] as i32 + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * f[0];
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * f[0];
    top + (bottom - top) * f[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(spec: &Spec) -> Scene<'_> {
        Scene {
            spec,
            fat: 1.0,
            lava: true,
            stars: true,
        }
    }

    #[test]
    fn the_crater_is_under_the_rim_and_the_sky_above_the_flanks() {
        let spec = Spec::parse(crate::SPEC).expect("the built-in icon");
        let scene = scene(&spec);
        let [x, y] = spec.cone.rim;
        assert_eq!(scene.sample([x, y + 0.01]).material, Material::Crater);
        assert_eq!(scene.sample([0.95, 0.3]).material, Material::Sky);
        assert_eq!(scene.sample([0.2, 0.95]).material, Material::Rock);
        assert_eq!(scene.flanks(y - 0.01), None);
        let (left, right) = scene.flanks(0.9).expect("below the rim");
        assert!(left < x - spec.cone.rim_half && right > x + spec.cone.rim_half);
    }

    #[test]
    fn the_plume_leaves_the_crater_hot_and_ends_grey() {
        let spec = Spec::parse(crate::SPEC).expect("the built-in icon");
        let scene = scene(&spec);
        let foot = spec.plume.path[1];
        let far = spec.plume.path[spec.plume.path.len() - 2];
        let hot = scene.sample([foot[0], foot[1]]);
        let cold = scene.sample([far[0], far[1]]);
        assert_eq!(
            (hot.material, cold.material),
            (Material::Smoke, Material::Smoke)
        );
        assert!(hot.glow > 0.0 && cold.glow == 0.0);
        assert!(
            hot.color[0] > hot.color[2] * 2.0,
            "the foot is fire-coloured"
        );
    }

    #[test]
    fn without_lava_the_face_is_rock() {
        let spec = Spec::parse(crate::SPEC).expect("the built-in icon");
        let any_lava = |scene: Scene| {
            (0..200).any(|i| {
                let p = [i as f32 / 200.0, spec.cone.rim[1] + spec.crater.depth * 2.0];
                scene.sample(p).material == Material::Lava
            })
        };
        assert!(any_lava(scene(&spec)));
        assert!(!any_lava(Scene {
            lava: false,
            ..scene(&spec)
        }));
    }
}
