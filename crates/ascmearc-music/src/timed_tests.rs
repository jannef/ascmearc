//! The timed score against design §10.1 and §15.4: sample-exact placement by `O_k + at` (a lead,
//! the first pass, and the third; tempo changes, tuplets, a fermata, and §7.3's ramp), a
//! note's length as a difference of the one column, rates that agree, the size's one home,
//! the patches' levels, the gains' bound, damaged bytes refused, and design §7.3's bound: a
//! piece at every limit timed, one past each refused.

use crate::Quality;
use ascmearc_score::time::{Segment, TempoMap};

use super::*;
use crate::packed::{Channel, GAIN, Looped, Note, PackedPiece, PlaybackLimits};
use crate::render::render;
use crate::test_support::{
    EVERY, ONE, THREE, clean, left, on, packed, packed_on, packed_with, patches, score,
};

/// The pickup's fixture: a quarter at 60 a minute is a second; `G` is the lead, the loop is
/// from bar 1 (1 s in) with half a second of rest, so a pass is 4.5 s.
const LEAD: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nG|C D|E F|\n";

fn lead_perf() -> String {
    format!("{ONE}[loop]\nfrom = \"1\"\nrest = \"1/2\"\n")
}

/// The index of the first sample after `from` that is not zero.
fn first_sound(left: &[f32], from: usize) -> usize {
    from + left[from..]
        .iter()
        .position(|&x| x != 0.0)
        .expect("a sound")
}

#[test]
fn notes_play_on_their_pass_origin_and_their_at() {
    let packed = packed(LEAD, &lead_perf());
    for rate in [44_100, 48_000, 96_000, 384_000, 768_000] {
        let r = i64::from(rate);
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        // By hand: the lead is a second, the pass 4.5 s; `at` is seconds from bar 1.
        let o = timed.origins();
        assert_eq!((o.origin, o.q, o.r), (rate as u64, 9 * rate as u64 / 2, 0));
        let ats: Vec<i64> = (0..timed.notes()).map(|k| timed.at(k)).collect();
        assert_eq!(ats, vec![-r, 0, r, 2 * r, 3 * r], "{rate}");
        assert_eq!(timed.body(), 1);
        // A note's length is `at(end) − at(onset)`: 23/25 of a second.
        assert_eq!(timed.note(1).length, 23 * rate as u64 / 25);
        if rate > 96_000 {
            continue;
        }
        let pass = 9 * r / 2;
        let frames = (r + 3 * pass) as u64;
        let out = render(&packed, (rate, Quality::Auto), &[4096], frames).expect("it renders");
        clean(&out);
        let left = left(&out);
        // The lead's note, then each note of passes 0, 1, and 2: silent up to its sample, and
        // sounding on the next (a note's first sample is zero).
        let mut expected = vec![0];
        for k in 0..3 {
            for at in &ats[1..] {
                expected.push((r + k * pass + at) as usize);
            }
        }
        for begin in expected {
            let from = begin.saturating_sub(100);
            assert_eq!(first_sound(&left, from), begin + 1, "{rate}: {begin}");
        }
    }
}

/// `S(t)` of `t` (in `1/D`) on `tempo`, walked from the segments with nothing of the crate's,
/// and rounded half up at `rate`: the second implementation.
fn sample_by_hand(tempo: &TempoMap, t: u64, from: u64, rate: u32) -> i64 {
    let n = |t: u64| -> i128 {
        let mut sum = 0_i128;
        for (k, s) in tempo.segments().iter().enumerate() {
            let next = tempo
                .segments()
                .get(k + 1)
                .map_or(tempo.end(), |n| n.from());
            if s.from() >= t {
                break;
            }
            sum += i128::from(next.min(t) - s.from()) * i128::from(s.period());
        }
        sum
    };
    let num = n(t) - n(from);
    let den = i128::from(tempo.grid()) * i128::from(tempo.base());
    let twice = 2 * num * i128::from(rate) + den;
    twice.div_euclid(2 * den) as i64
}

