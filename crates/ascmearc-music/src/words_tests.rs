//! Words read and laid out in time.

use ascmearc_score::score::NoteParam;
use ascmearc_score::time::Time;
use ascmearc_synth::Phone;
use ascmearc_synth::sound::{Part, Singer, Vowel, VowelRow, Wave};

use crate::packed::{ONE, PackedPiece, PlaybackLimits, RampParam, pack_sung};
use crate::playback::Refusal;
use crate::quick::Quick;
use crate::render::render;
use crate::test_support::{on, patches, score};
use crate::timed::Quality;
use crate::tones::Tones;
use crate::words::{Alphabet, Language, Mix, Mouth, Sign, lay};

/// The vowels "a", "e", "ə", and the end of a diphthong "e̯" (0.1 s); the consonants "m" (0.08 s), "l"
/// and "l̥" (0.04 s), "t", "d", and "ʔ" (0.06 s), and "r" (0.04 s, rolled 0.1).
fn alphabet() -> Alphabet {
    let vowel = |ipa: &str, hold, mix| Sign {
        ipa: ipa.into(),
        hold,
        vowel: Some(mix),
        ..Sign::default()
    };
    let consonant = |ipa: &str, hold, place| Sign {
        ipa: ipa.into(),
        hold,
        consonant: Phone {
            mouth: [[place, 0.0, 6.0]; 5],
            into: 0.03,
            out: 0.03,
            shut: 0.01,
            ..Phone::default()
        },
        ..Sign::default()
    };
    // A stop that loses `loss` dB: one with a voice, or one without.
    let stop = |ipa: &str, loss| {
        let mut sign = consonant(ipa, 0.06, 500.0);
        (sign.consonant.mouth[0][2], sign.consonant.burst) = (loss, 0.01);
        sign
    };
    let none = Mix::default();
    let formants = [[500.0, 0.0, 80.0]; 5];
    Alphabet {
        language: [("one".into(), Default::default())].into(),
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
        clear: [0.0, -8.0, -14.0, -20.0, -18.0],
        weak: "ə".into(),
        sign: vec![
            vowel("a", 0.0, Mix { ah: 1.0, ..none }),
            vowel("e", 0.0, Mix { eh: 1.0, ..none }),
            vowel("e̯", 0.1, Mix { eh: 1.0, ..none }),
            consonant("m", 0.08, 300.0),
            consonant("l", 0.04, 400.0),
            stop("t", 70.0),
            stop("d", 14.0),
            {
                let mut sign = stop("ʔ", 70.0);
                sign.consonant.burst = 0.0;
                sign
            },
            {
                let mut sign = consonant("l̥", 0.04, 400.0);
                sign.consonant.breath = [-10.0, 1.0];
                sign
            },
            Sign {
                rolled: Some("rː".into()),
                ..consonant("r", 0.04, 600.0)
            },
            consonant("rː", 0.1, 600.0),
            vowel("ə", 0.0, Mix { eh: 1.0, ..none }),
        ],
        vowels: [Vowel::Ah, Vowel::Eh]
            .map(|vowel| VowelRow {
                part: Part::Alto,
                vowel,
                formants,
            })
            .into(),
    }
}

/// `body` at 60 quarters a minute, sung by an alto on a sine.
fn sung(body: &str) -> Result<PackedPiece, Refusal> {
    sung_on(body, 500.0)
}

/// The same, the singer's own vowel's formants at `hertz`.
fn sung_on(body: &str, hertz: f64) -> Result<PackedPiece, Refusal> {
    let abc = format!("X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n{body}\n");
    let score = score(
        &abc,
        "[[voice]]\nid = \"1\"\nwords = true\ngate = \"23/25\"\n",
    );
    let mut patches = patches();
    patches[0].layers[0].wave = Wave::Glottal;
    let mut singer = Singer::new(Part::Alto, Vowel::Ah);
    singer.formants = Some([[hertz, 0.0, 80.0]; 5]);
    singer.size = 0.8;
    patches[0].layers[0].singer = Some(Box::new(singer));
    let limits = PlaybackLimits::DEFAULT;
    pack_sung(
        &score,
        &on(&score, "sine").language("one"),
        &patches,
        &limits,
        &alphabet(),
        &Tones::default(),
    )
    .map(|bytes| PackedPiece::read(&bytes).expect("it reads"))
}

