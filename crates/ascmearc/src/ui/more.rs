//! `--more--`: this turn's messages in the message line, ADOM-style.
//!
//! The messages logged since the player last acted ([`Game::unread`]: since the run began, for
//! a new run) run on one after another in the message line's rows, wrapped at word boundaries
//! (a word longer than a row is split where the row ends). When they need more rows than the
//! message line has, they show a page at a time: every page but the last ends with `--more--`,
//! and the input mode waits ([`InputMode::More`], set by [`wait`]) for the `Context::More`
//! commands: `MoreNext` (Space or Enter) shows the next page, `MoreSkip` (no default key) or Esc
//! skips the rest. Meanwhile no other key acts, and a held key's repeats never turn a page
//! (`input::Gameplay::press`). A screen open over the run keeps its keys: `--more--` waits
//! beneath it. Once the last page shows (or the rest was skipped), play goes on and the line
//! keeps the end of this turn's messages; rows they leave free show earlier messages, each from a
//! row of its own and whole, or not at all (one too long for all the rows shows its end).
//!
//! What was noted while a long action went on without stopping it (`Entry::passing`: a calm
//! sound, chatter) is not paged: the line passes over it by itself, showing it, as it
//! shows earlier messages, in the rows this turn's other messages leave free, and the message
//! history keeps it. What stops the work, and the work's own lines, page and wait as usual.
//!
//! A turn that left the player hungrier ([`Game::hunger_stop`]) waits at its
//! last page too, however little it said, so the news cannot scroll past.
//!
//! Presentation only: the rules, replays, and dumps never see pages. The whole log is on the
//! message history screen (`ui::messages_screen`).

use super::text::{more as T, ui};
use super::{ACCENT, MESSAGE_ROWS, TEXT, TEXT_DIM, message_text};
use crate::client::watch::{Seen, Tracked};
use crate::game::Game;
use crate::input::pointer::key_bound;
use crate::input::{Bindings, InputMode, KeyCommand};
use crate::render::console::Console;
use std::collections::VecDeque;

/// What ends every page of this turn's messages but the last.
fn more() -> String {
    ui(T::MORE)
}

/// `texts` run on one after another in lines of at most `width` cells, split at word
/// boundaries (a word longer than a line where the line ends), in pages of `rows` lines. Every
/// page but the last leaves room on its last line for ` --more--`, and so does the last if
/// `last_waits`. No pages for no text.
pub fn pages(texts: &[String], width: usize, rows: usize, last_waits: bool) -> Vec<Vec<String>> {
    let (width, rows) = (width.max(1), rows.max(1));
    let narrow = width.saturating_sub(more().chars().count() + 1).max(1);
    let mut words: VecDeque<String> = (texts.iter())
        .flat_map(|text| text.split_whitespace())
        .map(String::from)
        .collect();
    let (mut pages, mut page) = (Vec::new(), Vec::new());
    while !words.is_empty() {
        // A page's last line is cut short for `--more--` when more is left than it holds, and
        // so is the very last line when it waits too.
        let last_row = page.len() + 1 == rows;
        let fit = fits(&words, width);
        let room = if (last_row && !fit) || (last_waits && fit) {
            narrow
        } else {
            width
        };
        page.push(take_line(&mut words, room));
        if page.len() == rows {
            pages.push(std::mem::take(&mut page));
        }
    }
    if !page.is_empty() {
        pages.push(page);
    }
    pages
}

/// `text` in lines of at most `width` cells, split as [`pages`] splits them (the message
/// history's lines).
pub(super) fn lines(text: &str, width: usize) -> Vec<String> {
    let mut words: VecDeque<String> = text.split_whitespace().map(String::from).collect();
    let mut lines = Vec::new();
    while !words.is_empty() {
        lines.push(take_line(&mut words, width.max(1)));
    }
    lines
}

/// Whether all of `words` fit on one line of `width` cells.
fn fits(words: &VecDeque<String>, width: usize) -> bool {
    let cells: usize = words.iter().map(|w| w.chars().count()).sum();
    cells + words.len().saturating_sub(1) <= width
}

