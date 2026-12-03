//! Stylesheet directives (§11) and the `I:` instructions (§3.1.17): one syntax, two spellings.
//!
//! The directives the standard lists are read whole, so a wrong value is an error even where
//! the directive only typesets. One the standard does not list is kept as written and ignored
//! (§11.0.2: a program ignores a stylesheet directive it does not know).

use super::ast::{
    DirectiveArgs, DirectiveValue, LinebreakSymbol, Propagate, Reading, ScoreToken, Writeout,
};
use super::source::{Ch, Cursor, Sink, text_of};
use super::state::{Place, State};
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

const WHAT: &str = "directive";

/// What a listed formatting directive (§11.4) takes.
#[derive(Clone, Copy)]
enum Kind {
    Length,
    Logical,
    Integer,
    Number,
    Font,
    Text,
}

/// §11.4's directives, sorted by name. `sep`, `vskip`, and `newpage` take further
/// parameters whose form the standard leaves to the programs (§11.4.7), so they are text.
const FORMATTING: &[(&str, Kind)] = &[
    ("annotationfont", Kind::Font),
    ("barnumbers", Kind::Integer),
    ("barsperstaff", Kind::Integer),
    ("botmargin", Kind::Length),
    ("center", Kind::Text),
    ("composerfont", Kind::Font),
    ("composerspace", Kind::Length),
    ("exprabove", Kind::Logical),
    ("exprbelow", Kind::Logical),
    ("freegchord", Kind::Logical),
    ("gchordfont", Kind::Font),
    ("graceslurs", Kind::Logical),
    ("indent", Kind::Length),
    ("infofont", Kind::Font),
    ("infoline", Kind::Logical),
    ("infospace", Kind::Length),
    ("landscape", Kind::Logical),
    ("leftmargin", Kind::Length),
    ("lineskipfac", Kind::Number),
    ("maxshrink", Kind::Number),
    ("measurebox", Kind::Logical),
    ("measurefirst", Kind::Integer),
    ("measurenb", Kind::Integer),
    ("musicspace", Kind::Length),
    ("newpage", Kind::Text),
    ("oneperpage", Kind::Logical),
    ("pageheight", Kind::Length),
    ("pagewidth", Kind::Length),
    ("parskipfac", Kind::Number),
    ("partsfont", Kind::Font),
    ("partsspace", Kind::Length),
    ("printtempo", Kind::Logical),
    ("rightmargin", Kind::Length),
    ("scale", Kind::Number),
    ("sep", Kind::Text),
    ("setbarnb", Kind::Integer),
    ("setfont-1", Kind::Font),
    ("setfont-2", Kind::Font),
    ("setfont-3", Kind::Font),
    ("setfont-4", Kind::Font),
    ("staffsep", Kind::Length),
    ("stretchlast", Kind::Logical),
    ("stretchstaff", Kind::Logical),
    ("subtitlefont", Kind::Font),
    ("subtitlespace", Kind::Length),
    ("sysstaffsep", Kind::Length),
    ("tempofont", Kind::Font),
    ("text", Kind::Text),
    ("textfont", Kind::Font),
    ("textspace", Kind::Length),
    ("titlefont", Kind::Font),
    ("titlespace", Kind::Length),
    ("topmargin", Kind::Length),
    ("topspace", Kind::Length),
    ("vocalabove", Kind::Logical),
    ("vocalfont", Kind::Font),
    ("vocalspace", Kind::Length),
    ("vskip", Kind::Text),
    ("wordsfont", Kind::Font),
    ("wordsspace", Kind::Length),
];

