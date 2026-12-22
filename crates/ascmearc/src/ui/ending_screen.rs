//! The end screen: the run ended by an ending (`World::ending`),
//! victory or loss. One screen for every ending, in the death screen's frame (a frosted
//! panel over the world as the player left it, with no burning): a heading by the row's
//! `outcome` ("Victory", "Your road ends"), the row's `title`, the epilogue's paragraphs (set
//! as the story screen sets them), its `coda` if it has one, and the facts of the epitaph in the
//! death screen's form (name, race and class, age, the date, the turns, the level, the score); the
//! character's save is already gone.
//!
//! It opens by itself when the run ends so (`screens::on_end`), and takes every key press:
//! Enter or Esc returns to the main menu (fixed keys); up and down scroll what is under the
//! heading when the console is too short for it (the story screen's way). There is no "keep
//! playing". It is read from the perception snapshot, which carries the ending and its epilogue
//! once it has happened; the row's words are its lines of data (`ending:<id>.<field>`), said in
//! the language shown.

use super::death_screen::date;
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{MenuChoice, ScreenAction, ScreenName};
use super::scroll::{Line, Scroll};
use super::text::{data_line, death_screen as D, ending_screen as T, ui, ui_msg, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use crate::settings::Clock;
use ascmearc_core::content::EndingOutcome;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::time::GameTime;

/// The width the screen's text is wrapped to.
const TEXT_W: i32 = 44;
/// The panel's width.
const PANEL_W: i32 = 52;
/// Rows of the panel besides the scrolled ones: frame, margin, the heading and its rule, a gap
/// above them; a gap, the footer, and the frame below.
const EXTRA: i32 = 8;

/// A piece of what is under the heading, before it is wrapped.
#[derive(Debug)]
pub(super) enum Part {
    /// A centred line.
    Line(String),
    /// The ending's title, centred.
    Title(String),
    /// A paragraph, set from the text's left edge.
    Paragraph(String),
    /// When the run ended (the clock setting decides how the time is written).
    When(GameTime),
    Gap,
}

/// The screen of a run's end: a death ([`Self::death`], `death_screen.rs`) or an ending.
#[derive(Debug)]
pub struct EndScreen {
    pub name: ScreenName,
    heading: String,
    parts: Vec<Part>,
    /// The character went into the graveyard's list (`graveyard.rs`, written by
    /// `screens::on_end`): a death or a loss is listed there, a victory is not.
    pub remembered: bool,
    scroll: Scroll,
}

impl EndScreen {
    pub(super) fn new(name: ScreenName, heading: String, parts: Vec<Part>) -> Self {
        Self {
            name,
            heading,
            parts,
            remembered: false,
            scroll: Scroll::default(),
        }
    }

    /// The screen for the run's ending; `None` (a run still going, or none) shows that nothing
    /// has ended.
    pub fn ending(view: Option<&PerceptionView<'_>>) -> Self {
        let ended = view.and_then(|v| {
            let ending = v.ending()?;
            Some((v, ending, v.content().ending(&ending.id)?))
        });
        let Some((view, ending, row)) = ended else {
            return Self::new(ScreenName::Ending, ui(T::NOTHING), vec![Part::Gap]);
        };
        let heading = ui(match row.outcome {
            EndingOutcome::Victory => T::VICTORY,
            EndingOutcome::Loss => T::LOSS,
        });
        let content = view.content();
        let mut parts = vec![Part::Title(data_line(row.line("title"))), Part::Gap];
        for paragraph in view.epilogue() {
            parts.extend([Part::Paragraph(ui_msg(paragraph)), Part::Gap]);
        }
        if row.coda.is_some() {
            parts.extend([Part::Line(data_line(row.line("coda"))), Part::Gap]);
        }
        if let Some(c) = view.character() {
            let name = c.titled_name(content);
            parts.push(Part::Line(ui_with(T::NAME, &[("name", Arg::text(name))])));
            let args = [
                (
                    "race",
                    content.species_phrase(&c.species_id(content)).into(),
                ),
                ("class", content.class_phrase(&c.spec.class).into()),
            ];
            parts.push(Part::Line(ui_with(T::RACE_CLASS, &args)));
            let age = Arg::Number(i64::from(c.age_on(ending.time)));
            parts.push(Part::Line(ui_with(T::AGED, &[("age", age)])));
        }
        parts.extend(facts(view, ending.time, ending.turn));
        Self::new(ScreenName::Ending, heading, parts)
    }

    /// Applies a key press: up and down scroll a row; Enter or Esc leaves the run for the main
    /// menu.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Enter | Nav::Back => ScreenAction::Choose(MenuChoice::LeaveRun),
            Nav::Up | Nav::Down => self.scroll.press(press.nav),
            _ => ScreenAction::Stay,
        }
    }

    /// The rows under the heading, wrapped: the parts, a gap, and the save's fate.
    fn rows(&self, clock: Clock) -> Vec<Line> {
        let left = |text: &str| wrap(text, TEXT_W).into_iter().map(|l| (l, TEXT)).collect();
        let centred = |text: &str, color| -> Vec<Line> {
            let pad = |l: &str| " ".repeat((TEXT_W as usize).saturating_sub(l.chars().count()) / 2);
            (wrap(text, TEXT_W).into_iter())
                .map(|l| (pad(&l) + &l, color))
                .collect()
        };
        let gap = || vec![(String::new(), TEXT)];
        let mut rows: Vec<Line> = (self.parts.iter())
            .flat_map(|part| match part {
                Part::Line(text) => centred(text, TEXT),
                Part::Title(text) => centred(text, ACCENT),
                Part::Paragraph(text) => left(text),
                Part::When(time) => {
                    let args = [
                        ("date", Arg::text(date(*time))),
                        ("time", Arg::text(clock.format(*time))),
                    ];
                    centred(&ui_with(D::EPITAPH_WHEN, &args), TEXT)
                }
                Part::Gap => gap(),
            })
            .collect();
        rows.extend(gap());
        rows.extend(centred(&ui(D::RUN_OVER), TEXT_DIM));
        if self.remembered {
            rows.extend(centred(&ui(D::REMEMBERED), TEXT_DIM));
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
        let (top, room) = (y + 3, panel.h - EXTRA);
        self.scroll.text(console, (left, top), room, &rows);
        (self.scroll).arrows(console, panel.x + panel.w - 3, top, top + room - 1);
        let leave = ui_with(D::FOOTER, &[("confirm", Arg::text(HINTS.confirm))]);
        panel.footer(console, &self.scroll.footer(false, leave));
    }
}