/// Takes the words of the next line of at most `width` cells off the front of `words`: as many
/// whole words as fit, or the start of a word too long for any line.
fn take_line(words: &mut VecDeque<String>, width: usize) -> String {
    let mut line = String::new();
    while let Some(word) = words.front_mut() {
        let (used, len) = (line.chars().count(), word.chars().count());
        if line.is_empty() && len > width {
            line = word.chars().take(width).collect();
            *word = word.chars().skip(width).collect();
            break;
        }
        if !line.is_empty() && used + 1 + len > width {
            break;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        words.pop_front();
    }
    line
}

/// Cells a message line may take in a console `cols` wide: a margin on either side.
fn width(cols: u32) -> usize {
    (cols as usize).saturating_sub(2)
}

/// This turn's messages in the message line's pages, for a console `cols` wide, with the keys
/// they name as bound.
fn turn_pages(game: &Game, cols: u32, bindings: &Bindings) -> Vec<Vec<String>> {
    let texts: Vec<String> = (game.unread().iter())
        .filter(|msg| !msg.passing)
        .map(|msg| message_text(game.world.content(), msg, bindings))
        .collect();
    pages(&texts, width(cols), MESSAGE_ROWS as usize, game.hunger_stop)
}

/// How many pages of this turn's messages wait at `--more--` in the message line of a console
/// `cols` wide: all but the last, or all of them after a turn that left the player hungrier.
pub fn stops(game: &Game, cols: u32, bindings: &Bindings) -> usize {
    let count = turn_pages(game, cols, bindings).len();
    match game.hunger_stop {
        true => count,
        false => count.saturating_sub(1),
    }
}

/// The mode after `MoreNext` on page `page`, of the `stops` pages that wait: the next that does,
/// or play.
pub fn advance(page: usize, stops: usize) -> InputMode {
    if page + 1 < stops {
        InputMode::More(page + 1)
    } else {
        InputMode::Normal
    }
}

/// What [`wait`] remembers between frames: the turn and the console's width it last paged
/// for, and the run and the keys as it last saw them.
#[derive(Debug, Default)]
pub struct Waited {
    paged: Option<(u64, u32)>,
    watch: [Seen; 2],
}

/// Waits at `--more--` when the player's action (or the run's start) logged more than the
/// message line shows at once: the first page, from plain play only (aiming or look mode that a
/// dev flag started in keeps its mode). When the window changes size, the page follows the new
/// layout.
pub(crate) fn wait(
    game: &Tracked<Game>,
    cols: u32,
    bindings: &Tracked<Bindings>,
    mode: &mut Tracked<InputMode>,
    waited: &mut Waited,
) {
    let new_run = waited.watch[0].changed(game.made());
    let bindings_changed = waited.watch[1].changed(bindings.revision());
    let key = (game.applied, cols);
    let turn = new_run || waited.paged.map(|(applied, _)| applied) != Some(game.applied);
    if !turn && waited.paged == Some(key) && !bindings_changed {
        return;
    }
    waited.paged = Some(key);
    let stops = stops(game, cols, bindings);
    let next = match **mode {
        InputMode::Normal | InputMode::Point(_) | InputMode::More(_) if turn && stops > 0 => {
            InputMode::More(0)
        }
        InputMode::More(_) if turn || stops == 0 => InputMode::Normal,
        InputMode::More(page) => InputMode::More(page.min(stops - 1)),
        other => other,
    };
    if **mode != next {
        **mode = next;
    }
}

/// Draws the message line in play: at `--more--` the page waited at, `--more--` after it;
/// otherwise the end of this turn's messages, earlier messages (and this turn's passed over,
/// `Entry::passing`) that fit whole in the rows they leave free, the latest lowest (dimmed once
/// they are older than the turn before).
pub(super) fn draw(console: &mut Console, game: &Game, mode: InputMode, bindings: &Bindings) {
    let rows = MESSAGE_ROWS as usize;
    let pages = turn_pages(game, console.cols(), bindings);
    if let InputMode::More(page) = mode
        && let Some(lines) = pages.get(page.min(pages.len().saturating_sub(1)))
    {
        for (row, line) in lines.iter().enumerate() {
            console.print(1, row as i32, line, TEXT);
        }
        if let Some(last) = lines.last() {
            let x = 1 + last.chars().count() as i32 + 1;
            console.print(x, lines.len() as i32 - 1, &more(), ACCENT);
        }
        let keys = bindings.keys_of(KeyCommand::MoreNext);
        if let Some(key) = keys.into_iter().find_map(key_bound) {
            let cells = 0..console.cols() as i32;
            let rows = (0..MESSAGE_ROWS).map(|y| (y, cells.clone(), key.clone()));
            console.hot.keys.extend(rows);
        }
        return;
    }
    let news: Vec<String> = pages.into_iter().flatten().collect();
    let skip = news.len().saturating_sub(rows);
    let mut shown: VecDeque<_> = (news.into_iter().skip(skip))
        .map(|line| (line, TEXT))
        .collect();
    let unread = game.unread().len();
    let log = game.world.perception().log();
    let turn = game.world.turn();
    let earlier = (log.iter().rev().enumerate())
        .filter(|(i, msg)| *i >= unread || msg.passing)
        .map(|(_, msg)| msg);
    for msg in earlier {
        let color = if msg.turn + 1 >= turn { TEXT } else { TEXT_DIM };
        let text = message_text(game.world.content(), msg, bindings);
        let wrapped = lines(&text, width(console.cols()));
        let free = rows - shown.len();
        if wrapped.len() > free && !shown.is_empty() {
            break;
        }
        for line in wrapped.into_iter().rev().take(free) {
            shown.push_front((line, color));
        }
    }
    for (row, (line, color)) in shown.iter().enumerate() {
        console.print(1, row as i32, line, *color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::World;
    use ascmearc_simulation::action::parse_actions;

    /// A showcase run after `walk` (all of it read), then `then` applied as the player's turn.
    fn game(walk: &str, then: &str) -> Game {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "showcase", None).expect("scenario starts");
        for action in parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        let mut game = Game::from_world(world, "tamsin-1".into());
        for action in parse_actions(then).expect("actions") {
            game.apply(&action);
        }
        game
    }

    /// The message line's two rows as drawn in a console `cols` wide, trimmed.
    fn line(game: &Game, mode: InputMode, cols: u32) -> Vec<String> {
        let mut console = Console::default();
        console.resize(cols, 10);
        draw(&mut console, game, mode, &Bindings::default());
        (0..MESSAGE_ROWS)
            .map(|y| {
                (0..cols as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect()
    }

    /// Beside the old hermit in the stairs nook (put there), talking with him.
    const NOOK: &str = "goto:77,17 chat:SE";

    #[test]
    fn a_short_turn_shows_below_the_message_before_it() {
        let game = game("move:N*3", "open:N");
        assert_eq!(
            line(&game, InputMode::Normal, 80),
            [
                " Welcome to Showcase. Press ? for controls.",
                " You open the door."
            ]
        );
        // A turn that says nothing leaves the last two messages, one a row.
        let game = self::game("move:N*3 open:N", "move:N");
        assert_eq!(line(&game, InputMode::Normal, 80)[1], " You open the door.");
    }

    #[test]
    fn a_long_turn_shows_a_page_with_more_then_its_end() {
        let game = game(NOOK, "ask:SE:quest-rats");
        let waits = stops(&game, 80, &Bindings::default());
        assert!(waits >= 1, "{waits}");
        let first = line(&game, InputMode::More(0), 80);
        assert!(first[0].starts_with(" The old hermit says: \"Here we don't fight."));
        assert!(first[1].ends_with(" --more--"), "{first:?}");
        assert!(first.iter().all(|l| l.chars().count() <= 80));
        // Once read (or skipped), the line keeps the end of what was said.
        let end = line(&game, InputMode::Normal, 80);
        assert!(
            end[1].ends_with("I'll know if you count wrong.\""),
            "{end:?}"
        );
        assert!(!end.iter().any(|l| l.contains(&more())));
        // A wider line takes fewer pages.
        assert!(stops(&game, 400, &Bindings::default()) < waits);
    }

    /// An earlier message shows whole, on as many rows as it takes, or not at all.
    #[test]
    fn an_earlier_message_is_never_cut() {
        let game = game("move:N*3", "open:N");
        let welcome = "Welcome to Showcase. Press ? for controls.";
        // The welcome's width and its margins; one cell less, it needs both rows.
        let cols = welcome.chars().count() as u32 + 2;
        let door = " You open the door.";
        let both = [format!(" {welcome}"), door.to_string()];
        assert_eq!(line(&game, InputMode::Normal, cols), both);
        assert_eq!(line(&game, InputMode::Normal, cols - 1), [door, ""]);
        // On its own it takes both.
        let game = self::game("move:N*3", "move:S");
        assert_eq!(
            line(&game, InputMode::Normal, cols - 1),
            [" Welcome to Showcase. Press ? for", " controls."]
        );
    }

    fn texts(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn messages_run_on_and_wrap_at_words() {
        let pages = pages(&texts(&["You hit the rat.", "The rat dies."]), 20, 2, false);
        assert_eq!(
            pages,
            vec![vec![
                "You hit the rat. The".to_string(),
                "rat dies.".to_string()
            ]]
        );
        assert!(super::pages(&[], 20, 2, false).is_empty());
    }

    #[test]
    fn more_than_the_line_holds_goes_on_pages_with_room_for_more() {
        let words = "one two three four five six seven eight nine ten eleven twelve";
        let pages = pages(&texts(&[words]), 16, 2, false);
        // Every line fits; the last line of every page but the last leaves room for ` --more--`.
        for (i, page) in pages.iter().enumerate() {
            for line in page {
                assert!(line.chars().count() <= 16, "{line:?}");
            }
            if i + 1 < pages.len() {
                let last = page.last().expect("a line");
                assert!(
                    last.chars().count() + 1 + more().chars().count() <= 16,
                    "{last:?}"
                );
                assert_eq!(page.len(), 2);
            }
        }
        // Nothing is lost or reordered.
        let all: Vec<String> = pages.concat();
        assert_eq!(all.join(" "), words);
        assert!(pages.len() > 1);
    }

    #[test]
    fn the_last_page_takes_the_whole_line() {
        // Exactly two full lines: one page, no `--more--` to make room for.
        let pages = pages(&texts(&["aaaa bbbb", "cccc dddd"]), 9, 2, false);
        assert_eq!(
            pages,
            vec![vec!["aaaa bbbb".to_string(), "cccc dddd".to_string()]]
        );
    }

    #[test]
    fn a_last_page_that_waits_leaves_room_for_more() {
        let words = ["aaaa bbbb", "cccc dddd"];
        // Too full to wait: the rest goes on a page of its own, which has room.
        let pages = pages(&texts(&words), 16, 2, true);
        for page in &pages {
            let last = page.last().expect("a line");
            assert!(
                last.chars().count() + 1 + more().chars().count() <= 16,
                "{last:?}"
            );
        }
        assert_eq!(pages.concat().join(" "), words.join(" "));
        // Nothing to say, nothing to wait at.
        assert!(super::pages(&[], 16, 2, true).is_empty());
    }

    #[test]
    fn a_word_longer_than_a_line_is_split_where_the_line_ends() {
        let pages = pages(&texts(&["abcdefghijkl"]), 5, 1, false);
        assert_eq!(pages.concat().concat(), "abcdefghijkl");
        assert!(pages.iter().flatten().all(|l| l.chars().count() <= 5));
        // Tiny lines still make progress.
        assert_eq!(
            super::pages(&texts(&["abc"]), 0, 0, false)
                .concat()
                .concat(),
            "abc"
        );
    }

    #[test]
    fn advancing_stops_at_the_last_page() {
        assert_eq!(advance(0, 2), InputMode::More(1));
        assert_eq!(advance(1, 2), InputMode::Normal);
        assert_eq!(advance(0, 1), InputMode::Normal);
        assert_eq!(advance(5, 1), InputMode::Normal);
    }
}
