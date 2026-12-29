//! A track from a sound file: a WAV of any sample format, and on a Mac whatever its own `afconvert` reads (m4a, mp3).

use crate::track::{Fill, Track, Writer};
use hound::{SampleFormat, WavReader};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;

type Reader = WavReader<BufReader<File>>;

/// Whether the path's name is a WAV's, and no hidden file's (a copied folder may hold a Mac's `._A.wav`).
pub fn is(path: &Path) -> bool {
    let hidden = (path.file_name()).is_some_and(|name| name.to_string_lossy().starts_with('.'));
    let ending = path.extension();
    !hidden && ending.is_some_and(|ending| ending.eq_ignore_ascii_case("wav"))
}

/// The file's track, empty, and what fills it.
pub fn open(path: &Path) -> Result<(Arc<Track>, Fill), String> {
    let blame = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
    let reader = match is(path) {
        true => WavReader::open(path).map_err(|e| blame(&e))?,
        false => converted(path).map_err(|e| blame(&e))?,
    };
    let spec = reader.spec();
    if spec.channels > 2 {
        return Err(blame(&"it has more than two channels"));
    }
    let (track, writer) = Track::new(spec.sample_rate, reader.duration() as usize);
    let name = path.display().to_string();
    let fill = move || fill(reader, writer).map_err(|e| format!("{name}: {e}"));
    Ok((track, Box::new(fill)))
}

/// The file as the Mac's converter writes it. The file it writes is gone from the folder once it is open.
fn converted(path: &Path) -> Result<Reader, String> {
    let name = format!("ascmearc-scope-{}.wav", std::process::id());
    let to = std::env::temp_dir().join(name);
    let mut convert = std::process::Command::new("afconvert");
    let convert = convert
        .args(["-f", "WAVE", "-d", "LEF32"])
        .arg(path)
        .arg(&to);
    let made = convert
        .status()
        .map_err(|e| format!("only a Mac reads this: afconvert: {e}"))?;
    if !made.success() {
        return Err("afconvert does not read it".into());
    }
    let reader = WavReader::open(&to).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&to);
    reader
}

fn fill(reader: Reader, writer: Writer) -> Result<(), hound::Error> {
    let spec = reader.spec();
    let channels = spec.channels.into();
    match spec.sample_format {
        SampleFormat::Float => pour(reader.into_samples::<f32>(), channels, writer),
        SampleFormat::Int => {
            let full = (1_u64 << (spec.bits_per_sample - 1)) as f32;
            let samples = reader.into_samples::<i32>();
            pour(
                samples.map(|x| x.map(|x| x as f32 / full)),
                channels,
                writer,
            )
        }
    }
}

fn pour(
    mut samples: impl Iterator<Item = Result<f32, hound::Error>>,
    channels: usize,
    mut writer: Writer,
) -> Result<(), hound::Error> {
    while let Some(left) = samples.next() {
        let left = left?;
        let right = match channels {
            1 => left,
            _ => samples.next().unwrap_or(Ok(0.0))?,
        };
        writer.write(&[[left, right]]);
    }
    writer.finish();
    Ok(())
}
