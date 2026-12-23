//! The mouse on the screens (`input::pointer`): not a group of cases, but every case's rows and
//! hint line tried with it, and what a click, the wheel, and a pointer lying still do. The
//! console's cells are a pixel wide and high here; `client.rs` tests them on a real layout.

use super::*;
use crate::frontend::{InputEvent, Key, PointerButton, WheelDelta};
use crate::input::KeyBinding;
use InputEvent::{PointerPressed, Wheel};

fn app(case: Case) -> App {
    let mut app = start(&case, CONTENT.clone());
    press_keys(&mut app, case.keys.unwrap_or(""));
    app
}

/// A frame with the pointer at the cell `(x, y)` in it, then `events`.
fn mouse(app: &mut App, (x, y): (i32, i32), events: &[InputEvent]) {
    let at = InputEvent::PointerMoved([x as f32 + 0.5, y as f32 + 0.5]);
    app.client.mouse(&[&[at], events].concat());
    app.update();
}

/// The cell where `words` start on the console.
fn find(app: &App, words: &str) -> (i32, i32) {
    (text(app.console()).lines().zip(0..))
        .find_map(|(line, y)| {
            line.find(words)
                .map(|x| (line[..x].chars().count() as i32, y))
        })
        .unwrap_or_else(|| panic!("no {words:?} in\n{}", text(app.console())))
}

fn click(app: &mut App, words: &str) {
    let at = find(app, words);
    mouse(app, at, &[PointerPressed(PointerButton::Primary)]);
}

fn names(app: &App) -> Vec<ScreenName> {
    app.client.screens().names()
}

/// The row selected and where every row stands.
fn rows(app: &App) -> (Option<usize>, Vec<(std::ops::Range<i32>, i32)>) {
    let rows = &app.console().hot.rows;
    let places = rows.iter().map(|row| (row.x.clone(), row.y.start));
    (rows.iter().position(|row| row.selected), places.collect())
}

/// On every screen of the cases, in English: the hint line has a key to click, and moving onto
/// any row of a list with a cursor selects that row, and moves no row from under the pointer.
#[test]
fn moving_onto_a_row_selects_it_on_every_screen() {
    let mut tried = 0;
    for case in all_cases().filter(|case| case.lang.is_none()) {
        let mut app = start(case, CONTENT.clone());
        press_keys(&mut app, case.keys.unwrap_or(""));
        if app.client.screens().is_empty() || app.console().hot.deaf {
            continue;
        }
        let screen = text(app.console());
        let named = |key: &KeyInput| matches!(key.logical_key, Key::Escape | Key::Enter);
        let hints = app.console().hot.keys.iter().any(|(.., key)| named(key));
        assert!(hints, "{}: no key to click\n{screen}", case.name);
        // As it opens, then from the list's end (↑ from the first row goes round).
        for keys in ["", "Up"] {
            press_keys(&mut app, keys);
            let (selected, places) = rows(&app);
            if selected.is_none() {
                continue;
            }
            mouse(&mut app, (0, 0), &[]);
            for (i, (x, y)) in places.iter().enumerate().rev() {
                mouse(&mut app, (x.start, *y), &[]);
                let now = rows(&app);
                assert_eq!(now, (Some(i), places.clone()), "{}\n{screen}", case.name);
                tried += 1;
            }
        }
    }
    assert!(tried > 1000, "{tried} rows");
}

#[test]
fn a_click_opens_a_row_steps_a_value_and_backs_out() {
    let mut app = app(BASE);
    click(&mut app, "Settings");
    assert_eq!(names(&app), [ScreenName::Main, ScreenName::Settings]);
    click(&mut app, "Graphics");
    let px = app.client.settings().font_px;
    // Moving onto the row selects it, which shows the arrows of its value.
    let at = find(&app, "Font size");
    mouse(&mut app, at, &[]);
    click(&mut app, "< ");
    assert_eq!(app.client.settings().font_px, px - 1);
    let (x, y) = find(&app, "px >");
    mouse(
        &mut app,
        (x + 3, y),
        &[PointerPressed(PointerButton::Primary)],
    );
    assert_eq!(app.client.settings().font_px, px);
    click(&mut app, "Esc back");
    mouse(
        &mut app,
        (0, 0),
        &[PointerPressed(PointerButton::Secondary)],
    );
    assert_eq!(names(&app), [ScreenName::Main], "the right button is Esc");
}