#[test]
fn tempo_changes_tuplets_and_a_fermata_place_every_note_as_by_hand() {
    let abc = "%abc-2.1\nX:1\nT:t\nM:3/4\nL:1/8\nQ:1/4=90\nK:C\n\
               (3CDE F2 !fermata!G2|[Q:3/8=50] (3ABc d2 e2|(5cdecd z4|\n";
    let perf = "[[voice]]\nid = \"1\"\n";
    let s = score(abc, perf);
    let packed = packed_on(abc, perf, "short");
    for rate in EVERY {
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        for (k, note) in s.notes.iter().enumerate() {
            let onset = s.tempo.ticks(note.onset).expect("on the grid");
            let end = s.tempo.ticks(note.end()).expect("on the grid");
            let at = sample_by_hand(&s.tempo, onset, 0, rate);
            let length = (sample_by_hand(&s.tempo, end, 0, rate) - at).max(1) as u64;
            assert_eq!(timed.at(k as u32), at, "{rate}: note {k}");
            assert_eq!(timed.note(k as u32).length, length, "{rate}: note {k}");
        }
        if THREE.contains(&rate) {
            let out =
                render(&packed, (rate, Quality::Auto), &[777], u64::MAX >> 40).expect("it renders");
            clean(&out);
            let left = left(&out);
            for k in 0..timed.notes() {
                let begin = timed.at(k) as usize;
                assert_eq!(first_sound(&left, begin.saturating_sub(10)), begin + 1);
            }
        }
    }
}

#[test]
fn the_ritardando_of_the_worked_example_ends_on_its_sample() {
    // Design §7.3: 136 bars of 6/8 at 3/8 = 60, slowing to 52 over bars 125 to the end.
    let mut abc = String::from("%abc-2.1\nX:1\nT:t\nM:6/8\nL:1/8\nQ:3/8=60\nK:C\n");
    for _ in 0..136 {
        abc.push_str("C6|");
    }
    abc.push('\n');
    let perf =
        format!("{ONE}[[tempo.ramp]]\nfrom = \"125\"\nto = \"end\"\nbpm = 52\nstep = \"1/8\"\n");
    let packed = packed(&abc, &perf);
    for (rate, last) in [
        (44_100, 12_077_746),
        (48_000, 13_145_846),
        (96_000, 26_291_692),
        (384_000, 105_166_769),
        (768_000, 210_333_538),
    ] {
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        let k = timed.notes() - 1;
        // The last note's end is the piece's: its `at` and its length.
        let n = timed.note(k);
        let gated = n.at + n.length as i64;
        // Its written end is the piece's end; the gate cut 2/25 of a dotted half off it.
        let tempo = score(&abc, &perf).tempo;
        let whole = sample_by_hand(&tempo, tempo.end(), 0, rate);
        assert_eq!(whole, last, "{rate}");
        assert!(gated < last && gated > last - i64::from(rate), "{rate}");
    }
}

#[test]
fn rates_agree_on_every_second() {
    let packed = packed(LEAD, &lead_perf());
    let s = score(LEAD, &lead_perf());
    let from = s.tempo.ticks(s.looped.expect("a loop").from).expect("fits");
    for rate in EVERY {
        let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
        for (k, note) in s.notes.iter().enumerate() {
            let onset = s.tempo.ticks(note.onset).expect("fits");
            let exact = s.tempo.seconds(onset).expect("fits");
            let start = s.tempo.seconds(from).expect("fits");
            // |at / rate − (S(t) − S(from))| ≤ half a sample.
            let at = i128::from(timed.at(k as u32));
            let diff = 2 * (at * exact.den() - (exact.num() - start.num()) * i128::from(rate));
            assert!(diff.abs() <= exact.den(), "{rate}: note {k}");
        }
    }
}

