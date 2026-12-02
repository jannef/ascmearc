//! Where the system says each of the default output's channels is (docs/design/audio.md §6.7):
//! the owner's rule is to believe the system's layout before the count's guess. cpal reports
//! only the count, so this asks the platform itself.
//!
//! - **macOS**: CoreAudio's preferred channel layout of the default output device (what Audio
//!   MIDI Setup's "Configure Speakers" sets), read with two property calls. These are the
//!   engine's one `unsafe` beside the Dock's icon (`host/dock.rs`): CoreAudio's property
//!   reads take raw pointers. The layout's bytes are read as 32-bit words by safe code
//!   ([`parse`]), which the tests check on every platform.
//! - **Windows** (the mix format's channel mask) and **Linux** (ALSA's channel maps): not asked
//!   yet; the count guesses there.

use crate::audio::layout::Speaker;

/// The layout's tag that says the descriptions follow.
const USE_DESCRIPTIONS: u32 = 0;
/// The layout's tag that says the bitmap says.
const USE_BITMAP: u32 = 1 << 16;
/// The tags of mono and stereo (`kAudioChannelLayoutTag_Mono`, `_Stereo`).
const TAG_MONO: u32 = (100 << 16) | 1;
const TAG_STEREO: u32 = (101 << 16) | 2;

/// A CoreAudio channel label as a speaker (`kAudioChannelLabel_*`, `CoreAudioBaseTypes.h`).
pub fn speaker(label: u32) -> Speaker {
    match label {
        // Left, and the headphones' left.
        1 | 301 => Speaker::Left,
        2 | 302 => Speaker::Right,
        // Center, Mono.
        3 | 42 => Speaker::Centre,
        // LFEScreen, LFE2, LFE3.
        4 | 37 | 62 => Speaker::Lfe,
        // Left surround; its direct, rear, side, and back forms.
        5 | 10 | 33 | 55 | 63 => Speaker::SurroundLeft,
        // And the right's.
        6 | 11 | 34 | 56 | 64 => Speaker::SurroundRight,
        // TopCenterSurround, the vertical heights, the top backs; the top front, middle, and
        // rear rows; the top surrounds.
        12..=18 | 46..=54 | 60 | 61 => Speaker::Top,
        // Unused, Unknown, UseCoordinates, Discrete, and Discrete_N: a numbered output.
        0 | 0xFFFF_FFFF | 100 | 400 => Speaker::Unknown,
        label if label >= 1 << 16 => Speaker::Unknown,
        _ => Speaker::Other,
    }
}

/// The speakers of an `AudioChannelLayout` read as 32-bit words: its tag, its bitmap, its
/// count of descriptions, and five words a description (the label, the flags, three
/// coordinates). `None`: a named tag of another layout, which this does not expand, or words
/// that are not a whole layout.
pub fn parse(words: &[u32]) -> Option<Vec<Speaker>> {
    let [tag, bitmap, count, descriptions @ ..] = words else {
        return None;
    };
    match *tag {
        USE_DESCRIPTIONS => {
            let count = *count as usize;
            if descriptions.len() < count.checked_mul(5)? {
                return None;
            }
            Some(
                (descriptions.as_chunks::<5>().0.iter().take(count))
                    .map(|description| speaker(description[0]))
                    .collect(),
            )
        }
        // Each bit set is a channel, in the bits' order: bit `k` is label `k + 1` up to the
        // top back right; a later bit is a position the table has no use for.
        USE_BITMAP => Some(
            (0..32)
                .filter(|bit| bitmap & (1 << bit) != 0)
                .map(|bit| {
                    if bit < 18 {
                        speaker(bit + 1)
                    } else {
                        Speaker::Other
                    }
                })
                .collect(),
        ),
        TAG_MONO => Some(vec![Speaker::Centre]),
        TAG_STEREO => Some(vec![Speaker::Left, Speaker::Right]),
        _ => None,
    }
}

/// The default output device's speakers, as CoreAudio has them; `None` where it does not say.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub fn of_default_output() -> Option<Vec<Speaker>> {
    use objc2_core_audio::{
        AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
        AudioObjectPropertyAddress, kAudioDevicePropertyPreferredChannelLayout,
        kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain,
        kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
    };
    use std::ptr::{NonNull, null};

    let system = kAudioObjectSystemObject as AudioObjectID;
    let default = AudioObjectPropertyAddress {
        mSelector: kAudioHardwarePropertyDefaultOutputDevice,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut device: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: every pointer is to a live local of the size given; no qualifier is passed.
    let status = unsafe {
        AudioObjectGetPropertyData(
            system,
            NonNull::from(&default),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut device).cast(),
        )
    };
    if status != 0 || device == 0 {
        return None;
    }
    let layout = AudioObjectPropertyAddress {
        mSelector: kAudioDevicePropertyPreferredChannelLayout,
        mScope: kAudioObjectPropertyScopeOutput,
        mElement: kAudioObjectPropertyElementMain,
    };
    let mut size = 0u32;
    // SAFETY: as above.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            device,
            NonNull::from(&layout),
            0,
            null(),
            NonNull::from(&mut size),
        )
    };
    // The header is three words; the layout is read into words, its own alignment.
    if status != 0 || size < 12 {
        return None;
    }
    let mut words = vec![0u32; (size as usize).div_ceil(4)];
    let mut size = (words.len() * 4) as u32;
    let out = NonNull::new(words.as_mut_ptr())?;
    // SAFETY: `out` is `size` bytes of `words`, which outlives the call.
    let status = unsafe {
        AudioObjectGetPropertyData(
            device,
            NonNull::from(&layout),
            0,
            null(),
            NonNull::from(&mut size),
            out.cast(),
        )
    };
    if status != 0 {
        return None;
    }
    words.truncate((size as usize) / 4);
    parse(&words)
}

/// Elsewhere the system is not asked yet: the count guesses.
#[cfg(not(target_os = "macos"))]
pub fn of_default_output() -> Option<Vec<Speaker>> {
    None
}