/// The epitaph's facts any run ends with: when, after how many turns, the level, and the score.
pub(super) fn facts(view: &PerceptionView<'_>, time: GameTime, turn: u64) -> Vec<Part> {
    let level = i64::from(view.own_experience().level);
    let mut facts = vec![
        Part::When(time),
        Part::Line(ui_with(
            D::EPITAPH_TURNS,
            &[("n", Arg::Number(turn as i64))],
        )),
        Part::Line(ui_with(D::EPITAPH_LEVEL, &[("level", Arg::Number(level))])),
    ];
    if let Some(score) = view.own_score() {
        let score = Arg::Number(i64::from(score));
        facts.push(Part::Line(ui_with(D::EPITAPH_SCORE, &[("score", score)])));
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;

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
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "quarry", None).expect("world");
        for action in ascmearc_core::action::parse_actions(actions).expect("actions") {
            w.apply(&action);
        }
        assert!(w.ending().is_some(), "the run ended");
        w
    }

    fn drawn(w: &World) -> (EndScreen, String) {
        let screen = EndScreen::ending(Some(&w.perception()));
        let shown = draw_at(&screen, 80, 40);
        (screen, shown)
    }

    fn draw_at(screen: &EndScreen, cols: u32, rows: u32) -> String {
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
            EndScreen::ending(Some(&ended("move:W pickup move:W*4 depart").perception()));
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
        let content = crate::test_support::CONTENT.clone();
        let w = World::new(content, "quarry", None).expect("world");
        let (_, shown) = drawn(&w);
        assert!(shown.contains("Nothing has ended."), "{shown}");
    }
}
