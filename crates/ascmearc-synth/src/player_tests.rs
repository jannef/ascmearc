//! The player against docs/design/music.md §9.3 and §15.4: a note is what was asked (its
//! pitch at every key, its length to the sample, its ramps' levels, zero at both ends); any cut
//! into blocks gives the same bits; every pass computes the same numbers; the sum's order; the
//! pan; the stealing rule; and every sample finite and never subnormal.

use core::fmt::Write;

use super::*;
use crate::note::NoteVoice;
use crate::patch_tests::sine;
use crate::sound::{Breath, Curve, Formant, Layer, Move, Unison, Vibrato, Wave};
use crate::stats::{Stats, hash};
use crate::test_support::places;

/// A note ramp or a curve segment, as a test writes one.
fn ramp(param: Param, from: i64, to: i64, start: f64, end: f64) -> Ramp {
    Ramp {
        from,
        to,
        start,
        end,
        param,
    }
}

/// The tables as plain lists.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    pub(crate) ramps: Vec<Ramp>,
    pub(crate) curves: Vec<Ramp>,
}

impl Tables for Lists {
    fn ramp(&self, index: u32) -> Ramp {
        self.ramps[index as usize]
    }

    fn curve(&self, index: u32) -> Ramp {
        self.curves[index as usize]
    }
}

/// A player of these patches, each at level 0, with `voices` voices.
fn player(patches: &[Sound], voices: usize, rate: u32) -> Player {
    let setup = Setup {
        patches: (patches.iter())
            .map(|sound| Patch {
                sound: sound.clone(),
                level: 0.0,
            })
            .collect(),
        voices,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: crate::section::Players::DEFAULT,
    };
    Player::new(&setup, rate).expect("the setup is accepted")
}

/// A note of patch 0 at `pitch`, `length` samples long, with nothing else.
fn note(pitch: f64, length: u64) -> Start {
    Start {
        patch: 0,
        seed: 1,
        length,
        pitch,
        gain_db: 0.0,
        age: 0,
        ramps: 0..0,
        gain: 0..0,
        pan: 0..0,
        origin: 0,
        players: 1,
        section: 0,
    }
}

/// Plays `notes` (each on its sample, in that order) for `frames` frames, in blocks whose
/// sizes are taken from `blocks` in turn. Two channels, interleaved; every sample checked.
fn play(
    player: &mut Player,
    tables: &Lists,
    notes: &[(u64, Start)],
    frames: usize,
    blocks: &[usize],
) -> Vec<f32> {
    let mut out = vec![0.0_f32; 2 * frames];
    let mut done = 0;
    let mut next = 0;
    let mut sizes = blocks.iter().cycle();
    while done < frames {
        let size = (*sizes.next().expect("a size")).min(frames - done);
        let end = player.position() + size as u64;
        while next < notes.len() && notes[next].0 < end {
            let (sample, start) = &notes[next];
            let offset = sample.checked_sub(player.position()).expect("in order");
            player.start(start, u32::try_from(offset).expect("an offset"));
            next += 1;
        }
        player.render(tables, &mut out[2 * done..2 * (done + size)]);
        done += size;
    }
    clean(&out);
    out
}

/// Every sample finite, and zero or above 10⁻²⁰: never subnormal.
fn clean(samples: &[f32]) {
    for (index, &sample) in samples.iter().enumerate() {
        assert!(
            sample == 0.0 || (sample.is_normal() && sample.abs() >= 1e-20),
            "sample {index} is {sample:e}"
        );
    }
}

fn left(out: &[f32]) -> Vec<f64> {
    out.iter().step_by(2).map(|&x| f64::from(x)).collect()
}

fn right(out: &[f32]) -> Vec<f64> {
    out.iter()
        .skip(1)
        .step_by(2)
        .map(|&x| f64::from(x))
        .collect()
}

/// The frequency of a steady wave: its upward zero crossings, placed between samples by a
/// straight line, first to last.
fn frequency(samples: &[f64], rate: f64) -> f64 {
    let crossings: Vec<f64> = (1..samples.len())
        .filter(|&i| samples[i - 1] < 0.0 && samples[i] >= 0.0)
        .map(|i| (i - 1) as f64 + samples[i - 1] / (samples[i - 1] - samples[i]))
        .collect();
    let (first, last) = (crossings[0], crossings[crossings.len() - 1]);
    (crossings.len() - 1) as f64 * rate / (last - first)
}

/// The level around sample `at`, in dB against `reference`: the RMS of one period each side.
fn level(samples: &[f64], at: usize, period: usize, reference: f64) -> f64 {
    let window = &samples[at - period..at + period];
    let rms = (window.iter().map(|x| x * x).sum::<f64>() / window.len() as f64).sqrt();
    20.0 * (rms / reference).log10()
}

