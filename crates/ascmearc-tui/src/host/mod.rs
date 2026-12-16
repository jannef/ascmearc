//! The terminal host (docs/dev/client.md, "The terminal host"; docs/design/tui-client.md): the
//! engine's seam drawn as character cells. It names the seam (`frontend`) and crossterm, and
//! nothing of the client, the engine's window host, or its renderer (the test below keeps it
//! so): whatever it cannot read from a frame is a place where the seam assumes a GPU.
//!
//! The design's slices: the UI console and the map (`compose.rs`), and the sound, the engine's
//! (`ascmearc_engine::sound`, as the window's) on the machine the game runs on.

mod chars;
mod compose;
mod keys;
mod light;
mod screen;
mod signals;

use ascmearc_engine::frontend::{Frame, InputEvent};
use ascmearc_engine::sound::Sound;
use crossterm::event::{self, Event, KeyEvent, KeyboardEnhancementFlags};
use crossterm::{cursor, execute, terminal};
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The cell the client is told of before its first frame says its own.
const GUESSED_CELL: [u32; 2] = [8, 16];

/// The longest time one frame is given, in seconds: the engine's hosts' (`pump::MAX_DT`), which
/// the client was written against.
const MAX_DT: f32 = 0.25;

/// The longest the loop waits for a key: a signal's flag, which wakes no wait, is read within it.
const MAX_WAIT: Duration = Duration::from_millis(100);

/// The exit code when the terminal can no longer be read: SIGHUP's (128 + 1), a hangup's.
const LOST: u8 = 129;

/// Whether the keyboard's kitty flags were pushed, to pop them on the way out.
static KITTY: AtomicBool = AtomicBool::new(false);

/// The terminal's stderr, put aside while the alternate screen is up.
#[cfg(unix)]
static STDERR: std::sync::Mutex<Option<std::os::fd::OwnedFd>> = std::sync::Mutex::new(None);

/// Runs the client, one `frame` call a frame, in the terminal until a frame says quit, and
/// returns the process's exit code: 0, or a signal's that asked the client to close. The
/// terminal is left as it was found: on quit, on an error, and on a panic. With `ascii`, only
/// ASCII characters are drawn. The `sound`'s news join each frame's input, and each frame's
/// sound goes to it; a terminal has no focus to lose. Meanwhile stderr goes to `errors` (or
/// nowhere), so that nothing written to it lands on the picture.
pub fn run(
    mut frame: impl FnMut(&[InputEvent], f32) -> Frame,
    mut sound: Sound,
    ascii: bool,
    errors: Option<std::fs::File>,
) -> io::Result<u8> {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        previous(info);
    }));
    let mut heard = Vec::new();
    let sounding = |input: &[InputEvent], dt| {
        heard.clear();
        heard.extend_from_slice(input);
        sound.news(|event| heard.push(event));
        let shown = frame(&heard, dt);
        sound.frame(&shown);
        shown
    };
    let result = enter(errors).and_then(|()| run_entered(sounding, ascii));
    restore();
    sound.stop();
    result
}

fn enter(errors: Option<std::fs::File>) -> io::Result<()> {
    #[cfg(unix)]
    {
        let errors = match errors {
            Some(file) => file,
            None => std::fs::OpenOptions::new().write(true).open("/dev/null")?,
        };
        let terminal = rustix::io::dup(io::stderr())?;
        rustix::stdio::dup2_stderr(&errors)?;
        *STDERR
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(terminal);
    }
    #[cfg(not(unix))]
    let _ = errors;
    terminal::enable_raw_mode()?;
    let mut out = io::stdout();
    execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;
    // The kitty protocol tells the numpad apart, where the terminal speaks it. Every key as an
    // escape code: Ghostty sends a numpad digit as a plain digit otherwise. The alternate keys
    // carry a shifted key's character ('A', not Shift and 'a'), and the associated text (16,
    // which crossterm names not) the character a key typed (`@` for Option+2 on a Finnish Mac).
    if terminal::supports_keyboard_enhancement().unwrap_or(false) {
        let flags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
            | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
            | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS;
        let flags = KeyboardEnhancementFlags::from_bits_retain(flags.bits() | 16);
        execute!(out, event::PushKeyboardEnhancementFlags(flags))?;
        KITTY.store(true, Ordering::SeqCst);
    }
    Ok(())
}

/// Undoes [`enter`]; harmless twice.
fn restore() {
    let mut out = io::stdout();
    if KITTY.swap(false, Ordering::SeqCst) {
        let _ = execute!(out, event::PopKeyboardEnhancementFlags);
    }
    let _ = execute!(
        out,
        crossterm::style::ResetColor,
        cursor::Show,
        terminal::LeaveAlternateScreen
    );
    let _ = terminal::disable_raw_mode();
    #[cfg(unix)]
    if let Some(terminal) = (STDERR
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()))
    .take()
    {
        let _ = rustix::stdio::dup2_stderr(&terminal);
    }
}

