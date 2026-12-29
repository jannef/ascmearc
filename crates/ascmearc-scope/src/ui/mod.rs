//! The window: the transport at the top, the timeline in the middle, the marks at the right, and the kinds of mark with
//! the marks' file at the bottom. A key and its button do the same ([`Act`]).

mod keys;
mod look;
mod timeline;

pub use look::dress;

use crate::marks::{Kind, Made};
use crate::piece;
use crate::session::{Request, Session};
use crate::speaker::Speaker;
use eframe::egui::{
    self, Align, Button, CentralPanel, Context, Frame, Label, Layout, Margin, Panel, RawInput,
    RichText, ScrollArea, TextEdit, Ui,
};
use keys::{Act, Pressed};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use timeline::clock;

/// The speeds that the key goes through.
const SPEEDS: [f64; 5] = [1.0, 0.75, 0.5, 0.25, 0.125];
/// Seconds that a key is held down for a stretch and not a point.
const HELD: f64 = 0.25;

pub struct App {
    session: Option<Session>,
    /// None in a picture.
    speaker: Option<Speaker>,
    /// Whether it may sound.
    loud: bool,
    opening: Option<Receiver<Result<Session, String>>>,
    trouble: Option<String>,
    /// Where the marks' files are.
    marks: PathBuf,
    /// The seconds that the timeline shows.
    view: [f64; 2],
    follow: bool,
    /// The stretch that is chosen.
    stretch: Option<[f64; 2]>,
    looped: bool,
    evened: bool,
    /// Where it was last started.
    started: f64,
    /// The key held down: its kind, and the moment that was heard and that it was, in the window's seconds.
    held: Option<(Kind, f64, f64)>,
    /// The number of the mark that is chosen.
    chosen: Option<usize>,
    /// The field that is to have the keys: a mark's note, or a track's verdict.
    writes: Option<Act>,
    pieces: Vec<String>,
}

impl App {
    pub fn new(request: Request, marks: PathBuf, loud: bool) -> App {
        let mut app = App {
            session: None,
            speaker: None,
            loud,
            opening: None,
            trouble: None,
            marks,
            view: [0.0, 1.0],
            follow: true,
            stretch: None,
            looped: false,
            evened: false,
            started: 0.0,
            held: None,
            chosen: None,
            writes: None,
            pieces: piece::ids(),
        };
        if !request.sources.is_empty() {
            app.open(request);
        }
        app
    }

    /// Opens other tracks, on a thread of its own: a piece takes a few seconds.
    fn open(&mut self, request: Request) {
        let (tell, told) = channel();
        let dir = self.marks.clone();
        std::thread::spawn(move || drop(tell.send(Session::open(&request, &dir))));
        (self.opening, self.trouble) = (Some(told), None);
    }

    /// What was opened, once it is there.
    fn take(&mut self, opened: Result<Session, String>) {
        let session = match opened {
            Ok(session) => session,
            Err(trouble) => {
                self.trouble = Some(trouble);
                return;
            }
        };
        if self.loud {
            match Speaker::new(Arc::clone(&session.desk)) {
                Ok(speaker) => self.speaker = Some(speaker),
                Err(trouble) => self.trouble = Some(trouble),
            }
        }
        self.started = session.desk.heard(0.0);
        self.session = Some(session);
        (self.stretch, self.looped, self.chosen, self.held) = (None, false, None, None);
        (self.evened, self.follow) = (false, true);
        self.show_from(0.0, f64::INFINITY);
    }

    /// The moment that is heard.
    fn cursor(&self) -> f64 {
        let delay = self.speaker.as_ref().map_or(0.0, Speaker::delay);
        (self.session.as_ref()).map_or(0.0, |open| open.desk.heard(delay))
    }

    /// The track that is heard.
    fn track(&self) -> usize {
        (self.session.as_ref()).map_or(0, |open| open.desk.wanted.track.load(Relaxed))
    }

    fn playing(&self) -> bool {
        (self.session.as_ref()).is_some_and(|open| open.desk.wanted.playing.load(Relaxed))
    }

