//! The voices of networks, in a piece beside the synth's or alone.

use ascmearc_synth::Phone;

use ascmearc_score::fixed::Fixed;
use ascmearc_score::join::Seam;
use ascmearc_score::perform::file::Spanned;
use ascmearc_score::score::{Marks, Score};
use ascmearc_score::time::Time;

use crate::bytes::{In, Out};
use crate::networks::{NAME, Networks, Spoken, Stress, Sung, Written};
use crate::packed::{LEAD, PackedPiece, PlaybackLimits, pack, pack_sung};
use crate::playback::{Playback, Refusal};
use crate::quick::Quick;
use crate::render::render;
use crate::said::Words;
use crate::sing::tests::speech;
use crate::test_support::{on, patches, score};
use crate::timed::{Quality, TimedScore};
use crate::told::{self, Dynamics, Told, Usual};
use crate::tones::Tones;
use crate::words::{Alphabet, Language, Mix, Sign, WeakStop};

const RATE: u32 = 8000;
pub(crate) const HEAD: &str = "X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n";
pub(crate) const WORDS: &str = "[[voice]]\nid = \"1\"\nwords = true\ngate = \"23/25\"\n";
const ONE: &str = "[[voice]]\nid = \"1\"\n";

/// "a", and "m" (0.08 s).
pub(crate) fn alphabet() -> Alphabet {
    let mix = Mix {
        ah: 1.0,
        ..Mix::default()
    };
    let sign = |ipa: &str| Sign {
        ipa: ipa.into(),
        ..Sign::default()
    };
    Alphabet {
        quick: Quick::default(),
        share: 0.5,
        least: 0.8,
        glide: 0.06,
        last: [2.0, 1.3, 1.0],
        before: 0.4,
        spill: 0.8,
        free: 0.1,
        held: 1.5,
        falls: 0.3,
        rises: 0.7,
        weak: "a".into(),
        language: [
            (
                "one".into(),
                Language {
                    weak_stop: Some(WeakStop {
                        hold: 0.05,
                        hiss: 0.1,
                        all: 0.25,
                        none: 0.45,
                    }),
                },
            ),
            ("two".into(), Language::default()),
        ]
        .into(),
        clear: [0.0, -8.0, -14.0, -20.0, -18.0],
        sign: vec![
            Sign {
                vowel: Some(mix),
                ..sign("a")
            },
            Sign {
                hold: 0.08,
                consonant: Phone {
                    mouth: [[300.0, 0.0, 6.0]; 5],
                    into: 0.03,
                    out: 0.03,
                    shut: 0.01,
                    ..Phone::default()
                },
                ..sign("m")
            },
            Sign {
                vowel: Some(Mix {
                    ee: 1.0,
                    ..Mix::default()
                }),
                ..sign("i")
            },
            Sign {
                hold: 0.1,
                sag: 1.5,
                consonant: Phone {
                    mouth: [[300.0, 0.0, 70.0]; 5],
                    into: 0.03,
                    out: 0.03,
                    shut: 0.01,
                    burst: 0.02,
                    ..Phone::default()
                },
                ..sign("t")
            },
            Sign {
                hold: 0.2,
                consonant: Phone {
                    mouth: [[300.0, 0.0, 70.0]; 5],
                    into: 0.03,
                    out: 0.03,
                    shut: 0.01,
                    noise: [3000.0, 0.0, -20.0, 5000.0],
                    ..Phone::default()
                },
                ..sign("ʃ")
            },
        ],
        ..Alphabet::default()
    }
}

fn timed(abc: &str, perf: &str, playback: &Playback) -> TimedScore<Vec<u8>> {
    let score = score(&format!("{HEAD}{abc}"), perf);
    let limits = PlaybackLimits::DEFAULT;
    let playback = match &playback.language {
        Some(_) => playback.clone(),
        None => playback.clone().language("one"),
    };
    let packed = pack_sung(
        &score,
        &playback,
        &patches(),
        &limits,
        &alphabet(),
        &Tones::default(),
    )
    .expect("it packs");
    let built = TimedScore::build(&packed, RATE, Quality::Auto).expect("it is timed");
    TimedScore::new(built.bytes().to_vec()).expect("its bytes hold")
}

/// The notes of a breath stand on their beats with their own keys and loudness, whatever its
/// consonants need; the sounds say which come after its last vowel.
#[test]
fn a_breath_is_its_notes_and_its_sounds() {
    let abc = "z !p!C !f!E D z|\nw: ma ma am\n";
    let timed = timed(abc, WORDS, &Playback::default().network("1", "someone"));
    let networks = timed.networks().expect("they read");
    assert_eq!(networks.names, ["someone"]);
    let ipa: Vec<_> = networks.signs.iter().map(|s| &*s.ipa).collect();
    assert_eq!((timed.notes(), timed.breaths()), (0, 1));
    let breath = timed.breath(0).expect("one");
    assert_eq!(timed.breath(1), None);
    // The first m is before the beat, at 1 s.
    assert_eq!(breath.at, 8000 - 640);
    let written: Vec<Written> = timed.written(&breath).collect();
    let beat = |w: &Written| (w.from - 640, w.key);
    let beats: Vec<_> = written.iter().map(beat).collect();
    assert_eq!(beats, [(0, 60.0), (8000, 64.0), (16000, 62.0)]);
    assert_eq!(written[0].to, written[1].from);
    assert!(written[2].to < breath.length as i64);
    assert!(written[0].gain < written[1].gain);
    // How it is sung is one number, and the mix another.
    let quiet = format!("[piece]\ngain = -2.0\n{WORDS}gain = -3.0\n");
    let quiet = self::timed(abc, &quiet, &Playback::default().network("1", "someone"));
    let softer = quiet.breath(0).expect("one");
    assert_eq!((breath.mix, softer.mix), (0.0, -5.0));
    assert!(quiet.written(&softer).eq(written.iter().copied()));
    assert_eq!(written[1].gain, written[2].gain);
    let consonants: Vec<_> = (timed.sounds(&breath))
        .filter_map(|sound| match sound {
            Sung::Consonant {
                sign, pace, last, ..
            } => Some((ipa[usize::from(sign)], pace, last)),
            Sung::Vowel { .. } => None,
        })
        .collect();
    let m = |pace, last| ("m", pace, last);
    assert_eq!(consonants, [m(1.0, false), m(1.0, false), m(2.0, true)]);
}

