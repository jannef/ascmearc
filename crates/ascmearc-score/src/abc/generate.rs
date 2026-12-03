//! Generated ABC, for the property tests (design §15.5): a grammar that writes valid files
//! with every construct of design §4.2 in them.
//!
//! The grammar makes text, not trees, so that what is tested is the parser reading what a
//! transcriber could type. Every file it makes must parse; where it would not, either the
//! grammar or the parser is wrong about the standard, and the failing file says which.

use proptest::prelude::*;
use proptest::sample::select;

fn pick(options: &'static [&'static str]) -> impl Strategy<Value = String> {
    select(options).prop_map(str::to_string)
}

/// A note (§4.1 to §4.3, §4.11): accidental, letter, octave marks, length, tie.
fn note() -> impl Strategy<Value = String> {
    (
        pick(&["", "", "", "^", "_", "=", "^^", "__"]),
        pick(&[
            "C", "D", "E", "F", "G", "A", "B", "c", "d", "e", "f", "g", "a", "b",
        ]),
        pick(&["", "", "", ",", "'", ",,", "''", ",'"]),
        length(),
        pick(&["", "", "", "-", ".-"]),
    )
        .prop_map(|(accidental, letter, octave, length, tie)| {
            format!("{accidental}{letter}{octave}{length}{tie}")
        })
}

fn length() -> impl Strategy<Value = String> {
    pick(&[
        "", "", "", "2", "3", "12", "/", "//", "/2", "/4", "3/2", "3/", "7/16",
    ])
}

/// A decoration (§4.14) that may stand before a note, inside a chord too.
fn decoration() -> impl Strategy<Value = String> {
    pick(&[
        ".",
        "~",
        "H",
        "L",
        "M",
        "P",
        "T",
        "u",
        "v",
        "!trill!",
        "!p!",
        "!ffff!",
        "!sfz!",
        "!crescendo(!",
        "!crescendo)!",
        "!<(!",
        "!<)!",
        "!>(!",
        "!>)!",
        "!>!",
        "!fermata!",
        "!tenuto!",
        "!1!",
        "!5!",
        "!breath!",
        "!arpeggio!",
        "!turn!",
        "!roll!",
        "!wedge!",
        "!upbow!",
        "!thumb!",
        "!snap!",
        "!shortphrase!",
        "!notinthestandard!",
    ])
}

/// A chord (§4.17): notes with their own decorations, lengths, and ties.
fn chord() -> impl Strategy<Value = String> {
    (
        // One note in five decorated, by weights: the crate writes no float, tests included.
        prop::collection::vec(
            (
                prop_oneof![4 => Just(String::new()), 1 => decoration()],
                note(),
            ),
            1..4,
        ),
        length(),
        pick(&["", "", "-", ".-"]),
    )
        .prop_map(|(notes, length, tie)| {
            let inside: String = notes
                .into_iter()
                .map(|(decoration, note)| decoration + &note)
                .collect();
            format!("[{inside}]{length}{tie}")
        })
}

/// Grace notes (§4.12).
fn grace() -> impl Strategy<Value = String> {
    (
        any::<bool>(),
        prop::collection::vec(prop_oneof![4 => note(), 1 => chord()], 1..4),
        pick(&["", "", ">", "<"]),
    )
        .prop_map(|(acciaccatura, notes, broken)| {
            let slash = if acciaccatura { "/" } else { "" };
            // A broken rhythm mark goes between the first two notes.
            let inside = if notes.len() > 1 {
                format!("{}{broken}{}", notes[0], notes[1..].concat())
            } else {
                notes.concat()
            };
            format!("{{{slash}{inside}}}")
        })
}

/// Something that sounds or rests: these may stand against each other with no space.
fn sounding() -> impl Strategy<Value = String> {
    prop_oneof![
        8 => note(),
        2 => chord(),
        2 => (pick(&["z", "x"]), length()).prop_map(|(rest, length)| rest + &length),
        1 => pick(&["Z", "X", "Z4", "X12"]),
    ]
}

