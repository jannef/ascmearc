//! The end screen: the run ended by an ending (`World::ending`, docs/design/first-victory.md
//! §5.5), victory or loss. One screen for every ending, in the death screen's frame (a frosted
//! panel over the world as the player left it, with no burning): a heading by the row's
//! `outcome` ("Victory", "Your road ends"), the row's `title`, the epilogue's paragraphs (§7, set
//! as the story screen sets them), its `coda` if it has one, and the facts of the epitaph in the
//! death screen's form (name, race and class, age, the date, the turns, the level, the score); the
//! character's save is already gone.
//!
//! It opens by itself when the run ends so (`screens::on_ending`), and takes every key press:
//! Enter or Esc returns to the main menu (fixed keys); up and down scroll what is under the
//! heading when the console is too short for it (the story screen's way). There is no "keep
//! playing". It is read from the perception snapshot, which carries the ending and its epilogue
//! once it has happened; the row's words are its lines of data (`ending:<id>.<field>`), said in
//! the language shown.

use super::death_screen::date;
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{MenuChoice, ScreenAction};
use super::text::{data_line, ending_screen as T, ui, ui_msg, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use crate::settings::Clock;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::EndingOutcome;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::time::GameTime;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The width the screen's text is wrapped to.
const TEXT_W: i32 = 44;
/// The panel's width.
const PANEL_W: i32 = 52;
/// Rows of the panel besides the scrolled ones: frame, margin, the heading and its rule, a gap
/// above them; a gap, the footer, and the frame below.
const EXTRA: i32 = 8;

#[derive(Debug)]
pub struct EndingScreen {
    /// "Victory" or "Your road ends", by the row's `outcome`.
    heading: String,
    /// The row's `title` ("The road home").
    title: String,
    /// The epilogue's paragraphs; empty for a run that told none.
    epilogue: Vec<String>,
    /// The row's `coda`, if it has one.
    coda: Option<String>,
    /// The epitaph's facts, in order; the empty one is the date and time.
    lines: Vec<String>,
    /// When the run ended (the clock setting decides how the time is written).
    when: Option<GameTime>,
    /// The character went into the graveyard's list (`graveyard.rs`, written by
    /// `screens::on_ending`): a loss is listed there, a victory is not.
    pub remembered: bool,
    /// Rows scrolled down from the top.
    first: usize,
    /// The furthest it scrolls, as last drawn: drawing knows the console, presses do not.
    last: AtomicUsize,
}

/// One row under the heading: its text, its colour, and whether it is centred (else set from
/// the text's left edge, as the epilogue's paragraphs are).
type Row = (String, Rgb, bool);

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
                epilogue: Vec::new(),
                coda: None,
                lines: Vec::new(),
                when: None,
                remembered: false,
                first: 0,
                last: AtomicUsize::new(0),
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
                (
                    "race",
                    content.species_phrase(&c.species_id(content)).into(),
                ),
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
        if let Some(score) = view.own_score() {
            let score = Arg::Number(i64::from(score));
            lines.push(ui_with(T::SCORE, &[("score", score)]));
        }
        Self {
            heading,
            title: data_line(row.line("title")),
            epilogue: view.epilogue().into_iter().map(ui_msg).collect(),
            coda: row.coda.as_ref().map(|_| data_line(row.line("coda"))),
            lines,
            when: Some(ending.time),
            remembered: false,
            first: 0,
            last: AtomicUsize::new(0),
        }
    }

    /// Applies a key press: up and down scroll a row; Enter or Esc leaves the run for the main
    /// menu.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Enter | Nav::Back => return ScreenAction::Choose(MenuChoice::LeaveRun),
            Nav::Up => self.first = self.first.saturating_sub(1),
            Nav::Down => self.first = (self.first + 1).min(self.last.load(Ordering::Relaxed)),
            _ => {}
        }
        ScreenAction::Stay
    }

    /// The rows under the heading, wrapped: the title, the epilogue's paragraphs (a blank row
    /// between), the coda, the epitaph's facts (the empty line the date and time), and the
    /// save's fate, a gap between each part.
    fn rows(&self, clock: Clock) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let centred = |rows: &mut Vec<Row>, text: &str, color| {
            rows.extend(wrap(text, TEXT_W).into_iter().map(|l| (l, color, true)));
        };
        let gap = |rows: &mut Vec<Row>| rows.push((String::new(), TEXT, true));
        centred(&mut rows, &self.title, ACCENT);
        gap(&mut rows);
        for (i, paragraph) in self.epilogue.iter().enumerate() {
            if i > 0 {
                gap(&mut rows);
            }
            rows.extend(
                wrap(paragraph, TEXT_W)
                    .into_iter()
                    .map(|l| (l, TEXT, false)),
            );
        }
        if !self.epilogue.is_empty() {
            gap(&mut rows);
        }
        if let Some(coda) = &self.coda {
            centred(&mut rows, coda, TEXT);
            gap(&mut rows);
        }
        for line in &self.lines {
            let line = match &self.when {
                Some(time) if line.is_empty() => {
                    let args = [
                        ("date", Arg::text(date(*time))),
                        ("time", Arg::text(clock.format(*time))),
                    ];
                    ui_with(T::WHEN, &args)
                }
                _ => line.clone(),
            };
            centred(&mut rows, &line, TEXT);
        }
        gap(&mut rows);
        centred(&mut rows, &ui(T::RUN_OVER), TEXT_DIM);
        if self.remembered {
            centred(&mut rows, &ui(T::REMEMBERED), TEXT_DIM);
        }
        rows
    }

    pub fn draw(&self, console: &mut Console, clock: Clock) {
        let rows = self.rows(clock);
        let panel = Panel::new(console, "", PANEL_W, rows.len() as i32 + EXTRA);
        // Frosted glass over the world where the run ended (`frosted.rs`).
        panel.glaze(console);
        let cx = |text: &str| panel.x + (panel.w - text.chars().count() as i32) / 2;
        let left = panel.x + (panel.w - TEXT_W) / 2;
        let y = panel.y + 2;
        // The heading stays; what is under it scrolls in the rows the console leaves.
        console.print(cx(&self.heading), y, &self.heading, ACCENT);
        let rule = "═".repeat(self.heading.chars().count());
        console.print(cx(&rule), y + 1, &rule, TEXT_DIM);
        let shown = (panel.h - EXTRA).max(0) as usize;
        let last = rows.len().saturating_sub(shown);
        self.last.store(last, Ordering::Relaxed);
        let first = self.first.min(last);
        let top = y + 3;
        let rows_shown = rows.iter().skip(first).take(shown);
        for ((text, color, centre), y) in rows_shown.zip(top..) {
            let x = if *centre { cx(text) } else { left };
            console.print(x, y, text, *color);
        }
        let arrow_x = panel.x + panel.w - 3;
        if first > 0 {
            console.print(arrow_x, top, "↑", TEXT_DIM);
        }
        if first < last {
            console.print(arrow_x, top + shown as i32 - 1, "↓", TEXT_DIM);
        }
        let leave = ui_with(T::FOOTER, &[("confirm", Arg::text(HINTS.confirm))]);
        let footer = if last > 0 {
            let up_down = Arg::text(HINTS.up_down());
            format!("{}   {leave}", ui_with(T::SCROLL, &[("up_down", up_down)]))
        } else {
            leave
        };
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
        let shown = draw_at(&screen, 80, 40);
        (screen, shown)
    }

    fn draw_at(screen: &EndingScreen, cols: u32, rows: u32) -> String {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, Clock::H24);
        text(&console)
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
    fn the_epilogue_is_told_before_the_coda_and_the_facts() {
        let (_, shown) = drawn(&ended("move:W pickup move:W*4 depart"));
        let at = |s: &str| shown.find(s).unwrap_or_else(|| panic!("{s}: {shown}"));
        // The showcase's `crossing` line for Stonebiter's road, wrapped.
        assert!(at("You walked out of the quarry") < at("The quarry walls stay notched"));
        assert!(at("The quarry walls stay notched") < at("You had reached level"));
        assert!(!shown.contains("scroll"), "it fits: {shown}");
    }

    #[test]
    fn a_short_console_scrolls_under_the_heading() {
        let mut screen =
            EndingScreen::new(Some(&ended("move:W pickup move:W*4 depart").perception()));
        // The arrows beside the text, besides the footer's `↑↓`.
        let arrows = |t: &str| (t.matches('↑').count() - 1, t.matches('↓').count() - 1);
        let top = draw_at(&screen, 80, 25);
        assert!(top.contains("Victory"), "{top}");
        assert!(top.contains("scroll   Enter or Esc"), "{top}");
        assert_eq!(arrows(&top), (0, 1), "{top}");
        assert!(!top.contains("its save is gone"), "{top}");
        for _ in 0..40 {
            assert_eq!(screen.handle(&Press::nav(Nav::Down)), ScreenAction::Stay);
        }
        let bottom = draw_at(&screen, 80, 25);
        assert!(bottom.contains("Victory"), "the heading stays: {bottom}");
        assert!(bottom.contains("its save is gone"), "{bottom}");
        assert_eq!(arrows(&bottom), (1, 0), "{bottom}");
        // At the end, one row up shows the arrow down again.
        screen.handle(&Press::nav(Nav::Up));
        assert_eq!(arrows(&draw_at(&screen, 80, 25)), (1, 1));
    }

    #[test]
    fn a_run_still_going_has_not_ended() {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let w = World::new(content, "quarry", None).expect("world");
        let (_, shown) = drawn(&w);
        assert!(shown.contains("Nothing has ended."), "{shown}");
    }
}