const RATES: [u32; 11] = [
    8000, 11025, 22050, 44100, 48000, 88200, 96000, 176_400, 192_000, 384_000, 768_000,
];

#[test]
fn every_key_sounds_at_its_pitch() {
    let rate = 48000;
    let mut player = player(&[sine()], 4, rate);
    let tables = Lists::default();
    for key in 0..=127 {
        player.reset();
        let out = play(
            &mut player,
            &tables,
            &[(0, note(f64::from(key), 48000))],
            48000,
            &[4096],
        );
        let heard = frequency(&left(&out)[4800..43200], f64::from(rate));
        let asked = 440.0 * 2.0_f64.powf((f64::from(key) - 69.0) / 12.0);
        let cents = 1200.0 * (heard / asked).log2();
        assert!(cents.abs() < 1.0, "key {key}: {heard} Hz for {asked}");
    }
    // And between keys, and at the other rates.
    for rate in [8000_u32, 44100, 96000, 768_000] {
        let mut other = self::player(&[sine()], 4, rate);
        let count = rate as usize / 2;
        let out = play(
            &mut other,
            &tables,
            &[(0, note(57.5, count as u64))],
            count,
            &[512],
        );
        let heard = frequency(&left(&out)[count / 10..count * 9 / 10], f64::from(rate));
        let cents = 1200.0 * (heard / (220.0 * 2.0_f64.powf(0.5 / 12.0))).log2();
        assert!(cents.abs() < 1.0, "{rate} Hz: {heard}");
    }
}

#[test]
fn a_note_sounds_for_its_length_and_its_tail_and_starts_and_ends_on_zero() {
    for rate in RATES {
        let mut player = player(&[sine()], 4, rate);
        let tables = Lists::default();
        let (begin, length) = (37_u64, u64::from(rate) / 10);
        let tail = crate::note::tail_samples(&sine(), f64::from(rate));
        let frames = (begin + length + tail + 100) as usize;
        let out = play(
            &mut player,
            &tables,
            &[(begin, note(69.0, length))],
            frames,
            &[1],
        );
        let left = left(&out);
        let last = (begin + length + tail - 1) as usize;
        assert!(left[..=begin as usize].iter().all(|&x| x == 0.0), "{rate}");
        assert_ne!(left[begin as usize + 1], 0.0, "{rate}");
        assert_eq!(left[last], 0.0, "{rate}");
        assert!(left[last - 1] != 0.0 || left[last - 2] != 0.0, "{rate}");
        assert!(left[last..].iter().all(|&x| x == 0.0), "{rate}");
        assert_eq!(player.sounding(), 0);
        // Freed on the very sample its life ends.
        let mut again = self::player(&[sine()], 4, rate);
        let notes = [(begin, note(69.0, length))];
        play(&mut again, &tables, &notes, last, &[1]);
        assert_eq!(again.sounding(), 1);
        play(&mut again, &tables, &[], 1, &[1]);
        assert_eq!(again.sounding(), 0);
    }
}

#[test]
fn a_four_minute_note_of_a_short_patch_plays() {
    // The patch's own hold is 0.1 s, and a sound may hold no more than 4 s.
    let rate = 8000;
    let mut player = player(&[sine()], 1, rate);
    let length = 240 * u64::from(rate);
    let frames = length as usize + 2000;
    let out = play(
        &mut player,
        &Lists::default(),
        &[(0, note(45.0, length))],
        frames,
        &[4096],
    );
    let left = left(&out);
    let end = length as usize;
    // Twenty periods of 110 Hz.
    let early = level(&left, 8000, 727, 1.0);
    let late = level(&left, end - 1000, 727, 1.0);
    assert!((early - late).abs() < 0.01, "{early} and {late}");
    assert!(left[end + 1000..].iter().all(|&x| x == 0.0));
}

