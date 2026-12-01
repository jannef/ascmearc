//! Glyph particles: sparks, dust motes, splashes, drawn on the free-glyph layer.
//!
//! Particles are stateless: each one is a pure function of its kind, a seed, and visual time.
//! A continuous kind emits one particle per time slot (`1 / rate` seconds); the slot number and
//! the emitter's key seed a small visual-only RNG that picks the particle's glyph, offset,
//! velocity, and lifetime. A burst is `count` particles seeded by the event. So particles never
//! depend on frame rate, never touch gameplay randomness, and `--freeze-time` shows the same
//! particles every run.
//!
//! The kinds are data (`assets/data/particles/`, `ascmearc_core::content::ParticleKind`; #2268).
//! This is still the CPU evaluation with its old generator, and it draws what the inline emitters
//! it replaced could say: a kind's `rate` or `count`, `life`, `offset`, `area`, `velocity`,
//! `velocity_jitter`, `gravity`, the sideways `wander` and its rate, `glyphs`, `colors`, the
//! alpha curve, the size at birth, and `glow`, and a placement's `tint`. The rest of the
//! vocabulary is loaded and checked by the core and drawn once the engine's particle pipeline
//! takes over (docs/design/particles.md §10).

use super::post::emissive;
use crate::render::color::LinearRgba;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{AlphaPoint, ParticleKind};
use glam::Vec2;
use std::f32::consts::TAU;

/// Most particles one ambient emitter or burst shows at a time.
pub const MAX_PER_EMITTER: usize = 48;

/// Fraction of a missile's or a mark's life spent fading in ([`fade`]), so it never pops into
/// view.
const FADE_IN: f32 = 0.1;

/// One particle at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// Top-left corner of the particle's glyph cell, in level cells (fractional).
    pub pos: Vec2,
    pub ch: char,
    /// Linear color with fade as alpha; glowing particles exceed 1 (HDR).
    pub color: LinearRgba,
    pub scale: f32,
    /// Whether the particle glows (it is a light, so scene lighting does not shade it).
    pub emissive: bool,
}