/// Timed and played: the same bits however it is cut, and not those of the same notes without words.
#[test]
fn a_sung_piece_plays() {
    let play = |piece: &PackedPiece, blocks: &[usize]| {
        let quality = (48_000, Quality::Auto);
        render(&piece.write(), quality, blocks, 96_000).expect("it plays")
    };
    let mut piece = sung("z/ C/ D/ C/ z2|\nw: ma lae̯ am").expect("it packs");
    let words = play(&piece, &[512]);
    assert!(words.iter().all(|x| x.is_finite()) && words.iter().any(|x| x.abs() > 0.001));
    assert!(words == play(&piece, &[1, 77, 256]));
    piece.ramps.retain(|r| !r.param.sung());
    assert!(words != play(&piece, &[512]));
}

/// The mouth stays as a breath's last consonant left it while the voice dies away: "at" is not "ate",
/// nor "am" "ame".
#[test]
fn a_breaths_last_consonant_is_its_end() {
    // The loudest just after the words end, as a share of the vowel's.
    let after = |syllable: &str| {
        let mut piece = sung(&format!("C z3|\nw: {syllable}")).expect("it packs");
        piece.patches[0].layers[0].decay = 0.28;
        let out = render(&piece.write(), (48_000, Quality::Auto), &[512], 96_000);
        let out = out.expect("it plays");
        let end = 4.0 * piece.notes[0].end as f64 / piece.tempo.grid() as f64;
        let most = |from: f64, to: f64| {
            let [from, to] = [from, to].map(|t| (t * 48_000.0) as usize * 2);
            out[from..to]
                .iter()
                .fold(0.0_f32, |most, x| most.max(x.abs()))
        };
        most(end + 0.02, end + 0.1) / most(0.5, 0.6)
    };
    assert!(after("at") < 0.01, "{}", after("at"));
    assert!(after("am") < 0.3, "{}", after("am"));
    assert!(after("a") > 0.55, "{}", after("a"));
}

#[test]
fn a_vowel_of_no_width_is_refused() {
    let mut piece = sung("C z3|\nw: ma").expect("it packs");
    let vowel = piece.ramps.iter().find(|r| r.param == RampParam::Vowel);
    let phone = vowel.expect("a vowel").start / ONE as i32;
    piece.phones[phone as usize].mouth[2][2] = 0.0;
    assert!(PackedPiece::read(&piece.write()).is_err());
}

/// Each sound of `body`: its sign's kind, and its place in milliseconds.
fn sounds(body: &str) -> Vec<(RampParam, i64, i64)> {
    let piece = sung(body).expect("it packs");
    let ms = |t: u64| (4000.0 * t as f64 / piece.tempo.grid() as f64).round() as i64;
    (piece.ramps.iter())
        .filter(|r| r.param.sung())
        .map(|r| (r.param, ms(r.from), ms(r.to)))
        .collect()
}

use RampParam::{Consonant as C, Vowel as V};

/// The vowel is on the beat; its consonants come before it, the first of a breath in the rest.
#[test]
fn the_vowel_is_on_the_beat() {
    let expected = [
        (C, 920, 1000),
        (V, 1000, 1000),
        (C, 1960, 2000),
        (V, 1960, 2000),
        // The last is twice as long, and more of it lies after the note's end, its gate's.
        (C, 2856, 3016),
    ];
    assert_eq!(sounds("z CD z|\nw: ma lam"), expected);
    let piece = sung("z CD z|\nw: ma lam").expect("it packs");
    let quarter = piece.tempo.grid() as f64 / 4.0;
    let note = piece.notes[0];
    assert!((note.onset as f64 / quarter - 0.92).abs() < 0.001);
    let end = note.end as f64 / quarter;
    assert!((end - 3.016).abs() < 0.001, "{end}");
}

/// The pitch leaves for the next note while its consonants close the mouth: soon to fall, late to rise.
#[test]
fn the_pitch_falls_early_and_rises_late() {
    for (notes, leaves) in [("CD", 0.988), ("DC", 0.972)] {
        // Two consonants of 0.08 and 0.04 s before the beat at 1 s, of which the first is the last syllable's.
        let piece = sung(&format!("{notes} z2|\nw: am la")).expect("it packs");
        let step = (piece.ramps.iter())
            .rfind(|r| r.param == RampParam::Pitch)
            .expect("a step");
        let at = 4.0 * step.from as f64 / piece.tempo.grid() as f64;
        assert!((at - leaves).abs() < 0.001, "{notes}: {at}");
    }
}