#[test]
fn the_size_has_one_home_and_is_the_same_at_every_rate() {
    let ramp = "%abc-2.1\nX:1\nT:t\nM:6/8\nL:1/8\nQ:3/8=60\nK:C\nC6|C6|C3 D3|E6|\n";
    let perf = format!(
        "{ONE}pan = 0.25\n[[tempo.ramp]]\nfrom = \"2\"\nto = \"end\"\nbpm = 52\nstep = \"1/8\"\n\
         [[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [{{ at = \"1\", value = 0.0 }}, \
         {{ at = \"end\", value = -12.0 }}]\n[loop]\nfrom = \"1\"\nrest = 1\n"
    );
    for (abc, perf) in [(LEAD, lead_perf()), (ramp, perf)] {
        let packed = packed(abc, &perf);
        let size = timed_size(&packed).expect("a size");
        for rate in EVERY {
            let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
            assert_eq!(timed.bytes().len(), size, "{rate}");
        }
    }
    // The lane crosses the ramp's 18 steps: a record a step, and one before them.
    let packed = packed(
        ramp,
        &format!(
            "{ONE}[[tempo.ramp]]\nfrom = \"2\"\nto = \"end\"\nbpm = 52\nstep = \"1/8\"\n\
         [[lane]]\nvoices = \"all\"\nparam = \"gain\"\npoints = [{{ at = \"1\", value = 0.0 }}, \
         {{ at = \"end\", value = -12.0 }}]\n"
        ),
    );
    let timed = TimedScore::build(&packed, 48_000, Quality::Auto).expect("it times");
    let gain = timed.channel(0).gain;
    assert_eq!(gain.len(), 19);
    // Each cut's value is the line's against the position, exactly: where the ramp begins,
    // after one bar of four, a quarter of the way down.
    let cut = timed.curve(gain.start).end;
    assert_eq!(cut, -3.0);
    assert_eq!(timed.curve(gain.end - 1).end, -12.0);
}

#[test]
fn a_patch_level_is_measured_at_one_rate_and_reaches_the_reference() {
    let packed = packed(LEAD, &lead_perf());
    let levels: Vec<Vec<f64>> = THREE
        .iter()
        .chain(&[8_000, 768_000])
        .map(|&rate| {
            TimedScore::build(&packed, rate, Quality::Auto)
                .expect("it times")
                .levels()
                .collect()
        })
        .collect();
    assert!(levels.iter().all(|l| *l == levels[0]));
    // A sine at full scale reads −3.01 LKFS as one channel; centred it is √½ in each ear, which
    // reads 3 dB less: so about −23 + 6 dB. The measure is the synth's (its `level_tests.rs`);
    // this is a sanity check.
    let level = levels[0][0];
    assert!((level - (-23.0 + 6.0)).abs() < 1.5, "{level}");
}

#[test]
fn a_gain_past_its_bound_is_refused_at_load() {
    let packed = packed(LEAD, &lead_perf());
    let piece = PackedPiece::read(&packed).expect("it reads");
    let with = |gain: i64| {
        let mut p = piece.clone();
        p.notes[2].gain = gain as i32;
        PackedPiece::read(&p.write())
    };
    assert!(with(GAIN.0).is_ok());
    assert!(with(GAIN.1).is_ok());
    let low = with(GAIN.0 - 1).expect_err("refused");
    assert!(low.to_string().contains("note 2: its gain"), "{low}");
    // Far below −6000 dB, where a product of gains could be subnormal.
    assert!(with(-6001 * 65536).is_err());
    assert!(with(GAIN.1 + 1).is_err());
    // A lane's value and a note ramp's too.
    let mut p = piece.clone();
    p.lanes.push(crate::packed::Ramp {
        owner: 0,
        param: crate::packed::RampParam::Gain,
        from: 0,
        to: 1,
        start: 0,
        end: (GAIN.0 - 1) as i32,
    });
    assert!(PackedPiece::read(&p.write()).is_err());
}

