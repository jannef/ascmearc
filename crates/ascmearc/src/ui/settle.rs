//! Text that settles (design `fx-eye-candy` 4.18): a new line in the message area shows a touch
//! brighter than its colour and settles to it over a third of a second; in the status bar, the
//! hit points or the mana that just changed do the same. It draws the eye to what changed and
//! tells nothing new: the text is the text the UI drew, only its colour eased.
//!
//! The last step of the UI's draw ([`super::draw`]), every frame: the draw writes the console
//! only when something it shows changed, and this then eases the foreground of the cells that
//! settle, keeping each one's colour as drawn ([`Settling::base`]) to come back to. On a redraw
//! it finds what is new: a message row whose text no row held before (so lines that only move
//! up a row stay as they are), while the message line shows messages and no screen is over the
//! run ([`Shown::messages`]); and the hit point or mana segment of the status bar when its
//! number changed. The first look at a run starts nothing.
//!
//! Behind `motion` (off with reduced effects): off, nothing settles and a running one ends.
//! With frozen visual time (`--freeze-time T`) what the last redraw started began at visual
//! time 0, so a capture shows its moment `T`.

use super::MESSAGE_ROWS;
use crate::game::Game;
use crate::render::console::Console;
use ascmearc_core::color::Rgb;

/// How much brighter new text starts, as a share of its colour.
const LIFT: f32 = 0.15;
/// How long it takes to settle, in seconds of visual time.
const SECONDS: f32 = 0.3;

/// What the UI's draw remembers for the settling: the message rows' texts and the player's hit
/// points and mana as last drawn, and the cells settling now.
#[derive(Debug, Default)]
pub(super) struct Settle {
    /// The message rows' texts when they last showed messages; `None` before the first.
    lines: Option<Vec<String>>,
    /// The message rows' texts at the last redraw, whatever they showed.
    rows: Vec<String>,
    /// Hit points and mana (each with its maximum) at the last redraw over a run.
    numbers: Option<[(i32, i32); 2]>,
    cells: Vec<Settling>,
}

/// A cell settling: where, its glyph and colour as drawn, and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Settling {
    x: i32,
    y: i32,
    ch: char,
    base: Rgb,
    start: f32,
}

/// What this frame's settling reads.
pub(super) struct Shown<'a> {
    pub game: Option<&'a Game>,
    /// Whether the message line shows the messages (plain play or `--more--`) with no screen
    /// over the run.
    pub messages: bool,
    /// Whether a screen is open over the run.
    pub covered: bool,
    /// Whether the UI's draw wrote the console this frame.
    pub redrew: bool,
    /// Visual time, and whether it is frozen.
    pub now: f32,
    pub frozen: bool,
    pub motion: bool,
}

/// How far above its colour settling text is `age` seconds after it began: [`LIFT`] at first,
/// eased out to none at [`SECONDS`] (quickly at first, then slower).
pub(super) fn lift(age: f32) -> f32 {
    let x = (age / SECONDS).clamp(0.0, 1.0);
    LIFT * (1.0 - x).powi(2)
}

/// `color` brightened by `lift` (0.15 is 15 percent), each channel kept within white.
fn brighten(color: Rgb, lift: f32) -> Rgb {
    let f = |c: u8| (f32::from(c) * (1.0 + lift)).round().min(255.0) as u8;
    Rgb::new(f(color.r), f(color.g), f(color.b))
}

/// One frame of the settling: on a redraw, what is new starts settling; then every settling
/// cell is written at this frame's colour, and one that has settled at its own.
pub(super) fn track(shown: &Shown, settle: &mut Settle, console: &mut Console) {
    let start = if shown.frozen { 0.0 } else { shown.now };
    if shown.redrew {
        // The draw wrote every cell anew: a cell still holding the same glyph in the same
        // colour goes on settling; any other was drawn over, and so was every cell of a message
        // row whose text changed (a line that moved up is not the line that settled there).
        let rows = message_rows(console);
        let before = std::mem::replace(&mut settle.rows, rows.clone());
        settle.cells.retain(|s| {
            let row = usize::try_from(s.y).ok().filter(|&y| y < rows.len());
            !shown.covered
                && row.is_none_or(|y| before.get(y) == Some(&rows[y]))
                && console
                    .get(s.x, s.y)
                    .is_some_and(|c| (c.ch, c.fg) == (s.ch, s.base))
        });
        if shown.frozen {
            // Frozen time shows only the last redraw's.
            settle.cells.clear();
        }
        if shown.messages {
            let lines = rows;
            if let Some(before) = settle.lines.replace(lines.clone()) {
                let new = (lines.iter().enumerate())
                    .filter(|(_, line)| !line.trim().is_empty() && !before.contains(line));
                for (y, _) in new {
                    let cols = console.cols() as i32;
                    cells_of(console, y as i32, 0, cols, start, &mut settle.cells);
                }
            }
        }
        if let Some(game) = shown.game {
            numbers(game, shown.covered, start, settle, console);
        }
    }
    if !shown.motion {
        for s in settle.cells.drain(..) {
            put_fg(console, s, s.base);
        }
        return;
    }
    settle.cells.retain(|s| {
        let lift = lift(shown.now - s.start);
        put_fg(console, *s, brighten(s.base, lift));
        lift > 0.0
    });
}

