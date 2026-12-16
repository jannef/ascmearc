//! The desktop hosts' sound, the window's and the terminal's (docs/design/audio.md §2.3,
//! §6.5): with a client that gives a maker (with its stream makers), the desktop's
//! [`Output`](crate::Output) on cpal's devices; else nothing. No device leaves
//! the game silent, never stopped. Each tick the set-up thread's news reach the client's input
//! (`AudioOpened`, `AudioClosed`), and the frame's [`Audio`](ascmearc_engine::Audio) is
//! forwarded with whether the host has the focus. Nothing of the sound is made here: the
//! game's thread only forwards.

use crate::Line;
use ascmearc_engine::{BufferMaker, Frame, InputEvent, StreamMaker};

/// The host's sound, if it has any.
#[derive(Debug, Default)]
pub struct Sound {
    output: Option<crate::Output>,
    /// Whether the host has the keyboard: a client that asks for it is hushed without it.
    focused: bool,
}

impl Sound {
    /// Starts the output if the client gives a `maker` and the engine has devices; only then
    /// are its stream makers asked for.
    pub fn start(
        maker: Option<Box<dyn BufferMaker>>,
        streams: impl FnOnce() -> Vec<(u16, Box<dyn StreamMaker>)>,
    ) -> Sound {
        let output = maker.and_then(|maker| {
            let system = crate::device::Cpal::new();
            crate::Output::start(system, maker, streams())
                .inspect_err(|error| tracing::warn!("{error}"))
                .ok()
        });
        Sound {
            output,
            focused: true,
        }
    }

    /// The host got (`true`) or lost the keyboard.
    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// The set-up thread's news, each an `event` for the next frame's input.
    pub fn news(&mut self, mut event: impl FnMut(InputEvent)) {
        if let Some(output) = &mut self.output {
            let mut events = Vec::new();
            output.news(&mut events, |line| match line {
                Line::Info(line) => tracing::info!("{line}"),
                Line::Error(line) => tracing::error!("{line}"),
            });
            events.into_iter().for_each(&mut event);
        }
    }

    /// The frame's sound, forwarded.
    pub fn frame(&mut self, frame: &Frame) {
        if let Some(output) = &mut self.output {
            output.frame(&frame.audio, self.focused);
        }
    }

    /// Stops the output, waiting for its set-up thread one wake at the most.
    pub fn stop(&mut self) {
        if let Some(output) = self.output.take() {
            output.stop();
        }
    }
}
