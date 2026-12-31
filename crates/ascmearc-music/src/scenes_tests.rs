//! A programme beside the same score in one piece: every note, passage, swell, and the hall over its lines.

use alloc::sync::Arc;
use alloc::vec::Vec;

use ascmearc_score::perform::file::Spanned;
use ascmearc_score::score::Score;
use ascmearc_score::time::Time;
use ascmearc_synth::InTurn;

use crate::chorus::tests::SECTION;
use crate::hall_tests::HALL;
use crate::networks_tests::{HEAD, WORDS, alphabet};
use crate::packed::{PlaybackLimits, pack_sung};
use crate::playback::{Playback, Scene};
use crate::scenes::{Reel, Scenes, Timed, bind, unbind};
use crate::sing::Artist;
use crate::sing::tests::artist;
use crate::test_support::{patches, score};
use crate::timed::{Quality, TimedScore};
use crate::tones::Tones;
use crate::{Artists, Cast, MusicStream};

const HZ: u32 = 8000;

/// A pedal through four bars and more, a tune with ties and slurs over the bar lines, and a voice that swells.
const ABC: &str = "%abc-2.1\nX:1\nT:t\nM:2/4\nL:1/4\nQ:1/4=60\nK:C\nV:A\nz C|DE-|EF-|FG-|GA|zc-|cB|A z|\n\
     V:B\nC,2-|C,2-|C,2-|C,2-|C,2-|C,2|D,2-|D,2|\nV:C\n!p!!<(!E2-|E2-|E2-|E2!<)!|!f!G2-|G2-|G2|G2|\n";
const PERF: &str = "[[voice]]\nid = \"A\"\npan = -0.4\n[[voice]]\nid = \"B\"\n[[voice]]\nid = \"C\"\n\
     [[lane]]\nvoices = [\"C\"]\nparam = \"gain\"\npoints = [{ at = \"1\", value = -6.0 }, { at = \"end\", value = 0.0 }]\n\
     [loop]\nfrom = \"1\"\nrest = \"1/2\"\n";

fn limits() -> PlaybackLimits {
    PlaybackLimits {
        hall: Some(HALL),
        ..PlaybackLimits::DEFAULT
    }
}

fn pack(score: &Score, playback: &Playback) -> Vec<u8> {
    pack_sung(
        score,
        playback,
        &patches(),
        &limits(),
        &alphabet(),
        &Tones::default(),
    )
    .expect("it packs")
}

/// The score cut at these half notes, its bars.
fn cut(score: &Score, playback: &Playback, at: &[i64]) -> Vec<u8> {
    let bar = |k: i64| Time::new(k, 2).expect("a time");
    let scenes = at.windows(2).map(|ends| {
        let mut playback = playback.clone();
        let last = Some(&ends[1]) == at.last();
        playback.scene = Some(Scene {
            from: bar(ends[0]),
            to: bar(ends[1]),
            rest: if last { bar(1) } else { Time::ZERO },
            joined: [ends[0] > 0, !last],
        });
        pack(score, &playback)
    });
    let scenes: Vec<_> = scenes.collect();
    bind(&scenes.iter().map(|scene| &**scene).collect::<Vec<_>>())
}

fn cast(someone: Artist) -> Cast {
    Cast::new(Artists::from([("someone".into(), vec![someone])]), SECTION)
}

fn stream(timed: Timed, cast: Option<Cast>) -> MusicStream<Arc<[u8]>> {
    let stream = MusicStream::new(timed).expect("it streams");
    match cast {
        Some(cast) => stream.sung_by(cast).expect("it is sung"),
        None => stream,
    }
}

fn scenes(packed: &[u8], cast: Option<Cast>) -> Scenes<InTurn> {
    let reel = Reel::new(packed, HZ, Quality::MAX).expect("a programme");
    let make = move |timed, mark| match (mark, &cast) {
        (Some(mark), None) => MusicStream::at(timed, mark),
        (_, cast) => Ok(stream(timed, cast.clone())),
    };
    Scenes::new(reel, None, alloc::boxed::Box::new(make)).expect("it streams")
}

