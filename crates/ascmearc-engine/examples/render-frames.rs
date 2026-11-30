//! Draws a recording of frames (`ascmearc_engine::record`) with the engine's renderer, with no
//! window, and saves the picture of the last one as a PNG: the engine's half of the parity tool
//! (`cargo xtask parity`; `docs/dev/client.md`, "The parity tool").
//!
//! ```sh
//! cargo run -p ascmearc-engine --features record,renderer --example render-frames -- \
//!     WIDTHxHEIGHT FRAMES OUT.png [FRAMES OUT.png ...]
//! ```
//!
//! Every frame of a recording is taken, in order, as a host takes them; the one that asked for
//! the capture is drawn (the last one, if none did).

use ascmearc_engine::record;
use ascmearc_engine::renderer::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use std::fs::File;
use std::io::BufReader;
use std::process::ExitCode;

fn render(gpu: &Gpu, size: [u32; 2], frames: &str, out: &str) -> Result<(), String> {
    let file = File::open(frames).map_err(|e| format!("{frames}: {e}"))?;
    let mut recording = BufReader::new(file);
    // A renderer for each recording: each starts with nothing, as a host does.
    let mut renderer = Renderer::new(gpu, OFFSCREEN_FORMAT);
    let target = Offscreen::new(gpu, size);
    let mut count = 0;
    while let Some(mut frame) =
        record::read(&mut recording).map_err(|e| format!("{frames}: {e}"))?
    {
        count += 1;
        let capture = frame.capture.is_some();
        renderer.take(&mut frame);
        if capture {
            break;
        }
    }
    if count == 0 {
        return Err(format!("{frames}: no frames"));
    }
    renderer.draw(target.view(), target.size());
    let pixels = target.read(gpu)?;
    let image =
        image::RgbaImage::from_raw(size[0], size[1], pixels).ok_or("a picture of no size")?;
    // As the Bevy host's capture: no alpha.
    image::DynamicImage::ImageRgba8(image)
        .to_rgb8()
        .save_with_format(out, image::ImageFormat::Png)
        .map_err(|e| format!("{out}: {e}"))?;
    println!("{frames}: {count} frames -> {out}");
    Ok(())
}

fn run(args: &[String]) -> Result<(), String> {
    let usage = "usage: render-frames WIDTHxHEIGHT FRAMES OUT.png [FRAMES OUT.png ...]";
    let [size, pairs @ ..] = args else {
        return Err(usage.into());
    };
    let size = (size.split_once('x'))
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or(usage)?;
    if pairs.is_empty() || pairs.len() % 2 != 0 {
        return Err(usage.into());
    }
    let gpu = Gpu::headless()?;
    for [frames, out] in pairs.as_chunks().0 {
        render(&gpu, size, frames, out)?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
