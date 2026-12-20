//! `cargo xtask tui-capture`: the terminal host's screen as a PNG and as text (`docs/dev/cli.md`).
//! The real `ascmearc-tui` binary runs on the child side of a real pseudo-terminal opened with
//! the OS's own calls; the bytes it writes are decoded by a VT parser (`vt100`) into cells, so
//! the picture is what a terminal would show, escape-sequence bugs included. The cells are drawn
//! with the game's font; a character the font lacks fails the run, never drawn as a box.

use crate::clip::{Start, Tree, absolute_paths};
use crate::{target_dir, workspace_root, write_file};
use image::RgbImage;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

const USAGE: &str = "usage: cargo xtask tui-capture [--scenario NAME | --replay FILE] \
[--actions TEXT] [--size COLSxROWS] [--quiet MS] [--timeout S] [--font-px N] [-o OUT.png] \
[--text OUT.txt] [--check] [-- GAME FLAGS...]";

/// A cell left at the terminal's own colours: the binary never set them.
const DEFAULT_FG: [u8; 3] = [0xcc, 0xcc, 0xcc];
const DEFAULT_BG: [u8; 3] = [0, 0, 0];

struct Options {
    start: Start,
    cols: u16,
    rows: u16,
    /// How long the binary writes nothing before its screen counts as drawn.
    quiet: Duration,
    /// The longest a capture may take: a screen still changing then fails the run.
    timeout: Duration,
    font_px: f32,
    /// `target/xtask/tui.png` when not given.
    out: Option<PathBuf>,
    text: Option<PathBuf>,
    /// Captures twice and checks the two are the same bytes and the player's cell is as drawn.
    check: bool,
    /// Passed to `ascmearc-tui` as they are.
    game: Vec<String>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        start: Start {
            scenario: None,
            replay: None,
            actions: None,
        },
        cols: 100,
        rows: 34,
        quiet: Duration::from_millis(1000),
        timeout: Duration::from_secs(60),
        font_px: 16.0,
        out: None,
        text: None,
        check: false,
        game: Vec::new(),
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--" {
            o.game = it.by_ref().cloned().collect();
            break;
        }
        let mut value = || {
            it.next()
                .cloned()
                .ok_or(format!("{flag} needs a value\n{USAGE}"))
        };
        let number = |v: String| v.parse::<u64>().map_err(|e| format!("{flag} {v}: {e}"));
        match flag.as_str() {
            "--scenario" => o.start.scenario = Some(value()?),
            "--replay" => o.start.replay = Some(value()?.into()),
            "--actions" => o.start.actions = Some(value()?),
            "--size" => {
                let v = value()?;
                let size = v
                    .split_once('x')
                    .and_then(|(c, r)| Some((c.parse().ok()?, r.parse().ok()?)));
                (o.cols, o.rows) = size
                    .filter(|&(c, r)| c > 0 && r > 0)
                    .ok_or(format!("--size {v}: expected COLSxROWS"))?;
            }
            "--quiet" => o.quiet = Duration::from_millis(number(value()?)?),
            "--timeout" => o.timeout = Duration::from_secs(number(value()?)?),
            "--font-px" => o.font_px = number(value()?)? as f32,
            "-o" | "--out" => o.out = Some(value()?.into()),
            "--text" => o.text = Some(value()?.into()),
            "--check" => o.check = true,
            "-h" | "--help" => return Err(USAGE.into()),
            _ => return Err(format!("unknown flag {flag}\n{USAGE}")),
        }
    }
    if o.start.replay.is_some() && (o.start.actions.is_some() || o.start.scenario.is_some()) {
        return Err("--replay has its own scenario and actions".into());
    }
    Ok(o)
}

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let mut o = parse(args)?;
    let cwd = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    o.game = absolute_paths(&o.game, &cwd);
    crate::run(
        Command::new(env!("CARGO"))
            .current_dir(workspace_root())
            .args([
                "build",
                "--quiet",
                "--package",
                "ascmearc-tui",
                "--features",
                "showcase",
            ]),
        "cargo build -p ascmearc-tui",
    )?;
    let work = target_dir()?.join("xtask/tui-capture");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let tree = Tree {
        root: workspace_root(),
        target: None,
    };
    let mut game = o.start.flags(&o.game, &tree, &work)?;
    game.extend(o.game.iter().cloned());
    let font = fontdue::Font::from_bytes(ascmearc_assets::FULL_FONT, Default::default())
        .map_err(|e| format!("the game's font: {e}"))?;
    let shot = |portable: &str| -> Result<(Vec<Cell>, Vec<u8>), String> {
        // A `--portable` dir of its own each run, so the run writes nothing of the owner's.
        let portable = work.join(portable);
        let mut command = Command::new(target_dir()?.join("debug/ascmearc-tui"));
        command
            .current_dir(workspace_root())
            .args(&game)
            .arg("--portable")
            .arg(&portable);
        let cells = capture(command, o.cols, o.rows, o.quiet, o.timeout)?;
        let png = draw(&cells, o.cols, &font, o.font_px)?;
        Ok((cells, png))
    };
    let (cells, png) = shot("portable")?;
    if o.check {
        let (_, again) = shot("portable-again")?;
        if again != png {
            return Err("two captures of the same run differ".into());
        }
        check_player(&cells, o.cols, &png, &font, o.font_px)?;
        println!("check: two captures are the same bytes, and the `@` is drawn in its colours");
    }
    let out = match &o.out {
        Some(out) => workspace_root().join(out),
        None => target_dir()?.join("xtask/tui.png"),
    };
    write_file(&out, &png)?;
    println!("{}", out.display());
    if let Some(text) = &o.text {
        let text = workspace_root().join(text);
        write_file(&text, as_text(&cells, o.cols))?;
        println!("{}", text.display());
    }
    Ok(())
}