    fn go(&mut self, to: f64) {
        let Some(open) = &self.session else { return };
        let to = to.clamp(0.0, open.seconds());
        open.desk.wanted.jump(to);
        self.started = to;
        self.follow = true;
        let [from, end] = self.view;
        if !(from..=end).contains(&to) {
            self.show_from(to - 0.1 * (end - from), end - from);
        }
    }

    fn play(&mut self, on: bool) {
        let at = self.cursor();
        let Some(open) = &self.session else { return };
        if on {
            // From the beginning again, once it is at its end.
            if at + 0.01 >= open.entries[self.track()].track.seconds() {
                open.desk.wanted.jump(0.0);
            }
            self.started = open.desk.heard(0.0);
            self.follow = true;
        }
        open.desk.wanted.playing.store(on, Relaxed);
    }

    fn switch(&mut self, track: usize) {
        if let Some(open) = &self.session
            && track < open.entries.len()
        {
            open.desk.wanted.track.store(track, Relaxed);
        }
    }

    /// Loops the stretch, or goes on past its end.
    fn turn(&mut self) {
        self.looped &= self.stretch.is_some();
        let Some(open) = &self.session else { return };
        let ends = self.stretch.filter(|_| self.looped).unwrap_or([0.0; 2]);
        let turn = &open.desk.wanted.turn;
        if [turn[0].get(), turn[1].get()] != ends {
            // The end first: a beginning behind the old one is no loop meanwhile.
            turn[1].set(ends[1]);
            turn[0].set(ends[0]);
        }
    }

    fn act(&mut self, act: Act) {
        let at = self.cursor();
        let Some(open) = &mut self.session else {
            return;
        };
        let count = open.entries.len();
        match act {
            Act::Play => self.play(!self.playing()),
            Act::Again => {
                self.go(self.started);
                self.play(true);
            }
            Act::Step(by) => self.go(at + by),
            Act::Start => self.go(0.0),
            Act::End => self.go(f64::INFINITY),
            Act::Loop => {
                self.looped = !self.looped;
                if let Some([from, _]) = self.stretch.filter(|_| self.looped) {
                    self.go(from);
                    self.play(true);
                }
            }
            Act::Slower => {
                let speed = &open.desk.wanted.speed;
                let now = SPEEDS.iter().position(|&s| s == speed.get());
                speed.set(SPEEDS[(now.unwrap_or(0) + 1) % SPEEDS.len()]);
            }
            Act::Other => self.switch((self.track() + 1) % count),
            Act::Track(track) => self.switch(track),
            Act::Even => self.evened = !self.evened,
            Act::Zoom(by) => self.zoom(by, at),
            Act::Fit => match self.stretch {
                Some([from, to]) => self.show_from(from - 0.1 * (to - from), 1.2 * (to - from)),
                None => self.show_from(0.0, f64::INFINITY),
            },
            Act::NextMark(on) => {
                let from = self
                    .chosen
                    .map_or(at, |number| open.marks.all()[number].from);
                let marks = open
                    .marks
                    .standing()
                    .map(|(number, mark)| (mark.from, number));
                let past = |one: &(f64, usize)| {
                    let own = (from, self.chosen.unwrap_or(usize::MAX));
                    if on { *one > own } else { *one < own }
                };
                let order =
                    |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
                let next = match on {
                    true => marks.filter(past).min_by(order),
                    false => marks.filter(past).max_by(order),
                };
                if let Some((_, number)) = next {
                    self.choose(number);
                }
            }
            Act::Stronger(more) => self.change(|mark| {
                let strength = if more {
                    mark.strength + 1
                } else {
                    mark.strength - 1
                };
                mark.strength = strength.clamp(1, 3);
            }),
            Act::Note => self.writes = self.chosen.map(|_| act),
            Act::Judge => self.writes = Some(act),
            Act::Remove => self.change(|mark| mark.removed = true),
            Act::Restore => {
                let last = open.marks.all().iter().rposition(|mark| mark.removed);
                if last.is_some() {
                    self.chosen = last;
                    self.change(|mark| mark.removed = false);
                }
            }
            Act::Unselect => (self.stretch, self.chosen) = (None, None),
        }
    }