/// A version number, `major.minor` in digits (§2.1, §3.1.17).
pub(crate) fn version(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.split_once('.')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(major) && digits(minor)) {
        return None;
    }
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Reads `name args` from the cursor (at the name). Updates the dialect switches of `st`.
pub(crate) fn parse(
    cur: &mut Cursor<'_>,
    place: Place,
    st: &mut State,
    sink: &mut Sink<'_>,
) -> Option<DirectiveValue> {
    let from = cur.pos;
    let name = text_of(cur.take_until(|c| c == ' ' || c == '\t'));
    let name_span = cur.span_from(from);
    cur.skip_spaces();
    let args_from = cur.pos;
    let rest = cur.rest();
    let text = text_of(rest);
    let text = text.trim_end();
    let span = if rest.is_empty() {
        name_span
    } else {
        cur.span_from(args_from)
    };
    macro_rules! fail {
        ($section:expr, $message:expr $(,)?) => {{
            sink.error(span, $section, WHAT, $message);
            return None;
        }};
    }
    let args = match name.as_str() {
        "abc-charset" => match text.to_ascii_lowercase().as_str() {
            // §3.1.17: a conforming program reads text in UTF-8 and in US-ASCII; US-ASCII is
            // a subset of the UTF-8 we are given,
            // and a file that says it must keep to it.
            "utf-8" => DirectiveArgs::Text(text.to_string()),
            "us-ascii" => {
                if let Some(place) = sink.first_non_ascii() {
                    sink.error(
                        place,
                        "3.1.17",
                        WHAT,
                        "the file says `I:abc-charset us-ascii`, and this character is not \
                         ASCII: say `utf-8`",
                    );
                    return None;
                }
                DirectiveArgs::Text(text.to_string())
            }
            other if other.starts_with("iso-8859-") => {
                fail!(
                    "3.1.17",
                    format!("the charset `{text}` is not read: save the file as utf-8"),
                );
            }
            _ => fail!(
                "3.1.17",
                format!("`{text}` is not a charset of the standard")
            ),
        },
        "abc-version" => {
            // §2.1, §3.1.17: a tune, or the file header for the tunes after it, may name its
            // own version: 2.1 is read strictly, 2.0 or less loosely (§12.2), and a later one
            // is refused as on the first line (nothing tells what it means). It changes the
            // reading only where the music is still to come.
            let Some(v) = version(text) else {
                fail!("3.1.17", format!("`{text}` is not a version: `2.1`"));
            };
            if v > (2, 1) {
                fail!(
                    "3.1.17",
                    format!("version `{text}` is after ABC 2.1, the one read here: write `2.1`"),
                );
            }
            let reading = if v < (2, 1) {
                Reading::Loose
            } else {
                Reading::Strict
            };
            if reading != st.reading && matches!(place, Place::Body | Place::Inline) {
                fail!(
                    "3.1.17",
                    format!(
                        "version `{text}` in the tune body would change how the rest of the \
                         tune is read: write it in the tune header"
                    ),
                );
            }
            st.reading = reading;
            DirectiveArgs::Text(text.to_string())
        }
        "abc-include" => {
            fail!(
                "3.1.17",
                "`abc-include` is not read yet: write the included fields here".to_string(),
            );
        }
        "abc-creator" => DirectiveArgs::Text(text.to_string()),
        "abc-copyright" | "abc-edited-by" => {
            sink.warning(
                name_span,
                "10.4",
                WHAT,
                format!("`%%{name}` is deprecated: write it in a `Z:` field"),
            );
            DirectiveArgs::Text(text.to_string())
        }
        "linebreak" => {
            if matches!(place, Place::Body | Place::Inline) {
                fail!(
                    "6.1.1",
                    "`linebreak` is not allowed in the tune body: write it in the header"
                        .to_string(),
                );
            }
            let mut symbols = Vec::new();
            let mut none = false;
            for word in text.split_whitespace() {
                let symbol = match word {
                    "<EOL>" => LinebreakSymbol::Eol,
                    "$" => LinebreakSymbol::Dollar,
                    "!" => LinebreakSymbol::Bang,
                    "<none>" => {
                        none = true;
                        continue;
                    }
                    _ => {
                        fail!(
                            "6.1.1",
                            format!("`{word}` is not one of `<EOL>`, `$`, `!`, `<none>`"),
                        );
                    }
                };
                if !symbols.contains(&symbol) {
                    symbols.push(symbol);
                }
            }
            if none != symbols.is_empty() {
                fail!(
                    "6.1.1",
                    "`linebreak` takes `<none>` alone, or one or more of `<EOL>`, `$`, `!`"
                        .to_string(),
                );
            }
            st.dollar_breaks = symbols.contains(&LinebreakSymbol::Dollar);
            st.bang_breaks = symbols.contains(&LinebreakSymbol::Bang);
            if st.bang_breaks {
                // §6.1.1: `I:linebreak !` turns on `I:decoration +` as well.
                st.plus_decorations = true;
                sink.warning(
                    span,
                    "10.2.1",
                    WHAT,
                    "`!` for score line-breaks is deprecated (decorations are then written \
                     `+...+`): use `$`",
                );
            }
            DirectiveArgs::Linebreak(symbols)
        }
        "decoration" => {
            if matches!(place, Place::Body | Place::Inline) {
                fail!(
                    "12.1.2",
                    "`decoration` is not allowed in the tune body: write it in the header"
                        .to_string(),
                );
            }
            match text {
                "+" => {
                    st.plus_decorations = true;
                    sink.warning(
                        span,
                        "10.2.2",
                        WHAT,
                        "`+...+` decorations are deprecated: write `!...!`",
                    );
                    DirectiveArgs::DecorationDialect('+')
                }
                "!" if st.bang_breaks => {
                    // §12: strict reading refuses a dialect that gives one symbol two
                    // meanings.
                    fail!(
                        "12.1.2",
                        "`!` already typesets line-breaks here (`linebreak !`): it cannot \
                         delimit decorations too"
                            .to_string(),
                    );
                }
                "!" => {
                    st.plus_decorations = false;
                    DirectiveArgs::DecorationDialect('!')
                }
                _ => fail!("12.1.2", format!("`{text}` is not `!` or `+`")),
            }
        }
        "continueall" => {
            let Some(on) = logical(text) else {
                fail!("10.4", format!("`{text}` is not `true` or `false`"));
            };
            sink.warning(
                name_span,
                "10.4",
                WHAT,
                "`%%continueall` is deprecated: write `I:linebreak !`, or better `I:linebreak $`",
            );
            if on {
                st.dollar_breaks = false;
                st.bang_breaks = true;
                st.plus_decorations = true;
            }
            DirectiveArgs::Logical(on)
        }
        "score" | "staves" => match score(text) {
            Ok(tokens) => DirectiveArgs::Score(tokens),
            Err(message) => fail!("11.1", message),
        },
        "MIDI" => match midi(text) {
            Ok(args) => args,
            Err(message) => fail!("11.2", message),
        },
        "propagate-accidentals" => DirectiveArgs::PropagateAccidentals(match text {
            "not" => Propagate::Not,
            "octave" => Propagate::Octave,
            "pitch" => Propagate::Pitch,
            _ => fail!(
                "11.3",
                format!("`{text}` is not `not`, `octave`, or `pitch`")
            ),
        }),
        "writeout-accidentals" => DirectiveArgs::WriteoutAccidentals(match text {
            "none" => Writeout::None,
            "added" => Writeout::Added,
            "all" => Writeout::All,
            _ => fail!("11.3", format!("`{text}` is not `none`, `added`, or `all`")),
        }),
        "writefields" => {
            let mut words = text.split_whitespace();
            let fields = words.next().unwrap_or("");
            let on = match words.next() {
                None => Some(true),
                Some(word) => logical(word),
            };
            let letters = !fields.is_empty() && fields.chars().all(|c| c.is_ascii_alphabetic());
            match on {
                Some(on) if letters && words.next().is_none() => DirectiveArgs::WriteFields {
                    fields: fields.to_string(),
                    on,
                },
                _ => {
                    fail!(
                        "11.4.6",
                        "`writefields` takes field letters, then `true` or `false`".to_string(),
                    );
                }
            }
        }
        "begintext" | "endtext" => {
            // The file reader pairs these (it owns the lines between); one that reaches here
            // has no partner.
            fail!("11.4.5", format!("`%%{name}` without its partner"));
        }
        _ => match FORMATTING.binary_search_by(|(n, _)| (*n).cmp(name.as_str())) {
            Ok(i) => match formatting(FORMATTING[i].1, text) {
                Ok(args) => args,
                Err(message) => fail!("11.4", format!("`{name}` takes {message}")),
            },
            Err(_) => DirectiveArgs::Unknown(text.to_string()),
        },
    };
    Some(DirectiveValue { name, args })
}

