//! The window: the transport at the top, the timeline in the middle, the marks at the right, and the kinds of mark with
//! the marks' file at the bottom. A key and its button do the same ([`Act`]).

mod keys;
mod look;
mod mute;
mod songbook;
mod timeline;
mod trace;
mod voices;

pub use look::dress;
pub use timeline::clock;

use crate::done;
use crate::marks::{Kind, Made, Section};
use crate::piece;
use crate::session::{Entry, Request, Session};
use crate::speaker::Speaker;
use eframe::egui::{
    self, Align, Button, CentralPanel, CollapsingHeader, Context, Event, Frame, Key, Label, Layout,
    Margin, Panel, RawInput, Response, RichText, ScrollArea, Stroke, TextEdit, Ui,
};
use keys::{Act, Pressed};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// The speeds that the key goes through.
const SPEEDS: [f64; 5] = [1.0, 0.75, 0.5, 0.25, 0.125];
/// Seconds that a key is held down for a stretch and not a point.
const HELD: f64 = 0.25;
/// Seconds of the shortest stretch.
const LEAST: f64 = 0.005;

/// A section on its way: a new one, or an edge of one.
#[derive(Clone, Copy)]
struct Drag {
    /// The end that stays.
    anchor: f64,
    edge: bool,
    /// What was chosen before.
    before: (Option<[f64; 2]>, Option<usize>, Option<usize>),
}

#[derive(Clone, Copy)]
enum Gone {
    Mark(usize),
    Section(usize),
}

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
    /// The stretch that is chosen: it is played over and over until it is let go. If a mark is chosen too, it is that
    /// one's.
    stretch: Option<[f64; 2]>,
    /// The number of the section that was chosen, as long as a stretch is.
    section: Option<usize>,
    /// The section that was chosen last, and the stretch that was let go last.
    last: Option<usize>,
    /// The section that the list was scrolled to.
    shown: Option<usize>,
    left: Option<[f64; 2]>,
    drag: Option<Drag>,
    /// What was taken away, the last at the end.
    gone: Vec<Gone>,
    evened: bool,
    /// Where it was last started.
    started: f64,
    /// The key held down: its kind, and the moment that was heard and that it was, in the window's seconds.
    held: Option<(Kind, f64, f64)>,
    /// The number of the mark that is chosen.
    chosen: Option<usize>,
    /// The field that is to have the keys: a mark's note, or a track's verdict.
    writes: Option<Act>,
    /// The field that has them.
    writing: Option<Act>,
    tracing: trace::Tracing,
    copied: Option<Copied>,
    /// Of a piece the voice that is looked at, by its number among the score's.
    focus: Option<u16>,
    /// Whether the voices' rows were brought to where one sounds.
    scrolled: bool,
    muting: mute::Muting,
    pieces: Vec<String>,
}

/// What can be copied.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Done,
    Path,
    Trace,
}

/// What was copied last, when, in the window's seconds, and how many times one after the other.
struct Copied(What, f64, u32);

/// Copies `text` to the system's clipboard, at each press anew.
fn copy(copied: &mut Option<Copied>, ui: &Ui, what: What, text: String) {
    ui.ctx().copy_text(text);
    let before = says(copied, ui, what).and(copied.as_ref());
    let times = before.map_or(1, |Copied(_, _, times)| times + 1);
    *copied = Some(Copied(what, ui.input(|input| input.time), times));
}

