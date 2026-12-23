//! The terminal host (docs/dev/client.md, "The terminal host"; docs/design/tui-client.md): the
//! engine's seam drawn as character cells, on the loop every host shares (`ascmearc_pump`). It
//! names the seam (`ascmearc_engine`), the loop, and crossterm, and nothing of the client (the
//! test below keeps it so); the engine's window host and its renderer are not among its
//! dependencies. Whatever it cannot read from a frame is a place where the seam assumes a GPU.
//!
//! It draws the UI console and the map (`compose.rs`), and plays the sound with the engine's
//! (`ascmearc_audio::sound`, as the window's) on the machine the game runs on.

mod chars;
mod compose;
mod keys;
mod light;
mod screen;
mod shade;
mod snow;

use ascmearc_audio::sound::Sound;
use ascmearc_engine::KeyInput;
use ascmearc_pump::interrupt::{Interrupt, SIGHUP_CODE};
use ascmearc_pump::{App, Exit, Pump};
use crossterm::event::{self, Event, KeyboardEnhancementFlags};
use crossterm::{cursor, execute, terminal};
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// The cell the client is told of before its first frame says its own.
const GUESSED_CELL: [u32; 2] = [8, 16];

/// Whether the keyboard's kitty flags were pushed, to pop them on the way out.
static KITTY: AtomicBool = AtomicBool::new(false);

/// The terminal's stderr, put aside while the alternate screen is up.
#[cfg(unix)]
static STDERR: std::sync::Mutex<Option<std::os::fd::OwnedFd>> = std::sync::Mutex::new(None);

