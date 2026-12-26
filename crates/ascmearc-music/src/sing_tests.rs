//! A breath on small networks of no meaning.

use ascmearc_neural::{Consonant, Shape};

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

fn artist(words: bool) -> Artist {
    let singer = Singer::new(1.0, [0.0; 4], &[0.1; 2]);
    let sizes = singer.sizes(8, 3);
    let shape = Shape {
        manner: 2,
        place: 1,
        nodes: 8,
        layers: 1,
        parts: 2,
    };
    let mouth = || Mouth {
        poser: Poser::new(2, 8, &made_up(Poser::weights(2, 8))).unwrap(),
        place: vec![0.1; 2],
        size: 1.0,
        clearer: [0.5, 1.0],
    };
    Artist {
        voice: Network::new(sizes, &made_up(sizes.weights())).unwrap(),
        singer,
        performer: Performer::new(shape, &made_up(shape.weights())).unwrap(),
        place: vec![0.5],
        brighter: 1.0,
        stray: 0.5,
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
    }
}

/// Two notes on an ah, with an s of a fifth of a second between them.
fn line() -> Line {
    let made = Consonant {
        mouth: [[2000.0, 0.5, 20.0]; 5],
        into: 0.04,
        out: 0.04,
        shut: 0.01,
        noise: [7000.0, 0.3, -20.0, 5500.0],
        ..Consonant::default()
    };
    let held = Held {
        made,
        at: 0.4,
        to: 0.6,
        pace: 0.5,
        ..Held::default()
    };
    let note = |on, off, key| Note { on, off, key };
    Line {
        notes: vec![note(0.0, 0.5, 60.0), note(0.5, 1.0, 64.0)],
        manner: vec![0.0, 1.0, 1.0, 0.0],
        loud: 0.0,
        vowels: vec![[1.0, 0.0, 0.0, 0.0, 0.0]],
        consonants: vec![(held, 2.0)],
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

fn rehearsed(artist: &Artist, line: &Line, draws: usize) -> Performance {
    let mut rehearsal = Rehearsal::new(artist, line, draws).unwrap();
    while rehearsal.go_on(artist) {}
    rehearsal.performance().unwrap()
}

fn heard(artist: &Artist, line: &Line, performance: &Performance) -> Vec<f32> {
    let mut take = Take::new(artist, line, performance).unwrap();
    let (mut studio, mut sound) = (Studio::new(artist), Vec::new());
    while take.go_on(artist, &mut studio, &mut sound) {}
    sound
}

/// The first notes' beginning is where the performer's lessons had it, and the last has its tail.
#[test]
fn a_performance_has_silence_before_and_after() {
    let performance = rehearsed(&artist(true), &line(), 4);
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
    // Half as deep under a consonant that is half as long.
    assert!((key(at(&high, 0.5)) - 59.0).abs() < 0.05);
    let wish = at(&high, 0.2);
    assert_eq!(
        [wish.level, wish.bright, wish.breath, wish.life],
        [22.0, -12.0, -1.0, 1.0]
    );
    // Outside the breath it falls 3 dB in a hundredth of a second, and no further than it knows.
    assert!((at(&high, 1.05).level - (22.0 - 29.0 - 15.0)).abs() < 2.0);
    assert_eq!(at(&high, 1.4).level, QUIET);
    // Low notes are calmer.
    let low = at(&wishes(&artist, &line, &even(40.0), -0.2).unwrap(), 0.2);
    assert_eq!([low.breath, low.life], [-10.0, 0.5]);
}

/// The sound is as long as it says, and in its place: the hiss of the s is where the s is.
#[test]
fn a_take_sounds_when_its_notes_do() {
    let (artist, mut line, performance) = (artist(true), line(), even(60.0));
    // A sag would move all that the voice sings after it.
    line.consonants[0].1 = 0.0;
    let take = Take::new(&artist, &line, &performance).unwrap();
    assert!((take.first() + 0.2).abs() < 1e-6);
    let sound = heard(&artist, &line, &performance);
    let frames = (1.8 * SECOND / HOP as f32) as usize;
    assert!(sound.len().abs_diff(frames * HOP) <= HOP, "{}", sound.len());
    let mute = Line {
        consonants: Vec::new(),
        ..line.clone()
    };
    let without = heard(&artist, &mute, &performance);
    let changed = |k: &usize| (sound[*k] - without[*k]).abs() > 1e-4;
    let time = |k: usize| k as f32 / SECOND + take.first();
    let from = time((0..sound.len()).find(changed).unwrap());
    // Up to the end, whose own air is another.
    let to = time(
        (0..sound.len())
            .rfind(|k| time(*k) < 0.9 && changed(k))
            .unwrap(),
    );
    assert!(
        (0.33..0.42).contains(&from) && (0.58..0.68).contains(&to),
        "{from} to {to}"
    );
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

/// Whoever has no mouth plays the same notes with no words.
#[test]
fn an_instrument_needs_no_mouth() {
    let sound = heard(&artist(false), &line(), &even(60.0));
    assert!(sound.iter().any(|v| v.abs() > 1e-4) && sound.iter().all(|v| v.is_finite()));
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
        assert!(Rehearsal::new(&artist, &with(change), 4).is_none(), "{k}");
    }
    let changes: [fn(&mut Line); 4] = [
        |line| line.notes.clear(),
        |line| line.vowels.clear(),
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
}

/// Every machine, every build, and the browser perform and sing the same.
#[test]
fn the_same_bits_everywhere() {
    let (artist, line) = (artist(true), line());
    let sound = heard(&artist, &line, &rehearsed(&artist, &line, 16));
    let hash = sound.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, v| {
        (hash ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3)
    });
    assert_eq!(hash, 0xe8bf_102d_3c91_4981, "{hash:#x}");
}
