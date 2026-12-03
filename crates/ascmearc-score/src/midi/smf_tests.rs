//! The `.mid` export (design §13.1, §15.3): read back by `midi-msg`, a reader that is not
//! ours, it gives the event list's onsets, lengths, and pitches exactly, and the tempo map to
//! the microsecond the format keeps.

use super::Error;
use super::read::{self, Read, ReadNote};
use crate::expand::Limits;
use crate::fixed::Fixed;
use crate::perform::file::{Defaults, Performance};
use crate::perform::{Texts, compile};
use crate::report::Compiled;
use crate::time::Time;

pub(super) const DEFAULTS: &str = include_str!("../../../../assets/music/defaults.toml");

/// The `.mid` of a compiled piece, with its bar map.
pub(super) fn smf(c: &Compiled) -> Result<Vec<u8>, Error> {
    super::smf(&c.score, &c.report.bars)
}

/// The `.midi2` of a compiled piece, with its bar map.
pub(super) fn clip(c: &Compiled) -> Result<Vec<u8>, Error> {
    super::clip(&c.score, &c.report.bars)
}

/// A piece compiled with `perf`, or with every voice on the patch `sine` (and `extra` after
/// each `[[voice]]` entry) when `perf` is `None`.
pub(super) fn compile_with(abc: &str, perf: Option<&str>, extra: &str) -> Compiled {
    try_compile(abc, perf, extra).unwrap_or_else(|e| panic!("{e}"))
}

pub(super) fn try_compile(abc: &str, perf: Option<&str>, extra: &str) -> Result<Compiled, String> {
    let generated;
    let perf = match perf {
        Some(p) => p,
        None => {
            generated = plain(abc, extra)?;
            &generated
        }
    };
    let p: Performance = toml::from_str(perf).map_err(|e| e.to_string())?;
    let d: Defaults = toml::from_str(DEFAULTS).expect("the defaults are toml");
    let texts = Texts {
        score: abc,
        performance: perf,
        defaults: DEFAULTS,
    };
    compile(&texts, &p, &d, &Limits::DEFAULT).map_err(|e| e[0].to_string())
}

/// A performance naming each voice of the score's first tune, which it chooses; with a
/// quarter at 120 a minute when the score has no `Q:` at its start.
pub(super) fn plain(abc: &str, extra: &str) -> Result<String, String> {
    let parsed = crate::abc::parse(abc).map_err(|e| e.errors[0].to_string())?;
    let first = crate::expand::tunes(&parsed.file).first().copied();
    let t = crate::expand::expand(abc, &parsed.file, first, &Limits::DEFAULT)
        .map_err(|e| e.to_string())?;
    let mut out: String = t
        .voices
        .iter()
        .map(|v| format!("[[voice]]\nid = {:?}\npatch = \"sine\"\n{extra}", v.id))
        .collect();
    if let Some(n) = first {
        out.push_str(&format!("[piece]\ntune = {n}\n"));
    }
    if t.tempo.first().is_none_or(|m| m.at != Time::ZERO) {
        out.push_str("[tempo]\nbeat = \"1/4\"\nbpm = 120\n");
    }
    Ok(out)
}

/// `t` in ticks of `q` a quarter note.
pub(super) fn ticks(t: Time, q: u64) -> u64 {
    let n = i128::from(t.num()) * 4 * i128::from(q);
    let d = i128::from(t.den());
    assert_eq!(n % d, 0, "{t} is on the clock");
    u64::try_from(n / d).expect("fits")
}

/// The score's notes as a reader should find them, with `voice` from the channel.
pub(super) fn expected(
    s: &Compiled,
    q: u64,
    voice: impl Fn(u16) -> usize,
) -> Vec<(usize, u64, u64, u32)> {
    let mut out: Vec<_> = s
        .score
        .notes
        .iter()
        .map(|n| {
            (
                voice(n.channel),
                ticks(n.onset, q),
                ticks(n.length, q),
                u32::try_from(n.pitch.0 >> 7).expect("a pitch above 0"),
            )
        })
        .collect();
    out.sort();
    out
}

