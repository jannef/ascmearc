//! What the stretch that is chosen was made of, or else where the cursor stands, under the timeline: a [`Trace`], made
//! on a thread of its own. A row that is clicked shows on the timeline where it is heard, and how far it listened.

use super::timeline::Scale;
use super::{App, Kind, What, copy, look, says};
use crate::trace::{Made, OUTSIDE, Source, Trace};
use eframe::egui::{
    CollapsingHeader, Frame, Label, Margin, Painter, Panel, RichText, ScrollArea, Sense, Ui,
};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// A track, some of its seconds, whether they were there, and the voices that are muted.
type Asked = (usize, [f64; 2], bool, BTreeSet<u16>);

/// What is said when its thread is gone and has told nothing.
pub(super) const BROKE: &str = "The trace broke off. The terminal says why; a bug of the scope.";

#[derive(Default)]
pub(super) struct Tracing {
    pub open: bool,
    /// The one that is being made.
    pub making: Option<(Asked, Receiver<Result<Trace, String>>)>,
    pub made: Option<(Asked, Result<Trace, String>)>,
    /// The source and its row that are shown on the timeline.
    picked: Option<(usize, usize)>,
    /// Whether to copy it once it is there, and whether that was kept with a mark.
    copy: bool,
    kept: bool,
}

impl Tracing {
    pub fn waits(&self) -> bool {
        let whole = |(asked, _): &(Asked, _)| asked.2;
        let made = self.made.as_ref().is_some_and(whole);
        self.open && (self.making.is_some() || !made || self.copy)
    }

    /// What was made, once it is there, or that it won't be.
    pub fn take(&mut self) {
        let Some((asked, told)) = &self.making else {
            return;
        };
        let made = match told.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(BROKE.into()),
        };
        self.made = Some((asked.clone(), made));
        (self.making, self.picked) = (None, None);
    }

    pub fn copy(&mut self) {
        (self.open, self.copy) = (true, true);
    }
}

impl App {
    /// What is to be traced: while it plays on, that of before.
    fn to_trace(&self) -> Option<Asked> {
        let entry = self.session.as_ref()?.entries.get(self.track())?;
        let ends = match self.stretch {
            Some(ends) => ends,
            None if self.playing() || self.drag.is_some() => return None,
            None => [self.cursor(); 2],
        };
        let there = |made: &Arc<_>| Made::ready(made, &entry.track, ends);
        let ready = entry.made.as_ref().is_none_or(there);
        Some((self.track(), ends, ready, self.muting.muted.clone()))
    }

    /// Goes on with the trace, and copies what is there if it was asked for.
    fn trace(&mut self, ui: &Ui) {
        self.tracing.take();
        let asked = self.to_trace();
        let Some(open) = &self.session else { return };
        let known = self.tracing.made.as_ref().map(|(asked, _)| asked);
        if let Some(asked) = asked.filter(|asked| Some(asked) != known)
            && self.drag.is_none()
            && self.tracing.making.is_none()
        {
            let (track, ends, _, muted) = asked.clone();
            let entry = &open.entries[track];
            match &entry.made {
                // A score's name tells what is heard.
                _ if open.marks.hidden() => {
                    let no = "The names are hidden, and a trace would tell them.";
                    self.tracing.made = Some((asked, Err(no.into())));
                }
                None => self.tracing.made = Some((asked, Err(OUTSIDE.into()))),
                Some(made) => {
                    let (tell, told) = channel();
                    let (made, track) = (Arc::clone(made), Arc::clone(&entry.track));
                    let context = ui.ctx().clone();
                    std::thread::spawn(move || {
                        let (trace, names) = (made.trace(&track, ends), made.names(&muted));
                        let _ = tell.send(trace.map(|trace| trace.heard_without(&muted, &names)));
                        context.request_repaint();
                    });
                    self.tracing.making = Some((asked, told));
                }
            }
        }
        if self.tracing.copy
            && self.tracing.making.is_none()
            && let Some(((track, ends, ..), made)) = &self.tracing.made
        {
            self.tracing.copy = false;
            let Ok(trace) = made else { return };
            let text = trace.to_string();
            copy(&mut self.copied, ui, What::Trace, text.clone());
            let mark = self.session.as_mut().and_then(|open| {
                let number = open.commented(*track, *ends)?;
                let keep = |mark: &mut crate::marks::Mark| mark.trace = Some(text);
                open.marks.change(number, keep);
                Some(())
            });
            self.tracing.kept = mark.is_some();
        }
    }

