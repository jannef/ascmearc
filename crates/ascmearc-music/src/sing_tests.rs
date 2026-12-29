//! A breath on small networks of no meaning.

use ascmearc_neural::{Shape, Sign, Speech};

use super::*;

/// Numbers of no meaning between −0.2 and 0.2, whole steps of 2⁻²³ but for that.
fn made_up(count: usize) -> Vec<f32> {
    let mut state = 7_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        0.2 * ((state >> 8) as f32 / 8_388_608.0 - 1.0)
    };
    (0..count).map(|_| next()).collect()
}

pub(crate) fn speech() -> Speech {
    Speech::blank(0.5).unwrap()
}

pub(crate) fn artist(words: bool) -> Artist {
    let singer = Singer::new(1.0, [0.0; 4], &[0.1; 2]);
    let sizes = singer.sizes(8, 3);
    let shape = Shape {
        manner: 2,
        place: 1,
        nodes: 8,
        layers: 1,
        parts: 2,
        reach: ascmearc_neural::Reach::default(),
    };
    let mouth = || Mouth {
        poser: Poser::new(2, 8, &made_up(Poser::weights(2, 8)))
            .unwrap()
            .into(),
        place: vec![0.1; 2],
        speech: speech().into(),
        clearer: [0.5, 1.0],
    };
    Artist {
        voice: Network::new(sizes, &made_up(sizes.weights()))
            .unwrap()
            .into(),
        singer,
        performer: Performer::new(shape, &made_up(shape.weights()))
            .unwrap()
            .into(),
        place: vec![0.5],
        brighter: 1.0,
        sure: false,
        usual: [
            [22.0, -12.0],
            [21.0, -11.0],
            [20.0, -14.0],
            [22.0, -13.0],
            [18.0, -20.0],
        ],
        breath: -1.0,
        low: [[[46.0, -9.0], [54.0, 0.0]], [[45.0, 0.5], [52.0, 1.0]]],
        mouth: words.then(mouth),
        manner: vec![0.0; 2],
        zero: Usual::default(),
        higher: 0.0,
        full: None,
        dynamics: None,
        most: [16.0, 23.0],
        highest: 127.0,
        uneven: [0.0; 2],
        gain: 0.0,
        apart: 0.0,
    }
}

/// Two notes on an ah, with a z of a fifth of a second between them.
pub(crate) fn line() -> Line {
    let said = |ipa, from, to, sag| {
        let sign = Sign::of(ipa).unwrap();
        let strong = from == 0.0;
        (
            Said {
                sign,
                from,
                to,
                strong,
                edges: None,
            },
            sag,
        )
    };
    let note = |on, off, key| Note { on, off, key };
    Line {
        notes: vec![note(0.0, 0.5, 60.0), note(0.5, 1.0, 64.0)],
        manner: vec![0.0, 1.0, 1.0, 0.0],
        vibrato: Vec::new(),
        tones: Vec::new(),
        course: Vec::new(),
        dynamics: Vec::new(),
        back: Vec::new(),
        loud: 0.0,
        vowels: vec![[1.0, 0.0, 0.0, 0.0, 0.0]],
        said: vec![
            said("a", 0.0, 0.4, 0.0),
            said("z", 0.4, 0.6, 2.0),
            said("a", 0.6, 1.0, 0.0),
        ],
        end: 1.0,
        seed: 3,
    }
}

/// One key and loudness from the breath's beginning to its end, and nothing outside it.
fn even(key: f32) -> Performance {
    let one = |k| Moment {
        key,
        level: if (10..=110).contains(&k) { 0.0 } else { -40.0 },
        bright: 0.0,
    };
    Performance {
        first: -0.1,
        moments: (0..=120).map(one).collect(),
    }
}

pub(crate) fn rehearsed(artist: &Artist, line: &Line) -> Performance {
    let mut rehearsal = Rehearsal::new(artist, line).unwrap();
    while rehearsal.go_on(artist) {}
    rehearsal.performance().unwrap()
}

