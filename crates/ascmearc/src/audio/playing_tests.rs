//! What the music maker does with a piece that networks sing: who sings it, that a change of quality has
//! nothing performed anew, and that the patches take over where the machine does not keep up.

use super::*;
use crate::frontend::{LEVEL, Step, Stream, StreamMaker, of_part};
use crate::test_support::GAME;
use ascmearc_music::Quality;
use ascmearc_sfx::files::music::{MusicPiece, Pieces};
use std::iter;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

const SCORE: &str = "\
%abc-2.1
X:1
T:Test
M:4/4
L:1/4
Q:1/4=60
K:C
V:A
A4 | c4 | d4 | c4 | A4 | c4 | d4 | c4 | A4 | c4 | d4 | c4 |]
w: a a a a a a a a a a a a
V:B
F4 | A4 | _B4 | A4 | F4 | A4 | _B4 | A4 | F4 | A4 | _B4 | A4 |]
";

const PERFORMANCE: &str = "\
[[score.voice]]
id = \"A\"
words = true

[[score.voice]]
id = \"B\"
players = 3

[play]
language = \"german\"

[[play.voice]]
id = \"A\"
network = \"woglinde\"

[[play.voice]]
id = \"B\"
patch = \"sine\"
network = \"wellgunde\"
";

/// The test piece among the game's own sounds.
fn piece() -> MusicPiece {
    pieces().get("t").expect("the piece").clone()
}

/// With the programme of the piece twice, `t+t`.
fn pieces() -> Pieces {
    let seam = "[[seam]]\nfrom = \"t\"\ninto = \"t\"\nleave = \"4\"\nenter = \"1\"\n";
    let cue = "[[cue]]\nplace = \"title\"\npiece = \"t+t\"\n";
    let files = [
        (
            "music/limits.toml",
            include_str!("../../../../assets/music/limits.toml"),
        ),
        (
            "music/defaults.toml",
            include_str!("../../../../assets/music/defaults.toml"),
        ),
        ("music/t.abc", SCORE),
        ("music/t.toml", PERFORMANCE),
        ("music/seams.toml", seam),
        ("music/cues.toml", cue),
    ];
    Pieces::load(files, &GAME.1, &[]).unwrap_or_else(|why| panic!("{why}"))
}

/// A maker with so many threads, each calling `start` first.
fn maker(threads: usize, start: fn()) -> MusicMaker {
    maker_for(1, threads, start)
}

/// One of a host that has Auto begin at tier `auto`.
fn maker_for(auto: usize, threads: usize, start: fn()) -> MusicMaker {
    let stage = Stage::default();
    stage.set(&GAME.1);
    let mut maker = MusicMaker::new(stage, auto);
    maker.threads(threads, start);
    maker.open(24_000);
    maker
}

/// The piece from its beginning.
fn begun(maker: &mut MusicMaker, request: &[u8]) -> Box<dyn Stream> {
    maker.load(0, request).expect("loads");
    loop {
        match maker.build(0) {
            Step::More => {}
            Step::Done(()) => return maker.play(0, None).expect("a stream"),
            Step::Failed(why) => panic!("{why}"),
        }
    }
}

/// So many tenths of a second of it.
fn tenths(stream: &mut dyn Stream, count: usize) -> Vec<f32> {
    let mut out = vec![0.0; count * 2 * 2400];
    for block in out.chunks_mut(2 * 2400) {
        stream.render(block);
    }
    out
}

/// The samples it has given to more than its place in its first scene: it began so much before the first beat.
fn opening(stream: &dyn Stream, tenths: usize) -> usize {
    let (scene, mark) = ascmearc_sfx::music::scene_mark(stream.mark().0).expect("a mark");
    assert_eq!((scene, mark.rate), (0, 24_000));
    2 * (tenths * 2400 - mark.frames as usize)
}