#[test]
fn a_ramp_of_what_its_record_cannot_hold_is_refused() {
    use crate::packed::{Ramp, RampParam};
    let packed = packed(LEAD, &lead_perf());
    let piece = PackedPiece::read(&packed).expect("it reads");
    let line = |param| Ramp {
        owner: 0,
        param,
        from: piece.notes[0].onset,
        to: piece.notes[0].end,
        start: 0,
        end: 0,
    };
    // A note's pitch and a channel's pan read back as they were written.
    let mut fine = piece.clone();
    fine.ramps = vec![line(RampParam::Pitch)];
    fine.lanes = vec![line(RampParam::Gain), line(RampParam::Pan)];
    let read = PackedPiece::read(&fine.write()).expect("it reads");
    assert_eq!((read.ramps, read.lanes), (fine.ramps, fine.lanes));
    // A note ramp of the pan, a lane of the pitch: neither record holds it.
    let mut panned = piece.clone();
    panned.ramps = vec![line(RampParam::Pan)];
    assert!(matches!(
        PackedPiece::read(&panned.write()),
        Err(crate::Error::Damaged(_))
    ));
    let mut pitched = piece.clone();
    pitched.lanes = vec![line(RampParam::Pitch)];
    assert!(PackedPiece::read(&pitched.write()).is_err());
    // One encoding in both records: the packed byte is the timed record's, and the
    // player's param of it.
    use ascmearc_synth::player::Param;
    for (param, byte, player) in [
        (RampParam::Gain, 0, Param::Gain),
        (RampParam::Pitch, 1, Param::Pitch),
        (RampParam::Pan, 2, Param::Pan),
        (RampParam::Vowel, 3, Param::Vowel),
        (RampParam::Consonant, 4, Param::Consonant),
    ] {
        assert_eq!(param.byte(), byte);
        assert_eq!(RampParam::of_byte(byte), Some(param));
        assert_eq!(param.player(), Some(player));
    }
    assert_eq!(RampParam::of_byte(13), None);
}

#[test]
fn what_pack_writes_and_its_reader_refuses_is_an_invalid_value() {
    use crate::packed::{PlaybackLimits, pack};
    use crate::{Error, Refusal};
    let score = score(LEAD, &lead_perf());
    let limits = PlaybackLimits {
        budget: 0,
        ..PlaybackLimits::DEFAULT
    };
    let refused = pack(&score, &on(&score, "sine"), &patches(), &limits);
    assert!(
        matches!(refused, Err(Refusal::Pack(Error::Invalid(_)))),
        "{refused:?}"
    );
}

#[test]
fn damaged_bytes_are_refused_and_never_read_outside() {
    let packed = packed(LEAD, &lead_perf());
    for cut in [0, 1, 10, packed.len() / 2, packed.len() - 1] {
        assert!(PackedPiece::read(&packed[..cut]).is_err(), "{cut}");
    }
    let mut longer = packed.clone();
    longer.push(0);
    assert!(PackedPiece::read(&longer).is_err());
    let timed = TimedScore::build(&packed, 48_000, Quality::Auto).expect("it times");
    let bytes = timed.bytes().to_vec();
    for cut in [0, HEADER - 1, HEADER, bytes.len() - 1] {
        assert!(TimedScore::new(&bytes[..cut]).is_err(), "{cut}");
    }
    // A note's ramp range past its table.
    let mut bad = bytes.clone();
    let at = HEADER + 48;
    bad[at..at + 4].copy_from_slice(&1000_u32.to_le_bytes());
    assert!(TimedScore::new(&bad[..]).is_err());
    // A record asked for past its table is nothing.
    let timed = TimedScore::new(&bytes[..]).expect("it reads");
    assert_eq!(timed.ramp(1_000_000).end, 0.0);
    assert_eq!(timed.curve(u32::MAX).start, 0.0);
}

/// `voices` planning voices, as a cost.
fn planning(voices: u32) -> u64 {
    u64::from(voices) * u64::from(ascmearc_synth::cost::UNIT)
}

#[test]
fn the_choice_of_rate_is_the_designs_table() {
    // Design §11.5, with the starting numbers.
    let m = PlaybackLimits::DEFAULT;
    let cases = [
        (48_000, 40, (48_000, 1)),
        (48_000, 62, (48_000, 1)),
        (48_000, 128, (48_000, 1)),
        (96_000, 62, (96_000, 1)),
        (96_000, 128, (48_000, 2)),
        (176_400, 62, (176_400, 1)),
        (176_400, 128, (88_200, 2)),
        (192_000, 62, (192_000, 1)),
        (192_000, 128, (64_000, 3)),
        (352_800, 40, (176_400, 2)),
        (352_800, 128, (88_200, 4)),
        (384_000, 62, (192_000, 2)),
        (384_000, 128, (76_800, 5)),
        (705_600, 40, (235_200, 3)),
        (705_600, 62, (176_400, 4)),
        (705_600, 128, (88_200, 8)),
        (768_000, 40, (256_000, 3)),
        (768_000, 62, (192_000, 4)),
        (768_000, 128, (76_800, 10)),
    ];
    for (rate, peak, expected) in cases {
        assert_eq!(
            choose(rate, planning(peak), m.budget, m.least_rate),
            Some(expected),
            "{rate} {peak}"
        );
    }
    // A rate with no divisor that fits: 96 001 is prime, and 128 voices at it pass the budget.
    assert_eq!(choose(96_001, planning(128), m.budget, m.least_rate), None);
    // The budget counts cost: a piece of plain sines (0.42 of a planning voice each) at 96 001
    // Hz needs more than 40 000 planning voice-samples a second for one voice.
    let music = PlaybackLimits {
        budget: 20_000,
        ..PlaybackLimits::DEFAULT
    };
    let packed = packed_with(LEAD, &lead_perf(), &music);
    assert!(TimedScore::build(&packed, 96_001, Quality::Auto).is_err());
}