/// A note's loudness is the one on its own beat, and it swells only under a hairpin: a leap from one
/// note's to the next's is none.
#[test]
fn a_swell_is_where_the_score_has_one() {
    let of = |abc: &str, perf: &str| {
        let timed = timed(abc, perf, &Playback::default().network("1", "x"));
        let breath = timed.breath(0).expect("one");
        let gains: Vec<_> = timed.written(&breath).map(|n| n.gain).collect();
        let swells: Vec<_> = (timed.swells(&breath))
            .map(|s| (s.from, s.to, s.start, s.end))
            .collect();
        (gains, swells)
    };
    let [p, f, ff] = ["p", "f", "ff"].map(|mark| {
        let (gains, swells) = of(&format!("!{mark}!C z3|"), ONE);
        assert_eq!(swells, []);
        gains[0]
    });
    // The hairpin is under the second half of the tied note; the C before it is quiet throughout.
    let tied = "!p!C !f!E- !<(!E !<)!!ff!D|\nw: a a * a";
    let (gains, swells) = of(tied, WORDS);
    assert_eq!((gains, swells.len()), (vec![p, f, ff], 1));
    let (from, to, start, end) = swells[0];
    // Up to the note's gate.
    assert_eq!((from, to, start), (16000, 22720, f));
    assert!(f < end && end < ff);
    // Under one held note, with words and without.
    for perf in [WORDS, ONE] {
        let (gains, swells) = of("!p!!<(!C4!<)!|!f!z4|\nw: a", perf);
        assert_eq!((gains, swells.len()), (vec![p], 1), "{perf}");
        assert_eq!((swells[0].0, swells[0].2), (0, p));
        assert!(swells[0].3 > p + 6.0, "{swells:?}");
    }
    assert_eq!(of("!p!C !f!E|\nw: a a", WORDS), (vec![p, f], vec![]));
}

