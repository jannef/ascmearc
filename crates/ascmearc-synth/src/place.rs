//! A stream placed in the world: a stereo signal's **balance**, its **level**, and its **muffle**, all moving
//! smoothly when they are changed. What a sound effect gets from its play's pan and its muffled
//! rendering (`voice.rs`'s `Voice::muffled`), a stream that plays on gets here, live.
//!
//! - **The balance** is a layer's pan law (`voice::pan_gains`): constant power, exactly 1 in
//!   both ears in the middle; the left channel times the left gain and the right times the
//!   right, as the player places a note of two lanes. A changed pan moves its gains in a straight
//!   line per sample, over [`GLIDE`] seconds for a full swing. The level is one more gain on both ears, and moves so too.
//! - **The muffle** is the muffled voice's low-pass: two poles at the corner with no peak, a
//!   state for each ear. A changed corner moves an eighth of an octave every millisecond (a
//!   block of `rate / 1000` frames, its coefficients made at the block's start), so a door
//!   that opens lifts the muffle over a few tens of milliseconds and nothing clicks; the state
//!   variable filter stays well-behaved while its corner moves. No muffle is the corner at the
//!   filter's top (`filter::TOP` of the rate), where it is let go once it gets there.
//! - **Neutral** (the middle, no muffle, nothing moving) touches no sample: a stream never
//!   placed is the same bits as before.
//!
//! It allocates nothing, and its arithmetic is the crate's: `libm` for the tangent and the
//! pan's cosine and sine, made when a number changes and once a block while the corner moves.

use core::f64::consts::FRAC_1_SQRT_2;

use crate::filter::{Coeffs, Svf, TOP, flush};
use crate::voice::pan_gains;

/// Seconds a full swing of the balance (one side to the other) takes.
pub const GLIDE: f64 = 0.05;

/// The corner moves by this ratio a block: an eighth of an octave, `2^(1/8)`.
const STEP: f64 = 1.090_507_732_665_257_7;

/// A stereo signal's balance and muffle: see the module's documentation.
#[derive(Clone, Copy, Debug)]
pub struct Placer {
    rate: f64,
    /// Frames in a block of the corner's movement: a millisecond's, at least 1.
    block: usize,
    /// Frames left in the current block.
    left_in_block: usize,
    /// The balance's gains, and the level's.
    sides: [f64; 2],
    level: f64,
    /// The ears' gains now, and where they are going.
    gains: [f64; 2],
    target: [f64; 2],
    /// How far a gain moves a frame.
    slope: f64,
    /// Whether it has placed a frame: before the first, a balance and a level are taken at once.
    begun: bool,
    /// The corner now, in Hz, if the filter is on; and the corner asked for, if any.
    corner: Option<f64>,
    wanted: Option<f64>,
    coeffs: Coeffs,
    ears: [Svf; 2],
}

impl Placer {
    /// In the middle and unmuffled, at `rate` Hz.
    pub fn new(rate: u32) -> Placer {
        let rate = f64::from(rate.max(1));
        let block = ((rate / 1000.0) as usize).max(1);
        Placer {
            rate,
            block,
            left_in_block: 0,
            sides: [1.0; 2],
            level: 1.0,
            gains: [1.0; 2],
            target: [1.0; 2],
            slope: 1.0 / (GLIDE * rate).max(1.0),
            begun: false,
            corner: None,
            wanted: None,
            coeffs: Coeffs::new(rate * TOP, FRAC_1_SQRT_2, rate),
            ears: [Svf::default(); 2],
        }
    }

    /// Back in the middle, at its full level and unmuffled, at once, the filter at rest.
    pub fn reset(&mut self) {
        *self = Placer::new(self.rate as u32);
    }

