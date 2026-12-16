//! The title scene's chance: hashes and value noise, pure functions of a seed and a place, the
//! same on every platform and every run.

use crate::render::anim::scramble;
use glam::{IVec2, Vec2, Vec3};

/// A hash of a seed and a lattice point.
pub fn hash(seed: u64, p: IVec2) -> u32 {
    scramble(p.x as u32 ^ scramble(p.y as u32 ^ key(seed)))
}

/// A seed as the 32 bits [`hash`] mixes the point into (the compose pass's noise takes it).
fn key(seed: u64) -> u32 {
    scramble(seed as u32 ^ (seed >> 32) as u32)
}

/// The seed of [`folds`]'s octave `octave`.
fn octave(seed: u64, octave: u32) -> u64 {
    seed ^ u64::from(octave + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// The keys of [`folds`]'s first two octaves.
pub fn keys(seed: u64) -> [u32; 2] {
    [0, 1].map(|o| key(octave(seed, o)))
}

/// A hash as a number in 0 to 1.
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// A dab's own draws: number `n` of the dab with hash `h`, in 0 to 1.
pub fn draw(h: u32, n: u32) -> f32 {
    unit(scramble(h ^ n.wrapping_mul(0x9e37_79b9)))
}

/// Three draws about 0, each within ±1: a dab's own colour shift.
pub fn draw3(h: u32, n: u32) -> Vec3 {
    Vec3::new(draw(h, n), draw(h, n + 1), draw(h, n + 2)) * 2.0 - 1.0
}

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Value noise in 0 to 1: random values at whole points, eased in between. With `wrap`, the
/// same again every `wrap` whole points across.
fn value(seed: u64, p: Vec2, wrap: Option<i32>) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let c = cell.as_ivec2();
    let at = |dx: i32, dy: i32| {
        let x = match wrap {
            Some(n) => (c.x + dx).rem_euclid(n.max(1)),
            None => c.x + dx,
        };
        unit(hash(seed, IVec2::new(x, c.y + dy)))
    };
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * f.x;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * f.x;
    top + (bottom - top) * f.y
}

/// `octaves` of value noise, each twice as fine and half as strong, in 0 to 1: about 0.5,
/// seldom below 0.2 or above 0.8. With `wrap`, the same again every `wrap` units across.
pub fn folds(seed: u64, p: Vec2, octaves: u32, wrap: Option<i32>) -> f32 {
    let (mut sum, mut weight, mut total) = (0.0, 1.0, 0.0);
    for octave in 0..octaves {
        let k = 1i32 << octave;
        sum += weight
            * value(
                self::octave(seed, octave),
                p * k as f32,
                wrap.map(|n| n * k),
            );
        total += weight;
        weight *= 0.5;
    }
    sum / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_folds_repeat_across_and_stay_in_range() {
        for i in 0..200 {
            let p = Vec2::new(i as f32 * 0.173, i as f32 * 0.091);
            let a = folds(7, p, 4, Some(5));
            let b = folds(7, p + Vec2::new(5.0, 0.0), 4, Some(5));
            assert!((a - b).abs() < 1e-4, "{p}: {a} {b}");
            assert!((0.0..=1.0).contains(&a));
        }
    }
}