pub(super) fn found(r: &Read) -> Vec<(usize, u64, u64, u32)> {
    let mut out: Vec<_> = r
        .notes
        .iter()
        .map(|n| (n.voice, n.on, n.length, n.pitch))
        .collect();
    out.sort();
    out
}

/// The round trip (design §15.3): every note at its exact tick, of its length and pitch, on
/// its voice's track; each tempo segment at its tick, its microseconds within half of one of
/// the exact period's.
pub(super) fn round_trip(s: &Compiled) -> Read {
    let bytes = smf(s).unwrap_or_else(|e| panic!("{e}"));
    let r = read::smf(&bytes);
    let q = r.per_quarter;
    assert_eq!(
        found(&r),
        expected(s, q, |c| usize::from(c) + 1),
        "the notes"
    );
    let d = i64::try_from(s.score.tempo.grid).expect("fits");
    let b = i128::from(s.score.tempo.base);
    let tempos: Vec<(u64, u64)> = r.tempos.clone();
    assert_eq!(
        tempos.len(),
        s.score.tempo.segments.len(),
        "a Set Tempo a segment"
    );
    for (seg, (tick, us)) in s.score.tempo.segments.iter().zip(&tempos) {
        let at = Time::new(i64::try_from(seg.from).expect("fits"), d).expect("D");
        assert_eq!(*tick, ticks(at, q));
        // |us − period × 250 000| ≤ 1/2, period = seg.period / B: in integers, ×2B.
        let exact2 = i128::from(seg.period) * 500_000;
        let ours2 = i128::from(*us) * 2 * b;
        assert!(
            (ours2 - exact2).abs() <= b,
            "{us} µs for {}/{b} s",
            seg.period
        );
    }
    // The tracks are named after the voices.
    let names: Vec<&str> = s.score.channels.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(r.names, names);
    r
}

fn t(n: i64, d: i64) -> Time {
    Time::new(n, d).expect("a time")
}

const TWO_BARS: &str = "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=90\nK:G\n\
    !p!G2 (3ABc d2|!f!g3 f/e/ d2|\n";

#[test]
fn a_plain_piece_reads_back_note_for_note() {
    let s = compile_with(TWO_BARS, None, "gm = 41\n");
    let r = round_trip(&s);
    // A triplet's eighth gated is 1/12 × 23/25 of a whole note, 23/75 of a quarter; a
    // sixteenth gated 23/100: the least that holds every time is 300.
    assert_eq!(r.per_quarter, 300);
    // Q:1/4=90: 666 666.67 µs a quarter, rounded.
    assert_eq!(r.tempos, vec![(0, 666_667)]);
    assert_eq!(r.meters, vec![(0, 3, 2)]);
    // The program on the voice's channel, which is the first.
    assert_eq!(r.programs, vec![(0, 0, 41)]);
    // p and f: velocities by the curve (-13 dB is 60, -3.3 dB is 105).
    let velocities: Vec<u32> = r.notes.iter().map(|n| n.velocity).collect();
    assert!(velocities[..5].iter().all(|&v| v == 60), "{velocities:?}");
    assert!(velocities[5..].iter().all(|&v| v == 105), "{velocities:?}");
    // The volume (0 dB: 127) and the pan (centre: 64) at the start, and nothing after.
    assert_eq!(r.controls, vec![(0, 0, 7, 127), (0, 0, 10, 64)]);
    assert!(r.texts.is_empty());
}

#[test]
fn the_bytes_are_the_specifications() {
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nC D|\n",
        None,
        "gate = 1\n",
    );
    let bytes = smf(&s).expect("exports");
    let want: Vec<u8> = [
        // MThd, 6, format 1, two tracks, one tick a quarter note.
        &b"MThd"[..],
        &[0, 0, 0, 6, 0, 1, 0, 2, 0, 1],
        b"MTrk",
        &[0, 0, 0, 19],
        // 2/4: nn 2, dd 2 (a quarter), 24 clocks a click, 8 32nds a quarter.
        &[0x00, 0xFF, 0x58, 4, 2, 2, 24, 8],
        // 500 000 µs a quarter.
        &[0x00, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20],
        &[0x02, 0xFF, 0x2F, 0x00],
        b"MTrk",
        &[0, 0, 0, 33],
        &[0x00, 0xFF, 0x03, 1, b'1'],
        &[0x00, 0xB0, 7, 127],
        &[0x00, 0xB0, 10, 64],
        // mf, -6 dB: velocity 90. An off is velocity 64.
        &[0x00, 0x90, 60, 90],
        &[0x01, 0x80, 60, 64],
        &[0x00, 0x90, 62, 90],
        &[0x01, 0x80, 62, 64],
        &[0x00, 0xFF, 0x2F, 0x00],
    ]
    .concat();
    assert_eq!(bytes, want);
}