/// Each note has the marks it is written with, in a breath and note by note; an ornament's steps are
/// slurred, and only its first is accented.
#[test]
fn a_note_has_its_marks() {
    let of = |abc: &str, perf: &str| {
        let timed = timed(abc, perf, &Playback::default().network("1", "x"));
        let breaths = (0..timed.breaths()).filter_map(|k| timed.breath(k));
        breaths
            .flat_map(|b| timed.written(&b).map(|n| n.marks).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let none = Marks::default();
    let (slur, short) = (Marks::SLUR, Marks::STACCATO);
    for perf in [WORDS, ONE] {
        let abc = "(CD) .E !tenuto!!sfz!F|(!wedge!C .D) E- E|\nw: a * a a a * a *";
        let high = Marks::TENUTO.and(Marks::SFZ);
        let wedge = Marks::WEDGE.and(slur);
        assert_eq!(
            of(abc, perf),
            [slur, none, short, high, wedge, short, none],
            "{perf}"
        );
        // Over a rest and a breath it goes on to nothing.
        assert_eq!(
            of("(C z D) z|(C !breath!D E) z|\nw: a a a a a", perf),
            [none, none, none, slur, none]
        );
        let trill = of("(!accent!!trill!.C D) z2|\nw: a a", perf);
        let (first, rest) = trill.split_first().expect("steps");
        let (last, inner) = rest[..rest.len() - 1].split_last().expect("steps");
        assert_eq!((*first, *last), (Marks::ACCENT.and(slur), short.and(slur)));
        assert!(!inner.is_empty() && inner.iter().all(|&m| m == slur));
        assert_eq!(rest.last(), Some(&none));
        assert_eq!(of("{D}C z3|\nw: a", perf), [slur, none]);
    }
}

/// An expression leaves its notes a share of their vibrato, graces and an ornament's steps too, up to
/// the voice's next expression that names a vibrato: neither a printed dynamic nor a gain ends it.
#[test]
fn a_note_has_the_share_of_vibrato_that_a_cue_leaves_it() {
    let cue = |at, says| {
        format!("[[expression]]\nword = \"ours\"\nat = \"{at}\"\nvoices = \"all\"\n{says}\n")
    };
    let of = |abc: &str, perf: &str| {
        let timed = timed(abc, perf, &Playback::default().network("1", "x"));
        let breaths = (0..timed.breaths()).filter_map(|k| timed.breath(k));
        breaths
            .flat_map(|b| timed.written(&b).map(|n| n.vibrato).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let abc = "CD EF|{G}C D !f!E F|(C D) E F|\nw: a a a a a a a a a a a a";
    for perf in [WORDS, ONE] {
        let half = format!("{perf}{}", cue("1:3", "vibrato = 0.5"));
        let all = [&[1.0; 2][..], &[0.5; 11]].concat();
        assert_eq!(of(abc, &half), all, "{perf}");
        let louder = format!("{half}{}", cue("2", "gain = 2.0"));
        assert_eq!(of(abc, &louder), all, "{perf}");
        let then = format!("{louder}{}", cue("3", "vibrato = 1.0"));
        let until = [&[1.0; 2][..], &[0.5; 7], &[1.0; 4]].concat();
        assert_eq!(of(abc, &then), until, "{perf}");
    }
}

/// A syllable's stress is the note's it begins on, after a grace too.
#[test]
fn a_note_has_its_syllables_stress() {
    let abc = "C D {F}E z|{G}A2 {F}E2|\nw: ˈma ˌam * ˈa ˈma";
    let timed = timed(abc, WORDS, &Playback::default().network("1", "x"));
    let breath = timed.breath(0).expect("one");
    let stress: Vec<_> = timed.written(&breath).map(|n| n.stress).collect();
    use Stress::{Main, None, Second};
    assert_eq!(stress, [Main, Second, None, None]);
    // On the beat after a rest stands the grace, and before the beat in a breath.
    let breath = timed.breath(1).expect("another");
    let stress: Vec<_> = timed.written(&breath).map(|n| n.stress).collect();
    assert_eq!(stress, [Main, None, None, Main]);
}

/// A breath whose consonant comes before another voice's beat keeps its stress and its marks.
#[test]
fn a_breath_begun_earlier_keeps_what_is_its_own() {
    let abc = "V:A\nz15/16 C33/16 z|\nw: a\nV:B\nz !accent!C2 z|\nw: ˈma\n";
    let perf = format!(
        "{}{}",
        WORDS.replace("\"1\"", "\"A\""),
        WORDS.replace("\"1\"", "\"B\"")
    );
    let play = Playback::default().network("A", "x").network("B", "x");
    let timed = timed(abc, &perf, &play);
    let first = timed.breath(0).expect("one");
    assert_eq!(first.channel, 1, "its m is before the other's beat");
    let own = |k: u32| {
        let breath = timed.breath(k).expect("a breath");
        let note = timed.written(&breath).next().expect("a note");
        (note.stress, note.marks.bits() != 0)
    };
    assert_eq!(
        [own(0), own(1)],
        [(Stress::Main, true), (Stress::None, false)]
    );
}

/// Two pieces apart in their trims and their voices' gains are as loud as they are marked on both
/// sides of a seam, and the mix has the rest, in a breath held over it too.
#[test]
fn a_seam_moves_the_mix_and_not_the_loudness() {
    let piece = |abc: &str, trim: i32, gain: i32| {
        score(
            &format!("{HEAD}{abc}"),
            &format!("[piece]\ngain = {trim}\n{WORDS}gain = {gain}\n"),
        )
    };
    let first = piece("!p!C2 !f!D2|\nw: a a", -9, 0);
    let second = piece("!f!D2 !p!E2|z2 !f!C2|\nw: a a a", -11, -3);
    let play = Playback::default().network("1", "x").language("one");
    let told = |tied: &[u16]| {
        let seam = Seam {
            leave: Time::WHOLE,
            enter: Time::ZERO,
            same: vec![(0, 0)],
            tied: tied.to_vec(),
        };
        let score = first.join(&second, &seam).expect("they join");
        let packed = pack_sung(
            &score,
            &play,
            &patches(),
            &PlaybackLimits::DEFAULT,
            &alphabet(),
            &Tones::default(),
        );
        let built = TimedScore::build(&packed.expect("it packs"), RATE, Quality::Auto);
        let timed = TimedScore::new(built.expect("it is timed").bytes().to_vec()).expect("bytes");
        let breaths: Vec<_> = (0..timed.breaths())
            .filter_map(|k| timed.breath(k))
            .collect();
        let gains: Vec<_> = (breaths.iter())
            .flat_map(|b| timed.written(b).map(|n| n.gain).collect::<Vec<_>>())
            .collect();
        let mix: Vec<_> = breaths.iter().map(|b| b.mix).collect();
        let moves: Vec<_> = timed.mixes(&breaths[0]).map(|m| (m.start, m.end)).collect();
        assert!(breaths.iter().all(|b| timed.swells(b).next().is_none()));
        (gains, mix, moves)
    };
    let (gains, mix, moves) = told(&[]);
    let (p, f) = (gains[0], gains[1]);
    assert!(p < f);
    assert_eq!(gains, [p, f, f, p, f]);
    assert_eq!((mix, moves), (vec![-9.0, -14.0, -14.0], vec![]));
    let (gains, mix, moves) = told(&[0]);
    assert_eq!(gains, [p, f, p, f]);
    assert_eq!(
        (mix, moves),
        (vec![-9.0, -14.0], vec![(0.0, -5.0), (-5.0, -5.0)])
    );
}

/// A performer is told each note's times and its loudness, where it begins: not what a hairpin does
/// under it.
#[test]
fn a_performer_is_told_its_notes() {
    let of = |abc: &str, loud: f64| {
        let timed = timed(abc, WORDS, &Playback::default().network("1", "x"));
        let breath = timed.breath(0).expect("one");
        let networks = timed.networks().expect("they read");
        let gains: Vec<_> = timed.written(&breath).map(|n| n.gain as f32).collect();
        let usual = Usual { loud, swing: 0.0 };
        let words = timed.words(&networks, &speech(), &breath);
        (timed.told(&networks, &words, &breath, usual), gains)
    };
    let (told, gains) = of("z C/ !f!E|\nw: ma a", -4.0);
    let times: Vec<_> = told.iter().map(|t| (t.note.on, t.note.key)).collect();
    // From the m in front of the first beat, which has half of the second there, and from where the second
    // vowel is glided to.
    assert_eq!(times, [(-0.32, 60.0), (0.52, 64.0)]);
    assert_eq!(told[0].note.off, told[1].note.on);
    assert_eq!(told[0].loud, gains[0] + 4.0);
    let (told, gains) = of("!p!!<(!C4!<)!|!f!z4|\nw: a", 0.0);
    assert_eq!(told[0].loud, gains[0]);
    // A hairpin that begins with the next note is not this one's.
    let (told, gains) = of("!p!C/4 !f!!>(!E4!>)! z|\nw: a a", 0.0);
    assert_eq!(told[0].loud, gains[0]);
    // Half of the breath's time is written as loud as that or louder.
    assert_eq!(told::loud(&told), told[1].loud);
}

/// Each note's loudness is over the breath's middle one and no more than 12 dB off, its neighbours' with
/// it, and only a note of a second and more swings.
#[test]
fn a_performer_is_told_of_the_marks() {
    let told = |(off, loud): (f32, f32)| Told {
        note: ascmearc_neural::Note {
            on: 0.0,
            off,
            key: 60.0,
        },
        loud,
        vibrato: 1.0,
        tone: None,
    };
    let all = [(0.5, -8.0), (1.0, -4.0), (0.99, 0.0), (2.0, 20.0)].map(told);
    // Between -4 and 0 dB.
    let (a, b, c, d) = (-0.75, -0.25, 0.25, 1.5);
    let wanted = [
        [a, 1.0, 0.0, 0.0, 0.0, a, b, c],
        [b, 1.0, 0.0, 0.625, 1.0, a, c, d],
        [c, 1.0, 0.0, 0.0, 0.0, b, d, c],
        [d, 1.0, 0.0, 0.625, 1.0, c, d, d],
    ];
    assert_eq!(told::marks(&all, 5.0), wanted);
    assert!(told::marks(&[], 5.0).is_empty());
}

/// The course holds each note's loudness but for 0.12 s at its ends, where it goes to the next one's,
/// over a rest too; a short note counts in its middle, and a held one goes as its hairpin does.
#[test]
fn the_course_of_a_breath_is_what_is_written() {
    let timed = timed(
        "!p!C !f!E/4 !p!!<(!G2!<)! !f!A/|\nw: a a a a",
        WORDS,
        &Playback::default().network("1", "x"),
    );
    let breath = timed.breath(0).expect("one");
    let networks = timed.networks().expect("they read");
    let usual = Usual {
        loud: -4.0,
        swing: 2.0,
    };
    let mut told = timed.told(
        &networks,
        &timed.words(&networks, &speech(), &breath),
        &breath,
        usual,
    );
    let gains: Vec<f64> = timed.written(&breath).map(|n| n.gain).collect();
    let (p, f) = (gains[0], gains[1]);
    assert_eq!(gains, [p, f, p, f]);
    // A rest inside the breath: the first note ends before the next begins.
    told[0].note.off -= 0.2;
    let course = timed.course(&breath, &told, usual);
    let middle = f64::from(told::loud(&told)) - 4.0;
    let [first, short, held, last] = [0, 1, 2, 3].map(|k| told[k].note);
    // The hairpin is where it is written, from 1.25 s for 2.
    let swell = |at: f32| (at, p + (f - p) * (f64::from(at) - 1.25) / 2.0);
    let wanted = [
        (first.on + 0.12, p),
        (first.off - 0.12, p),
        ((short.on + short.off) / 2.0, f),
        swell(held.on + 0.12),
        swell(held.off - 0.12),
        (last.on + 0.12, f),
        (last.off - 0.12, f),
    ];
    assert_eq!(course.len(), wanted.len(), "{course:?}");
    for ([at, db], (t, gain)) in course.iter().zip(wanted) {
        assert!((at - t).abs() < 1e-4, "{course:?}");
        assert!(
            (f64::from(*db) - (gain - middle)).abs() < 1e-3,
            "{course:?}"
        );
    }
}

/// With words a note begins where the voice leaves for it, the first with its first consonant that
/// has a voice, and the last ends with the last that has one; its loudness is still the written
/// note's.
#[test]
fn a_performers_notes_are_as_the_voice_meets_them() {
    let of = |abc: &str| {
        let timed = timed(abc, WORDS, &Playback::default().network("1", "x"));
        let networks = timed.networks().expect("they read");
        let breath = timed.breath(0).expect("one");
        let words = timed.words(&networks, &speech(), &breath);
        let told = timed.told(&networks, &words, &breath, Usual::default());
        let written: Vec<_> = timed.written(&breath).collect();
        (told, written, words, words_of(&timed, &breath))
    };
    let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} {b}");
    let (told, written, words, said) = of("z C E C z3|\nw: tma mi tam");
    let beat = |k: usize| written[k].from as f32 / RATE as f32;
    assert_eq!(said, "t m a m i t a m");
    // The t is sung first, and has no voice.
    near(told[0].note.on, words.said[1].from);
    near(words.said[1].to, beat(0));
    // It rises late in the time in which the m is said, and falls early in the t's: the networks', not the piece's.
    let long = |k: usize| words.said[k].to - words.said[k].from;
    assert!(long(3) > 0.2 && long(5) > 0.2);
    near(told[1].note.on, beat(1) - 0.3 * long(3));
    near(told[2].note.on, beat(2) - 0.7 * long(5));
    assert_eq!(told[0].note.off, told[1].note.on);
    let end = words.end().expect("one");
    assert!(end > written[2].to as f32 / RATE as f32 + 0.05);
    near(told[2].note.off, end - 0.02);
    // One with no voice shuts it off.
    let (told, _, words, _) = of("C z3|\nw: at");
    near(told[0].note.off, words.said[1].from + 0.03);
}

/// The signs of a breath's words as they are said.
fn words_of(timed: &TimedScore<Vec<u8>>, breath: &crate::networks::Breath) -> String {
    let networks = timed.networks().expect("they read");
    let words = timed.words(&networks, &speech(), breath);
    let signs: Vec<_> = words.said.iter().map(|said| said.sign.ipa()).collect();
    signs.join(" ")
}

/// Each vowel is on its note's beat and shares the time to the next one's with what is said between; the
/// first consonants have the rest before them, and the last vowel and its own go on into the rest after them.
#[test]
fn a_vowel_is_on_its_beat() {
    let of = |abc: &str, k: u32| {
        let timed = timed(abc, WORDS, &Playback::default().network("1", "x"));
        let networks = timed.networks().expect("they read");
        let breath = timed.breath(k).expect("one");
        let words = timed.words(&networks, &speech(), &breath);
        let from = breath.at as f32 / RATE as f32;
        let all = words.said.iter().zip(words.sags(&networks));
        let all: Vec<_> = all
            .map(|(said, sag)| {
                let hundredths = |t: f32| (100.0 * (t + from)).round() as i32;
                let times = [hundredths(said.from), hundredths(said.to)];
                (said.sign.ipa(), times, said.strong, sag)
            })
            .collect();
        all
    };
    // The networks of these tests share evenly.
    let all = of("z C E2|\nw: ma \u{2c8}tim", 0);
    let wanted = [
        ("m", [60, 100], false, 0.0),
        ("a", [100, 150], false, 0.0),
        ("t", [150, 200], false, 1.5),
        ("i", [200, 297], true, 0.0),
        ("m", [297, 394], false, 0.0),
    ];
    assert_eq!(all, wanted);
    // A note that a syllable goes on over is the vowel's.
    let all = of("C E G z|\nw: a _ ma", 0);
    assert_eq!(all[0].1, [0, 100]);
    assert_eq!(all[1].1, [100, 200]);
    // With no rest before them the first consonants still come before their beat.
    let all = of("C2 !breath!E2|\nw: a ma", 1);
    assert_eq!((all[0].0, all[0].1[1]), ("m", 200));
    assert_eq!((all[1].0, all[1].1[0]), ("a", 200));
    // Nor does a short first vowel let the next one's consonant pass it, where its own goes on into it.
    let all = of("C2 z/8 E/32 E|\nw: a mtmta mi", 1);
    let signs: Vec<_> = all.iter().map(|said| said.0).collect();
    assert_eq!(signs, ["m", "t", "m", "t", "a", "m", "i"]);
}

/// An unstressed "-er" is one sound to the networks, on its note; before a vowel its r is one by itself.
#[test]
fn an_er_is_one_sound() {
    let mut ipa = alphabet();
    (ipa.sign[2].ipa, ipa.sign[4].ipa) = ("ə".into(), "r".into());
    let score = score(&format!("{HEAD}C E C E C z|\nw: ma tərt ma tə ra"), WORDS);
    let play = Playback::default().network("1", "x").language("two");
    let limits = PlaybackLimits::DEFAULT;
    let packed = pack_sung(&score, &play, &patches(), &limits, &ipa, &Tones::default());
    let built = TimedScore::build(&packed.expect("it packs"), RATE, Quality::Auto);
    let timed =
        TimedScore::new(built.expect("it is timed").bytes().to_vec()).expect("its bytes hold");
    let breath = timed.breath(0).expect("one");
    assert_eq!(words_of(&timed, &breath), "m a t ɐ t m a t ə r a");
    let networks = timed.networks().expect("they read");
    let words = timed.words(&networks, &speech(), &breath);
    assert!((words.said[3].from - 1.0).abs() < 1e-3, "on its beat");
    // The voice sings the piece's own vowel.
    assert_eq!(&*networks.signs[usize::from(words.signs[3])].ipa, "ə");
}

/// The r after its syllable's vowel is heard over a word's edge: before a vowel as an r by itself, else as the
/// beat at the end of "-er".
#[test]
fn an_r_is_heard_before_the_next_words_vowel() {
    let mut ipa = alphabet();
    (ipa.sign[2].ipa, ipa.sign[4].ipa) = ("ə".into(), "r".into());
    ipa.sign[4].after = Some("ɾ".into());
    let one = Sign {
        ipa: "ɾ".into(),
        after: None,
        ..ipa.sign[4].clone()
    };
    ipa.sign.push(one);
    let score = score(&format!("{HEAD}C E C E z|\nw: mər a mər ma"), WORDS);
    let play = Playback::default().network("1", "x").language("two");
    let limits = PlaybackLimits::DEFAULT;
    let packed = pack_sung(&score, &play, &patches(), &limits, &ipa, &Tones::default());
    let built = TimedScore::build(&packed.expect("it packs"), RATE, Quality::Auto);
    let timed =
        TimedScore::new(built.expect("it is timed").bytes().to_vec()).expect("its bytes hold");
    let breath = timed.breath(0).expect("one");
    assert_eq!(words_of(&timed, &breath), "m ə ɾ a m ɐ m a");
    let networks = timed.networks().expect("they read");
    let said = timed.words(&networks, &speech(), &breath).said;
    let of = |ipa| ascmearc_neural::Sign::of(ipa).expect("a sign");
    assert_eq!(said[2].sign, of("ɾ"));
    assert_eq!(Some(said[5].sign), of("ə").with(of("ɾ").closes()));
}

/// A sign that no singer's network heard is refused, and not left out.
#[test]
fn a_sound_that_nobody_learned_is_refused() {
    let mut ipa = alphabet();
    ipa.sign[4].ipa = "ħ".into();
    let score = score(&format!("{HEAD}C2 C z|\nw: a ħa"), WORDS);
    let play = Playback::default().network("1", "x").language("two");
    let limits = PlaybackLimits::DEFAULT;
    let packed = pack_sung(&score, &play, &patches(), &limits, &ipa, &Tones::default());
    let why = packed.expect_err("nobody says it").to_string();
    assert!(why.contains("has learned to say \"ħ\""), "{why}");
}

/// An instrument's breath, or a hum, has notes and nothing else.
#[test]
fn a_breath_without_words_is_its_notes() {
    let timed = timed("z !f!C2 z|", ONE, &Playback::default().network("1", "x"));
    let networks = timed.networks().expect("they read");
    let breath = timed.breath(0).expect("one");
    let words = timed.words(&networks, &speech(), &breath);
    assert_eq!(words, Words::default());
    let told = timed.told(&networks, &words, &breath, Usual::default());
    let end = breath.length as f32 / RATE as f32;
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].note.on, told[0].note.off), (0.0, end));
    assert!(timed.vowels(&networks, &words, 50).is_empty());
}

