//! Ctrl+C in a terminal (SIGINT; Ctrl+C and Ctrl+Break in a Windows console) and SIGTERM as
//! requests to close: the handlers only raise a flag, which the loop turns into
//! [`InputEvent::CloseRequested`](crate::frontend::InputEvent), so the client saves and answers
//! with `Frame::quit`, as for the window's close button. The process then ends with the
//! shells' exit code for the signal ([`Interrupt::code`]).
//!
//! A second signal of the same kind ends the process at once, with that code, for a client
//! that does not answer the first.
//!
//! Nothing wakes the loop: it never sleeps for longer than a hidden window's tick
//! (`window::IDLE`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Exit code of a process ended by SIGINT (128 + 2), the shells' convention and the Bevy
/// host's.
pub const SIGINT_CODE: u8 = 130;
/// Exit code of a process ended by SIGTERM (128 + 15).
pub const SIGTERM_CODE: u8 = 143;

/// The flags the handlers raise, and what the client has been told.
#[derive(Debug, Default)]
pub struct Interrupt {
    interrupted: Arc<AtomicBool>,
    terminated: Arc<AtomicBool>,
    told: Option<u8>,
}

impl Interrupt {
    /// Installs the process's handlers, which raise these flags. Once a process: a second
    /// call's Ctrl+C handler is refused (and logged), and its flags are never raised.
    pub fn install() -> Self {
        let interrupt = Self::default();
        let raised = interrupt.interrupted.clone();
        let result = ctrlc::try_set_handler(move || {
            // The handler runs on a thread of its own, not in the signal's context.
            if raised.swap(true, Ordering::SeqCst) {
                std::process::exit(i32::from(SIGINT_CODE));
            }
        });
        if let Err(err) = result {
            tracing::warn!("Failed to set the Ctrl+C handler: {err}");
        }
        #[cfg(unix)]
        interrupt.install_terminate();
        interrupt
    }

    /// SIGTERM: the first raises the flag, and one that finds it raised ends the process (the
    /// two are run in the order they were registered).
    #[cfg(unix)]
    fn install_terminate(&self) {
        use signal_hook::consts::SIGTERM;
        use signal_hook::flag;
        let code = i32::from(SIGTERM_CODE);
        let result = flag::register_conditional_shutdown(SIGTERM, code, self.terminated.clone())
            .and_then(|_| flag::register(SIGTERM, self.terminated.clone()));
        if let Err(err) = result {
            tracing::warn!("Failed to set the SIGTERM handler: {err}");
        }
    }

    /// True once, in the first frame after a signal: the frame to send `CloseRequested` in.
    pub fn take(&mut self) -> bool {
        if self.told.is_some() {
            return false;
        }
        self.told = if self.interrupted.load(Ordering::SeqCst) {
            Some(SIGINT_CODE)
        } else if self.terminated.load(Ordering::SeqCst) {
            Some(SIGTERM_CODE)
        } else {
            None
        };
        self.told.is_some()
    }

    /// The exit code of a process that ends because of a signal: the one the client was told
    /// of, if it was.
    pub fn code(&self) -> Option<u8> {
        self.told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_is_told_once_with_its_exit_code() {
        let mut interrupt = Interrupt::default();
        assert!(!interrupt.take());
        assert_eq!(interrupt.code(), None);
        interrupt.terminated.store(true, Ordering::SeqCst);
        assert!(interrupt.take());
        assert_eq!(interrupt.code(), Some(143));
        // Told once, and the code stays the first signal's.
        interrupt.interrupted.store(true, Ordering::SeqCst);
        assert!(!interrupt.take());
        assert_eq!(interrupt.code(), Some(143));

        let mut interrupt = Interrupt::default();
        interrupt.interrupted.store(true, Ordering::SeqCst);
        assert!(interrupt.take());
        assert_eq!(interrupt.code(), Some(130));
    }
}
