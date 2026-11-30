//! Ctrl+C in a terminal (SIGINT, or Ctrl+C and Ctrl+Break in a Windows console) as a request
//! to close: the client saves and answers with `Frame::quit`, as for the window's close button.
//!
//! Bevy's own `TerminalCtrlCHandlerPlugin` is off (`main.rs`): it writes `AppExit` itself, which
//! would end the process without the client's last frame. This handler only raises a flag, which
//! [`super::collect`] turns into [`InputEvent::CloseRequested`](crate::frontend::InputEvent).
//! It still calls Bevy's `gracefully_exit`, for the two things that does without the plugin's
//! system: it wakes winit's loop if it sleeps (reactive update mode), and a second Ctrl+C ends
//! the process at once (exit code 130), for a client that does not answer.

use bevy::prelude::Resource;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Exit code of a process ended by SIGINT (128 + 2), Bevy's and the shells' convention.
pub const EXIT_CODE: u8 = 130;

/// The flag the handler raises, and whether the host has told the client.
#[derive(Resource, Default)]
pub struct Interrupt {
    raised: Arc<AtomicBool>,
    told: bool,
}

impl Interrupt {
    /// Installs the process's Ctrl+C handler; this flag is the one it raises.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn install(&self) {
        use bevy::app::{TerminalCtrlCHandlerPlugin, ctrlc};
        let raised = self.raised.clone();
        let result = ctrlc::try_set_handler(move || {
            raised.store(true, Ordering::SeqCst);
            TerminalCtrlCHandlerPlugin::gracefully_exit();
        });
        if let Err(err) = result {
            tracing::warn!("Failed to set the Ctrl+C handler: {err}");
        }
    }

    /// True once, in the first frame after Ctrl+C: the frame to send `CloseRequested` in.
    pub fn take(&mut self) -> bool {
        if self.told || !self.raised.load(Ordering::SeqCst) {
            return false;
        }
        self.told = true;
        true
    }

    /// Whether the process ends because of Ctrl+C (its exit code is then [`EXIT_CODE`]).
    pub fn told(&self) -> bool {
        self.told
    }

    #[cfg(test)]
    pub fn raise(&self) {
        self.raised.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_is_taken_once() {
        let mut interrupt = Interrupt::default();
        assert!(!interrupt.take() && !interrupt.told());
        interrupt.raise();
        assert!(interrupt.take() && interrupt.told());
        interrupt.raise();
        assert!(!interrupt.take(), "told once");
    }
}
