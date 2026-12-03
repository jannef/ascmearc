//! The clef and voice properties of `K:` and `V:` (§4.6, §7.1):
//! `[clef=]<clef name>[<line number>][+8 | -8] [middle=<pitch>] [transpose=<semitones>]
//! [octave=<number>] [stafflines=<lines>]`, and for a voice `name=`, `subname=`, `stem=`.

use super::ast::{Clef, ClefName, Property};
use super::source::{Cursor, Sink, text_of};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

/// Whether the word is one of the standard's clef names.
pub(crate) fn is_clef(word: &str) -> bool {
    clef_name(word).is_some()
}

/// Whether the text is a clef as `K:` and `V:` take it bare: `bass`, `alto1`, `treble-8`.
pub(crate) fn is_clef_spec(text: &str) -> bool {
    clef(text).is_some()
}

fn clef_name(word: &str) -> Option<ClefName> {
    Some(match word {
        "treble" => ClefName::Treble,
        "alto" => ClefName::Alto,
        "tenor" => ClefName::Tenor,
        "bass" => ClefName::Bass,
        "perc" => ClefName::Perc,
        "none" => ClefName::None,
        _ => return None,
    })
}

/// `<clef name>[<line number>][+8 | -8]`, whole.
fn clef(text: &str) -> Option<Clef> {
    let letters = text.bytes().take_while(u8::is_ascii_alphabetic).count();
    let name = clef_name(&text[..letters])?;
    let mut rest = &text[letters..];
    let line = match rest.bytes().next() {
        Some(digit @ b'1'..=b'5') => {
            rest = &rest[1..];
            Some(digit - b'0')
        }
        _ => None,
    };
    let octave = match rest {
        "" => 0,
        "+8" => 1,
        "-8" => -1,
        _ => return None,
    };
    Some(Clef { name, line, octave })
}

/// A whole number with an optional sign.
fn signed(text: &str) -> Option<i32> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.strip_prefix('+').unwrap_or(text).parse().ok()
}

/// A note as `middle=` takes it: a letter and octave marks.
fn is_pitch(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| matches!(c, 'A'..='G' | 'a'..='g'))
        && chars.all(|c| c == ',' || c == '\'')
}

/// The properties from the cursor to the end of the field. `None` when an error was reported.
/// In a `K:` field (`is_key`) a word with no `=` is a clef or an error: a stray word there is a
/// key mistyped (`K:A minor major`), and ignoring it would play another key.
pub(crate) fn parse(
    cur: &mut Cursor<'_>,
    sink: &mut Sink<'_>,
    section: &'static str,
    what: &'static str,
    is_key: bool,
) -> Option<Vec<Property>> {
    let mut properties = Vec::new();
    loop {
        cur.skip_spaces();
        if cur.at_end() {
            return Some(properties);
        }
        let from = cur.pos;
        let key = text_of(cur.take_until(|c| c == '=' || c == ' ' || c == '\t'));
        let mut fail = |cur: &Cursor<'_>, message: String| {
            sink.error(cur.span_from(from), section, what, message);
            None::<Vec<Property>>
        };
        if !cur.eat('=') {
            properties.push(match clef(&key) {
                Some(clef) => Property::Clef(clef),
                None if is_key => {
                    sink.error(
                        cur.span_from(from),
                        "3.1.14",
                        what,
                        format!(
                            "`{key}` is not part of a key: after the key come its accidentals \
                             (`^f`), a clef (`bass`; one the standard does not name is \
                             `clef=name`), and properties (`transpose=-2`)"
                        ),
                    );
                    return None;
                }
                // §7.1: a specifier a program does not know is ignored, not refused.
                None => Property::Other { key, value: None },
            });
            continue;
        }
        if key.is_empty() {
            return fail(cur, "`=` with no name before it".to_string());
        }
        let value = if cur.eat('"') {
            let value = text_of(cur.take_text());
            if !cur.eat('"') {
                return fail(cur, format!("the `\"` of `{key}=` is never closed"));
            }
            value
        } else {
            text_of(cur.take_until(|c| c == ' ' || c == '\t'))
        };
        let bad = |wanted: &str| format!("`{key}={value}`: `{key}=` takes {wanted}");
        properties.push(match key.as_str() {
            "clef" => Property::Clef(clef(&value).unwrap_or_else(|| Clef {
                name: ClefName::Other(value.clone()),
                line: None,
                octave: 0,
            })),
            "middle" | "m" => {
                if !is_pitch(&value) {
                    return fail(cur, bad("a note, as `B` or `d,`"));
                }
                Property::Middle(value)
            }
            "transpose" | "t" => match signed(&value) {
                Some(semitones) => Property::Transpose(semitones),
                None => return fail(cur, bad("a number of semitones")),
            },
            "octave" => match signed(&value) {
                Some(octaves) => Property::Octave(octaves),
                None => return fail(cur, bad("a number of octaves")),
            },
            "stafflines" => match signed(&value).and_then(|n| u32::try_from(n).ok()) {
                Some(lines) => Property::StaffLines(lines),
                None => return fail(cur, bad("a number of lines")),
            },
            "name" | "nm" => Property::Name(value),
            "subname" | "snm" => Property::Subname(value),
            "stem" => match value.as_str() {
                "up" => Property::StemUp(true),
                "down" => Property::StemUp(false),
                _ => return fail(cur, bad("`up` or `down`")),
            },
            // §7.1: a specifier a program does not know is ignored, not refused.
            _ => Property::Other {
                key,
                value: Some(value),
            },
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clefs_as_the_standard_lists_them() {
        // §4.6's table of the seven clefs, and its octave marks.
        let c = |text| clef(text).map(|c| (c.name, c.line, c.octave));
        assert_eq!(c("treble"), Some((ClefName::Treble, None, 0)));
        assert_eq!(c("bass3"), Some((ClefName::Bass, Some(3), 0)));
        assert_eq!(c("alto1"), Some((ClefName::Alto, Some(1), 0)));
        assert_eq!(c("treble-8"), Some((ClefName::Treble, None, -1)));
        assert_eq!(c("treble+8"), Some((ClefName::Treble, None, 1)));
        assert_eq!(c("bass4-8"), Some((ClefName::Bass, Some(4), -1)));
        assert_eq!(c("perc"), Some((ClefName::Perc, None, 0)));
        assert_eq!(c("treble8"), None);
        assert_eq!(c("soprano"), None);
    }

    #[test]
    fn signed_numbers_and_pitches() {
        assert_eq!(signed("-24"), Some(-24));
        assert_eq!(signed("+2"), Some(2));
        assert_eq!(signed("2"), Some(2));
        assert_eq!(signed("--2"), None);
        assert_eq!(signed(""), None);
        assert_eq!(signed("99999999999"), None);
        assert!(is_pitch("d") && is_pitch("B,") && !is_pitch("h") && !is_pitch(""));
    }
}