#[test]
fn a_click_answers_a_dialog_and_turns_the_info_pages() {
    let mut app = app(Case {
        run: true,
        screen: Some("character"),
        ..BASE
    });
    click(&mut app, "4 Skills");
    assert_eq!(names(&app), [ScreenName::Skills]);
    // Its rows are only looked at: a click selects and closes nothing.
    let (x, y) = rows(&app).1[3].clone();
    let press = [PointerPressed(PointerButton::Primary)];
    mouse(&mut app, (x.start, y), &press);
    assert_eq!(
        (names(&app), rows(&app).0),
        (vec![ScreenName::Skills], Some(3))
    );

    let mut app = self::app(Case {
        screen: Some("dialog"),
        ..BASE
    });
    let open = names(&app).len();
    click(&mut app, "Stay");
    assert_eq!(names(&app).len(), open - 1);
}

/// A row with a letter is chosen by it: on a list of marks a click marks, and marks no other.
#[test]
fn a_click_on_a_lettered_row_presses_its_letter() {
    let mut app = app(Case {
        kit: true,
        run: true,
        screen: Some("drop"),
        ..BASE
    });
    click(&mut app, "b - ");
    find(&app, "b + ");
    find(&app, "a - ");
    click(&mut app, ", all");
    find(&app, "a + ");
}

#[test]
fn the_pointer_lying_still_and_a_modifier_held_leave_the_keys_alone() {
    let mut app = app(BASE);
    let places = rows(&app).1;
    let at = |i: usize| (places[i].0.start, places[i].1);
    // The first place is where the pointer was: no move.
    mouse(&mut app, at(2), &[]);
    assert_eq!(rows(&app).0, Some(0));
    mouse(&mut app, at(1), &[]);
    press_keys(&mut app, "Down Down");
    mouse(&mut app, at(1), &[]);
    assert_eq!(rows(&app).0, Some(3), "it did not leave its cell");
    app.client.held_mut().press(KeyCode::ShiftLeft);
    mouse(&mut app, at(0), &[PointerPressed(PointerButton::Primary)]);
    assert_eq!((rows(&app).0, names(&app).len()), (Some(3), 1));
}

/// The wheel goes down a list and stops at its end, where the key goes round; it scrolls a page
/// of text by its lines, a touchpad's pixels a line to a cell's height.
#[test]
fn the_wheel_moves_a_cursor_to_the_ends_and_scrolls_a_page() {
    let mut app = app(BASE);
    let last = rows(&app).1.len() - 1;
    mouse(&mut app, (0, 0), &[Wheel(WheelDelta::Lines(-1.0))]);
    assert_eq!(rows(&app).0, Some(1));
    // The hand stirs the pointer onto a row as it turns the wheel.
    let (x, y) = rows(&app).1[last].clone();
    mouse(&mut app, (x.start, y), &[Wheel(WheelDelta::Lines(1.0))]);
    assert_eq!(rows(&app).0, Some(0));
    mouse(&mut app, (0, 0), &[Wheel(WheelDelta::Lines(-50.0))]);
    assert_eq!(rows(&app).0, Some(last));
    mouse(&mut app, (0, 0), &[Wheel(WheelDelta::Lines(50.0))]);
    assert_eq!(rows(&app).0, Some(0));

    let mut app = self::app(Case {
        run: true,
        keys: Some("?"),
        ..BASE
    });
    let (_, y) = find(&app, "Move north");
    for px in [-0.6, -0.6, -0.9] {
        mouse(&mut app, (0, 0), &[Wheel(WheelDelta::Pixels(px))]);
    }
    assert_eq!(find(&app, "Move north").1, y - 2);
}