/// `Player::note` is the indexed path's note with no ramps, one player, the patch's own seed,
/// and its pass beginning on its first sample: the same samples, to the bit, here for a noisy
/// patch (where the seed shows) and a sine, started inside a block, at a level and a gain.
#[test]
fn a_plain_note_is_the_indexed_note_to_the_bit() {
    let mut noisy = sine();
    noisy.id = "noisy".to_owned();
    noisy.layers.push(Layer {
        level: -12.0,
        ..Layer::new(Wave::White)
    });
    let rate = 44100;
    let frames = 30_000;
    // Something rendered first, so the note does not begin on the player's sample 0.
    let lead = |player: &mut Player| player.render(&NoTables, &mut [0.0_f32; 2 * 100]);
    for (patch, key, seconds, gain_db, offset) in [
        (0_u16, 60.0, 0.25, 0.0, 0_u32),
        (1, 67.5, 0.1, -9.0, 37),
        (1, 40.0, 1e-9, 3.0, 255),
    ] {
        let mut plain = player(&[sine(), noisy.clone()], 4, rate);
        lead(&mut plain);
        plain.note(patch, key, seconds, gain_db, offset);
        let mut plain_out = vec![0.0_f32; 2 * frames];
        plain.render(&NoTables, &mut plain_out);

        let mut indexed = player(&[sine(), noisy.clone()], 4, rate);
        lead(&mut indexed);
        let id = if patch == 0 {
            sine().id
        } else {
            noisy.id.clone()
        };
        let start = Start {
            patch,
            seed: crate::slot::seed(&id, 0),
            length: (libm::round(seconds * f64::from(rate)) as u64).max(1),
            pitch: key,
            gain_db,
            age: 0,
            ramps: 0..0,
            gain: 0..0,
            pan: 0..0,
            origin: 0,
            players: 1,
            section: 0,
        };
        assert_eq!(indexed.note_start(patch, key, seconds, gain_db), start);
        indexed.start(&start, offset);
        let mut indexed_out = vec![0.0_f32; 2 * frames];
        indexed.render(&Lists::default(), &mut indexed_out);

        clean(&plain_out);
        assert!(plain_out.iter().any(|&x| x != 0.0), "the note sounds");
        assert_eq!(
            hash(&plain_out),
            hash(&indexed_out),
            "patch {patch} at {key}"
        );
        assert_eq!(plain.sounding(), 0, "the note is over");
    }
}

/// A plain note of no patch is not played; a length that is not a positive number is one
/// sample.
#[test]
fn a_plain_note_of_no_patch_is_silent_and_a_length_is_at_least_a_sample() {
    let mut player = player(&[sine()], 2, 48000);
    player.note(1, 60.0, 0.5, 0.0, 0);
    let mut out = vec![0.0_f32; 2 * 4096];
    player.render(&NoTables, &mut out);
    assert!(out.iter().all(|&x| x == 0.0));
    for length in [f64::NAN, -1.0, 0.0] {
        assert_eq!(player.note_start(0, 60.0, length, 0.0).length, 1);
    }
}

#[test]
fn a_gain_ramp_is_its_level_at_its_ends_and_at_a_cut() {
    // A 1 kHz sine (48 samples a period); the ramp falls 12 dB, then, past a cut where the
    // tempo would have changed, 6 dB more at another slope.
    let mut patch = sine();
    patch.layers[0].freq = Some(Move::fixed(1000.0));
    let tables = Lists {
        ramps: vec![
            ramp(Param::Gain, 9600, 19200, 0.0, -12.0),
            ramp(Param::Gain, 19200, 28800, -12.0, -18.0),
        ],
        curves: Vec::new(),
    };
    let mut start = note(69.0, 48000);
    start.ramps = 0..2;
    let mut player = player(&[patch], 2, 48000);
    let out = play(&mut player, &tables, &[(0, start)], 48000, &[333]);
    let left = left(&out);
    let reference = level(&left, 4800, 48, 1.0);
    for (at, expected) in [
        (9600, 0.0),
        (14400, -6.0),
        (19200, -12.0),
        (24000, -15.0),
        (28800, -18.0),
        (38400, -18.0),
    ] {
        let heard = level(&left, at, 48, 1.0) - reference;
        assert!((heard - expected).abs() < 0.1, "at {at}: {heard} dB");
    }
}

#[test]
fn a_pitch_ramp_bends_the_note() {
    let tables = Lists {
        ramps: vec![ramp(Param::Pitch, 0, 4800, -2.0, 0.0)],
        curves: Vec::new(),
    };
    let mut start = note(69.0, 48000);
    start.ramps = 0..1;
    let mut player = player(&[sine()], 2, 48000);
    let out = play(&mut player, &tables, &[(0, start)], 48000, &[4096]);
    let left = left(&out);
    let after = frequency(&left[9600..43200], 48000.0);
    assert!((1200.0 * (after / 440.0).log2()).abs() < 1.0, "{after}");
    let before = frequency(&left[960..1920], 48000.0);
    let cents = 1200.0 * (before / 440.0).log2();
    assert!((-160.0..-120.0).contains(&cents), "{cents}");
}