/// One terminal cell as the parser left it: its text (empty when blank, or the right half of a
/// wide character), its colours (`None` is the terminal's own), and whether it is two wide.
#[derive(Clone, Debug, PartialEq)]
struct Cell {
    text: String,
    wide: bool,
    continuation: bool,
    fg: Option<[u8; 3]>,
    bg: Option<[u8; 3]>,
}

/// What the parser met beyond drawing: the queries it must answer, and the sequences it does
/// not know (named on stderr: a real terminal ignores them too, but the run says so).
#[derive(Default)]
struct Terminal {
    answers: Vec<u8>,
    unknown: std::collections::BTreeSet<String>,
}

impl vt100::Callbacks for Terminal {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i1: Option<u8>,
        i2: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        match (i1, params, c) {
            // Device attributes: a VT220 that speaks no kitty keyboard protocol.
            (None, [] | [[0]], 'c') => self.answers.extend(b"\x1b[?62c"),
            (None, [[6]], 'n') => {
                let (row, col) = screen.cursor_position();
                self.answers
                    .extend(format!("\x1b[{};{}R", row + 1, col + 1).bytes());
            }
            // The kitty keyboard protocol's query: a terminal without it says nothing.
            (Some(b'?'), _, 'u') => {}
            // Synchronized output: the screen is taken only once the writes stop anyway.
            (Some(b'?'), [[2026]], 'h' | 'l') => {}
            _ => {
                _ = self.unknown.insert(format!(
                    "CSI {}{}{params:?} {c}",
                    i1.map_or(String::new(), |b| char::from(b).to_string()),
                    i2.map_or(String::new(), |b| char::from(b).to_string()),
                ))
            }
        }
    }

    fn unhandled_escape(&mut self, _: &mut vt100::Screen, i1: Option<u8>, i2: Option<u8>, b: u8) {
        self.unknown
            .insert(format!("ESC {i1:?} {i2:?} {}", char::from(b)));
    }

    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        let params: Vec<_> = params.iter().map(|p| String::from_utf8_lossy(p)).collect();
        self.unknown.insert(format!("OSC {params:?}"));
    }

    fn unhandled_control(&mut self, _: &mut vt100::Screen, b: u8) {
        self.unknown.insert(format!("control {b:#04x}"));
    }
}