/// The voice's vowels are the breath's, frame by frame, in the voice's own order.
#[test]
fn a_voice_is_told_its_vowels() {
    let vowels = |abc: &str, perf: &str| {
        let timed = timed(abc, perf, &Playback::default().network("1", "x"));
        let networks = timed.networks().expect("they read");
        let breath = timed.breath(0).expect("one");
        let end = breath.length as usize * 200 / RATE as usize;
        let words = timed.words(&networks, &speech(), &breath);
        let frames = timed.vowels(&networks, &words, end + 40);
        (frames, end)
    };
    let (frames, end) = vowels("C E z2|\nw: a i", WORDS);
    let (ah, ee) = ([1.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!((frames[0], frames[150], frames[end - 10]), (ah, ah, ee));
    // The mouth relaxes to its weak vowel, here the "a", from just before the end on.
    assert!(frames[end][0] > 0.0 && frames[end][0] < 0.2);
    assert_eq!((frames.len(), frames[end + 39]), (end + 40, ah));
    let whole = |f: &[f32; 5]| (f.iter().sum::<f32>() - 1.0).abs() < 1e-5;
    assert!(frames.iter().all(whole));
    assert!(vowels("C E z2|", ONE).0.is_empty());
}

/// The last note ends where it is written, though its consonant goes on, slid into or not.
#[test]
fn a_last_note_ends_as_it_is_written() {
    let last = |abc: &str| {
        let timed = timed(abc, WORDS, &Playback::default().network("1", "x"));
        let breath = timed.breath(0).expect("one");
        let note = timed.written(&breath).last().expect("one");
        assert!(note.to < breath.length as i64);
        (note.to, note.key)
    };
    assert_eq!(last("C D z2|\nw: a am"), last("C !slide!D z2|\nw: a am"));
}

/// A score made in code whose ids are not its notes' places.
#[test]
fn a_score_of_odd_ids_is_refused() {
    let whole = score(&format!("{HEAD}(CD)|\nw: a a"), WORDS);
    for change in [
        |s: &mut Score| s.notes[0].id = 9,
        |s: &mut Score| s.notes[0].channel = 9,
        |s: &mut Score| s.note_ramps[0].note = 9,
        |s: &mut Score| s.words[0].note = 9,
        |s: &mut Score| s.marks[0].note = 9,
    ] {
        for play in [on(&whole, "sine"), Playback::default().network("1", "x")] {
            let mut score = whole.clone();
            change(&mut score);
            let packed = pack_sung(
                &score,
                &play,
                &patches(),
                &PlaybackLimits::DEFAULT,
                &alphabet(),
                &Tones::default(),
            );
            assert!(matches!(packed, Err(Refusal::Pack(_))), "{packed:?}");
        }
    }
}

/// Where a note begins and ends, in seconds from its breath's beginning, and its key.
type Placed = (f64, f64, f64);

/// The breaths of a voice with no words: where each begins, in seconds, and its notes.
fn passages(abc: &str, perf: &str) -> Vec<(f64, Vec<Placed>)> {
    let timed = timed(abc, perf, &Playback::default().network("1", "x"));
    let seconds = |samples: i64| samples as f64 / f64::from(RATE);
    let one = |k| {
        let breath = timed.breath(k).expect("one");
        assert_eq!(timed.sounds(&breath).count(), 0);
        let notes = timed.written(&breath);
        let notes: Vec<_> = notes
            .map(|n| (seconds(n.from), seconds(n.to), n.key))
            .collect();
        assert_eq!(
            notes.last().map(|n| n.1),
            Some(seconds(breath.length as i64))
        );
        (seconds(breath.at), notes)
    };
    (0..timed.breaths()).map(one).collect()
}

/// `passages`, each as its place and its keys, of those together the highest first.
fn keys(abc: &str) -> Vec<(f64, Vec<f64>)> {
    let keys = |notes: Vec<Placed>| notes.iter().map(|n| n.2).collect();
    let all = passages(abc, &format!("{ONE}gate = \"1\"\n")).into_iter();
    let mut all: Vec<(f64, Vec<f64>)> = all.map(|(at, notes)| (at, keys(notes))).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1[0].total_cmp(&a.1[0])));
    all
}

