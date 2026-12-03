//! The Credits screen (`ScreenName::Credits`, from the main menu; `docs/dev/screens.md`
//! "Credits"): the game's Appropriate Legal Notices (GPL-3.0 §0, §5(d)) and the notices of what
//! it ships. A read-only panel of sections, wrapped to its width and scrolled as the message
//! history is: the menu's up and down keys a line, the list page keys (`>`/PageDown,
//! `<`/PageUp) a panel's height; Enter and Esc close it. Nothing on it can be chosen.
//!
//! In order: the game, its version, a few plain words on the license, and `NOTICE` as written
//! (the copyright, the license notice, and the additional terms under §7(b)), and
//! `NOTICE-LIBRARIES` (the crates under MIT OR Apache-2.0, which the game is built from); the font,
//! JuliaMono, and its SIL Open Font License; the music's printed sources; and the Rust crates
//! the game is built from, by license with their copyright lines. The music and the crates are
//! generated at build time (`credits_notices.rs`, from `assets/music/` and
//! `THIRD_PARTY_LICENSES.html`). The words around them are UI text; the notices, license texts,
//! and names are shown as written in every language.

use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::ScreenAction;
use super::text::{credits_screen as T, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_core::color::Rgb;
use ascmearc_core::lang::Arg;
use std::sync::atomic::{AtomicU64, Ordering};

mod generated {
    include!(concat!(env!("OUT_DIR"), "/credits.rs"));
}

/// The game's copyright, license notice, and additional terms, as the crate carries them
/// (`NOTICE`, the root's copy).
// lang: label (a legal text, shown as written in every language)
const NOTICE: &str = include_str!("../../NOTICE");

/// The widest the panel gets: the notices' lines (up to 80 characters) fit unbroken.
const WIDTH: i32 = 88;
/// Rows of the panel besides the text: frame, margin, a gap and the footer, frame.
const EXTRA: i32 = 5;
/// The margin inside the panel's frame, each side.
const MARGIN: i32 = 3;

/// A piece of the screen, before it is wrapped to a width.
#[derive(Clone, Debug)]
enum Block {
    /// A section's heading.
    Heading(String),
    /// Words wrapped as a paragraph.
    Text(String),
    /// Lines kept as written (a license's), each wrapped only if wider than the panel.
    Pre(String),
    /// A blank line.
    Gap,
}

#[derive(Debug)]
pub struct CreditsScreen {
    blocks: Vec<Block>,
    /// Lines scrolled down from the top.
    first: usize,
    /// The console's size as last fitted (columns, rows), packed: presses scroll by its layout.
    console: AtomicU64,
}

impl Default for CreditsScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl CreditsScreen {
    pub fn new() -> Self {
        let mut blocks = vec![
            // lang: label (the game's name and version)
            Block::Heading(format!("Ascmearc {}", env!("CARGO_PKG_VERSION"))),
            Block::Text(ui(T::GAME)),
            Block::Gap,
            Block::Pre(NOTICE.to_string()),
            Block::Gap,
            Block::Pre(generated::LIBRARIES_NOTICE.to_string()),
            Block::Gap,
            Block::Heading(ui(T::FONT_HEADING)),
            Block::Text(ui(T::FONT)),
            Block::Gap,
            Block::Pre(ascmearc_assets::FONT_LICENSE.to_string()),
            Block::Gap,
            Block::Heading(ui(T::MUSIC_HEADING)),
            Block::Text(ui(T::MUSIC)),
        ];
        for (title, composer, source) in generated::MUSIC {
            blocks.push(Block::Gap);
            // lang: label (a work's title and its composer, as the score names them)
            blocks.push(Block::Text(format!("{title}, {composer}")));
            blocks.push(Block::Pre(format!("  {source}")));
        }
        blocks.extend([
            Block::Gap,
            Block::Heading(ui(T::LIBRARIES_HEADING)),
            Block::Text(ui(T::LIBRARIES)),
        ]);
        for (licence, copyrights, crates) in generated::THIRD_PARTY {
            blocks.push(Block::Gap);
            blocks.push(Block::Text(licence.to_string()));
            blocks.extend(copyrights.iter().map(|c| Block::Pre(format!("  {c}"))));
            blocks.push(Block::Pre(format!("  {crates}")));
        }
        Self {
            blocks,
            first: 0,
            console: AtomicU64::new(u64::MAX),
        }
    }

    /// Lays the text out for a console `cols` by `rows`: drawing knows it, presses do not.
    pub fn fit(&self, cols: u32, rows: u32) {
        let size = (u64::from(cols) << 32) | u64::from(rows);
        self.console.store(size, Ordering::Relaxed);
    }

    /// Applies a key press: up and down scroll a line, the page keys a panel's height; Enter and
    /// Esc close it.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        let (lines, shown) = match self.console.load(Ordering::Relaxed) {
            u64::MAX => (self.lines(WIDTH).len(), 1),
            size => {
                let (cols, rows) = ((size >> 32) as i32, (size & 0xffff_ffff) as i32);
                let lines = self.lines(WIDTH.min(cols)).len();
                (lines, visible(lines, rows))
            }
        };
        let last = lines.saturating_sub(shown);
        match press.nav {
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.first = self.first.saturating_sub(1),
            Nav::Down => self.first = (self.first + 1).min(last),
            Nav::PrevPage => self.first = self.first.saturating_sub(shown),
            Nav::NextPage => self.first = (self.first + shown).min(last),
            _ => {}
        }
        ScreenAction::Stay
    }

    /// The screen's lines and their colours in a panel `width` wide.
    fn lines(&self, width: i32) -> Vec<(String, Rgb)> {
        let inner = (width - 2 * MARGIN).max(8);
        let mut lines = Vec::new();
        for block in &self.blocks {
            match block {
                Block::Heading(text) => {
                    lines.extend(wrap(text, inner).into_iter().map(|l| (l, ACCENT)));
                }
                Block::Text(text) => lines.extend(wrap(text, inner).into_iter().map(|l| (l, TEXT))),
                Block::Pre(text) => {
                    for line in text.lines() {
                        let line = line.trim_end();
                        let indent = line.len() - line.trim_start().len();
                        if line.chars().count() <= inner as usize || indent >= inner as usize / 2 {
                            lines.push((line.to_string(), TEXT_DIM));
                            continue;
                        }
                        let pad = " ".repeat(indent);
                        lines.extend(
                            (wrap(line, inner - indent as i32).into_iter())
                                .map(|l| (format!("{pad}{l}"), TEXT_DIM)),
                        );
                    }
                }
                Block::Gap => lines.push((String::new(), TEXT)),
            }
        }
        lines
    }

    pub fn draw(&self, console: &mut Console) {
        let (cols, rows) = (console.cols() as i32, console.rows() as i32);
        self.fit(cols as u32, rows as u32);
        let width = WIDTH.min(cols);
        let lines = self.lines(width);
        let shown = visible(lines.len(), rows);
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, width, shown as i32 + EXTRA);
        panel.glaze(console);
        let first = self.first.min(lines.len().saturating_sub(shown));
        let x = panel.x + MARGIN;
        for ((line, color), y) in lines.iter().skip(first).take(shown).zip(panel.y + 2..) {
            console.print(x, y, line, *color);
        }
        if first > 0 {
            console.print(panel.x + panel.w - 2, panel.y + 1, "↑", TEXT_DIM);
        }
        if first + shown < lines.len() {
            let y = panel.y + 2 + shown as i32;
            console.print(panel.x + panel.w - 2, y, "↓", TEXT_DIM);
        }
        let keys = HINTS;
        let close = ui(T::CLOSE);
        let footer = if shown < lines.len() {
            let scroll = ui_with(T::SCROLL, &[("up_down", Arg::text(keys.up_down()))]);
            let page = ui_with(
                T::PAGE,
                &[
                    ("next", Arg::text(keys.next_page)),
                    ("prev", Arg::text(keys.prev_page)),
                ],
            );
            format!("{scroll}   {page}   {close}")
        } else {
            close
        };
        panel.footer(console, &footer);
    }
}