#[test]
fn what_the_fuzzer_found_is_refused() {
    // A tempo segment that starts before the one ahead of it: its order is checked before its
    // seconds are summed. The first byte picks the rate (`fuzz/fuzz_targets/timed.rs`).
    let bytes = include_bytes!("../regressions/segments-out-of-order.bin");
    let packed = &bytes[1..];
    assert!(PackedPiece::read(packed).is_err());
    assert!(TimedScore::build(packed, 48_000, Quality::Auto).is_err());
    // A consonant whose dip is at 0 Hz played what is no number.
    let bytes = include_bytes!("../regressions/dip-at-nothing.bin");
    assert!(PackedPiece::read(&bytes[1..]).is_err());
}

#[test]
fn a_piece_at_every_limit_times_and_one_past_each_is_refused() {
    // Design §15.4's bound, through this crate's own reader and clock: the score crate's
    // piece at every limit (`the_limits_and_one_past_each`): `D` = 2^32, `B` = 2^48,
    // 2^31 − 2^29 whole notes at 2^-14 s, one at 2^15 − 2^-48 s, and 2^-48 s of rest, so a
    // pass is 2^17 s exactly. One note holds it all.
    let a = (1_u64 << 31) - (1 << 29);
    let at_limits = || PackedPiece {
        limits: PlaybackLimits::DEFAULT,
        peak: 1,
        costs: [u64::from(ascmearc_synth::cost(&patches()[0])); crate::packed::TIERS],
        tempo: TempoMap::from_parts(
            1 << 32,
            1 << 48,
            vec![
                Segment::new(0, 1 << 34),
                Segment::new(a << 32, i64::MAX as u64),
            ],
            (a + 1) << 32,
        ),
        looped: Some(Looped {
            to: None,
            from: 0,
            rest: (1, 1 << 48),
        }),
        channels: vec![Channel {
            by: crate::packed::By::Patch(0),
            pan: 0,
            players: 1,
        }],
        notes: vec![Note {
            onset: 0,
            end: (a + 1) << 32,
            channel: 0,
            pitch: 69 << 16,
            gain: 0,
            seed: 0,
            by: 0,
        }],
        played: 1,
        ramps: Vec::new(),
        lanes: Vec::new(),
        phones: Vec::new(),
        patches: patches()[..1].to_vec(),
        networks: Default::default(),
    };
    let packed = at_limits().write();
    assert_eq!(PackedPiece::read(&packed).as_ref(), Ok(&at_limits()));
    for rate in [8_000, 48_000, 768_000] {
        let timed =
            TimedScore::build(&packed, rate, Quality::Auto).expect("a piece at every limit times");
        let r = u64::from(timed.rate());
        // S(end) = 2^17 − 2^-48 s, which rounds up to 2^17 s of samples; the pass is 2^17 s.
        assert_eq!(timed.note(0).length, r << 17, "{rate}");
        let o = timed.origins();
        assert_eq!((o.origin, o.q, o.r), (0, r << 17, 0), "{rate}");
        assert_eq!(r * u64::from(timed.rate_divisor()), u64::from(rate));
    }
    // One past each.
    let refused = |change: &dyn Fn(&mut PackedPiece)| {
        let mut p = at_limits();
        change(&mut p);
        PackedPiece::read(&p.write()).is_err()
    };
    assert!(refused(&|p| p.looped = Some(Looped {
        to: None,
        from: 0,
        rest: (1, 1 << 47)
    })));
    assert!(refused(
        &|p| p.tempo = tempo_with(&p.tempo, |t| t.0 = (1 << 32) + 1)
    ));
    assert!(refused(
        &|p| p.tempo = tempo_with(&p.tempo, |t| t.1 = (1 << 48) + 1)
    ));
    let period = |k: usize, period: u64| {
        move |p: &mut PackedPiece| {
            p.tempo = tempo_with(&p.tempo, |t| t.2[k] = Segment::new(t.2[k].from(), period));
        }
    };
    assert!(refused(&period(0, (1 << 34) - 1)));
    assert!(refused(&period(1, (1 << 63) + 1)));
}

