//! Bar lines, bar rests, endings, and overlays: where a voice's written bars begin and end
//! (§4.5, §4.8 to §4.10, §7.4), and what the open bar knows.

use super::notes::{graces_alone, is_dynamic, is_fermata, is_hairpin};
use super::{Overlay, R, VoiceWalk, WBar, WItem, Walker, overflow, problem};
use crate::abc::ast::{BarLine, Ending, Span};
use crate::expand::Problem;
use crate::expand::key::BarAccidentals;
use crate::expand::timeline::Mark;
use crate::time::Time;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

impl Walker {
    pub(super) fn bar_rest(&mut self, bars: u32, span: Span) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        if v.meter.is_none() {
            return Err(problem(
                span,
                "4.5",
                "bar rest",
                "a bar rest in free meter: a bar has no length here, so write a rest's".into(),
            ));
        }
        if !v.open().is_empty() || v.overlay.is_some() || !v.graces.is_empty() {
            return Err(bar_rest_alone(span));
        }
        if bars == 0 {
            return Err(problem(span, "4.5", "bar rest", "a rest of no bars".into()));
        }
        if u64::from(bars) > self.max_bars {
            return Err(problem(
                span,
                "4.5",
                "bar rest",
                format!("{bars} bars of rest: more than a piece may hold"),
            ));
        }
        v.bar_rest = Some((bars, span));
        Ok(())
    }

    pub(super) fn ending(&mut self, e: &Ending) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        if !v.open().is_empty() || v.overlay.is_some() || v.bar_rest.is_some() {
            return Err(problem(
                e.span,
                "4.10",
                "ending",
                "an ending starts at a bar line".into(),
            ));
        }
        v.open_mut().ending = Some((e.passes.clone(), e.span));
        Ok(())
    }

    pub(super) fn overlay(&mut self, span: Span, count: u32) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        v.check_clean("voice overlay")?;
        let origin = match &v.overlay {
            Some(o) => {
                if o.time != o.origin {
                    return Err(problem(
                        span,
                        "7.4",
                        "voice overlay",
                        format!(
                            "the overlay holds {} of music where its bars hold {}: an overlay \
                             adds one complete bar's worth for each &",
                            o.time
                                .checked_sub(v.bars[o.bar].start)
                                .unwrap_or(Time::ZERO),
                            o.origin
                                .checked_sub(v.bars[o.bar].start)
                                .unwrap_or(Time::ZERO)
                        ),
                    ));
                }
                o.origin
            }
            None => v.now(),
        };
        let layer = v.overlay.as_ref().map_or(1, |o| o.layer + 1);
        // §7.4: set back by `count` bar lines, counting the bar lines before the time point.
        let starts: Vec<(usize, Time)> = v
            .bars
            .iter()
            .enumerate()
            .map(|(i, b)| (i, b.start))
            .filter(|(_, s)| *s < origin)
            .collect();
        let Some(&(bar, _)) = starts.iter().rev().nth(count as usize - 1) else {
            return Err(problem(
                span,
                "7.4",
                "voice overlay",
                format!("an overlay set back by {count} bar lines goes back past the music"),
            ));
        };
        while v.accidentals.len() <= layer as usize {
            v.accidentals.push(BarAccidentals::default());
        }
        v.accidentals[layer as usize].clear();
        v.overlay = Some(Overlay {
            layer,
            origin,
            time: v.bars[bar].start,
            bar,
            span,
        });
        v.last = None;
        Ok(())
    }

    pub(super) fn bar_line(&mut self, b: &BarLine) -> R<()> {
        let i = self.current();
        let v = &mut self.voices[i];
        // Decorations waiting for a note are on the bar line (§4.14).
        let pending = core::mem::take(&mut v.marks);
        let mut dropped = Vec::new();
        for (m, span) in pending {
            match &m {
                Mark::Decoration(name) if is_fermata(name) => {
                    return Err(problem(
                        span,
                        "4.14",
                        "decoration",
                        "a fermata on a bar line is not played yet: it would add time where \
                         the score has none (put it on the note or rest before)"
                            .into(),
                    ));
                }
                // A dynamic or a hairpin's end holds from here on: it goes to the next note.
                Mark::Decoration(name) if is_dynamic(name) || is_hairpin(name) => {
                    v.marks.push((m, span))
                }
                Mark::Decoration(name) => dropped.push(name.clone()),
                // A slur that starts before a bar line starts on the next note.
                _ => v.marks.push((m, span)),
            }
        }
        if !v.graces.is_empty() {
            let span = v.graces[0].span;
            return Err(graces_alone(span));
        }
        if let Some(broken) = &v.broken {
            return Err(problem(
                broken.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm across a bar line".into(),
            ));
        }
        v.last_broken = false;
        let shape: String = b.shape.chars().filter(|c| *c != ':').collect();
        let section = shape.chars().count() >= 2 && shape != "[|]";
        let (end, start) = (b.repeat_end(), b.repeat_start());
        if let Some(o) = v.overlay.clone() {
            // A bar line in an overlay: the overlay must have reached the main music's next
            // bar line.
            let next = v.bars.get(o.bar + 1).map_or(o.origin, |n| n.start);
            if o.time != next {
                return Err(problem(
                    b.span,
                    "7.4",
                    "voice overlay",
                    format!(
                        "the overlay holds {} of music in a bar of {}: an overlay adds one \
                         complete bar's worth for each &",
                        o.time
                            .checked_sub(v.bars[o.bar].start)
                            .unwrap_or(Time::ZERO),
                        next.checked_sub(v.bars[o.bar].start).unwrap_or(Time::ZERO)
                    ),
                ));
            }
            let layer = o.layer as usize;
            v.accidentals[layer].clear();
            if o.time < o.origin {
                // Inside: on into the next bar.
                if end > 0 || start > 0 {
                    return Err(overlay_repeat(b.span));
                }
                v.overlay.as_mut().expect("an overlay").bar += 1;
                v.last = None;
                return Ok(());
            }
            // The overlay ends here. If the main bar was still open, this is its bar line
            // too; if it had closed, the main music is at a bar line already.
            v.overlay = None;
            v.last = None;
            let open_start = v.open().start;
            if o.origin == open_start {
                if end > 0 || start > 0 || section {
                    return Err(overlay_repeat(b.span));
                }
                return Ok(());
            }
        }
        if v.open().is_empty() && v.bar_rest.is_none() {
            // Two bar lines with nothing between (`|` at a line's end, `|:` at the next
            // line's start) are one.
            if end > 0 || section {
                let Some(previous) = v.closed_mut() else {
                    return Err(problem(
                        b.span,
                        "4.8",
                        "repeat",
                        "a repeat or a section ends before any music".into(),
                    ));
                };
                if end > 0 {
                    if previous.end_repeat.is_some() {
                        return Err(problem(
                            b.span,
                            "4.8",
                            "repeat",
                            "two repeat ends with no music between".into(),
                        ));
                    }
                    previous.end_repeat = Some((end, b.span));
                }
                previous.section_end |= section;
            }
            if start > 0 {
                v.open_mut().start_repeat = Some((start, b.span));
            }
            for a in &mut v.accidentals {
                a.clear();
            }
            for name in dropped {
                self.ignore(&format!("!{name}! on a bar line"));
            }
            return Ok(());
        }
        v.close(b.span)?;
        let closed = v.bars.len() - 2;
        if end > 0 {
            v.bars[closed].end_repeat = Some((end, b.span));
        }
        v.bars[closed].section_end = section;
        if start > 0 {
            v.open_mut().start_repeat = Some((start, b.span));
        }
        for name in dropped {
            self.ignore(&format!("!{name}! on a bar line"));
        }
        Ok(())
    }
}

