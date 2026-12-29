use super::*;
use crate::head::Head;
use crate::marks::{Source, tests::empty};
use crate::session::tests::files;
use ascmearc_engine::Stream;
use eframe::egui::epaint::Shape;
use eframe::egui::{
    CursorIcon, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2,
};

/// All that the window writes.
fn written(app: &mut App, ctx: &Context, events: Vec<Event>) -> String {
    let texts = texts(app, ctx, events).into_iter();
    texts.fold(String::new(), |all, (_, text)| all + &text + "\n")
}

/// The same, and where each begins.
fn texts(app: &mut App, ctx: &Context, events: Vec<Event>) -> Vec<(Pos2, String)> {
    let mut out = Vec::new();
    let shapes = drawn(app, ctx, events).shapes.into_iter();
    let mut shapes: Vec<Shape> = shapes.map(|shape| shape.shape).collect();
    while let Some(shape) = shapes.pop() {
        match shape {
            Shape::Vec(more) => shapes.extend(more),
            Shape::Text(text) => out.push((text.pos, text.galley.text().into())),
            _ => {}
        }
    }
    out
}

fn drawn(app: &mut App, ctx: &Context, events: Vec<Event>) -> FullOutput {
    let mut input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 810.0))),
        events,
        ..RawInput::default()
    };
    app.keys(ctx, &mut input);
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    output
}

/// Moves the pointer to `x` low in the window, over the second lane, and presses or lets go of its button there. Says
/// what the pointer looks like.
fn hand(app: &mut App, ctx: &Context, x: f32, down: Option<bool>) -> CursorIcon {
    let pos = pos2(x, 600.0);
    let mut events = vec![Event::PointerMoved(pos)];
    events.extend(down.map(|pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }));
    drawn(app, ctx, events).platform_output.cursor_icon
}

