# ascmearc-music

Music from a score to samples. A piece written as notes (with
[`ascmearc-score`](../ascmearc-score), from ABC text) is **packed** as bytes, **timed** for a
device's sample rate, and **played** block by block into the player of
[`ascmearc-synth`](../ascmearc-synth), which sounds each note on a patch: a sound with a root key,
transposed for the note.

- **The same bits everywhere**: time is exact integers, values are fixed point turned into
  `f64` exactly, and the only float operations are IEEE 754's own. A piece rendered at a rate is
  the same samples on every platform, in any block sizes, on any number of threads.
- **Plain data between the steps**: a packed piece and a timed score are bytes, checked when
  read, so they can cross to another thread or module with no score type.
- **Nothing on the audio thread but the walk**: timing a piece is done once for a rate, in
  steps short enough to take messages between; a `MusicStream` renders into a buffer with no
  allocation, no lock, and no wait.
- **Loops that never drift**: a looped piece plays its lead once and then its loop for ever,
  every pass placed on its exact sample. A playing piece's place (its `Mark`) names the same beat
  at any rate, so a piece can stop at one rate and go on at another.
- **A budget, not a voice limit, for the work**: a piece too costly for a device's rate is timed
  at that rate divided by a whole number, or plays fewer of a section's players.
- No I/O, no clock, and no `unsafe`; threads only in the optional `Band`, for rendering a large
  piece ahead of the audio thread.

## Quick start

```toml
[dependencies]
ascmearc-music = { git = "https://github.com/jannef/ascmearc" }
ascmearc-score = { git = "https://github.com/jannef/ascmearc" }
ascmearc-synth = { git = "https://github.com/jannef/ascmearc" }
```

### ABC to samples

```rust
use ascmearc_music::{MusicStream, Playback, PlaybackLimits, Quality, TimedScore, pack};
use ascmearc_score::expand::Limits;
use ascmearc_score::perform::file::{Defaults, Performance};
use ascmearc_score::perform::{Sources, compile_piece};
use ascmearc_synth::{Layer, Move, Sound, Wave};

// The tune, compiled to notes by the score crate with its standard performance.
let abc = "X:1\nT:Scale\nM:4/4\nL:1/8\nQ:1/4=120\nK:D\n|: DEFG ABcd :|\n";
let compiled = compile_piece(
    &Sources::code(abc),
    &Performance::default().voice("1"),
    &Defaults::standard(),
    &Limits::DEFAULT,
)?;

// The patch that plays it: a square at A4 (key 69), transposed for each note.
let mut layer = Layer::new(Wave::Pulse);
layer.freq = Some(Move::fixed(440.0));
layer.decay = 0.2;
let mut square = Sound::new("square", vec![layer]);
square.root = Some(69);

// Pack once; time for the device's rate; play a block at a time.
let playback = Playback::default().voice("1", "square");
let packed = pack(&compiled.score, &playback, &[square], &PlaybackLimits::DEFAULT)?;
let timed = TimedScore::build(&packed, 44_100, Quality::Auto)?;
let mut stream = MusicStream::new(timed)?;
let mut block = vec![0.0_f32; 2 * 256]; // 256 frames, left and right interleaved
while stream.render(&mut block) {
    // hand `block` to the audio device
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

A piece that loops never ends: `render` says `true` for ever. A refusal says what is wrong: a
voice of the score with no patch, more notes at once than the pool, a rate no piece is timed
at.

### The whole piece in one call

`render` packs nothing and keeps no stream: it times the bytes and plays them to their end (or
for as many frames as asked) into one buffer, the reference every block size must match.

```rust
# use ascmearc_music::{Playback, PlaybackLimits, Quality, pack, render};
# use ascmearc_score::expand::Limits;
# use ascmearc_score::perform::file::{Defaults, Performance};
# use ascmearc_score::perform::{Sources, compile_piece};
# use ascmearc_synth::{Layer, Move, Sound, Wave};
# let abc = "X:1\nM:3/4\nL:1/4\nQ:1/4=90\nK:G\nG2 B|d3|]\n";
# let compiled = compile_piece(&Sources::code(abc), &Performance::default().voice("1"),
#     &Defaults::standard(), &Limits::DEFAULT)?;
# let mut layer = Layer::new(Wave::Sine);
# layer.freq = Some(Move::fixed(440.0));
# layer.decay = 0.1;
# let mut sine = Sound::new("sine", vec![layer]);
# sine.root = Some(69);
# let packed = pack(&compiled.score, &Playback::default().voice("1", "sine"), &[sine],
#     &PlaybackLimits::DEFAULT)?;
// Two bars at 90 crotchets a minute are four seconds; at most ten are asked for. The last
// note sounds for 23/25 of its length (the standard performance's gate), then its tail.
let samples = render(&packed, (48_000, Quality::Auto), &[], 10 * 48_000)?;
let seconds = samples.len() as f64 / 2.0 / 48_000.0;
assert!((3.9..4.0).contains(&seconds), "{seconds} s");
# Ok::<(), Box<dyn std::error::Error>>(())
```

`examples/wav.rs` writes a tune in two voices to a WAV file
(`cargo run -p ascmearc-music --example wav -- tune.wav`).

The crate's documentation has the rest: the words it uses (lead, pass, turn, hold, mark), the
playback's file form (`playback`, with the `serde` feature), the packed format (`packed`), the
timed score's layout and its build in steps (`timed`), and the voice count (`voices`). Build it
with `cargo doc -p ascmearc-music --features serde --open`.

## License

Copyright © 2026 Janne Lê Forsell.

Licensed under either of the Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))
or the MIT License ([`LICENSE-MIT`](LICENSE-MIT)), at your option. Unlike most of
[Ascmearc](https://github.com/jannef/ascmearc), the roguelike it was written for, which is
under the GNU General Public License, this crate may be used under these permissive terms on
its own. Keep the license files and [`NOTICE`](NOTICE), the attribution notice the Apache
License asks redistributions to carry, with the crate.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this crate by you, as defined in the Apache License, Version 2.0, shall be dual licensed as above,
without any additional terms or conditions.

## Rust version

The oldest Rust this crate builds on is the `rust-version` in its `Cargo.toml`: measured, not
the game's pinned toolchain, and checked by `cargo xtask msrv`. Its code and tests build on Rust
1.88, but its manifest needs Cargo 1.99 (Ascmearc's `docs/dev/releases.md`, "Minimum Rust
versions").

## Test data

Some tests read performance defaults and two pieces from the rest of the Ascmearc repository
(`assets/music/`: `defaults.toml`, `rheingold_vorspiel`, and `wagner_death`), outside this
crate, which are under the GNU General Public License. They are test data only: no part of
this crate's library or of what uses it.
