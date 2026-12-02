//! A gain that moves in a straight line to where it is sent, a sample at a time.
//!
//! Every level the mixer changes while sound runs is one of these (a bus, the master, the focus
//! fade, a voice giving way, a change of speakers), so no level ever jumps. A ramp is
//! counted in frames: a time in seconds becomes frames at the device's rate where the ramp is
//! aimed ([`frames`]), so the same seconds are the same ramp at every rate and with every
//! block size.

/// A linear ramp. Its value is a closed formula of the frames left, not a running sum: it
/// moves one way only, lands on its target exactly, and stays there to the bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    target: f32,
    /// What the value moves by each frame.
    step: f32,
    /// Frames until it is at the target.
    left: u32,
}

impl Ramp {
    /// A ramp at rest at `value`.
    pub const fn at(value: f32) -> Ramp {
        Ramp {
            target: value,
            step: 0.0,
            left: 0,
        }
    }

    /// The value now.
    pub fn value(&self) -> f32 {
        self.target - self.step * self.left as f32
    }

    /// Where it is going.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Frames until it arrives.
    pub fn left(&self) -> u32 {
        self.left
    }

    /// Whether it has arrived.
    pub fn steady(&self) -> bool {
        self.left == 0
    }

    /// Sends it from where it is to `target`, to arrive after `frames` frames ([`Ramp::advance`]
    /// calls); with none it is there at once. A target that is not finite is not taken.
    pub fn aim(&mut self, target: f32, frames: u32) {
        if !target.is_finite() {
            return;
        }
        let now = self.value();
        if frames == 0 || now == target {
            *self = Ramp::at(target);
            return;
        }
        *self = Ramp {
            target,
            step: (target - now) / frames as f32,
            left: frames,
        };
    }

    /// Moves one frame on and gives the value there.
    pub fn advance(&mut self) -> f32 {
        self.left = self.left.saturating_sub(1);
        self.value()
    }

    /// Moves `frames` frames on.
    pub fn skip(&mut self, frames: u32) {
        self.left = self.left.saturating_sub(frames);
    }
}

/// `seconds` at `rate` Hz in whole frames, the nearest: a time of the mix file as the mixer
/// counts it. A time that is no number, or under zero, is no time.
pub fn frames(seconds: f32, rate: u32) -> u32 {
    let frames = f64::from(seconds) * f64::from(rate);
    if frames.is_finite() && frames > 0.0 {
        // Past `u32`'s end the cast stops there.
        (frames + 0.5) as u32
    } else {
        0
    }
}