#[test]
fn a_channels_curves_are_read_from_its_pass() {
    // The gain falls 20 dB over the pass's first 9600 samples; the pan goes from the left to
    // the right ear. A note of pass 1 hears them from its own origin.
    let tables = Lists {
        ramps: Vec::new(),
        curves: vec![
            ramp(Param::Gain, 1000, 9600, 0.0, -20.0),
            ramp(Param::Pan, 1000, 9600, -1.0, 1.0),
        ],
    };
    let mut start = note(69.0, 19200);
    (start.gain, start.pan) = (0..1, 1..2);
    let mut late = start.clone();
    late.origin = 30011;
    let mut player = player(&[sine()], 2, 48000);
    let notes = [(0, start), (30011, late)];
    let out = play(&mut player, &tables, &notes, 60000, &[1000]);
    let (l, r) = (left(&out), right(&out));
    // The first samples are all left, the last of the note all right.
    assert!(r[..968].iter().all(|&x| x == 0.0) && l[1..968].iter().any(|&x| x != 0.0));
    assert!(l[9632..19200].iter().all(|&x| x == 0.0) && r[9632..19200].iter().any(|&x| x != 0.0));
    // Two periods of 440 Hz each side.
    let near = level(&l, 600, 218, 1.0);
    let far = level(&r, 12000, 218, 1.0);
    assert!((near - far - 20.0).abs() < 0.2, "{near} and {far}");
    // The second pass's note is the first's, to the bit.
    assert_eq!(&out[..2 * 29000], &out[2 * 30011..2 * 59011]);
}

#[test]
fn a_centred_channel_is_the_same_in_both_ears_and_mono_reads_no_pan() {
    let tables = Lists {
        ramps: Vec::new(),
        curves: vec![ramp(Param::Pan, 0, 1, 0.6, 0.6)],
    };
    let mut player = player(&[sine()], 2, 48000);
    let out = play(&mut player, &tables, &[(0, note(64.0, 4800))], 9600, &[256]);
    assert_eq!(left(&out), right(&out));
    let mut panned = note(64.0, 4800);
    panned.pan = 0..1;
    player.reset();
    let out = play(&mut player, &tables, &[(0, panned.clone())], 9600, &[256]);
    assert_ne!(left(&out), right(&out));
    // Constant power: the two ears' energy is the centred note's.
    let energy = |samples: &[f64]| samples.iter().map(|x| x * x).sum::<f64>();
    player.reset();
    let centred = play(&mut player, &tables, &[(0, note(64.0, 4800))], 9600, &[256]);
    let ratio = (energy(&left(&out)) + energy(&right(&out))) / (2.0 * energy(&left(&centred)));
    assert!((ratio - 1.0).abs() < 1e-6, "{ratio}");
    player.reset();
    player.set_mono(true);
    let out = play(&mut player, &tables, &[(0, panned)], 9600, &[256]);
    assert_eq!(left(&out), right(&out));
    assert_eq!(out, centred);
}

/// A piece of everything: two patches, notes that overlap and start inside blocks, ramps and
/// curves, a note let go, and a voice that gives way.
fn busy() -> (Vec<Sound>, Lists, Vec<(u64, Start)>) {
    let mut buzz = sine();
    buzz.layers = vec![
        Layer {
            freq: Some(Move::new(220.0, 330.0)),
            duty: Some(Move::new(0.2, 0.5)),
            vibrato: Some(Vibrato {
                depth: 0.3,
                rate: 5.0,
                after: 0.05,
            }),
            attack: 0.01,
            decay: 0.08,
            curve: Curve::Linear,
            lowpass: Some(Move::new(5000.0, 800.0)),
            resonance: Some(3.0),
            ..Layer::new(Wave::Pulse)
        },
        Layer {
            freq: Some(Move::fixed(2000.0)),
            level: -20.0,
            decay: 0.03,
            ..Layer::new(Wave::LfsrShort)
        },
    ];
    let tables = Lists {
        ramps: vec![
            ramp(Param::Pitch, 0, 500, -1.0, 0.0),
            ramp(Param::Gain, 300, 3000, 0.0, -9.0),
            ramp(Param::Gain, 3000, 4000, -9.0, -3.0),
        ],
        curves: vec![
            ramp(Param::Gain, -200, 5000, -3.0, 0.0),
            ramp(Param::Pan, -200, 2000, 0.4, -0.7),
            ramp(Param::Pan, 2000, 7000, -0.7, 0.2),
        ],
    };
    let mut notes = Vec::new();
    for index in 0..12_u64 {
        let mut start = note(48.0 + 3.0 * index as f64, 900 + 517 * (index % 5));
        start.patch = (index % 3) as u16;
        start.seed = index;
        start.gain_db = -6.0 * (index % 3) as f64;
        start.ramps = if index % 3 == 0 { 0..3 } else { 1..2 };
        (start.gain, start.pan) = (0..1, 1..3);
        start.origin = 41 * (index / 4) * 97;
        let sample = start.origin + 290 * index + 13;
        notes.push((sample, start));
    }
    (vec![sine(), buzz, wide()], tables, notes)
}