#[test]
fn a_unison_takes_a_spare_channel_and_says_so() {
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n[CC] [CE]|\n",
        None,
        "",
    );
    let r = round_trip(&s);
    let channels: Vec<(u16, u32)> = r.notes.iter().map(|n| (n.channel, n.pitch >> 9)).collect();
    assert_eq!(channels, vec![(0, 60), (1, 60), (0, 60), (0, 64)]);
    assert_eq!(r.texts, vec!["note #1 on channel 2: a unison".to_string()]);
    // The spare channel has the voice's volume and pan too.
    assert!(r.controls.contains(&(1, 0, 7, 127)) && r.controls.contains(&(1, 0, 10, 64)));
}

#[test]
fn a_note_with_its_own_ramp_takes_a_channel_while_others_sound() {
    // D is held across the hairpin (its ramp: perform's tests), and a second voice sounds
    // with it: so D's ramp is its channel's volume, on a spare channel... but the second voice
    // has a channel of its own, so D is alone on the first and stays.
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!C !<(!D E!<)! !f!F|\n",
        None,
        "",
    );
    assert_eq!(s.score.note_ramps.len(), 1);
    let r = round_trip(&s);
    assert!(
        r.texts.is_empty(),
        "alone on its voice's channel: {:?}",
        r.texts
    );
    // Its ramp rises 4.46 dB: its velocity carries the peak, and its volume steps up each
    // 1/32 note from 1/4 to 12/25 by the curve to the channel's 127, where it stays.
    let volumes: Vec<(u64, u32)> = r
        .controls
        .iter()
        .filter(|c| c.0 == 0 && c.2 == 7)
        .map(|c| (c.1, c.3))
        .collect();
    let q = r.per_quarter;
    assert_eq!(volumes.first(), Some(&(0, 127)));
    assert_eq!(volumes.last().map(|v| v.1), Some(127));
    assert!(volumes.len() > 3, "{volumes:?}");
    assert!(volumes.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(
        volumes[1..].windows(2).all(|w| w[0].1 < w[1].1),
        "{volumes:?}"
    );
    assert!(volumes.iter().all(|v| v.0 <= ticks(t(12, 25), q)));
    // p is -13 dB, the peak 4.46 dB more: 127 × 10^(-8.54/40), velocity 78.
    assert_eq!(r.notes[1].velocity, 78);

    // A chord under the same hairpin: the held D has company, and moves.
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!C !<(![DF]2!<)! !f!F|\n",
        None,
        "",
    );
    assert!(!s.score.note_ramps.is_empty());
    let r = round_trip(&s);
    assert!(
        r.texts.iter().all(|t| t.ends_with("its own ramps")) && !r.texts.is_empty(),
        "{:?}",
        r.texts
    );
}