/// A short note held, or a grace, before a syllable: its pitch is sung before the syllable's comes, however long the
/// consonants are.
#[test]
fn a_syllable_is_sung_on_its_own_pitch() {
    for body in ["C D/32 C z63/32|\nw: la_ ma", "C {D/8}C z2|\nw: la ma"] {
        let piece = sung(body).expect("it packs");
        let steps: Vec<_> = (piece.ramps.iter())
            .filter(|r| r.param == RampParam::Pitch)
            .collect();
        let last = steps.last().map(|step| step.end);
        assert_eq!((steps.len(), last), (3, Some(0)), "{body}: {steps:?}");
    }
}

/// Two of one place are one, and longer: the mouth shuts once.
#[test]
fn a_consonant_met_by_its_like_is_held() {
    let expected = [(V, 0, 0), (C, 880, 1000), (V, 880, 1000)];
    assert_eq!(sounds("CD z2|\nw: am ma"), expected);
    // It is the second syllable's: the pitch falls within it, not on the beat.
    let piece = sung("CD z2|\nw: am ma").expect("it packs");
    let step = piece.ramps.iter().rfind(|r| r.param == RampParam::Pitch);
    let at = 4.0 * step.expect("a step").from as f64 / piece.tempo.grid() as f64;
    assert!((at - 0.964).abs() < 0.001, "{at}");
    // A breath's last is no shorter for being written twice.
    assert_eq!(sounds("C z3|\nw: amm"), sounds("C z3|\nw: am"));
}

/// A diphthong's end comes before what follows it, and a vowel is glided to from a vowel.
#[test]
fn a_diphthong_ends_before_the_next_syllable() {
    let expected = [(V, 0, 0), (V, 840, 940), (V, 940, 1000)];
    assert_eq!(sounds("CD z2|\nw: ae̯-a"), expected);
}

/// In a fast phrase the consonants take half the note before them, each shortened alike.
#[test]
fn consonants_shrink_in_a_fast_phrase_and_none_is_lost() {
    let expected = [(V, 0, 0), (C, 63, 104), (V, 63, 125), (C, 104, 125)];
    assert_eq!(sounds("C/8D/8 z7/4 z2|\nw: a mla"), expected);
}

/// Vowels that are too near move, the one between them first, and its pitch and its stress move with it: the
/// networks are told of a note there.
#[test]
fn a_quick_syllable_takes_its_time_from_the_note_before() {
    let mut ipa = alphabet();
    ipa.quick = Quick {
        least: [0.12, 0.16, 0.22],
        late: 0.13,
    };
    let laid = |body: &str| {
        let abc = format!("X:1\nL:1/4\nM:4/4\nQ:1/4=60\nK:C\n{body}\n");
        let score = score(&abc, "[[voice]]\nid = \"1\"\nwords = true\n");
        lay(&score, &[Mouth::Network], &ipa, &Language::default()).expect("it is laid")
    };
    let ms = |at: Time| (4000.0 * at.num() as f64 / at.den() as f64).round() as i64;
    // 1 s, 0.1 s with three consonants after it, and a long one.
    let sung = laid("CD/10E29/10|\nw: a ˈtam ˈlta").score;
    let steps = sung
        .note_ramps
        .iter()
        .filter(|r| r.param == NoteParam::Pitch);
    assert_eq!(
        steps.map(|r| ms(r.from)).collect::<Vec<_>>(),
        [0, 880, 1100]
    );
    assert_eq!(
        sung.words.iter().map(|w| ms(w.at)).collect::<Vec<_>>(),
        [0, 880, 1100]
    );
    // With no time before it, the next is late.
    let sung = laid("C/10D/10E19/5|\nw: a ˈtam ˈlta").score;
    assert_eq!(
        sung.words.iter().map(|w| ms(w.at)).collect::<Vec<_>>(),
        [0, 120, 330]
    );
}

/// However long the rest after it, a short last vowel keeps its share.
#[test]
fn a_last_consonant_takes_no_more_than_its_share_of_a_short_vowel() {
    // The note's gate ends at 115 ms.
    let expected = [(V, 0, 0), (C, 58, 218)];
    assert_eq!(sounds("C/8 z15/8 z2|\nw: am"), expected);
}

