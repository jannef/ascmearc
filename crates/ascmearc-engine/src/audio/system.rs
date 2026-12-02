//! What the set-up thread needs of a platform's audio (docs/design/audio.md §6.5): the
//! system's default output and its default configuration, and a stream opened on it that calls
//! the [`Callback`] from the system's audio thread. The desktop's is cpal's
//! (`audio/device/`); the tests' is a fake device that pulls blocks when told.
//!
//! The set-up thread is the only caller, and owns the open stream: dropping it closes the
//! device and drops the callback's state (whose `Drop` hands everything it holds back by the
//! garbage ring).

use super::callback::Callback;
use super::layout::{Layout, Speaker};
use super::mix::RATES;

/// What the system says its default output is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Default {
    /// The device's name: a changed name is another device.
    pub name: String,
    /// Its default configuration, where the system can say it without opening the device
    /// (ALSA cannot: there the name alone is compared, and the sound server follows a changed
    /// default under the stream by itself).
    pub config: Option<Config>,
}

/// A configuration of a device: what a stream is opened with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Frames a second.
    pub rate: u32,
    /// Channels a frame.
    pub channels: u16,
    /// Where each channel's speaker is, in the channels' order, if the system says.
    pub positions: Option<Vec<Speaker>>,
}

impl Config {
    /// The device's own layout: what the system says its channels are, else the count's guess
    /// (docs/design/audio.md §6.7).
    pub fn layout(&self) -> Layout {
        match &self.positions {
            Some(positions) if positions.len() == usize::from(self.channels) => {
                Layout::from_positions(positions)
            }
            _ => Layout::guess(usize::from(self.channels)),
        }
    }

    /// The same device's rate and channels: what a reopening compares (the positions follow
    /// from the device).
    pub fn same_shape(&self, other: &Config) -> bool {
        self.rate == other.rate && self.channels == other.channels
    }
}

/// Where a stream's error is told: the set-up thread's channel. Called from whatever thread
/// the system reports on; it never blocks.
pub type OnError = Box<dyn FnMut() + Send>;

/// A platform's audio, as the set-up thread uses it.
pub trait System: Send + 'static {
    /// The open stream: dropping it closes the device.
    type Stream;

    /// The system's default output now, and its default configuration unless `open` (a
    /// stream of ours is open) and asking would disturb it. `None`: there is no output device.
    fn default_output(&mut self, open: bool) -> Option<Default>;

    /// The configuration a stream on the default output is to be opened with: its default
    /// one, or if that one's rate is outside [`RATES`], the listed one nearest inside
    /// ([`nearest`]). `Err`: no device, or none with a rate the mixer takes; a line for the log.
    fn config(&mut self) -> Result<(String, Config), String>;

    /// Opens a stream on the default output with `config` and starts it: the system's audio
    /// thread calls `callback` for every block from now on. A stream's error calls `error`.
    fn open(
        &mut self,
        config: &Config,
        callback: Callback,
        error: OnError,
    ) -> Result<Self::Stream, String>;
}

/// One range of configurations a device lists: a channel count and the rates from `min` to
/// `max`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed {
    pub channels: u16,
    pub min: u32,
    pub max: u32,
}

/// The configuration to open for a device whose default is `rate` and `channels`, given what
/// it lists: the default itself if [`RATES`] holds its rate; else, among the listed ranges,
/// the rate inside [`RATES`] nearest the default's (the default's channel count first, then
/// the most channels). `None`: nothing listed is inside.
pub fn nearest(rate: u32, channels: u16, listed: &[Listed]) -> Option<(u32, u16)> {
    let (low, high) = RATES;
    if (low..=high).contains(&rate) {
        return Some((rate, channels));
    }
    listed
        .iter()
        .filter(|range| range.max >= low && range.min <= high && range.channels > 0)
        .map(|range| {
            let inside = rate.clamp(range.min.max(low), range.max.min(high));
            (inside, range.channels)
        })
        .min_by_key(|&(inside, count)| (inside.abs_diff(rate), count != channels, u16::MAX - count))
}

/// The stream's block, about 5 ms (§6.5): the power of two nearest to the rate's 5 ms, where
/// the backend lets one be chosen (256 frames at 48 000 Hz, 4096 at 768 000).
pub fn block_frames(rate: u32) -> u32 {
    // 5 ms is a two-hundredth of a second; in whole frames, then to the nearer power of two
    // (by the frames times 200, to compare without rounding).
    let want = u64::from(rate.max(200));
    let below = 1u64 << (63 - (want / 200).leading_zeros());
    let above = below * 2;
    let chosen = if want - below * 200 <= above * 200 - want {
        below
    } else {
        above
    };
    chosen as u32
}