#[test]
fn a_pieces_length_is_known_before_it_is_timed() {
    for (perf, length) in [(lead_perf(), (1000, 4500)), (ONE.to_owned(), (5000, 0))] {
        let packed = packed(LEAD, &perf);
        let piece = PackedPiece::read(&packed).expect("it reads");
        assert_eq!(piece.length().expect("a length"), length);
    }
}

/// `t` with its numbers (`D`, `B`, the segments, the end) changed by `change`, as a packed
/// piece could hold them.
fn tempo_with(t: &TempoMap, change: impl FnOnce(&mut (u64, u64, Vec<Segment>, u64))) -> TempoMap {
    let mut parts = (t.grid(), t.base(), t.segments().to_vec(), t.end());
    change(&mut parts);
    let (grid, base, segments, end) = parts;
    TempoMap::from_parts(grid, base, segments, end)
}

/// A piece of `notes` notes of 50 ms one after another (every fourth with a gain ramp) and a
/// gain lane of `lanes` segments across it: the size the build's steps are measured at.
fn large(notes: u64, lanes: u64) -> Vec<u8> {
    let abc = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=120\nK:C\nC E|G c|\n";
    let mut p = PackedPiece::read(&packed(abc, ONE)).expect("it reads");
    let first = p.notes[0];
    let period = u128::from(p.tempo.segments()[0].period());
    // 50 ms in ticks: a tick is `period / (B × D)` seconds.
    let step =
        (u128::from(p.tempo.base()) * u128::from(p.tempo.grid()) / 20 / period).max(1) as u64;
    p.tempo = tempo_with(&p.tempo, |t| {
        t.2.truncate(1);
        t.3 = notes * step;
    });
    p.looped = None;
    p.notes = (0..notes)
        .map(|k| Note {
            onset: k * step,
            end: (k + 1) * step,
            ..first
        })
        .collect();
    p.played = p.notes.len();
    p.ramps = (0..notes)
        .step_by(4)
        .map(|k| crate::packed::Ramp {
            owner: k as u32,
            param: crate::packed::RampParam::Gain,
            from: k * step,
            to: (k + 1) * step,
            start: 0,
            end: -6 * 65536,
        })
        .collect();
    let span = p.tempo.end() / lanes;
    p.lanes = (0..lanes)
        .map(|k| crate::packed::Ramp {
            owner: 0,
            param: crate::packed::RampParam::Gain,
            from: k * span,
            to: (k + 1) * span,
            start: 0,
            end: -3 * 65536,
        })
        .collect();
    let bytes = p.write();
    PackedPiece::read(&bytes).expect("the large piece reads");
    bytes
}

/// Design §11.1: the build is many bounded steps, not a few long ones; what they make is the
/// whole build's, and the full check passes it.
#[test]
fn a_large_piece_is_built_in_many_small_steps() {
    let notes = 40_000;
    let packed = large(notes, 9_000);
    let mut build = TimedBuilder::new(&packed[..], 48_000, Quality::Auto).expect("a rate it takes");
    let mut steps = 0;
    let timed = loop {
        steps += 1;
        match build.step() {
            Progress::More => {}
            Progress::Done(timed) => break timed,
            Progress::Failed(e) => panic!("{e}"),
        }
    };
    // Read, checked, the notes written, and the peak swept: each a step per STEP records.
    assert!(steps >= 4 * notes as usize / STEP, "{steps} steps");
    assert_eq!(u64::from(timed.notes()), notes);
    assert_eq!(timed.bytes().len(), timed_size(&packed).expect("its size"));
    assert_eq!(
        TimedScore::build(&packed, 48_000, Quality::Auto)
            .expect("it times")
            .bytes(),
        timed.bytes()
    );
    assert!(TimedScore::new(timed.bytes()).is_ok());
}

