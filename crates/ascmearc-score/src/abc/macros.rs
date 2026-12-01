//! Macros (§9): search and replace on a line of music code, before it is parsed.
//!
//! The standard describes a text replacement ("does a search and replace on its internal copy
//! of the text before passing that to the parser"), so that is what this is. Three things it
//! leaves open are decided here (docs/dev/music.md, "Macros"):
//!
//! - the text of a quoted string, a `!decoration!`, and an inline field is not searched: a
//!   macro `~G3` must not rewrite an annotation that happens to hold those characters; nor
//!   does a transposing replacement turn the letters of its own into notes (`!trill!`);
//! - a target matches whole tokens: `~G3` does not match the start of `~G32` or of `~G3/2`
//!   (the standard: "Only `~G3` notes are affected, `~G2` ... are ignored");
//! - a replacement is not searched again, so expansion ends.

use super::ast::MacroDef;
use super::source::{Ch, chars_of};

/// The longest line of music code a macro expansion may make, in characters. A target of one
/// character and a replacement of two hundred turn a long line into a very long one; past
/// this the parser refuses the line.
pub(crate) const MAX_EXPANDED: usize = 1 << 16;

/// The line with every macro use replaced, or `None` when the result is longer than
/// `MAX_EXPANDED`. `bang_is_text` says whether `!` opens a decoration (not under
/// `I:linebreak !`) and `plus_is_text` whether `+` does (`I:decoration +`).
pub(crate) fn expand(
    line: &[Ch],
    macros: &[MacroDef],
    bang_is_text: bool,
    plus_is_text: bool,
) -> Option<Vec<Ch>> {
    let mut out = Vec::with_capacity(line.len());
    let mut i = 0;
    // The closing characters the rest of the line no longer has: once a search for one has
    // run to the end of the line, no later one is made (a line of ten thousand `"` that
    // close nothing is scanned once, not ten thousand times).
    let mut absent: Vec<char> = Vec::new();
    while i < line.len() {
        // The stretches that are not searched: copied whole.
        if let Some(end) = protected_end(line, i, bang_is_text, plus_is_text, &mut absent) {
            out.extend_from_slice(&line[i..end]);
            i = end;
            continue;
        }
        // The last definition of a target wins (§3: "the second overrides the first"), so
        // the search runs from the newest.
        let hit = macros
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, m)| matches(line, i, m).map(|found| (index, m, found)));
        let Some((index, m, found)) = hit else {
            out.push(line[i]);
            i += 1;
            continue;
        };
        let at = line[i].at;
        let end = line[i + found.len - 1].end.max(at);
        let mut push = |c: char| {
            out.push(Ch {
                c,
                at,
                end,
                mac: index as u16,
            })
        };
        match found.note {
            Some(note) if m.transposing => {
                // The letters h to z are notes; the replacement's own quoted texts,
                // decorations, and inline fields are copied as written (`!trill!` keeps
                // its name).
                let replacement = chars_of(&m.replacement, 0);
                let mut absent = Vec::new();
                let mut k = 0;
                while k < replacement.len() {
                    let c = replacement[k].c;
                    if let Some(end) =
                        protected_end(&replacement, k, bang_is_text, plus_is_text, &mut absent)
                    {
                        replacement[k..end].iter().for_each(|ch| push(ch.c));
                        k = end;
                        continue;
                    }
                    if ('h'..='z').contains(&c) {
                        transposed(note, c as i32 - 'n' as i32)
                            .chars()
                            .for_each(&mut push);
                    } else {
                        push(c);
                    }
                    k += 1;
                }
            }
            _ => m.replacement.chars().for_each(push),
        }
        if out.len() > MAX_EXPANDED {
            return None;
        }
        i += found.len;
    }
    Some(out)
}

/// Where the quoted string, decoration, or inline field that starts at `i` ends (one past its
/// closing character), when one starts there and closes on this line.
fn protected_end(
    line: &[Ch],
    i: usize,
    bang_is_text: bool,
    plus_is_text: bool,
    absent: &mut Vec<char>,
) -> Option<usize> {
    let close = match line[i].c {
        '"' => '"',
        '!' if bang_is_text => '!',
        '+' if plus_is_text => '+',
        '[' if line.get(i + 1).is_some_and(|ch| ch.c.is_ascii_alphabetic())
            && line.get(i + 2).is_some_and(|ch| ch.c == ':') =>
        {
            ']'
        }
        _ => return None,
    };
    if absent.contains(&close) {
        return None;
    }
    // In a quoted text a backslash takes the next character with it (§8.2: `\"u` is ü).
    let mut k = i + 1;
    while k < line.len() {
        let c = line[k].c;
        if c == close {
            return Some(k + 1);
        }
        k += if c == '\\' && close == '"' { 2 } else { 1 };
    }
    absent.push(close);
    None
}

struct Found {
    /// How many characters of the line the target covers.
    len: usize,
    /// The note a transposing target's `n` stood for: its place on the staff.
    note: Option<i32>,
}

fn matches(line: &[Ch], start: usize, m: &MacroDef) -> Option<Found> {
    let mut i = start;
    let mut note = None;
    let mut last = ' ';
    for t in m.target.chars() {
        let c = line.get(i)?.c;
        if m.transposing && t == 'n' {
            let mut step = staff_step(c)?;
            i += 1;
            while let Some(mark) = line.get(i).map(|ch| ch.c) {
                match mark {
                    '\'' => step += 7,
                    ',' => step -= 7,
                    _ => break,
                }
                i += 1;
            }
            note = Some(step);
        } else if c == t {
            i += 1;
        } else {
            return None;
        }
        last = t;
    }
    // Whole tokens only: a target that ends in a note or a length does not match when the
    // text goes on with more of that note or length.
    let ends_in_note = matches!(last, 'A'..='G' | 'a'..='g' | ',' | '\'' | '/')
        || last.is_ascii_digit()
        || (m.transposing && last == 'n');
    let more = line
        .get(i)
        .is_some_and(|ch| matches!(ch.c, ',' | '\'' | '/') || ch.c.is_ascii_digit());
    if i == start || (ends_in_note && more) {
        return None;
    }
    Some(Found {
        len: i - start,
        note,
    })
}