/// A voice with no words goes on over its short rests in one breath, its notes as they are written,
/// each with its own end; a rest of more than half a second begins another.
#[test]
fn a_voice_with_no_words_plays_by_passages() {
    let gated = passages("C D z/4 E z3/4 F|", &format!("{ONE}gate = \"3/4\"\n"));
    let first = vec![(0.0, 0.75, 60.0), (1.0, 1.75, 62.0), (2.25, 3.0, 64.0)];
    assert_eq!(gated, [(0.0, first), (4.0, vec![(0.0, 0.75, 65.0)])]);
    // It rests half a second, and a little more.
    assert_eq!(keys("C z/2 D|"), [(0.0, vec![60.0, 62.0])]);
    assert_eq!(keys("C z5/8 D|").len(), 2);
    // From 2/3 s to 7/6 s it is half a second too.
    assert_eq!(keys("C2/3 z/2 D|").len(), 1);
    // The first still sounds a 64th of a second, and a 32nd.
    let over = |long: &str, rest: &str| {
        passages(
            &format!("C{long} z{rest} & z D z2|"),
            &format!("{ONE}gate = \"1\"\n"),
        )
    };
    let both = vec![(0.0, 1.0, 60.0), (1.0, 2.0, 62.0)];
    assert_eq!(over("65/64", "191/64"), [(0.0, both)]);
    assert_eq!(over("33/32", "95/32").len(), 2);
}

