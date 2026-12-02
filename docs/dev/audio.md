# Audio: sounds in data

Developer notes on the game's sound effects. The design, and the plan of the PRs that build it,
is `docs/design/audio.md`; this file describes what is built. The synthesiser
(`crates/ascmearc-synth`: the vocabulary's types, their checks, the renderer) documents itself
in its crate docs, and `cargo xtask sfx` is in docs/dev/cli.md "`cargo xtask` commands in
detail".

## The sound files: `data/sounds/`

**Presentation only.** No rule reads the folder and it is not in the content fingerprint, as
the particles and `data/effects.toml` are not: changing a sound or a mix number keeps every
save and replay valid (`content/sound/tests.rs`, `the_rules_never_read_a_sound`, plays the
same run with sounds added and the mix changed and compares the state hash after each action).

| File | What it holds |
|---|---|
| `README.toml` | the vocabulary, every field with its range and default, for authors: comments only, so it loads as a family with no sound |
| `limits.toml` | `[limits]`: what the content may ask for (sounds, a sound's layers, length, and variations, the set's buffers, the cache's megabytes), each under a ceiling in the code |
| `mix.toml` | how the sounds are put together: `[loudness]` and `[lfe]` (the synthesiser's `Loudness`), `[voices]`, `[turn]`, `[place]`, `[heard.loud]`, `[heard.clear]`, `[heard.faint]`, `[levels]`, `[duck]`, `[limiter]`, `[reduced]`, `[setup]`. Every table and number required, each number in a range in the code |
| any other `.toml` | a family of `[[sound]]` entries (`interface.toml`, `world.toml`, ...), in the synthesiser's form |

A campaign's `data/sounds/` may add families; `limits.toml` and `mix.toml` are the base
folder's alone (a campaign's is refused, naming its path). A mod replaces any file whole
(docs/dev/mods.md).

**The loader** is `crates/ascmearc-core/src/content/sound/`:

- `load.rs` reads the table (`ContentFiles::table("sounds")`, so every file counts as read),
  sorts the files into the limits, the mix, and the families, and checks each sound with the
  synthesiser's own `validate` against the limits file's numbers. A family file reads straight
  into `ascmearc_synth::File` (the synthesiser's `serde` feature): there is one copy of the
  vocabulary. Then the whole set: no id twice (across files and campaigns), at most `sounds`
  sounds, and at most `buffers` renderings (each sound's `variations`; the muffle classes join
  the count with the rules that name a heard sound).
- `limits.rs`: `SoundLimits`. The three a single sound is checked against are the
  synthesiser's `Limits`, and their ceilings its `Limits::CEILING`, what its voice is made to
  hold; `sounds`, `buffers`, and `cache_mb` have ceilings of their own, written beside each in `limits.toml`.
- `mix.rs`: `SoundMix` and its tables. `[loudness]` and `[lfe].crossover` are checked by
  `Loudness::validate`; the rest by the ranges in `mix.rs`'s `range` module, written beside each
  number in `mix.toml`. `[reduced].plays` is at most `[turn].plays`.
- `mod.rs`: `Sounds`, what `Content::sounds()` gives: the sounds in the table's order
  (`all`, `get`), the file each came from (`file_of`, for errors of the rules that will name
  sounds), `limits`, `mix`, and `buffers`.

**Every error names its file**: a sound the synthesiser refuses gives the family's file and
"sound `beep`: layer 1: `decay` is 0.001, outside 0.002 to 4"; a toml shape error (an unknown field, a square with a
`duty`) the file's parse error; a count past a limit names `limits.toml`; a sound with either
numbers file missing names the first family that holds a sound. Each refusal has a test in
`content/sound/tests.rs`.

**Content with no sound in it loads**, with or without the folder: `SoundLimits::default()` and
`SoundMix::default()` are the shipped files' numbers (a test holds them equal), used only where
the files are absent; content with a sound must have both files.
