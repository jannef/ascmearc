# ascmearc-synth

A synthesiser for retro sound effects and music, written as data. A sound is a few layers of
numbers in real units (seconds, hertz, decibels, semitones), and rendering it gives samples at
any device rate, as loud as every other sound.

- Plain Rust with one dependency (`libm`): no I/O, no clock, no threads, no `unsafe`.
- The same bits on every platform, browser included, for one version of this crate: a test
  can hold a rendering by its hash.
- The waves of old sound chips (pulse, triangle, saw, the NES's noise register, a PC speaker's
  pitches) beside sines, white, pink, and brown noise, a plucked string, and banks of
  partials for bells and metals; filters, a bit crusher, drive, echo, a room, stereo, and a
  feed for a subwoofer.
- Every rendering is brought to one loudness, measured as ITU-R BS.1770 measures it.
- A note player for music: a fixed pool of voices that allocates nothing once it is made.
- Every number is checked, and an error names the field: nothing is clamped quietly.
- With the `serde` feature, sounds read from and write to TOML (or any serde format).

## Quick start

```toml
[dependencies]
ascmearc-synth = { git = "https://github.com/jannef/ascmearc", features = ["serde"] }
toml = "1"
```

### A sound from a file

A coin: a square wave that jumps up a fourth. Read it, check it, and render it at 48 kHz:

```rust
use ascmearc_synth::{File, Limits, Loudness, render, validate};

let text = r#"
[[sound]]
id = "coin"

[[sound.layer]]
wave = "square"
freq = 988                            # B5, in Hz
jumps = [{ at = 0.08, semitones = 5 }] # then E6
hold = 0.1                            # seconds at full
decay = 0.3                           # seconds to silence
"#;
let file: File = toml::from_str(text)?;
let coin = &file.sounds[0];
validate(coin, &Limits::CEILING)?;

let rendering = render(coin, 48_000, 0, &Loudness::DEFAULT)?;
assert_eq!(rendering.channels, 1);
let seconds = rendering.samples.len() as f64 / 48_000.0;
assert!((0.4..0.5).contains(&seconds));
# Ok::<(), Box<dyn std::error::Error>>(())
```

`rendering.samples` are `f32`s from −1 to 1. Hand them to your audio output, or write them to
a WAV file.

### A sound in code

An explosion: the NES's noise register, its clock falling, through a closing low-pass, and a
low rumble of brown noise. The same types the file reads into:

```rust
use ascmearc_synth::{Layer, Loudness, Move, Sound, Wave, render};

let mut crack = Layer::new(Wave::Lfsr);
crack.freq = Some(Move::new(4000.0, 200.0)); // the register's clock, in steps a second
crack.lowpass = Some(Move::new(8000.0, 400.0));
crack.attack = 0.001;
crack.decay = 0.8;

let mut rumble = Layer::new(Wave::Brown);
rumble.lowpass = Some(Move::fixed(300.0));
rumble.hold = 0.2;
rumble.decay = 1.2;
rumble.level = -3.0; // dB against the crack

let explosion = Sound::new("explosion", vec![crack, rumble]);
let rendering = render(&explosion, 44_100, 0, &Loudness::DEFAULT)?;
assert!(rendering.samples.iter().any(|&sample| sample != 0.0));
# Ok::<(), ascmearc_synth::Error>(())
```

A sound can keep several **slots** (`variations`), each drawn a little differently by its
`jitter`: the third argument of `render` picks one. A slot is the same bits every time.

### A note through the player

A patch is a sound with a `root`, the key its numbers are written at; the `Player` plays it
at any key, for any length, summed into two channels. Here a plucked string plays middle C:

```rust
use ascmearc_synth::player::{NoTables, Patch, Player, Setup};
use ascmearc_synth::section::Players;
use ascmearc_synth::{Layer, Move, Pluck, Sound, Wave};

let mut string = Layer::new(Wave::Pluck);
string.freq = Some(Move::fixed(220.0)); // A3, the root below
string.pluck = Some(Pluck::DEFAULT);
string.attack = 0.001;
string.hold = 1.0;
string.decay = 0.3;
let mut sound = Sound::new("guitar", vec![string]);
sound.root = Some(57); // A3 as a MIDI key

let setup = Setup {
    patches: vec![Patch { sound, level: 0.0 }],
    voices: 8,
    plucked: 8, // a delay line for each, since the patch is a string
    steal_fade: 0.01,
    players: Players::DEFAULT,
};
let mut player = Player::new(&setup, 48_000)?;

// Patch 0 at key 60 (middle C), held half a second, at full gain, from the next frame.
player.note(0, 60.0, 0.5, 0.0, 0);
let mut out = vec![0.0_f32; 2 * 48_000 * 2]; // two seconds, left and right interleaved
for block in out.chunks_mut(2 * 256) {
    player.render(&NoTables, block); // allocates nothing: fine on an audio thread
}
assert!(out.iter().any(|&sample| sample != 0.0));
assert_eq!(player.sounding(), 0); // the note and its tail are over
# Ok::<(), ascmearc_synth::Error>(())
```

The crate's documentation has the rest: every field with its range and default
(`ascmearc_synth::sound`), the checks (`check`), streaming one sound block by block
(`Voice`), the loudness measures (`loudness`), and the player's ramps and curves (`player`).
Build it with `cargo doc -p ascmearc-synth --features serde --open`.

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

The oldest Rust this crate builds on, and its tests too, is the `rust-version` in its
`Cargo.toml`.