/// The characters of a directive line after `%%`, or an `I:` field's value, read whole.
pub(crate) fn parse_chars(
    chars: &[Ch],
    eol: u32,
    place: Place,
    st: &mut State,
    sink: &mut Sink<'_>,
) -> Option<DirectiveValue> {
    let mut cur = Cursor::new(chars, eol);
    parse(&mut cur, place, st, sink)
}

fn logical(text: &str) -> Option<bool> {
    match text {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// Digits, with `.` and more digits when `decimals`.
fn is_number(text: &str, decimals: bool) -> bool {
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) if decimals => (whole, Some(fraction)),
        Some(_) => return false,
        None => (text, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && fraction.is_none_or(digits)
}

fn formatting(kind: Kind, text: &str) -> Result<DirectiveArgs, &'static str> {
    match kind {
        Kind::Text => Ok(DirectiveArgs::Text(text.to_string())),
        Kind::Logical => logical(text)
            .map(DirectiveArgs::Logical)
            .ok_or("`true` or `false`"),
        Kind::Integer => text
            .parse::<i32>()
            .ok()
            .filter(|_| !text.starts_with('+'))
            .map(DirectiveArgs::Integer)
            .ok_or("a whole number"),
        Kind::Number => is_number(text, true)
            .then(|| DirectiveArgs::Number(text.to_string()))
            .ok_or("a number"),
        Kind::Length => {
            let (number, unit) = ["cm", "in", "pt"]
                .iter()
                .find_map(|unit| text.strip_suffix(unit).map(|n| (n, *unit)))
                .unwrap_or((text, ""));
            is_number(number, true)
                .then(|| DirectiveArgs::Length {
                    number: number.to_string(),
                    unit: unit.to_string(),
                })
                .ok_or("a length: a number, then `cm`, `in`, or `pt`")
        }
        Kind::Font => {
            let mut words = text.split_whitespace();
            let name = words.next().ok_or("a font name, then a size")?;
            let size = words.next();
            let size_ok = size.is_none_or(|s| s == "*" || is_number(s, false));
            if !size_ok || words.next().is_some() {
                return Err("a font name, then a size (a whole number or `*`)");
            }
            Ok(DirectiveArgs::Font {
                name: name.to_string(),
                size: size.map(str::to_string),
            })
        }
    }
}

/// `%%score` and `%%staves` (§11.1): voices and the brackets that group them.
fn score(text: &str) -> Result<Vec<ScoreToken>, String> {
    let mut tokens = Vec::new();
    let mut open = Vec::new();
    let mut id = String::new();
    let flush = |id: &mut String, tokens: &mut Vec<ScoreToken>| {
        if !id.is_empty() {
            tokens.push(ScoreToken::Voice(core::mem::take(id)));
        }
    };
    for c in text.chars() {
        match c {
            ' ' | '\t' => flush(&mut id, &mut tokens),
            '(' | '{' | '[' => {
                flush(&mut id, &mut tokens);
                open.push(c);
                tokens.push(ScoreToken::Bracket(c));
            }
            ')' | '}' | ']' => {
                flush(&mut id, &mut tokens);
                let wanted = match c {
                    ')' => '(',
                    '}' => '{',
                    _ => '[',
                };
                if open.pop() != Some(wanted) {
                    return Err(format!("`{c}` closes nothing"));
                }
                tokens.push(ScoreToken::Bracket(c));
            }
            '|' => {
                flush(&mut id, &mut tokens);
                tokens.push(ScoreToken::Bar);
            }
            '*' => {
                flush(&mut id, &mut tokens);
                tokens.push(ScoreToken::Float);
            }
            _ => id.push(c),
        }
    }
    flush(&mut id, &mut tokens);
    match open.pop() {
        Some(c) => Err(format!("`{c}` is never closed")),
        None => Ok(tokens),
    }
}

/// `%%MIDI` (§11.2). The standard defines `voice` and `chordprog`; any other line could only
/// mean "sound different" in a way it does not define, so it is refused.
fn midi(text: &str) -> Result<DirectiveArgs, String> {
    let mut words = text.split_whitespace();
    let number = |word: &str| {
        word.parse::<u32>()
            .ok()
            .filter(|n| *n >= 1 && word.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(|| format!("`{word}` is not a number from 1"))
    };
    match words.next() {
        Some("chordprog") => {
            let program = number(words.next().unwrap_or(""))?;
            if words.next().is_some() {
                return Err("`MIDI chordprog` takes one number".to_string());
            }
            Ok(DirectiveArgs::MidiChordProgram(program))
        }
        Some("voice") => {
            let (mut id, mut instrument, mut bank) = (None, None, None);
            for (i, word) in words.enumerate() {
                if let Some(n) = word.strip_prefix("instrument=") {
                    if instrument.is_some() || bank.is_some() {
                        return Err("`instrument=` is written once, before `bank=`".to_string());
                    }
                    instrument = Some(number(n)?);
                } else if let Some(n) = word.strip_prefix("bank=") {
                    if instrument.is_none() || bank.is_some() {
                        return Err("`bank=` follows `instrument=`, once".to_string());
                    }
                    bank = Some(number(n)?);
                } else if word == "mute" {
                    // Design §4.2: it silences a voice, so it changes what sounds and
                    // cannot be ignored as the rest of the line is.
                    return Err(
                        "`mute` is not read: it would silence the voice. Leave the voice out \
                         of the score instead"
                            .to_string(),
                    );
                } else if i == 0 && !word.contains('=') {
                    id = Some(word.to_string());
                } else {
                    return Err(format!(
                        "`{word}` is not part of `MIDI voice [<ID>] [instrument=<n> \
                         [bank=<n>]]`"
                    ));
                }
            }
            Ok(DirectiveArgs::MidiVoice {
                id,
                instrument,
                bank,
            })
        }
        Some(other) => Err(format!(
            "`%%MIDI {other}` is not in the standard (it defines `voice` and `chordprog`): \
             who plays what is the performance file's"
        )),
        None => Err("`%%MIDI` with nothing after it".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_formatting_table_is_sorted() {
        for pair in FORMATTING.windows(2) {
            assert!(pair[0].0 < pair[1].0, "{} before {}", pair[0].0, pair[1].0);
        }
    }

    #[test]
    fn numbers_and_lengths() {
        assert!(is_number("21", true) && is_number("0.7", true) && !is_number("0.7", false));
        assert!(!is_number("", true) && !is_number(".5", true) && !is_number("1.", true));
        assert!(matches!(
            formatting(Kind::Length, "29.7cm"),
            Ok(DirectiveArgs::Length { number, unit }) if number == "29.7" && unit == "cm"
        ));
        assert!(formatting(Kind::Length, "wide").is_err());
        assert!(formatting(Kind::Integer, "-3").is_ok() && formatting(Kind::Integer, "x").is_err());
    }
}
