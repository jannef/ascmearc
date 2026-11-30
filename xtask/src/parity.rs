//! `cargo xtask parity [--canary] [NAME...]`: the engine's renderer against the Bevy host's, on
//! the very frames the client gave (#2227; `docs/dev/client.md`, "The parity tool").
//!
//! For every golden entry (`tests/golden/manifest/`; or only the ones named), the game captures
//! it as `cargo xtask golden --local` does, in a build that also records every frame its host
//! is given (the game's `record-frames` feature). The engine's renderer then draws that
//! recording with no window (`ascmearc-engine`'s `render-frames` example), and the two pictures
//! are compared: the largest and the mean difference per colour channel, and the share of
//! pixels further apart than the entry's golden tolerance.
//!
//! With `--canary` the second picture is not of a recording: `ascmearc-canary` captures the
//! entry itself, with the same flags (`NAME.canary.png`), so the whole of it is compared with
//! the whole of the game: its start, its host with no window, and the renderer. The canary is
//! never run here without `--capture`, which is what keeps it from opening a window.
//!
//! It is a report, not a check: it fails only when a picture could not be made. Both pictures
//! are of the same machine's GPU, so unlike the goldens it means the same on any platform. The
//! pictures stay in `target/xtask/parity/` (`NAME.bevy.png`, `NAME.engine.png`, and
//! `NAME.diff.png`: the pixels over the tolerance in red).

use crate::golden::{self, Defaults, Entry};
use crate::{Build, target_dir, workspace_root};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

/// How two pictures of the same size differ.
#[derive(Debug, PartialEq)]
struct Difference {
    /// The largest difference of each channel (red, green, blue), 0 to 255.
    max: [u8; 3],
    /// The mean absolute difference of each channel.
    mean: [f64; 3],
    /// The share of pixels with a channel further apart than the tolerance, 0 to 1.
    over: f64,
}

/// Compares two pictures; the second value marks the pixels over `tolerance` in red on a
/// dimmed copy of `a`.
fn difference(
    a: &image::RgbImage,
    b: &image::RgbImage,
    tolerance: u8,
) -> (Difference, image::RgbImage) {
    let mut max = [0u8; 3];
    let mut sum = [0u64; 3];
    let mut over = 0u64;
    let mut marked = image::RgbImage::new(a.width(), a.height());
    for ((x, y, p), q) in a.enumerate_pixels().zip(b.pixels()) {
        let delta = [0, 1, 2].map(|i| p[i].abs_diff(q[i]));
        for i in 0..3 {
            max[i] = max[i].max(delta[i]);
            sum[i] += u64::from(delta[i]);
        }
        let far = delta.iter().any(|d| *d > tolerance);
        over += u64::from(far);
        let mark = if far { [255, 0, 0] } else { p.0.map(|c| c / 3) };
        marked.put_pixel(x, y, image::Rgb(mark));
    }
    let pixels = (u64::from(a.width()) * u64::from(a.height())).max(1) as f64;
    let difference = Difference {
        max,
        mean: sum.map(|s| s as f64 / pixels),
        over: over as f64 / pixels,
    };
    (difference, marked)
}

/// Draws a recording with the engine's renderer into `out`.
fn render(size: &str, frames: &Path, out: &Path) -> Result<(), String> {
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args(["run", "--quiet", "--package", "ascmearc-engine"])
        .args(["--features", "record,renderer"])
        .args(["--example", "render-frames", "--", size])
        .args([frames, out])
        .status()
        .map_err(|e| format!("failed to run cargo: {e}"))?;
    if status.success() && out.exists() {
        Ok(())
    } else {
        Err(format!("the engine's renderer exited with {status}"))
    }
}

