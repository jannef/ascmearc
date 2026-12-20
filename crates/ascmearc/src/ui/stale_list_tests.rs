//! An object list left open while the run changes reads it again (#591): the read list stays
//! beneath the dialog that reads a grimoire, and shows what is carried and known now, so its
//! letters never name another stack (the owner's report: the next pick studied a wax candle) and
//! its marks never tell a chance that is gone. So does any screen left beneath an action.

use super::grimoire_tests::hall;
use super::screen_snapshots::{App, BASE, Case, press_keys, shown, start};

/// The hall, the player a wizard (trained in Decipher script) carrying `carry`, nothing open yet.
fn reading(carry: &str) -> App {
    let case = Case {
        scenario: "hall",
        run: true,
        ..BASE
    };
    start(&case, hall(carry, "wizard"))
}

fn said(app: &App) -> Vec<String> {
    let game = app.game();
    (game.world.messages().iter())
        .map(|m| m.display())
        .collect()
}

fn screen(app: &App) -> String {
    shown(app)
}

fn begun(app: &App) -> usize {
    (said(app).iter())
        .filter(|m| m.contains("You begin to read"))
        .count()
}

/// A cantrip learned from one of two grimoires (the read one crumbles, #1742): the list beneath is
/// read again and tells that the other would now deepen the spell (#3359), and picking it
/// asks about the deepening, not the learning.
#[test]
fn the_list_after_a_grimoire_is_read_tells_what_is_known_now() {
    let mut app = reading("[\"grimoire_of_light*2\", \"candle*3\"]");
    press_keys(&mut app, "r");
    assert!(
        screen(&app).contains("a - ? 2 grimoires of light (learning: certain)"),
        "{}",
        screen(&app)
    );
    press_keys(&mut app, "a y");
    let shown = screen(&app);
    assert!(
        shown.contains("a - ? a grimoire of light"),
        "one left: {shown}"
    );
    assert!(!shown.contains("(learning:"), "{shown}");
    assert!(shown.contains("(deepening:"), "{shown}");
    insta::assert_snapshot!("grimoire-read-list-after", shown);
    press_keys(&mut app, "a");
    let shown = screen(&app);
    let deepening = shown.contains("Deepening") && shown.contains("Light will be");
    assert!(deepening, "{shown}");
    press_keys(&mut app, "y");
    let messages = said(&app);
    assert_eq!(
        begun(&app),
        2,
        "the second reading, a deepening: {messages:?}"
    );
    assert!(
        !messages.iter().any(|m| m.contains("candle")),
        "a stale letter read the candles: {messages:?}"
    );
}

/// Presses typed after a read in the same frame never reach the list before it is read again:
/// they are dropped, so one read is made.
#[test]
fn presses_after_a_read_in_the_same_frame_are_dropped() {
    let mut app = reading("[\"grimoire_of_light\", \"candle*3\"]");
    press_keys(&mut app, "r a y a y");
    let messages = said(&app);
    assert_eq!(begun(&app), 1, "{messages:?}");
    assert!(
        !messages.iter().any(|m| m.contains("candle")),
        "{messages:?}"
    );
}

/// The character page stays beneath the pages its Skills key opens over it: a jerkin worn from
/// the equipment page shows there when it is the top again, as on a page opened afresh.
#[test]
fn the_character_page_beneath_shows_what_was_worn() {
    let mut app = reading("[\"leather_jerkin\"]");
    press_keys(&mut app, "@ A 3 c a Esc");
    let beneath = screen(&app);
    press_keys(&mut app, "Esc @");
    assert_eq!(beneath, screen(&app));
}
