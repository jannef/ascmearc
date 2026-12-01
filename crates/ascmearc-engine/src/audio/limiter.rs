//! The limiter: the last thing the mix passes (docs/design/audio.md §6.4). A look-ahead peak
//! limiter on what the device will be given (the layout's one, two, or three channels: the
//! mixer's `Limiter<3>`, a channel the layout leaves out being zero), every channel by one
//! gain, so a peak on one side or in the feed never moves the picture.
//!
//! **What it promises**, each held by a test (`limiter_tests.rs`):
//!
//! - no sample leaves it larger than the ceiling, whatever comes in, and none is ever a NaN or
//!   an infinity (one that comes in is taken as silence);
//! - a signal that never passes the ceiling comes out bit for bit as it went in, `lookahead`
//!   later;
//! - after an overload it lets go: within `release` and twice the look-ahead of the last
//!   sample over the ceiling it is passing samples bit for bit again;
//! - its gain never jumps: in a frame it moves at most one part in `L + 1` of the full scale,
//!   down or up.
//!
//! **How.** Frame `n` comes in; frame `n − L` goes out (`L` is the look-ahead in frames).
//!
//! 1. *The gain a frame needs*: 1 if its largest channel is within the ceiling, else
//!    `ceiling / peak`, rounded down.
//! 2. *The least of those over the last `L + 1` frames*: the frame going out and everything
//!    behind it that is already known. This steps down the moment a peak comes in, `L` frames
//!    before the peak goes out.
//! 3. *Release*: that least, but rising no faster than the full scale in `release`.
//! 4. *Attack*: the mean of step 3 over its last `L + 1` frames. A step down becomes a straight
//!    line that arrives exactly as the peak goes out. Every value under the mean is at most the
//!    gain the outgoing frame needs (each window of step 2 holds that frame), so the mean is too.
//!
//! The gains of steps 1 to 4 are whole numbers, parts of 2³⁰, and the mean's sum is exact:
//! nothing drifts, the gain comes back to exactly 1, and the same input is the same output to
//! the bit on every platform and in any cut into blocks. The one multiplication of a sample is
//! done in `f64` and rounded once.

/// A gain of 1 in the limiter's own whole numbers.
const ONE: u32 = 1 << 30;

/// The longest look-ahead a limiter is built for, in seconds: its memory is made for this.
pub const LOOKAHEAD_MAX: f32 = 0.01;

/// The limiter's numbers, in frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// The largest sample that comes out, linear: above 0, at most 1.
    pub ceiling: f32,
    /// Frames it looks ahead, which is how late the signal comes out.
    pub lookahead: u32,
    /// Frames it takes to let go of a full reduction.
    pub release: u32,
}

/// A look-ahead peak limiter over frames of `N` channels. Made once with all its memory;
/// changing its numbers allocates nothing.
#[derive(Clone, Debug)]
pub struct Limiter<const N: usize> {
    ceiling: f32,
    /// `L`.
    look: usize,
    release: u32,
    /// What the released gain may rise by in a frame: the full scale over `release`.
    rise: u32,
    /// Whether it has numbers yet.
    started: bool,
    /// The frames waiting to go out: a ring of `look + 1`.
    delay: Box<[[f32; N]]>,
    /// Where the next frame is written in `delay` and `window`.
    head: usize,
    /// Step 2: the frames that may yet be the least of the window, oldest first, each with its
    /// number; the gains rise along it, so the first is the least. A ring of `look + 1`.
    least: Box<[(u64, u32)]>,
    least_first: usize,
    least_count: usize,
    /// Step 3.
    released: u32,
    /// Step 4: the last `look + 1` released gains, and their sum.
    window: Box<[u32]>,
    sum: u64,
    /// The number of the frame coming in.
    frame: u64,
}

impl<const N: usize> Limiter<N> {
    /// A limiter for a device at `rate` Hz with `limits`, and room for any look-ahead up to
    /// [`LOOKAHEAD_MAX`].
    pub fn new(rate: u32, limits: Limits) -> Limiter<N> {
        let room = (f64::from(LOOKAHEAD_MAX) * f64::from(rate)).ceil() as usize + 1;
        let mut limiter = Limiter {
            ceiling: 1.0,
            look: 0,
            release: 1,
            rise: ONE,
            started: false,
            delay: vec![[0.0; N]; room].into_boxed_slice(),
            head: 0,
            least: vec![(0, ONE); room].into_boxed_slice(),
            least_first: 0,
            least_count: 0,
            released: ONE,
            window: vec![ONE; room].into_boxed_slice(),
            sum: 0,
            frame: 0,
        };
        limiter.set(limits);
        limiter
    }

