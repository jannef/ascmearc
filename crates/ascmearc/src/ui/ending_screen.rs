//! The end screen: the run ended by an ending (`World::ending`, docs/design/first-victory.md
//! §5.5), victory or loss. One screen for every ending, in the death screen's frame (a frosted
//! panel over the world as the player left it, with no burning): a heading by the row's
//! `outcome` ("Victory", "Your road ends"), the row's `title`, its `coda` if it has one, and the
//! facts of the epitaph in the death screen's form (name, race and class, age, the date, the
//! turns, the level); the character's save is already gone.
//!
//! It opens by itself when the run ends so (`screens::on_ending`), and takes every key press:
//! Enter or Esc returns to the main menu (fixed keys). There is no "keep playing". It is read
//! from the perception snapshot, which carries the ending once it has happened; the row's words
//! are its lines of data (`ending:<id>.<field>`), said in the language shown.

use super::death_screen::date;
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{MenuChoice, ScreenAction};
use super::text::{data_line, ending_screen as T, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use crate::settings::Clock;
use ascmearc_core::content::EndingOutcome;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::time::GameTime;

/// The width the screen's text is wrapped to.
const TEXT_W: i32 = 44;

#[derive(Debug)]
pub struct EndingScreen {
    /// "Victory" or "Your road ends", by the row's `outcome`.
    heading: String,
    /// The row's `title` ("The road home").
    title: String,
    /// The row's `coda`, if it has one.
    coda: Option<String>,
    /// The epitaph's facts, in order; the empty one is the date and time.
    lines: Vec<String>,
    /// When the run ended (the clock setting decides how the time is written).
    when: Option<GameTime>,
    /// The character went into the graveyard's list (`graveyard.rs`, written by
    /// `screens::on_ending`): a loss is listed there, a victory is not.
    pub remembered: bool,
}

impl EndingScreen {
    /// The screen for the run's ending; `None` (a run still going, or none) shows that nothing
    /// has ended.
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let ended = view.and_then(|v| {
            let ending = v.ending()?;
            Some((v, ending, v.content().ending(&ending.id)?))
        });
        let Some((view, ending, row)) = ended else {
            return Self {
                heading: ui(T::NOTHING),
                title: String::new(),
                coda: None,
                lines: Vec::new(),
                when: None,
                remembered: false,
            };
        };
        let heading = ui(match row.outcome {
            EndingOutcome::Victory => T::VICTORY,
            EndingOutcome::Loss => T::LOSS,
        });
        let content = view.content();
        let mut lines = Vec::new();
        if let Some(c) = view.character() {
            let name = c.titled_name(content);
            lines.push(ui_with(T::NAME, &[("name", Arg::text(name))]));
            let args = [
                ("race", content.race_phrase(&c.spec.race).into()),
                ("class", content.class_phrase(&c.spec.class).into()),
            ];
            lines.push(ui_with(T::RACE_CLASS, &args));
            let age = Arg::Number(i64::from(c.age_on(ending.time)));
            lines.push(ui_with(T::AGED, &[("age", age)]));
        }
        lines.extend([
            String::new(),
            ui_with(T::TURNS, &[("n", Arg::Number(ending.turn as i64))]),
            ui_with(
                T::LEVEL,
                &[("level", Arg::Number(i64::from(view.own_experience().level)))],
            ),
        ]);
        Self {
            heading,
            title: data_line(row.line("title")),
            coda: row.coda.as_ref().map(|_| data_line(row.line("coda"))),
            lines,
            when: Some(ending.time),
            remembered: false,
        }
    }

    /// Applies a key press: Enter or Esc leaves the run for the main menu.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Enter | Nav::Back => ScreenAction::Choose(MenuChoice::LeaveRun),
            _ => ScreenAction::Stay,
        }
    }

    /// The rows of text under the title, wrapped: the coda and a gap (if any), then the
    /// epitaph's facts (the empty line the date and time).
    fn body(&self, clock: Clock) -> Vec<String> {
        let mut rows = Vec::new();
        // The epilogue goes here, before the coda (V3, docs/design/first-victory.md §7).
        if let Some(coda) = &self.coda {
            rows.extend(wrap(coda, TEXT_W));
            rows.push(String::new());
        }
        let facts = self.lines.iter().map(|line| match &self.when {
            Some(time) if line.is_empty() => {
                let args = [
                    ("date", Arg::text(date(*time))),
                    ("time", Arg::text(clock.format(*time))),
                ];
                ui_with(T::WHEN, &args)
            }
            _ => line.clone(),
        });
        rows.extend(facts.flat_map(|l| wrap(&l, TEXT_W)));
        rows
    }

    pub fn draw(&self, console: &mut Console, clock: Clock) {
        let w = 52;
        let body = self.body(clock);
        let title = wrap(&self.title, TEXT_W);
        // Rows: margin, the heading and its rule, a gap, the title, a gap, the body, a gap, the
        // save's fate, a gap, the footer, frame; the graveyard's line under the save's fate if
        // it lists them.
        let h = 10 + (title.len() + body.len()) as i32 + i32::from(self.remembered) + 1;
        let panel = Panel::new(console, "", w, h);
        // Frosted glass over the world where the run ended (`frosted.rs`).
        panel.glaze(console);
        let cx = |text: &str| panel.x + (panel.w - text.chars().count() as i32) / 2;
        // Rows from the footer's down would draw over it, or the frame, of a panel cut short.
        let fits = |y: i32| y < panel.y + panel.h - 2;
        let mut y = panel.y + 2;
        let print = |console: &mut Console, y: i32, text: &str, color| {
            if fits(y) {
                console.print(cx(text), y, text, color);
            }
        };
        print(console, y, &self.heading, ACCENT);
        y += 1;
        let rule = "═".repeat(self.heading.chars().count());
        print(console, y, &rule, TEXT_DIM);
        y += 2;
        for line in &title {
            print(console, y, line, ACCENT);
            y += 1;
        }
        y += 1;
        for line in &body {
            print(console, y, line, TEXT);
            y += 1;
        }
        y += 1;
        print(console, y, &ui(T::RUN_OVER), TEXT_DIM);
        if self.remembered {
            print(console, y + 1, &ui(T::REMEMBERED), TEXT_DIM);
        }
        let footer = ui_with(T::FOOTER, &[("confirm", Arg::text(HINTS.confirm))]);
        panel.footer(console, &footer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use std::sync::Arc;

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

    /// The quarry run, ended at the cart road by `actions` (the showcase's ending place).
    fn ended(actions: &str) -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let mut w = World::new(content, "quarry", None).expect("world");
        for action in ascmearc_core::action::parse_actions(actions).expect("actions") {
            w.apply(&action);
        }
        assert!(w.ending().is_some(), "the run ended");
        w
    }

    fn drawn(w: &World) -> (EndingScreen, String) {
        let screen = EndingScreen::new(Some(&w.perception()));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console, Clock::H24);
        let shown = text(&console);
        (screen, shown)
    }

    #[test]
    fn a_loss_says_the_road_ends_and_its_title() {
        let (mut screen, shown) = drawn(&ended("move:W move:W*4 depart"));
        assert!(shown.contains("Your road ends"), "{shown}");
        assert!(shown.contains("The cart road"), "{shown}");
        assert!(shown.contains("You had reached level"), "{shown}");
        assert!(shown.contains("its save is gone"), "{shown}");
        assert!(!shown.contains("Victory"), "{shown}");
        // Enter or Esc leaves the run; nothing else does.
        assert_eq!(screen.handle(&Press::nav(Nav::Down)), ScreenAction::Stay);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter)),
            ScreenAction::Choose(MenuChoice::LeaveRun)
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back)),
            ScreenAction::Choose(MenuChoice::LeaveRun)
        );
    }

    #[test]
    fn a_victory_says_so_with_its_coda() {
        let (_, shown) = drawn(&ended("move:W pickup move:W*4 depart"));
        assert!(shown.contains("Victory"), "{shown}");
        assert!(shown.contains("Stonebiter's road"), "{shown}");
        assert!(shown.contains("The quarry walls stay notched"), "{shown}");
    }

    #[test]
    fn a_run_still_going_has_not_ended() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let w = World::new(content, "quarry", None).expect("world");
        let (_, shown) = drawn(&w);
        assert!(shown.contains("Nothing has ended."), "{shown}");
    }
}
