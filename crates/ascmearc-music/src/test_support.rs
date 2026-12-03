//! The tests' shared fixtures: pieces compiled from ABC and a performance file, as the loader
//! will compile them, on a sine patch.

use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{PieceError, Texts, compile};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_synth::sound::{Category, Layer, Move, Sound, Wave};

use crate::pack::{Music, pack};

/// `assets/music/defaults.toml`, as the loader will read it.
pub(crate) const DEFAULTS: &str = include_str!("../../../assets/music/defaults.toml");

/// The three rates golden hashes are held at (design §11.5).
pub(crate) const THREE: [u32; 3] = [44_100, 48_000, 96_000];

/// Every rate a property is tried at: the ends, the usual ones, and the high ones.
pub(crate) const EVERY: [u32; 11] = [
    8_000, 11_025, 22_050, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 384_000, 768_000,
];

/// A sine patch at A4 named `id`, with a short tail: `decay` seconds and the 5 ms.
pub(crate) fn sine(id: &str, decay: f64) -> Sound {
    let mut sound = Sound::new(
        id,
        Category::Interface,
        vec![Layer {
            freq: Some(Move::fixed(440.0)),
            attack: 0.002,
            decay,
            ..Layer::new(Wave::Sine)
        }],
    );
    sound.spatial = false;
    sound.root = Some(69);
    sound
}

/// The patches every fixture may name: `sine` (a 20 ms decay), `short` (2 ms, the least a
/// sound has), and `long` (0.4 s).
pub(crate) fn patches() -> Vec<Sound> {
    vec![sine("sine", 0.02), sine("short", 0.002), sine("long", 0.4)]
}

/// `abc` compiled with the performance `perf`, or the compile's errors.
pub(crate) fn try_compiled(abc: &str, perf: &str) -> Result<Compiled, Vec<PieceError>> {
    let p: Performance = toml::from_str(perf).expect("the performance is toml");
    let d: Defaults = toml::from_str(DEFAULTS).expect("the defaults are toml");
    let texts = Texts {
        score: abc,
        performance: perf,
        defaults: DEFAULTS,
    };
    compile(&texts, &p, &d, &Limits::DEFAULT)
}

/// `abc` compiled with the performance `perf`, with the compile's report.
pub(crate) fn compiled(abc: &str, perf: &str) -> Compiled {
    match try_compiled(abc, perf) {
        Ok(c) => c,
        Err(e) => panic!("{}", e[0]),
    }
}

/// `abc` compiled with the performance `perf`.
pub(crate) fn score(abc: &str, perf: &str) -> Score {
    compiled(abc, perf).score
}

/// `abc` with `perf`, packed with [`patches`] and `music`.
pub(crate) fn packed_with(abc: &str, perf: &str, music: &Music) -> Vec<u8> {
    pack(&score(abc, perf), &patches(), music).expect("the piece packs")
}

/// `abc` with `perf`, packed with the starting numbers.
pub(crate) fn packed(abc: &str, perf: &str) -> Vec<u8> {
    packed_with(abc, perf, &Music::DEFAULT)
}

/// One voice on `sine`.
pub(crate) const ONE: &str = "[[voice]]\nid = \"1\"\npatch = \"sine\"\n";

/// The left channel of an interleaved buffer.
pub(crate) fn left(out: &[f32]) -> Vec<f32> {
    out.iter().step_by(2).copied().collect()
}

/// Every sample finite, and none subnormal (design §9.3).
pub(crate) fn clean(out: &[f32]) {
    for (k, &x) in out.iter().enumerate() {
        assert!(
            x == 0.0 || (x.is_normal() && x.abs() >= 1e-20),
            "sample {k} is {x:e}"
        );
    }
}
