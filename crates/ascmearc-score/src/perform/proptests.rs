//! The performance's properties (design §15.3), over generated scores with marks (dynamics,
//! articulations, slurs, hairpins, breaths, fermatas, ornaments, graces) and generated
//! performances (pans, gains,
//! gates, lanes, an expression, a tempo and a ramp, a loop), valid by construction.

use proptest::prelude::*;

use super::tests::{DEFAULTS, try_compiled};
use crate::abc::ast::Span;
use crate::abc::{parse, print};
use crate::expand::Limits;
use crate::fixed::Fixed;
use crate::pattern::Pattern;
use crate::report::Compiled;
use crate::score::{ChanParam, WireEvent};
use crate::time::Time;

/// The ways to fill a 4/4 bar in eighths.
const BARS: &[&[u32]] = &[
    &[8],
    &[4, 4],
    &[2, 2, 4],
    &[2, 2, 2, 2],
    &[1, 1, 2, 4],
    &[1, 1, 1, 1, 2, 2],
    &[4, 2, 1, 1],
    &[3, 1, 2, 2],
];

const MARKS: &[&str] = &[
    "",
    "",
    "",
    "!p!",
    "!f!",
    "!mf!",
    "!pp!",
    ".",
    "!tenuto!",
    "!wedge!",
    "!accent!",
    "!sfz!",
    "T",
    "M",
    "P",
    "~",
    "!turn!",
    "!invertedturn!",
    "!slide!",
];

/// Grace notes, written before a note.
const GRACES: &[&str] = &["{g}", "{/a}", "{ef}", "{c2d}", "{/B,}"];

#[derive(Clone, Debug)]
struct Token {
    /// `None`: a rest.
    letter: Option<char>,
    eighths: u32,
    mark: &'static str,
    /// Before a note only: graces before a rest are refused.
    grace: Option<&'static str>,
}

#[derive(Clone, Debug)]
struct Bar {
    tokens: Vec<Token>,
    /// A slur from token `.0` to `.1`, both notes.
    slur: Option<(usize, usize)>,
    /// A hairpin from token `.0` to `.1`, louder when `.2`.
    hairpin: Option<(usize, usize, bool)>,
    /// A breath before this token.
    breath: Option<usize>,
    /// A fermata on this token (the first voice only).
    fermata: Option<usize>,
}

/// A lane: its voice, gain (or pan), and its points as (bar, value in tenths).
type Lane = (usize, bool, Vec<(usize, i32)>);

#[derive(Clone, Debug)]
pub(crate) struct Piece {
    voices: Vec<Vec<Bar>>,
    pans: Vec<Option<i32>>,
    gains: Vec<Option<i32>>,
    gates: Vec<Option<u32>>,
    /// Each lane: its voice, gain or pan, and its points as (bar, value in tenths).
    lanes: Vec<Lane>,
    expression: Option<(usize, i32)>,
    tempo: Option<u32>,
    ramp: Option<u32>,
    looped: Option<u32>,
}

fn bar(first_voice: bool) -> impl Strategy<Value = Bar> {
    proptest::sample::select(BARS).prop_flat_map(move |lengths| {
        let n = lengths.len();
        (
            proptest::collection::vec(
                (
                    // A note five times in six, else a rest.
                    prop_oneof![
                        5 => proptest::sample::select(b"CDEFGABc".to_vec()).prop_map(Some),
                        1 => Just(None),
                    ],
                    proptest::sample::select(MARKS),
                    prop_oneof![
                        4 => Just(None),
                        1 => proptest::sample::select(GRACES).prop_map(Some),
                    ],
                ),
                n,
            ),
            proptest::option::of((0..n, 0..n)),
            proptest::option::of((0..n, 0..n, any::<bool>())),
            proptest::option::of(1..n.max(2)),
            prop_oneof![1 => (0..n).prop_map(Some), 2 => Just(None)],
        )
            .prop_map(move |(notes, slur, hairpin, breath, fermata)| {
                let tokens: Vec<Token> = notes
                    .into_iter()
                    .zip(lengths.iter())
                    .map(|((letter, mark, grace), &eighths)| Token {
                        letter: letter.map(char::from),
                        eighths,
                        mark,
                        grace: grace.filter(|_| letter.is_some()),
                    })
                    .collect();
                let order = |(a, b): (usize, usize)| (a.min(b), a.max(b));
                let slur = slur.map(order).filter(|&(a, b)| {
                    a < b && tokens[a].letter.is_some() && tokens[b].letter.is_some()
                });
                Bar {
                    hairpin: hairpin.map(|(a, b, up)| {
                        let (a, b) = order((a, b));
                        (a, b, up)
                    }),
                    breath: breath.filter(|&k| k < tokens.len()),
                    slur,
                    fermata: fermata.filter(|_| first_voice),
                    tokens,
                }
            })
    })
}

