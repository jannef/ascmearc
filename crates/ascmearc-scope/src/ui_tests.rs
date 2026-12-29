use super::*;
use crate::marks::tests::empty;
use crate::session::tests::files;
use eframe::egui::epaint::Shape;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};

/// All that the window writes.
fn written(app: &mut App, ctx: &Context, events: Vec<Event>) -> String {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))),
        events,
        ..RawInput::default()
    };
    app.keys(ctx, &mut input);
    let mut out = String::new();
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    let mut shapes: Vec<Shape> = output.shapes.into_iter().map(|shape| shape.shape).collect();
    while let Some(shape) = shapes.pop() {
        match shape {
            Shape::Vec(more) => shapes.extend(more),
            Shape::Text(text) => out = out + text.galley.text() + "\n",
            _ => {}
        }
    }
    out
}

fn key(key: Key, pressed: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn hidden_names_stand_nowhere_in_the_window_until_they_are_asked_for() {
    let dir = empty("window");
    let paths = files(&dir.join("in"), &["rough.wav", "smooth.wav"]);
    let mut app = App::new(Request::files(paths, true), dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    written(&mut app, &ctx, vec![key(Key::W, true), key(Key::W, false)]);
    let text = written(&mut app, &ctx, Vec::new());
    assert!(
        text.contains("1 mark") && text.contains("whistle"),
        "{text}"
    );
    for name in ["rough", "smooth"] {
        assert!(!text.contains(name), "{name} stands in {text}");
    }
    if let Some(open) = &mut app.session {
        open.marks.tell();
    }
    let text = written(&mut app, &ctx, Vec::new());
    for name in ["rough", "smooth"] {
        assert!(text.contains(name), "{name} stands not in {text}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_key_held_marks_as_long_as_it_was_heard() {
    let dir = empty("held");
    let paths = files(&dir.join("in"), &["one.wav"]);
    let mut app = App::new(Request::files(paths, false), dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let to = |app: &App, at: f64| {
        let open = app.session.as_ref().expect("it is open");
        open.desk.wanted.playing.store(true, Relaxed);
        open.desk.wanted.jump(at);
    };
    let mut ends = Vec::new();
    for (long, made) in [(0.1, Made::Tapped), (0.4, Made::Held)] {
        to(&app, 0.25);
        app.mark(Kind::Hiss, true, 1.0);
        to(&app, 0.25 + long);
        app.mark(Kind::Hiss, false, 1.0 + long);
        let mark = app.session.as_ref().expect("it is open").marks.all().last();
        let mark = mark.expect("it is marked");
        assert_eq!(mark.made, made);
        ends.push([mark.from_sample, mark.to_sample]);
    }
    assert_eq!(ends, [[12_000, 12_000], [12_000, 31_200]]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stretch_dragged_on_a_lane_is_marked_on_that_track() {
    let dir = empty("dragged");
    let paths = files(&dir.join("in"), &["one.wav", "two.wav"]);
    let mut app = App::new(Request::files(paths, false), dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let hand = |app: &mut App, x: f32, down: Option<bool>| {
        // Low in the window: on the second lane.
        let pos = pos2(x, 600.0);
        let mut events = vec![Event::PointerMoved(pos)];
        events.extend(down.map(|pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }));
        written(app, &ctx, events);
        app.cursor()
    };
    hand(&mut app, 400.0, None);
    hand(&mut app, 400.0, Some(true));
    let from = hand(&mut app, 400.0, Some(false));
    hand(&mut app, 400.0, Some(true));
    hand(&mut app, 500.0, None);
    hand(&mut app, 700.0, None);
    hand(&mut app, 700.0, Some(false));
    let [start, end] = app.stretch.expect("a stretch");
    app.mark(Kind::TooStrong, true, 0.0);
    hand(&mut app, 700.0, Some(true));
    let to = hand(&mut app, 700.0, Some(false));
    assert!(0.0 < from && from < to, "a click goes to its place");
    // The cursor stands on a sample.
    assert!((start - from).abs() < 1e-4 && (end - to).abs() < 1e-4);
    let open = app.session.as_ref().expect("it is open");
    let mark = &open.marks.all()[0];
    assert_eq!((mark.track.as_str(), mark.made), ("two", Made::Dragged));
    assert_eq!(mark.from_sample, (start * 48_000.0).round() as u64);
    assert_eq!(app.track(), 1);
    let _ = std::fs::remove_dir_all(dir);
}