/// Threads that wait while it holds them. A test that fails lets them go, or it would wait for them for ever.
struct Held(&'static AtomicBool);

impl Held {
    fn wait(held: &AtomicBool) {
        while held.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.store(false, Relaxed);
    }
}

#[test]
fn auto_begins_where_the_host_has_it() {
    let piece = piece();
    let played = |auto, quality| {
        let mut maker = maker_for(auto, 1, || {});
        let mut stream = begun(&mut maker, &music::request(&piece, quality, &[]));
        while !stream.ready(2400, false) {}
        tenths(&mut *stream, 10)
    };
    for tier in [0, 1] {
        let auto = played(tier.into(), Quality::Auto);
        assert_eq!(auto, played(2, Quality::Tier(tier)));
        assert_ne!(auto, played(2, Quality::Tier(1 - tier)));
    }
}

#[test]
fn a_change_of_quality_performs_nothing_anew() {
    let piece = piece();
    assert!(
        piece
            .sung
            .as_ref()
            .is_some_and(|sung| *sung != piece.packed)
    );
    let mut maker = maker(1, || {});
    // Alone, it does each piece of its work when it is asked whether it is ready.
    let mut begins = |quality| {
        let mut stream = begun(&mut maker, &music::request(&piece, quality, &[]));
        let pieces = 1 + iter::from_fn(|| (!stream.ready(2400, false)).then_some(())).count();
        (pieces, tenths(&mut *stream, 10))
    };
    let (three, first) = begins(Quality::Tier(1));
    let (again, second) = begins(Quality::Tier(1));
    let (two, fewer) = begins(Quality::Tier(0));
    assert!(first == second && first != fewer);
    assert!(again < three && two < again, "{three} {again} {two}");
}

#[test]
fn the_patches_go_on_where_the_machine_does_not_keep_up() {
    static HELD: AtomicBool = AtomicBool::new(true);
    let piece = piece();
    let mut slow = maker(3, || Held::wait(&HELD));
    let held = Held(&HELD);
    let mut stream = begun(&mut slow, &music::request(&piece, Quality::Auto, &[]));
    let patches = ascmearc_music::request(Quality::Auto, &piece.packed, None, &[]);
    let mut patches = begun(&mut maker(1, || {}), &patches);
    // Nobody makes a breath.
    stream.ready(2400, true);
    let mut news = Vec::new();
    let blocks = (0..300).flat_map(|_| {
        let block = tenths(&mut *stream, 1);
        news.extend(stream.news());
        block
    });
    let blocks: Vec<f32> = blocks.collect();
    // From some place on it is the piece on its patches, to the bit. The two are compared at the same places: the
    // networks begin before the first beat, for a voice to come.
    let opening = opening(&*stream, 300);
    assert!(opening > 0 && opening < 2 * 24_000, "{opening}");
    let (blocks, patches) = (&blocks[opening..], tenths(&mut *patches, 300));
    let same = blocks.chunks(2 * 2400).zip(patches.chunks(2 * 2400));
    let same: Vec<bool> = same.map(|(a, b)| *a == b[..a.len()]).collect();
    let last = same.iter().rposition(|same| !same).expect("a beginning");
    assert!((10..100).contains(&last), "{last}");
    let steps: Vec<_> = news
        .iter()
        .filter(|line| line.contains("goes on"))
        .collect();
    assert!(
        steps.len() == 2 && steps[0].contains("one player"),
        "{news:?}"
    );
    assert!(steps[1].contains("on its patches"), "{news:?}");

    // The next piece begins on them.
    let request = music::request(&piece, Quality::Auto, &[]);
    let auto = ascmearc_music::request(Quality::Auto, &piece.packed, None, &[]);
    let patches = |seconds: usize| {
        let mut patches = begun(&mut maker(1, || {}), &auto);
        tenths(&mut *patches, 10 * seconds)
    };
    let mut next = begun(&mut slow, &request);
    assert!(next.ready(2400, false));
    assert!(tenths(&mut *next, 1800) == patches(180));
    // After a good while the networks get one more try, and then no other.
    for (tries, on_patches) in [(1, false), (2, true)] {
        let mut next = begun(&mut slow, &request);
        next.ready(2400, true);
        let whole = tenths(&mut *next, 1800);
        assert_eq!(whole[..2 * 24_000] == patches(1), on_patches, "{tries}");
    }
    drop(held);
}

/// A programme goes from scene to scene, on its patches too, and is taken up in the scene it was left in.
#[test]
fn a_programme_goes_on_where_it_was() {
    static HELD: AtomicBool = AtomicBool::new(true);
    let pieces = pieces();
    let programme = pieces.get("t+t").expect("the programme");
    let patches = ascmearc_music::request(Quality::Auto, &programme.packed, None, &[]);
    let mut alone = maker(1, || {});
    // Each scene is three bars, 12 s.
    let whole = tenths(&mut *begun(&mut alone, &patches), 400);
    let mut slow = maker(3, || Held::wait(&HELD));
    let held = Held(&HELD);
    let mut stream = begun(&mut slow, &music::request(programme, Quality::Auto, &[]));
    stream.ready(2400, true);
    tenths(&mut *stream, 110);
    // It goes on from its place, which the networks' beginning before the first beat keeps behind the clock.
    let from = 110 * 4800 - opening(&*stream, 110);
    assert!(from < 110 * 4800);
    let after = tenths(&mut *stream, 290);
    drop(held);
    assert!(after == whole[from..from + after.len()]);
    let mut stream = begun(&mut alone, &patches);
    tenths(&mut *stream, 150);
    let mark = stream.mark();
    let mut stream = alone.play(0, Some(mark)).expect("a stream");
    let again = tenths(&mut *stream, 250);
    // A note that is joined in the middle has its noise from there, so of the first only the end is compared.
    assert!(again[40 * 4800..] == whole[190 * 4800..]);
}

/// A troupe's piece is a stream a part, and together they are the piece; one whose level is 0 is silent, and no other.
#[test]
fn a_troupes_parts_sound_together_and_a_silent_one_is_left_out() {
    let pieces = pieces();
    let programme = pieces.get("t+t").expect("the programme");
    let heard = |shares: &[Vec<u8>], silent: &[u8]| {
        let request = ascmearc_music::request(Quality::Tier(1), &programme.packed, None, shares);
        let mut stream = begun(&mut maker(1, || {}), &request);
        for &part in silent {
            stream.set(of_part(part, LEVEL), 0.0);
        }
        // Past the moment in which the level falls, and over the scenes' line at 12 s.
        tenths(&mut *stream, 200).split_off(10 * 4800)
    };
    let shares = [vec![0, 1], vec![0, 1]];
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5);
    let whole = heard(&[], &[]);
    assert!(near(&whole, &heard(&shares, &[])));
    // On patches only the second voice sounds.
    assert!(near(&whole, &heard(&shares, &[0])) && whole.iter().any(|x| x.abs() > 0.01));
    let left = heard(&shares, &[1])
        .iter()
        .fold(0.0_f32, |m, x| m.max(x.abs()));
    assert!(left == 0.0, "{left}");
}

#[test]
fn a_silent_one_is_silent_when_the_patches_take_over() {
    static HELD: AtomicBool = AtomicBool::new(true);
    let mut slow = maker(3, || Held::wait(&HELD));
    let held = Held(&HELD);
    let request = music::request(&piece(), Quality::Auto, &[vec![0, 1]]);
    let mut stream = begun(&mut slow, &request);
    for part in 0..2 {
        stream.set(of_part(part, LEVEL), 0.0);
    }
    stream.ready(2400, true);
    for tenth in 0..200 {
        let loudest = tenths(&mut *stream, 1)
            .into_iter()
            .fold(0.0, |m: f32, x| m.max(x.abs()));
        assert_eq!(loudest, 0.0, "after {tenth} tenths of a second");
    }
    // Nobody makes a breath, so what sounds now is the patches.
    stream.set(of_part(1, LEVEL), 1.0);
    assert!(tenths(&mut *stream, 40).iter().any(|x| x.abs() > 0.01));
    drop(held);
}
