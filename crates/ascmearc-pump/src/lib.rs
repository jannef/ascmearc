// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! The engine's loop with no platform in it (`docs/dev/client.md`, "The engine's host"): a
//! client as every host sees it, an [`App`]; what has happened since its last frame and the
//! frame's time ([`pump`]); how a run ended ([`Exit`]); and, off the web, Ctrl+C, SIGTERM, and
//! SIGHUP as requests to close ([`interrupt`]). The window, the capture, and the page
//! (`ascmearc-host`), and the terminal (`ascmearc-tui`), are each this and their platform.

#[cfg(not(target_arch = "wasm32"))]
pub mod interrupt;
pub mod pump;

use ascmearc_engine::{BufferMaker, Frame, InputEvent, StreamMaker};

pub use pump::{EARLY, MAX_DT, MAX_WAIT, Pump};

/// A client, as the host sees it: one call a frame.
pub trait App {
    /// One frame: `input` is what happened at the window since the last call, in order, and
    /// `dt` the seconds since it (at most [`pump::MAX_DT`]). The host shows the frame it gets,
    /// and ends when one says [`Frame::quit`], after which this is never called again.
    fn frame(&mut self, input: &[InputEvent], dt: f32) -> Frame;

    /// Whether a frame of this client will ask for a capture ([`Frame::capture`]): such a
    /// client is `run_headless`'s, and `run_window` refuses it before it opens anything.
    fn captures(&self) -> bool {
        false
    }

    /// The maker of the client's sound buffers, asked for once when the window host starts
    /// (docs/design/audio.md §2.4). `None` (the default): the client makes no sound, and the
    /// host opens no device and starts no thread. The window host and the terminal ask; the web
    /// host asks too, and takes a maker only as a yes: on a page the audio module renders with
    /// the same code (§6.6).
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
    /// A frame said [`Frame::quit`] after a signal asked the client to close (or, in a
    /// terminal, the terminal was lost): the process ends with the signal's conventional exit
    /// code (129, 130, 143).
    Interrupted(u8),
    /// The picture a frame asked for was saved (`run_headless`).
    Captured,
}

impl Exit {
    /// The exit of a run whose client quit.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn ended(interrupt: &interrupt::Interrupt) -> Self {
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