#[test]
fn what_the_format_cannot_hold_is_refused_with_its_place() {
    let base = compile_with(TWO_BARS, None, "");
    // A pitch off the grid.
    let mut s = base.clone();
    s.score.notes[2].pitch = Fixed(s.score.notes[2].pitch.0 + 0x8000);
    assert_eq!(
        smf(&s),
        Err(Error::Pitch {
            note: 2,
            place: "bar 1:2+1/3".to_string()
        })
    );
    // A time no 15-bit division holds: 1/32771 of a whole note (prime).
    let mut s = base.clone();
    let odd = t(1, 32771);
    s.score.notes[3].length = odd;
    match smf(&s) {
        Err(Error::Division { note, limit, .. }) => {
            assert_eq!((note, limit), (Some(3), 0x7FFF));
        }
        other => panic!("{other:?}"),
    }
    // A voice of sixteen lanes: one port's fifteen channels cannot hold it.
    let abc = format!(
        "%abc-2.1\nX:1\nT:t\nM:1/4\nL:1/4\nQ:1/4=60\n{}K:C\n{}",
        (1..=16).map(|v| format!("V:{v}\n")).collect::<String>(),
        (1..=16)
            .map(|v| format!("[V:{v}] C|\n"))
            .collect::<String>()
    );
    let mut s = compile_with(&abc, None, "");
    for n in &mut s.score.notes {
        n.channel = 0;
    }
    assert_eq!(
        smf(&s),
        Err(Error::Channels {
            needed: 16,
            limit: 15
        })
    );
    // Fifteen fit, channel 10 skipped.
    let abc = format!(
        "%abc-2.1\nX:1\nT:t\nM:1/4\nL:1/4\nQ:1/4=60\n{}K:C\n{}",
        (1..=15).map(|v| format!("V:{v}\n")).collect::<String>(),
        (1..=15)
            .map(|v| format!("[V:{v}] C|\n"))
            .collect::<String>()
    );
    let r = round_trip(&compile_with(&abc, None, ""));
    let mut channels: Vec<u16> = r.notes.iter().map(|n| n.channel).collect();
    channels.sort();
    assert_eq!(channels, (0..16).filter(|&c| c != 9).collect::<Vec<u16>>());
}

#[test]
fn voices_past_one_ports_channels_take_the_next_port() {
    // Sixteen voices, the first with a unison (two lanes): port 0 holds the first fourteen
    // voices (fifteen channels), and the last two start port 1.
    let abc = format!(
        "%abc-2.1\nX:1\nT:t\nM:1/4\nL:1/4\nQ:1/4=60\n{}K:C\n[V:1] [CC]|\n{}",
        (1..=16).map(|v| format!("V:{v}\n")).collect::<String>(),
        (2..=16)
            .map(|v| format!("[V:{v}] C|\n"))
            .collect::<String>()
    );
    let s = compile_with(&abc, None, "");
    let bytes = smf(&s).expect("exports");
    // Each voice's track names its port, after its name.
    let file = midi_msg::MidiFile::from_midi(&bytes).expect("reads");
    let ports: Vec<u8> = file
        .tracks
        .iter()
        .skip(1)
        .map(|t| {
            t.events()
                .iter()
                .find_map(|e| match &e.event {
                    midi_msg::MidiMsg::Meta {
                        msg:
                            midi_msg::Meta::Unknown {
                                meta_type: 0x21,
                                data,
                            },
                    } => Some(data[0]),
                    _ => None,
                })
                .expect("a MIDI Port event")
        })
        .collect();
    let mut want = vec![0_u8; 14];
    want.extend([1, 1]);
    assert_eq!(ports, want);
    let r = round_trip(&s);
    // (voice, channel): port × 16 + channel, channel 10 skipped on each port, the spare lane
    // after the port's first lanes.
    let mut channels: Vec<(usize, u16)> = r.notes.iter().map(|n| (n.voice, n.channel)).collect();
    channels.sort();
    channels.dedup();
    let mut want: Vec<(usize, u16)> = vec![(1, 0), (1, 15)];
    let firsts = (0..16_u16).filter(|&c| c != 9);
    want.extend((2..=14).zip(firsts.skip(1)));
    want.extend([(15, 16), (16, 17)]);
    want.sort();
    assert_eq!(channels, want);
}

#[test]
fn a_pickup_and_a_meter_change_are_bars_of_their_own() {
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=60\nK:C\nC2|D2 E2 F2|[M:6/8] G3 A3|\n",
        None,
        "",
    );
    let r = round_trip(&s);
    let q = r.per_quarter;
    assert_eq!(
        r.meters,
        vec![
            (0, 1, 2),
            (ticks(t(1, 4), q), 3, 2),
            (ticks(t(1, 1), q), 6, 3)
        ]
    );
}