pub(crate) fn piece() -> impl Strategy<Value = Piece> {
    (1_usize..4, 1_usize..5).prop_flat_map(|(voices, bars)| {
        let voice = |first: bool| proptest::collection::vec(bar(first), bars);
        let music = (
            voice(true),
            proptest::collection::vec(voice(false), voices - 1),
        )
            .prop_map(|(a, rest)| std::iter::once(a).chain(rest).collect::<Vec<_>>());
        let lane = (
            0..voices,
            any::<bool>(),
            proptest::collection::vec((1..=bars, -120_i32..=0), 1..4),
        )
            .prop_map(|(v, gain, mut points)| {
                points.sort_by_key(|p| p.0);
                (v, gain, points)
            });
        (
            music,
            proptest::collection::vec(proptest::option::of(-2_i32..=2), voices),
            proptest::collection::vec(proptest::option::of(-120_i32..=0), voices),
            proptest::collection::vec(proptest::option::of(1_u32..=100), voices),
            proptest::collection::vec(lane, 0..3),
            proptest::option::of((1..=bars, -60_i32..=0)),
            proptest::option::of(40_u32..=160),
            proptest::option::of(30_u32..=200),
            proptest::option::of(0_u32..=4),
        )
            .prop_map(
                |(voices, pans, gains, gates, lanes, expression, tempo, ramp, looped)| Piece {
                    voices,
                    pans,
                    gains,
                    gates,
                    lanes,
                    expression,
                    tempo,
                    ramp,
                    looped,
                },
            )
    })
}

impl Piece {
    /// The score, with its notes `transpose` semitones up and every length written in units of
    /// `1/unit` (8 or 16).
    pub(crate) fn abc(&self, unit: u32, transpose: i32) -> String {
        let mut s = format!("%abc-2.1\nX:1\nT:generated\nM:4/4\nL:1/{unit}\nQ:1/4=96\nK:C");
        if transpose != 0 {
            s.push_str(&format!(" transpose={transpose}"));
        }
        s.push('\n');
        for (v, bars) in self.voices.iter().enumerate() {
            s.push_str(&format!("[V:{}] ", v + 1));
            for bar in bars {
                for (k, t) in bar.tokens.iter().enumerate() {
                    if bar.breath == Some(k) {
                        s.push_str("!breath!");
                    }
                    if bar.hairpin.is_some_and(|h| h.0 == k) {
                        s.push_str(if bar.hairpin.is_some_and(|h| h.2) {
                            "!<(!"
                        } else {
                            "!>(!"
                        });
                    }
                    if bar.slur.is_some_and(|x| x.0 == k) {
                        s.push('(');
                    }
                    if let Some(g) = t.grace {
                        s.push_str(g);
                    }
                    if bar.fermata == Some(k) {
                        s.push_str("!fermata!");
                    }
                    s.push_str(t.mark);
                    s.push(t.letter.unwrap_or('z'));
                    s.push_str(&(t.eighths * unit / 8).to_string());
                    if bar.slur.is_some_and(|x| x.1 == k) {
                        s.push(')');
                    }
                    if bar.hairpin.is_some_and(|h| h.1 == k) {
                        s.push_str(if bar.hairpin.is_some_and(|h| h.2) {
                            "!<)!"
                        } else {
                            "!>)!"
                        });
                    }
                    s.push(' ');
                }
                s.push_str("| ");
            }
            s.push('\n');
        }
        s
    }