/// A section spread across its two lanes (`lanes.rs`), through every stage that keeps a state
/// a lane: a moving low-pass that follows the dynamic, a high-pass, a formant, and a breath.
fn wide() -> Sound {
    let mut wide = sine();
    wide.layers = vec![Layer {
        freq: Some(Move::fixed(440.0)),
        vibrato: Some(Vibrato {
            depth: 0.12,
            rate: 5.4,
            after: 0.02,
        }),
        unison: Some(Unison {
            voices: 5,
            detune: 16.0,
            spread: 0.7,
            phase: 1.0,
        }),
        attack: 0.01,
        decay: 0.06,
        lowpass: Some(Move::new(6000.0, 2500.0)),
        bright: Some(0.03),
        highpass: Some(Move::fixed(120.0)),
        formants: places([
            Some(Formant {
                freq: 1200.0,
                gain: 6.0,
                q: 3.0,
            }),
            None,
            None,
        ]),
        breath: Some(Breath {
            level: -36.0,
            centre: 3000.0,
            q: Some(0.8),
            onset: None,
        }),
        ..Layer::new(Wave::Saw)
    }];
    wide
}

/// [`wide`] with its copies centred: one lane.
fn narrow() -> Sound {
    let mut narrow = wide();
    if let Some(unison) = &mut narrow.layers[0].unison {
        unison.spread = 0.0;
    }
    narrow
}

#[test]
fn two_lanes_of_a_centred_section_are_its_one_lane_to_the_bit() {
    // The lanes' code is the one lane's: with every copy in the middle, each lane of a
    // two-lane note is the one-lane note, sample for sample, through every stage.
    let patch = narrow();
    for rate in [44100, 48000, 96000] {
        let length = u64::from(rate) / 4;
        let mut one = NoteVoice::<1>::new(
            &patch,
            rate,
            7,
            (length, 0),
            &crate::section::Vary::NONE,
            &mut [],
        );
        let mut two = NoteVoice::<2>::new(
            &patch,
            rate,
            7,
            (length, 0),
            &crate::section::Vary::NONE,
            &mut [],
        );
        let mut store = crate::singer::Store::of(&mut []);
        let mut heard = false;
        while !one.finished() {
            let [mono] = one.next_at(1.1, -6.0, &mut store);
            let [l, r] = two.next_at(1.1, -6.0, &mut store);
            assert_eq!((mono.to_bits(), mono.to_bits()), (l.to_bits(), r.to_bits()));
            heard |= mono != 0.0;
        }
        assert!(heard && two.finished(), "{rate} Hz");
    }
}

#[test]
fn a_spread_section_is_two_lanes_placed_by_its_channel() {
    let energy = |samples: &[f64]| samples.iter().map(|x| x * x).sum::<f64>();
    let db = |ratio: f64| 10.0 * ratio.log10();
    let tables = |pan: f64| Lists {
        ramps: Vec::new(),
        curves: vec![ramp(Param::Pan, 0, 1, pan, pan)],
    };
    let mut centred = note(57.0, 48000);
    centred.pan = 0..1;
    let run = |patch: Sound, pan: f64, mono: bool| {
        let mut player = player(&[patch], 2, 48000);
        player.set_mono(mono);
        play(
            &mut player,
            &tables(pan),
            &[(0, centred.clone())],
            52800,
            &[256],
        )
    };
    // In the middle the two ears differ, and are as loud together as the narrow section's.
    let spread = run(wide(), 0.0, false);
    let centre = run(narrow(), 0.0, false);
    assert_ne!(left(&spread), right(&spread));
    assert_eq!(left(&centre), right(&centre));
    let ratio = (energy(&left(&spread)) + energy(&right(&spread)))
        / (energy(&left(&centre)) + energy(&right(&centre)));
    assert!(db(ratio).abs() < 0.5, "{} dB", db(ratio));
    // Spread evenly about the middle, the two ears are about as loud.
    let (l, r) = (energy(&left(&spread)), energy(&right(&spread)));
    assert!(db(l / r).abs() < 1.0, "{} dB", db(l / r));
    // Hard left: the channel's pan is a balance, and the right lane is gone.
    let hard = run(wide(), -1.0, false);
    assert!(right(&hard).iter().all(|&x| x == 0.0));
    assert!(left(&hard).iter().any(|&x| x != 0.0));
    // The Mono setting hears the note by its mid, the same in both ears.
    let mono = run(wide(), 0.6, true);
    assert_eq!(left(&mono), right(&mono));
    let mid = run(wide(), 0.0, false);
    for ((m, l), r) in left(&mono).iter().zip(left(&mid)).zip(right(&mid)) {
        let expected = (0.5 * l + 0.5 * r) as f32;
        assert!(
            (*m as f32 - expected).abs() <= 1e-6,
            "{m} against {expected}"
        );
    }
}

