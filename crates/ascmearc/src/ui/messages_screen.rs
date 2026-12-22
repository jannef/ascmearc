//! The message history (`M` in play, ADOM's Ctrl-P): every message
//! the log keeps, oldest at the top and newest at the bottom, each wrapped to the panel at word
//! boundaries (its further lines indented). A dim first line says how many messages the log
//! keeps. It opens on the newest; the menu's up and down keys scroll a line, the list page keys
//! (`>`/PageDown, `<`/PageUp) a panel's height; Esc, Enter, or its own key closes it. It is
//! read from the perception snapshot's message log when it opens (no game time passes while it
//! is open), and it is no info page: those are about the character.
//!
//! Not a [`super::paged_list::PagedList`]: that pages lettered rows of one line each, at most
//! 26 to a page, with a cursor on one to choose; messages are no choices, take as many lines as
//! they wrap to, and scroll from the newest up.

use super::menu::{Nav, Panel, Press};
use super::more;
use super::screens::ScreenAction;
use super::scroll::{Line, Scroll};
use super::text::{messages_screen as T, ui, ui_with};
use super::{TEXT, TEXT_DIM, message_text};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::content::Content;
use ascmearc_core::lang::{Arg, Entry};
use ascmearc_core::messages::CAPACITY;
use ascmearc_core::perception::PerceptionView;
use std::sync::Arc;

/// The widest the panel gets.
const WIDTH: i32 = 100;
/// Rows of the panel besides the list: frame, margin, a gap and the footer, frame.
const EXTRA: i32 = 5;
/// How far the further lines of a message are indented.
const INDENT: usize = 2;

#[derive(Debug)]
pub struct MessagesScreen {
    /// What the player was told, oldest first, as core composed it.
    messages: Vec<Entry>,
    /// What renders it.
    content: Arc<Content>,
    scroll: Scroll,
}

impl MessagesScreen {
    /// The history of the run's messages (`None` outside a run: none), rendered with `content`.
    pub fn new(view: Option<&PerceptionView<'_>>, content: &Arc<Content>) -> Self {
        let messages = view.map_or_else(Vec::new, |v| v.log().iter().cloned().collect());
        Self {
            messages,
            content: content.clone(),
            // The newest at the bottom.
            scroll: Scroll::at(i32::MAX),
        }
    }