    pub(crate) fn performance(&self) -> String {
        let tenths = |x: i32| {
            let sign = if x < 0 { "-" } else { "" };
            format!("{sign}{}.{}", x.abs() / 10, x.abs() % 10)
        };
        let mut s = String::new();
        for v in 0..self.voices.len() {
            s.push_str(&format!("[[voice]]\nid = \"{}\"\npatch = \"x\"\n", v + 1));
            if let Some(p) = self.pans[v] {
                s.push_str(&format!("pan = {}\n", tenths(p)));
            }
            if let Some(g) = self.gains[v] {
                s.push_str(&format!("gain = {}\n", tenths(g)));
            }
            if let Some(g) = self.gates[v] {
                s.push_str(&format!("gate = {}\n", f_share(g)));
            }
        }
        for (v, gain, points) in &self.lanes {
            let points: Vec<String> = points
                .iter()
                .map(|(bar, x)| {
                    // Two pan lanes of -0.4 and a pan of -0.2 stay inside -1.
                    let value = if *gain { *x } else { x / 30 };
                    format!("{{ at = \"{bar}\", value = {} }}", tenths(value))
                })
                .collect();
            s.push_str(&format!(
                "[[lane]]\nvoices = [\"{}\"]\nparam = \"{}\"\npoints = [{}]\n",
                v + 1,
                if *gain { "gain" } else { "pan" },
                points.join(", ")
            ));
        }
        if let Some((bar, gain)) = self.expression {
            s.push_str(&format!(
                "[[expression]]\nword = \"dolce\"\nat = \"{bar}\"\nvoices = \"all\"\ngain = {}\n",
                tenths(gain)
            ));
        }
        if self.tempo.is_some() || self.ramp.is_some() {
            s.push_str("[tempo]\n");
            if let Some(bpm) = self.tempo {
                s.push_str(&format!("beat = \"1/4\"\nbpm = {bpm}\n"));
            }
            if let Some(bpm) = self.ramp {
                s.push_str(&format!(
                    "[[tempo.ramp]]\nfrom = \"1\"\nto = \"end\"\nbpm = {bpm}\nstep = \"1/8\"\n"
                ));
            }
        }
        if let Some(rest) = self.looped {
            s.push_str(&format!("[loop]\nfrom = \"1\"\nrest = {rest}\n"));
        }
        s
    }
}

/// A share in hundredths as an exact gate: 100 is `"100/100"`, 5 is `"5/100"`.
fn f_share(h: u32) -> String {
    format!("\"{h}/100\"")
}

pub(crate) fn perform(text: &str, perf: &str) -> Result<Compiled, TestCaseError> {
    try_compiled(text, perf, DEFAULTS, &Limits::DEFAULT)
        .map_err(|e| TestCaseError::fail(format!("{}\n{text}\n{perf}", e.first())))
}

/// The score with every place in the text forgotten: what must not depend on how it was
/// written.
fn placeless(mut c: Compiled) -> Compiled {
    for span in &mut c.report.spans {
        *span = Span::default();
    }
    for q in &mut c.report.replaced {
        q.span = Span::default();
    }
    c
}

