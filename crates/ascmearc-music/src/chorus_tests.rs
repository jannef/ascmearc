//! The networks' voices in a stream: where their breaths sound, that the samples are the same
//! however they are asked for, round a loop and from a mark, and what is refused.

use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use ascmearc_score::join::Seam;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;

use super::*;
use crate::MusicStream;
use crate::networks_tests::{HEAD, WORDS, alphabet};
use crate::packed::{PlaybackLimits, pack, pack_sung};
use crate::playback::Playback;
use crate::sing::tests::artist;
use crate::test_support::{patches, score};
use crate::timed::Quality;
use crate::tones::Tones;

pub(crate) const HZ: u32 = 8000;

/// The voices from "1" on, each `someone`'s.
pub(crate) fn timed(abc: &str, perf: &str) -> TimedScore<Vec<u8>> {
    timed_at(abc, perf, Quality::Auto)
}

fn timed_at(abc: &str, perf: &str, quality: Quality) -> TimedScore<Vec<u8>> {
    let score = score(&format!("{HEAD}{abc}"), &format!("{WORDS}{perf}"));
    timed_score(&score, quality)
}

fn timed_score(score: &Score, quality: Quality) -> TimedScore<Vec<u8>> {
    let voices = 1..=score.channels.len();
    let playback = voices.fold(Playback::default().language("one"), |p, k| {
        p.network(&k.to_string(), "someone")
    });
    let limits = PlaybackLimits::DEFAULT;
    let packed = pack_sung(
        score,
        &playback,
        &patches(),
        &limits,
        &alphabet(),
        &Tones::default(),
    );
    let timed = TimedScore::build(&packed.expect("it packs"), HZ, quality);
    TimedScore::new(timed.expect("it is timed").bytes().to_vec()).expect("it reads")
}

pub(crate) fn stream(abc: &str, perf: &str) -> MusicStream<Vec<u8>> {
    MusicStream::new(timed(abc, perf)).expect("it streams")
}

pub(crate) fn someone() -> Artists {
    Artists::from([("someone".into(), vec![artist(true)])])
}

pub(crate) fn cast(artists: Artists) -> Cast {
    Cast::new(artists, SECTION)
}

pub(crate) const SECTION: Section = Section {
    players: 3,
    copies: 2,
    wide: 0.12,
    late: [0.018, 0.038],
    wander: 0.0023,
    turns: [0.3, 0.5],
};

/// The seed of some breath.
pub(crate) fn a_seed(k: u64) -> u64 {
    ascmearc_synth::slot::seed("breath", k as u32)
}

fn sung(abc: &str, perf: &str) -> MusicStream<Vec<u8>> {
    (stream(abc, perf).sung_by(cast(someone()))).expect("it is sung")
}

/// So many seconds of a stream, in blocks of so many frames.
pub(crate) fn heard(stream: &mut MusicStream<Vec<u8>>, seconds: f64, block: usize) -> Vec<f32> {
    let mut out = vec![0.0; 2 * (seconds * f64::from(HZ)) as usize];
    out.chunks_mut(2 * block).for_each(|block| {
        stream.render(block);
    });
    out
}

