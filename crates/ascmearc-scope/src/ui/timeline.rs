//! The timeline: the whole at the top, a ruler with the piece's bars, and a lane for each track, all on one time.
//! The waves are drawn from the samples that the speaker reads.

use super::App;
use super::look::{self, kind_colour};
use crate::marks::{Mark, Section};
use crate::track::Track;
use eframe::egui::{
    Align2, Color32, CursorIcon, FontId, Mesh, Painter, PointerButton, Pos2, Rect, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, pos2, vec2,
};

const OVERVIEW: f32 = 40.0;
const RULER: f32 = 22.0;
/// Where the lanes' names stand.
const GUTTER: f32 = 150.0;
const GAP: f32 = 6.0;
/// The least that is shown, in seconds.
const CLOSEST: f64 = 0.002;

/// A stretch of time over a stretch of the window.
#[derive(Clone, Copy)]
struct Scale {
    from: f64,
    to: f64,
    rect: Rect,
}

impl Scale {
    fn x(self, at: f64) -> f32 {
        let part = (at - self.from) / (self.to - self.from);
        self.rect.left() + part as f32 * self.rect.width()
    }

    fn at(self, x: f32) -> f64 {
        let part = f64::from((x - self.rect.left()) / self.rect.width());
        self.from + part * (self.to - self.from)
    }

    /// The part of the window from `from` to `to`, a pixel wide at least.
    fn stretch(self, [from, to]: [f64; 2]) -> Rect {
        let (left, right) = (self.x(from), self.x(to));
        let across = left..=right.max(left + 1.0);
        Rect::from_x_y_ranges(across, self.rect.y_range()).intersect(self.rect)
    }
}

/// `at` in minutes and seconds, with `places` after the point.
pub fn clock(at: f64, places: usize) -> String {
    let unit = 10_f64.powi(places as i32);
    let at = (at.max(0.0) * unit).round() / unit;
    let wide = if places == 0 { 2 } else { places + 3 };
    format!("{}:{:0wide$.places$}", (at / 60.0) as u64, at % 60.0)
}

fn box_of(mesh: &mut Mesh, x: f32, y: [f32; 2], colour: Color32) {
    mesh.add_colored_rect(
        Rect::from_min_max(pos2(x, y[0]), pos2(x + 1.0, y[1])),
        colour,
    );
}

