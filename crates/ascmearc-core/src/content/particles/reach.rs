//! A kind's reach (docs/design/particles.md §9.7): the farthest a particle's middle can be from
//! its home cell, on either axis, at any moment of its longest life. A kind placed on a `field`
//! must stay within the mask's margin, or a particle whose home cell is outside the field's
//! rectangle could be inside the view and would pop in at its edge.
//!
//! Computed from the kind's extremes, never by sampling: on each axis the start is within
//! `offset ± area` and the velocity within `velocity ± velocity_jitter`, and the place is taken at
//! birth, at the end of the longest life, and where the speed on that axis is zero (a drop
//! thrown up turns there). This is load-time checking of presentation data: no rule of the game
//! reads it.

use super::kind::ParticleKind;

/// How many cell widths a cell height may be: `ring`, `radial`, and `orbit` are measured on
/// screen in cell heights, the loader does not know the font, and no monospace cell is narrower
/// than this.
const HEIGHT_IN_WIDTHS: f32 = 2.5;

/// How far a particle thrown at `v` has moved after `age` seconds under `gravity` and `drag`.
fn moved(v: f32, gravity: f32, drag: f32, age: f32) -> f32 {
    if drag > 0.0 {
        let fall = gravity / drag;
        (v - fall) * (1.0 - (-drag * age).exp()) / drag + fall * age
    } else {
        v * age + 0.5 * gravity * age * age
    }
}

/// The age at which a particle thrown at `v` stands still on its axis, if it does within `life`.
fn turn(v: f32, gravity: f32, drag: f32, life: f32) -> Option<f32> {
    if gravity == 0.0 {
        return None;
    }
    let age = if drag > 0.0 {
        let q = 1.0 - v * drag / gravity;
        if q <= 0.0 {
            return None;
        }
        q.ln() / drag
    } else {
        -v / gravity
    };
    (age > 0.0 && age < life).then_some(age)
}