    pub(super) fn trace_panel(&mut self, ui: &mut Ui) {
        if !self.tracing.open || self.session.is_none() {
            return;
        }
        self.trace(ui);
        let frame = Frame::new()
            .fill(look::PANEL)
            .inner_margin(Margin::symmetric(10, 6));
        let panel = Panel::bottom("trace").frame(frame).resizable(true);
        panel.default_size(240.0).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            let says = says(&self.copied, ui, What::Trace);
            let (tracing, focus) = (&mut self.tracing, &mut self.focus);
            let title = match (&tracing.making, &tracing.made) {
                (Some(_), _) => "Making it again…",
                (None, Some((_, Ok(trace)))) => &trace.title,
                (None, Some((_, Err(trouble)))) => trouble,
                (None, None) => "Stop, or choose a section, to see what it was made of.",
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(13.0).color(look::ASK));
                let kept = match tracing.kept {
                    true => "; it is kept with the mark in the file",
                    false => "",
                };
                let says = says.map(|says| says + kept);
                let hint = says.unwrap_or("Y: copy; I: close".into());
                ui.label(RichText::new(hint).size(11.0).color(look::DIM));
            });
            let Some((asked, Ok(trace))) = &tracing.made else {
                return;
            };
            let old = tracing.making.is_some();
            let all = ScrollArea::both().auto_shrink(false);
            all.show(ui, |ui| {
                ui.set_opacity(if old { 0.4 } else { 1.0 });
                // The voice in focus first, then as they are: the loudest first, and at the end what all pass.
                let mut all: Vec<_> = trace.sources.iter().enumerate().collect();
                let mut picked = *focus;
                let own = |source: &Source| source.channel.is_some() && source.channel == *focus;
                all.sort_by_key(|(_, source)| !own(source));
                for (n, source) in all {
                    let title = RichText::new(&source.title).size(12.0);
                    let open = own(source) || source.channel.is_none() || source.trouble();
                    let one = CollapsingHeader::new(title)
                        .id_salt((asked.1.map(f64::to_bits), n, *focus))
                        .default_open(open);
                    let shown = one.show(ui, |ui| {
                        for (k, row) in source.rows.iter().enumerate() {
                            let picked = tracing.picked == Some((n, k));
                            let colour = if picked { look::ASK } else { look::TEXT };
                            let text = RichText::new(row.to_string()).size(11.0).color(colour);
                            let label = Label::new(text).extend().sense(Sense::click());
                            if ui.add(label).clicked() {
                                tracing.picked = (!picked).then_some((n, k));
                            }
                        }
                    });
                    if shown.header_response.clicked() {
                        picked = source.channel.or(picked);
                    }
                }
                *focus = picked;
            });
        });
    }

    /// Where the row that is picked is heard, and more faintly how far it listened.
    pub(super) fn traced(&self, painter: &Painter, scale: Scale, track: usize) {
        let (true, Some((n, k))) = (self.tracing.open, self.tracing.picked) else {
            return;
        };
        let Some((asked, Ok(trace))) = &self.tracing.made else {
            return;
        };
        if asked.0 != track {
            return;
        }
        let row = trace.sources.get(n).and_then(|source| source.rows.get(k));
        let Some(row) = row else { return };
        let colour = look::kind_colour(Kind::Distant);
        for (ends, share) in [(row.heard, 0.12), (row.made, 0.3)] {
            if let Some([from, to]) = ends.filter(|ends| ends[0] < scale.to && scale.from < ends[1])
            {
                let band = scale.stretch([from, to]);
                painter.rect_filled(band, 0.0, colour.gamma_multiply(share));
            }
        }
    }
}