/// Where the mix moves another passage begins, for a breath has one place in it.
#[test]
fn a_seam_parts_a_passage() {
    let piece = |abc: &str, trim: i32| {
        score(
            &format!("{HEAD}{abc}"),
            &format!("[piece]\ngain = {trim}\n{ONE}"),
        )
    };
    let parts = |trim: i32, tied: &[u16]| {
        let seam = Seam {
            leave: Time::WHOLE,
            enter: Time::ZERO,
            same: vec![(0, 0)],
            tied: tied.to_vec(),
        };
        let second = piece("D2 E2|", trim);
        let score = piece("C2 D2|", -9).join(&second, &seam);
        let score = score.expect("they join");
        let notes: Vec<_> = score.notes.iter().collect();
        let all = crate::passages::breaths(&score, &notes, &[]).expect("they are in the piece");
        all.iter().map(|p| p.notes.len()).collect::<Vec<_>>()
    };
    assert_eq!(parts(-9, &[]), [4]);
    assert_eq!(parts(-14, &[]), [2, 2]);
    // The tied note goes from one to the other.
    assert_eq!(parts(-14, &[0]), [2, 1]);
}

/// A chord is parted from the top, and the lines go on with the least movement: who is free takes what
/// is near, and one who holds a note keeps it.
#[test]
fn a_chord_is_parted_among_lines() {
    let both = [(0.0, vec![72.0, 71.0]), (0.0, vec![60.0, 62.0])];
    assert_eq!(keys("[Cc] [DB] z2|"), both);
    // One note after two: the nearer line's; of two as near, the upper one's.
    assert_eq!(
        keys("[Cc] D z2|"),
        [(0.0, vec![72.0]), (0.0, vec![60.0, 62.0])]
    );
    assert_eq!(
        keys("[Cc] ^F z2|"),
        [(0.0, vec![72.0, 66.0]), (0.0, vec![60.0])]
    );
    // The upper one still sounds.
    assert_eq!(
        keys("[Cc2] B z2|"),
        [(0.0, vec![72.0]), (0.0, vec![60.0, 71.0])]
    );
    // Two notes, and of three lines the first is far.
    let three = [
        (0.0, vec![72.0]),
        (0.0, vec![67.0, 65.0]),
        (0.0, vec![60.0, 59.0]),
    ];
    assert_eq!(keys("[CGc] [B,F] z2|"), three);
}

/// One of more than a minute is parted near its middle at the longest rest there, or behind its longest
/// note, or else at its middle.
#[test]
fn a_long_passage_is_parted() {
    let places = |abc: &str| {
        keys(abc)
            .iter()
            .map(|p| (p.0, p.1.len()))
            .collect::<Vec<_>>()
    };
    let bars = |count: usize| "CDEF|".repeat(count);
    assert_eq!(places(&bars(15)), [(0.0, 60)]);
    assert_eq!(places(&bars(16)), [(0.0, 32), (32.0, 32)]);
    assert_eq!(
        places(&format!("{}C3/4z/4DEF|{}", bars(8), bars(8))),
        [(0.0, 33), (33.0, 35)]
    );
    assert_eq!(
        places(&format!("{}C2 DE|{}", bars(8), bars(8))),
        [(0.0, 33), (34.0, 34)]
    );
}

/// What the synth plays beside a network is what it plays without it, to the bit, and is counted
/// so; a piece with no synth at all is silence to it.
#[test]
fn the_synth_plays_its_own_voices_alone() {
    let one = "V:1\nCDEF|GABc|\n";
    let both = format!("V:2\nc4|z4|\n{one}V:3\nz2 e2|e4|\n");
    let score = |abc: &str| {
        let voices = ["1", "2", "3"]
            .into_iter()
            .filter(|v| abc.contains(&format!("V:{v}")));
        let perf: String = voices
            .map(|v| format!("[[voice]]\nid = \"{v}\"\n"))
            .collect();
        score(&format!("{HEAD}{abc}"), &perf)
    };
    let limits = PlaybackLimits::DEFAULT;
    let packed = |abc: &str, play: &Playback| {
        pack(&score(abc), play, &patches(), &limits).expect("it packs")
    };
    let sound = |bytes: &[u8]| {
        render(bytes, (48_000, Quality::Auto), &[512], 9 * 48_000).expect("it plays")
    };
    let play = Playback::default()
        .network("2", "x")
        .voice("1", "sine")
        .network("3", "x");
    let mixed = packed(&both, &play);
    let alone = packed(one, &on(&score(one), "sine"));
    let read = |bytes: &[u8]| PackedPiece::read(bytes).expect("it reads");
    let (a, b) = (read(&mixed), read(&alone));
    assert_eq!((a.peak, a.costs), (b.peak, b.costs));
    assert_eq!((a.played, a.notes.len()), (8, 10));
    assert_eq!(a.networks.names, ["x"]);
    // The seed of a synth's note is still that of its id in the score.
    let ids = score(&both).notes;
    let seeds = ids.iter().filter(|n| n.channel == 1);
    let seeds = seeds.map(|n| ascmearc_synth::slot::seed("sine", n.id));
    assert!((a.notes[..a.played].iter().map(|n| n.seed)).eq(seeds));
    assert!(sound(&alone).iter().any(|x| *x != 0.0));
    let silent = packed(one, &Playback::default().network("1", "x"));
    assert!(sound(&silent).iter().all(|x| *x == 0.0));
    assert!(sound(&mixed) == sound(&alone));
}

/// A network that one voice gets redraws no other voice's performance, though it moves the others' numbers.
#[test]
fn a_network_more_redraws_nobody_else() {
    let abc = format!("{HEAD}V:1\n[CE]2 [DF]2|z4|\nV:2\nc4|z2 [ce]2|\n");
    let score = score(&abc, "[[voice]]\nid = \"1\"\n[[voice]]\nid = \"2\"\n");
    let of_two = |play: &Playback| -> (u16, Vec<u64>) {
        let limits = PlaybackLimits::DEFAULT;
        let bytes = pack(&score, play, &patches(), &limits).expect("it packs");
        let piece = PackedPiece::read(&bytes).expect("it reads");
        let mut own = piece.notes.iter().filter(|n| n.channel == 1);
        let seeds = own.clone().map(|n| n.seed).collect();
        (own.next_back().expect("a breath").by, seeds)
    };
    let singer = Playback::default().network("2", "singer");
    let alone = of_two(&singer.clone().voice("1", "sine"));
    let beside = of_two(&singer.network("1", "oboe"));
    assert_eq!((alone.0, beside.0), (0, 1));
    assert_eq!(alone.1, beside.1);
    // And each breath of a voice, and each line of a chord, has a seed of its own.
    let mut own = alone.1;
    assert_eq!(own.len(), 3);
    own.sort_unstable();
    own.dedup();
    assert_eq!(own.len(), 3);
}