    /// The numbers it runs with: what was asked, held to what it can do (a ceiling in
    /// `(0, 1]`, a look-ahead it has room for).
    pub fn limits(&self) -> Limits {
        Limits {
            ceiling: self.ceiling,
            lookahead: self.look as u32,
            release: self.release,
        }
    }

    /// Gives it new numbers. If they differ from the ones it has it starts again from
    /// silence: the frames it was holding (a look-ahead's worth) are not played, since they
    /// were measured against the old ceiling.
    pub fn set(&mut self, limits: Limits) {
        let ceiling = if limits.ceiling > 0.0 && limits.ceiling <= 1.0 {
            limits.ceiling
        } else {
            1.0
        };
        let look = (limits.lookahead as usize).min(self.delay.len() - 1);
        let release = limits.release.clamp(1, ONE);
        let same = (ceiling, look, release) == (self.ceiling, self.look, self.release);
        if self.started && same {
            return;
        }
        self.started = true;
        self.ceiling = ceiling;
        self.look = look;
        self.release = release;
        self.rise = ONE.div_ceil(release);
        self.delay.fill([0.0; N]);
        self.window.fill(ONE);
        self.head = 0;
        self.least_first = 0;
        self.least_count = 0;
        self.released = ONE;
        self.sum = self.full();
        self.frame = 0;
    }

    /// The sum of the window when no gain in it is reduced.
    fn full(&self) -> u64 {
        (self.look as u64 + 1) * u64::from(ONE)
    }

    /// The gain it is applying now: 1 when it is passing the signal as it is.
    pub fn gain(&self) -> f64 {
        self.sum as f64 / self.full() as f64
    }

    /// Takes one frame in and gives the frame from `lookahead` frames ago, limited.
    pub fn frame(&mut self, frame: [f32; N]) -> [f32; N] {
        let size = self.look + 1;
        // A sample that is no number is silence: nothing after this line can make one.
        let frame = frame.map(|sample| if sample.is_finite() { sample } else { 0.0 });

        // 1. The gain this frame needs, rounded down.
        let peak = frame
            .iter()
            .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
        let need = if peak <= self.ceiling {
            ONE
        } else {
            (f64::from(self.ceiling) / f64::from(peak) * f64::from(ONE)) as u32
        };

        // 2. The least over the last `size` frames: a frame behind one that needs no more gain
        // than it can never be the least again.
        // The oldest leaves the window first, which is what makes room for the new one.
        if self.least_count > 0 && self.least[self.least_first].0 + (self.look as u64) < self.frame
        {
            self.least_first = (self.least_first + 1) % size;
            self.least_count -= 1;
        }
        while self.least_count > 0 {
            let last = (self.least_first + self.least_count - 1) % size;
            if self.least[last].1 < need {
                break;
            }
            self.least_count -= 1;
        }
        self.least[(self.least_first + self.least_count) % size] = (self.frame, need);
        self.least_count += 1;
        let least = self.least[self.least_first].1;

        // 3. Let go slowly.
        self.released = least.min(self.released.saturating_add(self.rise));

        // 4. The mean of the last `size` of those: an exact sum of whole numbers.
        self.sum = self.sum + u64::from(self.released) - u64::from(self.window[self.head]);
        self.window[self.head] = self.released;

        // The frame from `look` frames ago is the one after the head in the ring.
        self.delay[self.head] = frame;
        self.head = (self.head + 1) % size;
        let out = self.delay[self.head];
        self.frame += 1;

        let full = self.full();
        if self.sum == full {
            return out;
        }
        let gain = self.sum as f64 / full as f64;
        // The last line (§6.4): by construction it never acts, and a test holds that.
        out.map(|sample| ((f64::from(sample) * gain) as f32).clamp(-1.0, 1.0))
    }
}
