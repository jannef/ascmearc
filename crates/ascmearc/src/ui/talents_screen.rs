//! The Talents page (#236): page 7 of the info pages, also
//! reached by its own rebindable command (`KeyCommand::Talents`, `G` by default). First the
//! player's talents, grouped by tree, each with where it came from when they did not pick it
//! (their class, their birth sign); then, dimmer, every other talent they could still pick, by
//! tree, with what it needs ("Needs: Toughness 14, Healthy"), each part met in the normal colour and each part not met dimmed, so a build can be
//! planned without the wiki. The class's coming abilities are not listed (they are learnt by
//! levelling). The selected talent's description shows below. Words only: a talent's rule
//! numbers are the wiki's.
//!
//! Read-only: ↑↓ choose (the list scrolls); Esc, Enter, or its own key closes it. Read from the
//! perception snapshot when it opens.

use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{ScreenAction, ScreenName};
use super::text::{UiText, label, talents_screen as T, ui, ui_msg, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::TreeId;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::{NeedView, PerceptionView};

/// Width of the panel: the character screen's.
const WIDTH: i32 = super::info_tabs::panel_width(72);
/// Rows besides the list: the frame, a margin, a gap, the description (three lines), a gap,
/// the footer, the frame.
const EXTRA: i32 = 9;

/// One talent as listed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    name: String,
    /// Where one of the player's came from, if they did not pick it: "class", "birth sign".
    from: Option<UiText>,
    description: String,
    /// What it needs (another talent's), each part met or not.
    needs: Vec<NeedView>,
    /// One of the player's own.
    own: bool,
}

/// One line of the list: a heading, or a line of a talent (its name, or its needs).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    /// "Your talents", "Other talents".
    Section(String),
    Tree(String),
    Name(usize),
    Needs(usize),
}

#[derive(Debug)]
pub struct TalentsScreen {
    items: Vec<Item>,
    lines: Vec<Line>,
    /// The selected talent, an index into `items`.
    selected: usize,
}

impl TalentsScreen {
    /// The page for the player's talents and the others (`None` outside a run: none).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let mut screen = Self {
            items: Vec::new(),
            lines: Vec::new(),
            selected: 0,
        };
        let Some(view) = view else {
            return screen;
        };
        let content = view.content();
        let book = content.talents();
        // The player's own, tree by tree in tree order, each tree in the order taken.
        let mut own = view.own_talents();
        own.sort_by_key(|t| t.tree);
        let mut tree: Option<TreeId> = None;
        screen.lines.push(Line::Section(ui(T::YOUR_TALENTS)));
        if own.is_empty() {
            screen.lines.push(Line::Tree(ui(T::NONE_YET)));
        }
        for talent in own {
            if tree != Some(talent.tree) {
                tree = Some(talent.tree);
                screen
                    .lines
                    .push(Line::Tree(label(content.tree_phrase(talent.tree))));
            }
            let from = match () {
                // A profane gift (docs/design/profane-gifts.md §11), a bane marked as a flaw.
                () if talent.profane.is_some() && talent.flaw => Some(T::FROM_PROFANE_FLAW),
                () if talent.profane.is_some() => Some(T::FROM_PROFANE),
                // A row of the ratfolk craving (docs/dev/character.md).
                () if talent.craving => Some(T::FROM_CRAVING),
                // A band of the dwarves' oath table (docs/dev/character.md).
                () if talent.oath => Some(T::FROM_OATH),
                // A template (the half-elf's, docs/design/polymorph.md §3).
                () if talent.template => Some(T::FROM_TEMPLATE),
                () if talent.story && talent.flaw => Some(T::FROM_STORY_FLAW),
                () if talent.story => Some(T::FROM_STORY),
                () if talent.boon => Some(T::FROM_ALTAR),
                () if talent.class => Some(T::FROM_CLASS),
                () if talent.race => Some(T::FROM_RACE),
                () if talent.granted => Some(T::FROM_BIRTH_SIGN),
                () => None,
            };
            screen.lines.push(Line::Name(screen.items.len()));
            screen.items.push(Item {
                name: label(content.talent_arg(talent.id, talent.choice.as_deref())),
                from,
                description: crate::ui::text::data_line(
                    ascmearc_core::content::data_line::description(
                        "talent",
                        &content.talents().get(talent.id).id,
                    ),
                ),
                needs: Vec::new(),
                own: true,
            });
        }
        // Every other talent that may still be picked: not given, not held.
        let mut tree: Option<TreeId> = None;
        let mut section = false;
        for talent in view.talents() {
            if talent.granted || book.tree(talent.tree).class || talent.held {
                continue;
            }
            if !section {
                section = true;
                screen.lines.push(Line::Section(ui(T::OTHER_TALENTS)));
            }
            if tree != Some(talent.tree) {
                tree = Some(talent.tree);
                screen
                    .lines
                    .push(Line::Tree(label(content.tree_phrase(talent.tree))));
            }
            let index = screen.items.len();
            screen.lines.push(Line::Name(index));
            screen.lines.push(Line::Needs(index));
            screen.items.push(Item {
                name: label(content.talent_phrase(talent.id)),
                from: None,
                description: crate::ui::text::data_line(
                    ascmearc_core::content::data_line::description(
                        "talent",
                        &content.talents().get(talent.id).id,
                    ),
                ),
                needs: talent.needs,
                own: false,
            });
        }
        screen
    }

    /// Applies a key press: ↑↓ choose; Esc, Enter, or the screen's own key closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let key = press.binding.as_ref();
        let own_key = key.is_some_and(|k| bindings.owner(k) == Some(KeyCommand::Talents));
        let n = self.items.len().max(1);
        match press.nav {
            _ if own_key => return ScreenAction::Close,
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.selected = cursor::up(self.selected, n),
            Nav::Down => self.selected = cursor::down(self.selected, n),
            _ => {}
        }
        ScreenAction::Stay
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        let h = self.lines.len() as i32 + EXTRA;
        let panel = Panel::new(console, &format!(" {} ", ui(T::TITLE)), WIDTH, h);
        super::info_tabs::draw_tabs(console, &panel, ScreenName::Talents);
        let x = panel.inner_x();
        let room = (panel.h - EXTRA).max(1) as usize;
        // Scroll to keep the selected talent's lines (and its tree's heading) in view.
        let at = (self.lines.iter())
            .rposition(|l| matches!(l, Line::Needs(i) | Line::Name(i) if *i == self.selected))
            .unwrap_or(0);
        let first = (at + 1)
            .saturating_sub(room)
            .min(self.lines.len().saturating_sub(room));
        let first = match self.lines.get(first) {
            // Never start on a talent's needs, away from its name.
            Some(Line::Needs(_)) if first < at => first + 1,
            _ => first,
        };
        for (line, y) in self.lines.iter().skip(first).take(room).zip(panel.y + 2..) {
            match line {
                Line::Section(text) => {
                    console.print(x, y, text, ACCENT);
                }
                Line::Tree(text) => {
                    console.print(x + 2, y, text, TEXT_DIM);
                }
                Line::Name(i) => self.draw_name(console, x, y, *i),
                Line::Needs(i) => draw_needs(console, x + 8, y, &self.items[*i].needs, &panel),
            }
        }
        if first > 0 {
            console.print(panel.x + panel.w - 3, panel.y + 1, "↑", TEXT_DIM);
        }
        if first + room < self.lines.len() {
            console.print(
                panel.x + panel.w - 3,
                panel.y + 2 + room as i32,
                "↓",
                TEXT_DIM,
            );
        }
        if let Some(item) = self.items.get(self.selected) {
            let lines = wrap(&item.description, panel.inner_w());
            for (line, y) in lines.iter().take(3).zip(panel.y + panel.h - 6..) {
                if y > panel.y + 2 {
                    console.print(x, y, line, TEXT_DIM);
                }
            }
        }
        let choose = ui_with(T::CHOOSE, &[("keys", Arg::text(HINTS.up_down()))]);
        let close = match bindings.keys_of(KeyCommand::Talents).first() {
            Some(key) => ui_with(T::CLOSE_OWN, &[("own", Arg::text(key.display()))]),
            None => ui(T::CLOSE),
        };
        let footer = format!("{choose}   {close}");
        panel.footer(console, &footer);
    }

    /// A talent's name line: the `>` marker, the name, and where it came from.
    fn draw_name(&self, console: &mut Console, x: i32, y: i32, i: usize) {
        let item = &self.items[i];
        let selected = i == self.selected;
        let color = match (selected, item.own) {
            (true, _) => ACCENT,
            (false, true) => TEXT,
            (false, false) => TEXT_DIM,
        };
        if selected {
            console.print(x, y, ">", ACCENT);
        }
        console.print(x + 4, y, &item.name, color);
        if let Some(from) = item.from {
            let at = x + 4 + item.name.chars().count() as i32 + 2;
            console.print(
                at,
                y,
                &ui_with(T::FROM, &[("from", Arg::text(ui(from)))]),
                TEXT_DIM,
            );
        }
    }
}