impl VoiceWalk {
    pub(super) fn open(&self) -> &WBar {
        self.bars.last().expect("the open bar")
    }

    pub(super) fn open_mut(&mut self) -> &mut WBar {
        self.bars.last_mut().expect("the open bar")
    }

    pub(super) fn closed_mut(&mut self) -> Option<&mut WBar> {
        let n = self.bars.len();
        if n >= 2 {
            self.bars.get_mut(n - 2)
        } else {
            None
        }
    }

    pub(super) fn layer(&self) -> u32 {
        self.overlay.as_ref().map_or(0, |o| o.layer)
    }

    /// The time point, in the written order.
    pub(super) fn now(&self) -> Time {
        match &self.overlay {
            Some(o) => o.time,
            None => self
                .open()
                .start
                .checked_add(self.time)
                .unwrap_or(self.time),
        }
    }

    pub(super) fn now_in_bar(&self) -> Time {
        match &self.overlay {
            Some(o) => o
                .time
                .checked_sub(self.bars[o.bar].start)
                .unwrap_or(Time::ZERO),
            None => self.time,
        }
    }

    /// Moves the time point on.
    pub(super) fn advance(&mut self, by: Time, span: Span) -> R<()> {
        match &mut self.overlay {
            Some(o) => {
                o.time = o.time.checked_add(by).ok_or_else(|| overflow(span))?;
                let end = self.bars.get(o.bar + 1).map_or(o.origin, |n| n.start);
                if o.time > end {
                    return Err(problem(
                        span,
                        "7.4",
                        "voice overlay",
                        "the overlay runs past its bar: an overlay adds one complete bar's \
                         worth for each &"
                            .into(),
                    ));
                }
            }
            None => {
                self.time = self.time.checked_add(by).ok_or_else(|| overflow(span))?;
                let open = self.bars.last_mut().expect("the open bar");
                open.length = self.time;
            }
        }
        Ok(())
    }