#[test]
fn a_tempo_change_and_a_lane_read_back() {
    let perf = "[[voice]]\nid = \"1\"\npatch = \"sine\"\npan = -0.5\n\
        [[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [{ at = \"1\", value = 0.0 }, { at = \"2\", value = -12.0 }]\n";
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|[Q:1/4=80] E F|\n",
        Some(perf),
        "",
    );
    let r = round_trip(&s);
    assert_eq!(
        r.tempos,
        vec![(0, 1_000_000), (ticks(t(1, 2), r.per_quarter), 750_000)]
    );
    let pans: Vec<u32> = r
        .controls
        .iter()
        .filter(|c| c.2 == 10)
        .map(|c| c.3)
        .collect();
    assert_eq!(pans, vec![32]);
    // The lane falls by the curve over bar 1, a step each 1/32 note: 16 steps and its end.
    let volumes: Vec<u32> = r
        .controls
        .iter()
        .filter(|c| c.2 == 7)
        .map(|c| c.3)
        .collect();
    assert_eq!(volumes.first(), Some(&127));
    assert_eq!(
        volumes.last(),
        Some(&64),
        "-12 dB: 127 × 10^(-0.3), rounded"
    );
    assert!(volumes.windows(2).all(|w| w[0] > w[1]), "{volumes:?}");
}

#[test]
fn notes_read_back_are_the_notes() {
    // A reader's pairing is the score's own: a check of the helpers on a known file.
    let s = compile_with(TWO_BARS, None, "");
    let r = round_trip(&s);
    assert_eq!(r.notes.len(), s.score.notes.len());
    assert!(r.notes.iter().all(|n: &ReadNote| n.voice == 1));
}

/// The game's *Vorspiel*, 37 voices, exports over three ports and reads back note for note.
#[test]
fn the_vorspiel_exports_over_ports() {
    let abc = include_str!("../../../../assets/music/rheingold_vorspiel.abc");
    let s = compile_with(abc, None, "");
    let r = round_trip(&s);
    let ports = r.notes.iter().map(|n| n.channel / 16).max().expect("notes") + 1;
    assert_eq!((s.score.channels.len(), ports), (37, 3));
    assert!(clip(&s).is_ok());
}

/// A score made in code, with no ABC and no report (as a MIDI importer or a generator would
/// make one): four quarter notes at 120 a minute (#2429).
fn made_in_code() -> crate::score::Score {
    use crate::score::{Channel, Note, Score};
    use crate::time::{Segment, TempoMap};
    let quarter = Time::new(1, 4).expect("a time");
    let notes = (0..4_i32)
        .map(|k| Note {
            id: u32::try_from(k).expect("small"),
            channel: 0,
            onset: Time::new(i64::from(k), 4).expect("a time"),
            length: quarter,
            pitch: Fixed::int(60 + 2 * k).expect("fits"),
            gain: Fixed::ZERO,
        })
        .collect();
    Score {
        channels: vec![Channel {
            id: "1".into(),
            name: "1".into(),
            patch: "sine".into(),
            pan: Fixed::ZERO,
            gain: Fixed::ZERO,
            voices: None,
            players: 1,
            gm: None,
        }],
        notes,
        note_ramps: Vec::new(),
        channel_ramps: Vec::new(),
        // Two seconds a whole note, over the four quarters.
        tempo: TempoMap {
            grid: 4,
            base: 1,
            segments: vec![Segment { from: 0, period: 2 }],
            end: 4,
        },
        length: Time::WHOLE,
        looped: None,
        gain: Fixed::ZERO,
    }
}

/// It exports with no bar map, so with no time signature, and reads back note for note.
#[test]
fn a_score_made_in_code_exports_with_no_bars() {
    let s = made_in_code();
    let r = read::smf(&super::smf(&s, &[]).expect("a .mid"));
    assert_eq!(r.notes.len(), 4);
    assert!(r.meters.is_empty());
    assert_eq!(r.tempos.len(), 1);
    assert!(super::clip(&s, &[]).is_ok());
    let counted = crate::perform::voices::count(&s, &[1]).expect("counted");
    // Legato: each note's tail and guard reach the next one's start.
    assert_eq!(counted.piece.voices, 2);
}
