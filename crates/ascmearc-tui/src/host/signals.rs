//! SIGTERM and SIGHUP (a closed terminal, a dropped SSH), and SIGINT from outside (in raw mode
//! Ctrl+C is a key, as in the window), as requests to close: the handlers only raise a flag,
//! which the loop turns into `InputEvent::CloseRequested`, so the client saves and quits. The
//! process then ends with the shells' exit code for the signal (128 + its number).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Each signal's flag, with its exit code.
#[derive(Debug, Default)]
pub struct Signals(Vec<(Arc<AtomicBool>, u8)>);

impl Signals {
    /// Installs the handlers. One that cannot be installed is logged, and never raised.
    pub fn install() -> Self {
        let mut signals = Self::default();
        #[cfg(unix)]
        for signal in [
            signal_hook::consts::SIGTERM,
            signal_hook::consts::SIGHUP,
            signal_hook::consts::SIGINT,
        ] {
            let flag = Arc::new(AtomicBool::new(false));
            match signal_hook::flag::register(signal, flag.clone()) {
                Ok(_) => signals.0.push((flag, 128 + signal as u8)),
                Err(err) => tracing::warn!("Failed to set the handler of signal {signal}: {err}"),
            }
        }
        signals
    }

    /// The exit code of the first signal raised, if one was.
    pub fn raised(&self) -> Option<u8> {
        (self.0.iter())
            .find(|(flag, _)| flag.load(Ordering::SeqCst))
            .map(|(_, code)| *code)
    }
}
