//! The quest log (`q`, or its number among the info pages): the campaign's errand, the quests the
//! player has taken up, then those they have done, by name. The selected one's details show
//! below: what it asks, how far it has got ("2 / 3 killed.", "Return to the old hermit."), and
//! who gave it, in their words. Offers not yet answered are not here.
//!
//! Read-only (quests are not abandoned, and there is no cap on how many are active): ↑↓ choose; Esc, Enter, or its own key closes it. A list taller than the panel
//! scrolls. It is read from the perception snapshot when it opens; no game time passes while it
//! is open.

use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{ScreenAction, ScreenName};
use super::text::{quest_screen as T, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::content::Content;
use ascmearc_core::lang::Arg;
use ascmearc_core::messages::{arg_in, msg_in, speech_in};
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::world::QuestView;

/// Width of the panel: the dialogue screen's.
const WIDTH: i32 = 64;
/// The most lines of the giver's words shown.
const WORDS: usize = 6;

#[derive(Debug)]
pub struct QuestScreen {
    /// Active quests first, then done ones.
    quests: Vec<Logged>,
    selected: usize,
}

/// A quest of the log, its words rendered in the language shown (`text::language_code`).
#[derive(Clone, Debug)]
struct Logged {
    name: String,
    active: bool,
    failed: bool,
    objective: String,
    status: String,
    /// Who gave it, in their words: `The old hermit: "…"`; empty for the errand, which nobody
    /// gave.
    words: String,
}

impl Logged {
    fn of(content: &Content, quest: &QuestView) -> Self {
        let code = super::text::language_code();
        let words = (quest.giver.clone()).map_or_else(String::new, |giver| {
            let offer = speech_in(content, &code, &quest.offer);
            ui_with(T::SAID, &[("giver", giver), ("offer", Arg::text(offer))])
        });
        Self {
            name: arg_in(content, &code, &quest.name, "bare"),
            active: quest.active,
            failed: quest.failed,
            objective: msg_in(content, &code, &quest.objective),
            status: msg_in(content, &code, &quest.status),
            words,
        }
    }
}

impl QuestScreen {
    /// The log of the player's quests (`None` outside a run: none).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let quests = view.map_or_else(Vec::new, |view| {
            let content = view.content();
            (view.quests().iter())
                .map(|q| Logged::of(content, q))
                .collect()
        });
        Self {
            quests,
            selected: 0,
        }
    }

    /// Applies a key press: ↑↓ choose; Esc, Enter, or the screen's own key closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let key = press.binding.as_ref();
        let own_key = key.is_some_and(|k| bindings.owner(k) == Some(KeyCommand::Quests));
        let n = self.quests.len().max(1);
        match press.nav {
            _ if own_key => return ScreenAction::Close,
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.selected = cursor::up(self.selected, n),
            Nav::Down => self.selected = cursor::down(self.selected, n),
            _ => {}
        }
        ScreenAction::Stay
    }

    /// The lines of the list: a heading before the active quests and before the done ones, then
    /// each quest's name, with the quest's index.
    fn list(&self) -> Vec<(Option<usize>, String)> {
        let mut lines = Vec::new();
        let mut heading = None;
        for (i, quest) in self.quests.iter().enumerate() {
            if heading != Some(quest.active) {
                heading = Some(quest.active);
                let text = if quest.active { T::ACTIVE } else { T::DONE };
                lines.push((None, ui(text)));
            }
            // A failed quest (an escort's death) is among the finished ones, marked so.
            let name = if quest.failed {
                ui_with(T::FAILED, &[("name", Arg::text(quest.name.as_str()))])
            } else {
                quest.name.clone()
            };
            lines.push((Some(i), name));
        }
        lines
    }

    /// The selected quest's details, wrapped to `width`: what it asks, how far it has got, a
    /// gap, and who gave it in their words (at most [`WORDS`] lines).
    fn details(&self, width: i32) -> Vec<(String, bool)> {
        let Some(quest) = self.quests.get(self.selected) else {
            return Vec::new();
        };
        let mut lines: Vec<(String, bool)> = Vec::new();
        lines.extend(wrap(&quest.objective, width).into_iter().map(|l| (l, true)));
        lines.extend(wrap(&quest.status, width).into_iter().map(|l| (l, true)));
        if quest.words.is_empty() {
            return lines;
        }
        lines.push((String::new(), false));
        let mut said = wrap(&quest.words, width);
        if said.len() > WORDS {
            said.truncate(WORDS);
            if let Some(last) = said.last_mut() {
                last.push_str(" …");
            }
        }
        lines.extend(said.into_iter().map(|l| (l, false)));
        lines
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        let width = super::info_tabs::panel_width(WIDTH).min(console.cols() as i32);
        let inner = width - 4;
        let list = self.list();
        let details = self.details(inner);
        // Rows: margin, the list (or a line saying there is none), a gap, the details, a gap,
        // the footer, the frame.
        let body = list.len().max(1) as i32 + 1 + details.len() as i32;
        let panel = Panel::new(console, &format!(" {} ", ui(T::TITLE)), width, body + 5);
        info_tabs_line(console, &panel);
        let x = panel.inner_x();
        let fits = |y: i32| y < panel.y + panel.h - 2;
        let mut y = panel.y + 2;
        if list.is_empty() && fits(y) {
            console.print_in(x, y, &ui(T::NONE), TEXT_DIM, inner);
            y += 1;
        }
        // A list taller than the panel scrolls to keep the selection in view.
        let room = (panel.h - 6 - details.len() as i32).max(1) as usize;
        let at = list.iter().position(|(i, _)| *i == Some(self.selected));
        let first = at.unwrap_or(0).saturating_sub(room - 1);
        for (i, text) in list.iter().skip(first).take(room) {
            if fits(y) {
                match i {
                    None => {
                        console.print(x, y, text, TEXT_DIM);
                    }
                    Some(i) => {
                        let selected = *i == self.selected;
                        let color = if selected { ACCENT } else { TEXT };
                        console.print(x, y, if selected { ">" } else { " " }, ACCENT);
                        console.print(x + 2, y, text, color);
                    }
                }
            }
            y += 1;
        }
        y += 1;
        for (line, strong) in &details {
            if fits(y) {
                console.print(x, y, line, if *strong { TEXT } else { TEXT_DIM });
            }
            y += 1;
        }
        panel.footer(console, &self.footer(bindings));
    }

    /// The footer: the keys.
    fn footer(&self, bindings: &Bindings) -> String {
        let close = match (bindings.keys_of(KeyCommand::Quests).first()).map(|k| k.display()) {
            Some(own) => ui_with(T::CLOSE_OWN, &[("own", Arg::text(own))]),
            None => ui(T::CLOSE),
        };
        let choose = ui_with(T::CHOOSE, &[("keys", Arg::text(HINTS.up_down()))]);
        format!("{choose}   {close}")
    }
}