/// How many of `lines` the panel shows at once in a console `rows` high.
fn visible(lines: usize, rows: i32) -> usize {
    lines.min((rows - EXTRA).max(1) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(screen: &CreditsScreen, cols: u32, rows: u32) -> String {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console);
        (0..rows as i32)
            .map(|y| {
                (0..cols as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Everything the screen holds at its full width, as one text.
    fn all(screen: &CreditsScreen) -> String {
        let lines = screen.lines(WIDTH);
        let text = (lines.into_iter().map(|(l, _)| l)).collect::<Vec<_>>();
        // Its spaces collapsed, so a phrase broken over two lines is found.
        let text = text.join(" ");
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn it_holds_the_legal_notices_and_the_attributions() {
        let text = all(&CreditsScreen::new());
        for needed in [
            "Copyright © 2026 Janne Lê Forsell",
            "https://github.com/jannef/ascmearc",
            "WITHOUT ANY WARRANTY",
            "Additional terms under section 7",
            "SPDX: MIT OR Apache-2.0",
            "Copyright (c) 2020 - 2023, cormullion",
            "SIL OPEN FONT LICENSE Version 1.1",
            "Richard Wagner (1813-1883)",
            "plate 27001a",
            "THIRD_PARTY_LICENSES.html",
            "MIT License",
            "Apache License 2.0",
        ] {
            assert!(text.contains(needed), "{needed:?} missing");
        }
    }

    #[test]
    fn the_generated_lists_are_read() {
        assert!(generated::MUSIC.len() >= 2, "the two Wagner scores");
        assert!(
            generated::MUSIC
                .iter()
                .all(|(_, composer, _)| !composer.contains("Ascmearc")),
            "our own pieces name no source"
        );
        assert!(generated::THIRD_PARTY.len() > 10);
        // A licence's template line is no copyright notice.
        for (_, copyrights, crates) in generated::THIRD_PARTY {
            assert!(!crates.is_empty());
            assert!(
                copyrights.iter().all(|c| !c.contains("yyyy")),
                "{copyrights:?}"
            );
        }
        let crates: String = generated::THIRD_PARTY.iter().map(|n| n.2).collect();
        assert!(crates.contains("wgpu "), "{crates}");
    }

    #[test]
    fn it_scrolls_by_line_and_by_page_and_closes() {
        let mut screen = CreditsScreen::new();
        let rows = 20u32;
        let top = shown(&screen, 100, rows);
        assert!(top.contains("Credits"), "{top}");
        assert!(top.contains("scroll") && top.contains("page"), "{top}");
        let lines = screen.lines(WIDTH).len();
        let page = visible(lines, rows as i32);
        assert_eq!(screen.handle(&Press::nav(Nav::Down)), ScreenAction::Stay);
        assert_eq!(screen.first, 1);
        screen.handle(&Press::nav(Nav::NextPage));
        assert_eq!(screen.first, 1 + page);
        screen.handle(&Press::nav(Nav::PrevPage));
        screen.handle(&Press::nav(Nav::PrevPage));
        assert_eq!(screen.first, 0, "stops at the top");
        for _ in 0..lines {
            screen.handle(&Press::nav(Nav::NextPage));
        }
        assert_eq!(screen.first, lines - page, "stops at the end");
        for nav in [Nav::Enter, Nav::Back] {
            assert_eq!(screen.handle(&Press::nav(nav)), ScreenAction::Close);
        }
    }
}
