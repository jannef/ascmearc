// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! `cargo scope`: a window to listen to finished sound, compare tracks at the same moment, and mark the faults where
//! they are heard. For development only. It edits and masters nothing.
//!
//! The core knows only [`track`]s: samples at a rate, and how many of them are there. [`wav`] fills one from a file,
//! and [`piece`] from the game's own engine, which works ahead of the ear. The [`head`] reads them on the audio thread,
//! inside the game's own output ([`speaker`]), and the window ([`ui`]) draws the same samples. The [`marks`] go into a
//! text file after each change. A [`session`] is all of it that is open, and a [`trace`] says what a moment of a piece was
//! made of.

mod done;
mod head;
mod marks;
mod picture;
mod piece;
mod session;
mod speaker;
mod staff;
mod trace;
mod track;
mod ui;
mod voices;
mod wav;
mod words;

use eframe::egui::{Key, Modifiers, ViewportBuilder};
use marks::Source;
use session::{Request, Session};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;
use ui::App;

const USAGE: &str = "usage: cargo scope [FILE... | --piece ID[:BAR] [--networks DIR]...] [--hidden] [--section FROM-TO[:NAME]]... [--lyrics ID@FROM]... [--ask TEXT] [--marks DIR] [--trace] [--picture PNG [--keys KEY,...]]

  FILE            a WAV, or a folder of them; on a Mac also an m4a or mp3
  --piece ID      a piece of the game, played by its engine as it stands in this checkout; from a bar with :BAR
  --networks DIR  that piece by the networks of a folder (as for cargo xtask music); name the piece twice to compare two
  --hidden        call the tracks A, B, ... in an order drawn by chance, and tell nothing until asked
  --section S     a stretch to listen to, in seconds (1.36-1.52:nur) or a piece's bars (b12-b14); the first is chosen
  --lyrics L      the words of a file that is cut out of a piece, by the score of this checkout: the piece, and the second or
                  the bar where the file begins (rheingold_loge@201.5 or @b141); once for all files, or once for each
  --ask TEXT      a question to who listens, at the top
  --key TEXT      what you know this listening by; the button at the top right copies it with what was marked
  --marks DIR     keep the marks' files there, and not in the platform's data folder
  --trace         open no window and make no sound: write what each --section of a piece was made of
  --picture PNG   open no window and make no sound: write what the window would show, after the --keys";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(trouble) => {
            eprintln!("{trouble}");
            ExitCode::FAILURE
        }
    }
}

/// Writes the trace of every section in every piece, once it is made.
fn tell(request: &Request, marks: &Path) -> Result<(), String> {
    let open = Session::open(request, marks)?;
    for section in open.marks.sections() {
        for entry in &open.entries {
            let made = entry.made.as_ref().ok_or(trace::OUTSIDE)?;
            let ends = [section.from, section.to];
            while !made.ready(&entry.track, ends) && !entry.track.done() {
                std::thread::sleep(Duration::from_millis(20));
            }
            println!("{}", made.trace(&entry.track, ends)?);
        }
    }
    Ok(())
}

fn run(args: impl Iterator<Item = String>) -> Result<(), String> {
    let mut request = Request::default();
    let (mut marks, mut picture, mut keys) = (None, None, Vec::new());
    let mut traced = false;
    let mut args = args.peekable();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} takes a value\n{USAGE}"));
        match arg.as_str() {
            "--piece" => {
                let value = value()?;
                let (id, bar) = value.split_once(':').unwrap_or((&value, ""));
                request.sources.push(Source::Piece(id.into()));
                request.bar = Some(bar.to_string())
                    .filter(|bar| !bar.is_empty())
                    .or(request.bar);
            }
            "--networks" => {
                let networks = PathBuf::from(value()?);
                let Some(Source::Piece(piece)) = request.sources.pop() else {
                    return Err(format!("--networks comes after a --piece\n{USAGE}"));
                };
                request.sources.push(Source::Taught { piece, networks });
            }
            "--hidden" => request.hidden = true,
            "--section" => request.sections.push(value()?.parse()?),
            "--lyrics" => request.lyrics.push(value()?.parse()?),
            "--ask" => request.ask = Some(value()?),
            "--key" => {
                let key = value()?;
                let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
                if key.is_empty() || !key.chars().all(plain) {
                    return Err(format!("a key has letters, digits, - and _ alone: {key}"));
                }
                request.key = Some(key);
            }
            "--trace" => traced = true,
            "--marks" => marks = Some(PathBuf::from(value()?)),
            "--picture" => picture = Some(PathBuf::from(value()?)),
            "--keys" => {
                for name in value()?.split(',') {
                    let (name, with) = match name.strip_prefix("Shift+") {
                        Some(name) => (name, Modifiers::SHIFT),
                        None => (name, Modifiers::NONE),
                    };
                    let key = Key::from_name(name).ok_or(format!("no key {name}\n{USAGE}"))?;
                    keys.push((key, with));
                }
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            flag if flag.starts_with('-') => return Err(format!("unknown {flag}\n{USAGE}")),
            file => request.sources.push(Source::File(file.into())),
        }
    }
    let marks = marks.map_or_else(marks::folder, Ok)?;
    if traced {
        return tell(&request, &marks);
    }
    if let Some(to) = picture {
        return picture::draw(App::new(request, marks, false), &keys, &to);
    }
    let window = ViewportBuilder::default()
        .with_inner_size([1440.0, 810.0])
        .with_drag_and_drop(true);
    let options = eframe::NativeOptions {
        viewport: window,
        ..Default::default()
    };
    let make = |made: &eframe::CreationContext<'_>| {
        ui::dress(&made.egui_ctx);
        Ok(Box::new(App::new(request, marks, true)) as Box<dyn eframe::App>)
    };
    eframe::run_native("Ascmearc scope", options, Box::new(make)).map_err(|e| e.to_string())
}
