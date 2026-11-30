//! Opens the engine's window (`ascmearc_engine::host`) with a stand-in for the client: it
//! shows a recording of the game's frames (`ascmearc_engine::record`), or an empty frame when
//! there is none, prints every input event it is given, and quits when asked to close or on
//! Escape. The first look at the windowed host, before the client runs on it (#2227).
//!
//! ```sh
//! cargo run -p ascmearc-engine --features host,record --example host-frames -- \
//!     [WIDTHxHEIGHT [FRAMES]]
//! ```
//!
//! The window opens at WIDTHxHEIGHT framebuffer pixels (960x540 if not given), the size a
//! recording was made at: a recording is laid out for one size, so the picture stays where it
//! was when the window is resized. The recording's frames are given one a tick, in order;
//! after the last, a frame with nothing new. On `SurfaceLost` they are given again from the
//! first, as the client would send everything again.
//!
//! A recording is made by the game with no window, as the parity tool makes its own
//! (`docs/dev/client.md`, "The parity tool"):
//!
//! ```sh
//! ASCMEARC_RECORD_FRAMES=target/host.frames cargo run -p ascmearc \
//!     --features showcase,record-frames -- --scenario showcase --window 960x540 --scale 1 \
//!     --freeze-time 1 --capture target/host.png
//! ```
//!
//! **It opens a window**: for a person at the machine, never for a test or an agent.

use ascmearc_engine::frontend::{ButtonState, Frame, InputEvent, KeyCode};
use ascmearc_engine::host::{self, App, Window, WindowSize};
use ascmearc_engine::record;
use std::fs::File;
use std::io::BufReader;
use std::process::ExitCode;

/// The recording, played once and then held.
struct Playback {
    frames: Vec<Frame>,
    next: usize,
    /// The seconds the host has given, for the report at the end.
    time: f32,
    count: u32,
}

impl Playback {
    /// The frame to show when the recording has run out: the last one's parameters, and
    /// nothing that crosses only when it changed.
    fn held(&self) -> Frame {
        let mut frame = self.frames.last().cloned().unwrap_or_default();
        (frame.atlas, frame.anims, frame.light) = (None, None, None);
        (frame.map.cells, frame.ui.cells) = (None, None);
        (frame.glow.vertices, frame.glow.atlas) = (None, None);
        (frame.glyphs.vertices, frame.glyphs.sky) = (None, None);
        frame
    }
}

impl App for Playback {
    fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame {
        self.time += dt;
        self.count += 1;
        let mut quit = false;
        for event in input {
            println!("{:8.3} s  {event:?}", self.time);
            match event {
                InputEvent::SurfaceLost => self.next = 0,
                InputEvent::CloseRequested => quit = true,
                InputEvent::Key(key) => {
                    quit |= key.key_code == KeyCode::Escape && key.state == ButtonState::Pressed;
                }
                InputEvent::Resized { .. } | InputEvent::FocusLost => {}
            }
        }
        let mut frame = match self.frames.get(self.next) {
            Some(frame) => frame.clone(),
            None => self.held(),
        };
        self.next = (self.next + 1).min(self.frames.len());
        // The recording's own capture and quit are not this run's.
        frame.capture = None;
        frame.quit = quit;
        if quit {
            println!("quit after {} frames in {:.3} s", self.count, self.time);
        }
        frame
    }
}

fn read(path: &str) -> Result<Vec<Frame>, String> {
    let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
    let mut recording = BufReader::new(file);
    let mut frames = Vec::new();
    while let Some(frame) = record::read(&mut recording).map_err(|e| format!("{path}: {e}"))? {
        frames.push(frame);
    }
    Ok(frames)
}

fn run(args: &[String]) -> Result<host::Exit, String> {
    let usage = "usage: host-frames [WIDTHxHEIGHT [FRAMES]]";
    let (size, frames) = match args {
        [] => ("960x540", Vec::new()),
        [size] => (size.as_str(), Vec::new()),
        [size, frames] => (size.as_str(), read(frames)?),
        _ => return Err(usage.into()),
    };
    let size = (size.split_once('x'))
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .ok_or(usage)?;
    host::log::install(None)?;
    println!(
        "{} recorded frames; Escape or the close button quits",
        frames.len()
    );
    let mut app = Playback {
        frames,
        next: 0,
        time: 0.0,
        count: 0,
    };
    let window = Window {
        title: "Ascmearc engine host".into(),
        size: WindowSize::Physical(size),
        scale: None,
    };
    host::run_window(&mut app, window)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(exit) => {
            println!("the host returned {exit:?}");
            ExitCode::from(exit.code())
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