/// Runs the client in the terminal until a frame says quit, and returns how the run ended:
/// [`Exit::Quit`], or [`Exit::Interrupted`] when a signal asked the client to close, or the
/// terminal was lost (SIGHUP's code, a hangup's). The terminal is left as it was found: on quit,
/// on an error, and on a panic of its own thread. With `ascii`, only ASCII characters are drawn.
/// The client's sound plays on the machine the game runs on: its news join each frame's input; a
/// terminal has no focus to lose. Meanwhile stderr goes to `errors` (or nowhere), so that nothing
/// written to it lands on the picture.
pub fn run(app: &mut impl App, ascii: bool, errors: Option<std::fs::File>) -> io::Result<Exit> {
    let previous = std::panic::take_hook();
    let host = std::thread::current().id();
    std::panic::set_hook(Box::new(move |info| {
        // The game survives a helper thread's panic, and the picture stays up.
        if std::thread::current().id() == host {
            restore();
        }
        previous(info);
    }));
    let mut sound = Sound::start(app.sound(), || app.streams());
    let mut pump = Pump::default();
    let result = enter(errors).and_then(|()| run_entered(app, &mut pump, &mut sound, ascii));
    // After an error no frame has said quit: the client saves in this one.
    pump.last_frame(app);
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

fn run_entered(
    app: &mut impl App,
    pump: &mut Pump,
    sound: &mut Sound,
    ascii: bool,
) -> io::Result<Exit> {
    let mut interrupt = Interrupt::install();
    let mut out = io::BufWriter::new(io::stdout());
    let (mut keys, mut screen) = (keys::Keys::default(), screen::Screen::default());
    let (mut size, mut cell) = (terminal::size()?, GUESSED_CELL);
    let mut picture = compose::Picture::default();
    let (mut closing, mut last) = (None, Instant::now());
    let terminal_events = read_events();
    let mut lost = false;
    while !pump.quit() {
        let timeout = match keys.pending() {
            true => Duration::ZERO,
            false => pump.rest(last.elapsed()).unwrap_or_default(),
        };
        let mut next = terminal_events.recv_timeout(timeout);
        while let Ok(key) = next {
            keys.push(key);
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
            closing = match interrupt.take() {
                true => interrupt.code(),
                false => lost.then_some(SIGHUP_CODE),
            };
            if closing.is_some() {
                pump.close_requested();
            }
        }
        keys.frame().into_iter().for_each(|key| pump.key(key));
        pump.resized(surface(size, cell), 1.0);
        sound.news(|event| pump.event(event));
        let now = Instant::now();
        let Some(shown) = pump.frame(app, now - last) else {
            break;
        };
        last = now;
        sound.frame(&shown);
        // The client's own cell, once it says it: the size it is told next is in it.
        let said = shown.ui.params.cell_size.map(|side| side as u32);
        if !said.contains(&0) {
            cell = said;
        }
        picture.take(shown);
        if pump.may_draw() {
            let grid = picture.compose([size.0, size.1], ascii);
            screen.draw(&grid, size.0, &mut out)?;
        }
    }
    Ok(closing.map_or(Exit::Quit, Exit::Interrupted))
}

/// The terminal's keys, read on a thread of their own: crossterm's read spins without end on a
/// terminal that hung up (a closed window, a dropped SSH), and the loop must still see the
/// signal and save. With the kitty protocol the host reads the bytes itself (`keys::kitty`), for
/// the associated text crossterm 0.29 does not read. The channel closes when reading fails.
fn read_events() -> Receiver<Vec<KeyInput>> {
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
                    Ok(Event::Key(key)) => keys::presses(&key),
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
    const FILES: [(&str, &str); 8] = [
        ("chars.rs", include_str!("chars.rs")),
        ("compose.rs", include_str!("compose.rs")),
        ("keys.rs", include_str!("keys.rs")),
        ("light.rs", include_str!("light.rs")),
        ("mod.rs", include_str!("mod.rs")),
        ("screen.rs", include_str!("screen.rs")),
        ("shade.rs", include_str!("shade.rs")),
        ("snow.rs", include_str!("snow.rs")),
    ];

    /// The host is a test of the seam: it names nothing of the client crate (`ascmearc`), nor
    /// of the binary around it (`crate::`), which does. The engine's window host and its
    /// renderer it cannot name: they are not among the crate's dependencies.
    #[test]
    fn the_host_names_nothing_of_the_client() {
        let words = ["ascmearc::", "ascmearc;", "ascmearc as", "crate::"];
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

    /// The host run in a pseudo-terminal: the test binary runs `child` in one, and the tests
    /// read what reached the terminal and the log.
    #[cfg(unix)]
    mod pty {
        use ascmearc_engine::{Cells, Frame, InputEvent};
        use ascmearc_pump::App;
        use std::io::{Read, Write, stderr, stdin, stdout};

        /// The child's mode ([`Child`]), and where its log goes.
        const CHILD: &str = "ASCMEARC_TUI_PTY_CHILD";
        const LOG: &str = "ASCMEARC_TUI_PTY_LOG";
        /// The alternate screen left.
        const LEFT: &str = "\x1b[?1049l";

        /// Gives the pseudo-terminal, 0 by 0 when made, a size.
        fn resize() {
            let size = rustix::termios::Winsize {
                ws_row: 24,
                ws_col: 80,
                ws_xpixel: 0,
                ws_ypixel: 0,
            };
            rustix::termios::tcsetwinsize(stdin(), size).unwrap();
        }

        /// A client that does what its mode says in each frame, and how many it was given.
        struct Child(String, u32);

        impl App for Child {
            fn frame(&mut self, input: &[InputEvent], _: f32) -> Frame {
                self.1 += 1;
                let mut frame = Frame::default();
                if input.contains(&InputEvent::CloseRequested) {
                    let _ = stderr().write_all(b"SAVED\n");
                    frame.quit = true;
                    return frame;
                }
                match (self.0.as_str(), self.1) {
                    ("panic", _) => panic!("BOOM"),
                    ("helper", 1) => {
                        let helper = std::thread::spawn(|| panic!("BOOM"));
                        assert!(helper.join().is_err());
                    }
                    ("unwritable", 1) => {
                        let (_, closed) = std::io::pipe().unwrap();
                        rustix::stdio::dup2_stdout(&closed).unwrap();
                    }
                    ("unsized", 1) => {
                        frame.ui.cells = Some(Cells {
                            size: [1, 1],
                            glyphs: vec![0; 4],
                            fg: vec![0; 4],
                            bg: vec![255; 4],
                            ..Cells::default()
                        });
                    }
                    ("unsized", 2) => resize(),
                    ("unsized", 3) => {}
                    _ => {
                        let _ = stderr().write_all(b"HIDDEN\n");
                        let _ = stdout().write_all(b"QUITS\n");
                        frame.quit = true;
                    }
                }
                frame
            }
        }

        /// Runs the host with a [`Child`], then writes to stderr; does nothing outside a
        /// test's pseudo-terminal, which it makes its own (`/dev/tty`).
        #[test]
        fn child() {
            let Ok(mode) = std::env::var(CHILD) else {
                return;
            };
            rustix::process::setsid().unwrap();
            rustix::process::ioctl_tiocsctty(stdin()).unwrap();
            if mode != "unsized" {
                resize();
            }
            let log = std::fs::File::create(std::env::var(LOG).unwrap()).unwrap();
            super::super::run(&mut Child(mode, 0), true, Some(log)).unwrap();
            let _ = stderr().write_all(b"SHOWN\n");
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
                "ascmearc-tui-pty-{}-{}.log",
                std::process::id(),
                RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "host::tests::pty::child", "--nocapture"])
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

        /// A helper thread's panic, which the game survives, leaves the picture up, and its
        /// message reaches the log.
        #[test]
        fn a_helpers_panic_leaves_the_terminal_as_it_is() {
            let (terminal, log) = run("helper");
            let before = terminal.split("QUITS").next().unwrap();
            assert!(!before.contains(LEFT), "{terminal:?}");
            assert!(log.contains("BOOM"), "{log:?}");
        }

        /// A write that fails ends the run, and the client still gets its last frame to save in.
        #[test]
        fn a_failed_write_still_gives_the_client_its_last_frame() {
            let (_, log) = run("unwritable");
            assert!(log.contains("SAVED"), "{log:?}");
        }

        /// What a frame carried before the terminal had a size is drawn once it has one.
        #[test]
        fn a_frame_before_the_first_size_is_kept() {
            let (terminal, _) = run("unsized");
            assert!(terminal.contains("48;2;255;255;255"), "{terminal:?}");
        }
    }

    /// The size handshake: told of the client's own cell, the surface is the terminal's grid in
    /// it, so the client's console has the terminal's columns and rows.
    #[test]
    fn the_surface_is_the_terminals_grid_in_the_clients_cell() {
        assert_eq!(super::surface((80, 24), [10, 21]), [800, 504]);
    }
}