/// The reach of one kind by itself, `[x, y]` in cells.
pub(super) fn of_kind(k: &ParticleKind) -> [f32; 2] {
    let life = k.life[1];
    let radial = k.radial[0].abs().max(k.radial[1].abs());
    // A ring and a radial count on both axes at their greatest.
    let round = k.ring.map_or(0.0, |ring| ring[1]) + radial * life;
    let area = match (k.ring, k.orbit != 0.0) {
        (Some(_), _) => [0.0, 0.0],
        // An orbit can turn a corner of the box onto either axis.
        (None, true) => [
            k.area[0].hypot(k.area[1] * HEIGHT_IN_WIDTHS),
            k.area[0].hypot(k.area[1]),
        ],
        (None, false) => k.area,
    };
    let axis = |i: usize, gravity: f32, round: f32| {
        let (mut least, mut most) = (0.0f32, 0.0f32);
        for v in [
            k.velocity[i] - k.velocity_jitter[i],
            k.velocity[i] + k.velocity_jitter[i],
        ] {
            let ages = [Some(life), turn(v, gravity, k.drag, life)];
            for age in ages.into_iter().flatten() {
                let at = moved(v, gravity, k.drag, age);
                (least, most) = (least.min(at), most.max(at));
            }
        }
        let (least, most) = (k.offset[i] - area[i] + least, k.offset[i] + area[i] + most);
        least.abs().max(most.abs()) + k.wander[i] + round
    };
    [
        axis(0, 0.0, round * HEIGHT_IN_WIDTHS),
        axis(1, k.gravity, round),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::particles::kind::{AlphaPoint, GlyphPick, Lean};
    use crate::content::particles::mask::MaskSet;

    fn still() -> ParticleKind {
        ParticleKind {
            id: "k".into(),
            rate: 1.0,
            jitter: 1.0,
            count: 0,
            stagger: 0.0,
            life: [1.0, 1.0],
            offset: [0.0; 2],
            area: [0.0; 2],
            ring: None,
            follow: true,
            velocity: [0.0; 2],
            velocity_jitter: [0.0; 2],
            radial: [0.0; 2],
            gravity: 0.0,
            drag: 0.0,
            wander: [0.0; 2],
            wander_rate: 0.35,
            orbit: 0.0,
            glyphs: "·".into(),
            pick: GlyphPick::Random,
            colors: Vec::new(),
            shade: 0.0,
            alpha: [AlphaPoint { t: 0.0, a: 1.0 }; 4],
            scale: [1.0; 2],
            lean: Lean::None,
            glow: 0.0,
            lit: true,
            over: MaskSet::SEEN,
            clip: false,
            layer: None,
            then: None,
        }
    }

    fn near(got: [f32; 2], want: [f32; 2]) {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(
            close(got[0], want[0]) && close(got[1], want[1]),
            "{got:?}, not {want:?}"
        );
    }

    #[test]
    fn rain_reaches_what_the_design_says() {
        // Light rain's drop: born up to 2.74 cells above its cell and 1.06 to its side.
        let drop = ParticleKind {
            life: [0.098, 0.14],
            velocity: [-4.0, 16.0],
            velocity_jitter: [0.3, 1.5],
            offset: [0.56, -2.24],
            area: [0.5, 0.5],
            ..still()
        };
        near(of_kind(&drop), [1.06, 2.74]);
        // Heavy rain's: 3.02 and 1.13.
        let heavy = ParticleKind {
            velocity: [-4.5, 18.0],
            velocity_jitter: [0.4, 1.5],
            offset: [0.63, -2.52],
            ..drop
        };
        near(of_kind(&heavy), [1.13, 3.02]);
    }

    #[test]
    fn the_start_the_end_and_the_turn_all_count() {
        near(of_kind(&still()), [0.0, 0.0]);
        // The end of the longest life, at the fastest velocity, from the far side of the box.
        let flying = ParticleKind {
            life: [0.5, 2.0],
            velocity: [1.0, 0.0],
            velocity_jitter: [0.5, 0.0],
            area: [0.25, 0.0],
            wander: [0.1, 0.3],
            ..still()
        };
        near(of_kind(&flying), [0.25 + 1.5 * 2.0 + 0.1, 0.3]);
        // Thrown up at 4 under a gravity of 8: it turns half a second in, a cell up, and is back
        // where it began at the end of its life: the turn is its reach.
        let thrown = ParticleKind {
            velocity: [0.0, -4.0],
            gravity: 8.0,
            ..still()
        };
        near(of_kind(&thrown), [0.0, 1.0]);
        // Drag slows it: v/k × (1 − e^(−k a)).
        let dragged = ParticleKind {
            velocity: [2.0, 0.0],
            drag: 2.0,
            ..still()
        };
        near(of_kind(&dragged), [1.0 - (-2.0f32).exp(), 0.0]);
        // With drag and gravity it turns at ln(1 − v k / g) / k.
        let both = ParticleKind {
            life: [3.0, 3.0],
            velocity: [0.0, -4.0],
            gravity: 8.0,
            drag: 2.0,
            ..still()
        };
        let age = 2.0f32.ln() / 2.0;
        let top = (-4.0 - 4.0) * (1.0 - (-2.0 * age).exp()) / 2.0 + 4.0 * age;
        let end = moved(-4.0, 8.0, 2.0, 3.0);
        near(of_kind(&both), [0.0, top.abs().max(end.abs())]);
        assert!(
            top < 0.0 && end > top.abs(),
            "up to the turn, then down past the start"
        );
    }

    #[test]
    fn a_ring_a_radial_and_an_orbit_count_on_both_axes() {
        // The ring's greatest distance and the radial's whole run, 2.5 times that across.
        let ring = ParticleKind {
            life: [0.15, 0.2],
            ring: Some([0.8, 1.0]),
            radial: [-5.0, 2.0],
            offset: [0.5, 0.0],
            ..still()
        };
        near(of_kind(&ring), [0.5 + 2.5 * 2.0, 2.0]);
        // An orbit cannot carry a ring past that.
        let turning = ParticleKind { orbit: 2.0, ..ring };
        near(of_kind(&turning), [0.5 + 2.5 * 2.0, 2.0]);
        // With an area it turns a corner of the box onto either axis.
        let boxed = ParticleKind {
            area: [0.3, 0.4],
            orbit: 1.0,
            ..still()
        };
        near(of_kind(&boxed), [0.3f32.hypot(1.0), 0.5]);
    }
}