/// A loop's lead and its body are split among the breaths as among the notes.
#[test]
fn a_loop_begins_among_the_breaths_too() {
    let perf = format!("[loop]\nfrom = \"2\"\nrest = \"0\"\n{ONE}");
    let timed = timed("CDEF|GABc|", &perf, &Playback::default().network("1", "x"));
    assert_eq!((timed.breaths(), timed.breaths_body()), (2, 1));
    let first = timed.breath(1).expect("the body's first");
    assert_eq!((first.at, timed.loop_start()), (0, 32000));
}

/// A network has a name, and goes before a patch, which plays where there are no networks.
#[test]
fn a_voice_has_one_player() {
    let score = score(&format!("{HEAD}C|"), ONE);
    let refused = |play: &Playback| pack(&score, play, &patches(), &PlaybackLimits::DEFAULT).err();
    let mut both = Playback::default().voice("1", "sine");
    let network = Playback::default().network("1", "x").voice[0].clone();
    let mut entry = both.voice[0].get_ref().clone();
    entry.network.clone_from(&network.get_ref().network);
    both.voice[0] = ascmearc_score::perform::file::Spanned::new(0..0, entry);
    let long = "x".repeat(NAME + 1);
    for name in ["", &long] {
        let play = Playback::default().network("1", name);
        assert_eq!(refused(&play), Some(Refusal::NoPlayer { voice: 0 }));
    }
    let bytes = |play: &Playback| {
        pack(&score, play, &patches(), &PlaybackLimits::DEFAULT).expect("it is packed")
    };
    let (sine, x) = (
        Playback::default().voice("1", "sine"),
        Playback::default().network("1", "x"),
    );
    assert_eq!(bytes(&both), bytes(&x));
    let by_patches = |play: &Playback| play.by_patches().map(|play| bytes(&play));
    assert_eq!(by_patches(&both), Some(bytes(&sine)));
    // One that names none is silent there.
    assert_eq!(by_patches(&x), Some(bytes(&x)));
    assert_eq!(by_patches(&sine), None);
}

/// An instrument plays a singer's line where there are no networks, and nowhere else.
#[test]
fn an_instrument_stands_in_for_a_singer() {
    let sung = score(&format!("{HEAD}CD|\nw: a ma\n"), WORDS);
    assert!(!sung.words.is_empty());
    let mut both = Playback::default().voice("1", "sine").language("one");
    let mut entry = both.voice[0].get_ref().clone();
    entry.network = Some(Spanned::new(0..0, "x".into()));
    both.voice[0] = Spanned::new(0..0, entry);
    let packed = |play: &Playback| {
        pack_sung(
            &sung,
            play,
            &patches(),
            &PlaybackLimits::DEFAULT,
            &alphabet(),
            &Tones::default(),
        )
    };
    let alone = Playback::default().voice("1", "sine").language("one");
    assert_eq!(
        packed(&alone),
        Err(Refusal::NoSinger { channel: 0 }),
        "by itself it is a mistake"
    );
    let stands_in = packed(&both.by_patches().expect("it names a network")).expect("packed");
    let stands_in = PackedPiece::read(&stands_in).expect("read");
    assert_eq!(
        (stands_in.played, stands_in.notes.len()),
        (1, 1),
        "a breath is a note"
    );
}

/// What a patch falls short of is made up on the patch alone, and is no other than the score's own gain.
#[test]
fn only_a_patch_plays_louder() {
    let packed = |gain: &str, play: &Playback| {
        let score = score(&format!("{HEAD}CD|"), &format!("{ONE}{gain}\n"));
        pack(&score, play, &patches(), &PlaybackLimits::DEFAULT).expect("it is packed")
    };
    let louder = |mut play: Playback| {
        let mut entry = play.voice[0].get_ref().clone();
        entry.louder = Fixed::int(9);
        play.voice[0] = Spanned::new(0..0, entry);
        play
    };
    let sine = Playback::default().voice("1", "sine");
    let x = Playback::default().network("1", "x");
    assert_eq!(
        packed("gain = 2", &louder(sine.clone())),
        packed("gain = 11", &sine)
    );
    assert_ne!(
        packed("gain = 2", &louder(sine.clone())),
        packed("gain = 2", &sine)
    );
    assert_eq!(
        packed("gain = 2", &louder(x.clone())),
        packed("gain = 2", &x)
    );
}

/// A sign as a piece has it.
fn spoken(sign: &Sign) -> Spoken {
    Spoken {
        ipa: sign.ipa.clone(),
        hold: sign.hold,
        sag: sign.sag,
        vowel: sign.vowel,
    }
}

/// The first of the signs is the one the mouth relaxes to, so bytes with another there are damaged.
#[test]
fn a_mouth_relaxes_to_a_vowel() {
    let [vowel, consonant] = [0, 1].map(|k| spoken(&alphabet().sign[k]));
    let read = |signs: Vec<Spoken>| {
        let networks = Networks {
            signs,
            ..Networks::default()
        };
        let mut out = Out::default();
        networks.write(&mut out);
        Networks::read(&mut In::at(&out.0, 0)).map(|_| ())
    };
    assert_eq!(read(vec![vowel.clone(), consonant.clone()]), Ok(()));
    assert!(read(vec![consonant, vowel]).is_err());
}

/// Vowels have beats and consonants none, by the piece and by the networks alike: a sign that is one to the table
/// and the other to them is refused, in a file and in a packed piece.
#[test]
fn a_sign_is_a_vowel_to_the_networks_too() {
    let score = score(&format!("{HEAD}C2 C z|\nw: a oa"), WORDS);
    let play = Playback::default().network("1", "x").language("two");
    for (row, ipa, wrong) in [(4, "o", "is a vowel"), (2, "s", "is no vowel")] {
        let mut table = alphabet();
        table.sign[row].ipa = ipa.into();
        let networks = Networks {
            signs: vec![spoken(&table.sign[0]), spoken(&table.sign[row])],
            ..Networks::default()
        };
        let mut out = Out::default();
        networks.write(&mut out);
        let read = Networks::read(&mut In::at(&out.0, 0)).map(|_| ());
        let why = read.expect_err("it is not as they know it").to_string();
        assert!(why.contains(&format!("\"{ipa}\" {wrong}")), "{why}");
        if ipa == "o" {
            let limits = PlaybackLimits::DEFAULT;
            let packed = pack_sung(
                &score,
                &play,
                &patches(),
                &limits,
                &table,
                &Tones::default(),
            );
            let why = packed.expect_err("nor here").to_string();
            assert!(why.contains(&format!("\"{ipa}\" {wrong}")), "{why}");
        }
    }
}

