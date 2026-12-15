# Audio: sounds in data

Developer notes on the game's sound effects. The design, and the plan of the PRs that build it,
is `docs/design/audio.md`; this file describes what is built. The synthesiser
(`crates/ascmearc-synth`) documents itself: its README is the quick start, and its rustdoc
(`cargo doc -p ascmearc-synth --features serde --open`) is the reference for the vocabulary's
types, their ranges and checks, rendering, loudness, the player, and the bit-exact rules. This
file keeps only how the game uses it. `cargo xtask sfx` is in docs/dev/cli.md "`cargo xtask`
commands in detail".

**Two crates.** The synthesiser is a library that knows no game: a sound's layers and what is
done to their sum, its checks, its renderings, and `bank`, a list of sounds as bytes.
**`crates/ascmearc-sfx`** is the game's side of a sound (#2427): its `Mix` (the `category`, its
bus and volume row; `priority`, `instances`, `cooldown`, `spatial`, `duck`, and the play's
`jitter.gain`), which the mixer reads and the renderer never does, beside the synthesiser's
`Sound` in a `GameSound`; the `Category` enum; `validate`, the mix's ranges and then the
synthesiser's checks; the sound files' form (`ascmearc_sfx::File`, its `serde` feature); and
the sound set (`ascmearc_sfx::set`: the bytes and the `Maker`), the seam between the game and
its host's set-up thread on the desktop and in the web's worker; and `ascmearc_sfx::music`, a
music stream as the engine's `Stream` carries it (the controls `MONO`, `PAN`, `MUFFLE` and
`set`; a `Mark` as two words, `words` and `mark`), which the client's maker and the worklet
share. Core, the client, the worklet, and xtask depend on it; it depends on the synthesiser and
the music crate, never the other way round.

**The workspace builds the synthesiser's types by their constructors** (#2437; the rule is in
the crate's `sound` module docs): `Sound`, `Layer`, `Loudness`, `Rendering`, and
`check::Error` are `#[non_exhaustive]`, so the workspace makes them with `Sound::new`,
`Layer::new`, `Loudness::DEFAULT`, and `Error::new` and sets fields after, never by a literal,
and a match on one of its enumerations has a `_` arm. A caller that logs one of its errors
calls `to_string()`; the sound set's `set::Error` and `set::Failure` wrap them.

## The sound files: `data/sounds/`

**Presentation only.** No rule reads the folder and it is not in the content fingerprint, as
the particles and `data/effects.toml` are not: changing a sound or a mix number keeps every
save and replay valid (`content/sound/tests.rs`, `the_rules_never_read_a_sound`, plays the
same run with sounds added and the mix changed and compares the state hash after each action).

| File | What it holds |
|---|---|
| `README.toml` | the vocabulary, every field with its range and default, for authors: comments only, so it loads as a family with no sound |
| `limits.toml` | `[limits]`: what the content may ask for (sounds, a sound's layers, length, and variations, the set's buffers, the cache's megabytes), each under a ceiling in the code |
| `mix.toml` | how the sounds are put together: `[loudness]` and `[lfe]` (the synthesiser's `Loudness`), `[voices]`, `[turn]`, `[place]`, `[heard.loud]`, `[heard.clear]`, `[heard.faint]`, `[levels]`, `[duck]`, `[limiter]`, `[reduced]`, `[setup]`, `[music]` (the music's level, budget, and fades: docs/dev/music.md "The loader", "The title's music"). Every table and number required, each number in a range in the code |
| `map.toml` | the event map (docs/design/audio.md §5.1): `[[on]]` rules, each a trigger (`event`), its selectors, and `sound` or `play`. Optional: content with no map plays nothing |
| any other `.toml` | a family of `[[sound]]` entries (`interface.toml`, `world.toml`, ...): each entry one flat table, the mix's fields beside the synthesiser's (`ascmearc_sfx::File`) |

A campaign's `data/sounds/` may add families; `limits.toml`, `mix.toml`, and `map.toml` are the
base folder's alone (a campaign's is refused, naming its path). A mod replaces any file whole
(docs/dev/mods.md).

**The loader** is `crates/ascmearc-core/src/content/sound/`:

