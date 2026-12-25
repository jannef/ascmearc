// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// SPDX-License-Identifier: MIT OR Apache-2.0
// See LICENSE-MIT, LICENSE-APACHE, and NOTICE in this crate's directory.
//! A tune in two voices, from ABC text to a WAV file.
//!
//! ```text
//! cargo run -p ascmearc-music --example wav -- tune.wav
//! ```
//!
//! The melody is a square wave and the bass a sine, each a patch: a sound with a root key that
//! the player transposes for each note. The piece is packed, timed, and played to its end by
//! [`render`], then written as 16-bit stereo PCM with nothing but `std`.

use std::error::Error;
use std::path::Path;

use ascmearc_music::{Playback, PlaybackLimits, Quality, pack, render};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_synth::{Layer, Move, Sound, Wave};

/// The tune: a melody over a bass, three beats a bar.
const TUNE: &str = "X:1
T:Two voices
M:3/4
L:1/8
Q:1/4=100
K:G
V:1
V:2 clef=bass
[V:1] G2 B2 d2 | g4 f2 | e2 c2 A2 | B2 A2 G2 | d3 c B2 | A6 |]
[V:2] G,6 | E,6 | C,6 | G,,6 | B,,6 | D,6 |]
";

/// The rate the file is written at.
const RATE: u32 = 48_000;

/// A patch named `id`: one layer of `wave` at A4 (key 69), with a short attack and `decay`
/// seconds to silence after each note.
fn patch(id: &str, wave: Wave, decay: f64) -> Sound {
    let mut layer = Layer::new(wave);
    layer.freq = Some(Move::fixed(440.0));
    layer.attack = 0.005;
    layer.decay = decay;
    let mut sound = Sound::new(id, vec![layer]);
    sound.root = Some(69);
    sound
}

/// The tune rendered at [`RATE`]: stereo frames, interleaved, from its first note to its last
/// tail.
fn tune() -> Result<Vec<f32>, Box<dyn Error>> {
    let performance = Performance::default().voice("1").voice("2");
    let compiled = compile_piece(
        &Sources::code(TUNE),
        &performance,
        &Defaults::standard(),
        &Limits::DEFAULT,
    )?;
    let patches = [
        patch("lead", Wave::Pulse, 0.15),
        patch("bass", Wave::Sine, 0.3),
    ];
    let playback = Playback::default().voice("1", "lead").voice("2", "bass");
    let packed = pack(
        &compiled.score,
        &playback,
        &patches,
        &PlaybackLimits::DEFAULT,
    )?;
    // At most a minute: the tune ends well before, and `render` stops at its end.
    Ok(render(
        &packed,
        (RATE, Quality::Auto),
        &[],
        60 * u64::from(RATE),
    )?)
}

/// Interleaved stereo `samples` at `rate` as a WAV file's bytes: 16-bit PCM.
fn wav(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = u32::try_from(2 * samples.len()).expect("under 4 GiB");
    let mut out = Vec::with_capacity(44 + 2 * samples.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16_u32.to_le_bytes()); // the format chunk's size
    out.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2_u16.to_le_bytes()); // channels
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes()); // bytes a second
    out.extend_from_slice(&4_u16.to_le_bytes()); // bytes a frame
    out.extend_from_slice(&16_u16.to_le_bytes()); // bits a sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for &sample in samples {
        let pcm = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        out.extend_from_slice(&pcm.to_le_bytes());
    }
    out
}

/// The tune written to `path`; its length in frames.
fn write(path: &Path) -> Result<usize, Box<dyn Error>> {
    let samples = tune()?;
    std::fs::write(path, wav(&samples, RATE))?;
    Ok(samples.len() / 2)
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "tune.wav".into());
    let frames = write(Path::new(&path))?;
    println!("wrote {path}: {frames} frames at {RATE} Hz");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example runs under `cargo test`: the file is written, and holds the whole tune.
    #[test]
    fn writes_the_tune() {
        let path =
            std::env::temp_dir().join(format!("ascmearc-music-wav-{}.wav", std::process::id()));
        let frames = write(&path).expect("the tune is written");
        let bytes = std::fs::read(&path).expect("the file reads");
        std::fs::remove_file(&path).expect("the file goes");
        assert!(bytes.starts_with(b"RIFF") && &bytes[8..16] == b"WAVEfmt ");
        assert_eq!(bytes.len(), 44 + 4 * frames);
        // Six bars of three beats at 100 a minute (10.8 s), then the bass's tail.
        let rate = RATE as usize;
        assert!(
            (54 * rate / 5..23 * rate / 2).contains(&frames),
            "{frames} frames"
        );
    }
}