    /// The balance: −1 left, 1 right, 0 the middle; held to that range, and a number that is
    /// not finite is the middle.
    pub fn pan(&mut self, pan: f64) {
        let pan = if pan.is_finite() {
            pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let (l, r) = pan_gains(pan);
        // A side is exact silence in the other ear (`cos` of a quarter turn is not quite 0).
        self.sides = if pan <= -1.0 {
            [l, 0.0]
        } else if pan >= 1.0 {
            [0.0, r]
        } else {
            [l, r]
        };
        self.aim();
    }

    /// The level, a gain from 0 to 1; held to that range, and a number that is not finite is 1.
    pub fn level(&mut self, level: f64) {
        self.level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.aim();
    }

    /// The gains that the balance and the level ask for: gone to, or there at once if nothing sounds yet.
    fn aim(&mut self) {
        self.target = self.sides.map(|side| side * self.level);
        if !self.begun {
            self.gains = self.target;
        }
    }

    /// The muffle's corner in Hz, held to the synthesiser's range for a muffle
    /// (`check::range::MUFFLE`); 0 (or below, or a number that is not finite) is no muffle.
    pub fn muffle(&mut self, corner: f64) {
        self.wanted = (corner.is_finite() && corner > 0.0).then(|| {
            let range = crate::check::range::MUFFLE;
            corner.clamp(range.min, range.max).min(self.top())
        });
        if self.wanted.is_some() && self.corner.is_none() {
            // The filter comes on at its top, transparent below it, and moves down from there.
            self.corner = Some(self.top());
            self.coeffs = Coeffs::new(self.top(), FRAC_1_SQRT_2, self.rate);
            self.ears = [Svf::default(); 2];
            self.left_in_block = 0;
        }
    }

    /// Whether it touches no sample: in the middle, unmuffled, and nothing moving.
    pub fn neutral(&self) -> bool {
        self.corner.is_none() && self.gains == [1.0; 2] && self.target == [1.0; 2]
    }

    /// The filter's top: where no muffle is.
    fn top(&self) -> f64 {
        self.rate * TOP
    }

    /// Places `out`, stereo and interleaved, in place.
    ///
    /// # Panics
    ///
    /// If `out`'s length is odd.
    pub fn process(&mut self, out: &mut [f32]) {
        self.process_frames(out, 2);
    }

    /// Places the front of `out`, interleaved frames of `width` samples (2, or 4 with a hall's
    /// rears after the front's left and right), in place: each frame's first two samples. The
    /// rears, a room's diffuse answer, are left as they are.
    ///
    /// # Panics
    ///
    /// If `width` is below 2, or `out`'s length is not a whole number of frames.
    pub fn process_frames(&mut self, out: &mut [f32], width: usize) {
        assert!(width >= 2, "a front of two channels");
        assert!(out.len().is_multiple_of(width), "whole frames, interleaved");
        self.begun |= !out.is_empty();
        if self.neutral() {
            return;
        }
        for frame in out.chunks_exact_mut(width) {
            if self.corner.is_some() {
                if self.left_in_block == 0 {
                    self.move_corner();
                    self.left_in_block = self.block;
                }
                self.left_in_block -= 1;
            }
            for ear in 0..2 {
                let gain = &mut self.gains[ear];
                let to = self.target[ear];
                if *gain != to {
                    *gain = if (to - *gain).abs() <= self.slope {
                        to
                    } else if to > *gain {
                        *gain + self.slope
                    } else {
                        *gain - self.slope
                    };
                }
                let mut x = f64::from(frame[ear]);
                if self.corner.is_some() {
                    x = self.ears[ear].tick(&self.coeffs, x).0;
                }
                // A filter's or a fade's dying tail is never left subnormal.
                frame[ear] = flush(x * *gain) as f32;
            }
        }
    }

    /// The corner a block's step toward what was asked for, and its coefficients; with no
    /// muffle asked for, at the top the filter is let go.
    fn move_corner(&mut self) {
        let Some(corner) = self.corner else {
            return;
        };
        let to = self.wanted.unwrap_or(self.top());
        let next = if corner < to {
            (corner * STEP).min(to)
        } else if corner > to {
            (corner / STEP).max(to)
        } else {
            corner
        };
        if self.wanted.is_none() && next >= self.top() {
            self.corner = None;
            self.ears = [Svf::default(); 2];
            return;
        }
        if next != corner {
            self.coeffs = Coeffs::new(next, FRAC_1_SQRT_2, self.rate);
        }
        self.corner = Some(next);
    }
}
