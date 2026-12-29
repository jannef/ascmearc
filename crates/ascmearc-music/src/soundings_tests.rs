//! That what is made again is what was heard, and how far each stage listens: one step of what it is given is changed,
//! and what of its sound moves is looked at.

use alloc::collections::BTreeMap;
use std::sync::Mutex;

use ascmearc_neural::{Colour, Desk, Dip, HOP, Moment, Peak, Pose, Sieve, Wish};

use super::super::tests::{SECOND, SEVERAL, cast, heard, someone, stream, timed};
use super::*;
use crate::MusicStream;
use crate::sing::tests::{artist, line, rehearsed};
use crate::sing::{Off, Rehearsal, Studio, Take};

type Told = Arc<Mutex<BTreeMap<SoundingId, u64>>>;

/// A breath made anew from what it was asked for, with what its stages made.
fn again(sounding: &Sounding) -> (u64, crate::sing::Seen) {
    let artists = someone();
    let artist = &artists[&*sounding.artist.0][sounding.artist.1];
    let mut rehearsal = Rehearsal::new(artist, &sounding.line).unwrap();
    while rehearsal.go_on(artist) {}
    let sung = rehearsal.performance().unwrap();
    let mut take = Take::new(artist, &sounding.line, &sung).unwrap().seen();
    let (mut studio, mut sound) = (Studio::new(artist), Vec::new());
    while take.go_on(artist, &mut studio, &mut sound) {}
    let seen = take.stages().unwrap();
    assert!(seen.voice.len() >= sound.len() && seen.spoken.len() >= sound.len());
    assert!(!seen.wishes.is_empty());
    (hashed(UNHEARD, &sound), seen)
}

/// To the bit, however the stream was played: other blocks, from the middle, and with a workshop.
#[test]
fn a_breath_made_again_is_the_one_that_was_heard() {
    let told = |workshop: Option<&crate::Workshop>| {
        let all = Told::default();
        let keep = Arc::clone(&all);
        let cast = cast(someone()).told_sounds(move |id, hash| {
            let before = keep.lock().unwrap().insert(id, hash);
            assert!(before.is_none_or(|before| before == hash));
        });
        let stream = stream(SEVERAL, SECOND);
        let sung = match workshop {
            Some(workshop) => stream.sung_with(cast, workshop),
            None => stream.sung_by(cast),
        };
        (sung.unwrap(), all)
    };
    let (mut whole, all) = told(None);
    let opening = whole.opening() as i64;
    heard(&mut whole, 1.5, 480);
    let mark = whole.mark();
    heard(&mut whole, 11.5, 480);
    let all = all.lock().unwrap().clone();

    let (fresh, _) = told(None);
    let (breaths, struck) = fresh.written(13 * 8000);
    let all_of = fresh.soundings(13 * 8000);
    assert!(all_of.struck.is_empty() && all_of.unsung.is_empty());
    let soundings = all_of.sung;
    // What is written is that, before anybody sings it.
    let theirs: Vec<_> = breaths.iter().map(|(at, one)| (*at, one.seed)).collect();
    let mut asked: Vec<_> = (soundings.iter())
        .map(|one| (one.at, one.breath.seed))
        .collect();
    asked.dedup_by_key(|one| one.1);
    assert!(struck.is_empty());
    let seeds = |all: &[(i64, u64)]| all.iter().map(|one| one.1).collect::<Vec<_>>();
    assert_eq!(seeds(&theirs), seeds(&asked));
    // Each is moved a little against its beat.
    let near = |(a, b): (&(i64, u64), &(i64, u64))| (a.0 - b.0).abs() < 800;
    assert!(theirs.iter().zip(&asked).all(near));
    assert_eq!((soundings.len(), all.len()), (5, 5));
    for sounding in &soundings {
        assert_eq!(all[&sounding.id()], again(sounding).0);
    }

    let workshop = crate::Workshop::new(2, || {});
    for (workshop, block) in [(None, 37), (Some(&workshop), 480)] {
        let (mut from_there, some) = told(workshop);
        from_there.reset_at(mark).unwrap();
        heard(&mut from_there, 11.5, block);
        let some = some.lock().unwrap();
        // The time before the first beat is gone, and no other.
        let whole = |(origin, seed, player): &SoundingId| all[&(origin + opening, *seed, *player)];
        assert!(some.len() >= 3 && some.iter().all(|(id, hash)| whole(id) == *hash));
    }
}

/// It is told of, and not left out.
#[test]
fn a_breath_that_nobody_can_begin_is_among_them() {
    let timed = super::super::tests::timed(SEVERAL, SECOND);
    let chorus = Chorus::new(&timed, cast(someone()), None);
    let mut chorus = chorus.unwrap().unwrap();
    chorus.cast.artists = Default::default();
    let all = chorus.soundings(&timed, 13 * 8000);
    assert_eq!((all.sung.len(), all.unsung.len()), (0, 5));
}

