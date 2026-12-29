//! The voices of a piece, a row for each, as a mixing program has its tracks: one is in focus and stands over the wave,
//! the others under it in the score's order. A click on one brings it into focus.

use super::timeline::{GAP, Scale, VOICES};
use super::{App, look};
use crate::trace::Made;
use crate::voices::{self, Voice};
use eframe::egui::{
    Align2, CursorIcon, FontId, Frame, Id, Painter, Panel, Pos2, Rect, ScrollArea, Sense, Stroke,
    Ui, pos2, vec2,
};
use std::sync::Arc;

/// How high a row is.
const ROW: f32 = 19.0;
/// How high that of the voice in focus is.
pub const FOCUSED: f32 = 58.0;
/// How much the timeline keeps.
const WAVE: f32 = 320.0;
/// Before a name: the room for what mutes its voice.
const BUTTONS: f32 = 44.0;

/// The size at which a name has room, 8 at least: then the end of a very long one is cut, where no two of a piece differ.
fn fits(name: &str) -> f32 {
    // A letter is 0.6 of its size wide.
    let room = VOICES - BUTTONS - 6.0;
    (room / (0.6 * name.chars().count() as f32)).clamp(8.0, 11.0)
}

impl App {
    /// The piece whose voices are shown, as the track that is heard has it: only where every track is of that one. Alone it
    /// has none while its name is hidden.
    pub(super) fn voiced(&self) -> Option<Arc<Made>> {
        let open = self.session.as_ref()?;
        let made = open.entries.get(self.track())?.made.as_ref()?;
        let mut mades = open.entries.iter().map(|entry| entry.made.as_ref());
        let same = mades.all(|one| one.is_some_and(|one| one.path == made.path));
        let told = open.entries.len() > 1 || !open.marks.hidden();
        (same && told).then(|| Arc::clone(made))
    }

    /// The seconds that are looked at: the stretch that is chosen, or the cursor's.
    fn looked(&self) -> [f64; 2] {
        let now = self.cursor();
        self.stretch.unwrap_or([now, now + 0.001])
    }

