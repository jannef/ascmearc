//! The priority of the threads that render sound ahead of the audio clock (#2468): the
//! render-ahead thread (`ahead.rs`) and the music's helpers (`ascmearc_music::Band`), each set
//! by [`raise`] as its first act.
//!
//! **On macOS** a thread gets a quality-of-service class (QoS), and the system schedules by it:
//! a thread left at the default class runs late and on the slow cores when the machine is busy,
//! and later still once the app is not the active one (its window loses the focus, App Nap's
//! timer coalescing), so a ring a few blocks deep runs dry and the music crackles. [`raise`]
//! puts the calling thread in the *user-interactive* class, the class of the main thread of
//! the app in front, whose timers are held to the tightest. The audio thread itself is
//! CoreAudio's real-time one and is not touched here.
//!
//! **Elsewhere** it does nothing: Linux and Windows have no such class for an ordinary thread
//! (a real-time policy there needs a privilege the game does not ask for).
//!
//! This file and `host/dock.rs` and `device/positions.rs` are where the engine allows `unsafe`
//! (`Cargo.toml`'s lints): one libSystem call, which takes two integers.

/// A quality-of-service class, macOS's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qos {
    /// The work the user is waiting on this moment: where [`raise`] puts a render thread.
    Interactive,
    /// A thread no one set (what a thread is born at): for the measurements.
    Default,
    /// Work no one waits on, which the system runs late, on the slow cores: what a starved
    /// background app's threads amount to, for the measurements.
    Background,
}

/// Puts the calling thread in the user-interactive class (see the module's documentation).
pub fn raise() {
    set(Qos::Interactive);
}

/// Puts the calling thread in `qos`; whether the system took it (never, but on macOS).
pub fn set(qos: Qos) -> bool {
    imp::set(qos)
}

/// The calling thread's class, as the system has it; `None` but on macOS, or for a class
/// that is none of these.
pub fn current() -> Option<Qos> {
    imp::current()
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod imp {
    use super::Qos;

    // <sys/qos.h>.
    const USER_INTERACTIVE: u32 = 0x21;
    const DEFAULT: u32 = 0x15;
    const BACKGROUND: u32 = 0x09;

    unsafe extern "C" {
        // <pthread/qos.h>: in libSystem, which every macOS binary links.
        fn pthread_set_qos_class_self_np(qos_class: u32, relative_priority: i32) -> i32;
        fn qos_class_self() -> u32;
    }

    pub fn set(qos: Qos) -> bool {
        let class = match qos {
            Qos::Interactive => USER_INTERACTIVE,
            Qos::Default => DEFAULT,
            Qos::Background => BACKGROUND,
        };
        // SAFETY: two integers in, a status out; it changes only the calling thread.
        unsafe { pthread_set_qos_class_self_np(class, 0) == 0 }
    }

    pub fn current() -> Option<Qos> {
        // SAFETY: no argument; it reads the calling thread's class.
        match unsafe { qos_class_self() } {
            USER_INTERACTIVE => Some(Qos::Interactive),
            DEFAULT => Some(Qos::Default),
            BACKGROUND => Some(Qos::Background),
            _ => None,
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::Qos;

    pub fn set(_: Qos) -> bool {
        false
    }

    pub fn current() -> Option<Qos> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raise_puts_the_thread_in_the_interactive_class_on_macos_and_does_nothing_elsewhere() {
        std::thread::spawn(|| {
            raise();
            if cfg!(target_os = "macos") {
                assert_eq!(current(), Some(Qos::Interactive));
                assert!(set(Qos::Background));
                assert_eq!(current(), Some(Qos::Background));
            } else {
                assert_eq!(current(), None);
                assert!(!set(Qos::Background));
            }
        })
        .join()
        .expect("the thread");
    }
}