fn heard(artist: &Artist, line: &Line, performance: &Performance) -> Vec<f32> {
    let mut take = Take::new(artist, line, performance).unwrap();
    let (mut studio, mut sound) = (Studio::new(artist), Vec::new());
    while take.go_on(artist, &mut studio, &mut sound) {}
    sound
}

/// A performer that hears a low instrument as a high one performs the same, and answers in its own keys.
#[test]
fn a_low_instrument_is_performed_as_a_high_one() {
    let (mut low, mut notes) = (artist(true), line());
    let high = rehearsed(&low, &notes);
    low.higher = 12.0;
    notes.notes.iter_mut().for_each(|note| note.key -= 12.0);
    let low = rehearsed(&low, &notes);
    assert_eq!(low.moments.len(), high.moments.len());
    for (low, high) in low.moments.iter().zip(&high.moments) {
        assert_eq!(low.key, high.key - 12.0);
        assert_eq!((low.level, low.bright), (high.level, high.bright));
    }
}

/// The first notes' beginning is where the performer's lessons had it, and the last has its tail.
#[test]
fn a_performance_has_silence_before_and_after() {
    let performance = rehearsed(&artist(true), &line());
    assert!((performance.first + 0.1).abs() < 1e-6);
    assert_eq!(performance.moments.len(), 126);
}

#[test]
fn what_is_wished_follows_the_performance() {
    let (artist, line) = (artist(true), line());
    let at = |wishes: &[Wish], t: f32| wishes[((t + 0.2) * SECOND / HOP as f32) as usize];
    let key = |wish: Wish| 69.0 + 12.0 * libm::log2f(wish.hertz / 440.0);
    let high = wishes(&artist, &line, &even(60.0), -0.2).unwrap();
    assert!((key(at(&high, 0.2)) - 60.0).abs() < 0.01);
    assert!((key(at(&high, 0.5)) - 58.0).abs() < 0.05);
    let wish = at(&high, 0.2);
    assert_eq!(
        [wish.level, wish.bright, wish.breath, wish.life],
        [22.0, -12.0, -1.0, 1.0]
    );
    // Outside the breath it falls 3 dB in a hundredth of a second, and no further than it knows.
    assert!((at(&high, 1.05).level - (22.0 - 29.0 - 15.0)).abs() < 2.0);
    assert_eq!(at(&high, 1.4).level, Wish::QUIET);
    // Low notes are calmer.
    let low = at(&wishes(&artist, &line, &even(40.0), -0.2).unwrap(), 0.2);
    assert_eq!([low.breath, low.life], [-10.0, 0.5]);
}

/// The sound is as long as it says, and in its place: the voice comes and goes when its performance
/// does, and so does what its words do to it.
#[test]
fn a_take_sounds_when_its_notes_do() {
    let artist = artist(true);
    let mute = Line {
        said: Vec::new(),
        ..line()
    };
    let mut performance = even(60.0);
    for (k, moment) in performance.moments.iter_mut().enumerate() {
        // From 0.3 s to 0.7 s.
        moment.level = if (40..=80).contains(&k) { 0.0 } else { -40.0 };
    }
    let take = Take::new(&artist, &mute, &performance).unwrap();
    assert!((take.first() + 0.2).abs() < 1e-6);
    let sound = heard(&artist, &mute, &performance);
    let frames = (1.8 * SECOND / HOP as f32) as usize;
    assert!(sound.len().abs_diff(frames * HOP) <= HOP, "{}", sound.len());
    let time = |k: usize| k as f32 / SECOND + take.first();
    // The strength of 5 ms about each sample.
    let strong = |k: usize| sound[k - 110..k + 110].iter().map(|x| x * x).sum::<f32>();
    let half = strong((0.7 * SECOND) as usize) / 4.0;
    let mut loud = (110..sound.len() - 110).filter(|k| strong(*k) > half);
    let (from, to) = (time(loud.next().unwrap()), time(loud.next_back().unwrap()));
    assert!(
        (from - 0.3).abs() < 0.005 && (to - 0.7).abs() < 0.005,
        "{from} to {to}"
    );

    // An r between two vowels sounds there and nowhere else.
    let mut line = line();
    // With no sag, or the voice is elsewhere in its wave after it.
    line.said[1].1 = 0.0;
    let without = heard(&artist, &line, &even(60.0));
    // The one sound that the networks have no say in.
    line.said[1].0.sign = Sign::of("r").unwrap();
    let with = heard(&artist, &line, &even(60.0));
    let sung = (0..with.len()).filter(|k| time(*k) > 0.03);
    let mut other = sung.filter(|k| (with[*k] - without[*k]).abs() > 1e-4);
    let from = time(other.next().unwrap());
    assert!((from - 0.36).abs() < 0.01, "{from}");
    let own = |t: f32| t > 0.65 && t < 0.9;
    assert!(!other.any(|k| own(time(k))));
}

