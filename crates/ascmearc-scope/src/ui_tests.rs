use super::*;
use crate::marks::tests::empty;
use crate::session::tests::files;
use eframe::egui::epaint::Shape;
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};

/// All that the window writes.
fn written(app: &mut App, ctx: &Context, events: Vec<Event>) -> String {
    let texts = texts(app, ctx, events).into_iter();
    texts.fold(String::new(), |all, (_, text)| all + &text + "\n")
}

/// The same, and where each begins.
fn texts(app: &mut App, ctx: &Context, events: Vec<Event>) -> Vec<(Pos2, String)> {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))),
        events,
        ..RawInput::default()
    };
    app.keys(ctx, &mut input);
    let mut out = Vec::new();
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    let mut shapes: Vec<Shape> = output.shapes.into_iter().map(|shape| shape.shape).collect();
    while let Some(shape) = shapes.pop() {
        match shape {
            Shape::Vec(more) => shapes.extend(more),
            Shape::Text(text) => out.push((text.pos, text.galley.text().into())),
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
    // A note begun before the key is up again is the new mark's, and its letters are no marks.
    written(&mut app, &ctx, vec![key(Key::T, true), key(Key::N, true)]);
    let letter = Event::Text("s".into());
    written(&mut app, &ctx, vec![key(Key::S, true), letter]);
    let open = app.session.as_ref().expect("it is open");
    let last = open.marks.all().last().map(|mark| (mark.kind, &*mark.note));
    assert_eq!(last, Some((Kind::TooStrong, "s")));
    assert!(app.playing() && open.marks.all().len() == 3);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sections_are_gone_through_and_say_where_something_is_marked() {
    let dir = empty("sections");
    let paths = files(&dir.join("in"), &["A.wav", "B.wav"]);
    let asked = ["0.1-0.2:nur", "0.4-0.5:Zwerg", "0.7-0.9"];
    let request = Request {
        sections: asked.map(|one| one.parse().expect("a section")).into(),
        ask: Some("Is the s gone?".into()),
        ..Request::files(paths, false)
    };
    let mut app = App::new(request, dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let press = |app: &mut App, which| {
        written(app, &ctx, vec![key(which, true), key(which, false)]);
        written(app, &ctx, Vec::new())
    };
    let text = written(&mut app, &ctx, Vec::new());
    assert!(
        text.contains("Is the s gone?") && text.contains("2 Zwerg"),
        "{text}"
    );
    assert_eq!(app.stretch, Some([0.1, 0.2]), "the first is chosen");
    press(&mut app, Key::Space);
    press(&mut app, Key::Period);
    assert_eq!((app.stretch, app.cursor()), (Some([0.4, 0.5]), 0.4));
    assert!(app.playing(), "it plays on in the next");
    press(&mut app, Key::Tab);
    let text = press(&mut app, Key::H);
    let open = app.session.as_ref().expect("it is open");
    let mark = &open.marks.all()[0];
    let is = (mark.kind, &*mark.track, mark.section.as_deref());
    assert_eq!(is, (Kind::Hiss, "B", Some("Zwerg")));
    let signs = |sign| text.matches(sign).count();
    assert_eq!((signs("B✓"), signs("B·"), signs("A·")), (1, 2, 3), "{text}");
    // Back over the first to the last, and out of all.
    press(&mut app, Key::Comma);
    press(&mut app, Key::Comma);
    assert_eq!(app.stretch, Some([0.7, 0.9]));
    press(&mut app, Key::Escape);
    let text = written(&mut app, &ctx, Vec::new());
    assert!(text.contains("Whole file. Esc: back to 3"), "{text}");
    assert_eq!((app.stretch, app.section), (None, None));
    press(&mut app, Key::Escape);
    assert_eq!((app.stretch, app.section), (Some([0.7, 0.9]), Some(2)));
    // From the last one on, though it was let go.
    press(&mut app, Key::Escape);
    press(&mut app, Key::Comma);
    assert_eq!(app.stretch, Some([0.4, 0.5]));

    // The mouse moves no given section and lets none go: neither a click nor a drag, from its edge or elsewhere.
    let given = |app: &App| {
        let open = app.session.as_ref().expect("it is open");
        open.marks.sections().to_vec()
    };
    let before = given(&app);
    let drag = |app: &mut App, from: f32, to: f32| {
        for (x, down) in [
            (from, Some(true)),
            (to, None),
            (to, None),
            (to, Some(false)),
        ] {
            let pos = pos2(x, 600.0);
            let mut events = vec![Event::PointerMoved(pos)];
            events.extend(down.map(|pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }));
            written(app, &ctx, events);
        }
        written(app, &ctx, Vec::new());
    };
    drag(&mut app, 1000.0, 1000.0);
    assert_eq!((app.stretch, app.section), (Some([0.4, 0.5]), Some(1)));
    let edge = 150.0 + 0.5 * (1120.0 - 6.0 - 150.0);
    drag(&mut app, edge, edge + 100.0);
    let [from, to] = app.stretch.expect("another stretch");
    assert!((from - 0.5).abs() < 0.01 && to > 0.59, "{from} to {to}");
    assert_eq!((app.section, given(&app)), (None, before.clone()));
    // Kept, it is the listener's own, and its edge goes along.
    press(&mut app, Key::A);
    press(&mut app, Key::Enter);
    drag(&mut app, edge, edge - 100.0);
    let mut after = given(&app);
    let own = after.pop().expect("a section");
    assert!(own.own && own.from < 0.45 && own.to == to, "{own:?}");
    assert_eq!(after, before);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn whoever_writes_hears_the_track_it_is_of() {
    let dir = empty("writes");
    let paths = files(&dir.join("in"), &["A.wav", "B.wav", "C.wav"]);
    let request = Request {
        sections: vec!["0.1-0.2:nur".parse().expect("a section")],
        ..Request::files(paths, false)
    };
    let mut app = App::new(request, dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let shifted = |which, modifiers| Event::Key {
        key: which,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let press = |app: &mut App, which, with| {
        written(app, &ctx, vec![shifted(which, with)]);
        written(app, &ctx, Vec::new());
    };
    let write = |app: &mut App, text: &str| {
        written(app, &ctx, vec![Event::Text(text.into())]);
    };
    let (none, shift) = (Modifiers::NONE, Modifiers::SHIFT);
    // A word on the section in each track, and back to the second for one more.
    press(&mut app, Key::N, none);
    for (track, text) in ["one", "two", "three"].into_iter().enumerate() {
        assert_eq!(app.track(), track);
        write(&mut app, text);
        press(&mut app, Key::Tab, none);
    }
    press(&mut app, Key::Tab, shift);
    press(&mut app, Key::Tab, shift);
    assert_eq!(app.track(), 1);
    write(&mut app, "!");
    let notes = |app: &App| -> Vec<[String; 2]> {
        let open = app.session.as_ref().expect("it is open");
        let marks = open.marks.all().iter();
        marks
            .map(|mark| [mark.track.clone(), mark.note.clone()])
            .collect()
    };
    assert_eq!(notes(&app), [["A", "one"], ["B", "two!"], ["C", "three"]]);
    // Enter gives the keys back.
    press(&mut app, Key::Enter, none);
    press(&mut app, Key::Escape, none);
    assert_eq!(app.stretch, None);

    // The verdicts likewise, and a click into one's field has that one heard.
    press(&mut app, Key::N, shift);
    write(&mut app, "good");
    press(&mut app, Key::Tab, none);
    assert_eq!(app.track(), 2);
    write(&mut app, "better");
    let all = texts(&mut app, &ctx, Vec::new());
    let titled = |text: &str| {
        all.iter()
            .find(|(_, own)| own == text)
            .expect("it is there")
            .0
    };
    let title = titled("Verdict on the whole of");
    let below = |(at, own): &&(Pos2, String)| own == "A" && at.x < title.x + 20.0 && at.y > title.y;
    let first = all.iter().filter(below).filter(|(at, _)| at.x >= title.x);
    let first = first.map(|(at, _)| *at).min_by(|a, b| a.y.total_cmp(&b.y));
    let pos = first.expect("the first track's line") + vec2(80.0, 6.0);
    for pressed in [true, false] {
        let button = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: none,
        };
        written(&mut app, &ctx, vec![Event::PointerMoved(pos), button]);
    }
    written(&mut app, &ctx, Vec::new());
    assert_eq!(app.track(), 0);
    write(&mut app, "worst");
    let open = app.session.as_ref().expect("it is open");
    let verdicts: Vec<_> = open
        .marks
        .tracks()
        .iter()
        .map(|row| &*row.verdict)
        .collect();
    assert_eq!(verdicts, ["worst", "good", "better"]);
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
    // A text now is the stretch's and not the whole track's; the kind may come later.
    let shift = |pressed| Event::Key {
        key: Key::N,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::SHIFT,
    };
    written(&mut app, &ctx, vec![shift(true), shift(false)]);
    written(&mut app, &ctx, vec![Event::Text("on this section".into())]);
    written(&mut app, &ctx, vec![key(Key::Enter, true)]);
    written(&mut app, &ctx, vec![key(Key::T, true), key(Key::T, false)]);
    let open = app.session.as_ref().expect("it is open");
    let [mark] = open.marks.all() else {
        panic!("{:?}", open.marks.all());
    };
    let is = (mark.kind, &*mark.note);
    assert_eq!(is, (Kind::TooStrong, "on this section"));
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
    // Space plays the stretch from its beginning, wherever the cursor was, and marking it does not let it go.
    hand(&mut app, 401.0, Some(true));
    hand(&mut app, 401.0, Some(false));
    assert_eq!(app.stretch, Some([start, end]), "a click inside");
    let wanted = |app: &App| {
        let open = app.session.as_ref().expect("it is open");
        open.desk.wanted.turn.each_ref().map(|end| end.get())
    };
    written(&mut app, &ctx, vec![key(Key::Space, true)]);
    assert!(app.playing() && (app.cursor() - start).abs() < 1e-9);
    assert_eq!(wanted(&app), [start, end]);
    // The arrows move its edges, and the mark's with them.
    written(&mut app, &ctx, vec![key(Key::ArrowRight, true)]);
    let from = start + 0.01;
    assert_eq!(wanted(&app), [from, end]);
    let open = app.session.as_ref().expect("it is open");
    let moved = open.marks.all()[0].from_sample;
    assert_eq!(moved, (from * 48_000.0).round() as u64);
    // The other track has the stretch, and not the mark: a kind marks it there too.
    for (which, marks, chosen) in [
        (Key::Tab, 1, None),
        (Key::T, 2, Some(1)),
        (Key::Tab, 2, Some(0)),
    ] {
        written(&mut app, &ctx, vec![key(which, true), key(which, false)]);
        let open = app.session.as_ref().expect("it is open");
        assert_eq!((open.marks.all().len(), app.chosen), (marks, chosen));
        assert_eq!(app.stretch, Some([from, end]));
    }
    // A click outside leaves it, Esc lets it go, and Esc again brings it back.
    for (lets_go, stretch) in [
        (false, Some([from, end])),
        (true, None),
        (true, Some([from, end])),
    ] {
        match lets_go {
            true => _ = written(&mut app, &ctx, vec![key(Key::Escape, true)]),
            false => {
                hand(&mut app, 900.0, Some(true));
                hand(&mut app, 900.0, Some(false));
            }
        }
        written(&mut app, &ctx, Vec::new());
        assert_eq!(app.stretch, stretch);
        assert_eq!(wanted(&app), stretch.unwrap_or_default());
    }
    let _ = std::fs::remove_dir_all(dir);
}