/// The info pages' tab line on the panel's bottom border.
fn info_tabs_line(console: &mut Console, panel: &Panel) {
    super::info_tabs::draw_tabs(console, panel, ScreenName::Quests);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::KeyBinding;
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;
    use std::sync::Arc;

    /// The showcase beside the old hermit, with the rats taken up and the apples' quest done.
    fn with_quests() -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let mut world = World::new(content, "showcase", None).expect("run");
        let walk = "move:N*3 open:N move:N*2 move:E*67 open:S move:S*4 move:SE*3 \
                    ask:SE:quest-rats";
        for action in parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        world
    }

    fn text(console: &Console) -> String {
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn drawn(screen: &QuestScreen, cols: u32, rows: u32) -> String {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, &Bindings::default());
        text(&console)
    }

    fn typed(key: &str) -> Press {
        Press {
            binding: KeyBinding::from_text(key),
            ..Press::typed(key.chars().next().expect("a key"))
        }
    }

    #[test]
    fn it_lists_the_quests_and_shows_the_selected_ones_details() {
        let world = with_quests();
        let mut screen = QuestScreen::new(Some(&world.perception()));
        // The showcase's errand first (#2714), with no giver's words.
        let shown = drawn(&screen, 80, 30);
        assert!(shown.contains("> Your errand"), "{shown}");
        assert!(shown.contains("You have not found Stonebiter."), "{shown}");
        assert!(!shown.contains("The old hermit:"), "{shown}");
        screen.handle(&Press::nav(Nav::Down), &Bindings::default());
        let shown = drawn(&screen, 80, 30);
        for expected in [
            " Quests ",
            "Active",
            "> Rats in the arena",
            "The old hermit wants you to kill 3 giant rats in the Arena.",
            "0 / 3 killed.",
            "The old hermit: \"Here we don't fight.",
            "↑↓ choose   q or Esc close",
            "6 Qst",
        ] {
            assert!(shown.contains(expected), "{expected:?} in\n{shown}");
        }
        assert!(!shown.contains("Done"), "nothing done yet:\n{shown}");
    }

    #[test]
    fn keys_choose_and_close() {
        let world = with_quests();
        let b = Bindings::default();
        let mut screen = QuestScreen::new(Some(&world.perception()));
        assert_eq!(
            screen.handle(&Press::nav(Nav::Down), &b),
            ScreenAction::Stay
        );
        assert_eq!(screen.selected, 1, "the errand, then the quest");
        screen.handle(&Press::nav(Nav::Down), &b);
        assert_eq!(screen.selected, 0, "the list wraps");
        assert_eq!(screen.handle(&typed("q"), &b), ScreenAction::Close);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back), &b),
            ScreenAction::Close
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter), &b),
            ScreenAction::Close
        );
    }

    #[test]
    fn done_quests_follow_the_active_ones() {
        let world = with_quests();
        let mut quests = QuestScreen::new(Some(&world.perception())).quests;
        let mut done = quests[0].clone();
        (done.name, done.active, done.status) = ("Three apples".into(), false, "Done.".into());
        quests.push(done);
        let mut failed = quests[0].clone();
        (failed.name, failed.active, failed.failed) = ("Eadgyth".into(), false, true);
        failed.status = "Failed: Eadgyth is dead.".into();
        quests.push(failed);
        let b = Bindings::default();
        let mut screen = QuestScreen {
            quests,
            selected: 0,
        };
        let shown = drawn(&screen, 80, 30);
        let at = |what: &str| {
            shown
                .find(what)
                .unwrap_or_else(|| panic!("{what:?}:\n{shown}"))
        };
        assert!(at("Active") < at("Rats in the arena"));
        assert!(at("Rats in the arena") < at("Done"));
        assert!(at("Done") < at("Three apples"));
        // Past the errand and the hermit's quest.
        screen.handle(&Press::nav(Nav::Down), &b);
        screen.handle(&Press::nav(Nav::Down), &b);
        let shown = drawn(&screen, 80, 30);
        assert!(shown.contains("> Three apples"), "{shown}");
        assert!(at("Three apples") < at("Eadgyth (failed)"));
        screen.handle(&Press::nav(Nav::Down), &b);
        let shown = drawn(&screen, 80, 30);
        assert!(shown.contains("Failed: Eadgyth is dead."), "{shown}");
        assert!(shown.contains("↑↓ choose   q or Esc close"), "{shown}");
    }

    #[test]
    fn many_quests_scroll_within_the_panel() {
        // No cap on active quests: a long log keeps the selection in view and its frame whole.
        let world = with_quests();
        let one = QuestScreen::new(Some(&world.perception())).quests[0].clone();
        let quests: Vec<Logged> = (0..60)
            .map(|i| Logged {
                name: format!("Errand {i}"),
                active: i < 40,
                ..one.clone()
            })
            .collect();
        let b = Bindings::default();
        let mut screen = QuestScreen {
            quests,
            selected: 0,
        };
        for _ in 0..55 {
            screen.handle(&Press::nav(Nav::Down), &b);
        }
        for (cols, rows) in [(80, 30), (80, 24), (48, 12), (30, 8)] {
            let shown = drawn(&screen, cols, rows);
            assert_eq!(shown.lines().count(), rows as usize);
            if rows >= 24 {
                assert!(shown.contains("> Errand 55"), "{shown}");
                assert!(
                    !shown.contains("  Errand 0 "),
                    "scrolled past the first:\n{shown}"
                );
            }
        }
        screen.handle(&Press::nav(Nav::Up), &b);
        assert_eq!(screen.selected, 54);
    }

    #[test]
    fn it_draws_in_small_consoles() {
        let world = with_quests();
        let screen = QuestScreen::new(Some(&world.perception()));
        for (cols, rows) in [(48, 12), (30, 8), (5, 3), (0, 0)] {
            let shown = drawn(&screen, cols, rows);
            assert_eq!(shown.lines().count().max(1), (rows as usize).max(1));
        }
        let none = QuestScreen::new(None);
        assert!(drawn(&none, 80, 30).contains("You have taken up no quests."));
    }
}