fn run_entered(mut frame: impl FnMut(&[InputEvent], f32) -> Frame, ascii: bool) -> io::Result<u8> {
    let signals = signals::Signals::install();
    let mut out = io::BufWriter::new(io::stdout());
    let (mut keys, mut screen) = (keys::Keys::default(), screen::Screen::default());
    let (mut size, mut cell, mut told) = (terminal::size()?, GUESSED_CELL, None);
    let mut picture = compose::Picture::default();
    let (mut input, mut closing) = (Vec::new(), None);
    let (mut wait, mut last) = (Duration::ZERO, Instant::now());
    let terminal_events = read_events();
    let mut lost = false;
    loop {
        let timeout = match keys.pending() {
            true => Duration::ZERO,
            false => wait.min(MAX_WAIT).saturating_sub(last.elapsed()),
        };
        let mut next = terminal_events.recv_timeout(timeout);
        while let Ok(key) = next {
            keys.push(&key);
            next = terminal_events.recv_timeout(Duration::ZERO);
        }
        // Measured each turn of the loop: the kitty protocol's reader sees no resize, and a
        // terminal that hung up has no size, but must still be saved.
        if let Ok(measured) = terminal::size()
            && measured != size
        {
            size = measured;
            execute!(out, terminal::Clear(terminal::ClearType::All))?;
            screen.forget();
        }
        lost |= matches!(next, Err(RecvTimeoutError::Disconnected));
        if closing.is_none() {
            // The terminal gone with no signal said is a hangup, SIGHUP's exit code.
            closing = signals.raised().or(lost.then_some(LOST));
            if closing.is_some() {
                input.push(InputEvent::CloseRequested);
            }
        }
        input.extend(keys.frame().into_iter().map(InputEvent::Key));
        let surface = surface(size, cell);
        if !surface.contains(&0) && told != Some(surface) {
            told = Some(surface);
            input.push(InputEvent::Resized {
                size: surface,
                scale: 1.0,
            });
        }
        let now = Instant::now();
        let shown = frame(&input, (now - last).as_secs_f32().min(MAX_DT));
        (last, wait) = (now, shown.wait);
        input.clear();
        // The client's own cell, once it says it: the size it is told next is in it.
        let said = shown.ui.params.cell_size.map(|side| side as u32);
        if !said.contains(&0) {
            cell = said;
        }
        if shown.quit {
            break;
        }
        picture.take(shown);
        let grid = picture.compose([size.0, size.1], ascii);
        screen.draw(&grid, size.0, &mut out)?;
    }
    Ok(closing.unwrap_or(0))
}

/// The terminal's keys, read on a thread of their own: crossterm's read spins without end on a
/// terminal that hung up (a closed window, a dropped SSH), and the loop must still see the
/// signal and save. With the kitty protocol the host reads the bytes itself (`keys::kitty`), for
/// the associated text crossterm 0.29 does not read. The channel closes when reading fails.
fn read_events() -> Receiver<KeyEvent> {
    let (send, events) = mpsc::channel();
    let kitty = KITTY.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        let (mut stdin, mut bytes, mut read) = (io::stdin(), Vec::new(), [0; 1024]);
        loop {
            let key = if kitty {
                match keys::kitty(&bytes) {
                    Some((key, taken)) => {
                        bytes.drain(..taken);
                        key
                    }
                    None => match stdin.read(&mut read) {
                        Err(err) if err.kind() == io::ErrorKind::Interrupted => None,
                        Ok(0) | Err(_) => break,
                        Ok(count) => {
                            bytes.extend_from_slice(&read[..count]);
                            None
                        }
                    },
                }
            } else {
                match event::read() {
                    Ok(Event::Key(key)) => Some(key),
                    Ok(_) => None,
                    Err(_) => break,
                }
            };
            if let Some(key) = key
                && send.send(key).is_err()
            {
                break;
            }
        }
    });
    events
}

/// The surface the client is told of: the terminal's cells in the client's cell's pixels, so
/// that its console is the terminal's grid.
fn surface((columns, rows): (u16, u16), cell: [u32; 2]) -> [u32; 2] {
    [u32::from(columns) * cell[0], u32::from(rows) * cell[1]]
}

#[cfg(test)]
mod tests {
    const FILES: [(&str, &str); 7] = [
        ("chars.rs", include_str!("chars.rs")),
        ("compose.rs", include_str!("compose.rs")),
        ("keys.rs", include_str!("keys.rs")),
        ("light.rs", include_str!("light.rs")),
        ("mod.rs", include_str!("mod.rs")),
        ("screen.rs", include_str!("screen.rs")),
        ("signals.rs", include_str!("signals.rs")),
    ];

    /// The host is a test of the seam: it names nothing of the client crate (`ascmearc`), nor
    /// of the binary around it (`crate::`), which does, nor the engine's window host or its
    /// renderer.
    #[test]
    fn the_host_names_nothing_of_the_client_or_the_gpu() {
        let words = [
            "ascmearc::",
            "ascmearc;",
            "ascmearc as",
            "crate::",
            "ascmearc_engine::host",
            "ascmearc_engine::renderer",
            "winit",
            "wgpu",
        ];
        for (file, source) in FILES {
            let code = source.split("#[cfg(test)]").next().unwrap_or_default();
            for word in words {
                assert!(!code.contains(word), "host/{file} names `{word}`");
            }
        }
    }