/// One entry: both pictures, their difference, and the line of the report. The second
/// picture is the engine's renderer's of the game's recorded frames, or with `canary` the
/// canary's own capture of the entry.
fn compare(
    entry: &Entry,
    defaults: &Defaults,
    content: &Arc<ascmearc_core::content::Content>,
    out_dir: &Path,
    canary: bool,
) -> Result<String, String> {
    let name = &entry.name;
    let golden_dir = workspace_root().join("tests/golden");
    let file = |suffix: &str| out_dir.join(format!("{name}.{suffix}"));
    let capture = |picture: &Path, build: Build| {
        golden::capture(
            entry,
            defaults,
            content,
            &golden_dir,
            out_dir,
            picture,
            build,
        )
    };
    let bevy = file("bevy.png");
    let engine = if canary {
        let engine = file("canary.png");
        capture(&bevy, Build::Game)?;
        capture(&engine, Build::Canary)?;
        engine
    } else {
        let (engine, frames) = (file("engine.png"), file("frames"));
        let _ = std::fs::remove_file(&engine);
        let size = entry.window.as_deref().unwrap_or(&defaults.window);
        let rendered =
            capture(&bevy, Build::Recording(&frames)).and_then(|()| render(size, &frames, &engine));
        // A recording is large (the atlases, every frame's parameters): it is not kept.
        let _ = std::fs::remove_file(&frames);
        rendered.map_err(|e| format!("{name}: {e}"))?;
        engine
    };

    let open = |path: &Path| {
        image::open(path)
            .map(|picture| picture.to_rgb8())
            .map_err(|e| format!("{name}: cannot open {}: {e}", path.display()))
    };
    let (a, b) = (open(&bevy)?, open(&engine)?);
    if a.dimensions() != b.dimensions() {
        return Err(format!(
            "{name}: the second picture is {:?}, Bevy's {:?}",
            b.dimensions(),
            a.dimensions()
        ));
    }
    let tolerance = entry.tolerance.unwrap_or(defaults.tolerance);
    let (d, marked) = difference(&a, &b, tolerance);
    marked
        .save(file("diff.png"))
        .map_err(|e| format!("{name}: cannot write the diff: {e}"))?;
    Ok(format!(
        "{name:<22} max {:>3} {:>3} {:>3}   mean {:>6.3} {:>6.3} {:>6.3}   over {tolerance}: {:>7.3}%",
        d.max[0],
        d.max[1],
        d.max[2],
        d.mean[0],
        d.mean[1],
        d.mean[2],
        d.over * 100.0
    ))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let canary = args.iter().any(|arg| arg == "--canary");
    let names: Vec<String> = (args.iter().filter(|arg| *arg != "--canary").cloned()).collect();
    let manifest = golden::load_manifest(&workspace_root().join("tests/golden/manifest"))?;
    if let Some(unknown) = (names.iter()).find(|n| !manifest.entries.iter().any(|e| &e.name == *n))
    {
        return Err(format!("no golden entry `{unknown}`"));
    }
    let defaults = manifest.defaults.unwrap_or_default();
    let content = Arc::new(ascmearc_assets::content().map_err(|e| e.to_string())?);
    let out_dir = target_dir()?.join("xtask/parity");
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create out dir: {e}"))?;

    println!(
        "{} picture against the Bevy host's, per channel (red green blue, 0-255), and the \
         pixels over the entry's tolerance",
        if canary {
            "the canary's"
        } else {
            "the engine's"
        }
    );
    let mut failures = Vec::new();
    let entries = (manifest.entries.iter()).filter(|e| names.is_empty() || names.contains(&e.name));
    for entry in entries {
        match compare(entry, &defaults, &content, &out_dir, canary) {
            Ok(line) => println!("{line}"),
            Err(message) => {
                println!("FAIL     {message}");
                failures.push(message);
            }
        }
    }
    println!("pictures in {}", out_dir.display());
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} entries could not be compared.\n  {}",
            failures.len(),
            failures.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_difference_is_per_channel_and_counts_pixels_over_the_tolerance() {
        let a = image::RgbImage::from_pixel(2, 2, image::Rgb([10, 10, 10]));
        let mut b = a.clone();
        b.put_pixel(0, 0, image::Rgb([12, 10, 10]));
        b.put_pixel(1, 1, image::Rgb([10, 30, 6]));
        let (d, marked) = difference(&a, &b, 2);
        assert_eq!(d.max, [2, 20, 4]);
        assert_eq!(d.mean, [0.5, 5.0, 1.0]);
        assert_eq!(d.over, 0.25);
        assert_eq!(marked.get_pixel(1, 1).0, [255, 0, 0]);
        assert_eq!(marked.get_pixel(0, 0).0, [3, 3, 3]);
    }
}