#[test]
fn blocks_do_not_matter() {
    let (patches, tables, notes) = busy();
    for rate in RATES {
        let frames = 8000;
        // Four voices for twelve notes: some give way.
        let whole = play(
            &mut player(&patches, 4, rate),
            &tables,
            &notes,
            frames,
            &[frames],
        );
        assert!(whole.iter().any(|&x| x != 0.0));
        for blocks in [&[1][..], &[7, 64, 1, 4096, 300], &[32], &[2049, 3]] {
            let cut = play(
                &mut player(&patches, 4, rate),
                &tables,
                &notes,
                frames,
                blocks,
            );
            assert!(whole == cut, "{rate} Hz, blocks of {blocks:?}");
        }
    }
}

/// [`play`] with the player's places in `groups` groups, rendered in turn (`crew.rs`).
fn play_in(
    (player, groups): (&mut Player, usize),
    tables: &Lists,
    notes: &[(u64, Start)],
    frames: usize,
    blocks: &[usize],
) -> Vec<f32> {
    let mut out = vec![0.0_f32; 2 * frames];
    let mut done = 0;
    let mut next = 0;
    let mut sizes = blocks.iter().cycle();
    let mut crew = InTurn(groups);
    while done < frames {
        let size = (*sizes.next().expect("a size")).min(frames - done);
        let end = player.position() + size as u64;
        while next < notes.len() && notes[next].0 < end {
            let (sample, start) = &notes[next];
            let offset = sample.checked_sub(player.position()).expect("in order");
            player.start(start, u32::try_from(offset).expect("an offset"));
            next += 1;
        }
        player.render_with(tables, &mut crew, &mut out[2 * done..2 * (done + size)]);
        done += size;
    }
    clean(&out);
    out
}