/// Everything else that may stand in a line of music, each safe between spaces.
fn other() -> impl Strategy<Value = String> {
    prop_oneof![
        // §4.8 to §4.10: bar lines, repeats, endings.
        4 => pick(&[
            "|", "||", "|]", "[|", "|:", ":|", "::", ":|:", ":||:", "|::", "::|", ".|", "[|]",
            "|[|", "|1", ":|2", "|1,3", "|2-4", "[1", "[2", "[1,3,5-7", "| [1", ":| [2",
        ]),
        // §4.13
        1 => pick(&["(2", "(3", "(9", "(3:2", "(3:2:4", "(3::2", "(5:4:5", "(3::"]),
        // §4.11
        2 => pick(&["(", ")", ".(", ".)"]),
        1 => grace(),
        2 => decoration(),
        // §4.18, §4.19
        1 => pick(&["\"Am7\"", "\"C/E\"", "\"^above\"", "\"_below it\"", "\"<(\"", "\"@x\"", "\"\""]),
        // §4.4
        1 => pick(&[">", ">>", ">>>", "<", "<<", "<<<"]),
        // §3.2
        1 => pick(&[
            "[K:G]", "[K:F# mix ^g]", "[K:none]", "[K:clef=bass octave=-1]", "[M:3/4]", "[M:C|]",
            "[L:1/16]", "[Q:1/4=90]", "[Q:\"Lento\"]", "[V:2]", "[V:T1 clef=treble-8]", "[P:B]",
            "[r:a remark]", "[N:a note]", "[R:reel]", "[I:setbarnb 10]", "[U:W = !tenuto!]",
            "[T:A title]",
        ]),
        // §7.4, §6.1.1, §6.1.2, §8.1, §4.7
        1 => pick(&["&", "&&", "y", "$", "#", "*", ";", "?", "@", "`"]),
    ]
}

/// A line of music code (§4): tokens with spaces between, and sounding things sometimes
/// beamed together.
pub(crate) fn music_line() -> impl Strategy<Value = String> {
    let token = prop_oneof![
        3 => prop::collection::vec(sounding(), 1..4).prop_map(|notes| notes.concat()),
        2 => other(),
    ];
    prop::collection::vec(token, 1..12).prop_map(|tokens| tokens.join(" "))
}

/// A field or directive line that may stand in a tune body (§3's table).
fn body_line() -> impl Strategy<Value = String> {
    pick(&[
        "K:D",
        "K:Bb dor",
        "K:C exp ^f _b",
        "K:HP",
        "K:treble",
        "M:6/8",
        "M:(2+3+2)/8",
        "M:none",
        "L:1/8",
        "Q:1/4 3/8=60",
        "Q:\"Allegro\" 1/4=120 \"then\"",
        "P:A",
        "V:1",
        "V:Hn3 nm=\"Horn\" t=-7",
        "T:A section",
        "N:a note",
        "R:jig",
        "r:a remark",
        "W:words under the tune",
        "w:doh re mi-fa so_ * | la\\-ti~do",
        "w:one\n+:two",
        "s:!p! * \"^text\" | !f!",
        "U:J = !wedge!",
        "U:J = \"^+\"",
        "I:setbarnb 3",
        "%%MIDI voice 1 instrument=59",
        "%%propagate-accidentals octave",
        "%%text some text",
        "%%vskip 1cm",
        "%%unknowndirective 1 2 3",
        "% a comment",
        "%%begintext\n%%line one\nline two\n%%endtext",
        "x:|",
    ])
}

