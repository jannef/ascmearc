//! The words under the notes: a `w:` line's syllables given to the notes above it (§5.1).

use super::Walker;
use crate::abc::ast::{LyricToken, Span};

impl Walker {
    /// A `w:` line: it begins at the first note no line has reached. A second line with no music
    /// between is another verse, and is counted as not played, as is a syllable with no note left.
    /// Rests and graces have no syllable, and an overlay has none; a tied note has its own.
    pub(super) fn lyrics(&mut self, tokens: &[LyricToken], span: Span) {
        let i = self.current();
        let v = &mut self.voices[i];
        let (mut bar, mut from) = v.unsung;
        let mut left = 0;
        let mut verse = true;
        for token in tokens {
            let text = match token {
                LyricToken::Bar => {
                    (bar, from) = (bar + 1, 0);
                    continue;
                }
                LyricToken::Syllable { text, .. } if !text.is_empty() => Some(text),
                _ => None,
            };
            let note = loop {
                let Some(items) = v.bars.get_mut(bar).map(|bar| &mut bar.items) else {
                    break None;
                };
                let next = (items.iter().skip(from))
                    .position(|item| item.layer == 0 && !item.notes.is_empty());
                match next {
                    Some(k) => {
                        from += k + 1;
                        break Some(&mut items[from - 1]);
                    }
                    None if bar + 1 < v.bars.len() => (bar, from) = (bar + 1, 0),
                    None => break None,
                }
            };
            match (note, text) {
                (Some(note), text) => {
                    verse = false;
                    note.syllable = text.map(|text| (text.clone(), span));
                }
                (None, Some(_)) => left += 1,
                (None, None) => {}
            }
        }
        // The next line is under the music after this one.
        let last = v.bars.len() - 1;
        v.unsung = (last, v.bars[last].items.len());
        if verse && left > 0 {
            self.ignore("w: of another verse");
        } else {
            for _ in 0..left {
                self.ignore("syllable with no note");
            }
        }
    }
}
