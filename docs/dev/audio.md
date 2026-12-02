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
| `map.toml` | the event map (docs/design/audio.md §5.1): `[[on]]` rules, each a trigger (`event`), its selectors, and `sound` or `play`. Optional: content with no map plays nothing |
| any other `.toml` | a family of `[[sound]]` entries (`interface.toml`, `world.toml`, ...), in the synthesiser's form |

A campaign's `data/sounds/` may add families; `limits.toml`, `mix.toml`, and `map.toml` are the
base folder's alone (a campaign's is refused, naming its path). A mod replaces any file whole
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
- `map.rs`: `SoundMap`, the event map, read after the sounds (it names them). Its triggers are
  built one at a time (docs/design/audio.md §10); so far only `ui`, with the selector `act`
  (`UiAct`: `refused`, `move`, `choose`, `back`, `open`, `more`, and `volume`, which the
  design's list gained here: a changed volume row). A trigger not built yet, or a selector its
  trigger does not have, is refused as the file's shape. Each value is checked: an act's name, a
  sound that exists, `delay` 0 to 2 s, `delay_per_cell` 0 to 0.1 s, `gain` −24 to 0 dB. The rule
  with the most selectors wins (`SoundMap::ui`); two that could answer one happening with as
  many selectors fail the load, both named by their place in the file.
- `mod.rs`: `Sounds`, what `Content::sounds()` gives: the sounds in the table's order
  (`all`, `get`), the file each came from (`file_of`, for errors of the rules that will name
  sounds), `limits`, `mix`, `map`, and `buffers`.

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
`magic.toml` (`lightning`, `thunder_roll`, `fire`, `frost`), `alerts.toml` (`descend`). The map
plays two so far: `beep` at a refused key and a changed volume, `tick` at a list's cursor
("The interface's sounds" below); the rest wait for the triggers of PR 7 on. The lightning is the owner's pick by ear (#2312, "B5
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
  opened and nothing is rendered, and no play is sent; turned off later, the master is 0 and
  nothing more is sent. `--no-audio` gives no maker at all: no set-up thread starts.
- **The plays** (`Sound::frame`'s schedule): a play asked for waits until the frame its moment
  falls in (the next frame taken to be as far off as this one was), then goes with the rest as
  its delay, under a frame long. A sound that started less than its `cooldown` before is
  dropped at its start. No play is sent before the set has gone to an open device (a play then
  could only miss its buffer: the mixer drops one whose buffer is not ready, and it never sounds
  late, `a_play_before_its_buffer_is_ready_is_dropped`), in a capture, or with frozen visual
  time (`--freeze-time`); none waits through them either.

### The interface's sounds

The `ui` trigger (docs/design/audio.md §5.2, PR 6b; `audio/ui.rs`). The interface says what it
did as a `Ui` (an act, and for a volume the bus of the row) on the client's `ui` queue, raised at
its choke points and never by a screen:

| Act | Where it is raised |
|---|---|
| `refused` | play's key router (`input.rs`, `Gameplay::press`): a press no command of the input mode and no developer key took; a held key's repeats are silent |
| `move` | the screens' router: a moving key (Up, Down, a page) the top screen answered by staying |
| `open`, `back`, `choose` | the router, from the screen's answer (`act_of`): a screen or dialog opened; closed or returned to; a row chosen or an action taken |
| `more` | play's router: a command at the message line's `--more--` |
| `volume` | the screens' router, from the settings' copy a press changed: the first row changed of Volume, Interface, Game, and Alerts. Its play goes on that row's bus (the master's on the interface's), so it is heard at the new level |

The shipped map plays `beep` for `refused` and `volume`, `tick` for `move`, and nothing for the
rest (§9.3). `ui::requests` turns a frame's acts into plays, a pure function of the acts, the
content, and the settings (nothing of the run, so nothing hidden can sound): each rule's entry is
the sound's buffer (its variation slot by a count of plays), `gain` in linear, no pan, a width of
1 (0 with Mono), its category's bus, its priority, instances, and duck. Two plays of one sound at
one moment in a frame are one, the louder. Reduced audio keeps only sounds of `[reduced].priority`
and up. The frame is the interface's turn: at most `[turn].plays` (`[reduced].plays`) a frame, the
highest priorities first, then the earliest. Tested in `audio/ui_tests.rs`, and through the
whole client (keys on the main menu, the settings, and in play) in `client/sound_tests.rs`.

A key a screen ignores is not `refused`: a screen answers a key it did nothing with as one it
used (`ScreenAction::Stay`), and telling them apart would be each screen's work. The rules' own
refusals (walking into a wall) are told by a message, and sound with the `message` trigger (PR 7).

`cargo xtask sfx ID... --play` plays sounds through the same output on the default device, as
the game would (`xtask/src/sfx/play.rs`; docs/dev/cli.md).