/// The wave of `track` over `scale`, the sample `loudest` as high as there is room.
fn wave(painter: &Painter, track: &Track, (scale, loudest): (Scale, f32), colour: Color32) {
    let rate = f64::from(track.rate);
    let (middle, high) = (scale.rect.center().y, 0.48 * scale.rect.height());
    let y = |sample: f32| middle - sample / loudest * high;
    let width = scale.rect.width().max(1.0) as usize;
    let each = (scale.to - scale.from) * rate / width as f64;
    if each < 2.0 {
        // So close that each sample is seen.
        let first = (scale.from * rate).floor().max(0.0) as usize;
        let last = ((scale.to * rate).ceil().max(0.0) as usize).min(track.ready());
        for side in 0..2 {
            let point =
                |at: usize| pos2(scale.x(at as f64 / rate), y(track.frame(at as i64)[side]));
            let points: Vec<Pos2> = (first..last).map(point).collect();
            let colour = if side == 0 {
                colour
            } else {
                colour.gamma_multiply(0.55)
            };
            if each < 0.2 {
                for &point in &points {
                    painter.circle_filled(point, 1.8, colour);
                }
            }
            painter.add(Shape::line(points, Stroke::new(1.0, colour)));
        }
        return;
    }
    let mut mesh = Mesh::default();
    for column in 0..width {
        let from = scale.from * rate + column as f64 * each;
        let [from, to] = [from, from + each].map(|at| at.max(0.0) as usize);
        if let Some([low, top]) = track.span(from, to.max(from + 1)) {
            let (up, down) = (y(top), y(low));
            let x = scale.rect.left() + column as f32;
            box_of(&mut mesh, x, [up.min(down - 1.0), down], colour);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// A step between two lines of the ruler, that leaves room for its numbers.
fn step(span: f64, width: f32) -> f64 {
    let least = span / f64::from(width / 90.0).max(1.0);
    let ten = 10_f64.powf(least.log10().floor());
    let steps = [1.0, 2.0, 5.0, 10.0].map(|n| n * ten);
    let steps = steps
        .into_iter()
        .chain([15.0, 30.0, 60.0, 120.0, 300.0, 600.0]);
    let fits = |step: &f64| *step >= least && (*step < 10.0 || step.rem_euclid(5.0) == 0.0);
    steps.filter(fits).fold(f64::INFINITY, f64::min).min(3600.0)
}

impl App {
    /// The view held to the session, and its time at least [`CLOSEST`].
    pub(super) fn show_from(&mut self, from: f64, span: f64) {
        let whole = self
            .session
            .as_ref()
            .map_or(1.0, |open| open.seconds())
            .max(CLOSEST);
        let span = span.clamp(CLOSEST, whole);
        let from = from.clamp(0.0, whole - span);
        self.view = [from, from + span];
    }

    /// `by` times closer, about `at`.
    pub(super) fn zoom(&mut self, by: f64, at: f64) {
        let [from, to] = self.view;
        let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
        let span = (to - from) / by;
        self.show_from(at - part * span, span);
    }

    pub(super) fn timeline(&mut self, ui: &mut Ui) {
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, look::GROUND);
        let whole =
            Rect::from_min_size(area.min, vec2(area.width(), OVERVIEW)).shrink2(vec2(0.0, 2.0));
        let whole = whole
            .with_min_x(area.left() + GUTTER)
            .with_max_x(area.right() - GAP);
        let sections = self.session.as_ref();
        let sections = sections.is_some_and(|open| !open.marks.sections().is_empty());
        let rows = if sections { 3.0 } else { 2.0 };
        let ruler = Rect::from_min_size(whole.left_bottom(), vec2(whole.width(), rows * RULER));
        let lanes = Rect::from_min_max(
            ruler.left_bottom(),
            pos2(whole.right(), area.bottom() - GAP),
        );
        let Some(open) = &self.session else {
            return;
        };
        let count = open.entries.len();
        let high = lanes.height() / count as f32;
        let lane = |n: usize| {
            let top = lanes.min + Vec2::new(0.0, n as f32 * high);
            Rect::from_min_size(top, vec2(lanes.width(), high - GAP))
        };
        let seconds = open.seconds().max(CLOSEST);
        let all = Scale {
            from: 0.0,
            to: seconds,
            rect: whole,
        };
        let [from, to] = self.view;
        let view = |rect: Rect| Scale { from, to, rect };
        let now = self.cursor();
        let (heard, playing) = (self.track(), self.playing());

        // One height for all tracks, so that they can be compared.
        let spans = open
            .entries
            .iter()
            .filter_map(|entry| entry.track.span(0, usize::MAX));
        let loudest = spans.fold(0.01_f32, |most, [low, high]| most.max(high).max(-low));

        painter.rect_filled(whole, 2.0, look::LANE);
        wave(
            &painter,
            &open.entries[heard].track,
            (all, loudest),
            look::QUIET,
        );
        for (_, mark) in open.marks.standing() {
            let colour = kind_colour(mark.kind).gamma_multiply(0.7);
            painter.rect_filled(all.stretch([mark.from, mark.to]), 0.0, colour);
        }
        self.shade(&painter, all);
        let shown = all.stretch(self.view);
        painter.rect(
            shown,
            2.0,
            look::VEIL,
            Stroke::new(1.0, look::TEXT),
            StrokeKind::Inside,
        );
        painter.vline(all.x(now), whole.y_range(), Stroke::new(1.0, look::CURSOR));

        self.ruler(&painter, view(ruler));
        let brackets = self.brackets(&painter, view(ruler.with_min_y(ruler.top() + 2.0 * RULER)));
        for (n, entry) in open.entries.iter().enumerate() {
            let scale = view(lane(n));
            let own = n == heard;
            painter.rect_filled(scale.rect, 2.0, if own { look::LANE } else { look::GROUND });
            let middle = scale.rect.center().y;
            painter.hline(scale.rect.x_range(), middle, Stroke::new(1.0, look::LINE));
            wave(
                &painter,
                &entry.track,
                (scale, loudest),
                if own { look::WAVE } else { look::QUIET },
            );
            if !entry.track.done() {
                let ready = entry.track.ready() as f64 / f64::from(entry.track.rate);
                let rest = scale.stretch([ready.max(scale.from), scale.to.max(ready)]);
                if ready < scale.to {
                    painter.rect_filled(rest, 0.0, look::UNMADE);
                    let font = FontId::proportional(12.0);
                    let at = rest.left_top() + vec2(8.0, 8.0);
                    painter.text(at, Align2::LEFT_TOP, "still being made", font, look::DIM);
                }
            }
            self.shade(&painter, scale);
            self.name(&painter, n, lane(n));
        }
        // The nearest mark under the pointer, by what is drawn of it.
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let (mut under, mut tags) = (None, Vec::new());
        for (number, mark) in open.marks.standing() {
            let on = open
                .entries
                .iter()
                .position(|entry| entry.row.name == mark.track);
            let Some(n) = on else { continue };
            let chosen = self.chosen == Some(number);
            let tag = flag(&painter, mark, view(lane(n)), chosen, &tags);
            tags.push(tag);
            if pointer.is_some_and(|at| tag.contains(at)) {
                under = Some(number);
            }
        }
        if let Some((_, from, _)) = self.held {
            let rect = view(lane(heard)).stretch([from, now]);
            painter.rect_filled(rect, 0.0, look::VEIL);
        }
        if (self.view[0]..=self.view[1]).contains(&now) {
            let x = view(lanes).x(now);
            let down = ruler.top()..=lanes.bottom();
            painter.vline(x, down, Stroke::new(1.5, look::CURSOR));
        }

        // The hand.
        let Some(at) = pointer else { return };
        let (scale, inside) = (view(lanes), lanes.contains(at));
        // The other end of the stretch whose edge is at `x`.
        let stretch = self.stretch.filter(|_| !self.fixed());
        let edge = |x: f32| {
            let near = |end: f64| (scale.x(end) - x).abs() < 5.0;
            let [from, to] = stretch?;
            near(to).then_some(from).or(near(from).then_some(to))
        };
        if inside {
            let icon = if under.is_some() {
                CursorIcon::PointingHand
            } else if edge(at.x).is_some() {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::Text
            };
            ui.ctx().set_cursor_icon(icon);
            let (wheel, pinch) =
                ui.input(|input| (input.smooth_scroll_delta(), input.zoom_delta()));
            if wheel.x != 0.0 {
                let span = self.view[1] - self.view[0];
                self.follow = false;
                self.show_from(
                    self.view[0] - f64::from(wheel.x / lanes.width()) * span,
                    span,
                );
            }
            let closer = f64::from(pinch) * f64::from(wheel.y / 200.0).exp();
            if closer != 1.0 {
                self.zoom(closer, scale.at(at.x));
            }
        }
        let pressed = ui.input(|input| input.pointer.press_origin());
        let began = pressed.unwrap_or(at);
        if whole.expand(2.0).contains(began) && response.is_pointer_button_down_on() {
            let span = self.view[1] - self.view[0];
            self.follow = false;
            self.show_from(all.at(at.x) - span / 2.0, span);
        } else if response.dragged_by(PointerButton::Primary)
            && lanes.union(ruler).contains(began)
            // A slow click that shook is none.
            && (self.anchor.is_some() || (at.x - began.x).abs() > 6.0)
        {
            let anchor = self.anchor.unwrap_or_else(|| {
                // An edge is taken along; else it is another stretch.
                edge(began.x).unwrap_or_else(|| {
                    (self.chosen, self.section) = (None, None);
                    if began.y > lanes.top() {
                        self.switch(((began.y - lanes.top()) / high) as usize);
                    }
                    scale.at(began.x).clamp(0.0, seconds)
                })
            });
            self.anchor = Some(anchor);
            let to = scale.at(at.x).clamp(0.0, seconds);
            self.stretch = Some([anchor.min(to), anchor.max(to)]);
        } else if response.clicked() && at.y >= ruler.top() {
            if let Some(number) = under {
                self.choose(number);
            } else if let Some(number) = brackets.iter().position(|rect| rect.contains(at)) {
                self.enter(number);
            } else if at.x < lanes.left() {
                self.switch(((at.y - lanes.top()).max(0.0) / high) as usize);
            } else {
                if at.y > lanes.top() {
                    self.switch(((at.y - lanes.top()) / high) as usize);
                }
                let to = scale.at(at.x);
                if self.stretch.is_none_or(|[a, b]| (a..=b).contains(&to)) {
                    self.go(to);
                    self.chosen = self.chosen.filter(|_| self.stretch.is_some());
                }
            }
        }
        if response.drag_stopped()
            && self.anchor.take().is_some()
            && let Some(stretch) = self.stretch
        {
            self.lock(stretch);
        }
        // It turns the page with the cursor.
        if playing && self.follow {
            let span = self.view[1] - self.view[0];
            if !(self.view[0]..self.view[0] + 0.95 * span).contains(&now) {
                self.show_from(now - 0.05 * span, span);
            }
        }
    }

    /// The sections as brackets with their numbers and names, and where each is.
    fn brackets(&self, painter: &Painter, scale: Scale) -> Vec<Rect> {
        let sections = self
            .session
            .iter()
            .flat_map(|open| open.marks.sections())
            .enumerate();
        let mut taken = f32::MIN;
        let one = |(number, section): (usize, &Section)| {
            let shown = section.from < scale.to && scale.from < section.to;
            if !shown {
                return Rect::NOTHING;
            }
            let own = self.section == Some(number);
            let colour = if own { look::ASK } else { look::DIM };
            let rect = scale.stretch([section.from, section.to]);
            let rect = rect.with_max_y(rect.bottom() - 2.0);
            let (top, bottom) = (rect.bottom() - 4.0, rect.bottom());
            let line = [
                pos2(rect.left(), bottom),
                pos2(rect.left(), top),
                pos2(rect.right(), top),
                pos2(rect.right(), bottom),
            ];
            let width = if own { 2.0 } else { 1.0 };
            painter.add(Shape::line(line.to_vec(), Stroke::new(width, colour)));
            // Its name if there is room after the last one's; else its number.
            let font = FontId::proportional(11.0);
            let text = |text: String| painter.layout_no_wrap(text, font.clone(), colour);
            let mut name = text(format!("{} {}", number + 1, section.name));
            let left = rect.left().max(taken + 6.0);
            if left > rect.left() + 12.0 {
                name = text((number + 1).to_string());
            }
            let at = pos2(rect.left(), top - name.size().y - 1.0);
            let all = Rect::from_min_size(at, name.size()).union(rect);
            taken = at.x + name.size().x;
            painter.galley(at, name, colour);
            all
        };
        sections.map(one).collect()
    }

    /// Dims all but the stretch that is chosen.
    fn shade(&self, painter: &Painter, scale: Scale) {
        let Some([from, to]) = self.stretch else {
            return;
        };
        let [left, right] = [from, to].map(|at| scale.rect.x_range().clamp(scale.x(at)));
        let edges = [scale.rect.with_max_x(left), scale.rect.with_min_x(right)];
        for rest in edges {
            painter.rect_filled(rest, 0.0, look::SHADE);
        }
        for (at, x) in [(from, left), (to, right)] {
            if (scale.from..=scale.to).contains(&at) {
                painter.vline(x, scale.rect.y_range(), Stroke::new(1.0, look::TEXT));
            }
        }
    }

    fn ruler(&self, painter: &Painter, scale: Scale) {
        let font = FontId::proportional(11.0);
        let step = step(scale.to - scale.from, scale.rect.width());
        let places = (-step.log10().floor()).max(0.0) as usize;
        let first = (scale.from / step).ceil() as i64;
        for line in (first..)
            .map(|n| n as f64 * step)
            .take_while(|&at| at < scale.to)
        {
            let top = pos2(scale.x(line), scale.rect.top());
            painter.vline(
                top.x,
                top.y + RULER - 5.0..=top.y + RULER,
                Stroke::new(1.0, look::DIM),
            );
            painter.text(
                top + vec2(3.0, 5.0),
                Align2::LEFT_TOP,
                clock(line, places),
                font.clone(),
                look::DIM,
            );
        }
        let bars = self
            .session
            .as_ref()
            .map(|open| &open.entries[self.track()].bars);
        let mut free = f32::MIN;
        for bar in bars.into_iter().flatten() {
            if !(scale.from..scale.to).contains(&bar.at) {
                continue;
            }
            let top = pos2(scale.x(bar.at), scale.rect.top() + RULER);
            if top.x < free {
                continue;
            }
            painter.vline(
                top.x,
                top.y..=scale.rect.bottom(),
                Stroke::new(1.0, look::LINE),
            );
            let text = painter.text(
                top + vec2(3.0, 4.0),
                Align2::LEFT_TOP,
                &bar.name,
                font.clone(),
                look::TEXT,
            );
            free = text.right() + 6.0;
        }
    }

    /// What stands before a lane.
    fn name(&self, painter: &Painter, n: usize, lane: Rect) {
        let Some(open) = &self.session else { return };
        let entry = &open.entries[n];
        let own = n == self.track();
        let left = pos2(lane.left() - GUTTER + 10.0, lane.top() + 6.0);
        let mut lines = vec![(
            open.title(n),
            14.0,
            if own { look::WAVE } else { look::TEXT },
        )];
        let mut line = |text: String| lines.push((text, 11.0, look::DIM));
        line(format!("key {}{}", n + 1, if own { ", heard" } else { "" }));
        if let Some(commit) = entry.row.commit.as_ref().filter(|_| !open.marks.hidden()) {
            line(format!("commit {}", &commit[..commit.len().min(9)]));
        }
        let (ready, len) = (entry.track.ready(), entry.track.len().max(1));
        match entry.facts.loudness.get() {
            Some(Some(lufs)) => line(format!("{lufs:.1} LUFS")),
            Some(None) => line("silent".into()),
            None => line(format!("{} % ready", 100 * ready / len)),
        }
        if let Some(trouble) = entry.facts.trouble.get() {
            lines.push((trouble.clone(), 11.0, look::CURSOR));
        }
        let mut at = left;
        for (text, size, colour) in lines {
            let font = FontId::proportional(size);
            let text = painter.layout(text, font, colour, GUTTER - 16.0);
            let high = text.size().y;
            painter.galley(at, text, colour);
            at.y += high + 3.0;
        }
    }
}

/// Draws a mark over its lane, its tag below those `tags` that are in its way, and says where that is.
fn flag(painter: &Painter, mark: &Mark, scale: Scale, chosen: bool, tags: &[Rect]) -> Rect {
    if mark.to < scale.from || mark.from > scale.to {
        return Rect::NOTHING;
    }
    let colour = kind_colour(mark.kind);
    let rect = scale.stretch([mark.from, mark.to]);
    painter.rect_filled(
        rect,
        0.0,
        colour.gamma_multiply(if chosen { 0.35 } else { 0.18 }),
    );
    painter.vline(
        rect.left(),
        rect.y_range(),
        Stroke::new(if chosen { 2.0 } else { 1.0 }, colour),
    );
    let font = FontId::proportional(11.0);
    let text = painter.layout_no_wrap(mark.kind.name().into(), font, look::GROUND);
    let mut tag = Rect::from_min_size(rect.left_top(), text.size() + vec2(8.0, 4.0));
    while tags.iter().any(|other| other.shrink(1.0).intersects(tag)) {
        tag = tag.translate(vec2(0.0, tag.height() + 2.0));
    }
    painter.rect_filled(tag, 2.0, colour);
    if chosen {
        painter.rect_stroke(tag, 2.0, Stroke::new(1.5, look::TEXT), StrokeKind::Outside);
    }
    painter.galley(tag.min + vec2(4.0, 2.0), text, look::GROUND);
    tag
}
