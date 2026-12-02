//! The engine's host (the `host` feature; `docs/dev/client.md`, "The engine's host"): the
//! window, the keyboard, the loop, and the way out, around a client it knows only as an
//! [`App`]. Each frame it tells the client what happened at the window
//! ([`InputEvent`](crate::frontend::InputEvent)s) and how much time passed, and puts the
//! [`Frame`] it gets back on the screen with the [`renderer`](crate::renderer).
//!
//! - [`run_window`]: a winit window and a wgpu surface on it ([`window`]);
//! - [`run_headless`]: no window at all, for a capture ([`headless`]);
//! - `run_web` (wasm32 only): a canvas of the page, WebGPU, and the browser's frames (`web`);
//! - [`log::install`]: where the log lines go, for the binary to call first.
//!
//! What the loops share has no platform in it and is tested with none: [`pump`] (the input
//! waiting for a frame, the frame's time, when a frame may be drawn, when it is over),
//! [`keys`] and [`events`] (winit's keys and window events as the seam's), and, off the web,
//! [`interrupt`] (Ctrl+C and SIGTERM). The window's loop and the page's draw alike
//! (`surface`).
//!
//! **The one way out is the client's.** A window asked to close, the system's quit, Ctrl+C,
//! SIGTERM, and a page being left are each an `InputEvent::CloseRequested`; the loop ends when
//! a frame says [`Frame::quit`], and then everything is dropped in order, on the thread that
//! made it: the renderer, the surface, the device, the window. The host starts no thread of
//! its own but the sound's set-up thread (`sound`: only with the `audio-device` feature and a
//! client that gives a maker, [`App::sound`]), which is waited for one wake at the most. On a
//! page the sound is the page's script's (`web_sound`, the `audio-web` feature): a worker and
//! an AudioWorklet, no thread of the host's.

#[cfg(target_os = "macos")]
mod dock;
pub mod events;
#[cfg(not(target_arch = "wasm32"))]
pub mod headless;
#[cfg(not(target_arch = "wasm32"))]
pub mod interrupt;
pub mod keys;
pub mod log;
pub mod pump;
#[cfg(not(target_arch = "wasm32"))]
mod sound;
mod surface;
#[cfg(target_arch = "wasm32")]
pub mod web;
#[cfg(target_arch = "wasm32")]
mod web_sound;
#[cfg(not(target_arch = "wasm32"))]
pub mod window;

use crate::frontend::{BufferMaker, Frame, InputEvent, StreamMaker};

#[cfg(not(target_arch = "wasm32"))]
pub use headless::{Draw, run as run_headless};
#[cfg(target_arch = "wasm32")]
pub use web::run as run_web;
#[cfg(not(target_arch = "wasm32"))]
pub use window::{Icon, Window, WindowSize, run as run_window};

/// A client, as the host sees it: one call a frame.
pub trait App {
    /// One frame: `input` is what happened at the window since the last call, in order, and
    /// `dt` the seconds since it (at most [`pump::MAX_DT`]). The host shows the frame it gets,
    /// and ends when one says [`Frame::quit`], after which this is never called again.
    fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame;

    /// Whether a frame of this client will ask for a capture ([`Frame::capture`]): such a
    /// client is [`run_headless`]'s, and [`run_window`] refuses it before it opens anything.
    fn captures(&self) -> bool {
        false
    }

    /// The maker of the client's sound buffers, asked for once when the window host starts
    /// (docs/design/audio.md §2.4). `None` (the default): the client makes no sound, and the
    /// host opens no device and starts no thread. The window host asks with the engine's
    /// `audio-device` feature; the web host asks with `audio-web`, and takes a maker only as
    /// a yes: on a page the audio module renders with the same code (§6.6).
    fn sound(&mut self) -> Option<Box<dyn BufferMaker>> {
        None
    }

    /// The client's stream makers, each with the kind of piece it builds (docs/design/music.md
    /// §11.1), asked for once, after [`App::sound`] gave a maker. Empty (the default): no
    /// stream is ever made, and the frames' stream commands do nothing. The web host keeps only
    /// their kinds: on a page the audio module builds the streams (docs/design/music.md §11.4).
    fn streams(&mut self) -> Vec<(u16, Box<dyn StreamMaker>)> {
        Vec::new()
    }
}

/// How a host's run ended. A binary returns [`Exit::code`] from `main`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// A frame said [`Frame::quit`].
    Quit,
    /// A frame said [`Frame::quit`] after Ctrl+C or SIGTERM asked the client to close: the
    /// process ends with the signal's conventional exit code (130, 143).
    Interrupted(u8),
    /// The picture a frame asked for was saved ([`run_headless`]).
    Captured,
}

impl Exit {
    /// The exit of a run whose client quit.
    #[cfg(not(target_arch = "wasm32"))]
    fn ended(interrupt: &interrupt::Interrupt) -> Self {
        interrupt.code().map_or(Exit::Quit, Exit::Interrupted)
    }

    /// The process's exit code.
    pub fn code(self) -> u8 {
        match self {
            Exit::Quit | Exit::Captured => 0,
            Exit::Interrupted(code) => code,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_ended_by_a_signal_keeps_its_exit_code() {
        assert_eq!(Exit::Quit.code(), 0);
        assert_eq!(Exit::Captured.code(), 0);
        assert_eq!(Exit::Interrupted(interrupt::SIGINT_CODE).code(), 130);
        assert_eq!(Exit::Interrupted(interrupt::SIGTERM_CODE).code(), 143);
    }
}