/// Drags from `from` to `to`, and says what the pointer looked like over the first and on the way.
fn drag(app: &mut App, ctx: &Context, from: f32, to: f32) -> [CursorIcon; 2] {
    let over = hand(app, ctx, from, None);
    hand(app, ctx, from, Some(true));
    hand(app, ctx, to, None);
    let way = hand(app, ctx, to, None);
    hand(app, ctx, to, Some(false));
    drawn(app, ctx, Vec::new());
    [over, way]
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
    let title = titled("On the whole file");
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
        hand(app, &ctx, x, down);
        app.cursor()
    };
    app.switch(1);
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
    assert_eq!(app.stretch, Some([start, end]), "a click lets nothing go");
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
                assert!(app.cursor() > end, "the click went there");
            }
        }
        written(&mut app, &ctx, Vec::new());
        assert_eq!(app.stretch, stretch);
        assert_eq!(wanted(&app), stretch.unwrap_or_default());
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_mouse_goes_makes_sections_and_moves_their_edges() {
    let dir = empty("mouse");
    let paths = files(&dir.join("in"), &["A.wav", "B.wav"]);
    let asked = ["0.1-0.2:nur", "0.4-0.5:Zwerg"];
    let request = || Request {
        sections: asked.map(|one| one.parse().expect("a section")).into(),
        ..Request::files(paths.clone(), false)
    };
    let mut app = App::new(request(), dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let press = |app: &mut App, which| {
        written(app, &ctx, vec![key(which, true), key(which, false)]);
    };
    let sections = |app: &App| {
        let open = app.session.as_ref().expect("it is open");
        let all = open.marks.sections().iter().filter(|one| !one.removed);
        all.cloned().collect::<Vec<_>>()
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    // The lanes, a second long, lie between these.
    let x = |at: f32| 150.0 + at * (1120.0 - 6.0 - 150.0);
    let (arrow, cross) = (CursorIcon::ResizeHorizontal, CursorIcon::Crosshair);
    let given = sections(&app);

    // A click outside goes there, and a hand that shook clicked. It plays on from there.
    press(&mut app, Key::Space);
    drag(&mut app, &ctx, x(0.7), x(0.7) + 3.0);
    assert!(app.playing() && near(app.cursor(), 0.7), "{}", app.cursor());
    assert_eq!((app.section, sections(&app)), (Some(0), given.clone()));
    press(&mut app, Key::Space);

    // A drag makes a section, chosen and in the file at once.
    assert_eq!(drag(&mut app, &ctx, x(0.6), x(0.8)), [cross; 2]);
    let all = sections(&app);
    assert_eq!((all.len(), app.section), (3, Some(2)));
    assert!(all[2].own && near(all[2].from, 0.6) && near(all[2].to, 0.8));
    assert_eq!(app.stretch, Some([all[2].from, all[2].to]));

    // An edge of any goes along, with the marks over the whole of it on both tracks.
    app.enter(1);
    press(&mut app, Key::H);
    press(&mut app, Key::Tab);
    press(&mut app, Key::W);
    app.enter(0);
    assert_eq!(drag(&mut app, &ctx, x(0.5), x(0.55)), [arrow; 2]);
    let zwerg = &sections(&app)[1];
    assert!(near(zwerg.to, 0.55) && zwerg.from == 0.4, "{zwerg:?}");
    assert_eq!((zwerg.first, app.section), (Some([0.4, 0.5]), Some(1)));
    let open = app.session.as_ref().expect("it is open");
    let ends = open.marks.all().iter().map(|mark| (mark.from, mark.to));
    let ends: Vec<_> = ends.collect();
    let along = |&(from, to): &(f64, f64)| near(from, 0.4) && near(to, 0.55);
    assert!(ends.len() == 2 && ends.iter().all(along), "{ends:?}");

    // Where two edges are one, the chosen one's goes along.
    drag(&mut app, &ctx, x(0.55), x(0.6));
    for (chosen, which) in [(2, 0), (1, 1)] {
        app.enter(chosen);
        let before = sections(&app);
        drag(&mut app, &ctx, x(0.6), x(0.65));
        let after = sections(&app);
        let ends = [[after[2].from, after[1].to], [before[2].from, before[1].to]];
        assert!(near(ends[0][which], 0.65), "{ends:?}");
        assert_eq!(ends[0][1 - which], ends[1][1 - which]);
        if chosen == 2 {
            drag(&mut app, &ctx, x(0.65), x(0.6));
        }
    }

    // Taken away and brought back, one after the other.
    let before = sections(&app);
    app.enter(2);
    press(&mut app, Key::Backspace);
    assert_eq!((sections(&app).len(), app.stretch), (2, None));
    app.enter(0);
    press(&mut app, Key::Backspace);
    assert_eq!(sections(&app).len(), 1);
    for back in [0, 2] {
        press(&mut app, Key::R);
        assert_eq!(app.section, Some(back));
    }
    assert_eq!(sections(&app), before);

    // Opened again, all is as it was left.
    drop(app);
    let mut app = App::new(request(), dir.join("marks"), false);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    assert_eq!(sections(&app), before);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_stretch_stays_in_the_track_and_a_pause_where_it_was_heard() {
    let dir = empty("end");
    let paths = files(&dir.join("in"), &["one.wav"]);
    let mut app = App::new(Request::files(paths, false), dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    // The track is a second long.
    app.lock([1.0, 1.0]);
    for end in [true, false] {
        for on in [true, false, true] {
            app.act(Act::Move {
                on,
                small: false,
                end,
            });
            let [from, to] = app.stretch.expect("a stretch");
            assert!(0.0 < from && from + 0.9 * LEAST < to && to <= 1.0);
        }
    }
    app.stretch = None;
    app.go(0.2);
    app.play(true);
    let desk = Arc::clone(&app.session.as_ref().expect("it is open").desk);
    let mut head = Head::new(desk, 48_000);
    // The device has asked for much, and sounded little of it.
    let mut block = vec![0.0; 2 * 24_000];
    head.render(&mut block);
    let heard = app.cursor();
    assert!(heard < 0.6, "{heard}");
    app.play(false);
    head.render(&mut block);
    let still = app.cursor();
    assert!(still < 0.65 && app.cursor() == still, "{still}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn each_section_has_a_line_of_its_own_for_each_track() {
    let dir = empty("lines");
    let paths = files(&dir.join("in"), &["A.wav", "B.wav"]);
    let asked = ["0.1-0.2:nur", "0.4-0.5:Zwerg"];
    let request = Request {
        sections: asked.map(|one| one.parse().expect("a section")).into(),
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
    let write = |app: &mut App, text: &str| {
        press(app, Key::N);
        written(app, &ctx, vec![Event::Text(text.into())]);
        press(app, Key::Enter)
    };
    assert!(write(&mut app, "hisses").contains("On 1 nur"));
    press(&mut app, Key::Tab);
    write(&mut app, "clean");
    let second = press(&mut app, Key::Period);
    assert!(second.contains("On 2 Zwerg"), "{second}");
    let comments = |app: &App| -> Vec<String> {
        let open = app.session.as_ref().expect("it is open");
        let [from, to] = app.stretch.expect("a section");
        let of = |track| open.commented(track, [from, to]);
        let note = |mark: Option<usize>| mark.map(|mark| open.marks.all()[mark].note.clone());
        [0, 1]
            .map(|track| note(of(track)).unwrap_or_default())
            .into()
    };
    assert_eq!(
        comments(&app),
        ["", ""],
        "the first one's take no room here"
    );
    write(&mut app, "dull");
    // A kind's key says what it is, and the comment stays.
    press(&mut app, Key::W);
    press(&mut app, Key::Comma);
    assert_eq!(comments(&app), ["hisses", "clean"]);
    press(&mut app, Key::Period);
    assert_eq!(comments(&app), ["", "dull"]);

    // With nothing chosen they are the whole file's.
    press(&mut app, Key::Escape);
    assert!(write(&mut app, "fine").contains("On the whole file"));
    // A point has its line in its row.
    press(&mut app, Key::Home);
    press(&mut app, Key::C);
    write(&mut app, "tick");
    let open = app.session.as_ref().expect("it is open");
    let marks = open.marks.all().iter();
    let marks: Vec<_> = marks
        .map(|mark| {
            (
                mark.kind,
                &*mark.track,
                mark.section.as_deref(),
                &*mark.note,
            )
        })
        .collect();
    let all = [
        (Kind::Other, "A", Some("nur"), "hisses"),
        (Kind::Other, "B", Some("nur"), "clean"),
        (Kind::Whistle, "B", Some("Zwerg"), "dull"),
        (Kind::Click, "B", None, "tick"),
    ];
    assert_eq!(marks, all);
    assert_eq!(open.marks.tracks()[1].verdict, "fine");
    assert_eq!(open.marks.tracks()[0].verdict, "");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn long_names_leave_the_timeline_its_room() {
    let dir = empty("long");
    let paths = files(
        &dir.join("in"),
        &["a_file_with_quite_a_long_name.wav", "B.wav"],
    );
    let name = "a_section_with_a_name_longer_than_the_list_is_wide";
    let request = Request {
        sections: vec![format!("0.1-0.2:{name}").parse().expect("a section")],
        ..Request::files(paths, false)
    };
    let mut app = App::new(request, dir.join("marks"), false);
    let ctx = Context::default();
    dress(&ctx);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    // Where the lanes end: what is written on them is cut off there.
    let end = |app: &mut App| {
        let shapes = drawn(app, &ctx, Vec::new()).shapes;
        let mut lane = shapes.iter().filter(|shape| match &shape.shape {
            Shape::Text(text) => text.galley.text() == "key 1, heard",
            _ => false,
        });
        lane.next().expect("the lane's name").clip_rect.right()
    };
    for pressed in [true, false] {
        written(&mut app, &ctx, vec![key(Key::V, pressed)]);
    }
    let ends = [(); 3].map(|()| end(&mut app));
    assert!(ends.iter().all(|end| *end <= 1440.0 - 320.0), "{ends:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_moment_of_a_piece_is_traced_and_kept_with_its_mark() {
    let dir = empty("traced");
    let paths = files(&dir.join("in"), &["A.wav"]);
    let ctx = Context::default();
    dress(&ctx);
    let opened = |request: Request, keys: &[Key]| {
        let request = Request {
            sections: vec!["0.5-0.7:horn".parse().expect("a section")],
            ..request
        };
        let mut app = App::new(request, dir.join("marks"), false);
        while app.waits() {
            written(&mut app, &ctx, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for &which in keys {
            written(&mut app, &ctx, vec![key(which, true), key(which, false)]);
        }
        app
    };
    let mut file = opened(Request::files(paths.clone(), false), &[Key::I]);
    let says = written(&mut file, &ctx, Vec::new());
    assert!(
        says.contains("A file from outside: nothing to trace."),
        "{says}"
    );
    assert!(!says.contains("Made of"));

    let piece = || Request::piece("siegfried_horn_call".into());
    let hidden = Request {
        hidden: true,
        ..piece()
    };
    let mut hidden = opened(hidden, &[Key::I]);
    let says = written(&mut hidden, &ctx, Vec::new());
    assert!(
        says.contains("The names are hidden") && !says.contains(".abc"),
        "{says}"
    );
    assert!(says.contains("Made of… (I)"));
    drop(hidden);

    let mut app = opened(piece(), &[Key::W, Key::Y]);
    let mut copied = None;
    while copied.is_none() {
        let commands = drawn(&mut app, &ctx, Vec::new()).platform_output.commands;
        copied = commands.into_iter().find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text),
            _ => None,
        });
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let kept = |app: &App| {
        let open = app.session.as_ref().expect("it is open");
        open.marks.all()[0].trace.clone()
    };
    assert!(
        copied
            .as_ref()
            .is_some_and(|text| text.contains("performer"))
    );
    assert_eq!(kept(&app), copied);

    // A click on a stage shows on the lane where it is heard and how far it listened.
    let bands = |app: &mut App, events| {
        let shapes = drawn(app, &ctx, events).shapes;
        let blue = look::kind_colour(Kind::Distant);
        let ours = |share: f32| blue.gamma_multiply(share);
        let count = |share| {
            let is = |shape: &Shape| matches!(shape, Shape::Rect(rect) if rect.fill == ours(share));
            shapes.iter().filter(|shape| is(&shape.shape)).count()
        };
        [count(0.12), count(0.3)]
    };
    assert_eq!(bands(&mut app, Vec::new()), [0, 0]);
    let all = texts(&mut app, &ctx, Vec::new());
    let row = all.iter().find(|(_, text)| text.starts_with("performer"));
    let pos = row.expect("a row").0 + vec2(20.0, 5.0);
    for pressed in [true, false] {
        let button = Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        written(&mut app, &ctx, vec![Event::PointerMoved(pos), button]);
    }
    assert_eq!(bands(&mut app, Vec::new()), [1, 1]);
    // With other ends the mark has none: that was of these.
    let on = Event::Key {
        key: Key::ArrowRight,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    written(&mut app, &ctx, vec![on]);
    assert_eq!(kept(&app), None);
    let _ = std::fs::remove_dir_all(dir);
}

/// A trace whose thread is gone says so, and nothing waits for it.
#[test]
fn a_trace_that_broke_off_is_told_of() {
    let mut tracing = trace::Tracing::default();
    let (tell, told) = std::sync::mpsc::channel();
    (tracing.open, tracing.making) = (
        true,
        Some(((0, [1.0, 2.0], true, Default::default()), told)),
    );
    tracing.take();
    assert!(tracing.waits(), "it is still being made");
    drop(tell);
    tracing.take();
    assert!(!tracing.waits());
    assert!(matches!(&tracing.made, Some((_, Err(says))) if says == trace::BROKE));
}

/// What was done is copied as it stands then.
#[test]
fn what_was_done_is_copied() {
    let dir = empty("copied");
    let paths = files(&dir, &["old_way.wav", "new_way.wav"]);
    let mut request = Request::files(paths, true);
    request.key = Some("besorgt-3".into());
    let ctx = Context::default();
    let mut app = App::new(request, dir.join("marks"), false);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let click = |app: &mut App, on: &str| {
        let all = texts(app, &ctx, Vec::new());
        let place = all
            .iter()
            .find(|(_, text)| text == on)
            .expect("it is shown")
            .0;
        let pos = place + vec2(4.0, 4.0);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        drawn(app, &ctx, vec![Event::PointerMoved(pos), button(true)]);
        let commands = drawn(app, &ctx, vec![button(false)])
            .platform_output
            .commands;
        commands.into_iter().find_map(|command| match command {
            egui::OutputCommand::CopyText(text) => Some(text),
            _ => None,
        })
    };
    let (ready, copied) = ("Done: copy for Claude", "Copied: paste it to Claude");
    let text = click(&mut app, ready).expect("it is copied");
    assert!(text.starts_with("Done listening, key besorgt-3.") && !text.contains("_way"));
    let says = written(&mut app, &ctx, Vec::new());
    assert!(says.contains(copied) && says.contains("besorgt-3"));
    let mark = Event::Key {
        key: Key::H,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    written(&mut app, &ctx, vec![mark]);
    let up = Event::Key {
        key: Key::H,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    written(&mut app, &ctx, vec![up]);
    // The answer to the press is gone after some seconds.
    for _ in 0..250 {
        drawn(&mut app, &ctx, Vec::new());
    }
    assert!(written(&mut app, &ctx, Vec::new()).contains(ready));
    assert!(click(&mut app, ready).is_some_and(|text| text.contains("Marks: 1,")));

    // What stands in a field counts without Enter: it was kept as it was typed.
    app.act(Act::Judge);
    drawn(&mut app, &ctx, Vec::new());
    drawn(&mut app, &ctx, vec![Event::Text("no t".into())]);
    let copied = click(&mut app, copied).expect("it is copied");
    assert!(
        copied.contains("Whole file: a note on A; NOTHING on B"),
        "{copied}"
    );
    let file = &app.session.as_ref().expect("it is open").marks.path;
    let file = std::fs::read_to_string(file).expect("it is written");
    assert!(file.contains("verdict = \"no t\""), "{file}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Of a piece each voice has its row: a click brings one into focus, over the wave, and so does the key. Files have none.
#[test]
fn a_voice_of_a_piece_is_brought_into_focus() {
    let dir = empty("voices");
    let ctx = Context::default();
    let mut request = Request::piece("rheingold_loge".into());
    request.sections = vec!["201-201.4".parse().expect("a section")];
    let mut app = App::new(request, dir.join("marks"), false);
    while app.opening.is_some() {
        written(&mut app, &ctx, Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let made = app.voiced().expect("a piece");
    let name = |app: &App| {
        let mut all = made.voices.iter();
        let own = all.find(|voice| Some(voice.channel) == app.focus);
        own.map_or("", |voice| &voice.name)
    };
    let place = |app: &mut App, name: &str| {
        let all = texts(app, &ctx, Vec::new());
        all.iter().find(|(_, text)| text == name).map(|one| one.0)
    };
    written(&mut app, &ctx, Vec::new());
    assert_eq!(name(&app), "Loge");
    let before = place(&mut app, "Loge").expect("it is shown");
    // The rows begin where one sounds.
    let mut all = made.voices.iter();
    let other = all.find(|voice| !voice.sings && voice.sounds([201.0, 201.4]));
    let other = &other.expect("an instrument").name;
    let pos = place(&mut app, other).expect("it has a row") + vec2(4.0, 4.0);
    assert!(before.y < pos.y);
    for pressed in [true, false] {
        let button = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        written(&mut app, &ctx, vec![Event::PointerMoved(pos), button]);
    }
    assert_eq!(name(&app), other);
    let now = place(&mut app, other).expect("it is shown");
    assert_eq!(now.y.round(), before.y.round());
    app.act(Act::Mute(true));
    assert_eq!(app.muting.muted.len(), made.voices.len() - 1);
    app.act(Act::NextVoice);
    let focus = made
        .voices
        .iter()
        .find(|voice| Some(voice.channel) == app.focus);
    assert!(name(&app) != other && focus.is_some_and(|voice| voice.sounds([201.0, 201.4])));

    // From one alone to another, and back to what was muted before.
    app.act(Act::Mute(true));
    let alone = app.focus.expect("a voice");
    assert!(app.muting.is_alone(alone) && !app.muting.muted.contains(&alone));
    let but = format!("all but {}", name(&app));
    assert_eq!(made.names(&app.muting.without()), [but]);
    app.act(Act::Mute(true));
    assert!(app.muting.muted.is_empty());
    app.act(Act::Mute(false));
    app.act(Act::Stage(1));
    let heard = |app: &App| app.muting.shown(0).is_some_and(|(_, heard)| heard);
    while !heard(&app) {
        written(&mut app, &ctx, Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    app.mark(Kind::Hiss, true, 1.0);
    let marked = |app: &App| {
        let open = app.session.as_ref().expect("a session");
        let marks = open.marks.all();
        (
            marks[marks.len() - 1].muted.clone(),
            open.desk.wanted.other.load(Relaxed),
        )
    };
    assert_eq!(
        marked(&app),
        (
            vec![name(&app).to_string(), "the voice's noise".into()],
            true
        )
    );
    app.act(Act::Unmute);
    app.act(Act::Stage(1));
    written(&mut app, &ctx, Vec::new());
    app.chosen = None;
    app.mark(Kind::Click, true, 2.0);
    assert_eq!(marked(&app), (Vec::new(), false));

    let paths = files(&dir, &["a.wav", "b.wav"]);
    let mut app = App::new(Request::files(paths, false), dir.join("marks"), false);
    while app.opening.is_some() {
        written(&mut app, &ctx, Vec::new());
    }
    assert!(app.voiced().is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// Where a text stands, each time it is there, from the top.
fn places(app: &mut App, ctx: &Context, text: &str) -> Vec<Pos2> {
    let all = texts(app, ctx, Vec::new()).into_iter();
    let own = all.filter(|(_, one)| one == text);
    let mut own: Vec<_> = own.map(|(pos, _)| pos + vec2(3.0, 5.0)).collect();
    own.sort_by(|a, b| a.y.total_cmp(&b.y));
    own
}

/// A click by the pointer, which comes there first, and what it copied.
fn click(app: &mut App, ctx: &Context, pos: Pos2) -> Option<String> {
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let frames = [Event::PointerMoved(pos), button(true), button(false)];
    let mut commands = (frames.into_iter())
        .flat_map(|event| drawn(app, ctx, vec![event]).platform_output.commands)
        .collect::<Vec<_>>()
        .into_iter();
    commands.find_map(|command| match command {
        egui::OutputCommand::CopyText(text) => Some(text),
        _ => None,
    })
}

/// The pointer on M, on 1, and on "Unmute all", at the voice in focus and in a row, while a stretch of some bars repeats on
/// a device of another rate than the piece's: what comes out then is what was made without the muted voices.
#[test]
fn what_is_muted_by_the_pointer_is_not_heard_any_more() {
    let dir = empty("mutes");
    let ctx = Context::default();
    dress(&ctx);
    let mut request = Request::piece("rheingold_loge".into());
    request.sections = vec!["b140-b142:besorgt".parse().expect("a section")];
    let mut app = App::new(request, dir.join("marks"), false);
    while app.opening.is_some() {
        written(&mut app, &ctx, Vec::new());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    written(&mut app, &ctx, Vec::new());
    let made = app.voiced().expect("a piece");
    let desk = Arc::clone(&app.session.as_ref().expect("a session").desk);
    let mut head = Head::new(Arc::clone(&desk), 44_100);
    let long = |ends: [f64; 2]| ends[1] - ends[0];
    // Shorter, to go round some times.
    let from = app.stretch.expect("a stretch")[0];
    app.lock([from, from + 0.7]);
    assert!(
        app.stretch
            .is_some_and(|ends| (long(ends) - 0.7).abs() < 1e-6)
    );
    app.act(Act::Play);

    let (begun, mut frames) = (std::time::Instant::now(), 0);
    let mut heard = |app: &mut App, all: usize| {
        // Until what is wanted is heard, and then through the stretch twice.
        let (mut same, mut turns) = (0, 0);
        while turns < 3 {
            written(app, &ctx, Vec::new());
            assert!(begun.elapsed().as_secs() < 100, "nothing is heard");
            let track = app.muting.shown(0).filter(|(_, heard)| *heard);
            let track = track.map(|(run, _)| Arc::clone(&run.track));
            assert!(app.muting.muted.len() == all);
            while (frames as f64) < begun.elapsed().as_secs_f64() * 44_100.0 {
                let mut out = [[0.0; 2]; 64];
                let before = head.seconds();
                let next = track.as_ref().and_then(|track| head.next_of(track, 64));
                head.render(out.as_flattened_mut());
                frames += 64;
                turns += usize::from(track.is_some() && head.seconds() < before);
                if let Some(next) = next.filter(|_| !head.fades()) {
                    assert_eq!(next, out);
                    same += out.iter().filter(|out| out[0].abs() > 1e-4).count();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(same > 10_000, "{same}");
    };
    let count = made.voices.len();
    let [focus, row] = [0, 1].map(|n| places(&mut app, &ctx, "M")[n]);
    let only = vec2(18.0, 0.0);
    let loge = app.focus.expect("a voice");
    assert!(app.muting.muted.is_empty());
    click(&mut app, &ctx, focus);
    assert!(app.muting.muted.contains(&loge));
    heard(&mut app, 1);
    click(&mut app, &ctx, focus + only);
    assert!(app.muting.is_alone(loge) && !app.muting.muted.contains(&loge));
    heard(&mut app, count - 1);
    // A second time, and what was muted before is so again.
    click(&mut app, &ctx, focus + only);
    assert!(app.muting.muted.contains(&loge));
    heard(&mut app, 1);
    click(&mut app, &ctx, row);
    heard(&mut app, 2);
    click(&mut app, &ctx, row + only);
    assert!(app.muting.muted.contains(&loge) && !app.muting.is_alone(loge));
    heard(&mut app, count - 1);
    let all = format!("Unmute all: {} of {count} are muted", count - 1);
    let all = places(&mut app, &ctx, &all)[0];
    click(&mut app, &ctx, all);
    written(&mut app, &ctx, Vec::new());
    assert!(app.muting.muted.is_empty() && !desk.wanted.other.load(Relaxed));
    let _ = std::fs::remove_dir_all(dir);
}

/// The same piece by the game's networks and by those of a folder, with hidden names: its voices are there, nothing tells
/// which is which, and with some muted the other is heard at once, without them too.
#[test]
fn two_trainings_are_heard_side_by_side() {
    let dir = empty("side-by-side");
    let ctx = Context::default();
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let networks = dir.join("new_training");
    std::fs::create_dir_all(&networks).expect("a folder");
    for file in std::fs::read_dir(assets.join("music/networks")).expect("the networks") {
        let file = file.expect("a network");
        std::fs::copy(file.path(), networks.join(file.file_name())).expect("a copy");
    }
    let artists = assets.join("data/sounds/artists.toml");
    let artists = std::fs::read_to_string(artists).expect("the artists");
    let others = artists.replace("usual = [[2", "usual = [[1");
    assert!(others != artists);
    std::fs::write(networks.join("artists.toml"), others).expect("other artists");

    let mut request = Request::piece("rheingold_loge".into());
    let piece = "rheingold_loge".into();
    request.sources.push(Source::Taught { piece, networks });
    request.hidden = true;
    request.sections = vec!["b140-b142:besorgt".parse().expect("a section")];
    let opened = |request: &Request| {
        let mut app = App::new(request.clone(), dir.join("marks"), false);
        while app.opening.is_some() {
            written(&mut app, &ctx, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.trouble, None);
        app
    };
    let mut app = opened(&request);
    let mut text = written(&mut app, &ctx, Vec::new());
    assert!(
        text.contains("Loge") && text.contains("Tell the names"),
        "{text}"
    );
    let desk = Arc::clone(&app.session.as_ref().expect("a session").desk);
    let mut head = Head::new(Arc::clone(&desk), 48_000);
    app.act(Act::Mute(true));
    let runs = |app: &App| {
        let run = |track| app.muting.shown(track).filter(|(_, heard)| *heard);
        let track = |track| run(track).map(|(run, _)| Arc::clone(&run.track));
        Some([track(0)?, track(1)?])
    };
    let begun = std::time::Instant::now();
    let runs = loop {
        text += &written(&mut app, &ctx, Vec::new());
        match runs(&app) {
            Some(runs) => break runs,
            None => std::thread::sleep(std::time::Duration::from_millis(5)),
        }
        assert!(begun.elapsed().as_secs() < 100, "nothing is made");
    };
    app.act(Act::Play);
    let mut played = [Vec::new(), Vec::new()];
    for (n, played) in played.iter_mut().enumerate() {
        app.act(Act::Track(n));
        // No frame of the window between: it is heard at once.
        app.go(app.stretch.expect("a stretch")[0]);
        let mut out = [[0.0; 2]; 64];
        for _ in 0..150 {
            let next = head.next_of(&runs[n], 64);
            head.render(out.as_flattened_mut());
            if let Some(next) = next.filter(|_| !head.fades()) {
                assert_eq!(next, out);
                played.extend(out);
            }
        }
        text += &written(&mut app, &ctx, Vec::new());
    }
    let [game, other] = &played;
    assert!(game.len() > 5_000 && game != other);
    assert!(!text.contains("training") && !text.contains("rheingold"));

    // What was marked comes back with the same networks, by the names, and not with others.
    app.mark(Kind::Hiss, true, 1.0);
    app.act(Act::Track(0));
    app.mark(Kind::Good, true, 1.0);
    let names = |app: &App| {
        let open = app.session.as_ref().expect("a session");
        let mut names = [0, 1].map(|n| open.entries[n].row.source.name());
        names.sort();
        (names, open.marks.all().len())
    };
    let both = ["rheingold_loge", "rheingold_loge by new_training"].map(String::from);
    assert_eq!(names(&app), (both.clone(), 2));
    drop(app);
    assert_eq!(names(&opened(&request)), (both.clone(), 2));
    std::fs::write(dir.join("new_training/artists.toml"), artists).expect("the game's artists");
    assert_eq!(names(&opened(&request)), (both, 0));
    let _ = std::fs::remove_dir_all(dir);
}

/// The pointer on each of the window's other buttons, by what stands on it, and on the rows of its lists.
#[test]
fn each_button_does_what_it_says() {
    let dir = empty("buttons");
    let paths = files(&dir, &["one.wav", "two.wav"]);
    let ctx = Context::default();
    dress(&ctx);
    let mut request = Request::files(paths, true);
    let sections = ["0.1-0.2:first", "0.3-0.4:second"];
    request.sections = sections.map(|one| one.parse().expect("a section")).into();
    let opened = |request| {
        let mut app = App::new(request, dir.join("marks"), false);
        while app.opening.is_some() {
            written(&mut app, &ctx, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        written(&mut app, &ctx, Vec::new());
        app
    };
    let on = |app: &mut App, name: &str| {
        let all = texts(app, &ctx, Vec::new());
        let own = all.into_iter().find(|(_, text)| text.contains(name));
        let (pos, _) = own.unwrap_or_else(|| panic!("no {name}"));
        click(app, &ctx, pos + vec2(3.0, 5.0));
    };
    let mut app = opened(request);
    on(&mut app, "▶ Play");
    assert!(app.playing());
    on(&mut app, "Pause");
    assert!(!app.playing());
    on(&mut app, "Speed 1");
    let speed = |app: &App| {
        app.session
            .as_ref()
            .expect("it is open")
            .desk
            .wanted
            .speed
            .get()
    };
    assert!(speed(&app) < 1.0);
    on(&mut app, "Equally loud");
    assert!(app.evened);
    on(&mut app, "2 second");
    assert_eq!(app.section, Some(1));
    on(&mut app, "whistle");
    let marks = |app: &App| app.session.as_ref().expect("it is open").marks.all().len();
    assert_eq!(marks(&app), 1);
    on(&mut app, "let go");
    assert!(app.stretch.is_none() && app.chosen.is_none());
    // In the list it stands after its key's name.
    let all = places(&mut app, &ctx, "whistle");
    click(&mut app, &ctx, all[0]);
    assert_eq!(app.chosen, Some(0));
    on(&mut app, "Tell the names");
    assert!(!app.session.as_ref().expect("it is open").marks.hidden());

    let mut app = opened(Request::piece("siegfried_horn_call".into()));
    on(&mut app, "Made of");
    assert!(app.tracing.open);
    for (k, (name, _)) in piece::STAGES.into_iter().enumerate() {
        for off in [true, false] {
            on(&mut app, name);
            assert_eq!(app.muting.stages[k], off, "{name}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Files that are cut out of a piece have its words, one line of them, and with hidden names nothing of the piece's.
#[test]
fn a_file_cut_out_of_a_piece_has_its_words() {
    let dir = empty("words");
    let paths = files(&dir.join("in"), &["rough.wav", "smooth.wav"]);
    let ctx = Context::default();
    dress(&ctx);
    let opened = |lyrics: &[&str]| {
        let mut request = Request::files(paths.clone(), true);
        let lyrics = lyrics.iter().map(|one| one.parse().expect("a cut"));
        request.lyrics = lyrics.collect();
        let mut app = App::new(request, dir.join("marks"), false);
        while app.opens() {
            written(&mut app, &ctx, Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app
    };
    // "Nur besorgt" begins at 3:20.0; the files are 1 s long.
    for from in ["rheingold_loge@199.9", "rheingold_loge@b140"] {
        let mut app = opened(&[from]);
        assert_eq!(app.trouble, None);
        let text = written(&mut app, &ctx, Vec::new());
        assert!(text.contains("words, by the score"), "{text}");
        assert!(
            !text.contains("rheingold") && !text.contains("Loge"),
            "{text}"
        );
        assert_eq!(from.contains("199"), text.contains("besorgt"), "{text}");
    }
    let mut app = opened(&[
        "rheingold_loge@199.9",
        "rheingold_loge@0",
        "rheingold_loge@1",
    ]);
    let text = written(&mut app, &ctx, Vec::new());
    assert!(text.contains("3 times --lyrics for 2 files"), "{text}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Each press copies, and is seen to.
#[test]
fn what_is_copied_is_said_at_each_press() {
    let dir = empty("pressed");
    let paths = files(&dir, &["one.wav"]);
    let ctx = Context::default();
    let mut app = App::new(Request::files(paths, false), dir.join("marks"), false);
    while app.waits() {
        written(&mut app, &ctx, Vec::new());
    }
    let path = app.session.as_ref().expect("it is open").marks.path.clone();
    let path = path.display().to_string();
    let done = ": paste it to Claude";
    for (name, more) in [("Done: copy for Claude", done), ("Copy the path", "")] {
        let pos = places(&mut app, &ctx, name)[0];
        for says in ["Copied", "Copied, 2 times", "Copied, 3 times"] {
            let copied = click(&mut app, &ctx, pos).expect("it is copied");
            assert!(copied.contains(&path), "{copied}");
            assert_eq!(places(&mut app, &ctx, &format!("{says}{more}")).len(), 1);
        }
        // Some seconds later it is as before.
        for _ in 0..250 {
            drawn(&mut app, &ctx, Vec::new());
        }
        assert_eq!(places(&mut app, &ctx, name).len(), 1);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// What the window copies is in the Mac's own clipboard, for every program. To be run by hand: for a moment it has another's
/// clipboard, which it gives back, and it leaves one alone that has no text.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "it uses the clipboard of who works here"]
fn the_window_copies_to_the_systems_clipboard() {
    use egui_winit::winit::raw_window_handle::DisplayHandle;
    use std::io::Write;
    use std::process::{Command, Stdio};
    let paste = || {
        let out = Command::new("pbpaste").output().expect("it runs");
        String::from_utf8(out.stdout).expect("a text")
    };
    let before = paste();
    assert!(!before.is_empty(), "no text is in it, but maybe a picture");
    let (ctx, root) = (Context::default(), egui::ViewportId::ROOT);
    let target = DisplayHandle::appkit();
    let mut window = egui_winit::State::new(ctx, root, &target, None, None, None);
    let text = format!("ascmearc-scope {}", std::process::id());
    window.set_clipboard_text(text.clone());
    let there = paste();
    let mut back = Command::new("pbcopy");
    let mut back = back.stdin(Stdio::piped()).spawn().expect("it runs");
    let mut into = back.stdin.take().expect("its input");
    into.write_all(before.as_bytes()).expect("it is written");
    drop(into);
    back.wait().expect("it ends");
    assert_eq!(there, text);
    assert!(paste() == before, "it was not given back");
}