    /// A new file fails here until it joins `FILES`, so none escapes the check.
    #[test]
    fn the_check_reads_every_file_of_the_host() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/host");
        let mut files: Vec<String> = (std::fs::read_dir(dir).into_iter().flatten().flatten())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        assert_eq!(files, FILES.map(|(file, _)| file));
    }

    /// What is written to stderr while the host runs, read through a pseudo-terminal: the
    /// test binary runs `child` in one, and the tests read what reached the terminal.
    #[cfg(unix)]
    mod stderr {
        use ascmearc_engine::frontend::{Frame, InputEvent};
        use ascmearc_engine::sound::Sound;
        use std::io::{Read, Write};

        /// The child's mode, `quit` or `panic`, and where its log goes.
        const CHILD: &str = "ASCMEARC_TUI_STDERR_CHILD";
        const LOG: &str = "ASCMEARC_TUI_STDERR_LOG";
        /// The alternate screen left.
        const LEFT: &str = "\x1b[?1049l";

        /// Runs the host for one frame that writes to stderr (and panics in `panic` mode),
        /// then writes to stderr again; does nothing outside a test's pseudo-terminal.
        #[test]
        fn child() {
            let Ok(mode) = std::env::var(CHILD) else {
                return;
            };
            let log = std::fs::File::create(std::env::var(LOG).unwrap()).unwrap();
            let frame = |_: &[InputEvent], _| {
                let _ = std::io::stderr().write_all(b"HIDDEN\n");
                assert_ne!(mode, "panic", "BOOM");
                Frame {
                    quit: true,
                    ..Frame::default()
                }
            };
            super::super::run(frame, Sound::default(), true, Some(log)).unwrap();
            let _ = std::io::stderr().write_all(b"SHOWN\n");
        }

        /// Runs `child` in `mode` in a pseudo-terminal, and returns what reached the terminal
        /// and the log.
        fn run(mode: &str) -> (String, String) {
            use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
            let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
            grantpt(&master).unwrap();
            unlockpt(&master).unwrap();
            let name = ptsname(&master, Vec::new()).unwrap();
            let slave = (std::fs::OpenOptions::new().read(true).write(true))
                .open(name.to_str().unwrap())
                .unwrap();
            // A log of its own for each call: the tests run in parallel in one process, and
            // two `quit` runs sharing one file truncate and remove each other's log.
            static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let log = std::env::temp_dir().join(format!(
                "ascmearc-tui-stderr-{}-{}.log",
                std::process::id(),
                RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "host::tests::stderr::child", "--nocapture"])
                .env(CHILD, mode)
                .env(LOG, &log)
                .stdin(slave.try_clone().unwrap())
                .stdout(slave.try_clone().unwrap())
                .stderr(slave)
                .spawn()
                .unwrap();
            let mut master = std::fs::File::from(master);
            let (mut seen, mut read, mut answered) = (Vec::new(), [0; 4096], false);
            // Until the child's end closes the terminal (EIO on Linux, 0 on macOS).
            while let Ok(count @ 1..) = master.read(&mut read) {
                seen.extend_from_slice(&read[..count]);
                // crossterm's query for the kitty protocol, answered "none" at once.
                if !answered && seen.windows(3).any(|w| w == b"\x1b[c") {
                    answered = true;
                    master.write_all(b"\x1b[?62c").unwrap();
                }
            }
            child.wait().unwrap();
            let logged = std::fs::read_to_string(&log).unwrap_or_default();
            let _ = std::fs::remove_file(&log);
            (String::from_utf8_lossy(&seen).into_owned(), logged)
        }

        /// Written while the alternate screen is up, stderr reaches the log, not the terminal.
        #[test]
        fn stderr_goes_to_the_log_while_running() {
            let (terminal, log) = run("quit");
            assert!(!terminal.contains("HIDDEN"), "{terminal:?}");
            assert!(log.contains("HIDDEN"), "{log:?}");
        }

        /// After quit, stderr is the terminal's again.
        #[test]
        fn stderr_is_the_terminals_after_quit() {
            let (terminal, _) = run("quit");
            let after = terminal.rsplit(LEFT).next().unwrap();
            assert!(after.contains("SHOWN"), "{terminal:?}");
        }

        /// A panic's message reaches the terminal, after the alternate screen is left.
        #[test]
        fn a_panics_message_is_shown_after_restore() {
            let (terminal, _) = run("panic");
            let after = terminal.rsplit(LEFT).next().unwrap();
            assert!(after.contains("BOOM"), "{terminal:?}");
        }
    }

    /// The size handshake: told of the client's own cell, the surface is the terminal's grid in
    /// it, so the client's console has the terminal's columns and rows.
    #[test]
    fn the_surface_is_the_terminals_grid_in_the_clients_cell() {
        assert_eq!(super::surface((80, 24), [10, 21]), [800, 504]);
    }
}