/// Two takes in turn on one studio are the two alone.
#[test]
fn takes_do_not_hear_each_other() {
    let artist = artist(true);
    let lines = [line(), Line { seed: 4, ..line() }];
    let performances = [even(60.0), even(67.0)];
    let mut studio = Studio::new(&artist);
    let mut takes: Vec<_> = lines
        .iter()
        .zip(&performances)
        .map(|(line, performance)| (Take::new(&artist, line, performance).unwrap(), Vec::new()))
        .collect();
    loop {
        let mut more = false;
        for (take, sound) in &mut takes {
            more |= take.go_on(&artist, &mut studio, sound);
        }
        if !more {
            break;
        }
    }
    for ((line, performance), (_, sound)) in lines.iter().zip(&performances).zip(&takes) {
        assert_eq!(&heard(&artist, line, performance), sound);
    }
}

/// Whoever has no mouth plays the notes with no words, rises into the first, and is silent in a rest.
#[test]
fn an_instrument_needs_no_mouth() {
    let line = Line {
        vowels: Vec::new(),
        said: Vec::new(),
        ..line()
    };
    let mut performance = even(60.0);
    // It stands at full strength before the first note, and rests from 0.4 s to 0.6 s.
    for (k, moment) in performance.moments.iter_mut().enumerate() {
        moment.level = if (50..70).contains(&k) { -30.0 } else { 0.0 };
    }
    let wished = |artist: &Artist, t: f32| {
        let wishes = wishes(artist, &line, &performance, -0.2).unwrap();
        wishes[((t + 0.2) * SECOND / HOP as f32) as usize]
    };
    let (player, singer) = (artist(false), artist(true));
    let level = |t: f32| (wished(&player, t).level, wished(&player, t).voiced);
    assert_eq!(level(0.2), (22.0, 1.0));
    assert_eq!(
        [level(-0.06), level(0.5), level(1.2)],
        [(Wish::QUIET, 0.0); 3]
    );
    // Half way up.
    assert!((level(-0.01).0 - 10.0).abs() < 1.0, "{:?}", level(-0.01));
    assert_eq!(wished(&player, 0.2).vowels, [1.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(wished(&singer, 0.5).voiced, 1.0);
    let sound = heard(&player, &line, &performance);
    assert!(sound.iter().any(|v| v.abs() > 1e-4) && sound.iter().all(|v| v.is_finite()));
}

/// Between a front and a back vowel the voice goes to the mouth's, as far as the artist says.
#[test]
fn a_mixed_vowel_is_made_clearer() {
    let mut artist = artist(true);
    let mut sung = |vowel, clearer| {
        artist.mouth.as_mut().unwrap().clearer = clearer;
        let line = Line {
            vowels: vec![vowel],
            ..line()
        };
        heard(&artist, &line, &even(60.0))
    };
    let (ah, mixed) = ([1.0, 0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 0.5, 0.0, 0.5]);
    assert!(sung(mixed, [0.0, 0.0]) != sung(mixed, [0.0, 1.0]));
    assert!(sung(mixed, [0.0, 0.0]) == sung(mixed, [1.0, 0.0]));
    assert!(sung(ah, [0.0, 0.0]) != sung(ah, [1.0, 0.0]));
    assert!(sung(ah, [0.0, 0.0]) == sung(ah, [0.0, 1.0]));
}

#[test]
fn what_cannot_be_sung_is_refused() {
    let (artist, line) = (artist(true), line());
    let with = |change: fn(&mut Line)| {
        let mut line = line.clone();
        change(&mut line);
        line
    };
    let changes: [fn(&mut Line); 5] = [
        |line| line.notes.clear(),
        |line| line.notes[0].on = f32::NAN,
        |line| line.notes[1].off = f32::INFINITY,
        |line| line.manner.truncate(3),
        |line| line.loud = f32::NAN,
    ];
    for (k, change) in changes.into_iter().enumerate() {
        assert!(Rehearsal::new(&artist, &with(change)).is_none(), "{k}");
    }
    let changes: [fn(&mut Line); 6] = [
        |line| line.notes.clear(),
        |line| line.vowels[0][2] = f32::NAN,
        |line| line.said[1].0.to = f32::NAN,
        |line| line.said[1].1 = f32::NAN,
        |line| line.end = f32::NAN,
        |line| line.end = 1e9,
    ];
    for (k, change) in changes.into_iter().enumerate() {
        assert!(
            Take::new(&artist, &with(change), &even(60.0)).is_none(),
            "{k}"
        );
    }
    let silent = Performance {
        first: 0.0,
        moments: Vec::new(),
    };
    assert!(Take::new(&artist, &line, &silent).is_none());
    let mut wrong = even(60.0);
    wrong.moments[60].bright = f32::NAN;
    assert!(Take::new(&artist, &line, &wrong).is_none());
    // A singer who stands in another space than the voice's.
    let other = Artist {
        singer: Singer::new(1.0, [0.0; 4], &[0.1; 3]),
        ..self::artist(true)
    };
    assert!(Take::new(&other, &line, &even(60.0)).is_none());
    // One of no length does not sag.
    let mut none = line.clone();
    (none.said[1].0.from, none.said[1].0.to) = (0.5, 0.5);
    assert!(Take::new(&artist, &none, &even(60.0)).is_some());
}

/// Every machine, every build, and the browser perform and sing the same.
#[test]
fn the_same_bits_everywhere() {
    let (artist, line) = (artist(true), line());
    let sound = heard(&artist, &line, &rehearsed(&artist, &line));
    let hash = sound.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, v| {
        (hash ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3)
    });
    assert_eq!(hash, 0x2774_8963_8684_ed3f, "{hash:#x}");
}

/// One that is far behind the music goes on where that is: it leaves out what is over, and the rest is
/// in its place, as loud. One that is not, or that sings words, stays as it is.
#[test]
fn a_take_begins_where_the_music_is() {
    let moments = vec![
        Moment {
            key: 60.0,
            level: 0.0,
            bright: 0.0
        };
        620
    ];
    let performance = Performance {
        first: -0.1,
        moments,
    };
    let notes = vec![Note {
        on: 0.0,
        off: 6.0,
        key: 60.0,
    }];
    let line = Line {
        notes,
        end: 6.0,
        said: Vec::new(),
        ..line()
    };
    let begun = |words| {
        let artist = artist(words);
        let mut take = Take::new(&artist, &line, &performance).unwrap();
        take.go_on(&artist, &mut Studio::new(&artist), &mut Vec::new());
        (artist, take)
    };
    let (artist, mut take) = begun(false);
    let (first, mut out) = (take.first(), Vec::new());
    assert!(!take.skip(&artist, 1.0) && take.skip(&artist, 4.0));
    assert!((3.49..=3.5).contains(&take.first()), "{}", take.first());
    let mut studio = Studio::new(&artist);
    while take.go_on(&artist, &mut studio, &mut out) {}
    let whole = heard(&artist, &line, &performance);
    let gone = ((take.first() - first) * SECOND).round() as usize;
    assert_eq!(out.len(), whole.len() - gone);
    let loud = |out: &[f32], from: f32| {
        let at = |seconds: f32| (seconds * SECOND) as usize;
        let part = &out[at(4.0 - from)..at(5.0 - from)];
        10.0 * libm::log10f(part.iter().map(|x| x * x).sum::<f32>())
    };
    assert!((loud(&out, take.first()) - loud(&whole, first)).abs() < 1.0);
    let (artist, mut take) = begun(true);
    assert!(!take.skip(&artist, 4.0));
}

/// The dB that bring a sound back lie on it from one note's middle to the next: the lessons' own numbers.
#[test]
fn a_sound_is_brought_back_from_middle_to_middle() {
    let artist = artist(false);
    let plain = Line {
        end: 1.3,
        said: Vec::new(),
        ..line()
    };
    let line = Line {
        back: vec![
            [0.220, -4.5],
            [0.420, -3.614035],
            [0.620, -4.8],
            [0.900, -9.736842],
            [1.150, -9.000000],
        ],
        ..plain.clone()
    };
    let performance = Performance {
        moments: vec![even(60.0).moments[50]; 140],
        ..even(60.0)
    };
    let [before, after] = [&plain, &line].map(|line| heard(&artist, line, &performance));
    let first = Take::new(&artist, &line, &performance).unwrap().first();
    for (at, db) in [
        (0.005, -4.5),
        (0.245, -4.389254),
        (0.365, -3.857675),
        (0.485, -3.999474),
        (0.605, -4.711053),
        (0.725, -6.651316),
        (0.845, -8.767105),
        (0.965, -9.545263),
        (1.085, -9.191579),
    ] {
        let from = ((at - first) * SECOND) as usize;
        let loudest = |a: &usize, b: &usize| before[*a].abs().total_cmp(&before[*b].abs());
        let k = (from..from + 200).max_by(loudest).unwrap();
        let laid = 20.0 * libm::log10f(after[k] / before[k]);
        assert!((laid - db).abs() < 0.3, "{at} s: {laid} for {db}");
    }
}

/// With a table of dynamics it is told two numbers after its own manner, and no others fit it.
#[test]
fn one_who_is_told_real_dynamics_has_room_for_two_numbers() {
    let row = |k: usize| [k as f64; 3];
    let told = |manner| Artist {
        dynamics: Some(Dynamics([0, 1, 2, 3, 4].map(row))),
        manner,
        ..artist(false)
    };
    assert!(told(Vec::new()).fits());
    assert!(!told(vec![0.0]).fits());
    assert!(!told(vec![0.0; 2]).fits());
}

/// A low fortissimo as real brass has it, 12 dB over the middle and its peaks 16 dB over that, once in 12 ms: a
/// limiter with the room that brass has leaves it alone. The gain comes and goes within 10 ms, so one that held the peaks
/// would bend every cycle.
#[test]
fn a_real_players_loudest_is_not_held() {
    let plain = artist(false);
    let player = Artist {
        most: [22.0, 37.0],
        ..artist(false)
    };
    // A `level` lies 53 dB over the samples' mean square.
    let height = |db: f32| libm::powf(10.0, (plain.usual[0][0] - 53.0 + db) / 20.0);
    let cycle = |k: usize| match k % 529 {
        0..10 => height(28.0),
        _ => 0.7 * height(12.0),
    };
    let sound: Vec<f32> = (0..RATE as usize).map(cycle).collect();
    let left_alone = |artist: &Artist| {
        let mut limited = sound.clone();
        artist.limiter().unwrap().limit(&mut limited);
        limited[Limiter::LATE..] == sound[..sound.len() - Limiter::LATE]
    };
    assert!(left_alone(&player));
    assert!(!left_alone(&plain));
}