/// The needs line: "Needs: Toughness 14, Healthy", each part met in the normal colour and each
/// part not met dimmed (and a whole line of needs met reads the same without colour).
fn draw_needs(console: &mut Console, x: i32, y: i32, needs: &[NeedView], panel: &Panel) {
    let end = panel.x + panel.w - 2;
    let mut at = x;
    let mut print = |console: &mut Console, text: &str, color: Rgb| {
        let room = (end - at).max(0) as usize;
        let shown: String = text.chars().take(room).collect();
        console.print(at, y, &shown, color);
        at += shown.chars().count() as i32;
    };
    print(console, &format!("{} ", ui(T::NEEDS)), TEXT_DIM);
    if needs.is_empty() {
        print(console, &ui(T::NOTHING), TEXT);
    }
    for (i, need) in needs.iter().enumerate() {
        if i > 0 {
            print(console, ", ", TEXT_DIM);
        }
        let words = ui_msg(need.words.clone());
        print(console, &words, if need.met { TEXT } else { TEXT_DIM });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use std::sync::Arc;

    fn text(screen: &TalentsScreen, rows: u32) -> String {
        let mut console = Console::default();
        console.resize(80, rows);
        screen.draw(&mut console, &Bindings::default());
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn lists_the_players_talents_then_the_others_with_their_needs() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let spec = "dwarf,warrior".parse::<ascmearc_core::character::CharacterSpec>();
        let spec = spec.expect("a character").with_talents(vec![
            "sworn_foe:kobold".into(),
            "healthy".into(),
            "lean".into(),
        ]);
        let world =
            World::start_run(content, "showcase", Some(1), Some(&spec), None, true).expect("world");
        let mut screen = TalentsScreen::new(Some(&world.perception()));
        let drawn = text(&screen, 40);
        assert!(drawn.contains("Your talents"), "{drawn}");
        assert!(drawn.contains("Healthy"), "{drawn}");
        assert!(drawn.contains("Other talents"), "{drawn}");
        assert!(drawn.contains("Needs:"), "{drawn}");
        // Scrolling down reaches the last talent.
        let n = screen.items.len();
        for _ in 1..n {
            screen.handle(&Press::nav(Nav::Down), &Bindings::default());
        }
        let last = screen.items[n - 1].name.clone();
        assert!(text(&screen, 40).contains(&last), "{last}");
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back), &Bindings::default()),
            ScreenAction::Close
        );
    }
}