/// The answer to a press, for some seconds.
fn says(copied: &Option<Copied>, ui: &Ui, what: What) -> Option<String> {
    let Copied(of, at, times) = copied.as_ref()?;
    let new = *of == what && ui.input(|input| input.time) < at + 4.0;
    new.then(|| match times {
        1 => "Copied".into(),
        _ => format!("Copied, {times} times"),
    })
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
            section: None,
            last: None,
            shown: None,
            left: None,
            drag: None,
            gone: Vec::new(),
            evened: false,
            started: 0.0,
            held: None,
            chosen: None,
            writes: None,
            writing: None,
            tracing: trace::Tracing::default(),
            copied: None,
            focus: None,
            scrolled: false,
            muting: mute::Muting::default(),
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
        (self.stretch, self.drag, self.chosen, self.held) = (None, None, None, None);
        self.gone.clear();
        (self.tracing, self.muting) = Default::default();
        (self.copied, self.focus, self.scrolled) = (None, None, false);
        (self.section, self.last, self.left) = (None, None, None);
        (self.evened, self.follow) = (false, true);
        self.show_from(0.0, f64::INFINITY);
        self.act(Act::NextSection(true));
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
            if let Some([from, _]) = self.stretch {
                open.desk.wanted.jump(from);
            // From the beginning again, once it is at its end.
            } else if at + 0.01 >= open.entries[self.track()].track.seconds() {
                open.desk.wanted.jump(0.0);
            }
            self.started = open.desk.heard(0.0);
            self.follow = true;
        } else {
            // What the device has yet to sound is not heard any more.
            open.desk.wanted.jump(at);
        }
        open.desk.wanted.playing.store(on, Relaxed);
    }

    fn switch(&mut self, track: usize) {
        if let Some(open) = &self.session
            && track < open.entries.len()
        {
            open.desk.wanted.track.store(track, Relaxed);
            // What is chosen is always on the track that is heard: the same stretch has its own mark there, or none.
            self.chosen = match self.stretch {
                Some(stretch) => open.marked(track, stretch),
                None => self.chosen.filter(|&number| open.is_on(number, track)),
            };
            // At once: what is heard is never the one track without voices by the other's name.
            self.follow_muted();
        }
    }

    /// Moves the ends of the stretch that is chosen, and with them those of its section and of the marks over all of it.
    fn lock(&mut self, [from, to]: [f64; 2]) {
        let at = self.cursor();
        let Some(open) = &mut self.session else {
            return;
        };
        let whole = open.seconds();
        let from = from.clamp(0.0, (whole - LEAST).max(0.0));
        let ends = [from, to.max(from + LEAST).min(whole)];
        let old = match (self.section, self.chosen) {
            (Some(number), _) => {
                let section = &open.marks.sections()[number];
                [section.from, section.to]
            }
            (None, Some(number)) => {
                let mark = &open.marks.all()[number];
                [mark.from, mark.to]
            }
            (None, None) => ends,
        };
        // A point stays where it is.
        if old[0] < old[1] {
            open.reshape(old, ends);
        }
        if let Some(number) = self.section {
            open.marks.place(number, ends);
        }
        self.stretch = Some(ends);
        if self.playing() && !(from..ends[1]).contains(&at) {
            self.go(from);
        }
    }

    /// What was dragged is let go of: an edge has moved, or there is a new section.
    fn dropped(&mut self, drag: Drag, wide: bool) {
        let Some([from, to]) = self.stretch else {
            return;
        };
        if drag.edge {
            return self.lock([from, to]);
        }
        if !wide {
            (self.stretch, self.section, self.chosen) = drag.before;
            return;
        }
        self.lock([from, to]);
        if let (Some(open), Some(stretch)) = (&mut self.session, self.stretch) {
            let number = open.marks.keep(stretch);
            (self.section, self.last) = (Some(number), Some(number));
        }
    }

    /// Whether a stretch is chosen that is no mark on the track that is heard.
    fn bare(&self) -> bool {
        let track = self.track();
        let on = |open: &Session| self.chosen.is_some_and(|number| open.is_on(number, track));
        self.stretch.is_some() && !self.session.as_ref().is_some_and(on)
    }

    /// Whether a mark has its note in its own row: it is not that of the section that is chosen.
    fn alone(&self, number: usize) -> bool {
        let Some(open) = &self.session else {
            return false;
        };
        let mark = &open.marks.all()[number];
        !(self.section).is_some_and(|section| open.is_section(section, [mark.from, mark.to]))
    }

    /// Has the head turn at the end of the stretch, once that is chosen.
    fn turn(&mut self) {
        let Some(open) = &self.session else { return };
        // While one is dragged, what plays goes on as before.
        if self.drag.is_some() {
            return;
        }
        let ends = self.stretch.unwrap_or([0.0; 2]);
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
            Act::Move { on, small, end } => {
                let by = if small { 0.001 } else { 0.01 } * if on { 1.0 } else { -1.0 };
                match self.stretch {
                    None => self.go(at + 100.0 * by),
                    Some([from, to]) if end => self.lock([from, (to + by).max(from + LEAST)]),
                    Some([from, to]) => self.lock([(from + by).min(to - LEAST), to]),
                }
            }
            Act::Start => self.go(0.0),
            Act::End => self.go(f64::INFINITY),
            Act::Slower => {
                let speed = &open.desk.wanted.speed;
                let now = SPEEDS.iter().position(|&s| s == speed.get());
                speed.set(SPEEDS[(now.unwrap_or(0) + 1) % SPEEDS.len()]);
            }
            Act::Other(on) => {
                let by = if on { 1 } else { count - 1 };
                self.switch((self.track() + by) % count);
            }
            Act::Track(track) => self.switch(track),
            Act::Trace => self.tracing.open = !self.tracing.open,
            Act::Copy => self.tracing.copy(),
            Act::NextVoice => self.next_voice(),
            Act::Mute(only) => {
                if let (Some(made), Some(focus)) = (self.voiced(), self.focus) {
                    match only {
                        true => self.muting.only(focus, &made),
                        false => self.muting.mute(focus),
                    }
                }
            }
            Act::Unmute => self.muting.unmute(),
            Act::Stage(k) => self.muting.stages[k] ^= true,
            Act::Even => self.evened = !self.evened,
            Act::Zoom(by) => self.zoom(by, at),
            Act::Fit => {
                let before = self.view;
                self.fit();
                if self.view == before {
                    self.show_from(0.0, f64::INFINITY);
                }
            }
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
            Act::Judge => self.writes = Some(act),
            Act::Enter if self.stretch.is_none() => self.act(Act::Again),
            Act::Note | Act::Enter => {
                if self.section.is_none() && self.bare() {
                    self.mark(Kind::Other, true, 0.0);
                }
                let own = self.chosen.is_some_and(|number| self.alone(number));
                self.writes = Some(if own { Act::Note } else { Act::Judge });
            }
            Act::NextSection(on) => {
                let count = open.marks.sections().len();
                let now = self.section.or(self.last);
                let next = (1..=count).map(|by| match (now, on) {
                    (None, true) => by - 1,
                    (None, false) => count - by,
                    (Some(now), true) => (now + by) % count,
                    (Some(now), false) => (now + count - by) % count,
                });
                let there = |number: &usize| !open.marks.sections()[*number].removed;
                if let Some(next) = next.into_iter().find(there) {
                    self.enter(next);
                }
            }
            Act::Name => {
                let own = |number: &usize| open.marks.sections()[*number].own;
                self.writes = self.section.filter(own).map(|_| act);
            }
            Act::Remove => {
                if let Some(number) = self.chosen {
                    self.change(|mark| mark.removed = true);
                    self.gone.push(Gone::Mark(number));
                } else if let Some(number) = self.section {
                    open.marks.remove(number, true);
                    self.gone.push(Gone::Section(number));
                    (self.stretch, self.section, self.left) = (None, None, None);
                }
            }
            Act::Restore => {
                // Those from before the window was opened come after its own.
                let marks = open.marks.all().iter();
                let mark = marks.rev().position(|mark| mark.removed);
                let mark = mark.map(|back| Gone::Mark(open.marks.all().len() - 1 - back));
                let section = open.marks.sections().iter().position(|one| one.removed);
                let old = mark.or(section.map(Gone::Section));
                match self.gone.pop().or(old) {
                    Some(Gone::Mark(number)) => {
                        open.marks.change(number, |mark| mark.removed = false);
                        self.choose(number);
                    }
                    Some(Gone::Section(number)) => {
                        open.marks.remove(number, false);
                        self.enter(number);
                    }
                    None => {}
                }
            }
            Act::Unselect if self.stretch.is_some() || self.chosen.is_some() => {
                self.left = self.stretch.or(self.left);
                (self.stretch, self.chosen, self.section) = (None, None, None);
            }
            Act::Unselect => {
                if let Some(stretch) = self.left {
                    self.take_up(stretch);
                }
            }
        }
    }

    /// Shows the stretch, and a little about it; without one all.
    fn fit(&mut self) {
        match self.stretch {
            Some([from, to]) => self.show_from(from - 0.1 * (to - from), 1.2 * (to - from)),
            None => self.show_from(0.0, f64::INFINITY),
        }
    }

    /// Chooses a section, if there is one of that number, with the mark on it. What plays goes on there, and a view
    /// of the last stretch goes along.
    fn enter(&mut self, number: usize) {
        let view = self.view;
        let close = self.stretch.is_some() && {
            self.fit();
            self.view == view
        };
        self.view = view;
        let Some(open) = &self.session else { return };
        let Some(section) = open.marks.sections().get(number) else {
            return;
        };
        self.take_up([section.from, section.to]);
        (self.section, self.last) = (Some(number), Some(number));
        if close {
            self.fit();
        }
    }

    /// Chooses the stretch between `ends`, with the mark and the section that are there, and goes to its beginning.
    fn take_up(&mut self, ends: [f64; 2]) {
        let track = self.track();
        let Some(open) = &self.session else { return };
        let mut sections = 0..open.marks.sections().len();
        self.section = sections.find(|&section| open.is_section(section, ends));
        self.last = self.section.or(self.last);
        self.chosen = open.marked(track, ends);
        self.stretch = Some(ends);
        self.go(ends[0]);
    }

    /// Chooses a mark and its stretch, and goes there on its track.
    fn choose(&mut self, number: usize) {
        let Some(open) = &self.session else { return };
        let mark = &open.marks.all()[number];
        let ([from, to], on) = (
            [mark.from, mark.to],
            open.entries.iter().position(|e| e.row.name == mark.track),
        );
        self.switch(on.unwrap_or(0));
        if from < to {
            self.take_up([from, to]);
        } else {
            // A point leaves the section as it is.
            self.go(from);
        }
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
        // A stretch that has a note but no kind yet gets this one.
        let bare = self.bare();
        let Some(open) = &mut self.session else {
            return;
        };
        let other = |number: &usize| {
            let mark = &open.marks.all()[*number];
            mark.kind == Kind::Other && mark.from < mark.to
        };
        if made == Made::Dragged
            && !bare
            && let Some(number) = self.chosen.filter(other)
        {
            open.marks.change(number, |mark| mark.kind = kind);
            return;
        }
        self.chosen = Some(open.mark(track, kind, ends, made, self.section));
    }

    /// Takes the window's keys out of `input`, unless somebody writes: egui has its own use for some.
    pub fn keys(&mut self, ctx: &Context, input: &mut RawInput) {
        if ctx.egui_wants_keyboard_input() {
            // Whoever writes takes the field along to the other track. egui's own walk is another.
            input.events.retain(|event| {
                let Event::Key { key: Key::Tab, .. } = event else {
                    return true;
                };
                if let Some(Pressed::Act(act)) = keys::read(event) {
                    self.act(act);
                    // A mark's own note stays with it.
                    self.writes = self.writing.filter(|field| *field != Act::Note);
                }
                false
            });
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
                Pressed::Act(act) => {
                    // N right after a kind's key, or before that is up again, is of the new mark.
                    if let Some((kind, ..)) = self.held {
                        self.mark(kind, false, time);
                    }
                    self.act(act);
                }
                Pressed::Mark(kind, down) => self.mark(kind, down, time),
            }
        }
    }

    pub fn opens(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether something of what is shown is still being opened, made, or looked at.
    pub fn waits(&self) -> bool {
        let there = |(n, entry): (usize, &Entry)| {
            let made = entry.made.as_ref();
            let there = made.is_some_and(|made| made.ready(&entry.track, self.view));
            let run = self.muting.shown(n);
            // It is made no more than some time ahead.
            let seen = self.view[1].min(self.cursor() + 0.5 * mute::AHEAD);
            let muted = run.is_none_or(|(run, heard)| heard && run.there(seen, 0.0));
            muted && (there || entry.facts.loudness.get().is_some())
        };
        let open = self.session.as_ref();
        let there = open.is_none_or(|open| open.entries.iter().enumerate().all(there));
        self.opens() || !there || open.is_some() && self.tracing.waits()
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
        self.follow_muted();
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
        Panel::top("transport").frame(frame).show(ui, |ui| {
            self.transport(ui);
            let ask = self.session.as_ref().and_then(|open| open.marks.asked());
            if let Some(ask) = ask {
                ui.add_space(4.0);
                ui.label(RichText::new(ask).size(15.0).color(look::ASK));
            }
        });
        Panel::bottom("kinds")
            .frame(frame)
            .show(ui, |ui| self.kinds(ui));
        let side = Panel::right("marks").frame(frame).exact_size(320.0);
        side.show(ui, |ui| self.side(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(look::GROUND))
            .show(ui, |ui| {
                self.trace_panel(ui);
                self.voices_panel(ui);
                if self.session.is_some() {
                    self.timeline(ui);
                } else {
                    self.empty(ui);
                }
            });
        let changes = self
            .muting
            .shown(self.track())
            .is_some_and(|(_, heard)| !heard);
        let busy = changes || self.playing() || self.opening.is_some() || self.held.is_some();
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
        let left = self.left.map(|[from, to]| {
            let open = self.session.as_ref();
            let sections = open.map_or(&[][..], |open| open.marks.sections());
            let own = |section: &&Section| [section.from, section.to] == [from, to];
            let name = match sections.iter().find(own) {
                Some(section) => section.name.clone(),
                None => format!("{} to {}", clock(from, 2), clock(to, 2)),
            };
            format!("Whole file. Esc: back to {name}")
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
                if let Some([from, to]) = self.stretch {
                    let long = format!("Repeats {:.0} ms: let go", 1000.0 * (to - from));
                    button(ui, &long, true, Act::Unselect);
                } else if let Some(name) = &left {
                    button(ui, name, false, Act::Unselect);
                }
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
            let made = |open: &Session| open.entries[self.track()].made.is_some();
            if self.session.as_ref().is_some_and(made) {
                let button = Button::new("Made of… (I)").selected(self.tracing.open);
                if ui.add(button).clicked() {
                    act = Some(Act::Trace);
                }
            }
            if self.voiced().is_some() {
                let text = match self.muting.muted.len() {
                    0 => "Unmute all".to_string(),
                    muted => format!("Unmute all {muted}"),
                };
                let muted = !self.muting.muted.is_empty();
                let button = Button::new(text).selected(muted);
                if ui.add_enabled(muted, button).clicked() {
                    act = Some(Act::Unmute);
                }
            }
            if self.session.is_some() && self.opening.is_some() {
                ui.label("Opening…");
            }
            if let Some(trouble) = &self.trouble {
                ui.label(RichText::new(trouble).color(look::CURSOR));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(open) = &mut self.session {
                    let says = says(&self.copied, ui, What::Done);
                    let copied = says.is_some();
                    let text = says.map(|says| says + ": paste it to Claude");
                    let text = text.unwrap_or("Done: copy for Claude".into());
                    if ui.add(Button::new(text).selected(copied)).clicked() {
                        copy(&mut self.copied, ui, What::Done, done::report(open));
                    }
                    if let Some(key) = open.marks.key() {
                        ui.label(RichText::new(key).size(11.0).color(look::DIM));
                    }
                }
                let line = self.speaker.as_ref().map_or("", |speaker| &speaker.line);
                ui.label(RichText::new(line).size(11.0).color(look::DIM));
            });
        });
        if self.voiced().is_some() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Without:").size(11.0).color(look::DIM));
                for (k, (name, hint)) in piece::STAGES.into_iter().enumerate() {
                    let button = Button::new(RichText::new(name).size(12.0));
                    let button = ui.add(button.selected(self.muting.stages[k]));
                    if button.on_hover_text(hint).clicked() {
                        act = Some(Act::Stage(k));
                    }
                }
            });
        }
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
            let says = says(&self.copied, ui, What::Path);
            if ui.button(says.unwrap_or("Copy the path".into())).clicked() {
                copy(&mut self.copied, ui, What::Path, path.clone());
            }
            let saved = "All you mark and write is saved by itself, at once, in";
            ui.label(RichText::new(saved).size(11.0).color(look::DIM));
            ui.label(RichText::new(path).size(11.0));
            if let Some(trouble) = &open.marks.trouble {
                let text = format!("They could not be written: {trouble}");
                ui.label(RichText::new(text).color(look::CURSOR));
            }
        });
    }

    fn side(&mut self, ui: &mut Ui) {
        self.writing = None;
        Panel::bottom("keys").frame(Frame::new()).show(ui, |ui| {
            ui.add_space(6.0);
            // With sections there is much to show above.
            let sections = self.session.as_ref();
            let sections = sections.is_some_and(|open| {
                let mut all = open.marks.sections().iter();
                all.any(|section| !section.own)
            });
            let keys = CollapsingHeader::new("Keys")
                .id_salt(sections)
                .default_open(!sections);
            keys.show(ui, |ui| {
                egui::Grid::new("help").spacing([10.0, 2.0]).show(ui, |ui| {
                    for (key, does) in keys::HELP {
                        ui.label(RichText::new(*key).size(11.0));
                        ui.label(RichText::new(*does).size(11.0).color(look::DIM));
                        ui.end_row();
                    }
                })
            });
        });
        let all = CentralPanel::default().frame(Frame::new());
        all.show(ui, |ui| {
            let all = ScrollArea::vertical().auto_shrink(false);
            all.show(ui, |ui| {
                self.sections(ui);
                self.comments(ui);
                self.marks(ui);
            });
        });
    }

    fn marks(&mut self, ui: &mut Ui) {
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
        for (number, mark) in marks {
            self.row(ui, number, &mark);
        }
    }

    /// The sections, each with the tracks, lit where something is marked in it.
    fn sections(&mut self, ui: &mut Ui) {
        let Some(open) = &self.session else { return };
        let sections = open.marks.sections().to_vec();
        if sections.iter().all(|section| section.removed) {
            return;
        }
        ui.label(RichText::new("Sections (, and . go through)").size(14.0));
        let mut enter = None;
        let list = ScrollArea::vertical().id_salt("sections").max_height(190.0);
        list.show(ui, |ui| {
            for (number, section) in sections.iter().enumerate() {
                if section.removed {
                    continue;
                }
                let Some(open) = &mut self.session else {
                    return;
                };
                let chosen = self.section == Some(number);
                let (fill, edge) = match chosen {
                    true => (look::ASK.gamma_multiply(0.18), look::ASK),
                    false => (look::PANEL, look::PANEL),
                };
                let frame = Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0, edge))
                    .inner_margin(Margin::symmetric(6, 2));
                let row = frame.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            for (n, entry) in open.entries.iter().enumerate().rev() {
                                let marked = open.marks.standing().any(|(_, mark)| {
                                    mark.track == entry.row.name
                                        && mark.section_number == Some(number + 1)
                                });
                                let name = look::short(n, &entry.row.name);
                                let (text, colour) = match marked {
                                    true => (format!("{name}✓"), look::DONE),
                                    false => (format!("{name}·"), look::DIM),
                                };
                                ui.label(RichText::new(text).size(11.0).color(colour));
                            }
                            let place = clock(section.from, 2);
                            ui.label(RichText::new(place).size(11.0).color(look::DIM));
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                let colour = if chosen { look::ASK } else { look::TEXT };
                                let title = RichText::new(look::titled(number, section));
                                ui.add(Label::new(title.color(colour)).truncate());
                            });
                        });
                    });
                });
                // In view, but where the hand has just scrolled.
                if chosen && self.shown != self.section {
                    row.response.scroll_to_me(None);
                    self.shown = self.section;
                }
                if chosen && section.own {
                    let mut name = section.name.clone();
                    let asked = self.writes == Some(Act::Name);
                    if asked {
                        self.writes = None;
                    }
                    let field = written(ui, ("name", number), &mut name, "its name (A)", asked);
                    if field.has_focus() {
                        self.writing = Some(Act::Name);
                    }
                    if field.changed() {
                        open.marks.rename(number, name);
                    }
                }
                if row.response.interact(egui::Sense::click()).clicked() {
                    enter = Some(number);
                }
            }
        });
        ui.add_space(8.0);
        if let Some(number) = enter {
            self.enter(number);
        }
    }

    /// A line for each track, on the section that is chosen, or else on the whole of it.
    fn comments(&mut self, ui: &mut Ui) {
        let heard = self.track();
        let Some(open) = &self.session else {
            return;
        };
        let stretch = self.stretch.zip(self.section);
        let (title, colour) = match stretch {
            Some((_, number)) => {
                let section = &open.marks.sections()[number];
                (format!("On {}", look::titled(number, section)), look::ASK)
            }
            None => ("On the whole file".to_string(), look::TEXT),
        };
        ui.label(RichText::new(title).size(14.0).color(colour));
        let rows: Vec<_> = open
            .marks
            .tracks()
            .iter()
            .enumerate()
            .map(|(n, row)| {
                let mark = stretch.and_then(|(ends, _)| open.commented(n, ends));
                let text = match (stretch, mark) {
                    (None, _) => row.verdict.clone(),
                    (_, Some(mark)) => open.marks.all()[mark].note.clone(),
                    _ => String::new(),
                };
                (row.name.clone(), mark, text)
            })
            .collect();
        for (n, (name, mark, mut text)) in rows.into_iter().enumerate() {
            ui.horizontal(|ui| {
                let colour = if n == heard { look::WAVE } else { look::DIM };
                ui.label(RichText::new(look::short(n, &name)).color(colour));
                let asked = n == heard && self.writes == Some(Act::Judge);
                if asked {
                    self.writes = None;
                }
                let hint = if n == heard {
                    "N: write; Enter: done"
                } else {
                    ""
                };
                let field = written(ui, (self.section, n), &mut text, hint, asked);
                if field.has_focus() {
                    self.writing = Some(Act::Judge);
                }
                // Whose line is written is heard.
                if field.gained_focus() && n != heard {
                    self.switch(n);
                }
                let Some(open) = self.session.as_mut().filter(|_| field.changed()) else {
                    return;
                };
                let Some((ends, _)) = stretch else {
                    return open.marks.judge(&name, text);
                };
                let new = || open.mark(n, Kind::Other, ends, Made::Dragged, self.section);
                self.chosen = Some(mark.unwrap_or_else(new));
                self.change(|mark| mark.note = text);
            });
        }
        ui.add_space(8.0);
    }

    /// A mark in the list; the chosen one with its note, to be written.
    fn row(&mut self, ui: &mut Ui, number: usize, mark: &crate::marks::Mark) {
        let chosen = self.chosen == Some(number);
        let writes = chosen && self.alone(number);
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
            ui.horizontal_wrapped(|ui| {
                let colour = look::kind_colour(mark.kind);
                let entries = self.session.iter().flat_map(|open| &open.entries);
                let track = entries
                    .map(|entry| &entry.row.name)
                    .position(|n| *n == mark.track);
                let track = look::short(track.unwrap_or(0), &mark.track);
                ui.label(RichText::new(track).size(11.0).color(look::DIM));
                ui.label(RichText::new(mark.kind.name()).color(colour));
                ui.label(RichText::new(place).size(11.0));
                ui.label(RichText::new(strength).size(9.0).color(colour));
                let section = mark.section.as_deref().unwrap_or_default();
                let section = RichText::new(section).size(11.0).color(look::DIM);
                ui.add(Label::new(section).truncate());
            });
            if !mark.note.is_empty() && !writes {
                let note = RichText::new(&mark.note).size(11.0).color(look::DIM);
                ui.add(Label::new(note).truncate());
            }
        });
        let click = shown.response.interact(egui::Sense::click());
        if click.clicked() {
            self.choose(number);
        }
        if !writes {
            return;
        }
        let asked = self.writes == Some(Act::Note);
        if asked {
            self.writes = None;
        }
        let mut note = mark.note.clone();
        let field = written(
            ui,
            ("note", number),
            &mut note,
            "N: write; Enter: done",
            asked,
        );
        if field.has_focus() {
            self.writing = Some(Act::Note);
        }
        if field.changed() {
            self.change(|mark| mark.note = note);
        }
    }
}

/// A field for a line or more, which takes the keys when `asked` and gives them back at Enter.
fn written(
    ui: &mut Ui,
    id: impl egui::AsIdSalt,
    text: &mut String,
    hint: &str,
    asked: bool,
) -> Response {
    let field = TextEdit::multiline(text).hint_text(hint).return_key(None);
    let field = field.id_salt(id);
    let field = ui.add(field.desired_rows(1).desired_width(f32::INFINITY));
    if asked {
        field.request_focus();
    }
    if field.has_focus() && ui.input(|input| input.key_pressed(Key::Enter)) {
        field.surrender_focus();
    }
    field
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