/// The status bar's hit points and mana: a segment whose number changed since the last redraw
/// starts settling, found in the bar as drawn (it may have given way to a narrow window).
fn numbers(game: &Game, covered: bool, start: f32, settle: &mut Settle, console: &Console) {
    let view = game.world.perception();
    let now = [view.own_hp(), view.own_mana()];
    let before = settle.numbers.replace(now);
    let Some(before) = before.filter(|_| !covered) else {
        return;
    };
    let y = console.rows() as i32 - 1;
    let bar = row_text(console, y, 1);
    let texts = [super::hp_text(&view), super::mp_text(&view)];
    for ((now, before), text) in now.iter().zip(before).zip(texts) {
        if now.0 != before.0
            && let Some(x) = super::segment_x(&bar, &text)
        {
            let w = text.chars().count() as i32;
            cells_of(console, y, 1 + x, 1 + x + w, start, &mut settle.cells);
        }
    }
}

/// The message rows' texts as drawn.
fn message_rows(console: &Console) -> Vec<String> {
    (0..MESSAGE_ROWS).map(|y| row_text(console, y, 0)).collect()
}

/// Row `y`'s text from column `from`, the spaces at its end trimmed.
fn row_text(console: &Console, y: i32, from: i32) -> String {
    let text: String = (from..console.cols() as i32)
        .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
        .collect();
    text.trim_end().to_string()
}

/// Starts the non-blank cells of row `y` from `x0` to before `x1` settling, each from its colour
/// as drawn, at `start`; one already settling begins again.
fn cells_of(console: &Console, y: i32, x0: i32, x1: i32, start: f32, out: &mut Vec<Settling>) {
    for x in x0..x1 {
        let Some(cell) = console.get(x, y).filter(|c| c.ch != ' ') else {
            continue;
        };
        out.retain(|s| (s.x, s.y) != (x, y));
        out.push(Settling {
            x,
            y,
            ch: cell.ch,
            base: cell.fg,
            start,
        });
    }
}