/// Of the barter's two lists a click marks the row under it, whichever side has the cursor, and
/// the wheel stays on the side that has it.
#[test]
fn a_click_marks_on_either_side_of_the_barter() {
    let mut app = app(Case {
        scenario: "courtyard",
        actions: "wish:arrow:12 goto:56,13",
        screen: Some("barter"),
        ..BASE
    });
    click(&mut app, "b - )");
    find(&app, "b + )");
    click(&mut app, "a - /");
    find(&app, "a + /");
    find(&app, "b + )");
    // One arrow fewer, by the hint line; and the wheel comes to the end of the pack.
    let (x, y) = find(&app, "+/- how many");
    let press = [PointerPressed(PointerButton::Primary)];
    mouse(&mut app, (x + 2, y), &press);
    find(&app, "11 arrows (of 12)");
    let of_pack = |app: &App| {
        let split = find(app, "b + )").0;
        let row = app.console().hot.rows.iter().find(|row| row.selected);
        row.is_some_and(|row| row.x.end <= split)
    };
    assert!(of_pack(&app));
    mouse(&mut app, (0, 0), &[Wheel(WheelDelta::Lines(-50.0))]);
    assert!(of_pack(&app));
}

/// Controls waiting for a key takes none from the mouse: the wheel and a click would be bound.
#[test]
fn a_key_awaited_is_never_the_mouses() {
    let mut app = app(Case {
        screen: Some("controls"),
        keys: Some("Enter Enter"),
        ..BASE
    });
    let (shown, keys) = (text(app.console()), app.client.bindings().clone());
    let press = PointerPressed(PointerButton::Primary);
    let turn = Wheel(WheelDelta::Lines(-1.0));
    click(&mut app, "Esc");
    mouse(&mut app, (40, 9), &[press, turn]);
    assert_eq!(text(app.console()), shown);
    mouse(
        &mut app,
        (0, 0),
        &[PointerPressed(PointerButton::Secondary)],
    );
    assert_ne!(text(app.console()), shown, "Esc cancels");
    assert_eq!(app.client.bindings().0, keys.0);
}

/// `--more--` bound to a key no hint could spell is clicked all the same.
#[test]
fn a_click_shows_the_next_messages_whatever_key_does() {
    let mut app = super::play::road_app(1441);
    let numpad = KeyBinding::Code(KeyCode::Numpad5);
    let bindings = app.client.bindings_mut();
    (bindings.0).retain(|(_, command)| *command != KeyCommand::MoreNext);
    bindings.0.push((numpad, KeyCommand::MoreNext));
    press_keys(&mut app, "Right");
    click(&mut app, "--more--");
    assert_eq!(*app.client.mode(), InputMode::Normal);
}

/// In play the mouse presses only what is noted (`--more--`), and Esc in a prompt: the wheel is
/// no step.
#[test]
fn in_play_the_mouse_turns_the_message_page_and_never_walks() {
    let mut app = super::play::road_app(1441);
    press_keys(&mut app, "Right");
    let at = app.game().world.player_pos();
    let press = PointerPressed(PointerButton::Primary);
    mouse(&mut app, (50, 12), std::slice::from_ref(&press));
    assert_eq!(*app.client.mode(), InputMode::More(0));
    click(&mut app, "--more--");
    assert_eq!(*app.client.mode(), InputMode::Normal);
    let right = PointerPressed(PointerButton::Secondary);
    let turn = Wheel(WheelDelta::Lines(-3.0));
    mouse(&mut app, (50, 14), &[right.clone(), turn]);
    assert_eq!(app.game().world.player_pos(), at);
    assert!(names(&app).is_empty(), "no pause menu by mistake");
    press_keys(&mut app, ".");
    mouse(&mut app, (50, 14), &[right]);
    assert_eq!(*app.client.mode(), InputMode::Normal, "a prompt is let go");
}

/// Pointing shows the way look mode does, but none to a foe, whom no click walks to.
#[test]
fn pointing_shows_the_way_a_click_walks() {
    let case = Case {
        scenario: "hall",
        run: true,
        ..BASE
    };
    let app = start(&case, super::play::hall_content());
    let view = app.game().world.perception();
    let way = |mode| crate::ui::target::path_cells(&view, mode).len();
    let (dagger, goblin) = (Pos::new(38, 10), Pos::new(52, 1));
    assert_eq!(way(InputMode::Look(goblin)), 11);
    assert_eq!(way(InputMode::Point(goblin)), 0);
    assert_eq!(
        (way(InputMode::Look(dagger)), way(InputMode::Point(dagger))),
        (1, 1)
    );
}
