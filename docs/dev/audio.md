# Audio: sounds in data

The design is `docs/design/audio.md`. The synthesiser (`crates/ascmearc-synth`) documents
itself: its README is the quick start, and its rustdoc (`cargo doc -p ascmearc-synth --features
serde --open`) is the reference for the vocabulary, its ranges and checks, rendering, loudness,
and the bit-exact rules. **This file keeps only how the game uses it.** The engine's mixer and
its threads are `client.md` "The engine's mixer"; `cargo xtask sfx` is in `cli.md`.

## The crates

- **The synthesiser knows no game.** `crates/ascmearc-sfx` is the game's side of a sound: its mix
  (category, priority, instances, cooldown, ducking), the sound files' form and loader, and the
  sound set the host's set-up thread renders. It depends on the synthesiser and the music crate,
  never the other way round.
- **The workspace makes the synthesiser's types by their constructors**, never by a literal,
  and a match on one of its enumerations has a `_` arm (#2437; the rule is in the synthesiser's
  `sound` module docs).

## The sound files: `data/sounds/`

- **Presentation only**: the simulation says what happens and is heard, and knows no sound; the
  client's map answers it by the simulation's own names. The folder is not in the content
  fingerprint, so changing a sound or a mix number keeps every save and replay valid.
- `README.toml` is the vocabulary for authors; `limits.toml` what content may ask for;
  `mix.toml` how the sounds are put together; `map.toml` the event map
  (`docs/design/audio.md` §5.1); any other file a family of `[[sound]]` entries, each one flat
  table with the mix's fields beside the synthesiser's.
- **`limits.toml`, `mix.toml`, `map.toml`, `ipa.toml` (the sounds of sung words), `artists.toml`
  (who sings and plays by networks, whose files lie in `assets/music/networks/`), and `tones.toml`
  (what a mute does to an instrument) are the base folder's alone**: a campaign's is refused. A
  campaign may add families; a mod replaces any text file whole (`mods.md`).
- **No number of the mix is in code**, only the ceilings: every table and number of `mix.toml`
  is required, each in a range in the code.
- **Content with no sound in it loads**, with or without the folder; content with a sound must
  have both numbers files.
- **A patch is not a sound**: a sound of category `music` is an instrument a piece's notes play
  (`docs/design/music.md` §9.1). The map cannot name one, the sound set holds none, and it
  counts in no limit of the effects; `music.md` "The loader".

## The loader

`crates/ascmearc-sfx/src/files/` reads and checks the files, with the simulation's names in the
map as text; `crates/ascmearc/src/audio/files.rs` finds them in the content. A name the content
lacks fails the game's start, not `ascmearc-cli` or xtask, which load no resolved map.

- **Every error names its file**, and a sound's error names the sound and its field's line.
  Each refusal has a test.
- **The event map's triggers and selectors are fixed lists**: an unknown trigger, or a selector
  its trigger does not have, is refused by name.
- **The rule with the most selectors wins**; two rules of one trigger with as many selectors
  that could answer one happening fail the load, both named (checked again once the ids are
  known). `cargo xtask sfx --map` lists the rules and what no rule answers.
- **A new sound** is one `[[sound]]` entry in a family file and, to be heard, one `[[on]]` rule
  in `map.toml`. A new trigger is built into `files/map.rs` with its selectors.

## The game's sounds

- **A changed render hash is a changed sound**: each sound's render is held in an `insta`
  snapshot (`files/render_tests.rs`); name the change in the PR and read the numbers'
  diff. A sound is also held the same at 44.1 and 96 kHz as at 48.
- **The lightning is the owner's pick by ear** (#2312, "B5 storm"); the other sounds' trims are
  set by measure so the set sits together, for the owner's ear to settle.
- `cargo xtask sfx` renders them as the game does; `cargo xtask sfx ID... --play` plays them
  through the game's output.

## In the game

The client's side is `crates/ascmearc/src/audio/`.

- **The game's thread says what should be heard and nothing more** (the owner's rule): it
  renders nothing, holds no buffer, and frees none. The engine's set-up thread renders and its
  audio thread mixes.
- **The client gives the host a maker** (`audio/makers.rs`) unless `--no-audio`; the host calls
  it on its set-up thread only. The set goes once the host has said `AudioOpened`, and again
  only for new content.
- **Sound off sends no mixer numbers**, so no device is opened and nothing is rendered.
- **A play is never late**: none is sent before the set has gone to an open device, in a
  capture, or with frozen visual time, and none waits through them.
- **Sound stopped** (the host's audio panicked): the player is told once on the message line.
- **The loudness jitter is drawn by the client's visual generator** (`render/rng.rs`), never
  core's.
- **Reduced audio** keeps only the sounds of `[reduced].priority` and up, and no play ducks.

### The interface's sounds

- **An interface sound is raised at its choke point, never by a screen**: the screens' router
  and play's router put a `Ui` act on the client's queue (`audio/ui.rs`).
- **The interface's plays are a pure function of the acts, the content, and the settings**:
  nothing of the run, so nothing hidden can sound.
- **A key that does nothing is silent**, in play and on every screen (the owner, #2601: no beep
  for it). The rules' own refusals are told by a message and sound with the `message` trigger.

### A turn's sounds

- **No trigger reads the world**: a turn's sounds come from the outcome's events (kept only
  when the player perceived them), the new message lines, and the snapshot's heard sounds
  (`audio/turn.rs`). A heard sound has its kind, its volume, and a rough place, never who made it.
- **Only the last action a frame applied is heard.**
- **The moments are the presentation's** (`ui/moments.rs`): a blow when it lands on screen, a
  spell's at its phases; with `motion` off, all at the turn's start.
- **The director is a pure function** (`audio/world.rs`) of the happenings, the content, and the
  settings. A seen sound is placed and quieter with distance; a heard one takes its volume's gain
  and muffle and nothing of the distance (core has already carried the noise).
- **When the next turn is shown, what of the last still waits is dropped**, but an alert.
- The no-leak test: a creature the player can neither see nor hear changes no play.

**On the web** the client does the same and nothing more (`client.md` "The web's output"); the
sound starts with the player's first key or click, the browser's rule.