/// SplitMix64: a tiny, well-mixed generator for visual randomness only.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator for `stream` of `key`; equal inputs give equal sequences on every platform.
    pub fn new(key: u64, stream: u64) -> Self {
        let mut rng = Rng(key ^ stream.wrapping_mul(0xd1b5_4a32_d192_ed03));
        rng.next_u64();
        rng
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// An sRGB content color as linear RGB.
pub fn linear(c: Rgb) -> LinearRgba {
    LinearRgba::from_srgb_u8(c.r, c.g, c.b)
}

/// The color of a gradient of evenly spaced `stops` at `x` in `[0, 1]`, blended in linear RGB.
/// `paint` maps each stop to the screen (the color palette).
pub fn gradient(stops: &[Rgb], x: f32, paint: impl Fn(Rgb) -> Rgb) -> LinearRgba {
    match stops {
        [] => LinearRgba::WHITE,
        [only] => linear(paint(*only)),
        _ => {
            let t = x.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
            let i = (t.floor() as usize).min(stops.len() - 2);
            let (a, b) = (linear(paint(stops[i])), linear(paint(stops[i + 1])));
            let f = t - i as f32;
            LinearRgba::rgb(
                a.red + (b.red - a.red) * f,
                a.green + (b.green - a.green) * f,
                a.blue + (b.blue - a.blue) * f,
            )
        }
    }
}

/// A kind's opacity at the moment `x` of a particle's life (`x` in `[0, 1]`): its alpha curve,
/// straight lines between the points, holding the first and the last values outside them.
pub fn alpha_at(curve: &[AlphaPoint], x: f32) -> f32 {
    let Some(first) = curve.first() else {
        return 1.0;
    };
    if x <= first.t {
        return first.a;
    }
    for pair in curve.windows(2) {
        let (p, q) = (pair[0], pair[1]);
        if x < q.t {
            // From the fainter end, where the precision is.
            return if q.a < p.a {
                q.a + (p.a - q.a) * ((q.t - x) / (q.t - p.t))
            } else {
                p.a + (q.a - p.a) * ((x - p.t) / (q.t - p.t))
            };
        }
    }
    curve[curve.len() - 1].a
}

/// Opacity over a glyph's short life that is no particle kind (`x` in `[0, 1]`): a quick fade
/// in, then a fade out over the last `fade` of its life.
pub fn fade(x: f32, fade: f32) -> f32 {
    let fade_in = (x / FADE_IN).min(1.0);
    let fade_out = if fade > 0.0 && x > 1.0 - fade {
        (1.0 - x) / fade
    } else {
        1.0
    };
    (fade_in * fade_out).clamp(0.0, 1.0)
}

/// How particles are placed and colored: the emitter's origin (a cell's top-left, in level cells),
/// which way its `y` points (a unit vector; [`Source::UPRIGHT`] as written, or downstream for
/// `obstacle` emitters), the color palette applied to its colors, and its placement's `tint`,
/// which multiplies them.
#[derive(Clone, Copy, Debug)]
pub struct Source<P> {
    pub origin: Vec2,
    pub down: Vec2,
    pub paint: P,
    pub tint: Option<Rgb>,
}

impl Source<()> {
    /// An emitter as written: `y` points down the screen.
    pub const UPRIGHT: Vec2 = Vec2::new(0.0, 1.0);
}

impl<P> Source<P> {
    /// The source with a placement's `tint`.
    pub fn tinted(self, tint: Option<Rgb>) -> Self {
        Self { tint, ..self }
    }
}

/// The particle drawn from `rng`, `age` seconds after it left its source, or `None` if it is not
/// alive then. Draws the same random numbers in the same order whatever the age, so a particle
/// keeps its identity over its life.
fn particle(
    e: &ParticleKind,
    rng: &mut Rng,
    source: Source<impl Fn(Rgb) -> Rgb>,
    age: f32,
) -> Option<Particle> {
    let life = e.life[1] - (e.life[1] - e.life[0]) * rng.unit();
    let n = e.glyphs.chars().count().max(1);
    let ch = e
        .glyphs
        .chars()
        .nth(((rng.unit() * n as f32) as usize).min(n - 1))
        .unwrap_or('.');
    let offset = Vec2::from(e.offset) + Vec2::new(rng.signed(), rng.signed()) * Vec2::from(e.area);
    let velocity = Vec2::from(e.velocity)
        + Vec2::new(rng.signed(), rng.signed()) * Vec2::from(e.velocity_jitter);
    let sway_phase = rng.unit();
    if !(0.0..life).contains(&age) {
        return None;
    }
    let x = age / life;
    let sway = e.wander[0] * (TAU * (age * e.wander_rate + sway_phase)).sin();
    let moved = offset + velocity * age + Vec2::new(sway, 0.5 * e.gravity * age * age);
    // Turn the emitter so its `y` points `down` (its `x` stays to the right of it).
    let down = source.down;
    let pos = source.origin + Vec2::new(down.y, -down.x) * moved.x + down * moved.y;
    let mut color = gradient(&e.colors, x, &source.paint);
    if let Some(tint) = source.tint.map(|tint| linear((source.paint)(tint))) {
        color = LinearRgba::rgb(
            color.red * tint.red,
            color.green * tint.green,
            color.blue * tint.blue,
        );
    }
    let mut color = emissive(color, e.glow);
    color.alpha = alpha_at(&e.alpha, x);
    Some(Particle {
        pos,
        ch,
        color,
        scale: e.scale[0],
        emissive: e.glow > 0.0,
    })
}

/// The live particles of a continuous kind's emitter at `time`. `key` identifies the source (its cell or
/// creature), so neighboring sources never emit in lockstep.
pub fn ambient(
    e: &ParticleKind,
    key: u64,
    source: Source<impl Fn(Rgb) -> Rgb + Copy>,
    time: f32,
    out: &mut Vec<Particle>,
) {
    if e.rate <= 0.0 {
        return;
    }
    let period = 1.0 / e.rate;
    // Slots born within one life (plus a slot of jitter) before `time` may still be alive.
    let last = (time / period).floor() as i64;
    let first = ((time - e.life[1]) / period).floor() as i64 - 1;
    let first = first.max(last - MAX_PER_EMITTER as i64 + 1);
    for slot in first..=last {
        let mut rng = Rng::new(key, slot as u64);
        let born = (slot as f32 + rng.unit()) * period;
        // No particle outlives the emitter's life: skip the rest of its draws (sparse emitters
        // over many cells, such as rain, mostly land here).
        if !(0.0..e.life[1]).contains(&(time - born)) {
            continue;
        }
        if let Some(p) = particle(e, &mut rng, source, time - born) {
            out.push(p);
        }
    }
}

/// The live particles at `time` of an emitter carried by a moving source (a burning missile's
/// embers): it emits `rate` a second while the source moves, between visual times `span.0` and
/// `span.1`, each particle from where the source was when it was born (`origin(born)`, a cell's
/// top-left in level cells), so they stay behind as it flies on. `key` identifies the source.
pub fn trail(
    e: &ParticleKind,
    key: u64,
    span: (f32, f32),
    origin: impl Fn(f32) -> Vec2,
    source: Source<impl Fn(Rgb) -> Rgb + Copy>,
    time: f32,
    out: &mut Vec<Particle>,
) {
    if e.rate <= 0.0 || time < span.0 {
        return;
    }
    let period = 1.0 / e.rate;
    let first = (span.0 / period).floor() as i64;
    let last = (time.min(span.1) / period).floor() as i64;
    let first = first.max(last - MAX_PER_EMITTER as i64 + 1);
    for slot in first..=last {
        let mut rng = Rng::new(key, slot as u64);
        let born = (slot as f32 + rng.unit()) * period;
        if !(span.0..=span.1).contains(&born) || !(0.0..e.life[1]).contains(&(time - born)) {
            continue;
        }
        let source = Source {
            origin: origin(born),
            ..source
        };
        if let Some(p) = particle(e, &mut rng, source, time - born) {
            out.push(p);
        }
    }
}

/// The live particles of a burst `age` seconds after it went off.
pub fn burst(
    e: &ParticleKind,
    seed: u64,
    source: Source<impl Fn(Rgb) -> Rgb + Copy>,
    age: f32,
    out: &mut Vec<Particle>,
) {
    for i in 0..(e.count as usize).min(MAX_PER_EMITTER) {
        let mut rng = Rng::new(seed, i as u64);
        if let Some(p) = particle(e, &mut rng, source, age) {
            out.push(p);
        }
    }
}

/// A stable 64-bit key for a level position, used to seed a source's particles.
pub fn cell_key(x: i32, y: i32) -> u64 {
    (u64::from(x as u32) << 32) | u64::from(y as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::content::{GlyphPick, Lean, MaskSet};

    /// The alpha curve the loader makes of `fade_in = 0.1`, a `fade_out`, and an `opacity`.
    fn curve(fade_out: f32, opacity: f32) -> [AlphaPoint; 4] {
        let point = |t, a| AlphaPoint { t, a };
        let end = if fade_out > 0.0 { 0.0 } else { opacity };
        [
            point(0.0, 0.0),
            point(0.1, opacity),
            point(1.0 - fade_out, opacity),
            point(1.0, end),
        ]
    }

    fn sparks() -> ParticleKind {
        ParticleKind {
            id: "sparks".into(),
            rate: 8.0,
            jitter: 1.0,
            count: 0,
            stagger: 0.0,
            life: [0.7, 1.0],
            offset: [0.0, 0.0],
            area: [0.3, 0.1],
            ring: None,
            follow: true,
            velocity: [0.0, -1.5],
            velocity_jitter: [0.4, 0.3],
            radial: [0.0, 0.0],
            gravity: 0.6,
            drag: 0.0,
            wander: [0.1, 0.0],
            wander_rate: 0.35,
            orbit: 0.0,
            glyphs: "'`.".into(),
            pick: GlyphPick::Random,
            colors: vec![Rgb::WHITE, Rgb::new(255, 128, 0)],
            shade: 0.0,
            alpha: curve(0.5, 1.0),
            scale: [0.7, 0.7],
            lean: Lean::None,
            glow: 0.5,
            lit: true,
            over: MaskSet::SEEN,
            clip: false,
            layer: None,
            then: None,
        }
    }

    fn at(x: f32, y: f32) -> Source<fn(Rgb) -> Rgb> {
        Source {
            origin: Vec2::new(x, y),
            down: Source::UPRIGHT,
            paint: |c| c,
            tint: None,
        }
    }

    #[test]
    fn turned_emitters_move_their_way() {
        let mut e = sparks();
        e.gravity = 0.0;
        e.wander = [0.0, 0.0];
        e.velocity = [0.0, 1.0];
        e.velocity_jitter = [0.0, 0.0];
        e.area = [0.0, 0.0];
        e.offset = [0.2, 0.0];
        let mut rng = Rng::new(1, 1);
        let upright = particle(&e, &mut rng.clone(), at(0.0, 0.0), 0.5).expect("alive");
        assert!((upright.pos - Vec2::new(0.2, 0.5)).length() < 1e-5);
        // Turned to run east: `y` (downstream) is east, `x` is north.
        let east = Source {
            down: Vec2::new(1.0, 0.0),
            ..at(0.0, 0.0)
        };
        let turned = particle(&e, &mut rng, east, 0.5).expect("alive");
        assert!((turned.pos - Vec2::new(0.5, -0.2)).length() < 1e-5);
    }

    #[test]
    fn rng_is_deterministic_and_uniform() {
        let a: Vec<u64> = (0..4).map(|_| Rng::new(7, 3).next_u64()).collect();
        assert!(a.windows(2).all(|w| w[0] == w[1]));
        assert_ne!(Rng::new(7, 3).next_u64(), Rng::new(7, 4).next_u64());
        assert_ne!(Rng::new(7, 3).next_u64(), Rng::new(8, 3).next_u64());
        let mut rng = Rng::new(1, 2);
        let mut buckets = [0u32; 4];
        for _ in 0..4000 {
            let u = rng.unit();
            assert!((0.0..1.0).contains(&u));
            buckets[(u * 4.0) as usize] += 1;
        }
        assert!(
            buckets.iter().all(|&n| (850..1150).contains(&n)),
            "{buckets:?}"
        );
    }

    #[test]
    fn ambient_particles_are_a_pure_function_of_time() {
        let e = sparks();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        ambient(&e, cell_key(3, 4), at(3.0, 4.0), 12.34, &mut a);
        ambient(&e, cell_key(3, 4), at(3.0, 4.0), 12.34, &mut b);
        assert_eq!(a, b);
        // About rate × mean life particles are alive.
        assert!((4..=10).contains(&a.len()), "{} particles", a.len());
        let mut other = Vec::new();
        ambient(&e, cell_key(4, 4), at(3.0, 4.0), 12.34, &mut other);
        assert_ne!(a, other, "different sources emit differently");
    }

    #[test]
    fn particles_rise_fade_and_stay_near_their_source() {
        let e = sparks();
        let mut all = Vec::new();
        for i in 0..50 {
            ambient(&e, 99, at(10.0, 10.0), i as f32 * 0.21, &mut all);
        }
        for p in &all {
            // Rising sparks: at most 1.5 cells/s for a second, gravity slows them.
            assert!(
                p.pos.y <= 10.0 + e.area[1] + 0.05 && p.pos.y > 8.0,
                "{:?}",
                p.pos
            );
            assert!((p.pos.x - 10.0).abs() <= 0.3 + 0.4 + 0.1 + 1e-4);
            assert!((0.0..=1.0).contains(&p.color.alpha));
            assert!("'`.".contains(p.ch));
            assert!(p.emissive);
        }
    }

    #[test]
    fn a_particle_keeps_its_identity_over_its_life() {
        let e = sparks();
        let mut rng = Rng::new(5, 5);
        let young = particle(&e, &mut rng.clone(), at(0.0, 0.0), 0.1).expect("alive");
        let old = particle(&e, &mut rng, at(0.0, 0.0), 0.5).expect("alive");
        assert_eq!(young.ch, old.ch);
        assert!(old.pos.y < young.pos.y, "it rises");
        assert_eq!(particle(&e, &mut Rng::new(5, 5), at(0.0, 0.0), -0.1), None);
        assert_eq!(particle(&e, &mut Rng::new(5, 5), at(0.0, 0.0), 1.0), None);
    }

    #[test]
    fn bursts_show_count_particles_then_end() {
        let mut e = sparks();
        e.rate = 0.0;
        e.count = 6;
        let mut out = Vec::new();
        burst(&e, 42, at(0.0, 0.0), 0.05, &mut out);
        assert_eq!(out.len(), 6);
        out.clear();
        burst(&e, 42, at(0.0, 0.0), 1.0, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn opacity_keeps_particles_faint() {
        let mut e = sparks();
        e.alpha = curve(0.5, 0.4);
        let mut out = Vec::new();
        for i in 0..40 {
            ambient(&e, 7, at(0.0, 0.0), i as f32 * 0.13, &mut out);
        }
        assert!(!out.is_empty());
        assert!(out.iter().all(|p| p.color.alpha <= 0.4 + 1e-6));
        assert!(out.iter().any(|p| p.color.alpha > 0.3));
    }

    #[test]
    fn a_life_written_as_a_range_is_the_old_hidden_rule() {
        // Every particle lives between the range's ends, as it did between 70 % and 100 %.
        let e = sparks();
        for seed in 0..200 {
            let alive = |age| particle(&e, &mut Rng::new(seed, 1), at(0.0, 0.0), age).is_some();
            assert!(alive(0.69) && !alive(1.0), "seed {seed}");
        }
        // A single number is exactly that.
        let exact = ParticleKind {
            life: [0.5, 0.5],
            ..sparks()
        };
        for seed in 0..50 {
            let alive = |age| particle(&exact, &mut Rng::new(seed, 1), at(0.0, 0.0), age).is_some();
            assert!(alive(0.499) && !alive(0.5));
        }
    }

    #[test]
    fn the_alpha_curve_is_the_fade_it_was_written_as() {
        // The shorthand's curve draws what the old fade in, fade out, and opacity drew.
        for (fade_out, opacity) in [(0.5, 1.0), (0.6, 0.45), (0.4, 0.35), (0.8, 0.4), (0.0, 0.7)] {
            let points = curve(fade_out, opacity);
            for i in 0..100 {
                let x = i as f32 / 100.0;
                let old = fade(x, fade_out) * opacity;
                assert!(
                    (alpha_at(&points, x) - old).abs() < 1e-6,
                    "{fade_out} at {x}"
                );
            }
        }
        // A written curve: straight lines between its points, held outside them.
        let point = |t, a| AlphaPoint { t, a };
        let flicker = [
            point(0.2, 1.0),
            point(0.4, 0.2),
            point(0.6, 1.0),
            point(0.8, 0.0),
        ];
        assert_eq!(alpha_at(&flicker, 0.0), 1.0);
        assert!((alpha_at(&flicker, 0.3) - 0.6).abs() < 1e-6);
        assert!((alpha_at(&flicker, 0.5) - 0.6).abs() < 1e-6);
        assert_eq!(alpha_at(&flicker, 0.9), 0.0);
        // Points at one moment are a step.
        let step = [
            point(0.0, 0.5),
            point(0.0, 0.5),
            point(1.0, 0.5),
            point(1.0, 0.5),
        ];
        assert_eq!((alpha_at(&step, 0.0), alpha_at(&step, 0.99)), (0.5, 0.5));
    }

    #[test]
    fn a_tint_multiplies_the_colours() {
        let e = ParticleKind {
            glow: 0.0,
            ..sparks()
        };
        let plain = particle(&e, &mut Rng::new(3, 3), at(0.0, 0.0), 0.3).expect("alive");
        let red = Source {
            tint: Some(Rgb::new(255, 0, 0)),
            ..at(0.0, 0.0)
        };
        let tinted = particle(&e, &mut Rng::new(3, 3), red, 0.3).expect("alive");
        assert_eq!((tinted.pos, tinted.ch), (plain.pos, plain.ch));
        assert_eq!(tinted.color.red, plain.color.red);
        assert_eq!((tinted.color.green, tinted.color.blue), (0.0, 0.0));
        assert_eq!(tinted.color.alpha, plain.color.alpha);
        let white = Source {
            tint: Some(Rgb::WHITE),
            ..at(0.0, 0.0)
        };
        assert_eq!(particle(&e, &mut Rng::new(3, 3), white, 0.3), Some(plain));
    }

    #[test]
    fn fade_ramps_in_and_out() {
        assert_eq!(fade(0.0, 0.5), 0.0);
        assert_eq!(fade(0.3, 0.5), 1.0);
        assert!((fade(0.75, 0.5) - 0.5).abs() < 1e-6);
        assert_eq!(fade(1.0, 0.5), 0.0);
        assert_eq!(fade(0.9, 0.0), 1.0);
    }

    #[test]
    fn gradient_interpolates_stops() {
        let stops = [Rgb::BLACK, Rgb::WHITE, Rgb::BLACK];
        let same = |c| c;
        assert_eq!(gradient(&stops, 0.0, same), LinearRgba::BLACK);
        assert_eq!(gradient(&stops, 0.5, same), LinearRgba::WHITE);
        assert_eq!(gradient(&stops, 1.0, same), LinearRgba::BLACK);
        assert!((gradient(&stops, 0.25, same).red - 0.5).abs() < 1e-6);
        assert_eq!(gradient(&[Rgb::WHITE], 0.7, same), LinearRgba::WHITE);
        // The palette applies to every stop.
        let invert = |c: Rgb| Rgb::new(255 - c.r, 255 - c.g, 255 - c.b);
        assert_eq!(gradient(&stops, 0.0, invert), LinearRgba::WHITE);
    }

    /// The engine's interpreter knows the marked mask's bit without depending on core: the two
    /// are one bit.
    #[test]
    fn the_marked_mask_is_the_engines() {
        assert_eq!(
            u32::from(MaskSet::MARKED.bits()),
            crate::frontend::particles::MASK_MARKED
        );
    }
}
