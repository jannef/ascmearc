//! Desktop logging and crash reports.
//!
//! Every run writes `ascmearc-<UTC timestamp>.log` into the logs folder (`paths.rs`: `<platform data dir>/logs`, or `logs/` of a portable folder), keeping the
//! most recent few. A panic hook writes `crash-<UTC timestamp>.txt` next to them (version, OS,
//! panic message, backtrace, last log lines) and tells the player where it is. The web build has
//! no filesystem, so none of this exists there: logs go to the browser console.
//!
//! The client logs with `tracing`'s macros and knows no more of it. Where the lines go is the
//! host's business (`ascmearc_engine::host::log`): the terminal, and the file this module
//! names ([`create_log_file`]).

/// Creates this run's log file for the host to write the log lines into; `None` where there
/// is no logs folder (and on the web).
#[cfg(not(target_arch = "wasm32"))]
pub fn create_log_file() -> Option<std::fs::File> {
    desktop::create_log_file()
}

/// Names the run's log file and installs the panic hook. Call once, before the host's log is
/// installed (`startup::locate`).
pub fn init() {
    #[cfg(not(target_arch = "wasm32"))]
    desktop::init(crate::paths::locations().logs.dir.clone());
}

/// Warnings found at startup (paths, settings; #1591), held until the client's start logs them.
static EARLY: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A warning found at startup: [`log_early_warnings`] logs it (to the log
/// file too) at the client's start (or a failed start's), or [`print_early_warnings`] prints it where there
/// is no log.
pub fn warn_early(text: String) {
    if let Ok(mut early) = EARLY.lock() {
        early.push(text);
    }
}

/// Notes found before the log exists (the files moved from the game's old name; #1680), held
/// like the warnings and logged as information.
static NOTES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A note found before the host's log exists, held like [`warn_early`]'s warnings.
pub fn note_early(text: String) {
    if let Ok(mut notes) = NOTES.lock() {
        notes.push(text);
    }
}

fn take_notes() -> Vec<String> {
    NOTES
        .lock()
        .map(|mut n| std::mem::take(&mut *n))
        .unwrap_or_default()
}

fn take_early() -> Vec<String> {
    EARLY
        .lock()
        .map(|mut e| std::mem::take(&mut *e))
        .unwrap_or_default()
}

/// Logs the notes [`note_early`] and the warnings [`warn_early`] held: the last thing the
/// client's start does (`Client::new`), when its host has a log to take them, or before the
/// reason a start fails (`startup::prepare`).
pub fn log_early_warnings() {
    for text in take_notes() {
        tracing::info!("{text}");
    }
    for text in take_early() {
        tracing::warn!("{text}");
    }
}

/// Prints the notes and warnings held to stderr, for a launch that exits with no log (a file
/// command, or a start that fails after the log could not be installed).
pub fn print_early_warnings() {
    for text in take_notes() {
        eprintln!("ascmearc: {text}");
    }
    for text in take_early() {
        eprintln!("ascmearc: warning: {text}");
    }
}

/// The current UTC time as `YYYYMMDD-HHMMSS`.
#[cfg(not(target_arch = "wasm32"))]
pub fn timestamp() -> String {
    desktop::timestamp()
}

/// Dev aid: panics on purpose when `ASCMEARC_CRASH_TEST` is set, to exercise the crash report.
pub fn maybe_crash_test() {
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::var_os("ASCMEARC_CRASH_TEST").is_some() {
        panic!("ASCMEARC_CRASH_TEST requested a test panic");
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    /// How many `ascmearc-*.log` files to keep (including the current run's).
    const KEEP_LOGS: usize = 5;
    /// How many `crash-*.txt` reports to keep.
    const KEEP_CRASHES: usize = 10;
    /// Log lines included in a crash report.
    const TAIL_LINES: usize = 60;

    struct Paths {
        dir: PathBuf,
        log: PathBuf,
    }

    /// The threads that catch their own panics and go on: the surface's terrain worker
    /// (`ascmearc_core`'s `world/levels/worker.rs`; #3232) and the music's helpers
    /// (`ascmearc_music`'s `band.rs`, `music-<k>`). A panic anywhere else writes a report.
    fn catches_its_own(thread: &str) -> bool {
        thread == "squares" || thread.starts_with("music-")
    }

    /// The sound's threads, whose panics the engine catches (#3242): the game goes on without
    /// sound, so the report is kept for the bug, but the player is told a problem was reported,
    /// not that the game crashed (#3251). They are the set-up thread (`audio-setup`) and the
    /// audio device's, where the mixer runs: cpal's `cpal_alsa_out` (Linux) and
    /// `cpal_wasapi_out` (Windows), and CoreAudio's own on macOS, which has no name. Any other
    /// unnamed thread is taken for it: the report is written either way.
    fn survives_with_report(thread: Option<&str>) -> bool {
        matches!(
            thread,
            None | Some("audio-setup" | "cpal_alsa_out" | "cpal_wasapi_out")
        )
    }

    static PATHS: OnceLock<Paths> = OnceLock::new();

    pub fn init(dir: Option<PathBuf>) {
        let Some(dir) = dir else { return };
        if fs::create_dir_all(&dir).is_err() {
            return;
        }
        crate::move_data::mark_in_use(&dir);
        let log = dir.join(format!("ascmearc-{}.log", timestamp()));
        prune(&dir, "ascmearc-", ".log", KEEP_LOGS.saturating_sub(1));
        prune(&dir, "crash-", ".txt", KEEP_CRASHES);
        let _ = PATHS.set(Paths { dir, log });
        install_panic_hook();
    }

    /// The file is unbuffered, so the tail is complete when a panic reads it back.
    pub fn create_log_file() -> Option<fs::File> {
        fs::File::create(&PATHS.get()?.log).ok()
    }

    fn install_panic_hook() {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            let Some(paths) = PATHS.get() else { return };
            if let Some(text) = on_panic(paths, &info.to_string()) {
                eprintln!("{text}");
            }
        }));
    }

    /// Every panic is an error line in the log, with its message. One on a thread that
    /// [`catches_its_own`] stops there (`None`). Any other writes a report and gives what to
    /// tell the player: that a problem was reported, on a thread the game
    /// [`survives_with_report`], else that the game crashed.
    fn on_panic(paths: &Paths, panic: &str) -> Option<String> {
        let thread = std::thread::current();
        let name = thread.name();
        tracing::error!(
            "a panic on the thread {:?}: {panic}",
            name.unwrap_or("<unnamed>")
        );
        if name.is_some_and(catches_its_own) {
            return None;
        }
        let survived = survives_with_report(name);
        let tail = read_tail(&paths.log, TAIL_LINES);
        let backtrace = std::backtrace::Backtrace::force_capture();
        let report = build_report(survived, panic, &backtrace.to_string(), &tail);
        let log = paths.log.display();
        Some(match (write_report(&paths.dir, &report), survived) {
            (Ok(path), true) => format!(
                "\nA problem was reported, and Ascmearc goes on. The report was saved to:\n  {}\n\
                 The log is at:\n  {log}",
                path.display()
            ),
            (Ok(path), false) => format!(
                "\nAscmearc crashed. A crash report was saved to:\n  {}\nThe log is at:\n  {log}",
                path.display()
            ),
            (Err(err), true) => format!(
                "\nA problem was reported, and Ascmearc goes on; the report could not be saved: \
                 {err}\nThe log is at:\n  {log}"
            ),
            (Err(err), false) => {
                format!("\nAscmearc crashed; the crash report could not be saved: {err}")
            }
        })
    }

    /// The report: a crash's, or a problem's the game `survived`.
    fn build_report(survived: bool, panic: &str, backtrace: &str, log_tail: &str) -> String {
        let title = if survived {
            "Ascmearc problem report (the game went on)"
        } else {
            "Ascmearc crash report"
        };
        format!(
            "{title}\n\
             version: {}\n\
             os: {} {}\n\
             time (UTC): {}\n\n\
             panic: {panic}\n\n\
             backtrace:\n{backtrace}\n\n\
             last log lines:\n{log_tail}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            timestamp(),
        )
    }

    fn write_report(dir: &Path, report: &str) -> std::io::Result<PathBuf> {
        write_report_at(dir, &timestamp(), report)
    }

    /// `crash-<stamp>.txt`, or `crash-<stamp>-<n>.txt` when a report of that second exists:
    /// a second panic never overwrites the first's report.
    fn write_report_at(dir: &Path, stamp: &str, report: &str) -> std::io::Result<PathBuf> {
        use std::io::{ErrorKind, Write};
        for n in 1.. {
            let name = match n {
                1 => format!("crash-{stamp}.txt"),
                n => format!("crash-{stamp}-{n}.txt"),
            };
            let path = dir.join(name);
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => return file.write_all(report.as_bytes()).map(|()| path),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
                Err(err) => return Err(err),
            }
        }
        unreachable!("a free name")
    }

    fn read_tail(path: &Path, lines: usize) -> String {
        let text = fs::read_to_string(path).unwrap_or_default();
        let all: Vec<&str> = text.lines().collect();
        all[all.len().saturating_sub(lines)..].join("\n")
    }

    /// Deletes all but the `keep` newest files named `<prefix>*<suffix>` (names sort by time).
    fn prune(dir: &Path, prefix: &str, suffix: &str, keep: usize) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.starts_with(prefix) && n.ends_with(suffix))
            .collect();
        names.sort();
        let excess = names.len().saturating_sub(keep);
        for name in &names[..excess] {
            let _ = fs::remove_file(dir.join(name));
        }
    }

    /// `YYYYMMDD-HHMMSS` in UTC.
    pub fn timestamp() -> String {
        format_utc(crate::utc::since_epoch().as_secs())
    }

    fn format_utc(secs: u64) -> String {
        let t = crate::utc::utc_parts(secs);
        format!(
            "{:04}{:02}{:02}-{:02}{:02}{:02}",
            t.year, t.month, t.day, t.hour, t.minute, t.second
        )
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn formats_utc() {
            assert_eq!(format_utc(0), "19700101-000000");
            assert_eq!(format_utc(1_781_654_400 + 3661), "20260617-010101");
        }

        #[test]
        fn prune_keeps_newest() {
            let dir = std::env::temp_dir().join(format!("ascmearc-prune-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            for n in [
                "ascmearc-1.log",
                "ascmearc-2.log",
                "ascmearc-3.log",
                "other.txt",
            ] {
                fs::write(dir.join(n), "x").unwrap();
            }
            prune(&dir, "ascmearc-", ".log", 2);
            assert!(!dir.join("ascmearc-1.log").exists());
            assert!(dir.join("ascmearc-2.log").exists());
            assert!(dir.join("ascmearc-3.log").exists());
            assert!(dir.join("other.txt").exists());
            fs::remove_dir_all(&dir).unwrap();
        }

        /// Paths in a folder of the test's own.
        fn paths_here(name: &str) -> Paths {
            let dir = std::env::temp_dir().join(format!("ascmearc-{name}-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let log = dir.join("ascmearc-test.log");
            fs::write(&log, "a\n").unwrap();
            Paths { dir, log }
        }

        fn crash_reports(dir: &Path) -> usize {
            fs::read_dir(dir)
                .unwrap()
                .filter(|e| {
                    let name = e.as_ref().unwrap().file_name();
                    name.to_string_lossy().starts_with("crash-")
                })
                .count()
        }

        /// What a panic on a thread named `name` (`None`: unnamed) tells the player: `None`,
        /// nothing (and no report).
        fn told_on(paths: &Paths, name: Option<&str>) -> Option<String> {
            std::thread::scope(|s| {
                let mut thread = std::thread::Builder::new();
                if let Some(name) = name {
                    thread = thread.name(name.into());
                }
                thread
                    .spawn_scoped(s, || on_panic(paths, "panicked at x.rs:1: boom"))
                    .unwrap()
                    .join()
                    .unwrap()
            })
        }

        #[test]
        fn a_panic_on_a_thread_that_catches_its_own_writes_no_crash_report() {
            let paths = paths_here("worker-panic");
            assert_eq!(told_on(&paths, Some("squares")), None);
            assert_eq!(told_on(&paths, Some("music-1")), None);
            assert_eq!(crash_reports(&paths.dir), 0);
            fs::remove_dir_all(&paths.dir).unwrap();
        }

        /// The sound's panics (#3242: on `audio-setup`, and in the mixer on the audio device's
        /// thread: cpal's on Linux and Windows, CoreAudio's, unnamed, on macOS) are caught and
        /// the game goes on: each writes a report, and the player is told a problem was
        /// reported, not that the game crashed (#3251).
        #[test]
        fn a_panic_the_game_survives_writes_a_report_and_says_a_problem_was_reported() {
            let paths = paths_here("audio-panic");
            for name in [
                Some("audio-setup"),
                Some("cpal_alsa_out"),
                Some("cpal_wasapi_out"),
                None,
            ] {
                let told = told_on(&paths, name).expect("a report");
                assert!(told.contains("A problem was reported"), "{name:?}: {told}");
                assert!(!told.contains("crashed"), "{name:?}: {told}");
            }
            assert!(crash_reports(&paths.dir) > 0);
            fs::remove_dir_all(&paths.dir).unwrap();
        }

        #[test]
        fn a_panic_on_the_game_thread_writes_a_crash_report_and_says_it_crashed() {
            let paths = paths_here("game-panic");
            let told = told_on(&paths, Some("main")).expect("a report");
            assert!(told.contains("Ascmearc crashed"), "{told}");
            let report = fs::read_dir(&paths.dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .find(|p| p.to_string_lossy().contains("crash-"))
                .unwrap();
            assert!(fs::read_to_string(report).unwrap().contains("boom"));
            fs::remove_dir_all(&paths.dir).unwrap();
        }

        /// Two panics in the same second (two threads, or a survived one and then a crash)
        /// keep two reports: the second never overwrites the first.
        #[test]
        fn two_reports_with_one_timestamp_are_both_kept() {
            let dir = std::env::temp_dir().join(format!("ascmearc-twice-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let first = write_report_at(&dir, "20261207-120000", "first").unwrap();
            let second = write_report_at(&dir, "20261207-120000", "second").unwrap();
            assert_ne!(first, second);
            assert_eq!(fs::read_to_string(first).unwrap(), "first");
            assert_eq!(fs::read_to_string(second).unwrap(), "second");
            fs::remove_dir_all(&dir).unwrap();
        }

        #[test]
        fn crash_report_is_written_with_log_tail() {
            let dir = std::env::temp_dir().join(format!("ascmearc-crash-{}", std::process::id()));
            fs::create_dir_all(&dir).unwrap();
            let log = dir.join("ascmearc-test.log");
            fs::write(&log, "a\nb\nc\nd\n").unwrap();
            let tail = read_tail(&log, 2);
            assert_eq!(tail, "c\nd");
            let report = build_report(false, "panicked at x.rs:1: boom", "frame 0", &tail);
            let path = write_report(&dir, &report).unwrap();
            let text = fs::read_to_string(path).unwrap();
            assert!(text.contains("version: "));
            assert!(text.contains("boom"));
            assert!(text.contains("frame 0"));
            assert!(text.ends_with("c\nd\n"));
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}