/// A note letter's place on the staff: `C` is 0, `B` is 6, `c` is 7.
fn staff_step(letter: char) -> Option<i32> {
    let index = |base: char| (letter as i32 - base as i32 + 5).rem_euclid(7);
    match letter {
        'A'..='G' => Some(index('A')),
        'a'..='g' => Some(index('a') + 7),
        _ => None,
    }
}

/// The note `offset` staff steps from `step`, as ABC writes it (§9.2: the letters h to z are
/// read by their place in the alphabet relative to n).
fn transposed(step: i32, offset: i32) -> String {
    let step = step + offset;
    let octave = step.div_euclid(7);
    let letter = b"CDEFGAB"[step.rem_euclid(7) as usize] as char;
    let mut out = String::new();
    if octave >= 1 {
        out.push(letter.to_ascii_lowercase());
        for _ in 1..octave {
            out.push('\'');
        }
    } else {
        out.push(letter);
        for _ in octave..0 {
            out.push(',');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::source::{chars_of, text_of};
    use super::*;

    fn def(target: &str, replacement: &str) -> MacroDef {
        MacroDef {
            target: target.into(),
            replacement: replacement.into(),
            transposing: target.contains('n'),
        }
    }

    fn run(line: &str, macros: &[MacroDef]) -> String {
        let expanded = expand(&chars_of(line, 0), macros, true, false).expect("short");
        text_of(&expanded)
    }

    #[test]
    fn a_static_macro_replaces_its_target_only() {
        // §9.1: "Every occurence of ~G3 in the tune is replaced by G{A}G{F}G ... Only ~G3
        // notes are affected, ~G2, ~g3, ~F3 etc. are ignored."
        let m = [def("~G3", "G{A}G{F}G")];
        assert_eq!(
            run("~G3 ~G2 ~g3 ~F3|~G3", &m),
            "G{A}G{F}G ~G2 ~g3 ~F3|G{A}G{F}G"
        );
        assert_eq!(run("~G32 ~G3/2 ~G3,", &m), "~G32 ~G3/2 ~G3,");
    }

    #[test]
    fn a_transposing_macro_follows_the_note() {
        // §9.2: `m: ~n3 = n{o}n{m}n` does for any note what `~G3 = G{A}G{F}G` does for G.
        let m = [def("~n3", "n{o}n{m}n")];
        assert_eq!(run("~G3", &m), "G{A}G{F}G");
        assert_eq!(run("~c3", &m), "c{d}c{B}c");
        assert_eq!(run("~b3", &m), "b{c'}b{a}b");
        assert_eq!(run("~C3", &m), "C{D}C{B,}C");
        assert_eq!(run("~C,3", &m), "C,{D,}C,{B,,}C,");
        assert_eq!(run("~c'3", &m), "c'{d'}c'{b}c'");
        assert_eq!(run("~G2", &m), "~G2");
        // §9.2's own example: `m: ~n2 = (3o/n/m/ n`.
        assert_eq!(run("~A2", &[def("~n2", "(3o/n/m/ n")]), "(3B/A/G/ A");
    }

    #[test]
    fn strings_decorations_and_inline_fields_are_not_searched() {
        let m = [def("T", "!trill!")];
        assert_eq!(
            run("TC \"The T\" !Tx! [T:Title] T", &m),
            "!trill!C \"The T\" !Tx! [T:Title] !trill!"
        );
    }

    #[test]
    fn a_transposing_replacement_keeps_its_marks_as_written() {
        // §9.2's letters h to z are notes; a decoration's name, a quoted text, and an inline
        // field in the replacement are not.
        let m = [def("~n2", "!p!n2 \"^rit.\"o [I:setbarnb 10]n")];
        assert_eq!(run("~A2", &m), "!p!A2 \"^rit.\"B [I:setbarnb 10]A");
        let m = [def("~n2", "!trill!n2")];
        assert_eq!(run("~G2", &m), "!trill!G2");
    }

    #[test]
    fn an_escaped_quote_does_not_end_a_protected_text() {
        // §8.2: `\"u` is ü, and the text goes on.
        let m = [def("T", "!trill!")];
        assert_eq!(run("T \"M\\\"uT\" T", &m), "!trill! \"M\\\"uT\" !trill!");
    }

    #[test]
    fn the_newest_definition_wins_and_a_replacement_is_not_searched() {
        let m = [def("~G", "A"), def("~G", "~G~G")];
        assert_eq!(run("~G", &m), "~G~G");
    }

    #[test]
    fn replaced_characters_point_at_the_use() {
        let line = chars_of("C ~G3 D", 100);
        let expanded = expand(&line, &[def("~G3", "GAG")], true, false).expect("short");
        let g = expanded[2];
        assert_eq!((g.c, g.at, g.end, g.mac), ('G', 102, 105, 0));
        assert_eq!(expanded[4].at, 102);
        assert_eq!((expanded[6].c, expanded[6].at), ('D', 106));
    }

    #[test]
    fn an_expansion_is_bounded() {
        let line = chars_of(&"T".repeat(1000), 0);
        let m = [def("T", &"C".repeat(200))];
        assert!(expand(&line, &m, true, false).is_none());
    }
}
