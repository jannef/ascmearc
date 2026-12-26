//! The words under the notes: a `w:` line's syllables given to the notes above it (§5.1).

use super::Walker;
use crate::abc::ast::{LyricToken, Span};

impl Walker {
    /// A `w:` line: it begins at the first note no line has reached. A second line with no music
    /// between takes the first one's place, whose syllables are counted as not played: the words as
    /// printed stand above the same in sounds. So is a syllable with no note left. Rests and graces have
    /// no syllable, and an overlay has none; a tied note has its own.
    pub(super) fn lyrics(&mut self, tokens: &[LyricToken], span: Span) {
        let i = self.current();
        let v = &mut self.voices[i];
        let last = v.bars.len() - 1;
        let reached = (last, v.bars[last].items.len());
        let again = v.unsung == reached;
        if !again {
            v.sung = v.unsung;
        }
        v.unsung = reached;
        let (mut bar, mut from) = v.sung;
        if again {
            for (k, bar) in v.bars.iter_mut().enumerate().skip(bar) {
                let from = if k == v.sung.0 { v.sung.1 } else { 0 };
                (bar.items.iter_mut().skip(from)).for_each(|item| item.syllable = None);
            }
        }
        let mut left = 0;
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
            match note {
                Some(note) => note.syllable = text.map(|text| (text.clone(), span)),
                None => left += usize::from(text.is_some()),
            }
        }
        if again {
            self.ignore("w: line above another");
        }
        for _ in 0..left {
            self.ignore("syllable with no note");
        }
    }
}