/// Where there is less room than they need, a stop keeps its length before the rest do.
#[test]
fn a_stop_shrinks_last() {
    let expected = [(V, 0, 0), (C, 125, 190), (V, 125, 250), (C, 190, 250)];
    assert_eq!(sounds("C/4D/4 z3/2 z2|\nw: a mta"), expected);
    assert_eq!(sounds("C/4D/4 z3/2 z2|\nw: a mʔa"), expected);
}

/// A stop with a voice and one without are two, though the tongue stays where it is.
#[test]
fn only_stops_alike_in_voice_are_one() {
    let count = |words: &str| {
        let sounds = sounds(&format!("CD z2|\nw: {words}"));
        sounds.iter().filter(|(param, ..)| *param == C).count()
    };
    assert_eq!([count("at ta"), count("at da"), count("al l̥a")], [1, 2, 2]);
}

/// The tongue's tip rolls before a full vowel, at a breath's beginning and after a consonant.
#[test]
fn an_r_rolls_where_singers_roll_it() {
    let long = |words: &str| {
        let sounds = sounds(&format!("z CD z|\nw: {words}"));
        let last = sounds.iter().rfind(|(param, ..)| *param == C);
        last.map(|(_, from, to)| to - from).expect("an r")
    };
    let cases = [
        ("ra a", 100),
        ("am ra", 100),
        ("a ra", 40),
        ("ae̯ ra", 40),
        ("am rə", 40),
        ("a rːa", 100),
    ];
    for (words, expected) in cases {
        assert_eq!(long(words), expected, "{words}");
    }
}

/// After a vowel it is its own short sign, and a weak vowel before it and another consonant takes it in.
#[test]
fn an_r_after_a_vowel_is_another_sign() {
    let mut table = alphabet();
    let at = |ipa: &str| table.sign.iter().position(|sign| sign.ipa == ipa);
    let (r, weak) = (at("r").expect("an r"), at("ə").expect("a weak vowel"));
    for (like, ipa) in [(r, "ɾ"), (weak, "ɐ")] {
        let mut sign = table.sign[like].clone();
        (sign.ipa, sign.rolled) = (ipa.into(), None);
        table.sign.push(sign);
    }
    (table.sign[r].after, table.sign[r].melts) = (Some("ɾ".into()), Some("ɐ".into()));
    table.check().expect("a sound table");
    let read = |text: &str| {
        let signs = table.read(text).expect("it reads").signs;
        let signs = signs.iter().map(|&k| table.sign[k].ipa.as_str());
        signs.collect::<String>()
    };
    let cases = [
        ("ra", "ra"),
        ("ar", "aɾ"),
        ("art", "aɾt"),
        ("mər", "məɾ"),
        ("mərt", "mɐt"),
    ];
    for (text, expected) in cases {
        assert_eq!(read(text), expected, "{text}");
    }
}

/// With no rest before it, a breath's first consonant pushes into its own note.
#[test]
fn with_no_room_before_it_a_consonant_pushes_into_its_note() {
    assert_eq!(sounds("C z3|\nw: ma")[..], [(V, 0, 0), (C, 0, 80)]);
}

#[test]
fn an_unreadable_syllable_is_refused_by_its_sign() {
    let why = |body: &str| match sung(body) {
        Err(Refusal::Word { word, why }) => (word, why),
        other => panic!("{other:?}"),
    };
    let (word, message) = why("CD z2|\nw: ma laʃ");
    assert_eq!(word, 1);
    assert!(message.contains("\"ʃ\" (its 3.)"), "{message}");
    assert!(why("C z3|\nw: ml").1.contains("no vowel"));
    assert!(why("C z3|\nw: ama").1.contains("two vowels"));
}

/// A patch's own vowel is the one its words sing, and its consonants move with it. The size is the
/// synthesiser's to add.
#[test]
fn words_are_sung_in_the_singers_own_mouth() {
    let piece = sung_on("z C z2|\nw: ma", 1000.0).expect("it packs");
    let places: Vec<f64> = piece.phones.iter().map(|phone| phone.mouth[1][0]).collect();
    // Of two vowels one is twice the row's: the mean ratio is the root of 2.
    assert_eq!(places.len(), 2);
    assert_eq!(places[0], 1000.0);
    assert!(
        (places[1] - 300.0 * 2.0_f64.sqrt()).abs() < 1e-9,
        "{places:?}"
    );
}
