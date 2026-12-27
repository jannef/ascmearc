//! What the music maker does with a piece that networks sing: who sings it, that a change of quality has
//! nothing performed anew, and that the patches take over where the machine does not keep up.

use super::*;
use crate::frontend::{Step, Stream, StreamMaker};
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
    ];
    let pieces = Pieces::load(files, &GAME.1, &[]).unwrap_or_else(|why| panic!("{why}"));
    pieces.get("t").expect("the piece").clone()
}

/// A maker with so many threads, each calling `start` first.
fn maker(threads: usize, start: fn()) -> MusicMaker {
    let stage = Stage::default();
    stage.set(&GAME.1);
    let mut maker = MusicMaker::new(stage);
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
        let mut stream = begun(&mut maker, &music::request(&piece, quality));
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
    let hold = || {
        while HELD.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    let piece = piece();
    let mut slow = maker(3, hold);
    let mut stream = begun(&mut slow, &music::request(&piece, Quality::Auto));
    let patches = ascmearc_music::request(Quality::Auto, &piece.packed, None);
    let mut patches = begun(&mut maker(1, || {}), &patches);
    // Nobody makes a breath.
    stream.ready(2400, true);
    let mut news = Vec::new();
    let same = (0..300).map(|_| {
        let block = tenths(&mut *stream, 1);
        news.extend(stream.news());
        block == tenths(&mut *patches, 1)
    });
    let same: Vec<bool> = same.collect();
    // From some place on it is the piece on its patches, to the bit.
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
    let request = music::request(&piece, Quality::Auto);
    let auto = ascmearc_music::request(Quality::Auto, &piece.packed, None);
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
    HELD.store(false, Relaxed);
}