/// Runs `command` on the child side of a new pseudo-terminal `cols` by `rows`, answers its
/// queries, and returns the screen once it has written nothing for `quiet`. Fails if it exits
/// first, or is still writing after `timeout`; never returns a screen caught mid-draw.
fn capture(
    mut command: Command,
    cols: u16,
    rows: u16,
    quiet: Duration,
    timeout: Duration,
) -> Result<Vec<Cell>, String> {
    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
    let err =
        |what: &'static str| move |e: rustix::io::Errno| format!("pseudo-terminal: {what}: {e}");
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).map_err(err("openpt"))?;
    grantpt(&master).map_err(err("grantpt"))?;
    unlockpt(&master).map_err(err("unlockpt"))?;
    let name = ptsname(&master, Vec::new()).map_err(err("ptsname"))?;
    let slave = (std::fs::OpenOptions::new().read(true).write(true))
        .open(name.to_str().map_err(|_| "the pty's name is not UTF-8")?)
        .map_err(|e| format!("{name:?}: {e}"))?;
    let size = rustix::termios::Winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    rustix::termios::tcsetwinsize(&slave, size).map_err(err("TIOCSWINSZ"))?;
    let clone = |f: &std::fs::File| f.try_clone().map_err(|e| format!("pty: {e}"));
    command
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor");
    command
        .stdin(clone(&slave)?)
        .stdout(clone(&slave)?)
        .stderr(slave);
    let mut child = command
        .spawn()
        .map_err(|e| format!("{:?}: {e}", command.get_program()))?;
    // Our copies of the child's side go, so its end reaches the reader.
    drop(command);
    let mut master = std::fs::File::from(master);
    let mut reader = clone(&master)?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0; 1 << 16];
        // Until the child's side closes (EIO on Linux, 0 on macOS).
        while let Ok(n @ 1..) = reader.read(&mut buf) {
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let nonzero = |n| std::num::NonZeroU16::new(n).ok_or("an empty screen");
    let mut parser =
        vt100::Parser::new_with_callbacks(nonzero(rows)?, nonzero(cols)?, 0, Terminal::default());
    let begun = Instant::now();
    let mut drawn = false;
    let outcome = loop {
        let left = timeout.saturating_sub(begun.elapsed());
        match rx.recv_timeout(quiet.min(left)) {
            Ok(bytes) => {
                drawn = true;
                parser.process(&bytes);
                let answers = std::mem::take(&mut parser.callbacks_mut().answers);
                if let Err(e) = master.write_all(&answers) {
                    break Err(format!("pty: {e}"));
                }
            }
            Err(RecvTimeoutError::Timeout) if drawn && left > quiet => break Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                let status = child.wait().map_err(|e| e.to_string())?;
                break Err(format!(
                    "ascmearc-tui exited ({status}) before its screen settled; its screen:\n{}",
                    parser.screen().contents()
                ));
            }
        }
        if begun.elapsed() >= timeout {
            break Err(format!(
                "no settled screen within {timeout:?}: never {quiet:?} without output after the first"
            ));
        }
    };
    let _ = child.kill();
    let _ = child.wait();
    for unknown in &parser.callbacks().unknown {
        eprintln!("tui-capture: a sequence this terminal does not handle: {unknown}");
    }
    outcome?;
    let screen = parser.screen();
    let mut cells = Vec::with_capacity(usize::from(cols) * usize::from(rows));
    for row in 0..rows {
        for col in 0..cols {
            let cell = screen.cell(row, col).expect("a cell inside the screen");
            let colour = |c| match c {
                vt100::Color::Default => Ok(None),
                vt100::Color::Rgb(r, g, b) => Ok(Some([r, g, b])),
                vt100::Color::Idx(i) => Err(format!(
                    "palette colour {i} at {col},{row}: the terminal host writes 24-bit colour only"
                )),
            };
            let (mut fg, mut bg) = (colour(cell.fgcolor())?, colour(cell.bgcolor())?);
            if cell.inverse() {
                (fg, bg) = (bg.or(Some(DEFAULT_BG)), fg.or(Some(DEFAULT_FG)));
            }
            cells.push(Cell {
                text: cell.contents().to_string(),
                wide: cell.is_wide(),
                continuation: cell.is_wide_continuation(),
                fg,
                bg,
            });
        }
    }
    Ok(cells)
}

