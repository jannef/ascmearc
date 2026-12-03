//! The Clip File (design §13.2): its bytes typed from the specifications, a regression
//! snapshot, and its content read back (by our own reader, `read::clip`) equal to the `.mid`'s
//! as `midi-msg` reads it. Our code reading our code: not an oracle until a second
//! implementation that reads Clip Files exists.

use super::Error;
use super::read::{self, Read};
use super::smf_tests::{clip, compile_with, expected, found, smf, ticks};
use crate::fixed::Fixed;
use crate::report::Compiled;
use crate::time::Time;

fn t(n: i64, d: i64) -> Time {
    Time::new(n, d).expect("a time")
}

/// The Clip File's words after its eight-byte header.
fn words(bytes: &[u8]) -> Vec<u32> {
    assert_eq!(&bytes[..8], b"SMF2CLIP");
    bytes[8..]
        .chunks(4)
        .map(|c| u32::from_be_bytes(c.try_into().expect("whole words")))
        .collect()
}

#[test]
fn the_words_are_the_specifications() {
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nC D|\n",
        None,
        "gate = 1\ngm = 0\n",
    );
    let want: Vec<u32> = vec![
        // DCS 0, DCTPQ 1 (M2-116-U §6; M2-104-UM §7.2.3.1).
        0x0040_0000,
        0x0030_0001,
        // DCS 0, Start of Clip (§7; M2-104-UM §7.1).
        0x0040_0000,
        0xF020_0000,
        0,
        0,
        0,
        // Set Tempo: 50 000 000 tens of nanoseconds a quarter (M2-104-UM §7.5.3).
        0x0040_0000,
        0xD010_0000,
        50_000_000,
        0,
        0,
        // Set Time Signature 2/4: numerator 2, 2^2, 8 32nds (§7.5.4).
        0x0040_0000,
        0xD010_0001,
        0x0202_0800,
        0,
        0,
        // Program Change 0, no bank (§7.4.9).
        0x0040_0000,
        0x40C0_0000,
        0,
        // Controllers 7 and 10 at 32 bits: 0 dB is full; the centre is 2^31.
        0x0040_0000,
        0x40B0_0700,
        0xFFFF_FFFF,
        0x0040_0000,
        0x40B0_0A00,
        0x8000_0000,
        // Note On C, no attribute, velocity 46 395 (mf, -6 dB).
        0x0040_0000,
        0x4090_3C00,
        46_395 << 16,
        // A quarter later: its Note Off (velocity 0x8000), then D's On.
        0x0040_0001,
        0x4080_3C00,
        0x8000_0000,
        0x0040_0000,
        0x4090_3E00,
        46_395 << 16,
        0x0040_0001,
        0x4080_3E00,
        0x8000_0000,
        // End of Clip, at the end.
        0x0040_0000,
        0xF021_0000,
        0,
        0,
        0,
    ];
    assert_eq!(words(&clip(&s).expect("exports")), want);
}

/// The Clip File's content, as our reader reads it, against the `.mid`'s through `midi-msg`:
/// the same clock, notes, tempos (to the rounding of each unit), meters, and programs.
pub(super) fn same_content(s: &Compiled) -> (Read, Read) {
    let c = read::clip(&clip(s).expect("a Clip File"));
    let m = read::smf(&smf(s).expect("a .mid"));
    assert_eq!(c.per_quarter, m.per_quarter, "one clock");
    assert_eq!(
        found(&c),
        expected(s, c.per_quarter, usize::from),
        "the notes"
    );
    let mid_notes: Vec<_> = found(&m)
        .into_iter()
        .map(|(v, on, len, p)| (v - 1, on, len, p))
        .collect();
    assert_eq!(found(&c), mid_notes, "as the .mid's");
    assert_eq!(c.meters, m.meters);
    assert_eq!(c.tempos.len(), m.tempos.len());
    for ((ct, ten_ns), (mt, us)) in c.tempos.iter().zip(&m.tempos) {
        assert_eq!(ct, mt);
        assert!(ten_ns.abs_diff(us * 100) <= 50, "{ten_ns} and {us}");
    }
    let programs = |r: &Read| r.programs.iter().map(|p| (p.1, p.2)).collect::<Vec<_>>();
    assert_eq!(
        programs(&c).len(),
        s.score.channels.iter().filter(|c| c.gm.is_some()).count()
    );
    assert!(programs(&c).iter().all(|p| programs(&m).contains(p)));
    (c, m)
}

#[test]
fn its_content_is_the_mids() {
    for (abc, extra) in [
        (
            "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=90\nK:G\n!p!G2 (3ABc d2|!f!g3 f/e/ d2|\n",
            "gm = 41\n",
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=60\nK:C\nC2|D2 E2 F2|[M:6/8] G3 A3|\n",
            "",
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!C !<(![DF]2!<)! !f!F|\n",
            "gm = 70\n",
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n[CC] [CE]|\n",
            "",
        ),
        (
            "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/8\nQ:3/8=60\nV:1\nV:2\nK:C\n[V:1] (5CDEFG z2|\n[V:2] C,4|\n",
            "",
        ),
    ] {
        same_content(&compile_with(abc, None, extra));
    }
}