/// How far before `at` and after it `sound` differs, if what it is made of differs there; `own` gives the place of one
/// of its samples.
fn moved(at: usize, own: impl Fn(usize) -> f64, sound: impl Fn(bool) -> Vec<f32>) -> [f64; 2] {
    let (still, other) = (sound(false), sound(true));
    let differs = |k: &usize| still[*k].to_bits() != other[*k].to_bits();
    let first = (0..still.len()).find(differs).expect("something moved");
    let last = (0..still.len()).rfind(differs).unwrap_or(first);
    [at as f64 - own(first), own(last) - at as f64]
}

/// A sample hears what lies `reach` before it, so what moves does so `reach` after, and the other way. No further than
/// is said, and at least half as far.
fn holds(name: &str, [before, after]: [usize; 2], [ahead, behind]: [f64; 2]) {
    for (said, found) in [(before, behind), (after, ahead)] {
        let said = said as f64;
        assert!(
            found <= said && 2.0 * found >= said,
            "{name}: {said}, but {found}"
        );
    }
}

fn noise(samples: usize, more: Option<usize>) -> Vec<f32> {
    let one = |k: usize| ((k * 7919 % 1000) as f32 - 500.0) / 1000.0;
    let mut sound: Vec<f32> = (0..samples).map(one).collect();
    more.into_iter().for_each(|at| sound[at] += 5.0);
    sound
}

fn a_pose() -> Pose {
    let peak = |k: usize| Peak {
        hertz: 700.0 + 900.0 * k as f32,
        width: 200.0,
        level: -5.0 * k as f32,
    };
    let dip = Dip {
        hertz: 1800.0,
        gain: -1.0,
        q: 2.0,
    };
    Pose {
        hertz: 200.0,
        open: 0.6,
        round: 0.3,
        tilt: 6.0,
        gain: -10.0,
        lowpass: 9000.0,
        highpass: 50.0,
        peaks: core::array::from_fn(peak),
        dips: [dip; 3],
    }
}

#[test]
fn the_stages_of_a_sound_listen_as_far_as_is_said() {
    let artist = artist(true);
    let reach = Reach::new(&artist, 48_000);
    let own = |k: usize| k as f64;
    let limited = |more: bool| {
        let mut sound = noise(20_000, more.then_some(10_000));
        let limiter = Limiter::new(0.0, 16.0, 23.0);
        limiter.unwrap().limit(&mut sound);
        sound.split_off(Limiter::LATE)
    };
    holds("limiter", reach.limiter, moved(10_000, own, limited));

    let said: Vec<_> = line().said.iter().map(|(said, _)| *said).collect();
    let speech = &artist.mouth.as_ref().unwrap().speech;
    // Under a consonant, wherever in a step it is.
    for at in 22_000..22_000 + Words::STEP {
        let spoken = |more: bool| {
            let mut sound = noise(27_500, more.then_some(at));
            let poses = vec![a_pose(); 125];
            let mut words = Words::new(speech, &said, 1.0, 3, (poses, &[])).unwrap();
            let (mut sieve, mut room) = (Sieve::new(), speech.room());
            for step in sound.as_chunks_mut::<{ Words::STEP }>().0 {
                words.pass(step, &mut sieve, (speech, &mut room));
            }
            sound.split_off(Words::LATE)
        };
        holds("words", reach.words, moved(at, own, spoken));
    }

    for to in [48_000, 24_000, 8000] {
        let resampler = Resampler::new(RATE, to);
        let heard = |more: bool| {
            let sound = noise(1000, more.then_some(500));
            let steps = (0..800).map(|k| k * resampler.stride());
            steps.map(|step| resampler.sample(&sound, step)).collect()
        };
        let own = |k: usize| k as f64 * f64::from(RATE) / f64::from(to);
        let reach = Reach::new(&artist, to).resampler;
        holds("resampler", reach, moved(500, own, heard));
    }
}