/// The cell's size in pixels at `px`: the advance of `M` by the line's height.
fn cell_size(font: &fontdue::Font, px: f32) -> (u32, u32) {
    let line = font.horizontal_line_metrics(px).expect("a horizontal font");
    let width = font.metrics('M', px).advance_width.ceil() as u32;
    (width, line.new_line_size.ceil() as u32)
}

/// The cells as a PNG, each its bg exactly with its glyph's coverage blending fg over it. Fails
/// naming every character the font lacks.
fn draw(cells: &[Cell], cols: u16, font: &fontdue::Font, px: f32) -> Result<Vec<u8>, String> {
    let cols = u32::from(cols);
    let rows = cells.len() as u32 / cols;
    let (w, h) = cell_size(font, px);
    let ascent = font
        .horizontal_line_metrics(px)
        .expect("a horizontal font")
        .ascent
        .round() as i32;
    let mut image = RgbImage::from_fn(cols * w, rows * h, |x, y| {
        image::Rgb(
            cells[(y / h * cols + x / w) as usize]
                .bg
                .unwrap_or(DEFAULT_BG),
        )
    });
    let mut missing = Vec::new();
    // Glyphs after every background, each over what is drawn there, so one that reaches past
    // its cell (a box line, joining the next row's) is not painted over.
    for (i, cell) in cells.iter().enumerate() {
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let fg = cell.fg.unwrap_or(DEFAULT_FG);
        let span = if cell.wide { 2 } else { 1 };
        for c in cell.text.chars().filter(|c| !c.is_whitespace()) {
            if font.lookup_glyph_index(c) == 0 {
                missing.push(format!("U+{:04X} {c:?} at {col},{row}", u32::from(c)));
                continue;
            }
            let (m, coverage) = font.rasterize(c, px);
            // Centred in its cell (or two), as a terminal centres a glyph narrower than it.
            let left = (col * w) as i32 + (span * w as i32 - m.advance_width.round() as i32) / 2;
            let top = (row * h) as i32 + ascent - m.height as i32 - m.ymin;
            for (j, &a) in coverage.iter().enumerate() {
                let (x, y) = (
                    left + m.xmin + (j % m.width) as i32,
                    top + (j / m.width) as i32,
                );
                let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) else {
                    continue;
                };
                let Some(under) = image.get_pixel_mut_checked(x, y) else {
                    continue;
                };
                let blend = |f: u8, b: u8| {
                    ((u32::from(f) * u32::from(a) + u32::from(b) * u32::from(255 - a) + 127) / 255)
                        as u8
                };
                under.0 = [0, 1, 2].map(|k| blend(fg[k], under.0[k]));
            }
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "the font has no glyph for {} character(s); no picture written:\n  {}",
            missing.len(),
            missing.join("\n  ")
        ));
    }
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| format!("PNG: {e}"))?;
    Ok(png)
}