/// A tune header's lines between `T:` and `K:` (§3).
fn header_line() -> impl Strategy<Value = String> {
    pick(&[
        "C:Trad.",
        "O:England; Yorkshire",
        "B:A book",
        "D:A record",
        "F:http://a.b.c/file.abc",
        "G:flute",
        "H:A history\n+:on two lines",
        "N:notes",
        "R:reel",
        "S:a source",
        "Z:someone",
        "W:words",
        "M:4/4",
        "M:C",
        "L:1/4",
        "Q:3/8=50",
        "P:((AB)3.(CD)3)2",
        "P:A4.B4",
        "V:1 clef=treble name=\"One\" subname=\"1\" stem=up",
        "V:2 bass3 middle=d transpose=-24 octave=-1 stafflines=5 other:thing=1",
        "U:T = !trill!",
        "U:h = !nil!",
        "I:linebreak $",
        "I:linebreak <EOL> $",
        "I:abc-creator a-test",
        "%%score (1 2) [3 | 4] {5 *6}",
        "%%staves [1 2]",
        "%%MIDI chordprog 20",
        "%%writeout-accidentals all",
        "%%titlefont Times-Bold 24",
        "%%scale 0.7",
        "%%pagewidth 21cm",
        "%%measurenb 0",
        "%%stretchlast true",
        "%%writefields X",
        "% comment",
        "J:a field the standard does not define",
    ])
}

/// The last line of a tune header.
fn key_line() -> impl Strategy<Value = String> {
    pick(&[
        "K:C",
        "K:G",
        "K:Am",
        "K:F#Mix",
        "K:Eb major",
        "K:D Phr ^f",
        "K:D exp _b _e ^f",
        "K:none",
        "K:",
        "K:Hp",
        "K:C clef=bass",
        "K:bass",
        "K:Am transpose=-2",
        "K:A locrian treble+8",
    ])
}

/// A tune (§2.2.1) with the number `x`.
fn tune(x: usize) -> impl Strategy<Value = String> {
    (
        prop::collection::vec(header_line(), 0..5),
        key_line(),
        prop::collection::vec(
            prop_oneof![5 => music_line(), 1 => body_line(), 1 => music_line().prop_map(|l| l + "\\")],
            0..6,
        ),
        music_line(),
        any::<bool>(),
    )
        .prop_map(move |(header, key, body, last, plus)| {
            let mut lines = vec![format!("X:{x}"), "T:Generated".to_string()];
            if plus {
                // §12.1.2: the deprecated dialect, decorations as `+...+`.
                lines.push("I:decoration +".to_string());
            }
            lines.extend(header);
            lines.push(key);
            lines.extend(body);
            // The last line of a tune is never a continued one (§6.1.1).
            lines.push(last);
            let text = lines.join("\n") + "\n";
            // `!` stands in decorations only, in this grammar.
            if plus { text.replace('!', "+") } else { text }
        })
}

/// A whole file (§2.2): its first line (read strictly, or loosely, §2.1), maybe a file
/// header, free text, and one to three tunes.
pub(crate) fn file() -> impl Strategy<Value = String> {
    (
        pick(&["%abc-2.1\n", "%abc-2.1\n", "%abc\n", ""]),
        prop::option::of(pick(&[
            "O:England\nR:reel",
            "%%pagewidth 21cm\nU:W = !tenuto!",
            "M:4/4\nL:1/8\n%comment",
            "I:abc-charset utf-8\nI:abc-version 2.1",
        ])),
        prop::option::of(pick(&[
            "Free text, and more of it.\n%%center Typeset",
            "Just prose",
        ])),
        tune(1),
        prop::option::of(tune(2)),
        prop::option::of(tune(3)),
        pick(&["\n", "\r\n", "\r"]),
    )
        .prop_map(|(version, header, text, first, second, third, line_end)| {
            let mut out = version;
            if let Some(header) = header {
                out += &header;
                out += "\n";
            }
            for block in [text, Some(first), second, third].into_iter().flatten() {
                out += "\n";
                out += block.trim_end_matches('\n');
                out += "\n";
            }
            out.replace('\n', &line_end)
        })
}