fn loud(out: &[f32], from: f64, to: f64) -> f32 {
    let at = |seconds: f64| 2 * (seconds * f64::from(HZ)) as usize;
    let part = &out[at(from)..at(to)];
    (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt()
}

/// Two breaths, from 1 s to 2 s and from 3 s to 4 s, the second with an m in half of the second before.
pub(crate) const TWO: &str = "z C z E|\nw: a ma\n";

#[test]
fn a_breath_sounds_where_it_is_written() {
    let mut stream = sung(TWO, "");
    let out = heard(&mut stream, 5.0, 480);
    assert!(out.iter().all(|x| x.is_finite()));
    let there = loud(&out, 1.2, 1.8).min(loud(&out, 3.2, 3.8));
    let silent = [(0.0, 0.7), (2.2, 2.4), (4.5, 5.0)].map(|(a, b)| loud(&out, a, b));
    assert!(there > 1e-3, "{there}");
    assert!(
        silent.iter().all(|x| *x < there / 100.0),
        "{silent:?} beside {there}"
    );
    // It says when it is over, and not while something sounds.
    assert!(!stream.render(&mut [0.0; 2]));
    let mut stream = sung(TWO, "");
    heard(&mut stream, 3.5, 480);
    assert!(stream.render(&mut [0.0; 2]));
}

/// A breath on a piece's first beat sounds from its beginning, its attack too: just as in the next pass,
/// where the one before has long fallen silent. One that begins soon after asks for less, or nothing.
#[test]
fn a_piece_begins_with_its_first_breath() {
    let looped = |abc: &str, sings: bool| {
        let words = if sings { "\nw: ma" } else { "" };
        let artists = Artists::from([("someone".into(), vec![artist(sings)])]);
        let perf = if sings {
            WORDS
        } else {
            "[[voice]]\nid = \"1\"\n"
        };
        let score = score(
            &format!("{HEAD}{abc}{words}\n"),
            &format!("{perf}[loop]\nfrom = \"1\"\nrest = \"1/1\"\n"),
        );
        let stream = MusicStream::new(timed_score(&score, Quality::Auto)).expect("it streams");
        stream.sung_by(cast(artists)).expect("it is sung")
    };
    // Of a pass of 5 s.
    let compared = 2 * 4 * HZ as usize;
    let mut before = Vec::new();
    for (abc, sings) in [
        ("C2 z2|", true),
        ("z/10 C2 z19/10|", false),
        ("C2 z2|", false),
        ("z C2 z|", true),
    ] {
        let mut stream = looped(abc, sings);
        let opening = stream.opening() as usize;
        let out = heard(&mut stream, 9.0, 480);
        // Its place is the music's: at the first beat it was still the start. In the second pass, 5 s long.
        let place = 4 * HZ as usize - opening;
        assert_eq!(stream.mark().frames, place as u64, "{abc}");
        // It does not begin in mid-sound.
        let (begins, sounds) = (loud(&out, 0.0, 0.005), loud(&out, 0.5, 1.5));
        assert!(begins < sounds / 100.0, "{abc}: {begins} beside {sounds}");
        let differs =
            (out[..compared].iter().zip(&out[10 * HZ as usize..])).position(|(a, b)| a != b);
        assert!(differs.is_none(), "{abc}: from {differs:?} on");
        before.push(opening);
    }
    // A voice comes 0.2 s before its note, and before its first word, which has here half of the 0.12 s that the
    // first consonants have at least; 0.1 s later it asks for as much less, and 1 s later for nothing.
    let [word, soon, plays, late] = before[..] else {
        panic!("four")
    };
    assert!(
        word.abs_diff(plays + HZ as usize * 6 / 100) <= 1
            && plays.abs_diff(HZ as usize / 5) <= 1
            && late == 0,
        "{before:?}"
    );
    assert!(soon.abs_diff(plays - HZ as usize / 10) <= 1, "{before:?}");
}

#[test]
fn the_blocks_do_not_matter() {
    let of = |block| heard(&mut sung(TWO, "pan = 0.5\n"), 5.0, block);
    let sure = of(480);
    assert!(sure == of(37) && sure == of(40_000));
}

#[test]
fn its_loudness_and_its_pan_are_the_pieces() {
    let of = |perf: &str| heard(&mut sung(TWO, perf), 5.0, 480);
    let side =
        |out: &[f32], k: usize| -> Vec<f32> { out[k..].iter().step_by(2).copied().collect() };
    let whole = of("");
    assert!(side(&whole, 0) == side(&whole, 1));
    let softer = of("gain = -20.0\n");
    for (a, b) in whole.iter().zip(&softer) {
        assert!((0.1 * a - b).abs() < 1e-6 + 1e-4 * a.abs(), "{a}, {b}");
    }
    let left = of("pan = -1.0\n");
    assert!(side(&left, 0).iter().any(|x| *x != 0.0));
    assert!(side(&left, 1).iter().all(|x| x.abs() < 1e-9));
    // A listener with one loudspeaker hears it as from the middle.
    let mut mono = sung(TWO, "pan = -1.0\n");
    mono.set_mono(true);
    assert!(heard(&mut mono, 5.0, 480) == whole);
}

/// A breath held over a seam into a softer piece grows softer under its note until it is as soft as that
/// piece, and what comes after it is so from its beginning.
#[test]
fn a_breath_goes_over_a_seam_with_the_mix() {
    let piece = |abc: &str, perf: &str| score(&format!("{HEAD}{abc}"), &format!("{perf}{WORDS}"));
    let first = piece("C2 D2|\nw: a a", "");
    let of = |perf: &str| {
        let seam = Seam {
            leave: Time::WHOLE,
            enter: Time::ZERO,
            same: vec![(0, 0)],
            tied: vec![0],
        };
        let joined = first.join(&piece("D4|z E2 z|\nw: a a", perf), &seam);
        let timed = timed_score(&joined.expect("they join"), Quality::Auto);
        let stream = MusicStream::new(timed).expect("it streams");
        let mut stream = stream.sung_by(cast(someone())).expect("it is sung");
        // From the first beat on.
        let opening = stream.opening() as f64 / f64::from(HZ);
        heard(&mut stream, opening, 480);
        heard(&mut stream, 12.0, 480)
    };
    let (same, softer) = (of(""), of("[piece]\ngain = -20\n"));
    let share = |from, to| loud(&softer, from, to) / loud(&same, from, to);
    // The seam is at 4 s, and the voice's gate ends the held note 3.68 s after it.
    let shares = [(0.5, 3.5), (5.95, 6.05), (9.5, 10.5)].map(|(from, to)| share(from, to));
    let wanted = [0.0, -20.0 * 2.0 / 3.68, -20.0].map(|db: f32| libm::powf(10.0, db / 20.0));
    let near = (shares.iter().zip(&wanted)).all(|(x, to)| (x / to - 1.0).abs() < 0.01);
    assert!(near, "{shares:?}, not {wanted:?}");
}

#[test]
fn a_pass_is_the_one_before() {
    let mut stream = sung(TWO, "[loop]\nfrom = \"1\"\nrest = \"1/1\"\n");
    let out = heard(&mut stream, 15.0, 480);
    // Of 5 s each, but for the beginning, where the one before still rings.
    let pass = |k: usize| &out[(10 * k + 1) * HZ as usize..][..9 * HZ as usize];
    assert!(pass(0).iter().any(|x| *x != 0.0));
    assert!(pass(0) == pass(1) && pass(1) == pass(2));
}

#[test]
fn from_a_mark_it_sings_on() {
    let whole = heard(&mut sung(TWO, ""), 5.0, 480);
    let mut stream = sung(TWO, "");
    heard(&mut stream, 1.5, 480);
    let mark = stream.mark();
    let from = 2 * 12_000;
    let mut anew = sung(TWO, "");
    anew.reset_at(mark).expect("the mark holds");
    for stream in [&mut stream, &mut anew] {
        assert!(heard(stream, 3.5, 480) == whole[from..]);
    }
    stream.reset();
    assert!(heard(&mut stream, 5.0, 480) == whole);
}

#[test]
fn what_nobody_can_sing_is_refused() {
    assert!(stream(TWO, "").sung_by(cast(Artists::default())).is_err());
    let mut short = artist(true);
    short.manner = Vec::new();
    let shape = ascmearc_neural::Shape {
        manner: 9,
        ..short.performer.shape()
    };
    short.performer =
        Arc::new(ascmearc_neural::Performer::new(shape, &vec![0.1; shape.weights()]).unwrap());
    let artists = Artists::from([("someone".into(), vec![short])]);
    assert!(stream(TWO, "").sung_by(cast(artists)).is_err());
    // Without its artists it is silent.
    assert!(
        heard(&mut stream(TWO, ""), 5.0, 480)
            .iter()
            .all(|x| *x == 0.0)
    );
}

/// What a breath says, and when.
type Sounds = Vec<(Sign, [f32; 2])>;

/// A piece given what its own artists perform is the same samples, at any rate and in any blocks; given another
/// performance of one breath, or other times, that breath alone is another.
#[test]
fn a_given_performance_goes_the_way_of_its_own() {
    for rate in [HZ, 11_025] {
        let bytes = {
            let score = score(&format!("{HEAD}{TWO}"), WORDS);
            let playback = Playback::default().language("one").network("1", "someone");
            let (limits, tones) = (PlaybackLimits::DEFAULT, Tones::default());
            pack_sung(&score, &playback, &patches(), &limits, &alphabet(), &tones).unwrap()
        };
        let timed = || TimedScore::build(&bytes, rate, Quality::Auto).unwrap();
        let of = |given: BTreeMap<u32, Given>, block: usize| {
            let stream = MusicStream::new(timed()).unwrap();
            let mut stream = stream.sung_by(cast(someone()).given(given)).unwrap();
            let mut out = vec![0.0; 2 * 5 * rate as usize];
            out.chunks_mut(2 * block).for_each(|block| {
                stream.render(block);
            });
            out
        };
        let own = of(BTreeMap::new(), 480);
        let given = cast(someone()).performs(&timed()).unwrap();
        assert_eq!(given.keys().copied().collect::<Vec<_>>(), [0, 1]);
        for block in [1, 64, 481] {
            assert!(of(given.clone(), block) == own, "{rate} in {block}");
        }
        assert_eq!(given[&1].said.as_ref().unwrap().len(), 2, "an m and an a");
        let change = |change: fn(&mut Performance, &mut Sounds)| {
            let mut given = given.clone();
            let one = given.get_mut(&1).unwrap();
            change(
                one.performance.as_mut().unwrap(),
                one.said.as_mut().unwrap(),
            );
            given
        };
        let higher = change(|sung, _| sung.moments.iter_mut().for_each(|m| m.key += 1.0));
        let longer = change(|_, said| {
            (said[0].1[1], said[1].1[0]) = (said[0].1[1] + 0.05, said[1].1[0] + 0.05)
        });
        // The times alone: how it is performed is worked out from them.
        let mut alone = longer.clone();
        alone.get_mut(&1).unwrap().performance = None;
        for other in [higher, longer, alone] {
            let differs = own.iter().zip(&of(other, 480)).position(|(a, b)| a != b);
            let second = differs.expect("it is another") / 2 / rate as usize;
            assert_eq!(
                second, 2,
                "the second breath begins shortly before 3 s, or its m"
            );
        }
        // What cannot be sung is refused, and not left out.
        for wrong in [
            BTreeMap::from([(2, given[&0].clone())]),
            change(|sung, _| sung.moments.clear()),
            change(|_, said| said.truncate(1)),
            change(|_, said| said.reverse()),
            change(|_, said| said[0].1[0] = f32::NAN),
            change(|_, said| said[0].1[1] = 9.0),
        ] {
            let stream = MusicStream::new(timed()).unwrap();
            assert!(stream.sung_by(cast(someone()).given(wrong)).is_err());
        }
    }
}

/// A breath that was given a performance sounds when that says, though the game's own would begin at another time.
#[test]
fn a_given_performance_begins_when_it_says() {
    let timed = timed(TWO, "");
    let mut given = cast(someone()).performs(&timed).unwrap();
    let own = given[&1].performance.as_ref().unwrap().first;
    given
        .get_mut(&1)
        .unwrap()
        .performance
        .as_mut()
        .unwrap()
        .first = own - 0.07;
    let mut chorus = Chorus::new(&timed, cast(someone()).given(given), None)
        .expect("it is sung")
        .expect("there are breaths");
    chorus.meet(&timed, 5 * i64::from(HZ));
    let second = chorus
        .coming
        .iter()
        .find(|coming| coming.at > 0)
        .expect("met");
    let making = second.making.as_ref().expect("to be sung");
    let first = f64::from(making.first.expect("performed"));
    assert_eq!(second.first, chorus.resampler.steps(first));
}

/// Plays all of a piece, and calls `look` before each block with the chorus, what it had to do at once,
/// and the seconds played.
fn watched(timed: &TimedScore<Vec<u8>>, seconds: usize, mut look: impl FnMut(&Chorus, usize, f64)) {
    let mut chorus = Chorus::new(timed, cast(someone()), None)
        .expect("it is sung")
        .expect("there are breaths");
    for block in 0..seconds * HZ as usize / 400 {
        let to = 400 * (block as i64 + 1);
        chorus.meet(timed, to);
        let late = chorus.catch_up(to);
        look(&chorus, late, to as f64 / f64::from(HZ));
        chorus.add(timed, &mut [0.0; 800], false);
    }
}

/// A loop's later pass asks the performer for nothing.
#[test]
fn what_is_kept_is_not_performed_again() {
    let timed = timed(TWO, "[loop]\nfrom = \"1\"\nrest = \"1/1\"\n");
    let mut later = 0;
    watched(&timed, 12, |chorus, _, _| {
        for coming in chorus.coming.iter().filter(|c| c.origin > 0) {
            let making = coming.making.as_ref();
            assert!(making.is_none_or(|making| making.first.is_some()));
            later += 1;
        }
    });
    assert!(later > 0);
}

/// Eight who begin a breath of 20 s together have all of it done in time.
#[test]
fn voices_that_enter_together_are_all_ready() {
    let voice = |k: u32| {
        let begin = if k == 1 {
            String::new()
        } else {
            format!("V:{k}\n")
        };
        format!("{begin}z4|z4|z4|z4|C4-|C4-|C4-|C4-|C4|\nw: | | | | a\n")
    };
    let words = |k: u32| format!("[[voice]]\nid = \"{k}\"\nwords = true\n");
    let abc: String = (1..=8).map(voice).collect();
    let perf: String = (2..=8).map(words).collect();
    let (mut most, mut sound) = (0, 0);
    watched(&timed(&abc, &perf), 38, |chorus, late, at| {
        assert_eq!(late, 0, "at {at} s");
        most = most.max(chorus.coming.len());
        for coming in &chorus.coming {
            sound = sound.max(coming.sound.len());
        }
    });
    assert_eq!(most, 8);
    assert!(sound < (AHEAD as usize + 1) * RATE as usize, "{sound}");
}

/// A note of a minute is performed in time, and little of its sound is held at once.
#[test]
fn a_long_note_is_ready_and_holds_little() {
    let abc = format!(
        "{}{}C4|\nw: {}a\n",
        "z4|".repeat(6),
        "C4-|".repeat(14),
        "| ".repeat(6)
    );
    let (mut sound, mut heard) = (0, 0.0);
    watched(&timed(&abc, ""), 86, |chorus, late, at| {
        assert_eq!(late, 0, "at {at} s");
        for coming in &chorus.coming {
            sound = sound.max(coming.sound.len());
            heard = at;
        }
    });
    // Notes are let go a little before their end.
    assert!(heard > 79.0, "{heard}");
    assert!(sound < (AHEAD as usize + 1) * RATE as usize, "{sound}");
}

/// What a piece says of each note's loudness comes after what holds for all, as far as the performer has
/// room for it.
#[test]
fn a_performer_with_room_is_told_the_marks() {
    let timed = timed("!p!C2 !f!E2|\nw: a a", "");
    let networks = timed.networks().expect("they read");
    let breath = timed.breath(0).expect("one");
    let mut artist = artist(true);
    let of = |artist: &Artist| {
        line(
            &timed,
            (&networks, &[]),
            &breath,
            (artist, artist.zero),
            1,
            None,
        )
        .manner
    };
    assert_eq!(of(&artist), [0.0; 4]);
    artist.manner = vec![0.5];
    let [first, second] = of(&artist)
        .try_into()
        .map(|[a, p, b, f]: [f32; 4]| [[a, p], [b, f]])
        .unwrap();
    assert_eq!((first[0], second[0]), (0.5, 0.5));
    // As far under the middle as over it.
    assert!(
        first[1] < -0.1 && first[1] == -second[1],
        "{first:?} {second:?}"
    );
}

/// One who had no lessons as high as a breath goes leaves it to those who had, in turn.
#[test]
fn a_high_breath_is_for_those_who_can() {
    let all = [96.0, 89.0, 89.0].map(|highest| Artist {
        highest,
        ..artist(false)
    });
    let of = |top: f64| [0, 1, 2, 3, 4].map(|number| turn(&all, number, top));
    assert_eq!(of(89.0), [0, 1, 2, 0, 1]);
    assert_eq!(of(90.0), [0; 5]);
    // Nobody can: each does.
    assert_eq!(of(97.0), [0, 1, 2, 0, 1]);
    let all = [96.0, 89.0, 89.0, 96.0, 96.0].map(|highest| Artist {
        highest,
        ..artist(false)
    });
    let of = |top: f64| [0, 1, 2].map(|number| turn(&all, number, top));
    assert_eq!((of(89.0), of(90.0)), ([0, 1, 2], [0, 3, 4]));
}

/// A voice is asked as loud as its loudest note lets it, and heard as loud as it is written.
#[test]
fn a_voice_is_asked_in_full() {
    let timed = timed("!p!C2 !f!z E2 z z4|!mf!G4|\nw: a a a", "");
    let begun = |full| {
        let artist = Artist {
            full,
            ..artist(true)
        };
        let cast = cast(Artists::from([("someone".into(), vec![artist])]));
        let chorus = Chorus::new(&timed, cast, None).expect("it is played");
        let mut chorus = chorus.expect("there is a breath");
        chorus.meet(&timed, 10 * i64::from(HZ));
        chorus
    };
    let (plain, full) = (begun(None), begun(Some(4.0)));
    let mut top = f64::NEG_INFINITY;
    for breath in (0..timed.breaths()).filter_map(|k| timed.breath(k)) {
        top = timed.written(&breath).fold(top, |top, n| top.max(n.gain));
    }
    assert_eq!(full.tops.values().copied().collect::<Vec<_>>(), [top]);
    assert_eq!(plain.coming.len(), 3);
    for (plain, full) in plain.coming.iter().zip(&full.coming) {
        let loud = |c: &Coming| f64::from(c.making.as_ref().expect("here").line().loud);
        assert!((plain.gain + loud(plain) - full.gain - loud(full)).abs() < 1e-5);
        assert!(loud(full) <= 4.0 + 1e-5);
    }
    let loudest = |chorus: &Chorus| {
        let all = chorus.coming.iter();
        let all = all.map(|c| c.making.as_ref().expect("here").line().loud);
        all.fold(f32::NEG_INFINITY, f32::max)
    };
    assert!((loudest(&full) - 4.0).abs() < 1e-5, "{}", loudest(&full));
}

/// Another stream of the cast performs nothing that was performed, wherever it begins and with fewer who
/// play: only one more has a performance to come. What it plays is the same.
#[test]
fn the_next_stream_performs_only_what_is_new() {
    let timed = timed(TWO, "players = 8\n");
    let mut cast = cast(someone());
    let mut from_the_middle = |players: u16| {
        cast.section.players = players;
        let chorus = Chorus::new(&timed, cast.clone(), None).expect("it is sung");
        let mut chorus = chorus.expect("there are breaths");
        chorus.put((3 * u64::from(HZ) / 2, 0, 0), false);
        chorus.meet(&timed, 3 * i64::from(HZ) / 2 + 1);
        let performed = (chorus.coming.iter())
            .filter(|c| c.making.as_ref().is_some_and(|m| m.first.is_some()))
            .count();
        let out = played(&timed, &mut chorus, 40, |_, _| {});
        (performed, chorus.begun, out)
    };
    let (none, all, first) = from_the_middle(2);
    assert_eq!((none, all), (0, 4));
    let (performed, all, again) = from_the_middle(2);
    assert_eq!((performed, all), (4, 4));
    assert!(again == first);
    assert_eq!(from_the_middle(1).0, 2);
    assert_eq!(from_the_middle(3).0, 4);
    assert_eq!(from_the_middle(3).0, 6);
}

/// Whoever makes the breaths, and however many they are, it is the same samples; also where a stream
/// is put elsewhere while they are at work, and where two streams have one workshop.
#[test]
fn a_workshop_changes_nothing() {
    let three = "z C z E|z4|C4|\nw: a ma a\n";
    let whole = heard(&mut sung(three, ""), 13.0, 480);
    for threads in [0, 1, 4] {
        let workshop = crate::Workshop::new(threads, || {});
        assert_eq!(workshop.threads(), threads);
        let new = || {
            let stream = stream(three, "").sung_with(cast(someone()), &workshop);
            stream.expect("it is sung")
        };
        let (mut one, mut other) = (new(), new());
        heard(&mut other, 1.5, 480);
        other.reset();
        for block in [480, 37] {
            assert!(heard(&mut one, 13.0, block) == whole);
            assert!(heard(&mut other, 13.0, 480) == whole);
            one.reset();
            other.reset();
        }
    }
}

/// Where players go, those who sound fade out and the others are as loud as all were; of what is to come
/// whoever stays keeps what was done, and nothing is performed again. Who comes back plays the next breath.
#[test]
fn players_go_and_the_music_goes_on() {
    let abc = format!("C4|z E3|{}\nw: a a{}", "z G3|".repeat(9), " a".repeat(9));
    let timed = timed(&abc, "players = 8\n");
    let mut cast = cast(someone());
    cast.section.players = 6;
    let chorus = Chorus::new(&timed, cast, None).expect("it is played");
    let mut chorus = chorus.expect("there is a breath");
    let mut out = vec![0.0; 2 * 2 * HZ as usize];
    chorus.add(&timed, &mut out, false);
    let begun = chorus.begun;
    assert!(chorus.coming.len() > 6 && chorus.coming.iter().all(|c| c.gain == c.goal));
    chorus.seat(3);
    let first: Vec<_> = chorus
        .coming
        .iter()
        .filter(|c| c.origin + c.breath.at == 0)
        .collect();
    assert_eq!(first.iter().filter(|c| c.leaves).count(), 3);
    // The power of those who stay comes to that of all.
    let power: f64 = (first.iter().filter(|c| !c.leaves))
        .map(|c| (1.0 + c.player.copies.len() as f64) * libm::exp10(c.goal / 10.0))
        .sum();
    let gain = artist(true).gain;
    assert!((10.0 * libm::log10(power) - gain).abs() < 1e-6, "{power}");
    let later: Vec<_> = chorus
        .coming
        .iter()
        .filter(|c| c.origin + c.breath.at > 0)
        .collect();
    assert!(!later.is_empty() && later.iter().all(|c| c.player.number < 3));
    assert!(
        later
            .iter()
            .all(|c| c.gain == c.goal && c.gain < gain - 5.0)
    );
    // None of them was begun anew.
    assert!(later.iter().all(|c| c.serial <= begun) && chorus.begun == begun);
    chorus.add(&timed, &mut out, false);
    assert!(
        chorus
            .coming
            .iter()
            .all(|c| c.player.number < 3 && !c.leaves)
    );
    assert!(loud(&out, 0.0, 0.5) > 1e-3);
    chorus.seat(6);
    for _ in 0..4 {
        chorus.add(&timed, &mut out, false);
    }
    assert!(chorus.coming.iter().any(|c| c.player.number == 5));
}

/// A machine too slow for six players goes on with fewer and nothing is missed; one that does next to
/// nothing says so, and a quick one keeps all.
#[test]
fn a_slow_machine_goes_on_with_fewer() {
    let timed = timed(
        &format!("{}\nw:{}", "C3 z|".repeat(60), " a".repeat(60)),
        "players = 6\n",
    );
    let mut six = cast(someone());
    (six.section.players, six.yields) = (6, true);
    let play_as = |cast: Cast, a_second: usize| {
        let pieces = Arc::new(AtomicUsize::new(100_000));
        let hands = Weary {
            orders: Vec::new(),
            pieces: Arc::clone(&pieces),
        };
        let chorus = Chorus::new(&timed, cast, Some(Box::new(hands))).expect("it is played");
        let mut chorus = chorus.expect("there is a breath");
        while !chorus.ready(&timed, 800, false) {}
        let mut out = vec![0.0; 2 * HZ as usize / 10];
        let mut missed = 0;
        for _ in 0..600 {
            pieces.store(a_second / 10, Relaxed);
            chorus.add(&timed, &mut out, false);
            missed += chorus
                .coming
                .iter()
                .filter(|c| c.rises < 0.0 && !c.leaves)
                .count();
        }
        (chorus.cast.section.players, chorus.overtaxed(), missed)
    };
    let play = |a_second| {
        let mut cast = cast(someone());
        (cast.section.players, cast.yields) = (6, true);
        play_as(cast, a_second)
    };
    assert_eq!(play(100_000), (6, false, 0));
    // Six want some 270 pieces a second.
    assert_eq!(play(160), (3, false, 0));
    assert_eq!(play(100), (1, false, 0));
    let (players, overtaxed, _) = play(10);
    assert_eq!((players, overtaxed), (1, true));
    // The next piece begins with as many as this one ended with.
    assert_eq!(play_as(six.clone(), 160), (3, false, 0));
    assert_eq!(play_as(six, 100_000), (3, false, 0));
}

/// A breath as it is given to others.
#[cfg(feature = "std")]
pub(crate) fn someone_making() -> Box<Making> {
    let timed = timed(TWO, "");
    let networks = timed.networks().expect("it has them");
    let (artist, breath) = (artist(true), timed.breath(0).expect("a breath"));
    let line = line(
        &timed,
        (&networks, &[]),
        &breath,
        (&artist, artist.zero),
        breath.seed,
        None,
    );
    let artists = Arc::new(someone());
    Box::new(Making::new(&artists, ("someone", 0), line, None).expect("it can be sung"))
}

/// Hands that do only so many pieces of work, the most urgent first: a slow machine's.
#[derive(Debug)]
struct Weary {
    /// Each with its time.
    orders: Vec<(i64, u64, Box<Making>)>,
    /// Pieces that they still do.
    pieces: Arc<AtomicUsize>,
}

impl Hands for Weary {
    fn give(&mut self, serial: u64, spare: i64, making: Box<Making>) {
        self.orders.push((spare, serial, making));
    }

    fn recall(&mut self, serial: u64) -> Option<Box<Making>> {
        let k = self.orders.iter().position(|order| order.1 == serial)?;
        Some(self.orders.remove(k).2)
    }

    fn back(&mut self, _: Duration) -> Option<(u64, Box<Making>)> {
        let pieces = self.pieces.load(Relaxed);
        if self.orders.is_empty() || pieces == 0 {
            return None;
        }
        let all = self.orders.iter().enumerate();
        let (k, _) = all.min_by_key(|(_, order)| order.0)?;
        let (_, serial, mut making) = self.orders.remove(k);
        let now = pieces.min(20);
        (0..now).for_each(|_| making.go_on());
        self.pieces.store(pieces - now, Relaxed);
        Some((serial, making))
    }
}

/// Hands that take breaths in any order, and give them back when they like.
#[derive(Debug)]
struct Odd {
    orders: Vec<(u64, Box<Making>)>,
    chance: u64,
}

impl Odd {
    fn chance(&mut self, of: usize) -> usize {
        let next = self.chance.wrapping_mul(0x5851_F42D_4C95_7F2D);
        self.chance = next.wrapping_add(1);
        (self.chance >> 33) as usize % of
    }
}

impl Hands for Odd {
    fn give(&mut self, serial: u64, _: i64, making: Box<Making>) {
        self.orders.push((serial, making));
    }

    fn recall(&mut self, serial: u64) -> Option<Box<Making>> {
        let k = self.orders.iter().position(|order| order.0 == serial)?;
        (self.chance(3) == 0).then(|| self.orders.swap_remove(k).1)
    }

    fn back(&mut self, wait: Duration) -> Option<(u64, Box<Making>)> {
        if self.orders.is_empty() || (wait != Duration::MAX && self.chance(2) == 0) {
            assert!(wait != Duration::MAX, "nothing is out");
            return None;
        }
        let k = self.chance(self.orders.len());
        let (serial, mut making) = self.orders.swap_remove(k);
        for _ in 0..self.chance(40) {
            making.go_on();
        }
        Some((serial, making))
    }
}

/// Two voices, one of two breaths and one of three.
pub(crate) const SEVERAL: &str = "z C z E|z4|C4|\nw: a ma a\nV:2\nC4|z2 E2|C2 z2|\nw: a a ma\n";
pub(crate) const SECOND: &str = "[[voice]]\nid = \"2\"\nwords = true\n";

/// All of it, made by these hands; `begun` is done to each breath as it begins.
fn whole(hands: Option<Box<dyn Hands>>, mut begun: impl FnMut(&mut Coming)) -> Vec<f32> {
    let timed = timed(SEVERAL, SECOND);
    let chorus = Chorus::new(&timed, cast(someone()), hands).expect("it is sung");
    let mut chorus = chorus.expect("there are breaths");
    let mut out = vec![0.0; 2 * 13 * HZ as usize];
    let mut last = 0;
    for (k, block) in out.chunks_mut(2 * 480).enumerate() {
        chorus.meet(&timed, 480 * (k as i64 + 1));
        for coming in chorus.coming.iter_mut().filter(|c| c.serial > last) {
            begun(coming);
        }
        last = chorus.begun;
        chorus.add(&timed, block, false);
    }
    assert!(!chorus.sounds());
    out
}

/// In whatever order and slices the breaths are made, it is the same samples.
#[test]
fn the_order_changes_nothing() {
    let own = whole(None, |_| {});
    assert!(own.iter().any(|x| *x != 0.0));
    for chance in 0..6 {
        let orders = Vec::new();
        let odd = Odd { orders, chance };
        assert!(whole(Some(Box::new(odd)), |_| {}) == own, "{chance}");
    }
}

/// A breath whose work panics is not heard, whoever makes it, and all others are as they were.
#[test]
fn a_mishap_costs_one_breath() {
    let own = whole(None, |_| {});
    let fail = |coming: &mut Coming| {
        if coming.breath.channel == 1 && coming.breath.at < i64::from(HZ) {
            coming.making.as_mut().expect("it is here").fails = true;
        }
    };
    let without = whole(None, fail);
    let workshop = crate::Workshop::new(2, || {});
    assert!(whole(workshop.hands(), fail) == without);
    assert!(without != own);
    // The first breath of the second voice is over after 5 s, and sounds over the first of the first voice.
    let later = 2 * HZ as usize * 5;
    assert!(without[later..] == own[later..]);
    assert!(loud(&without, 1.2, 1.8) > 1e-3);
}

/// Hands that do ten pieces of each breath they are asked back, and write down what they are given.
#[derive(Debug)]
struct Noted {
    orders: Vec<(u64, Box<Making>)>,
    given: Arc<std::sync::Mutex<Vec<(u64, i64)>>>,
    idle: bool,
}

impl Hands for Noted {
    fn give(&mut self, serial: u64, spare: i64, making: Box<Making>) {
        self.given.lock().expect("no panic").push((serial, spare));
        self.orders.push((serial, making));
    }

    fn recall(&mut self, serial: u64) -> Option<Box<Making>> {
        let k = self.orders.iter().position(|order| order.0 == serial)?;
        self.idle.then(|| self.orders.swap_remove(k).1)
    }

    fn back(&mut self, _: Duration) -> Option<(u64, Box<Making>)> {
        if self.idle {
            return None;
        }
        let (serial, mut making) = self.orders.pop()?;
        (0..10).for_each(|_| making.go_on());
        Some((serial, making))
    }
}

/// Where several breaths are late, all of them are made by others until the last is there.
#[test]
fn late_breaths_go_out_again() {
    let (line, given) = ("C8|\nw: a\n", Arc::default());
    let (timed, mut chorus) = together(3, line, 8000);
    chorus.hands = Some(Box::new(Noted {
        orders: Vec::new(),
        given: Arc::clone(&given),
        idle: false,
    }));
    chorus.meet(&timed, 8480);
    assert!(chorus.catch_up(8480) > 0);
    let given = given.lock().expect("no panic");
    for serial in 1..=3 {
        let times = given.iter().filter(|order| order.0 == serial).count();
        assert!(times > 2, "{serial}: {times}");
    }
}

/// After a hurry a breath that is kept waits for others with its true time.
#[test]
fn a_hurry_leaves_no_false_time() {
    let line = format!("z2 C6-|{}C8|\nw: a\n", "C8-|".repeat(3));
    let given = Arc::default();
    let (timed, mut chorus) = together(2, &line, 0);
    chorus.hands = Some(Box::new(Noted {
        orders: Vec::new(),
        given: Arc::clone(&given),
        idle: true,
    }));
    chorus.meet(&timed, 800);
    let mut out = |hurry| {
        chorus.ready(&timed, 800, hurry);
        let times = core::mem::take(&mut *given.lock().expect("no panic"));
        times.last().map(|order| order.1)
    };
    assert!(out(false).expect("it is given") > 60_000_000);
    out(true);
    // Both are kept, the one that nobody has begun on too, and no order is left behind.
    assert_eq!(chorus.coming.len(), 2);
    assert!(chorus.coming.iter().all(|coming| coming.making.is_some()));
    chorus.add(&timed, &mut [0.0; 960], false);
    let last = given.lock().expect("no panic").last().map(|order| order.1);
    assert!(last.expect("it is given anew") < 5_000_000);
}

/// Two voices with the same line are moved each for itself, no breath by more than a quarter of the
/// rest beside it; and what a third voice sings moves neither.
#[test]
fn no_two_come_in_quite_together() {
    let line = "z2 C z E z/16 F z7/16 G z/|\nw: a ma a a\n";
    let words = |k: u32| WORDS.replace('1', &k.to_string());
    let perf = format!(
        "{}{}[loop]\nfrom = \"1\"\nrest = \"1/1\"\n",
        words(2),
        words(3)
    );
    // Of each breath of the voice: where it is written, where it ends, and how far it is moved.
    let of = |third: &str, apart: f64, voice: u16| -> Vec<[i64; 3]> {
        let piece = timed(&format!("{line}V:2\n{line}V:3\n{third}\n"), &perf);
        let breaths = (0..).map_while(|k| piece.breath(k));
        let own = breaths.zip(room(&piece)).map(|(breath, room)| {
            let by = moved(breath.seed, apart * f64::from(HZ), room);
            (breath, by)
        });
        own.filter(|(breath, _)| breath.channel == voice)
            .map(|(breath, by)| [breath.at, breath.at + breath.length as i64, by])
            .collect()
    };
    let [one, two] = [0, 1].map(|voice| of("z7 C|\nw: a", 0.1, voice));
    assert!(one.iter().zip(&two).all(|(a, b)| a[..2] == b[..2]));
    assert!(one.iter().zip(&two).any(|(a, b)| a[2].abs_diff(b[2]) > 80));
    for (voice, own) in (0..).zip([one, two]) {
        assert_eq!(own.len(), 4);
        for pair in own.windows(2) {
            let rest = pair[1][0] - pair[0][1];
            assert!(pair.iter().all(|breath| 4 * breath[2].abs() <= rest));
        }
        assert_eq!(of("C z6 C|\nw: a a", 0.1, voice), own);
        assert!(
            of("z7 C|\nw: a", 0.0, voice)
                .iter()
                .all(|breath| breath[2] == 0)
        );
    }
    // And it is heard.
    let mut own = artist(true);
    own.apart = 0.1;
    let artists = Artists::from([("someone".into(), vec![own])]);
    let mut moved = stream(TWO, "").sung_by(cast(artists)).expect("it is sung");
    assert!(heard(&mut moved, 5.0, 480) != heard(&mut sung(TWO, ""), 5.0, 480));
}

/// In the middle of a breath, the work before the first block is done a piece at a time, and the sound
/// is the same; in a hurry that breath comes in late, and all is the same from then on. Also where
/// others do the work.
#[test]
fn a_chorus_gets_ready() {
    gets_ready(&|| None);
    let workshop = crate::Workshop::new(2, || {});
    gets_ready(&|| workshop.hands());
}

fn gets_ready(hands: &dyn Fn() -> Option<Box<dyn Hands>>) {
    let timed = timed(TWO, "");
    let begun = || {
        let chorus = Chorus::new(&timed, cast(someone()), hands()).expect("it is sung");
        let mut chorus = chorus.expect("there are breaths");
        chorus.put((12_000, 0, 0), false);
        chorus
    };
    let whole = played(&timed, &mut begun(), 200, |_, _| {});
    let mut ready = begun();
    let pieces = (0..)
        .take(9999)
        .take_while(|_| !ready.ready(&timed, 800, false))
        .count();
    assert!(pieces > 1, "{pieces}");
    assert!(played(&timed, &mut ready, 200, in_time(&timed)) == whole);
    let mut hurried = begun();
    assert!(!hurried.ready(&timed, 800, false) && hurried.ready(&timed, 800, true));
    // It is there after 0.2 s, and the breath rings until 2.52 s.
    let mut in_time = in_time(&timed);
    let out = played(&timed, &mut hurried, 200, |k, chorus| {
        if k >= 4 {
            in_time(k, chorus);
        }
    });
    assert_eq!(out[0], 0.0);
    assert!(out != whole);
    glides(&out, &whole);
    let second = 2 * HZ as usize * 45 / 100;
    assert!(out[second..] == whole[second..] && loud(&whole, 0.45, 0.6) > 1e-3);
}

/// So many blocks of 50 ms, `first` done before each.
fn played(
    timed: &TimedScore<Vec<u8>>,
    chorus: &mut Chorus,
    blocks: usize,
    mut first: impl FnMut(usize, &mut Chorus),
) -> Vec<f32> {
    let mut out = vec![0.0; 2 * 400 * blocks];
    for (k, block) in out.chunks_mut(2 * 400).enumerate() {
        first(k, chorus);
        chorus.add(timed, block, false);
    }
    out
}

/// Has all there that the next block needs.
fn in_time(timed: &TimedScore<Vec<u8>>) -> impl FnMut(usize, &mut Chorus) {
    |_, chorus| while !chorus.ready(timed, 400, false) {}
}

/// `out` is `whole` from place to place, more or less strong, and that changes by no more than a sample
/// of [`DOWN`] at each.
fn glides(out: &[f32], whole: &[f32]) {
    let mut last: Option<(usize, f64)> = None;
    for (k, (out, whole)) in out.iter().zip(whole).step_by(2).enumerate() {
        if whole.abs() < 1e-4 {
            continue;
        }
        let share = f64::from(out / whole);
        assert!((0.0..=1.0).contains(&share), "{share} at {k}");
        if let Some((before, old)) = last {
            let most = (k - before) as f64 / (DOWN * f64::from(HZ)) + 1e-4;
            assert!((share - old).abs() <= most, "{old} to {share} at {k}");
        }
        last = Some((k, share));
    }
}

/// Hands that no block may wait for, and that do nothing while they are `idle`.
#[derive(Debug)]
struct Slow {
    orders: Vec<(u64, Box<Making>)>,
    idle: Arc<core::sync::atomic::AtomicBool>,
}

impl Hands for Slow {
    fn give(&mut self, serial: u64, _: i64, making: Box<Making>) {
        self.orders.push((serial, making));
    }

    fn recall(&mut self, _: u64) -> Option<Box<Making>> {
        None
    }

    fn back(&mut self, wait: Duration) -> Option<(u64, Box<Making>)> {
        assert!(wait <= Duration::from_millis(1), "a block waits");
        if self.idle.load(core::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        let (serial, mut making) = self.orders.pop()?;
        (0..10).for_each(|_| making.go_on());
        Some((serial, making))
    }
}

/// Where nobody works for a while, no block waits: a section fades out before its sound ends, all of it
/// together, and comes in again where the music is.
#[test]
fn a_breath_that_runs_dry_comes_in_again() {
    use core::sync::atomic::{AtomicBool, Ordering};
    let abc = format!("{}C8|\nw: a\n", "C8-|".repeat(4));
    let timed = timed(&abc, "players = 8\n");
    let idle = Arc::new(AtomicBool::new(false));
    let begun = |hands| {
        let chorus = Chorus::new(&timed, cast(someone()), hands).expect("it is sung");
        chorus.expect("there are breaths")
    };
    let whole = played(&timed, &mut begun(None), 360, |_, _| {});
    let at = |seconds: usize| 2 * seconds * HZ as usize;
    // No longer than it is heard; until its sound comes from just before the block; and for long.
    for until in [0, 161, 240] {
        let orders = Vec::new();
        let slow = Slow {
            orders,
            idle: Arc::clone(&idle),
        };
        let mut chorus = begun(Some(Box::new(slow)));
        in_time(&timed)(0, &mut chorus);
        let mut dry = false;
        let out = played(&timed, &mut chorus, 360, |k, chorus| {
            dry |= chorus.coming[0].share == 0.0;
            idle.store(k >= 60 && (!dry || k < until), Ordering::Relaxed);
        });
        assert!(dry);
        glides(&out, &whole);
        assert!(out[..at(3)] == whole[..at(3)] && loud(&whole, 1.0, 3.0) > 1e-3);
        if until == 240 {
            assert!(loud(&whole, 11.0, 12.0) > 1e-3 && loud(&out, 11.0, 12.0) == 0.0);
        }
        assert!(out[at(15)..] == whole[at(15)..] && loud(&whole, 15.0, 16.0) > 1e-3);
    }
}

/// Without hands the blocks do no work on one that is late, but whoever has time to spare; and it is let
/// go when it is over.
#[test]
fn what_is_late_waits_for_what_is_not() {
    for spare in [false, true] {
        let (timed, mut chorus) = late_beside_one_in_time();
        // Each of the late ones is over with the first work on it.
        for late in &mut chorus.coming[..2] {
            late.making.as_mut().expect("it is here").fails = true;
        }
        let out = played(&timed, &mut chorus, 180, |k, chorus| {
            for coming in &chorus.coming {
                let late = coming.breath.channel < 2;
                assert_eq!(coming.share, f64::from(!late));
                assert!(!late || !coming.done);
            }
            if spare && k == 100 {
                assert!(chorus.late_work() && chorus.coming[1].done);
            }
        });
        assert!(loud(&out, 5.0, 7.0) > 1e-3);
        assert!(!chorus.sounds() && !chorus.late_work());
    }
}

/// Of two that are late the one that is there soonest comes first, though it began first and all of its
/// sound is over; with hands too, and after those that are not late.
#[test]
fn the_late_one_that_is_nearly_there_comes_first() {
    let (timed, mut chorus) = late_beside_one_in_time();
    chorus.coming[0].first = chorus.resampler.steps(22.0);
    assert_eq!(chorus.next_late(), Some(0));
    let given = Arc::default();
    chorus.hands = Some(Box::new(Noted {
        orders: Vec::new(),
        given: Arc::clone(&given),
        idle: true,
    }));
    chorus.add(&timed, &mut [0.0; 800], false);
    let mut given = given.lock().expect("no panic").clone();
    given.sort_by_key(|order| order.1);
    let voices = given.iter().map(|(serial, _)| {
        let coming = chorus.coming.iter().find(|c| c.serial == *serial);
        coming.expect("it is on its way").breath.channel
    });
    assert_eq!(voices.collect::<Vec<_>>(), [2, 0, 1]);
}

/// From 24 s on, after a hurry: two breaths that end at 32 s, one from the beginning and one from 8 s,
/// and a third to come at 28 s.
fn late_beside_one_in_time() -> (TimedScore<Vec<u8>>, Chorus) {
    let abc = "C8-|C8-|C8-|C8|\nw: a\nV:2\nz8|C8-|C8-|C8|\nw: a\nV:3\nz8|z8|z8|z4 C4|\nw: a\n";
    let timed = timed(abc, &format!("{SECOND}{}", SECOND.replace('2', "3")));
    let chorus = Chorus::new(&timed, cast(someone()), None).expect("it is sung");
    let mut chorus = chorus.expect("there are breaths");
    chorus.put((24 * u64::from(HZ), 0, 0), false);
    chorus.ready(&timed, 400, true);
    (timed, chorus)
}

/// So many voices, each with the same line, from the stream's sample `from`.
fn together(voices: u32, line: &str, from: u64) -> (TimedScore<Vec<u8>>, Chorus) {
    let voice = |k: u32| {
        if k == 1 {
            line.into()
        } else {
            format!("V:{k}\n{line}")
        }
    };
    let words = |k: u32| WORDS.replace('1', &k.to_string());
    let abc: String = (1..=voices).map(voice).collect();
    let timed = timed(&abc, &(2..=voices).map(words).collect::<String>());
    let chorus = Chorus::new(&timed, cast(someone()), None).expect("it is sung");
    let mut chorus = chorus.expect("there are breaths");
    chorus.put((from, 0, 0), false);
    (timed, chorus)
}

/// With time for one of two voices, one is there.
#[test]
fn few_are_late_in_a_hurry() {
    let line = "C8|\nw: a\n";
    let (timed, mut alone) = together(1, line, 8000);
    let ready = |_: &usize| !alone.ready(&timed, 800, false);
    let pieces = (0..9999).take_while(ready).count();
    let (timed, mut both) = together(2, line, 8000);
    assert!((0..pieces).all(|_| !both.ready(&timed, 800, false)));
    both.ready(&timed, 800, true);
    let there = both.coming.iter().filter(|coming| coming.share == 1.0);
    assert_eq!((there.count(), both.coming.len()), (1, 2));
}

/// Long breaths that begin soon after the stream leave no work for the moment they sound, and whoever
/// helps, their first sound is there before it begins.
#[test]
fn a_long_breath_soon_after_is_ready_too() {
    let line = format!("z2 C6-|{}C8|\nw: a\n", "C8-|".repeat(3));
    let (timed, mut chorus) = together(2, &line, 0);
    assert!((0..9999).any(|_| chorus.ready(&timed, 2400, false)));
    for block in 1..=100 {
        let to = 400 * block;
        chorus.meet(&timed, to);
        assert_eq!(chorus.catch_up(to), 0, "at {to}");
        chorus.add(&timed, &mut [0.0; 800], false);
    }
    let workshop = crate::Workshop::new(1, || {});
    let (timed, mut chorus) = together(2, &line, 0);
    chorus.hands = workshop.hands();
    assert!((0..9999).any(|_| chorus.ready(&timed, 2400, false)));
    assert_eq!(chorus.coming.len(), 2);
    assert!(chorus.coming.iter().all(|coming| !coming.sound.is_empty()));
}

/// A long passage of a loop's next pass has the time before it that it needs, though short ones come
/// before it, and is met once.
#[test]
fn a_long_passage_after_the_turn_is_begun_early() {
    let abc = format!("{}C2 z4 C2|", "C8|".repeat(4));
    let perf = "[loop]\nfrom = \"1\"\nrest = \"0\"\n[[voice]]\nid = \"1\"\ngate = \"1\"\n";
    let score = score(&format!("{HEAD}{abc}"), perf);
    let play = Playback::default().network("1", "someone");
    let packed = pack(&score, &play, &patches(), &PlaybackLimits::DEFAULT).expect("it packs");
    let built = TimedScore::build(&packed, HZ, Quality::Auto).expect("it is timed");
    let timed = TimedScore::new(built.bytes().to_vec()).expect("bytes");
    let breath = timed
        .breath(timed.breaths_body())
        .expect("the body's first");
    let (pass, rate) = (timed.loop_length() as i64, i64::from(HZ));
    assert!(breath.length as i64 > pass / 2);
    let begins = pass + breath.at - lead(&breath) - AHEAD * rate;
    let chorus = Chorus::new(&timed, cast(someone()), None).expect("it is sung");
    let mut chorus = chorus.expect("there are breaths");
    let origins = timed.origins();
    let first = origins.origin as i64;
    let met = |chorus: &Chorus| {
        chorus
            .coming
            .iter()
            .filter(|c| c.origin == first + pass)
            .count()
    };
    chorus.meet(&timed, first + begins);
    assert_eq!(met(&chorus), 0);
    chorus.meet(&timed, first + begins + 1);
    assert_eq!(met(&chorus), 1);
    chorus.meet(&timed, first + pass);
    let mut all: Vec<_> = chorus.coming.iter().map(|c| (c.origin, c.at)).collect();
    all.sort_unstable();
    let many = all.len();
    all.dedup();
    assert_eq!((all.len(), met(&chorus)), (many, 1));
}

/// The Music quality's share is the patches': the networks' sections are as large as they are written,
/// whatever it is.
#[test]
fn a_section_is_whole_at_every_quality() {
    for tier in 0..4 {
        let timed = timed_at(TWO, "players = 8\n", Quality::Tier(tier));
        let mut cast = cast(someone());
        cast.section.players = 2;
        let chorus = Chorus::new(&timed, cast, None).expect("it is sung");
        let mut chorus = chorus.expect("there are breaths");
        chorus.meet(&timed, 1);
        let copies: Vec<usize> = (chorus.coming.iter())
            .map(|coming| coming.player.copies.len())
            .collect();
        // Of both breaths.
        assert_eq!(copies, [2; 4], "{tier}");
    }
}

/// A click of a player with two copies is heard three times, each in its place and as loud as the
/// others, the last after the player has ended.
#[test]
fn copies_are_heard_late() {
    let timed = timed(TWO, "players = 3\n");
    let mut cast = cast(someone());
    cast.section.players = 1;
    let chorus = Chorus::new(&timed, cast, None).expect("it is sung");
    let mut chorus = chorus.expect("there are breaths");
    chorus.meet(&timed, 1);
    let coming = &mut chorus.coming[0];
    (coming.at, coming.first, coming.making, coming.done) = (0, 0, None, true);
    // Low enough to pass the stream's rate, and short: 10 ms from 50 ms on.
    let of = |k: usize| libm::sinf(k as f32 * core::f32::consts::PI / 441.0);
    coming.sound = vec![0.0; 2205];
    coming.sound.extend((0..441).map(of));
    let ended = 480;
    let expected: Vec<f64> = core::iter::once(0.0)
        .chain(coming.player.copies.iter().map(|copy| copy.late(480, HZ)))
        .collect();
    let mut out = vec![0.0; 2 * 2000];
    for (k, block) in out.chunks_mut(2 * 100).enumerate() {
        let span = 100 * k as i64..100 * (k as i64 + 1);
        chorus.coming[0].add(&timed, &chorus.resampler, span, block, true);
    }
    let left: Vec<f32> = out.iter().step_by(2).copied().collect();
    let at = |late: f64| (440.0 + late) as usize;
    let own = left[at(0.0)];
    assert!(own > 1e-3);
    for late in &expected {
        assert!((left[at(*late)] / own - 1.0).abs() < 0.05, "{late}");
        // Silent before it and after it.
        for beside in [at(*late) - 60, at(*late) + 60] {
            assert!(left[beside].abs() < own / 50.0, "{late}, {beside}");
        }
    }
    assert!(expected[1] > 100.0 && at(expected[2]) > ended);
    assert!(left[at(expected[2]) + 60..].iter().all(|x| *x == 0.0));
}

/// A voice of eight: three are performed, each their own way, and the rest are copies of them. It
/// is the same sound from the middle and in any blocks.
#[test]
fn a_section_is_players_and_their_copies() {
    let eight = |abc: &str| sung(abc, "players = 8\n");
    let out = heard(&mut eight(TWO), 5.0, 480);
    assert!(loud(&out, 1.3, 1.9) > 1e-3);
    for block in [37, 24_000, 30_000, 48_000] {
        assert!(heard(&mut eight(TWO), 5.0, block) == out, "{block}");
    }
    let (mut first, mut later) = (eight(TWO), eight(TWO));
    heard(&mut first, 1.5, 480);
    later.reset_at(first.mark()).expect("the mark holds");
    let from = 2 * 3 * HZ as usize / 2;
    assert!(heard(&mut later, 3.0, 480) == out[from..from + 2 * 3 * HZ as usize]);
    let timed = timed(TWO, "players = 8\n");
    let chorus = Chorus::new(&timed, cast(someone()), None).expect("it is sung");
    let mut chorus = chorus.expect("there are breaths");
    chorus.add(&timed, &mut [0.0; 2 * 20_000], false);
    let mut kept = chorus.cast.kept.clone();
    let mut performed: Vec<_> = (chorus.coming.iter().map(|c| c.key)).collect();
    performed.dedup();
    assert_eq!(performed.len(), 6);
    let performed: Vec<_> = performed.into_iter().map(|key| kept.find(key)).collect();
    assert!(performed[0].is_some() && performed[0] != performed[1] && performed[1] != performed[2]);
}

/// A stream that begins far inside a passage as it is heard makes little of what is over, and sounds; so
/// does a passage that fell behind.
#[test]
fn it_comes_in_where_a_long_passage_is() {
    let score = score(
        &format!("{HEAD}{}", "C8|".repeat(5)),
        "[[voice]]\nid = \"1\"\ngate = \"1\"\n",
    );
    let playback = Playback::default().network("1", "someone");
    let packed = pack(&score, &playback, &patches(), &PlaybackLimits::DEFAULT).expect("it packs");
    let timed = TimedScore::build(&packed, HZ, Quality::Auto).expect("it is timed");
    let timed = TimedScore::new(timed.bytes().to_vec()).expect("it reads");
    let begun = |from: u64| {
        let chorus = Chorus::new(
            &timed,
            cast(Artists::from([("someone".into(), vec![artist(false)])])),
            None,
        );
        let mut chorus = chorus.expect("it is played").expect("there is a breath");
        chorus.put((from * u64::from(HZ), 0, 0), false);
        chorus
    };
    let pieces = |chorus: &mut Chorus| {
        (0..)
            .take_while(|_| !chorus.ready(&timed, 400, false))
            .count()
    };
    let mut chorus = begun(30);
    let (first, late) = (pieces(&mut begun(0)), pieces(&mut chorus));
    assert!(
        late < first + 40,
        "{late} pieces, and {first} from the beginning"
    );
    let mut out = vec![0.0; 2 * 4000];
    chorus.add(&timed, &mut out, false);
    assert!(loud(&out, 0.1, 0.5) > 1e-3);
    let mut behind = begun(0);
    behind.ready(&timed, 400, true);
    behind.position = 30 * u64::from(HZ);
    assert!(pieces(&mut behind) <= late);
    let out = played(&timed, &mut behind, 20, |_, _| {});
    assert!(out[0] == 0.0 && loud(&out, 0.5, 1.0) > 1e-3);
}

/// What one who plays by real dynamics is given of a breath, up to the stream that has it.
#[test]
fn a_piece_is_played_by_real_dynamics() {
    let dynamics = crate::told::Dynamics([
        [-13.0, -9.5, -9.5],
        [-10.5, -7.0, -7.0],
        [-4.8, 0.0, 0.0],
        [-1.0, 10.5, 10.5],
        [2.0, 13.0, 13.0],
    ]);
    let player = Artist {
        dynamics: Some(dynamics),
        manner: Vec::new(),
        ..artist(false)
    };
    let timed = timed("!p!C !f!E|\nw: a a\n", "");
    let networks = timed.networks().unwrap();
    let breath = timed.breath(0).unwrap();
    let line = line(
        &timed,
        (&networks, &[]),
        &breath,
        (&player, player.zero),
        1,
        None,
    );
    assert_eq!(
        (line.dynamics.len(), line.back.len(), line.loud),
        (2, 2, 0.0)
    );
    let [soft, loud] = [line.dynamics[0], line.dynamics[1]];
    assert!(soft < loud);
    assert_eq!(
        line.manner,
        [soft / 10.0, loud / 10.0, loud / 10.0, loud / 10.0]
    );
    let artists = Artists::from([("someone".into(), vec![player])]);
    assert!(
        stream("!p!C !f!E|\nw: a a\n", "")
            .sung_by(cast(artists))
            .is_ok()
    );
}

/// Several who are all held down, all the time: one line for each breath.
#[cfg(feature = "watched")]
#[test]
fn a_breath_that_is_held_down_is_told_of_once() {
    use alloc::sync::Arc;
    use std::sync::Mutex;

    let mut low = artist(true);
    low.usual[0][0] -= 100.0;
    let told = Arc::new(Mutex::new(Vec::new()));
    let tell = Arc::clone(&told);
    let cast = cast(Artists::from([("someone".into(), vec![low])]))
        .watched(move |held| tell.lock().unwrap().push(held));
    let stream = (stream(TWO, "players = 8\n").sung_by(cast)).expect("it is sung");
    heard(&mut { stream }, 5.0, 480);
    let told = told.lock().unwrap();
    let [first, second] = &told[..] else {
        panic!("{told:?}");
    };
    assert!(
        (first.at - 1.0).abs() < 0.2 && (second.at - 3.0).abs() < 0.2,
        "{told:?}"
    );
    for held in [first, second] {
        assert_eq!((&*held.artist, held.channel), ("someone", 0));
        assert!(held.off > 3.0 && held.seconds > 0.1, "{held}");
    }
}

/// One who plays by real dynamics is held down: it is told of what the mark means to it, not of 0 dB.
#[cfg(feature = "watched")]
#[test]
fn what_a_player_held_down_was_asked_for_counts_its_real_dynamics() {
    use alloc::sync::Arc;
    use std::sync::Mutex;

    let mut low = Artist {
        dynamics: Some(crate::told::Dynamics(
            [-13.0, -10.0, -5.0, -1.0, 2.0].map(|mark| [mark, 11.0, 12.0]),
        )),
        manner: Vec::new(),
        ..artist(false)
    };
    low.usual[0][0] -= 100.0;
    let told = Arc::new(Mutex::new(Vec::new()));
    let tell = Arc::clone(&told);
    let cast = cast(Artists::from([("someone".into(), vec![low])]))
        .watched(move |held| tell.lock().unwrap().push(held));
    let stream = (stream("C E|\nw: a a\n", "").sung_by(cast)).expect("it is played");
    heard(&mut { stream }, 3.0, 480);
    let told = told.lock().unwrap();
    assert!(
        told.first().is_some_and(|held| held.asked == 12.0),
        "{told:?}"
    );
}