/// The longest step of a build of a piece at the notes' limit (`--release`, by hand:
/// `cargo test -p ascmearc-music --release -- --ignored --nocapture the_longest_step`).
#[test]
#[ignore = "a measurement: run by hand with --release"]
fn the_longest_step_of_a_build_at_the_notes_limit() {
    use std::time::{Duration, Instant};
    let packed: alloc::sync::Arc<[u8]> = large(crate::packed::NOTES as u64, 100_000).into();
    for rate in [48_000, 768_000] {
        let begun = Instant::now();
        let mut build = TimedBuilder::new(alloc::sync::Arc::clone(&packed), rate, Quality::Auto)
            .expect("a rate");
        let mut longest = begun.elapsed();
        let (mut steps, mut total) = (0, Duration::ZERO);
        loop {
            let started = Instant::now();
            let progress = build.step();
            let took = started.elapsed();
            longest = longest.max(took);
            total += took;
            steps += 1;
            match progress {
                Progress::More => {}
                Progress::Done(_) => break,
                Progress::Failed(e) => panic!("{e}"),
            }
        }
        println!("{rate} Hz: {steps} steps, {total:?} in all, the longest {longest:?}");
    }
}

/// `pack` reads only a score's events: one made in code, with no ABC and no compile report,
/// packs, times, and plays its notes. Two notes of a second each, a second apart.
#[test]
fn a_score_made_in_code_packs_and_plays() {
    use ascmearc_score::fixed::Fixed;
    use ascmearc_score::score::{Channel as ScoreChannel, Note as ScoreNote, Score};
    use ascmearc_score::time::Time;
    let half = Time::new(1, 2).expect("a time");
    let notes = (0..2_u32)
        .map(|k| {
            let onset = Time::new(i64::from(k), 2).expect("a time");
            ScoreNote::new(
                k,
                0,
                onset,
                half,
                Fixed::int(69).expect("fits"),
                Fixed::ZERO,
            )
        })
        .collect();
    // Two seconds a whole note: each half note a second.
    let tempo = TempoMap::from_parts(2, 1, vec![Segment::new(0, 2)], 2);
    let mut score = Score::new(tempo, Time::WHOLE);
    score.channels.push(ScoreChannel::new("1"));
    score.notes = notes;
    let packed = crate::pack(
        &score,
        &on(&score, "sine"),
        &patches(),
        &PlaybackLimits::DEFAULT,
    )
    .expect("it packs");
    let rate = 48_000;
    let timed = TimedScore::build(&packed, rate, Quality::Auto).expect("it times");
    let ats: Vec<i64> = (0..timed.notes()).map(|k| timed.at(k)).collect();
    assert_eq!(ats, vec![0, i64::from(rate)]);
    let out =
        render(&packed, (rate, Quality::Auto), &[4096], 2 * u64::from(rate)).expect("it renders");
    clean(&out);
    assert!(left(&out).iter().any(|x| x.abs() > 0.01), "it sounds");
}

#[test]
fn a_request_is_read_back() {
    let read = |packed: &[u8], sung: Option<&[u8]>, shares: &[Vec<u8>]| {
        let bytes = request(Quality::Tier(2), packed, sung, shares);
        let read = requested(&bytes).expect("it reads");
        assert_eq!(read.quality, Quality::Tier(2));
        assert_eq!((read.packed, read.sung), (packed, sung));
        assert_eq!(read.shares, shares);
        let whole = bytes.len() - sung.map_or(0, <[u8]>::len);
        assert!((0..whole).all(|cut| requested(&bytes[..cut]).is_err()));
        read.parts()
    };
    assert_eq!(read(b"piece", None, &[]), 0);
    assert_eq!(read(b"piece", Some(b"sung"), &[]), 0);
    assert_eq!(read(b"", Some(b"sung"), &[vec![1, 0], vec![2]]), 3);
    assert!(requested(&[9, 0, 0, 0, 0]).is_err());
}