    /// Chooses a mark, and goes there on its track.
    fn choose(&mut self, number: usize) {
        let Some(open) = &self.session else { return };
        let mark = &open.marks.all()[number];
        let (from, on) = (
            mark.from,
            open.entries.iter().position(|e| e.row.name == mark.track),
        );
        self.switch(on.unwrap_or(0));
        self.go(from);
        self.chosen = Some(number);
    }

    fn change(&mut self, how: impl FnOnce(&mut crate::marks::Mark)) {
        if let (Some(open), Some(number)) = (&mut self.session, self.chosen) {
            open.marks.change(number, how);
            if open.marks.all()[number].removed {
                self.chosen = None;
            }
        }
    }

    /// Marks the stretch that is chosen; else the moment, or for as long as the key is down.
    fn mark(&mut self, kind: Kind, down: bool, time: f64) {
        let (now, playing, track) = (self.cursor(), self.playing(), self.track());
        let (ends, made) = match (self.stretch, self.held.take()) {
            (Some(stretch), _) if down => (stretch, Made::Dragged),
            (None, _) if down && playing => {
                self.held = Some((kind, now, time));
                return;
            }
            (None, _) if down => ([now; 2], Made::Placed),
            (_, Some((held, from, since))) if held == kind => {
                match time - since > HELD && now > from {
                    true => ([from, now], Made::Held),
                    false => ([from; 2], Made::Tapped),
                }
            }
            (_, other) => {
                self.held = other;
                return;
            }
        };
        let Some(open) = &mut self.session else {
            return;
        };
        self.chosen = Some(open.mark(track, kind, ends, made));
        if !self.looped {
            self.stretch = None;
        }
    }

