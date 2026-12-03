//! The tests' shared fixtures: pieces compiled from ABC and a performance file, as the loader
//! will compile them, and played on a sine patch unless a test names its patches.

use ascmearc_score::Diagnostics;
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_score::report::Compiled;
use ascmearc_score::score::Score;
use ascmearc_synth::sound::{Layer, Move, Sound, Wave};

use crate::packed::{PlaybackLimits, pack};
use crate::playback::Playback;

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
    let mut layer = Layer::new(Wave::Sine);
    layer.freq = Some(Move::fixed(440.0));
    layer.attack = 0.002;
    layer.decay = decay;
    let mut sound = Sound::new(id, vec![layer]);
    sound.root = Some(69);
    sound
}

/// The patches every fixture may name: `sine` (a 20 ms decay), `short` (2 ms, the least a
/// sound has), and `long` (0.4 s).
pub(crate) fn patches() -> Vec<Sound> {
    vec![sine("sine", 0.02), sine("short", 0.002), sine("long", 0.4)]
}

/// The `[score]` half of a game's performance file (`assets/music/`), as a text of its own:
/// the score's performance (the game's loader reads the file whole, with its `[play]`).
pub(crate) fn score_half(file: &str) -> String {
    let mut table: toml::Table = toml::from_str(file).expect("the game's file is toml");
    let score = table.remove("score").expect("the file has a [score]");
    toml::to_string(&score).expect("the table writes")
}

/// `abc` compiled with the performance `perf`, or the compile's errors.
pub(crate) fn try_compiled(abc: &str, perf: &str) -> Result<Compiled, Diagnostics> {
    let p: Performance = toml::from_str(perf).expect("the performance is toml");
    let d: Defaults = toml::from_str(DEFAULTS).expect("the defaults are toml");
    compile_piece(&Sources::new(abc, perf, DEFAULTS), &p, &d, &Limits::DEFAULT)
}

/// `abc` compiled with the performance `perf`, with the compile's report.
pub(crate) fn compiled(abc: &str, perf: &str) -> Compiled {
    match try_compiled(abc, perf) {
        Ok(c) => c,
        Err(e) => panic!("{}", e.first()),
    }
}

/// `abc` compiled with the performance `perf`.
pub(crate) fn score(abc: &str, perf: &str) -> Score {
    compiled(abc, perf).score
}

/// A playback of each `(voice, patch)`.
pub(crate) fn play(voices: &[(&str, &str)]) -> Playback {
    (voices.iter()).fold(Playback::default(), |p, (id, patch)| p.voice(id, patch))
}

/// Every voice of `score` on `patch`.
pub(crate) fn on(score: &Score, patch: &str) -> Playback {
    (score.channels.iter()).fold(Playback::default(), |p, c| p.voice(&c.id, patch))
}

/// `abc` with `perf`, played as `playback` says, packed with [`patches`] and `music`.
pub(crate) fn packed_by(
    abc: &str,
    perf: &str,
    playback: &Playback,
    music: &PlaybackLimits,
) -> Vec<u8> {
    pack(&score(abc, perf), playback, &patches(), music).expect("the piece packs")
}

/// `abc` with `perf`, every voice on `patch`, packed with [`patches`] and the starting numbers.
pub(crate) fn packed_on(abc: &str, perf: &str, patch: &str) -> Vec<u8> {
    let score = score(abc, perf);
    pack(
        &score,
        &on(&score, patch),
        &patches(),
        &PlaybackLimits::DEFAULT,
    )
    .expect("the piece packs")
}

/// `abc` with `perf`, every voice on `sine`, packed with [`patches`] and `music`.
pub(crate) fn packed_with(abc: &str, perf: &str, music: &PlaybackLimits) -> Vec<u8> {
    let score = score(abc, perf);
    pack(&score, &on(&score, "sine"), &patches(), music).expect("the piece packs")
}

/// `abc` with `perf`, every voice on `sine`, packed with the starting numbers.
pub(crate) fn packed(abc: &str, perf: &str) -> Vec<u8> {
    packed_with(abc, perf, &PlaybackLimits::DEFAULT)
}

/// The one voice of a score with no `V:`.
pub(crate) const ONE: &str = "[[voice]]\nid = \"1\"\n";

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