/// A piece's parts, side by side, are the piece, over the scenes' lines too; and one alone is silent where its voices are.
#[test]
fn the_parts_of_a_programme_add_up_to_it() {
    let score = score(ABC, PERF);
    let playback = Playback::default()
        .voice("A", "long")
        .voice("B", "sine")
        .voice("C", "sine");
    let packed = cut(&score, &playback, &[0, 3, 5, 8]);
    let reel = Reel::new(&packed, HZ, Quality::MAX).expect("a programme");
    let render = |reel: Reel| {
        let make = |timed, _| MusicStream::new(timed);
        let mut scenes = Scenes::new(reel, None, alloc::boxed::Box::new(make)).expect("it streams");
        let mut out = alloc::vec![0.0; 40 * HZ as usize * 4];
        out.chunks_mut(4 * 480).for_each(|block| {
            scenes.render(block);
        });
        out
    };
    let whole = render(reel.clone());
    // The voice in the middle, and the two others.
    let shares = [vec![0, 1, 0], vec![0, 1, 0], vec![0, 1, 0]];
    let [first, second] = [0, 1].map(|part| render(reel.part(&shares, part)));
    let sum: Vec<f32> = first.iter().zip(&second).map(|(a, b)| a + b).collect();
    let (apart, loudest) = apart(&whole, &sum);
    assert!(loudest > 0.05 && apart < 1e-5, "{apart} of {loudest}");
    let sounds = |out: &[f32]| out.iter().any(|x| x.abs() > 0.01);
    assert!(sounds(&first) && sounds(&second));
    assert!(!sounds(&render(reel.part(&shares, 2))), "nobody's");
}

/// The most that two differ, with the loudest of the first.
fn apart(one: &[f32], other: &[f32]) -> (f32, f32) {
    let most = |x: f32, y: f32| x.max(y.abs());
    let apart = one.iter().zip(other).map(|(a, b)| a - b).fold(0.0, most);
    (apart, one.iter().copied().fold(0.0, most))
}

/// `seconds` of the score in one piece, round its loop, and of its scenes, cut at these bars.
fn both(
    score: &Score,
    playback: &Playback,
    at: &[i64],
    by: Option<Artist>,
    seconds: usize,
) -> (f32, f32) {
    let cast = by.map(cast);
    let whole = TimedScore::build(&pack(score, playback), HZ, Quality::MAX);
    let mut whole = stream(whole.expect("it is timed").shared(), cast.clone());
    let mut scenes = scenes(&cut(score, playback, at), cast);
    let wide = if whole.rears() { 4 } else { 2 };
    let mut outs = [(); 2].map(|()| vec![0.0; wide * HZ as usize * seconds]);
    for block in outs[0].chunks_mut(wide * 480) {
        assert!(whole.render(block));
    }
    for block in outs[1].chunks_mut(wide * 700) {
        assert!(scenes.render(block));
    }
    apart(&outs[0], &outs[1])
}

/// Its passes are 16.5 s: two of them and more, cut in the middle of notes, with a scene of two bars that
/// the pedal goes right through, and one of a single bar.
#[test]
fn a_programme_is_the_score_in_one() {
    let score = score(ABC, PERF);
    let mut playback = Playback::default().voice("A", "long").voice("B", "sine");
    playback = playback.voice("C", "sine");
    for hall in [false, true] {
        playback.hall = hall.then(|| Spanned::new(0..0, true));
        // A scene's hall is let go once it is 75 dB down.
        let least = if hall { 2e-4 } else { 1e-6 };
        for at in [&[0, 8][..], &[0, 3, 8], &[0, 2, 4, 8], &[0, 2, 4, 5, 8]] {
            let (apart, loud) = both(&score, &playback, at, None, 40);
            assert!(loud > 0.05, "{loud}");
            assert!(apart < least * loud, "{at:?}: {apart} of {loud}");
        }
    }
}

/// What networks sing goes on over the line too: a passage belongs where it begins, and one that begins on the line
/// is heard a little before it.
#[test]
fn a_passage_goes_over_the_line() {
    let perf = format!("{WORDS}[loop]\nfrom = \"1\"\nrest = \"1/2\"\n");
    let playback = Playback::default().language("one").network("1", "someone");
    for (tune, breaths) in [
        ("z C2 E-|E G z C-|C E- E z|\nw: a ma a ma a", [1, 1, 0]),
        ("z C E z|G E C z|C E2 z|\nw: a ma ma a a ma a", [2, 1, 0]),
    ] {
        let score = score(&format!("{HEAD}{tune}\n"), &perf);
        let bars = score.length.num() * 2 / score.length.den();
        let (apart, loud) = both(&score, &playback, &[0, 2, 4, bars], Some(artist(true)), 20);
        assert!(
            loud > 1e-3 && apart < 1e-4 * loud,
            "{tune}: {apart} of {loud}"
        );
        let packed = cut(&score, &playback, &[0, 2, 4, bars]);
        let mut reel = Reel::new(&packed, HZ, Quality::MAX).expect("a programme");
        let begun = [0, 1, 2].map(|k| reel.take(k).expect("it is timed").breaths());
        assert_eq!(begun, breaths, "{tune}");
    }
}