/// However many consonants begin a breath after a long rest, none sounds before a stream looks for it.
#[test]
fn a_breath_begins_no_sooner_than_it_is_looked_for() {
    let timed = timed(
        "z4|z4|C4|\nw: ʃtʃtʃta",
        WORDS,
        &Playback::default().network("1", "x"),
    );
    let networks = timed.networks().expect("they read");
    let breath = timed.breath(0).expect("one");
    let words = timed.words(&networks, &speech(), &breath);
    let [first, vowel] = [words.said[0], words.said[words.said.len() - 1]];
    assert!(vowel.sign.is_vowel() && words.said.len() > 5);
    let before = vowel.from - first.from;
    assert!((before - (LEAD as f32 - 0.1)).abs() < 1e-3, "{before}");
}

/// What a mark is to a player, and what a performer is told for it: straight between the marks, the ends held.
const DYNAMICS: Dynamics = Dynamics([
    [-13.0, -9.5, -15.0],
    [-10.5, -7.0, -10.0],
    [-4.8, 0.0, -1.0],
    [-1.0, 10.5, 15.0],
    [2.0, 13.0, 17.0],
]);

/// The gains are the lessons' own numbers for these marks.
#[test]
fn marks_are_told_as_real_dynamics_and_the_sound_is_brought_back() {
    let usual = Usual {
        loud: -4.0,
        swing: 0.0,
    };
    let told = |mark: f32| Told {
        note: ascmearc_neural::Note {
            on: 0.0,
            off: 1.0,
            key: 60.0,
        },
        loud: mark + 4.0,
        vibrato: 1.0,
        tone: None,
    };
    let marks = [-14.0, -10.0, -4.8, -2.0, 4.0];
    let (each, manner) = DYNAMICS.told(&marks.map(told), usual);
    for (k, (each, wanted)) in
        (each.iter().zip([-15.0, -9.210526, -1.0, 10.789474, 17.0])).enumerate()
    {
        assert!((each - wanted).abs() < 1e-4, "{each} for {wanted}");
        let next = manner.get(k + 1).unwrap_or(&manner[k])[0];
        assert_eq!(manner[k], [each / 10.0, next]);
    }
    let gains = marks.map(|mark| f64::from(mark) - DYNAMICS.real(f64::from(mark)));
    for (gain, wanted) in gains.iter().zip([-4.5, -3.614035, -4.8, -9.736842, -9.0]) {
        assert!((gain - wanted).abs() < 1e-4, "{gains:?}");
    }
}

/// Under a hairpin the performance goes as a real player's would, and the sound is brought back from there, so
/// that both together are what is written; without one, each note's gain holds in its middle.
#[test]
fn real_dynamics_and_their_way_back_are_what_is_written() {
    let timed = timed(
        "!p!C !f!E/4 !p!!<(!G2!<)! !f!A/|\nw: a a a a",
        WORDS,
        &Playback::default().network("1", "x"),
    );
    let breath = timed.breath(0).expect("one");
    let networks = timed.networks().expect("they read");
    let usual = Usual {
        loud: -4.0,
        swing: 0.0,
    };
    let told = timed.told(
        &networks,
        &timed.words(&networks, &speech(), &breath),
        &breath,
        usual,
    );
    let gains: Vec<f64> = timed.written(&breath).map(|n| n.gain).collect();
    let [course, back] = timed.real(&breath, &told, (&DYNAMICS, usual));
    let written = timed.course(&breath, &told, usual);
    let middle = f64::from(told::loud(&told)) + usual.loud;
    // Two points for a long note, one for a short; the third note has the hairpin.
    assert_eq!((course.len(), back.len()), (7, 5));
    for ((course, written), own) in course.iter().zip(&written).zip([0, 0, 1, 2, 2, 3, 3]) {
        assert_eq!(course[0], written[0]);
        let now = f64::from(written[1]) + middle;
        let goes = DYNAMICS.real(now) - DYNAMICS.real(gains[own]);
        assert!((f64::from(course[1]) - goes).abs() < 1e-3, "{course:?}");
        if own == 2 {
            assert!(goes > 0.0, "the hairpin");
            let back = back
                .iter()
                .find(|back| back[0] == course[0])
                .expect("a point");
            let all = DYNAMICS.real(gains[own]) + f64::from(course[1] + back[1]);
            assert!((all - (now - usual.loud)).abs() < 1e-3, "{all} for {now}");
        }
    }
    let first = told[0].note;
    let gain = gains[0] - DYNAMICS.real(gains[0]) - usual.loud;
    assert_eq!(back[0], [(first.on + first.off) / 2.0, gain as f32]);
}

/// The score alone says how loud its notes are sung and played: no gain of a performance changes what a
/// performer is told, and all of them are the mix's.
#[test]
fn no_gain_of_a_performance_is_told() {
    let play = Playback::default().network("1", "x");
    let of = |abc: &str, perf: &str| {
        let timed = timed(abc, perf, &play);
        let networks = timed.networks().expect("they read");
        let usual = Usual {
            loud: -4.0,
            swing: 0.0,
        };
        let breaths = (0..timed.breaths()).filter_map(|k| timed.breath(k));
        let (mut told, mut mix) = (Vec::new(), Vec::new());
        for breath in breaths {
            let words = timed.words(&networks, &speech(), &breath);
            told.extend(timed.told(&networks, &words, &breath, usual));
            mix.push(breath.mix as f32);
            mix.extend(timed.mixes(&breath).map(|m| (breath.mix + m.end) as f32));
        }
        (told.iter().map(|t| t.loud).collect::<Vec<_>>(), mix)
    };
    let expression = |at: &str, db: f32| {
        let of = "[[expression]]\nword = \"ours\"\nvoices = [\"1\"]\n";
        format!("{of}at = \"{at}\"\ngain = {db}\n")
    };
    let gains = format!("{}{}", expression("1:2", 8.0), expression("1:4", -3.0));
    let abc = "!p!C !<(!D E!<)! !f!F|\nw: a a a a";
    let (told, _) = of(abc, WORDS);
    let (same, mix) = of(
        abc,
        &format!("[piece]\ngain = 5\n{WORDS}gain = -7.0\n{gains}"),
    );
    assert_eq!(told, same);
    // The voice's and the piece's are 2 dB less together.
    assert_eq!(mix, [-2.0, -2.0, 6.0, 6.0, -5.0]);
    let abc = "!p!C D z2|!f!E4|";
    let (told, _) = of(abc, ONE);
    let (same, mix) = of(abc, &format!("{ONE}gain = -7.0\n{}", expression("2", 8.0)));
    assert_eq!((told, mix), (same, vec![-7.0, 1.0]));
}