#[test]
fn a_unison_and_a_pitch_off_the_grid_are_notes_with_a_pitch_of_their_own() {
    let mut s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\n[CC] D|\n",
        None,
        "",
    );
    // D a quarter tone sharp.
    s.score.notes[2].pitch = Fixed(s.score.notes[2].pitch.0 + 0x8000);
    let w = words(&clip(&s).expect("exports"));
    let ons: Vec<(u32, u32)> = w
        .windows(2)
        .filter(|p| p[0] >> 20 == 0x409)
        .map(|p| (p[0], p[1] & 0xFFFF))
        .collect();
    assert_eq!(
        ons,
        vec![
            // C on its own number; the unison's C on number 0, with Pitch 7.9 = 60 × 512.
            (0x4090_3C00, 0),
            (0x4090_0003, 60 << 9),
            // D on 62 with 62.5 semitones.
            (0x4090_3E03, (62 << 9) + 256),
        ]
    );
    let c = read::clip(&clip(&s).expect("exports"));
    let pitches: Vec<u32> = c.notes.iter().map(|n| n.pitch).collect();
    assert_eq!(pitches, vec![60 << 9, 60 << 9, (62 << 9) + 256]);
    // The .mid cannot hold the D.
    assert!(matches!(smf(&s), Err(Error::Pitch { note: 2, .. })));
}

#[test]
fn a_notes_ramps_are_its_own_controllers() {
    let mut s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:4/4\nL:1/4\nQ:1/4=60\nK:C\n!p!C !<(!D E!<)! !f!F|\n",
        None,
        "",
    );
    // And a pitch ramp on F, a semitone up over its first half.
    let f = s.score.notes[3];
    s.score.note_ramps.push(crate::score::NoteRamp {
        note: 3,
        param: crate::score::NoteParam::Pitch,
        from: f.onset,
        to: f.onset.checked_add(t(1, 16)).expect("fits"),
        start: Fixed::ZERO,
        end: Fixed::ONE,
    });
    let c = read::clip(&clip(&s).expect("exports"));
    let q = c.per_quarter;
    // D's volume (#7) rises to full and is set back to full at its end.
    let volume: Vec<(u64, u32)> = c
        .per_note
        .iter()
        .filter(|p| p.2 == 62 && p.3 == 7)
        .map(|p| (p.1, p.4))
        .collect();
    assert!(volume.len() > 3);
    assert!(volume.windows(2).all(|w| w[0].1 <= w[1].1), "{volume:?}");
    assert_eq!(
        volume.last(),
        Some(&(ticks(s.score.notes[1].end(), q), u32::MAX))
    );
    // F's pitch (#3, 7.25): 65 at its onset, 66 at 1/16 on, exact, and 65 again at its end.
    let pitch: Vec<(u64, u32)> = c
        .per_note
        .iter()
        .filter(|p| p.2 == 65 && p.3 == 3)
        .map(|p| (p.1, p.4))
        .collect();
    assert_eq!(pitch.first(), Some(&(ticks(f.onset, q), 65 << 25)));
    assert!(pitch.contains(&(
        ticks(f.onset.checked_add(t(1, 16)).expect("fits"), q),
        66 << 25
    )));
    assert_eq!(pitch.last(), Some(&(ticks(f.end(), q), 65 << 25)));
    // The .mid bends instead, with its range set to 2 semitones.
    let m = read::smf(&smf(&s).expect("exports"));
    let bends: Vec<u32> = m
        .controls
        .iter()
        .filter(|c| c.2 == 0xE0)
        .map(|c| c.3)
        .collect();
    assert_eq!(bends.first(), Some(&8192));
    assert!(bends.contains(&12288), "a semitone of two: {bends:?}");
}

#[test]
fn a_long_silence_is_counted_out_in_full_clockstamps() {
    // A note of 300 whole notes on a clock of 4096 ticks a quarter: 4 915 200 ticks, past
    // the Delta Clockstamp's 2^20.
    let mut s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nC D|\n",
        None,
        "gate = 1\n",
    );
    s.score.notes[0].length = t(300, 1);
    s.score.notes[1].onset = t(1, 16384);
    let bytes = clip(&s).expect("exports");
    let w = words(&bytes);
    // A full Delta Clockstamp and a NOOP before the rest is told.
    assert!(w.windows(2).any(|p| p == [0x004F_FFFF, 0]), "{w:x?}");
    let c = read::clip(&bytes);
    assert_eq!(c.notes[0].length, ticks(t(300, 1), c.per_quarter));
}

#[test]
fn the_clip_files_regression() {
    let s = compile_with(
        "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=90\nV:1\nV:2\nK:G\n\
         [V:1] !p!G2 (3ABc !<(!d2|!f!g3 f/e/ [dd]2!<)!|\n[V:2] G,6|D,6|\n",
        Some(
            "[[voice]]\nid = \"1\"\npatch = \"sine\"\ngm = 73\npan = 0.25\n\
             [[voice]]\nid = \"2\"\npatch = \"sine\"\ngm = 42\n\
             [[lane]]\nvoices = [\"2\"]\nparam = \"gain\"\npoints = [{ at = \"1\", value = 0.0 }, { at = \"end\", value = -6.0 }]\n",
        ),
        "",
    );
    let text: String = words(&clip(&s).expect("exports"))
        .chunks(1)
        .map(|w| format!("{:08X}\n", w[0]))
        .collect();
    insta::assert_snapshot!(text);
    same_content(&s);
}
