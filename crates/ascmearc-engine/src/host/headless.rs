//! The host with no window: the client's frames are taken by a renderer that draws into an
//! [`Offscreen`], and those that ask for it
//! ([`Frame::capture`](crate::frontend::Frame::capture)) are saved as PNGs; the last one asked
//! for ends the run (`--capture`'s one, `--clip`'s frames). No winit, no surface, no display: the picture is the same whatever the
//! screen, the window manager, or a locked session, locally and in CI.

use super::interrupt::Interrupt;
use super::pump::Pump;
use super::{App, Exit};
use crate::renderer::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
use std::path::Path;
use std::time::Instant;

/// Which of its frames a run with no window draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Only the one that asks for a capture: nobody sees the others.
    Captured,
    /// Every one, as a window would: for measuring what a frame costs (`cargo xtask
    /// bench-frames`). The picture is the same.
    Every,
}

/// Runs the client with a surface of `size` framebuffer pixels at the scale factor `scale`,
/// told once, until a frame asks for its last capture (the picture is saved:
/// [`Exit::Captured`]) or says quit; the captures before it are saved as the run goes on. The frames come as fast as the client makes them, and `draw` says which are
/// drawn.
pub fn run(app: &mut dyn App, size: [u32; 2], scale: f32, draw: Draw) -> Result<Exit, String> {
    let interrupt = Interrupt::install();
    drive(app, Gpu::headless()?, size, scale, draw, interrupt)
}

/// [`run`], on `gpu`, with the signals' flags it reads.
fn drive(
    app: &mut dyn App,
    mut gpu: Gpu,
    size: [u32; 2],
    scale: f32,
    draw: Draw,
    mut interrupt: Interrupt,
) -> Result<Exit, String> {
    let mut pump = Pump::default();
    let mut renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
    pump.gpu(renderer.info());
    // What the frames nobody sees are drawn into, when they are drawn at all.
    let mut unseen = (draw == Draw::Every).then(|| Offscreen::new(&gpu, size));
    pump.resized(size, scale);
    let mut last = Instant::now();
    loop {
        if interrupt.take() {
            pump.close_requested();
        }
        if gpu.lost() {
            tracing::warn!("the graphics device was lost; starting it again");
            gpu = Gpu::headless()?;
            renderer = Renderer::new(&gpu, OFFSCREEN_FORMAT);
            pump.gpu(renderer.info());
            unseen = unseen.map(|_| Offscreen::new(&gpu, size));
            pump.surface_lost();
        }
        let now = Instant::now();
        let elapsed = now - std::mem::replace(&mut last, now);
        let Some(mut frame) = pump.frame(app, elapsed) else {
            break;
        };
        renderer.take(&mut frame);
        if let Some(capture) = frame.capture {
            let target = Offscreen::new(&gpu, size);
            renderer.draw(target.view(), target.size());
            save_png(&target.read(&gpu)?, target.size(), &capture.path)?;
            // A clip's frames, each but the last, go by quietly.
            if capture.last {
                tracing::info!("saved {}", capture.path.display());
                return Ok(Exit::Captured);
            }
            tracing::debug!("saved {}", capture.path.display());
        } else if let Some(target) = &unseen {
            renderer.draw(target.view(), target.size());
            // Lets wgpu free what the finished frames held; it waits for nothing. An error is
            // a lost device, which the loop's next turn sees.
            let _ = gpu.device.poll(wgpu::PollType::Poll);
        }
        pump.fill_measured(renderer.fill_measured(elapsed));
    }
    Ok(Exit::ended(&interrupt))
}