/// A string player's bow goes over a line, and another begins on one, by a player who counts from the
/// voice's loudest note and is never quite in time.
#[test]
fn a_bow_goes_over_the_line() {
    let perf = "[[voice]]\nid = \"1\"\nplayers = 3\n[loop]\nfrom = \"1\"\nrest = \"1/2\"\n";
    let playback = Playback::default().network("1", "someone");
    let player = Artist {
        full: Some(4.0),
        uneven: [0.03, 0.005],
        ..artist(false)
    };
    let score = score(&format!("{HEAD}z (C2 E-|E G) .C z|(C4-|C2 E) z|\n"), perf);
    let (apart, loud) = both(&score, &playback, &[0, 2, 4, 8], Some(player), 24);
    assert!(loud > 1e-3 && apart < 1e-4 * loud, "{apart} of {loud}");
}

/// A line that comes before the next scene is ready does not wait for its voices: they are late, and counted.
#[test]
fn a_line_waits_for_no_voice() {
    let perf = format!("{WORDS}[loop]\nfrom = \"1\"\nrest = \"1/2\"\n");
    let score = score(&format!("{HEAD}z4|z3/4 C5/4 E z|\nw: a ma\n"), &perf);
    let playback = Playback::default().language("one").network("1", "someone");
    let programme = cut(&score, &playback, &[0, 2, 4]);
    for (hosted, late) in [(false, 0), (true, 1)] {
        let mut scenes = scenes(&programme, Some(cast(artist(true))));
        if hosted {
            assert!(scenes.ready(0, true));
        }
        // All in one block, into the first note: there is no time between two for the next scene.
        assert!(scenes.render(&mut vec![0.0; 2 * HZ as usize * 26 / 5]));
        assert_eq!(scenes.lost(), late, "{hosted}");
    }
}

/// Asked for ahead, as a host does it, the next scene is ready before its time, and no more than two are held.
#[test]
fn the_next_scene_is_ready_in_time() {
    let score = score(ABC, PERF);
    let playback = (["A", "B", "C"].iter()).fold(Playback::default(), |p, id| p.voice(id, "sine"));
    let mut scenes = scenes(&cut(&score, &playback, &[0, 2, 4, 6, 8]), None);
    while !scenes.ready(2400, false) {}
    let mut seen = Vec::new();
    for _ in 0..200 {
        assert!(scenes.render(&mut [0.0; 2 * 800]));
        let (scene, mark) = scenes.mark();
        let (held, ready) = scenes.held();
        // A tenth of a second before the line all is there.
        assert!(held <= 2 && (ready || mark.frames < 31_200));
        seen.push(scene);
    }
    seen.dedup();
    assert_eq!(seen, [0, 1, 2, 3, 0]);
}

/// A piece alone is its own stream, to the bit, and a damaged programme is refused.
#[test]
fn a_piece_alone_is_as_it_was() {
    let score = score(ABC, PERF);
    let playback = (["A", "B", "C"].iter()).fold(Playback::default(), |p, id| p.voice(id, "sine"));
    let packed = pack(&score, &playback);
    let timed = TimedScore::build(&packed, HZ, Quality::MAX).expect("it is timed");
    let mut outs = [(); 2].map(|()| vec![0.0; 2 * 160_000]);
    stream(timed.shared(), None).render(&mut outs[0]);
    scenes(&packed, None).render(&mut outs[1]);
    assert!(outs[0] == outs[1]);
    let programme = cut(&score, &playback, &[0, 2, 8]);
    assert_eq!(unbind(&programme).expect("two").len(), 2);
    for end in [2, 5, 40, programme.len() - 1] {
        assert!(unbind(&programme[..end]).is_err());
    }
}
