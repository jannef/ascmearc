//! Ctrl+C in a terminal (SIGINT; Ctrl+C and Ctrl+Break in a Windows console), SIGTERM, and
//! SIGHUP (the terminal that started the game closed, an SSH dropped) as requests to close: the handlers only raise a flag, which the loop turns into
//! [`InputEvent::CloseRequested`](ascmearc_engine::InputEvent), so the client saves and answers
//! with `Frame::quit`, as for the window's close button. The process then ends with the
//! shells' exit code for the signal ([`Interrupt::code`]).
//!
//! A second SIGINT or SIGTERM ends the process at once, with that code, for a client that does
//! not answer the first. A second SIGHUP does not: a hangup may send it twice (the terminal, then
//! the shell passing its own on), and the client must still save.
//!
//! Nothing wakes the loop: it never sleeps for longer than a hidden window's tick
//! (`window::IDLE`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Exit code of a process ended by SIGINT (128 + 2), the shells' convention.
pub const SIGINT_CODE: u8 = 130;
/// Exit code of a process ended by SIGHUP (128 + 1).
pub const SIGHUP_CODE: u8 = 129;
/// Exit code of a process ended by SIGTERM (128 + 15).
pub const SIGTERM_CODE: u8 = 143;

/// The flags the handlers raise, and what the client has been told.
#[derive(Debug, Default)]
pub struct Interrupt {
    interrupted: Arc<AtomicBool>,
    terminated: Arc<AtomicBool>,
    hung_up: Arc<AtomicBool>,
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
    /// two are run in the order they were registered). SIGHUP only raises its flag.
    #[cfg(unix)]
    fn install_terminate(&self) {
        use signal_hook::consts::{SIGHUP, SIGTERM};
        use signal_hook::flag;
        let code = i32::from(SIGTERM_CODE);
        let result = flag::register_conditional_shutdown(SIGTERM, code, self.terminated.clone())
            .and_then(|_| flag::register(SIGTERM, self.terminated.clone()))
            .and_then(|_| flag::register(SIGHUP, self.hung_up.clone()));
        if let Err(err) = result {
            tracing::warn!("Failed to set the SIGTERM or SIGHUP handler: {err}");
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
        } else if self.hung_up.load(Ordering::SeqCst) {
            Some(SIGHUP_CODE)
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

    /// Real signals, raised in a child process of the test binary: the test runner itself
    /// would end on one.
    #[cfg(unix)]
    mod raised {
        use super::super::Interrupt;
        use crate::pump::Pump;
        use crate::{App, Exit};
        use ascmearc_engine::{Frame, InputEvent};
        use signal_hook::consts::{SIGHUP, SIGTERM};
        use std::time::Duration;

        /// The signal the child raises, twice.
        const CHILD: &str = "ASCMEARC_PUMP_SIGNAL_CHILD";

        /// A client that says when it was asked to close (and so saved), and quits then.
        struct Saving;

        impl App for Saving {
            fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
                let closing = input.contains(&InputEvent::CloseRequested);
                if closing {
                    println!("SAVED");
                }
                Frame {
                    quit: closing,
                    ..Frame::default()
                }
            }
        }

        /// Raises the signal, runs one frame as a host's loop does, prints the exit, and
        /// raises the signal again; does nothing outside a test's child process.
        #[test]
        fn child() {
            let Ok(signal) = std::env::var(CHILD) else {
                return;
            };
            let signal = signal.parse().unwrap();
            let (mut interrupt, mut pump) = (Interrupt::install(), Pump::default());
            signal_hook::low_level::raise(signal).unwrap();
            if interrupt.take() {
                pump.close_requested();
            }
            pump.frame(&mut Saving, Duration::ZERO);
            println!("EXIT {}", Exit::ended(&interrupt).code());
            signal_hook::low_level::raise(signal).unwrap();
            println!("SURVIVED");
        }

        /// Runs `child` raising `signal`: its exit code and what it printed.
        fn run(signal: i32) -> (Option<i32>, String) {
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "interrupt::tests::raised::child", "--nocapture"])
                .env(CHILD, signal.to_string())
                .output()
                .unwrap();
            let printed = String::from_utf8_lossy(&out.stdout).into_owned();
            (out.status.code(), printed)
        }

        /// A hangup (a closed terminal, a dropped SSH) asks the client to close, so it saves,
        /// and the process ends with 129; a second hangup does not end it before then.
        #[test]
        fn a_hangup_asks_the_client_to_close() {
            let (code, printed) = run(SIGHUP);
            assert!(printed.contains("SAVED\nEXIT 129\nSURVIVED"), "{printed:?}");
            assert_eq!(code, Some(0));
        }

        /// SIGTERM asks the client to close, and a second one ends the process at once.
        #[test]
        fn a_second_sigterm_ends_the_process() {
            let (code, printed) = run(SIGTERM);
            assert!(printed.contains("SAVED\nEXIT 143\n"), "{printed:?}");
            assert!(!printed.contains("SURVIVED"), "{printed:?}");
            assert_eq!(code, Some(143));
        }
    }
}