    /// Applies a key press: up and down scroll a line, the list page keys a panel's height;
    /// Esc, Enter, or the screen's own key closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let key = press.binding.as_ref();
        let own_key = key.is_some_and(|k| bindings.owner(k) == Some(KeyCommand::Messages));
        match press.nav {
            _ if own_key => ScreenAction::Close,
            Nav::Back | Nav::Enter => ScreenAction::Close,
            nav => self.scroll.press(nav),
        }
    }

    /// The list's lines for a panel `width` wide: the note on what the log keeps, then every
    /// message wrapped (its further lines indented), with the keys it names as bound.
    fn lines(&self, width: i32, bindings: &Bindings) -> Vec<Line> {
        let inner = (width - 4).max(INDENT as i32 + 1) as usize;
        let note = ui_with(T::NOTE, &[("count", Arg::Number(CAPACITY as i64))]);
        let mut lines: Vec<Line> = (more::lines(&note, inner).into_iter())
            .map(|l| (l, TEXT_DIM))
            .collect();
        for msg in &self.messages {
            let text = message_text(&self.content, msg, bindings);
            let first = more::lines(&text, inner);
            let (head, rest) = first.split_first().map_or(("", &[][..]), |(h, r)| (h, r));
            lines.push((head.to_string(), TEXT));
            // The further lines, re-wrapped narrower for their indent.
            let rest = more::lines(&rest.join(" "), inner - INDENT);
            let indent = " ".repeat(INDENT);
            lines.extend(rest.into_iter().map(|l| (format!("{indent}{l}"), TEXT)));
        }
        lines
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        let width = WIDTH.min(console.cols() as i32);
        let lines = self.lines(width, bindings);
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, width, lines.len() as i32 + EXTRA);
        let (x, y) = (panel.inner_x(), panel.y + 2);
        self.scroll.text(console, (x, y), panel.h - EXTRA, &lines);
        (self.scroll).arrows_around(console, panel.x + panel.w - 2, y);
        let close = match bindings.key_name(KeyCommand::Messages) {
            Some(key) => ui_with(T::CLOSE_OWN, &[("own", Arg::text(key))]),
            None => ui(T::CLOSE),
        };
        let paged = self.scroll.footer(true, close);
        panel.footer(console, &self.scroll.footer(false, paged));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::KeyCode;
    use crate::input::KeyBinding;

    use ascmearc_core::{Action, World};

    fn press(nav: Nav) -> Press {
        Press {
            nav,
            edit: None,
            binding: None,
            repeat: false,
            text: None,
            shift: false,
        }
    }

    fn shown(screen: &MessagesScreen, cols: u32, rows: u32) -> Vec<String> {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, &Bindings::default());
        (0..rows as i32)
            .map(|y| {
                (0..cols as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect()
    }

    /// A showcase run with many messages: the welcome, then a door opened and closed again and
    /// again (each a message of its own, as they alternate).
    fn chatty() -> World {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "showcase", None).expect("scenario starts");
        for action in ["move:N", "move:N", "move:N"] {
            world.apply(&action.parse::<Action>().expect("parses"));
        }
        for _ in 0..20 {
            world.apply(&"open:N".parse::<Action>().expect("parses"));
            world.apply(&"close:N".parse::<Action>().expect("parses"));
        }
        world
    }

    #[test]
    fn opens_on_the_newest_at_the_bottom_and_scrolls_up() {
        let world = chatty();
        let view = world.perception();
        let log: Vec<String> = world.messages().iter().map(|m| m.display()).collect();
        assert!(log.len() > 30, "{log:?}");
        let mut screen = MessagesScreen::new(Some(&view), world.content());
        let newest = shown(&screen, 80, 24).join("\n");
        let rows = &newest;
        assert!(rows.contains(log.last().expect("a message")), "{rows}");
        assert!(
            !rows.contains("The log keeps"),
            "the top is out of view:\n{rows}"
        );
        assert!(rows.contains("scroll"), "{rows}");
        // Up a page and more reaches the top: the note on what the log keeps.
        for _ in 0..10 {
            screen.handle(&press(Nav::PrevPage), &Bindings::default());
        }
        let rows = shown(&screen, 80, 24).join("\n");
        assert!(
            rows.contains("The log keeps the last 200 messages."),
            "{rows}"
        );
        // The welcome, its key named as bound.
        assert!(
            rows.contains("Welcome to Showcase. Press ? for controls."),
            "{rows}"
        );
        // Down a line at a time back to the newest; further does nothing.
        for _ in 0..200 {
            screen.handle(&press(Nav::Down), &Bindings::default());
        }
        assert_eq!(shown(&screen, 80, 24).join("\n"), newest);
    }

    /// A key before the first picture, or one that scrolls nothing, leaves it on the newest.
    #[test]
    fn stays_on_the_newest_until_scrolled() {
        let world = chatty();
        let view = world.perception();
        let open = || MessagesScreen::new(Some(&view), world.content());
        let mut screen = open();
        screen.handle(&press(Nav::Up), &Bindings::default());
        assert_eq!(shown(&screen, 80, 24), shown(&open(), 80, 24));
        screen.handle(&press(Nav::Other), &Bindings::default());
        assert_eq!(shown(&screen, 80, 14), shown(&open(), 80, 14));
    }

    #[test]
    fn long_messages_wrap_with_their_further_lines_indented() {
        let mut screen = MessagesScreen::new(None, &Arc::default());
        let words = "word ".repeat(40);
        screen.messages = vec![Entry::new(1, ascmearc_core::lang::literal(words.trim()))];
        let rows = shown(&screen, 40, 20);
        let body: Vec<&String> = rows.iter().filter(|r| r.contains("word")).collect();
        assert!(body.len() > 2, "{rows:#?}");
        assert!(body[0].starts_with("│ word"), "{rows:#?}");
        assert!(body[1].starts_with("│   word"), "indented: {rows:#?}");
        assert!(rows.iter().all(|r| r.chars().count() == 40));
    }

    #[test]
    fn its_own_key_esc_and_enter_close_it() {
        let mut screen = MessagesScreen::new(None, &Arc::default());
        let bindings = Bindings::default();
        let own = Press {
            binding: Some(KeyBinding::Char("v".into())),
            ..press(Nav::Other)
        };
        assert_eq!(screen.handle(&own, &bindings), ScreenAction::Close);
        assert_eq!(
            screen.handle(&press(Nav::Back), &bindings),
            ScreenAction::Close
        );
        assert_eq!(
            screen.handle(&press(Nav::Enter), &bindings),
            ScreenAction::Close
        );
        let other = Press {
            binding: Some(KeyBinding::Code(KeyCode::F12)),
            ..press(Nav::Other)
        };
        assert_eq!(screen.handle(&other, &bindings), ScreenAction::Stay);
    }
}