- `load.rs` reads the table (`ContentFiles::table("sounds")`, so every file counts as read),
  sorts the files into the limits, the mix, and the families, and checks each sound with
  `ascmearc_sfx::validate` (the mix's ranges, then the synthesiser's own `validate`) against the
  limits file's numbers. A family file reads into `ascmearc_sfx::File`: each `[[sound]]` entry
  is read as a table, the mix's fields (and `jitter.gain`) taken out into a `Mix`, and the rest
  read by the synthesiser's own form (its `serde` feature), so there is one copy of each
  vocabulary and the files keep the one flat shape their authors write. `File::parse` splits
  toml's spanned tables (`toml::de::DeTable`), so an error in an entry shows its field's line
  (what the synthesiser checks as it makes the sound, such as a `root` that is no pitch, the
  entry's) and names the sound. Then the whole set: no id twice (across files and campaigns), at most `sounds`
  sounds, and at most `buffers` renderings (each sound's `variations`, and each slot of a sound
  a `heard` rule plays again at each muffle class: `Sounds::buffers`).
- `limits.rs`: `SoundLimits`. The three a single sound is checked against are the
  synthesiser's `Limits` (the game's numbers, and the defaults for content with no file, are
  here: the synthesiser keeps only the ceilings), and their ceilings its `Limits::CEILING`, what
  its voice is made to hold; `sounds`, `buffers`, and `cache_mb` have ceilings of their own, written beside each in `limits.toml`.
- `mix.rs`: `SoundMix` and its tables. `[loudness]` and `[lfe].crossover` are checked by
  `Loudness::validate`; the rest by the ranges in `mix.rs`'s `range` module, written beside each
  number in `mix.toml`. `[reduced].plays` is at most `[turn].plays`, and the `[heard]` gains fall
  from `loud` to `clear` to `faint`. A `[heard.*].lowpass` is in the synthesiser's own range for
  a muffled rendering (`ascmearc_synth::check::range::MUFFLE`); the **muffle classes** are the
  distinct low-passes, from `loud` to `faint` (`Heard::muffles`: 3000 and 1200 Hz shipped).