fn check(c: &Compiled) -> Result<(), TestCaseError> {
    let s = &c.score;
    prop_assert_eq!(c.report.spans.len(), s.notes.len());
    // Every NoteOn has exactly one NoteOff, later, with its id.
    let wire = s.wire();
    for n in &s.notes {
        let on: Vec<Time> = wire
            .iter()
            .filter(|w| w.1 == WireEvent::NoteOn { note: n.id })
            .map(|w| w.0)
            .collect();
        let off: Vec<Time> = wire
            .iter()
            .filter(|w| w.1 == WireEvent::NoteOff { note: n.id })
            .map(|w| w.0)
            .collect();
        prop_assert_eq!(on.len(), 1);
        prop_assert_eq!(off.len(), 1);
        prop_assert!(off[0] > on[0]);
    }
    for pair in wire.windows(2) {
        prop_assert!(pair[0].0 <= pair[1].0, "the wire view is in time order");
    }
    // Nothing falls off either end; every length is above zero.
    for n in &s.notes {
        prop_assert!(n.onset >= Time::ZERO && n.onset < s.length);
        prop_assert!(n.length.is_positive());
        prop_assert!(n.end() <= s.length);
    }
    // Sorted, and the ids dense.
    for (k, n) in s.notes.iter().enumerate() {
        prop_assert_eq!(n.id as usize, k);
    }
    for pair in s.notes.windows(2) {
        let key = |n: &crate::score::Note| {
            (
                n.onset,
                n.channel,
                n.pitch,
                c.report.spans[n.id as usize].start,
            )
        };
        prop_assert!(key(&pair[0]) <= key(&pair[1]));
    }
    for pair in s.note_ramps.windows(2) {
        prop_assert!((pair[0].note, pair[0].from) <= (pair[1].note, pair[1].from));
    }
    // Every ramp inside its note.
    for r in &s.note_ramps {
        let n = &s.notes[r.note as usize];
        prop_assert!(r.from >= n.onset && r.to <= n.end() && r.from < r.to);
    }
    // A channel's curve has a value at every position: its ramps cover the piece, end to end.
    for c in 0..s.channels.len() {
        for param in [ChanParam::Gain, ChanParam::Pan] {
            let ramps: Vec<_> = s
                .channel_ramps
                .iter()
                .filter(|r| usize::from(r.channel) == c && r.param == param)
                .collect();
            if ramps.is_empty() {
                continue;
            }
            prop_assert_eq!(ramps[0].from, Time::ZERO);
            prop_assert_eq!(ramps[ramps.len() - 1].to, s.length);
            for pair in ramps.windows(2) {
                prop_assert_eq!(pair[0].to, pair[1].from);
            }
            for r in &ramps {
                prop_assert!(r.from < r.to);
                if param == ChanParam::Pan {
                    let pan = s.channels[c].pan;
                    for v in [r.start, r.end] {
                        let total = pan.checked_add(v).expect("fits");
                        prop_assert!(total >= Fixed(-65536) && total <= Fixed(65536));
                    }
                }
            }
        }
    }
    // The tempo map covers the piece with no gap, and every time asked is on its grid.
    let map = &s.tempo;
    prop_assert_eq!(map.segments[0].from, 0);
    for pair in map.segments.windows(2) {
        prop_assert!(pair[0].from < pair[1].from);
    }
    prop_assert!(map.segments[map.segments.len() - 1].from < map.end);
    for n in &s.notes {
        prop_assert!(map.ticks(n.onset).is_some() && map.ticks(n.end()).is_some());
    }
    let end = map.seconds(map.end).expect("fits");
    prop_assert_eq!(end.den, i128::from(map.grid) * i128::from(map.base));
    // The queries over any cut of [0, length), joined, are the list.
    let mut cuts = vec![Time::ZERO, s.length];
    for n in s.notes.iter().step_by(3) {
        cuts.push(n.onset);
        cuts.push(n.end().min(s.length));
    }
    cuts.sort();
    cuts.dedup();
    let mut joined = Vec::new();
    for pair in cuts.windows(2) {
        s.query(pair[0], pair[1], &mut joined);
    }
    prop_assert_eq!(&joined, &s.notes);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// A valid piece performs, and its Score keeps design §15.3's invariants.
    #[test]
    fn generated_pieces_perform_and_keep_their_invariants(p in piece()) {
        let s = perform(&p.abc(8, 0), &p.performance())?;
        check(&s)?;
    }

    /// Transposing every note by `n` moves every pitch by `n` and changes nothing else.
    #[test]
    fn transposition_moves_only_pitches(p in piece(), n in -12_i32..=12) {
        let perf = p.performance();
        let mut base = placeless(perform(&p.abc(8, 0), &perf)?);
        let moved = placeless(perform(&p.abc(8, n), &perf)?);
        for note in &mut base.score.notes {
            note.pitch = Fixed(note.pitch.0 + (n << 16));
        }
        prop_assert_eq!(base, moved);
    }

    /// Doubling `L:` and halving every written length changes nothing.
    #[test]
    fn doubling_the_unit_and_halving_the_lengths_changes_nothing(p in piece()) {
        let perf = p.performance();
        let eighths = placeless(perform(&p.abc(8, 0), &perf)?);
        let sixteenths = placeless(perform(&p.abc(16, 0), &perf)?);
        prop_assert_eq!(eighths, sixteenths);
    }

    /// compile(print(ast)) = compile(ast), through the performance too.
    #[test]
    fn the_printed_tree_performs_the_same(p in piece()) {
        let text = p.abc(8, 0);
        let perf = p.performance();
        let parsed = parse(&text).map_err(|e| TestCaseError::fail(e.to_string()))?;
        let printed = print(&parsed.file);
        let a = placeless(perform(&text, &perf)?);
        let b = placeless(perform(&printed, &perf)?);
        prop_assert_eq!(a, b);
    }
}