/// With a singer whose answers are made calm and one whose are not, with the mouth's colour and without.
#[test]
fn the_voice_listens_as_far_as_is_said_but_for_its_pitch() {
    let artist = artist(true);
    let calm = Artist {
        singer: artist.singer.clone().calmed(),
        ..self::artist(true)
    };
    let wish = Wish {
        hertz: 200.0,
        level: 20.0,
        bright: -12.0,
        voiced: 1.0,
        vowels: [1.0, 0.0, 0.0, 0.0, 0.0],
        life: 1.0,
        breath: 0.0,
    };
    let (frames, at) = (300, 150);
    for (artist, coloured) in [
        (&artist, false),
        (&artist, true),
        (&calm, false),
        (&calm, true),
    ] {
        let found = |change: fn(&mut Wish)| {
            let sung = |more: bool| {
                let late = Voice::late(&artist.voice, &artist.singer);
                let mut wishes = vec![wish; frames + late.div_ceil(HOP)];
                if more {
                    change(&mut wishes[at]);
                }
                let mut voice = Voice::new(&artist.voice, frames, 3);
                if coloured {
                    let colour = Colour {
                        pose: a_pose(),
                        share: 0.5,
                    };
                    voice = voice.coloured(vec![colour; frames]);
                }
                let mut desk = Desk::new(&artist.voice);
                let mut sound = vec![0.0; wishes.len() * HOP];
                for (wishes, sound) in wishes.chunks(8).zip(sound.chunks_mut(8 * HOP)) {
                    voice.sing(&artist.voice, &artist.singer, wishes, sound, &mut desk);
                }
                sound.split_off(late)
            };
            moved(at * HOP, |k| k as f64, sung)
        };
        let reach = Reach::new(artist, 48_000).voice;
        holds("level", reach, found(|wish| wish.level += 3.0));
        holds("bright", reach, found(|wish| wish.bright += 3.0));
        holds("voiced", reach, found(|wish| wish.voiced = 0.0));
        // The pulse has turned further, for as long as it sounds.
        let [ahead, behind] = found(|wish| wish.hertz *= 1.1);
        assert!(ahead <= reach[1] as f64 && behind > 2.0 * reach[0] as f64);
    }
}

/// The performer hears the notes to come, and what one note asks for is heard in the steps of another.
#[test]
fn the_performer_listens_to_all_of_its_breath() {
    let artist = artist(true);
    let first = rehearsed(&artist, &line()).moments;
    let mut other = line();
    let last = other.notes.len() - 1;
    other.notes[last].key += 1.0;
    let begins = other.notes[last].on;
    let other = rehearsed(&artist, &other).moments;
    let level = |moment: &Moment| moment.level.to_bits();
    let differs = (first.iter().zip(&other)).position(|(a, b)| level(a) != level(b));
    let at = differs.expect("something moved") as f32 / 100.0;
    assert!(at < begins, "{at} s, and the note begins at {begins} s");
}

/// Each voice by itself, and together they are the whole, from the middle too.
#[test]
fn a_voice_muted_leaves_the_others_as_they_were() {
    let made = |muted: &[u16], from: Option<f64>| {
        let timed = timed(SEVERAL, SECOND).without(muted.iter().copied().collect());
        let mut stream = MusicStream::new(timed)
            .unwrap()
            .sung_by(cast(someone()))
            .unwrap();
        if let Some(from) = from {
            let mut before = super::super::tests::stream(SEVERAL, SECOND);
            heard(&mut before, from, 480);
            stream.reset_at(before.mark()).unwrap();
        }
        heard(&mut stream, 6.0, 480)
    };
    for from in [None, Some(1.5)] {
        let [whole, one, two] = [&[][..], &[1], &[0]].map(|muted| made(muted, from));
        assert!(one != whole && two != whole && one.iter().any(|x| *x != 0.0));
        let sum = one.iter().zip(&two).map(|(a, b)| a + b);
        let apart = sum.zip(&whole).map(|(sum, whole)| (sum - whole).abs());
        assert!(apart.fold(0.0, f32::max) < 1e-6);
        assert!(made(&[0, 1], from).iter().all(|x| *x == 0.0));
    }
}

/// A stage left out takes only its own part away: the consonants' noise is the same over a voice with its own noise
/// and over one without.
#[test]
fn a_stage_left_out_leaves_the_rest_as_it_was() {
    let made = |consonants, breath, limiter| {
        let off = Off {
            consonants,
            breath,
            limiter,
        };
        let stream = stream(SEVERAL, SECOND);
        let mut stream = stream.sung_by(cast(someone()).without(off)).unwrap();
        heard(&mut stream, 6.0, 480)
    };
    let apart =
        |a: &[f32], b: &[f32]| -> Vec<f32> { a.iter().zip(b).map(|(a, b)| a - b).collect() };
    let most = |sound: Vec<f32>| sound.into_iter().map(f32::abs).fold(0.0, f32::max);
    let [whole, smooth] = [false, true].map(|breath| made(false, breath, true));
    let noises = [(&whole, false), (&smooth, true)];
    let [one, two] = noises.map(|(with, breath)| apart(with, &made(true, breath, true)));
    let loud = most(one.clone());
    assert!(loud > 1e-3, "{loud}");
    assert!(most(apart(&one, &two)) < 1e-3 * loud);
    assert!(most(apart(&whole, &smooth)) > 1e-3);
    // Unlimited it is louder.
    assert!(most(whole) > most(made(false, false, false)));
}
