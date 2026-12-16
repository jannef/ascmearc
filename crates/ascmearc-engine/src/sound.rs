//! The desktop hosts' sound, the window's and the terminal's (docs/design/audio.md §2.3,
//! §6.5): with the `audio-device` feature and a client that gives a maker (with its stream
//! makers), the desktop's `audio::Output` on cpal's devices; else nothing. No device leaves
//! the game silent, never stopped. Each tick the set-up thread's news reach the client's input
//! (`AudioOpened`, `AudioClosed`), and the frame's [`Audio`](crate::frontend::Audio) is
//! forwarded with whether the host has the focus. Nothing of the sound is made here: the
//! game's thread only forwards.

#[cfg(feature = "audio-device")]
use crate::audio::Line;
use crate::frontend::{BufferMaker, Frame, InputEvent, StreamMaker};

/// The host's sound, if it has any.
#[derive(Debug, Default)]
pub struct Sound {
    #[cfg(feature = "audio-device")]
    output: Option<crate::audio::Output>,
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
        #[cfg(feature = "audio-device")]
        {
            let output = maker.and_then(|maker| {
                let system = crate::audio::device::Cpal::new();
                crate::audio::Output::start(system, maker, streams())
                    .inspect_err(|error| tracing::warn!("{error}"))
                    .ok()
            });
            Sound {
                output,
                focused: true,
            }
        }
        #[cfg(not(feature = "audio-device"))]
        {
            let _ = (maker, streams);
            Sound { focused: true }
        }
    }

    /// The host got (`true`) or lost the keyboard.
    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// The set-up thread's news, each an `event` for the next frame's input.
    pub fn news(&mut self, mut event: impl FnMut(InputEvent)) {
        #[cfg(feature = "audio-device")]
        if let Some(output) = &mut self.output {
            let mut events = Vec::new();
            output.news(&mut events, |line| match line {
                Line::Info(line) => tracing::info!("{line}"),
                Line::Error(line) => tracing::error!("{line}"),
            });
            events.into_iter().for_each(&mut event);
        }
        #[cfg(not(feature = "audio-device"))]
        let _ = &mut event;
    }

    /// The frame's sound, forwarded.
    pub fn frame(&mut self, frame: &Frame) {
        #[cfg(feature = "audio-device")]
        if let Some(output) = &mut self.output {
            output.frame(&frame.audio, self.focused);
        }
        #[cfg(not(feature = "audio-device"))]
        let _ = (frame, self.focused);
    }

    /// Stops the output, waiting for its set-up thread one wake at the most.
    pub fn stop(&mut self) {
        #[cfg(feature = "audio-device")]
        if let Some(output) = self.output.take() {
            output.stop();
        }
    }
}
