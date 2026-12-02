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
  number in `mix.toml`. `[reduced].plays` is at most `[turn].plays`, and the `[heard]` gains fall
  from `loud` to `clear` to `faint`.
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

## The game's sounds

The first twelve (docs/design/audio.md §9.2), one family file a category: `interface.toml`
(`beep`, `tick`), `world.toml` (`step`, `door`, `pickup`), `combat.toml` (`hit`, `miss`),
`magic.toml` (`lightning`, `thunder_roll`, `fire`, `frost`), `alerts.toml` (`descend`). No rule
plays them yet (the event map is PR 7). The lightning is the owner's pick by ear (#2312, "B5
storm"), its `seed` the noise heard; the others are the design's starting numbers with their
`gain` trims set by measure so the set sits together (§9.1: the steps the quietest, nothing
louder than the beep, the alert, and the lightning), for the owner's ear to settle.

**Held** by `crates/ascmearc-core/src/content/sound/render_tests.rs`, with the shipped mix:

- each sound's slot 0 at 48 kHz, a hash of each plane's bits and what its numbers say, in one
  `insta` snapshot (§8.1). A changed hash is a changed sound: name it in the PR, and read the
  numbers' diff;
- each sound the same at 44.1 and 96 kHz as at 48 (§8.2): the length to a sample-period, and
  in every plane the loudness the layers made within 0.2 dB and the centroid within 2 %. A
  noise drawn every sample is another draw at another rate, so a sound with one is held by its
  means over twelve draws, to the slack or three standard errors, whichever is more.

**Finished in steps** (`crates/ascmearc-core/src/content/sound/finish_tests.rs`): every slot of
every sound at 8, 44.1, 48, 96, and 768 kHz, the voice filled in blocks and the synthesiser's
`Finish` (its `finish.rs`: the loudness measured, the scale, the trim, a block of frames a step)
stepped to the end, is `render`'s rendering to the bit. The steps' timing is an ignored test,
the "Synth finish timing" in docs/dev/cli.md.

**The same sound at every rate** is the synthesiser's (its `osc.rs` and `rough.rs` notes): a
step's smoothing (the pulse, the saw, a clocked noise, the shift register) and the drive's
mean span one sample of a 48 kHz device at every rate, not one of the device's, so a faster
device draws the same wave more finely. When they spanned a sample, the lightning's driven
crack was 26 % brighter and 1 dB louder at 96 kHz, and its clocked crackle and charge 8 to 9 %
brighter. At 48 kHz the change is none, to the bit.

`cargo xtask sfx` renders them as the game does: checked against `limits.toml` and made
equal by `mix.toml`'s loudness, read with core's own `SoundLimits::from_toml` and
`SoundMix::from_toml` (a `--from` folder's own pair when it has both).

## In the game

The client's side is `crates/ascmearc/src/audio/` (docs/design/audio.md §2): what the game's
thread does for a sound, which is to **say what should be heard and nothing more**. It renders
nothing, holds no buffer, and frees none (the owner's rule); the engine's set-up thread renders
and its audio thread mixes (docs/dev/client.md "The engine's mixer", "The desktop's output").

- **The maker** (`audio/makers.rs`, `SetMaker`): `ascmearc_synth::set::Maker` behind the seam's
  `BufferMaker`. `Client::sound` gives one to the host when it starts (`main.rs`'s
  `host::App::sound`), unless `--no-audio`; the host calls it on its set-up thread only. The
  game's desktop build turns the engine's `audio-device` feature on (`crates/ascmearc/Cargo.toml`).
- **The set** (`audio/set.rs`, `Packed`): the content's sounds packed once a content
  (`ascmearc_synth::set::pack`: every field of every sound, and the mix's `[loudness]` and
  `[lfe]`), the interface's sounds first so that they are rendered first, then the rest in the
  content's order. A buffer is a sound's variation slot, numbered by each sound's slots in turn
  (`Packed::number`); the muffle classes join the order with the heard rules (PR 8). The
  synthesiser's `set` module documents the bytes; its `Maker` renders a buffer in steps of
  4096 frames at most, then steps its `Finish`, which brings it to the loudness and trims a
  spaced sound's end in steps of the same size: the same bits as `render` (`set_tests.rs`;
  the client's `audio/tests.rs` holds the built-in set to it, and to a step a block).
- **A frame** (`audio/mod.rs`, `Sound::frame`): the levels every frame, from the `[audio]`
  settings (`settings/audio.rs`): the master and the three rows as `(percent / 100)²`, the Game
  row on the world, combat, and magic buses (music and ambience have no row yet and play at the
  master), `mute_unfocused`, and the speakers. The mixer's numbers (`MixParams`, from
  `mix.toml`: `[voices]`, `[levels]`, `[duck]`, `[limiter]` in linear gain, `[setup].wake`, and
  `limits.toml`'s `cache_mb`) whenever they change, the first frame among them: the host opens
  no device before it has them. The set once the host has said `AudioOpened`, and again only for
  a new content (the Mods screen's Apply); a device that closes and opens again needs nothing
  from the client.
- **Sound off** (`[audio].sound = false`): the mixer's numbers are never sent, so no device is
  opened and nothing is rendered; turned off later, the master is 0 and nothing more is sent.
  `--no-audio` gives no maker at all: no set-up thread starts. Mono and reduced audio are the
  director's (PR 6b on): no play is sent yet, so nothing is heard.

`cargo xtask sfx ID... --play` plays sounds through the same output on the default device, as
the game would (`xtask/src/sfx/play.rs`; docs/dev/cli.md).