    /// The voice that is looked at.
    pub(super) fn focused<'a>(&mut self, made: &'a Made) -> Option<&'a Voice> {
        if self.focus.is_none() {
            self.focus = voices::first(&made.voices, self.looked());
        }
        let mut all = made.voices.iter();
        all.find(|voice| Some(voice.channel) == self.focus)
    }

    /// Brings the next voice into focus that sounds here.
    pub(super) fn next_voice(&mut self) {
        if let (Some(made), Some(now)) = (self.voiced(), self.focus) {
            self.focus = voices::next(&made.voices, now, self.looked()).or(self.focus);
        }
    }

    pub(super) fn voices_panel(&mut self, ui: &mut Ui) {
        let Some(made) = self.voiced() else { return };
        let now = self.cursor();
        let rest = made.voices.iter();
        let rest: Vec<_> = (rest.filter(|voice| Some(voice.channel) != self.focus)).collect();
        if rest.is_empty() {
            return;
        }
        // A dozen; but the wave has its room first.
        let most = (ui.available_height() - WAVE).max(2.0 * ROW);
        let panel = Panel::bottom("voices").resizable(true);
        let panel = panel.default_size(12.5 * ROW).max_size(most);
        // At first where one sounds; then it stays where the hand leaves it.
        let ends = self.looked();
        let sounding = rest.iter().position(|voice| voice.sounds(ends));
        let first = sounding.filter(|_| !std::mem::replace(&mut self.scrolled, true));
        panel.frame(Frame::new().fill(look::GROUND)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut all = ScrollArea::vertical().auto_shrink(false);
            if let Some(first) = first {
                all = all.vertical_scroll_offset(first as f32 * ROW);
            }
            all.show_rows(ui, ROW, rest.len(), |ui, rows| {
                for voice in &rest[rows] {
                    let size = vec2(ui.available_width(), ROW);
                    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                    let response = response
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(&voice.name);
                    let rect = rect.with_max_y(rect.bottom() - 1.0);
                    self.voice(&ui.painter_at(rect), voice, (rect, now), response.hovered());
                    if response.clicked() {
                        self.focus = Some(voice.channel);
                    }
                    let at = rect.left_center() + vec2(5.0, -7.0);
                    if let Some(only) = self.buttons(ui, voice.channel, at) {
                        match only {
                            true => self.muting.only(voice.channel, &made),
                            false => self.muting.mute(voice.channel),
                        }
                    }
                }
            });
        });
    }

    /// What mutes a voice, and what mutes all but that one: whether one of them was clicked, and if it was the other.
    pub(super) fn buttons(&self, ui: &Ui, channel: u16, at: Pos2) -> Option<bool> {
        let muted = (self.muting.muted.contains(&channel), look::CURSOR);
        let alone = (self.muting.is_alone(channel), look::ASK);
        let both = [
            ("M", muted, "mute this voice, and back"),
            (
                "1",
                alone,
                "only this one, and back; it may be a little louder, for the mix's limiter hears it alone",
            ),
        ];
        let mut clicked = None;
        for (k, (text, (on, colour), hint)) in both.into_iter().enumerate() {
            let rect = Rect::from_min_size(at + vec2(18.0 * k as f32, 0.0), vec2(15.0, 14.0));
            let button = ui.interact(rect, Id::unique(("mute", channel, k)), Sense::click());
            let button = button.on_hover_cursor(CursorIcon::PointingHand);
            let button = button.on_hover_text(hint);
            let (ground, letter) = match (on, button.hovered()) {
                (true, _) => (colour, look::GROUND),
                (_, true) => (look::QUIET, look::TEXT),
                _ => (look::LINE, look::DIM),
            };
            ui.painter().rect_filled(rect, 2.0, ground);
            let font = FontId::proportional(10.0);
            (ui.painter()).text(rect.center(), Align2::CENTER_CENTER, text, font, letter);
            if button.clicked() {
                clicked = Some(k == 1);
            }
        }
        clicked
    }

    /// The name of a voice and its notes, over the same time as the wave.
    pub(super) fn voice(
        &self,
        painter: &Painter,
        voice: &Voice,
        (rect, now): (Rect, f64),
        lit: bool,
    ) {
        let own = self.focus == Some(voice.channel);
        let sounds = voice.sounds([now, now + 0.001]);
        let room = rect.with_min_x(rect.left() + self.gutter());
        let room = room.with_max_x(rect.right() - GAP);
        let muted = self.muting.muted.contains(&voice.channel);
        let ground = if own || lit { look::LANE } else { look::GROUND };
        painter.rect_filled(rect, 0.0, ground);
        let (name, notes) = match (own, sounds) {
            _ if muted => (look::QUIET, look::QUIET.gamma_multiply(0.5)),
            (true, _) => (look::WAVE, look::WAVE),
            (_, true) => (look::TEXT, look::TEXT),
            _ => (look::DIM.gamma_multiply(0.7), look::QUIET),
        };
        let size = if own { 13.0 } else { fits(&voice.name) };
        let left = rect.left() + if own { 10.0 } else { BUTTONS };
        let names = painter.with_clip_rect(rect.with_max_x(room.left() - 6.0));
        let at = pos2(
            left,
            if own {
                rect.top() + 14.0
            } else {
                rect.center().y
            },
        );
        names.text(
            at,
            Align2::LEFT_CENTER,
            &voice.name,
            FontId::proportional(size),
            name,
        );
        let [from, to] = self.view;
        let scale = Scale::over([from, to], room);
        let painter = painter.with_clip_rect(room);
        let [low, high] = voice.keys;
        let thick = if own { 4.0 } else { 2.5 };
        let inside = room.shrink2(vec2(0.0, 2.0 + thick / 2.0));
        let y = |key: f64| match high - low {
            span if span < 0.5 => inside.center().y,
            span => inside.bottom() - ((key - low) / span) as f32 * inside.height(),
        };
        for note in voice.within([from, to]) {
            let bar = scale.stretch(note.ends);
            // Two on the same key are two.
            let bar = bar.with_max_x((bar.right() - 1.0).max(bar.left() + 1.0));
            let bar = Rect::from_x_y_ranges(
                bar.x_range(),
                y(note.key) - thick / 2.0..=y(note.key) + thick / 2.0,
            );
            let heard = note.ends[0] <= now && now < note.ends[1];
            painter.rect_filled(bar, 1.0, if heard { look::CURSOR } else { notes });
        }
        if (from..=to).contains(&now) {
            let line = Stroke::new(1.0, look::CURSOR.gamma_multiply(0.7));
            painter.vline(scale.x(now), rect.y_range(), line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Of every piece, in what of them has room.
    #[test]
    fn no_two_voices_of_a_piece_look_the_same() {
        let letters = ((VOICES - BUTTONS - 6.0) / (0.6 * fits(&"x".repeat(99)))) as usize;
        let mut count = 0;
        for id in crate::piece::ids() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/music");
            let abc = std::fs::read_to_string(format!("{path}/{id}.abc")).expect("a score");
            let names = abc.lines().filter(|line| line.starts_with("V:"));
            let names = names.filter_map(|line| line.split_once("name=\"")?.1.split_once('"'));
            let names: Vec<_> = names.map(|(name, _)| name).collect();
            let seen = names
                .iter()
                .map(|name| name.chars().take(letters).collect());
            let seen: BTreeSet<String> = seen.collect();
            assert_eq!(seen.len(), names.len(), "{id}: {names:?}");
            count += names.len();
        }
        assert!(count > 500, "{count}");
    }
}
