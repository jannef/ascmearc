//! The window host's sound (docs/design/audio.md §2.3, §6.5): with the `audio-device` feature
//! and a client that gives a maker ([`App::sound`], with its stream makers, [`App::streams`]),
//! the desktop's [`Output`] on cpal's devices; else nothing. Each tick the set-up thread's news reach the client's input
//! (`AudioOpened`, `AudioClosed`), and the frame's [`Audio`](crate::frontend::Audio) is
//! forwarded with whether the window has the focus. Nothing of the sound is made here: the
//! game's thread only forwards.

use super::App;
use super::pump::Pump;
#[cfg(feature = "audio-device")]
use crate::audio::Line;
use crate::frontend::Frame;

/// The host's sound, if it has any.
#[derive(Debug, Default)]
pub struct Sound {
    #[cfg(feature = "audio-device")]
    output: Option<crate::audio::Output>,
    /// Whether the window has the keyboard: a client that asks for it is hushed without it.
    focused: bool,
}

impl Sound {
    /// Starts the output if the client gives a maker and the engine has devices.
    pub fn start(app: &mut dyn App) -> Sound {
        #[cfg(feature = "audio-device")]
        {
            let output = app.sound().and_then(|maker| {
                let system = crate::audio::device::Cpal::new();
                crate::audio::Output::start(system, maker, app.streams())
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
            let _ = app;
            Sound { focused: true }
        }
    }

    /// The window got (`true`) or lost the keyboard.
    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// The set-up thread's news, into the next frame's input.
    pub fn news(&mut self, pump: &mut Pump) {
        #[cfg(feature = "audio-device")]
        if let Some(output) = &mut self.output {
            let mut events = Vec::new();
            output.news(&mut events, |line| match line {
                Line::Info(line) => tracing::info!("{line}"),
                Line::Error(line) => tracing::error!("{line}"),
            });
            for event in events {
                pump.event(event);
            }
        }
        #[cfg(not(feature = "audio-device"))]
        let _ = pump;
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