    /// Nothing may wait for a note here.
    pub(super) fn check_clean(&self, at: &'static str) -> R<()> {
        if let Some(g) = self.graces.first() {
            return Err(graces_alone(g.span));
        }
        if let Some(b) = &self.broken {
            return Err(problem(
                b.span,
                "4.4",
                "broken rhythm",
                "a broken rhythm needs a note after it".into(),
            ));
        }
        if let Some((left, _, _, tspan)) = self.tuplets.first() {
            return Err(problem(
                *tspan,
                "4.13",
                "tuplet",
                format!("the tuplet wants {left} more notes before {at}"),
            ));
        }
        if let Some((m, mspan)) = self.marks.first() {
            let what = match m {
                Mark::Decoration(n) => format!("the decoration !{n}!"),
                _ => "the slur".to_string(),
            };
            return Err(problem(
                *mspan,
                "4.14",
                "decoration",
                format!("{what} has no note after it before {at}"),
            ));
        }
        Ok(())
    }

    /// Closes the open bar, and opens the next.
    pub(super) fn close(&mut self, span: Span) -> R<()> {
        let (meter, beat) = (self.meter, self.beat);
        let bar_rest = self.bar_rest.take();
        let first = self.bars.len() == 1;
        let open = self.bars.last_mut().expect("the open bar");
        if open.items.is_empty() && bar_rest.is_none() {
            open.span = span;
        }
        if let Some((count, rspan)) = bar_rest {
            // `Z4`: four bars of rest, each a bar of its own.
            let m = meter.expect("a bar rest has a meter");
            let template = open.clone();
            self.bars.pop();
            let mut start = template.start;
            for k in 0..count {
                let mut bar = WBar::new(start, Some(m), beat);
                bar.length = m;
                bar.span = rspan;
                if k == 0 {
                    bar.start_repeat = template.start_repeat;
                    bar.ending = template.ending.clone();
                    bar.tempo = template.tempo.clone();
                }
                bar.items.push(WItem {
                    offset: Time::ZERO,
                    advance: m,
                    layer: 0,
                    notes: Vec::new(),
                    rest: true,
                    marks: if k == 0 {
                        core::mem::take(&mut self.marks)
                            .into_iter()
                            .map(|(m, _)| m)
                            .collect()
                    } else {
                        Vec::new()
                    },
                    syllable: None,
                    graces: Vec::new(),
                    span: rspan,
                });
                bar.number = self.number;
                self.number += 1;
                start = start.checked_add(m).ok_or_else(|| overflow(rspan))?;
                self.bars.push(bar);
            }
        } else {
            // A first bar shorter than its meter is a pickup: bar 0.
            let pickup = first && open.meter.is_some_and(|m| open.length < m);
            if pickup {
                open.number = 0;
            } else {
                open.number = self.number;
                self.number += 1;
            }
        }
        let start = {
            let last = self.bars.last().expect("a bar");
            last.start
                .checked_add(last.length)
                .ok_or_else(|| overflow(span))?
        };
        self.bars.push(WBar::new(start, meter, beat));
        self.time = Time::ZERO;
        for a in &mut self.accidentals {
            a.clear();
        }
        self.last = None;
        Ok(())
    }
}

pub(super) fn bar_rest_alone(span: Span) -> Problem {
    problem(
        span,
        "4.5",
        "bar rest",
        "a bar rest fills its bars alone: put a bar line after it".into(),
    )
}

pub(super) fn overlay_repeat(span: Span) -> Problem {
    problem(
        span,
        "7.4",
        "voice overlay",
        "a repeat or a section line inside an overlay: write it in the voice's own music".into(),
    )
}