/// The screen as plain text, a line a row; then each row's runs of one colour pair as
/// `ROW COL-COL fg #rrggbb bg #rrggbb` (`default` for the terminal's own).
fn as_text(cells: &[Cell], cols: u16) -> String {
    let rows: Vec<&[Cell]> = cells.chunks(usize::from(cols)).collect();
    let mut out = String::new();
    for row in &rows {
        let line: String = row
            .iter()
            .filter(|c| !c.continuation)
            .map(|c| if c.text.is_empty() { " " } else { &c.text })
            .collect();
        out.push_str(line.trim_end());
        out.push('\n');
    }
    let hex = |c: Option<[u8; 3]>| {
        c.map_or("default".into(), |[r, g, b]| {
            format!("#{r:02x}{g:02x}{b:02x}")
        })
    };
    for (y, row) in rows.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            let colours = (row[x].fg, row[x].bg);
            let end = x + row[x..]
                .iter()
                .take_while(|c| (c.fg, c.bg) == colours)
                .count();
            let _ = writeln!(
                out,
                "{y} {x}-{} fg {} bg {}",
                end - 1,
                hex(colours.0),
                hex(colours.1)
            );
            x = end;
        }
    }
    out
}

/// The first `@` on the screen (the player, on a map) is in `png` as its cell says: its
/// background exactly at the cell's corner, its foreground exactly somewhere in the glyph.
fn check_player(
    cells: &[Cell],
    cols: u16,
    png: &[u8],
    font: &fontdue::Font,
    px: f32,
) -> Result<(), String> {
    let i = cells
        .iter()
        .position(|c| c.text == "@")
        .ok_or("no `@` on the screen")?;
    let image = image::load_from_memory(png)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let (w, h) = cell_size(font, px);
    let (x0, y0) = (
        i as u32 % u32::from(cols) * w,
        i as u32 / u32::from(cols) * h,
    );
    let (fg, bg) = (
        cells[i].fg.unwrap_or(DEFAULT_FG),
        cells[i].bg.unwrap_or(DEFAULT_BG),
    );
    let at = |x, y| image.get_pixel(x0 + x, y0 + y).0;
    let has_fg = (0..h).any(|y| (0..w).any(|x| at(x, y) == fg));
    if at(0, 0) != bg || !has_fg {
        return Err(format!(
            "the `@` at cell {i} is not drawn in fg {fg:?} on bg {bg:?}"
        ));
    }
    println!(
        "check: `@` at {},{}: fg {fg:?} bg {bg:?}",
        i % usize::from(cols),
        i / usize::from(cols)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> fontdue::Font {
        fontdue::Font::from_bytes(ascmearc_assets::FULL_FONT, Default::default()).unwrap()
    }

    /// The real pseudo-terminal: the size reaches the child, and its 24-bit colours its cells.
    #[test]
    fn a_child_in_the_pty_is_read_into_cells() {
        let mut command = Command::new("sh");
        command.args([
            "-c",
            r#"stty size; printf '\033[38;2;1;2;3;48;2;4;5;6mX'; sleep 10"#,
        ]);
        let cells = capture(
            command,
            30,
            7,
            Duration::from_millis(300),
            Duration::from_secs(9),
        )
        .unwrap();
        let text = as_text(&cells, 30);
        assert_eq!(text.lines().next(), Some("7 30"), "{text}");
        let x = &cells[30];
        assert_eq!(
            (x.text.as_str(), x.fg, x.bg),
            ("X", Some([1, 2, 3]), Some([4, 5, 6]))
        );
    }

    fn cell(text: &str) -> Cell {
        Cell {
            text: text.into(),
            wide: false,
            continuation: false,
            fg: Some([200, 100, 50]),
            bg: Some([10, 20, 30]),
        }
    }

    /// The picture holds each cell's background and foreground exactly.
    #[test]
    fn cells_are_drawn_in_their_exact_colours() {
        let cells = [cell("x"), cell("@")];
        let png = draw(&cells, 2, &font(), 16.0).unwrap();
        check_player(&cells, 2, &png, &font(), 16.0).unwrap();
    }

    /// A character the font lacks fails the picture, named with its cell.
    #[test]
    fn a_missing_glyph_is_named_not_drawn() {
        let err = draw(&[cell("@"), cell("\u{6f22}")], 2, &font(), 16.0).unwrap_err();
        assert!(err.contains("U+6F22 '\u{6f22}' at 1,0"), "{err}");
    }
}
