//! The Talents page: page 7 of the info pages, also
//! reached by its own rebindable command (`KeyCommand::Talents`, `G` by default). First the
//! player's talents, grouped by tree, each with where it came from when they did not pick it
//! (their class, their birth sign); under them what the birth sign trains and makes easy or hard to
//! learn; then, dimmer, every other talent they could still pick, by
//! tree, with what it needs ("Needs: Toughness 14, Healthy"), each part met in the normal colour and each part not met dimmed, so a build can be
//! planned without the wiki. The class's coming abilities are not listed (they are learnt by
//! levelling). The selected talent's description shows below. Words only: a talent's rule
//! numbers are the wiki's.
//!
//! Read-only: ↑↓ choose (the list scrolls); Esc, Enter, or its own key closes it. Read from the
//! perception snapshot when it opens.

use super::affinity_lines::sign_lines;
use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press, close_hint, wrap};
use super::screens::{ScreenAction, ScreenName};
use super::scroll::Scroll;
use super::text::{UiText, label, talents_screen as T, ui, ui_msg, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::TreeId;
use ascmearc_simulation::lang::Arg;
use ascmearc_simulation::perception::{NeedView, PerceptionView};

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
    /// A tree's name, or a line of what the birth sign does for skills.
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
    /// Moved by drawing, so the chosen row stays in view.
    scroll: Scroll,
}

impl TalentsScreen {
    /// The page for the player's talents and the others.
    pub fn new(view: &PerceptionView<'_>) -> Self {
        let mut screen = Self {
            items: Vec::new(),
            lines: Vec::new(),
            selected: 0,
            scroll: Scroll::default(),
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
                // A profane gift, a bane marked as a flaw.
                () if talent.profane.is_some() && talent.flaw => Some(T::FROM_PROFANE_FLAW),
                () if talent.profane.is_some() => Some(T::FROM_PROFANE),
                // A row of the ratfolk craving (docs/dev/character.md).
                () if talent.craving => Some(T::FROM_CRAVING),
                // A band of the dwarves' oath table (docs/dev/character.md).
                () if talent.oath => Some(T::FROM_OATH),
                // A template (the half-elf's).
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
                description: super::text::description(
                    "talent",
                    &content.talents().get(talent.id).id,
                ),
                needs: Vec::new(),
                own: true,
            });
        }
        if let Some(me) = view.character()
            && let Some(sign) = &me.sign
        {
            let lines = sign_lines(content, me, WIDTH - 6);
            if !lines.is_empty() {
                let heading = label(content.sign_phrase(sign));
                screen.lines.push(Line::Section(heading));
                screen.lines.extend(lines.into_iter().map(Line::Tree));
            }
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
                description: super::text::description(
                    "talent",
                    &content.talents().get(talent.id).id,
                ),
                needs: talent.needs,
                own: false,
            });
        }
        screen
    }

    /// Applies a key press: ↑↓ choose; Esc, Enter, or the screen's own key closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let n = self.items.len().max(1);
        match press.nav {
            _ if press.is(bindings, KeyCommand::Talents) => return ScreenAction::Close,
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.selected = cursor::up(self.selected, n),
            Nav::Down => self.selected = cursor::down(self.selected, n),
            _ => {}
        }
        ScreenAction::Stay
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        let h = self.lines.len() as i32 + EXTRA;
        let panel = Panel::new(console, &ui(T::TITLE), WIDTH, h);
        super::info_tabs::draw_tabs(console, &panel, ScreenName::Talents);
        let x = panel.inner_x();
        // Scroll to keep the selected talent's lines (and its tree's heading) in view.
        let line = |last: bool| {
            let mut own = (self.lines.iter().enumerate()).filter(
                |(_, l)| matches!(l, Line::Needs(i) | Line::Name(i) if *i == self.selected),
            );
            let own = if last { own.next_back() } else { own.next() };
            own.map_or(0, |(at, _)| at)
        };
        let (name, at) = (line(false), line(true));
        let (scroll, room) = (&self.scroll, panel.h - EXTRA);
        let is_name = |i: usize| matches!(self.lines[i], Line::Name(_) | Line::Needs(_));
        scroll.follow(at, room, self.lines.len(), is_name);
        scroll.follow(name, room, self.lines.len(), is_name);
        let rows = scroll.rows();
        // Never start on a talent's needs, away from its name.
        let away = rows.start < at && matches!(self.lines[rows.start], Line::Needs(_));
        let shown = self.lines.iter().skip(rows.start + usize::from(away));
        for (line, y) in shown.take(rows.len()).zip(panel.y + 2..) {
            match line {
                Line::Section(text) => {
                    console.print(x, y, text, ACCENT);
                }
                Line::Tree(text) => {
                    console.print(x + 2, y, text, TEXT_DIM);
                }
                Line::Name(i) => {
                    self.draw_name(console, &panel, y, *i);
                    // Choosing it would scroll its needs into view, and it from the pointer.
                    if y + 1 == panel.y + 2 + rows.len() as i32 && !self.items[*i].own {
                        console.hot.not_a_row();
                    }
                }
                Line::Needs(i) => draw_needs(console, x + 8, y, &self.items[*i].needs, &panel),
            }
        }
        scroll.arrows_around(console, panel.x + panel.w - 3, panel.y + 2);
        if let Some(item) = self.items.get(self.selected) {
            let lines = wrap(&item.description, panel.inner_w());
            for (line, y) in lines.iter().take(3).zip(panel.y + panel.h - 6..) {
                if y > panel.y + 2 {
                    console.print(x, y, line, TEXT_DIM);
                }
            }
        }
        let choose = ui_with(T::CHOOSE, &[("keys", Arg::text(HINTS.up_down()))]);
        let close = close_hint(bindings, KeyCommand::Talents);
        let footer = format!("{choose}   {close}");
        panel.footer(console, &footer);
    }

    /// A talent's name line: the `>` marker, the name, and where it came from.
    fn draw_name(&self, console: &mut Console, panel: &Panel, y: i32, i: usize) {
        let x = panel.inner_x();
        let item = &self.items[i];
        let selected = i == self.selected;
        let color = match (selected, item.own) {
            (true, _) => ACCENT,
            (false, true) => TEXT,
            (false, false) => TEXT_DIM,
        };
        panel.mark(console, (x, y), selected, None);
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
        at += console.print_in(at, y, text, color, end - at);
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
    use ascmearc_simulation::World;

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
        let content = crate::test_support::CONTENT.clone();
        let spec = "dwarf,warrior".parse::<ascmearc_simulation::character::CharacterSpec>();
        let spec = spec.expect("a character").with_talents(vec![
            "sworn_foe:kobold".into(),
            "healthy".into(),
            "lean".into(),
        ]);
        let world =
            World::start_run(content, "showcase", Some(1), Some(&spec), None, true).expect("world");
        let mut screen = TalentsScreen::new(&world.perception());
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