/// Writes `fg` as the colour of settling cell `s`, leaving its glyph and background.
fn put_fg(console: &mut Console, s: Settling, fg: Rgb) {
    if console.get(s.x, s.y).is_some_and(|c| c.ch == s.ch) {
        console.set_fg(s.x, s.y, fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::console::Cell;

    const TEXT: Rgb = Rgb::new(200, 100, 40);

    fn console() -> Console {
        let mut console = Console::default();
        console.resize(40, 10);
        console
    }

    fn print(console: &mut Console, lines: &[&str]) {
        console.clear();
        for (y, line) in lines.iter().enumerate() {
            console.print(1, y as i32, line, TEXT);
        }
    }

    fn frame(now: f32, redrew: bool) -> Shown<'static> {
        Shown {
            game: None,
            messages: true,
            covered: false,
            redrew,
            now,
            frozen: false,
            motion: true,
        }
    }

    fn fg(console: &Console, x: i32, y: i32) -> Rgb {
        console.get(x, y).map(|c: Cell| c.fg).unwrap()
    }

    #[test]
    fn the_lift_starts_small_and_settles_in_a_third_of_a_second() {
        assert_eq!(lift(0.0), LIFT);
        assert!(lift(0.1) < LIFT && lift(0.1) > 0.0);
        assert!(lift(0.2) < lift(0.1));
        assert_eq!(lift(SECONDS), 0.0);
        assert_eq!(lift(5.0), 0.0);
        // Within white: a bright channel is held at 255, a dark one stays dark.
        assert_eq!(brighten(Rgb::new(250, 0, 100), LIFT), Rgb::new(255, 0, 115));
    }

    #[test]
    fn a_new_line_settles_and_a_line_moving_up_does_not() {
        let (mut console, mut settle) = (console(), Settle::default());
        print(&mut console, &["You hit the rat.", ""]);
        track(&frame(1.0, true), &mut settle, &mut console);
        // The first look starts nothing.
        assert_eq!(fg(&console, 1, 0), TEXT);
        print(&mut console, &["You hit the rat.", "The rat dies."]);
        track(&frame(2.0, true), &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 0), TEXT, "the old line is as it was");
        assert_eq!(
            fg(&console, 1, 1),
            brighten(TEXT, LIFT),
            "the new one starts bright"
        );
        // Frames without a redraw ease it from the colour as drawn.
        track(&frame(2.1, false), &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 1), brighten(TEXT, lift(0.1)));
        track(&frame(2.5, false), &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 1), TEXT);
        assert!(settle.cells.is_empty());
        // The old line moves up and a new one comes: only the new one lifts.
        print(&mut console, &["The rat dies.", "You feel calm."]);
        track(&frame(3.0, true), &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 0), TEXT);
        assert_eq!(fg(&console, 1, 1), brighten(TEXT, LIFT));
    }

    #[test]
    fn a_settling_line_that_moves_up_stops_settling() {
        let (mut console, mut settle) = (console(), Settle::default());
        print(&mut console, &["", ""]);
        track(&frame(1.0, true), &mut settle, &mut console);
        // Two new lines at once, then a third within the settling time: the line that moved
        // up to the first row is old, and nothing of the line it replaced lingers on it.
        print(&mut console, &["You hit the rat.", "You miss the rat."]);
        track(&frame(2.0, true), &mut settle, &mut console);
        print(&mut console, &["You miss the rat.", "The rat dies."]);
        track(&frame(2.05, true), &mut settle, &mut console);
        for x in 1..18 {
            assert_eq!(fg(&console, x, 0), TEXT, "column {x} of the old line");
        }
    }

    #[test]
    fn motion_off_a_screen_over_the_run_and_other_prompts_settle_nothing() {
        let (mut console, mut settle) = (console(), Settle::default());
        print(&mut console, &["One.", ""]);
        track(&frame(1.0, true), &mut settle, &mut console);
        print(&mut console, &["One.", "Two."]);
        track(&frame(2.0, true), &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 1), brighten(TEXT, LIFT));
        // Motion off ends it at once, at the colour as drawn.
        let off = Shown {
            motion: false,
            ..frame(2.05, false)
        };
        track(&off, &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 1), TEXT);
        assert!(settle.cells.is_empty());
        // A look-mode description is no message: it starts nothing, and coming back to the
        // messages shown before starts nothing either.
        print(&mut console, &["A rat.", ""]);
        let look = Shown {
            messages: false,
            ..frame(3.0, true)
        };
        track(&look, &mut settle, &mut console);
        assert_eq!(fg(&console, 1, 0), TEXT);
        print(&mut console, &["One.", "Two."]);
        track(&frame(4.0, true), &mut settle, &mut console);
        assert!(settle.cells.is_empty());
        // A screen opened over a settling line takes it.
        print(&mut console, &["Two.", "Three."]);
        track(&frame(5.0, true), &mut settle, &mut console);
        assert!(!settle.cells.is_empty());
        let covered = Shown {
            messages: false,
            covered: true,
            ..frame(5.1, true)
        };
        track(&covered, &mut settle, &mut console);
        assert!(settle.cells.is_empty());
    }

    #[test]
    fn a_changed_mana_number_settles_and_the_unchanged_hit_points_do_not() {
        use crate::game::Game;
        use ascmearc_core::World;
        use ascmearc_core::action::parse_actions;
        let content = std::sync::Arc::new(ascmearc_assets::content().expect("content loads"));
        let world = World::new(content, "showcase", None).expect("scenario starts");
        let mut game = Game::from_world(world, "settle-1".into());
        let mut console = Console::default();
        console.resize(100, 10);
        let mut settle = Settle::default();
        let redraw = |console: &mut Console, settle: &mut Settle, game: &Game, now: f32| {
            console.clear();
            super::super::draw_status(console, game, 9, (Default::default(), false), "");
            let shown = Shown {
                game: Some(game),
                ..frame(now, true)
            };
            track(&shown, settle, console);
        };
        redraw(&mut console, &mut settle, &game, 1.0);
        assert!(settle.cells.is_empty(), "the first look starts nothing");
        for action in parse_actions("drain:2").expect("actions") {
            game.apply(&action);
        }
        redraw(&mut console, &mut settle, &game, 2.0);
        let view = game.world.perception();
        let bar = row_text(&console, 9, 1);
        let at = |text: &str| 1 + super::super::segment_x(&bar, text).expect("in the bar");
        let (mp, hp) = (
            at(&super::super::mp_text(&view)),
            at(&super::super::hp_text(&view)),
        );
        let drawn = super::super::TEXT;
        assert_eq!(fg(&console, mp, 9), brighten(drawn, LIFT));
        assert_eq!(fg(&console, mp + 3, 9), brighten(drawn, LIFT));
        assert_eq!(fg(&console, hp, 9), drawn);
    }

    #[test]
    fn frozen_time_shows_the_last_redraws_moment() {
        let (mut console, mut settle) = (console(), Settle::default());
        print(&mut console, &["One.", ""]);
        track(&frame(0.25, true), &mut settle, &mut console);
        print(&mut console, &["One.", "Two."]);
        let frozen = Shown {
            frozen: true,
            ..frame(0.1, true)
        };
        track(&frozen, &mut settle, &mut console);
        // It began at visual time 0, so the freeze names its age.
        assert_eq!(fg(&console, 1, 1), brighten(TEXT, lift(0.1)));
    }
}