    /// Takes the window's keys out of `input`, unless somebody writes: egui has its own use for some.
    pub fn keys(&mut self, ctx: &Context, input: &mut RawInput) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let time = input.time.unwrap_or_else(|| ctx.input(|input| input.time));
        let mut pressed = Vec::new();
        input.events.retain(|event| {
            let found = keys::read(event);
            pressed.extend(found);
            found.is_none()
        });
        for pressed in pressed {
            match pressed {
                Pressed::Act(act) => self.act(act),
                Pressed::Mark(kind, down) => self.mark(kind, down, time),
            }
        }
    }

    /// Whether something is still being opened or looked at.
    pub fn waits(&self) -> bool {
        let facts = |open: &Session| {
            open.entries
                .iter()
                .all(|e| e.facts.loudness.get().is_some())
        };
        self.opening.is_some() || !self.session.as_ref().is_none_or(facts)
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(opened) = self.opening.as_ref().and_then(|told| told.try_recv().ok()) {
            self.opening = None;
            self.take(opened);
        }
        if let Some(speaker) = &mut self.speaker {
            speaker.tick();
        }
        if let Some(open) = &self.session {
            open.even(self.evened);
        }
        self.turn();
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        let dropped: Vec<_> = (dropped.iter())
            .map(|file| file.path().to_path_buf())
            .collect();
        if !dropped.is_empty() {
            self.open(Request::files(dropped, false));
        }

        let frame = Frame::new()
            .fill(look::PANEL)
            .inner_margin(Margin::symmetric(10, 8));
        Panel::top("transport")
            .frame(frame)
            .show(ui, |ui| self.transport(ui));
        Panel::bottom("kinds")
            .frame(frame)
            .show(ui, |ui| self.kinds(ui));
        let side = Panel::right("marks").frame(frame).exact_size(300.0);
        side.show(ui, |ui| self.side(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(look::GROUND))
            .show(ui, |ui| {
                if self.session.is_some() {
                    self.timeline(ui);
                } else {
                    self.empty(ui);
                }
            });
        let busy = self.playing() || self.opening.is_some() || self.held.is_some();
        let making = (self.session.iter().flat_map(|open| &open.entries))
            .any(|entry| entry.facts.loudness.get().is_none());
        let rest = if busy {
            0
        } else if making {
            100
        } else {
            500
        };
        ui.ctx().request_repaint_after(Duration::from_millis(rest));
    }

    fn empty(&self, ui: &mut Ui) {
        ui.centered_and_justified(|ui| {
            let text = match (&self.opening, &self.trouble) {
                (Some(_), _) => "Opening…",
                (_, Some(trouble)) => trouble,
                _ => "Drop sound files here, or choose a piece of the game at the top.",
            };
            ui.label(RichText::new(text).size(16.0).color(look::DIM));
        });
    }

    fn transport(&mut self, ui: &mut Ui) {
        let (at, playing) = (self.cursor(), self.playing());
        let state = self.session.as_ref().map(|open| {
            let (speed, seconds) = (open.desk.wanted.speed.get(), open.seconds());
            let bars = &open.entries[self.track()].bars;
            let bar = piece::bar_at(bars, at).map(|bar| format!("bar {bar}"));
            (speed, seconds, bar, open.entries.len(), open.marks.hidden())
        });
        let mut act = None;
        let mut chosen = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some((speed, seconds, bar, count, hidden)) = state {
                let mut button = |ui: &mut Ui, text: &str, on: bool, does: Act| {
                    if ui.add(Button::new(text).selected(on)).clicked() {
                        act = Some(does);
                    }
                };
                button(
                    ui,
                    if playing { "⏸ Pause" } else { "▶ Play " },
                    playing,
                    Act::Play,
                );
                let time = format!("{} / {}", clock(at, 3), clock(seconds, 1));
                ui.label(RichText::new(time).size(18.0));
                ui.label(
                    RichText::new(bar.unwrap_or_default())
                        .size(14.0)
                        .color(look::DIM),
                );
                button(ui, &format!("Speed {speed}"), speed != 1.0, Act::Slower);
                button(ui, "Loop", self.looped, Act::Loop);
                if count > 1 {
                    button(ui, "Equally loud", self.evened, Act::Even);
                }
                if hidden
                    && ui.button("Tell the names").clicked()
                    && let Some(open) = &mut self.session
                {
                    open.marks.tell();
                }
            }
            ui.menu_button("Play a piece…", |ui| {
                ScrollArea::vertical().max_height(500.0).show(ui, |ui| {
                    for id in &self.pieces {
                        if ui.button(id).clicked() {
                            chosen = Some(id.clone());
                            ui.close();
                        }
                    }
                });
            });
            if self.session.is_some() && self.opening.is_some() {
                ui.label("Opening…");
            }
            if let Some(trouble) = &self.trouble {
                ui.label(RichText::new(trouble).color(look::CURSOR));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let line = self.speaker.as_ref().map_or("", |speaker| &speaker.line);
                ui.label(RichText::new(line).size(11.0).color(look::DIM));
            });
        });
        if let Some(act) = act {
            self.act(act);
        }
        if let Some(id) = chosen {
            self.open(Request::piece(id));
        }
    }

    fn kinds(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Tap, or hold while you hear it:")
                    .size(11.0)
                    .color(look::DIM),
            );
            for kind in Kind::ALL {
                let text = format!("{}  {}", keys::key(kind).name(), kind.name());
                let colour = look::kind_colour(kind);
                let down = self.held.is_some_and(|(held, ..)| held == kind);
                let button = Button::new(RichText::new(text).color(colour)).selected(down);
                if ui.add(button).clicked() {
                    chosen = Some(kind);
                }
            }
        });
        if let Some(kind) = chosen {
            let time = ui.input(|input| input.time);
            self.mark(kind, true, time);
            self.mark(kind, false, time);
        }
        let Some(open) = &self.session else { return };
        ui.horizontal(|ui| {
            let path = open.marks.path.display().to_string();
            if ui.button("Copy the path").clicked() {
                ui.ctx().copy_text(path.clone());
            }
            let written = match open.marks.all() {
                [] => "The marks will be in",
                _ => "The marks are in",
            };
            ui.label(RichText::new(written).size(11.0).color(look::DIM));
            ui.label(RichText::new(path).size(11.0));
            if let Some(trouble) = &open.marks.trouble {
                let text = format!("They could not be written: {trouble}");
                ui.label(RichText::new(text).color(look::CURSOR));
            }
        });
    }

    fn side(&mut self, ui: &mut Ui) {
        Panel::bottom("keys").frame(Frame::new()).show(ui, |ui| {
            ui.add_space(6.0);
            egui::Grid::new("help").spacing([10.0, 2.0]).show(ui, |ui| {
                for (key, does) in keys::HELP {
                    ui.label(RichText::new(*key).size(11.0));
                    ui.label(RichText::new(*does).size(11.0).color(look::DIM));
                    ui.end_row();
                }
            });
        });
        CentralPanel::default().frame(Frame::new()).show(ui, |ui| {
            self.verdicts(ui);
            let Some(open) = &self.session else { return };
            let mut marks: Vec<_> = (open.marks.standing())
                .map(|(number, mark)| (number, mark.clone()))
                .collect();
            marks.sort_by(|a, b| a.1.from.total_cmp(&b.1.from));
            let title = match marks.len() {
                0 => "No marks yet".to_string(),
                1 => "1 mark".to_string(),
                n => format!("{n} marks"),
            };
            ui.label(RichText::new(title).size(14.0));
            ui.add_space(4.0);
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (number, mark) in marks {
                    self.row(ui, number, &mark);
                }
            });
        });
    }

    /// A line for each track, on the whole of it.
    fn verdicts(&mut self, ui: &mut Ui) {
        let heard = self.track();
        let Some(open) = &mut self.session else {
            return;
        };
        ui.label(RichText::new("On the whole").size(14.0));
        for (n, row) in open.marks.tracks().to_vec().into_iter().enumerate() {
            let mut verdict = row.verdict;
            ui.horizontal(|ui| {
                let colour = if n == heard { look::WAVE } else { look::DIM };
                if open.entries.len() > 1 {
                    ui.label(RichText::new(&row.name).color(colour));
                }
                let hint = if n == heard {
                    "Shift+N: a word on it"
                } else {
                    ""
                };
                let asked = n == heard && self.writes == Some(Act::Judge);
                if asked {
                    self.writes = None;
                }
                if written(ui, &mut verdict, hint, asked) {
                    open.marks.judge(&row.name, verdict);
                }
            });
        }
        ui.add_space(8.0);
    }

    /// A mark in the list; the chosen one with its note, to be written.
    fn row(&mut self, ui: &mut Ui, number: usize, mark: &crate::marks::Mark) {
        let chosen = self.chosen == Some(number);
        let place = match mark.from == mark.to {
            true => clock(mark.from, 2),
            false => format!("{}–{}", clock(mark.from, 2), clock(mark.to, 2)),
        };
        let strength = "●".repeat(mark.strength.into());
        let fill = if chosen { look::LANE } else { look::PANEL };
        let frame = Frame::new()
            .fill(fill)
            .inner_margin(Margin::symmetric(6, 3));
        let shown = frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let colour = look::kind_colour(mark.kind);
                ui.label(RichText::new(&mark.track).size(11.0).color(look::DIM));
                ui.label(RichText::new(mark.kind.name()).color(colour));
                ui.label(RichText::new(place).size(11.0));
                ui.label(RichText::new(strength).size(9.0).color(colour));
            });
            if !chosen && !mark.note.is_empty() {
                let note = RichText::new(&mark.note).size(11.0).color(look::DIM);
                ui.add(Label::new(note).truncate());
            }
        });
        let click = shown.response.interact(egui::Sense::click());
        if chosen {
            let mut note = mark.note.clone();
            let asked = self.writes == Some(Act::Note);
            if asked {
                self.writes = None;
            }
            if written(ui, &mut note, "N: a note; Enter: done", asked) {
                self.change(|mark| mark.note = note);
            }
        } else if click.clicked() {
            self.choose(number);
        }
    }
}

/// A field for a line or more, which takes the keys when `asked` and gives them back at Enter. Whether it was changed.
fn written(ui: &mut Ui, text: &mut String, hint: &str, asked: bool) -> bool {
    let field = TextEdit::multiline(text).hint_text(hint).return_key(None);
    let field = ui.add(field.desired_rows(1).desired_width(f32::INFINITY));
    if asked {
        field.request_focus();
    }
    if field.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        field.surrender_focus();
    }
    field.changed()
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.show(ui);
    }

    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        self.keys(ctx, input);
    }
}

#[cfg(test)]
#[path = "../ui_tests.rs"]
mod tests;