#[test]
fn groups_do_not_matter() {
    let (patches, tables, notes) = busy();
    // The same notes again, each a section of five players: entries late, places spread.
    let sections: Vec<(u64, Start)> = (notes.iter())
        .map(|(sample, start)| {
            let mut start = start.clone();
            (start.players, start.section) = (5, start.seed + 7);
            (*sample, start)
        })
        .collect();
    let setup = |voices: usize| Setup {
        patches: (patches.iter())
            .map(|sound| Patch {
                sound: sound.clone(),
                level: 0.0,
            })
            .collect(),
        voices,
        plucked: usize::MAX,
        steal_fade: 0.008,
        players: crate::section::Players::DEFAULT,
    };
    // Four voices for twelve notes (some give way), and room for every section's players;
    // then fewer voices than sections need (players give way, and some find no place).
    for (notes, voices) in [(&notes, 4), (&sections, 64), (&sections, 9)] {
        for rate in [8000, 44100, 48000, 96000] {
            let frames = 9000;
            let alone = Player::new(&setup(voices), rate).expect("a player");
            let whole = play_in((&mut alone.clone(), 1), &tables, notes, frames, &[512]);
            assert!(whole.iter().any(|&x| x != 0.0));
            for groups in [2, 3, 8, 2 * voices, 1000] {
                let mut grouped = Player::new_in(&setup(voices), rate, groups).expect("a player");
                assert_eq!(grouped.groups.len(), groups.min(2 * voices));
                for blocks in [&[512][..], &[7, 64, 1, 300]] {
                    grouped.reset();
                    let out = play_in((&mut grouped, groups), &tables, notes, frames, blocks);
                    assert!(
                        whole == out,
                        "{voices} voices at {rate} Hz in {groups} groups, blocks of {blocks:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_pool_has_as_many_lines_as_it_is_told_and_uses_each_again() {
    let mut string = sine();
    string.layers[0].wave = Wave::Pluck;
    let setup = |plucked: usize| Setup {
        patches: [string.clone(), sine()]
            .map(|sound| Patch { sound, level: 0.0 })
            .to_vec(),
        voices: 8,
        plucked,
        steal_fade: 0.008,
        players: crate::section::Players::DEFAULT,
    };
    let of = |patch: u16, pitch: f64| Start {
        patch,
        ..note(pitch, 2000)
    };
    let tables = Lists::default();
    let heard = |plucked: usize, groups: usize, notes: &[(u64, Start)]| {
        let mut player = Player::new_in(&setup(plucked), 48000, groups).expect("a player");
        let first = play_in((&mut player, groups), &tables, notes, 60_000, &[512]);
        player.reset();
        let again = play_in((&mut player, groups), &tables, notes, 60_000, &[512]);
        assert!(first == again, "a reset gives every line back");
        first
    };
    // Two strings at once, twice, among plain notes; the second two take the first two's lines.
    let two = [
        (0, of(0, 60.0)),
        (0, of(1, 64.0)),
        (100, of(0, 67.0)),
        (200, of(1, 70.0)),
        (40_000, of(0, 62.0)),
        (40_100, of(0, 69.0)),
    ];
    for groups in [1, 3] {
        assert!(heard(2, groups, &two) == heard(usize::MAX, groups, &two));
        // A third at once finds no line, and is not played: the others are as they were.
        let mut three = two.to_vec();
        three.insert(3, (150, of(0, 72.0)));
        assert!(heard(2, groups, &three) == heard(2, groups, &two));
        assert!(heard(3, groups, &three) != heard(2, groups, &two));
    }
}

#[test]
fn a_reset_player_plays_as_a_new_one() {
    let (patches, tables, notes) = busy();
    let mut used = player(&patches, 4, 48000);
    play(&mut used, &tables, &notes[..5], 3000, &[100]);
    used.set_mono(false);
    used.reset();
    assert_eq!((used.position(), used.sounding()), (0, 0));
    let again = play(&mut used, &tables, &notes, 8000, &[100]);
    let fresh = play(
        &mut player(&patches, 4, 48000),
        &tables,
        &notes,
        8000,
        &[100],
    );
    assert!(again == fresh);
}

#[test]
fn voices_are_summed_in_the_order_they_started() {
    let mut player = player(&[sine()], 3, 48000);
    let tables = Lists::default();
    // A short note frees its place, which a later note takes: it is summed last.
    let notes = [
        (0, note(60.0, 100)),
        (0, note(64.0, 9000)),
        (10, note(67.0, 9000)),
        (5000, note(72.0, 9000)),
    ];
    play(&mut player, &tables, &notes, 6000, &[256]);
    assert_eq!(player.order, vec![1, 2, 0]);
}

#[test]
fn the_quietest_voice_gives_way_and_falls_to_zero() {
    let rate = 48000;
    let tables = Lists::default();
    let loud = note(60.0, 20000);
    let mut quiet = note(67.0, 20000);
    quiet.gain_db = -20.0;
    let newcomer = (4800, note(72.0, 20000));
    let mut two = player(&[sine()], 2, rate);
    let notes = [(0, loud.clone()), (0, quiet.clone()), newcomer.clone()];
    let out = play(&mut two, &tables, &notes, 20000, &[256]);
    assert_eq!(two.sounding(), 2);
    // From the end of the steal's fall, the output is the loud note's and the newcomer's.
    let alone = [(0, loud.clone()), newcomer.clone()];
    let without = play(
        &mut player(&[sine()], 2, rate),
        &tables,
        &alone,
        20000,
        &[256],
    );
    let fall = 384;
    assert!(out[2 * (4800 + fall)..] == without[2 * (4800 + fall)..]);
    assert!(
        out[2 * (4800 + fall / 2)..2 * (4800 + fall)]
            != without[2 * (4800 + fall / 2)..2 * (4800 + fall)]
    );
    // Its last sample of the fall is zero: what is left is the other two.
    let last = 2 * (4800 + fall - 1);
    assert_eq!(out[last], without[last]);

    // Of two as loud, the older gives way.
    let mut level = note(67.0, 20000);
    level.gain_db = 0.0;
    let notes = [(0, loud.clone()), (0, level.clone()), newcomer.clone()];
    let out = play(
        &mut player(&[sine()], 2, rate),
        &tables,
        &notes,
        20000,
        &[256],
    );
    let younger = [(0, level), newcomer.clone()];
    let mut kept = player(&[sine()], 2, rate);
    // Started as the second note was, so its place's order is the same.
    let without = play(&mut kept, &tables, &younger, 20000, &[256]);
    assert!(out[2 * (4800 + fall)..] == without[2 * (4800 + fall)..]);

    // With every place taken by voices sounding or still falling, a note is not played, and
    // the voice sounding keeps sounding: nobody gives way for it.
    let mut one = player(&[sine()], 1, rate);
    let crowd = [(0, loud.clone()), (100, loud.clone()), (100, loud.clone())];
    let out = play(&mut one, &tables, &crowd, 120, &[256]);
    assert_eq!((one.sounding(), one.order.len()), (1, 2));
    let pair = play(
        &mut player(&[sine()], 1, rate),
        &tables,
        &crowd[..2],
        120,
        &[256],
    );
    assert!(out == pair);
}

#[test]
fn release_all_sends_every_note_into_its_tail() {
    let (patches, tables, notes) = busy();
    let mut player = player(&patches, 8, 48000);
    play(&mut player, &tables, &notes[..6], 1500, &[500]);
    assert!(player.sounding() > 0);
    player.release_all();
    let longest = (patches.iter())
        .map(|patch| crate::note::tail_samples(patch, 48000.0))
        .max()
        .expect("patches");
    let out = play(&mut player, &tables, &[], longest as usize + 1, &[64]);
    assert_eq!(player.sounding(), 0);
    assert!(out[2 * longest as usize..].iter().all(|&x| x == 0.0));
}

#[test]
fn a_setup_out_of_its_ranges_is_refused() {
    let setup = |voices, steal_fade, level| Setup {
        patches: vec![Patch {
            sound: sine(),
            level,
        }],
        voices,
        plucked: usize::MAX,
        steal_fade,
        players: crate::section::Players::DEFAULT,
    };
    let field = |setup: &Setup, rate| Player::new(setup, rate).expect_err("refused").field;
    assert_eq!(field(&setup(0, 0.008, 0.0), 48000), "voices");
    assert_eq!(field(&setup(VOICES + 1, 0.008, 0.0), 48000), "voices");
    let mut drifting = setup(4, 0.008, 0.0);
    drifting.players.drift = 100.0;
    assert_eq!(field(&drifting, 48000), "drift");
    assert_eq!(field(&setup(4, 0.0, 0.0), 48000), "steal_fade");
    assert_eq!(field(&setup(4, 0.008, 200.0), 48000), "level");
    assert_eq!(field(&setup(4, 0.008, 0.0), 7999), "rate");
    assert_eq!(field(&setup(4, 0.008, 0.0), 768_001), "rate");
    let mut wide = setup(4, 0.008, 0.0);
    wide.patches[0].sound.layers[0].pan = 1.0;
    assert_eq!(field(&wide, 48000), "pan");
    assert!(Player::new(&setup(128, 0.1, -96.0), 768_000).is_ok());
}

#[test]
fn a_note_of_the_lead_reads_its_curves_before_the_origin() {
    // A pickup three samples into the stream, its pass beginning 97 samples later: its grid
    // counts from that origin, so its first grid point is before the stream's first sample.
    let tables = Lists {
        ramps: Vec::new(),
        curves: vec![ramp(Param::Gain, -97, 0, -12.0, 0.0)],
    };
    let mut pickup = note(69.0, 2000);
    (pickup.gain, pickup.origin) = (0..1, 100);
    let notes = [(3, pickup)];
    let whole = play(
        &mut player(&[sine()], 2, 48000),
        &tables,
        &notes,
        3000,
        &[3000],
    );
    let cut = play(
        &mut player(&[sine()], 2, 48000),
        &tables,
        &notes,
        3000,
        &[1, 5, 64],
    );
    assert!(whole == cut);
    let left = left(&whole);
    // It sounds from its first samples, and from the origin on the curve holds its end.
    assert!(left[3..40].iter().any(|&x| x != 0.0));
    let rise = level(&left, 1800, 109, 1.0) - level(&left, 600, 109, 1.0);
    assert!(rise.abs() < 0.01, "{rise}");
}

#[test]
fn a_note_of_no_patch_is_not_played() {
    let mut player = player(&[sine()], 2, 48000);
    let mut start = note(60.0, 1000);
    start.patch = 1;
    let out = play(&mut player, &Lists::default(), &[(0, start)], 2000, &[512]);
    assert!(out.iter().all(|&x| x == 0.0));
    assert_eq!(player.order.len(), 0);
}

/// Golden renders of single notes (docs/design/music.md §16): each patch of [`busy`] and
/// the sine, a note with its ramps and its channel's curves, at the three rates the hashes are
/// held at (§11.5), by the hash of the player's output and what its numbers say.
#[test]
fn single_notes_render_to_the_same_bits() {
    let (patches, tables, notes) = busy();
    let mut report = String::new();
    for rate in [44100, 48000, 96000] {
        for (name, patch, start) in [
            ("sine", 0, &notes[2].1),
            ("buzz", 1, &notes[1].1),
            ("buzz, bent", 1, &notes[3].1),
            ("wide", 2, &notes[1].1),
        ] {
            let mut start = start.clone();
            start.patch = patch;
            start.origin = 0;
            start.length = u64::from(rate) / 8;
            let frames = rate as usize / 4;
            let mut player = player(&patches, 2, rate);
            let out = play(&mut player, &tables, &[(0, start)], frames, &[4096]);
            let plane: Vec<f32> = out.iter().step_by(2).copied().collect();
            let stats = Stats::of(&plane, rate, 0.1);
            writeln!(
                report,
                "{name} at {rate} Hz: {:016x}\n  {stats}",
                hash(&out)
            )
            .expect("a string");
        }
    }
    insta::assert_snapshot!(report);
}

#[path = "section_tests.rs"]
mod section_tests;