/// Saves `width × height × 4` bytes of sRGB RGBA as a PNG with no alpha, making the directory
/// if it is not there.
fn save_png(pixels: &[u8], size: [u32; 2], path: &Path) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let image = image::RgbaImage::from_raw(size[0], size[1], pixels.to_vec())
        .ok_or_else(|| failed(&"a picture of the wrong size"))?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| failed(&e))?;
    }
    image::DynamicImage::ImageRgba8(image)
        .to_rgb8()
        .save_with_format(path, image::ImageFormat::Png)
        .map_err(|e| failed(&e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::{CaptureRequest, Frame, InputEvent};

    #[test]
    fn a_capture_is_saved_without_alpha_into_a_new_directory() {
        let dir = std::env::temp_dir().join(format!("ascmearc-engine-png-{}", std::process::id()));
        let path = dir.join("made/shot.png");
        // Two pixels: red, half transparent; and blue.
        let pixels = [255, 0, 0, 128, 0, 0, 255, 255];
        save_png(&pixels, [2, 1], &path).unwrap();
        let saved = image::open(&path).unwrap();
        assert_eq!(saved.color(), image::ColorType::Rgb8);
        assert_eq!(saved.to_rgb8().into_raw(), [255, 0, 0, 0, 0, 255]);
        std::fs::remove_dir_all(&dir).unwrap();
        // A picture that is not the size it says is an error, not a panic.
        assert!(save_png(&pixels, [3, 1], &path).is_err());
    }

    /// A client that asks for a capture in its third frame, and would run on after it.
    struct Capturing {
        path: std::path::PathBuf,
        input: Vec<Vec<InputEvent>>,
    }

    impl App for Capturing {
        fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
            self.input.push(input.to_vec());
            let path = self.path.clone();
            let request = CaptureRequest { path, last: true };
            Frame {
                capture: (self.input.len() == 3).then_some(request),
                ..Frame::default()
            }
        }
    }

    /// A client that asks for captures in its second to fourth frames, the fourth the last
    /// (`--clip`), and would run on after them.
    struct Clipping {
        dir: std::path::PathBuf,
        frames: u32,
    }

    impl App for Clipping {
        fn frame(&mut self, _: &[InputEvent], _: f32) -> Frame {
            self.frames += 1;
            let path = self.dir.join(format!("{}.png", self.frames));
            let last = self.frames == 4;
            Frame {
                capture: (2..=4)
                    .contains(&self.frames)
                    .then_some(CaptureRequest { path, last }),
                ..Frame::default()
            }
        }
    }

    #[test]
    #[ignore = "renders a frame: run locally with --ignored"]
    fn captures_before_the_last_are_saved_and_the_run_goes_on() {
        let Some(gpu) = crate::renderer::test_gpu::shared() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("ascmearc-engine-clip-{}", std::process::id()));
        let mut app = Clipping {
            dir: dir.clone(),
            frames: 0,
        };
        let exit = drive(
            &mut app,
            gpu.clone(),
            [32, 16],
            1.0,
            Draw::Every,
            Interrupt::default(),
        );
        assert_eq!(exit, Ok(Exit::Captured));
        assert_eq!(app.frames, 4, "the last capture ends the run");
        let saved = |n: u32| dir.join(format!("{n}.png")).exists();
        assert_eq!([1, 2, 3, 4].map(saved), [false, true, true, true]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // On the device the crate's GPU tests share (`renderer/test_gpu.rs`), with no window.
    #[test]
    #[ignore = "renders a frame: run locally with --ignored"]
    fn the_frame_that_asks_is_captured_and_ends_the_run() {
        let Some(gpu) = crate::renderer::test_gpu::shared() else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("ascmearc-engine-run-{}", std::process::id()));
        let path = dir.join("shot.png");
        let input = Vec::new();
        let mut app = Capturing { path, input };
        let drawn = Draw::Captured;
        let exit = drive(
            &mut app,
            gpu.clone(),
            [64, 32],
            2.0,
            drawn,
            Interrupt::default(),
        );
        assert_eq!(exit, Ok(Exit::Captured));
        // The adapter and the surface were told with the first frame, once; the capture's
        // frame was the last.
        let (size, scale) = ([64, 32], 2.0);
        let first = [
            InputEvent::Gpu(Renderer::new(&gpu, OFFSCREEN_FORMAT).info()),
            InputEvent::Resized { size, scale },
        ];
        assert_eq!(app.input[0], first);
        assert_eq!(app.input[1..], [vec![], vec![]]);
        let saved = image::open(&app.path).unwrap();
        assert_eq!((saved.width(), saved.height()), (64, 32));

        // Drawing the frames nobody sees changes nothing of the run or of its picture.
        let path = dir.join("every.png");
        let input = Vec::new();
        let mut every = Capturing { path, input };
        let exit = drive(
            &mut every,
            gpu.clone(),
            [64, 32],
            2.0,
            Draw::Every,
            Interrupt::default(),
        );
        assert_eq!(exit, Ok(Exit::Captured));
        assert_eq!(every.input, app.input);
        assert_eq!(image::open(&every.path).unwrap(), saved);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A client that sends the renderer tests' whole frame when it is asked for everything
    /// (the first `Resized`, `SurfaceLost`) and only the parameters otherwise. It captures its
    /// second frame, loses its device in its third, and captures its fifth, the last.
    struct Losing {
        gpu: Gpu,
        dir: std::path::PathBuf,
        input: Vec<Vec<InputEvent>>,
    }

    impl App for Losing {
        fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
            self.input.push(input.to_vec());
            let n = self.input.len();
            let mut frame = crate::renderer::tests::frame();
            let whole = input
                .iter()
                .any(|event| matches!(event, InputEvent::Resized { .. } | InputEvent::SurfaceLost));
            if !whole {
                frame.atlas = None;
                frame.map.cells = None;
            }
            if n == 3 {
                // Destroyed, the device is lost once wgpu next looks after it.
                self.gpu.device.destroy();
                let _ = self.gpu.device.poll(wgpu::PollType::Poll);
                assert!(self.gpu.lost());
            }
            let path = self.dir.join(format!("{n}.png"));
            let last = n == 5;
            frame.capture = (n == 2 || last).then_some(CaptureRequest { path, last });
            frame
        }
    }

    /// A lost device is made anew, the client is sent `SurfaceLost`, and the whole frame it
    /// sends back draws the same picture on the new device as on the old.
    #[test]
    #[ignore = "renders a frame: run locally with --ignored"]
    fn a_lost_device_is_made_anew_and_draws_the_same_picture() {
        // The shared device's turn, held so that this test's own devices are made and dropped
        // while no other test draws (`renderer/test_gpu.rs`).
        let Some(_turn) = crate::renderer::test_gpu::shared() else {
            return;
        };
        let gpu = Gpu::headless().unwrap();
        let dir = std::env::temp_dir().join(format!("ascmearc-engine-lost-{}", std::process::id()));
        let input = Vec::new();
        let mut app = Losing {
            gpu: gpu.clone(),
            dir: dir.clone(),
            input,
        };
        let exit = drive(
            &mut app,
            gpu,
            [4, 4],
            1.0,
            Draw::Every,
            Interrupt::default(),
        );
        assert_eq!(exit, Ok(Exit::Captured));
        // Told once, in the frame after the one that lost the device.
        let lost = |frame: &Vec<InputEvent>| frame.contains(&InputEvent::SurfaceLost);
        assert_eq!(
            app.input.iter().map(lost).collect::<Vec<_>>(),
            [false, false, false, true, false]
        );
        let before = image::open(dir.join("2.png")).unwrap();
        let after = image::open(dir.join("5.png")).unwrap();
        // The renderer tests' console: red ink at the top left, a green background beside it.
        assert_eq!(before.to_rgb8().get_pixel(0, 0).0, [255, 0, 0]);
        assert_eq!(after, before);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