- `map.rs`: `SoundMap`, the event map, read after the sounds (it names them). Its triggers are
  built one at a time (docs/design/audio.md §10): `ui`, with the selector `act` (`UiAct`:
  `move`, `choose`, `back`, `open`, `more`, and `volume`, which the design's list
  gained in PR 6b: a changed volume row; its `refused`, a beep for a key that did nothing, was
  cut by the owner, #2601), and since PR 7 the seen ones of §5.2 (`step`, `door`,
  `break`, `attack`, `launch`, `death`, `spell`, `trap`, `status`, `level`, `fall`, `message`;
  `Trigger`, each with its selectors, `Trigger::keys`), and since PR 8 `heard`, a sound heard
  from a source the player does not see, with `kind` (a `SoundKind`'s name, `SoundKind::NAMES`)
  and `volume` (`faint`, `clear`, `loud`, `Volume::NAMES`). `SoundMap::heard_sounds` is what the
  `heard` rules play: the sounds that have muffled renderings. A trigger no one knows is refused
  as the file's shape. A selector its trigger does not have is refused by name, with the
  trigger's list. A selector's values are a fixed list of words (`Key::words`: `who`,
  `strike`, `phase`, `kind` of `heard`, `volume`, ...; `began` is a boolean) or ids of the content (`terrain`, a terrain's id;
  `creature`, a creature tag, which means every actor that shows it, `SeenActor::has_tag`: a
  happening's `creature` is a bit for each tag the rules name, `SoundMap::creature`; `damage`, `effect`,
  `trap`, `status`, and `id`, a message id such as `items.pick_up`). Both are numbers once read
  (a word's place, an id's index): a `Happening`, what the client perceived, is a trigger and a
  number for each key it says. The words, the sounds, `delay` 0 to 2 s, `delay_per_cell` 0 to
  0.1 s, and `gain` −24 to 0 dB are checked as the file is read; the ids once the rest of the
  content is (`SoundMap::resolve`, called from `Content::load` after the particles' own
  `check_world`), each refusal naming `map.toml`. The rule with the most selectors wins
  (`SoundMap::plays`, `SoundMap::ui`); two of one trigger with as many selectors that could
  answer one happening fail the load, both named by their place in the file: checked again after
  the ids are known, so two creature tags one type carries clash. Tested in
  `content/sound/tests.rs` (the `ui` rules and the file's shape) and `content/sound/map_tests.rs`
  (the seen triggers, the ids, their refusals). `cargo xtask sfx --map` lists the rules and what
  no rule answers (docs/dev/cli.md).
- `mod.rs`: `Sounds`, what `Content::sounds()` gives: the sounds in the table's order
  (`all`, `get`, each a `GameSound`: the synthesiser's `sound` and the mixer's `mix`), the file each came from (`file_of`, for errors of the rules that will name
  sounds), `limits`, `mix`, `map`, and `buffers` (the set's renderings, muffled ones counted).

**Every error names its file**: a sound the synthesiser refuses gives the family's file and
"sound `beep`: layer 1: `decay` is 0.001, outside 0.002 to 4"; a toml shape error (an unknown field, a square with a
`duty`) the file's parse error; a count past a limit names `limits.toml`; a sound with either
numbers file missing names the first family that holds a sound. Each refusal has a test in
`content/sound/tests.rs`.

**A patch is not a sound.** A sound of category `music` is an instrument a piece's notes play
(docs/design/music.md §9.1): the loader keeps it apart (`Sounds::patches`, the synthesiser's
`Sound` alone, its mix's fields passed over: not among `Sounds::all`), checks it as a patch with the music's limits (`validate_patch`, docs/dev/music.md
"The loader"), and counts it in neither `sounds` nor `buffers`. The map cannot name one, the
sound set holds none, and `cargo xtask sfx` leaves them to `cargo xtask music`. Its bus is the
music's (`BUS_MUSIC`). The patches are `data/sounds/music.toml` (the orchestra) and `organ.toml` (the portative).

**Content with no sound in it loads**, with or without the folder: `SoundLimits::default()` and
`SoundMix::default()` are the shipped files' numbers (a test holds them equal), used only where
the files are absent; content with a sound must have both files.

## The game's sounds

The first twelve (docs/design/audio.md §9.2), one family file a category: `interface.toml`
(`beep`, `tick`), `world.toml` (`step`, `door`, `pickup`), `combat.toml` (`hit`, `miss`),
`magic.toml` (`lightning`, `thunder_roll`, `fire`, `frost`), `alerts.toml` (`descend`). The map
plays them all: `beep` and `tick` for the interface ("The interface's sounds" below), and the
rules of docs/design/audio.md §9.3 for a shown turn ("A turn's sounds" below): `thunder_roll` is
heard thunder only (a lightning trap's clap out of sight; the seen lightning has its own roll). The lightning is the owner's pick by ear (#2312, "B5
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

- **The maker** (`audio/makers.rs`, `SetMaker`): `ascmearc_sfx::set::Maker` behind the seam's
  `BufferMaker`. `Client::sound` gives one to the host when it starts (`ascmearc-app`'s `desktop.rs`,
  `host::App::sound`), unless `--no-audio`; the host calls it on its set-up thread only. The
  game's desktop build turns the engine's `audio-device` feature on (`crates/ascmearc-app/Cargo.toml`).
- **The set** (`audio/set.rs`, `Packed`): the content's sounds packed once a content
  (`ascmearc_sfx::set::pack`: every synthesiser's field of every sound, written by the synth's
  list codec `ascmearc_synth::bank` with its own version, and the mix's `[loudness]` and
  `[lfe]`; the mixer's fields of a sound stay on the game's thread, which plays a buffer by its
  number; music stores its patches with the same codec, not in a set, so the set's format is
  the effects' alone), the interface's sounds first so that they are rendered first, then the rest in the
  content's order. A buffer is a sound's variation slot, numbered by each sound's slots in turn
  (`Packed::number`). After them come the **muffled renderings**: each sound a `heard` rule plays,
  in the set's order, at each muffle class, every slot (`ascmearc_sfx::set::Muffled`, the set's
  format 2; `Packed::number` with the class's corner). A muffled rendering is the synthesiser's
  `Voice::muffled`: the same sound through a two-pole low-pass at the corner after the band's
  top, then made as loud as every rendering is, so how much quieter it plays is the play's gain
  alone (`render_muffled`; `filter_tests.rs` holds the response). The
  `set` module (`crates/ascmearc-sfx/src/set.rs`) documents the bytes; its `Maker` renders a
  buffer with the synthesiser's `InSteps`, which fills it in steps of 4096 frames at most, then
  steps its `Finish`, which brings it to the loudness and trims a spaced sound's end in steps
  of the same size: the same bits as `render` (the synthesiser's `finish_tests.rs` and
  `ascmearc-sfx`'s `set_tests.rs`; the client's `audio/tests.rs` holds the built-in set to it,
  and to a step a block).
- **A frame** (`audio/mod.rs`, `Sound::frame`): the levels every frame, from the `[audio]`
  settings (`settings/audio.rs`): the master and the four rows as `(percent / 100)²`, the Game
  row on the world, combat, and magic buses, the Music row on the music bus (ambience has no row
  yet and plays at the master), `mute_unfocused`, and the speakers. The mixer's numbers
  (`MixParams`, from `mix.toml`: `[voices]`, `[levels]`, `[duck]`, `[limiter]` in linear gain,
  `[setup].wake`, `[music].resume_fade`, and `limits.toml`'s `cache_mb`) whenever they change, the first frame among them: the host opens
  no device before it has them. The set once the host has said `AudioOpened`, and again only for
  a new content (the Mods screen's Apply); a device that closes and opens again needs nothing
  from the client.
- **Sound off** (`[audio].sound = false`): the mixer's numbers are never sent, so no device is
  opened and nothing is rendered, and no play is sent; turned off later, the master is 0, the
  music is stopped, and nothing more is sent.
- **Sound stopped** (`InputEvent::AudioStopped`: the host's set-up thread or mixer panicked,
  docs/dev/client.md "The desktop's output"): as a device closed, and the player is told once
  on the message line, in the first frame with a run (`ui/sound.toml`'s `stopped`).
- **The music** (`audio/music.rs`, `MusicMaker`): stream commands for the piece the place cues
  (docs/dev/music.md "The title's music"), and for a performer's piece the player hears in the
  world, placed at its instrument by the same law as a turn's sounds (`audio/world.rs`'s
  `placing`; docs/dev/music.md "A piece placed in the world"). `--no-audio` gives no maker at
  all: no set-up thread starts.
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
| `move` | the screens' router: a moving key (Up, Down, a page) the top screen answered by staying |
| `open`, `back`, `choose` | the router, from the screen's answer (`act_of`): a screen or dialog opened; closed or returned to; a row chosen or an action taken |
| `more` | play's router: a command at the message line's `--more--` |
| `volume` | the screens' router, from the settings' copy a press changed: the first row changed of Volume, Interface, Game, and Alerts. Its play goes on that row's bus (the master's on the interface's), so it is heard at the new level |

The shipped map plays `beep` for `volume`, `tick` for `move`, and nothing for the
rest (§9.3). `ui::requests` turns a frame's acts into plays, a pure function of the acts, the
content, and the settings (nothing of the run, so nothing hidden can sound): each rule's entry is
the sound's buffer (its variation slot by a count of plays), `gain` in linear (less its
`jitter.gain` draw, below), no pan, a width of
1 (0 with the Speakers on Mono, `AudioSettings::mono`), its category's bus, its priority, instances, and duck. Two plays of one sound at
one moment in a frame are one, the louder. Reduced audio keeps only sounds of `[reduced].priority`
and up. The frame is the interface's turn: at most `[turn].plays` (`[reduced].plays`) a frame, the
highest priorities first, then the earliest. Tested in `audio/ui_tests.rs`, and through the
whole client (keys on the main menu, the settings, and in play) in `client/sound_tests.rs`.

A key that does nothing is silent, in play and on every screen (the owner, #2601: no beep for
it; `client/sound_tests.rs`, `a_key_play_has_no_use_for_beeps`). The rules' own
refusals (walking into a wall) are told by a message, and sound with the `message` trigger (PR 7).

### A turn's sounds

The seen triggers (docs/design/audio.md §5.2, §5.3, §5.5; PR 7). Each frame the client asks
`Sound::turn` to read the run's last shown turn, once (by `Game::applied`; a new run is watched
by its `Tracked::made`), and the next frame plays it:

- **What was perceived** (`audio/turn.rs`, `happenings`): the outcome's events, which core keeps
  only when the player perceived them, and the lines new in the message log (`Game::unread`),
  by their ids, and the sounds the player heard from sources they do not see
  (`PerceptionView::sounds`: a `heard` happening of its kind and its volume at its rough place,
  never who made it, when the turn is shown). The rest is read from the perception snapshot:
  where the player looks from (the listener), the player's id (`who`, `target`), the event
  map's creature tags each actor the player sees shows
  (`SoundMap::creature`, asked of `SeenActor::has_tag`, so a reflection in a hall of mirrors
  never shows `breathing`), kept from the last turn for one that died or stepped out of sight
  (`Known`), and a cell's terrain as the player sees or
  remembers it. No trigger reads the world. Only the last action a frame applied is heard: a
  frame that applies several sounds the turn the map ends on.
- **Where** (`Perceived::place`): the cell the event names, as cells from the listener: where a
  step went, the door, the chest or the wall, where a blow landed (the attack's `to`), where a
  missile was loosed (or the first cell of it the player saw), where one died, a spell's origin
  for its `cast` and its centre or its bolt's last cell for `impact` and `linger`, the trap, the
  ice; a heard sound's rough place. A status, a level change, and a line have none.
- **When** (`ui/moments.rs`): the director computes no time of its own. A blow when it lands
  (`ui/blows.rs`: a lunge's contact, a missile reaching the cell), a death with the blow that
  caused it, a launch when its missile leaves (`ui/missiles.rs`: a turn's missiles one after
  another), a spell's `cast`, `impact`, and `linger` at the starts of its timeline's phases
  (`ui/spells.rs`'s `schedule`, which the spells' drawing uses too: a turn's casts one after
  another); a level change with its fade, which starts when the turn is shown (`ui/effects.rs`:
  the new level fades in from black); everything else when the turn is shown. With the `motion` effect off, all at the
  turn's start.
- **The director** (`audio/world.rs`, `requests`): a pure function of the happenings, the
  content, and the settings. Each happening's entries at its moment plus their `delay` and
  `delay_per_cell` for each cell away (Chebyshev; none without a place); reduced audio keeps
  `[reduced].priority` and up. **The place** (docs/design/audio.md §5.4): a `spatial` sound's pan
  is `clamp(dx / [place].pan_cells, −1, 1) × [place].pan_width`, `dx` the cells right of the
  listener, and a seen one is `[place].distance_db` quieter a cell away, at most
  `[place].distance_max`; a heard one takes its volume's `[heard.*].gain` and muffle class and
  nothing of the distance (core has already carried the noise round corners and through doors).
  A sound that is not `spatial` is in the middle at its own gain (a heard one still at its
  volume's gain and muffle). With the Speakers on Mono no pan and a width of 0. Then plays of one
  sound within `[turn].stagger` are one, the earliest moment at the loudest one's gain, pan, and
  rendering; at most `[turn].plays` (`[reduced].plays`), the highest priorities, then the
  earliest; then each that falls within `stagger` of the one before is put `stagger` after it,
  in the order of the moments and the events. Each on its category's bus; with reduced audio
  no play ducks (§6.3; the interface's too).
- **A play's loudness jitter** (`audio/mod.rs`, `jitter`; the interface's plays too): a sound
  with a `jitter.gain` plays up to that many dB quieter, drawn evenly from the count of plays
  (which picks its slot too) and the sound's group by the client's visual generator
  (`render/rng.rs`), never core's. Shipped: `hit` and `step`, 2 dB each.
- **The schedule** (`audio/mod.rs`): as for the interface. When the next turn is shown, what of
  the last still waits is dropped, but an alert: new input completes a running turn, as it
  completes its motion.

Tested in `audio/turn_tests.rs`: a rat behind a closed door is not heard and is once the door is
open; the moments are the presentation's, and the turn's start without motion; the merging, the
stagger, the cap, and reduced audio; a turn heard once, and the next one dropping what waits
but the alert; the same plays with a creature the player can neither see nor hear and without
it (the no-leak test: core tells of no sound, and the happenings and the plays are the same);
a storm giant patrolling a hall behind a closed door, heard as exactly what the perception
snapshot says (kind, volume, rough place) at all three volumes, each at its volume's gain and
muffled rendering (an `insta` snapshot); the lightning at 3 and 20 cells, a pick-up, and
footsteps at each volume, in stereo and with the Speakers on Mono (a snapshot); and
`delay_per_cell`, and no duck with reduced audio.

`cargo xtask sfx ID... --play` plays sounds through the same output on the default device, as
the game would (`xtask/src/sfx/play.rs`; docs/dev/cli.md).

**On the web** the client does the same and nothing more: the page's host forwards its frames
to a worker that renders the set with the same maker's code and an AudioWorklet that mixes with
the same mixer, compiled to wasm (docs/dev/client.md "The web's output"). The sound starts
with the player's first key or click (the browser's rule), and the main menu takes one.
