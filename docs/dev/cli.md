# Command-line reference

Developer notes for the development interface (moved from CLAUDE.md, #1505): every flag of the
game (`ascmearc`), the terminal client (`ascmearc-tui`), the headless dev tool (`ascmearc-cli`), the `cargo xtask` commands in detail,
the replay format, the dump layers, and the action text syntax. What the interface must do is
`spec/13-development.md`; CLAUDE.md keeps the one-line command table and
points here. Keep it current with the code, as CLAUDE.md says: a new flag, `--screen` name,
scenario, dump layer, or action is added here in the same PR, by its group, never at the end
(an action's rules belong in its own topic file; here its syntax and a short gloss).

The flags, layers, verbs, and dump fields are ids and stay English; the words the game and the
dumps show the player come from `assets/lang/` (`docs/dev/localization.md`).

Where the lists come from: `--scenario` names are the files of `assets/campaigns/*/scenarios/`,
`--screen` names are `ui/screens.rs::ScreenName` (clap lists them: `cargo dev --help`), dump
layers are `dump/layer.rs::Layer`, and action verbs are `action/text.rs`'s `VERBS` table (read by
`Action::from_str`).

## `cargo xtask` commands in detail

The one-line table is in CLAUDE.md ("Commands"); this is what each row does.

`target/` below is Cargo's target directory: xtask follows `CARGO_TARGET_DIR` (else `cargo
metadata`'s `target_directory`) for the build output it reads and the files it writes
(`xtask/src/main.rs::target_dir`, the one place).

- **Screenshot smoke test**, `cargo xtask smoke`: writes `target/xtask/smoke.png`; captures
  after 60 frames, retried once after 600 if the capture is a single flat color, which still
  fails: #669.
- **Short GIF for review**, `cargo xtask clip [--scenario NAME | --replay FILE] [--actions TEXT]
  [--from S] [--to S] [--fps N] [--size WxH] [--scale F] [--crop X,Y,W,H] [--width W] [-o
  OUT.gif] [--strip N] [--keep-frames DIR] [--before-ref REF [--side-by-side]] [-- GAME
  FLAGS...]` (`xtask/src/clip.rs`, #2272): runs the game with `--clip` into a
  temporary folder under `target/xtask/` (removed after) and encodes an animated GIF that loops
  forever, then prints its frames, size, and bytes. Defaults: 0 to 1.5 s at 30 fps (at most 50:
  a GIF frame shorter than 1/50 s plays slow), a `640x360` window at scale 1, out
  `target/xtask/clip.gif` (relative paths are from the workspace root). `--actions` makes a
  replay of them from `--scenario` first (`ascmearc-cli replay --create`); `--replay` takes one
  made already. `--crop` cuts a rectangle of the window's pixels, then `--width` scales it
  (keeping the aspect). Anything after `--` goes to the game as it is (`-- --character
  dwarf,warrior`; `-- --keys "Esc s" --keys-after-frames 1` acts in the clip's second
  frame; `cargo xtask clip -- --screen main` is the title scene behind the main menu); with
  `--actions`, the flags among them that shape the run (`--seed`, `--character`, `--name`,
  `--talents`, `--mod`, `--content-dir`) go to `replay --create` too, so the replay starts that
  run, not the scenario's own. One palette for every frame (255 colours by median cut, weighted so the
  few bright glyphs keep theirs beside the dark floor's shades, no dithering), and each frame
  stores only the rectangle that changed, its unchanged pixels transparent: a 1.5 s clip of a
  spell at 640×360 is about 300 KiB. The same command makes the same bytes every time.
  `--strip N` also writes N frames side by side, evenly spaced from the first to the last, as a
  PNG next to the GIF (`clip.strip.png` beside `clip.gif`): the motion at a glance, and what a
  still review reads. `--keep-frames DIR` keeps the game's frames there as it saved them (full
  window, before `--crop` and `--width`; `DIR` is not emptied first), to look at one frame.
  `--before-ref REF` (a branch, tag, or commit, e.g. `origin/main`) records the same clip at
  that commit too, the "before" of a PR: it checks REF out in a temporary git worktree at
  `<target>/xtask/clip-before/src` (removed after), builds it there in a target directory of
  its own, `<target>/xtask/clip-before/target` (kept, so the next run builds incrementally;
  sharing one would leak the other commit's stale artifacts), makes its replay there from the
  same `--actions`, and writes `<OUT>.before.gif` beside `OUT` (its strip with `--strip`, its
  frames in `DIR/before` with `--keep-frames`). `--side-by-side` also writes
  `<OUT>.compare.gif`, before on the left and after on the right. The path values of the game
  flags (`--mod`, `--content-dir`, `--config-dir`, `--save-dir`) are taken from the directory
  you run the command in, in both runs: a scratch mod in `target/` reaches the "before" too, and
  `--content-dir assets` reads this checkout's `assets/` there (leave it out to compare content:
  each build has its own built in). Posting one on a PR: `cargo
  xtask pr-assets` below.
- **Pictures on a PR**, `cargo xtask pr-assets push <BRANCH | PR> FILE... [--table BEFORE
  AFTER]...` and `cargo xtask pr-assets prune [--merged] [--no-pr] [--yes]`
  (`xtask/src/pr_assets.rs`, #2274): uploads captures and clips to the PR's orphan branch
  `pr-assets/<branch>` through `gh api`, checks their raw URLs answer, and prints the markdown
  (a Before/After table for each `--table` pair), trying a transient GitHub failure again twice;
  `prune` lists the branches of merged and closed
  PRs and deletes them with `--yes`. In full: docs/dev/golden.md "Clips and captures on a PR".
- **Web build**, `cargo xtask web`: writes `target/web/`, without the test world (CLAUDE.md
  "Releases, web build, logs"), and prints the module's size (as built, after `wasm-opt`,
  gzipped). It is the client on the engine's web host (docs/dev/client.md "The crates"). The
  sound's module `audio.wasm` (`crates/ascmearc-worklet`, `wasm-opt` too, its sizes printed)
  and its three scripts go beside it; the build fails if the module imports anything but its
  memory (docs/dev/client.md "The web's output").
- **Release configuration**, `cargo build -p ascmearc-app -p ascmearc-cli`: the plain build, no
  `showcase` feature, the test world left out, as in a release; `cargo test -p ascmearc-assets
  --test release_content` checks it; CI's `release-config` job; docs/dev/campaign.md.
- **Web smoke test**, `cargo xtask web-smoke [--lang CODE] <chrome>`: serves `target/web` (the script itself, `node:http`), drives headless
  Chromium through character creation by its signals, not a count of keys (#2234): Enter (every
  step's choice is preselected; the talents Random, the name empty: a random one) until the new
  character's save `ascmearc/saves/<id>.sav` appears in localStorage (written as the run starts),
  so a new creation step does not break it. Then the story is up (opened once as the run
  begins): `s` (Wait/search) until a turn passes, Enter while none does; the script sees a turn
  pass by faking the page hidden (`document.hidden` true for one `visibilitychange` event: the
  page's own save-on-hide listener, `page.rs`, saves the run's latest turn) before and after
  the key and comparing the save (a synthetic `pagehide` would not do: winit takes it as the page
  unloading and stops the game). Each walk fails with a
  message after a bounded number of tries. Each key waits for the page's next two animation
  frames, so the game has read it before the next is pressed (`xtask/web-driver.mjs`: on
  SwiftShader a frame can take longer than any fixed pause, and two keys read in one frame go to
  one screen). Then four more turns (turn 5), a reload, Continue,
  and a check that the run resumed at turn 5 (the game's log line `resumed <id> at turn 5`);
  then Save and quit to menu from the pause menu (the web's has no Quit, #2590), and Continue again. Writes
  `target/xtask/web-smoke.png` and the browser's console log `target/xtask/web-smoke.log`; fails
  on logged errors. Chromium's GPU: ANGLE on Metal on macOS, SwiftShader (software Vulkan)
  elsewhere. CI's `web-smoke` job runs the script on pushes to `main`, after the web build and
  on its artifact (docs/dev/releases.md). `--lang fi` (before the
  browser) writes `language = "fi"` to the browser's settings first and reloads, so the same run
  is shown in Finnish: read the screenshot for English left over and for letters drawn as `?`
  (the web build's font is the subset, docs/dev/rendering.md "The font"). The server, Chromium's
  start and end, and the CDP connection are `xtask/web-driver.mjs`, which the engine's check
  below shares; Chromium is muted (`--mute-audio`) and its autoplay policy the desktop's. Its
  start is waited on by its own signal (`DevTools listening on` on its stderr) or its exit, at
  most 60 s: the first Chromium on a fresh CI runner can take over 10 s (#2910). The output
  says how long it took (`Chromium answered after N ms`), and Chromium's stderr is written
  beside the screenshot (`<name>-chromium.log`).
  **The sound**: the run fails unless the page's sound runs after the first keys and the host
  logged `audio open: <rate> Hz`. Then `xtask/web-audio-smoke.mjs` serves a site of its own,
  `target/xtask/web-audio/`: the build's `audio.wasm` and scripts, the test's page
  (`xtask/web-audio-test.html`), its recorder (`xtask/web-audio-recorder.js`), and
  `audio-test.json` (`xtask/src/web_audio.rs`: the game's sound set, the commands as words, and
  the desktop mixer's hashes of the same plays). It checks, through the worklet in an
  `OfflineAudioContext` with the buffers adopted and the plays armed behind syncs answered
  before any frame is rendered, that the beep and the lightning (stereo, with a feed) mix to
  the desktop's samples by hash at 48 kHz on two and six channels, and with the page relaying
  the worker's buffers; that the music fixture, loaded and played in slot 0 through the worker
  (its timed score, then the play, sent to the worklet behind a sync), mixes thirty seconds of
  the desktop mixer's samples by hash with the module's `allocations()` unchanged over the
  render; that the context the host starts is suspended, stays so after Escape
  (no activation), and runs after a letter; and that a sound played while the page's thread is
  blocked for two seconds is whole (the samples an offline context makes at the same rate).
  Its log is `target/xtask/web-audio-smoke.log`.
- **Window smoke test**, `cargo xtask window-smoke` (Linux; `xtask/src/window_smoke.rs`,
  #2274): the game in a real window, the engine's window host (`run_window`: winit on X11, the
  wgpu surface), which the captures (offscreen) and the web smoke test never reach. It starts
  an Xvfb of its own (`-displayfd`, a free display) and gives only that to the game, so it never
  opens a window on a desktop, and refuses on other systems; it needs `Xvfb`, `xdotool`, and
  `python3`, and the game on X11 needs `libxkbcommon-x11` (winit loads it at run time; on
  Ubuntu, `libxkbcommon-x11-0`). The game (debug, the test world) runs `--portable` in
  `target/xtask/window-smoke/data` with `--scenario showcase --new` in an 800×450 window;
  `xdotool` types Enter (closing the story) and `s` three times as X key presses, resizes the
  window to 640×400, types `s` again, and `xtask/window-close.py` (libX11 through ctypes) sends
  the window `WM_DELETE_WINDOW`, as its close button does; the game must exit with 0 and leave
  one save, which xtask decodes (`ascmearc_core::save::decode`): its turn must be at least 1 (the
  keys took turns and the close saved them). Then the game starts again on the same folder,
  without `--new`, so it resumes that character, and SIGTERM must end it with 143, leaving the
  same one save at the same turn (a failed resume would have made a second character). A log line at `ERROR`, or a panic, fails it too. The logs are
  `target/xtask/window-smoke/{first,second}.log`. It waits on fixed pauses (8 s after the window
  shows, 2 s after each step), the slow part being lavapipe's first frames. CI's `screens` job
  runs it after the screenshot smoke test.
- **The engine's web host**, `cargo xtask engine-web` (#2227; docs/dev/client.md "The engine's
  web host"): builds the engine's `web-host` example (a stand-in client on the engine's host,
  no game) for wasm32 as the web build is built (the `web` profile, the `wasm-bindgen` CLI of
  the lock file's version, `wasm-opt`) into `target/engine-web/` with `audio.js` beside it (the host's module imports it), and prints the module's size
  (as built, after `wasm-opt`, gzipped). `cargo xtask engine-web-smoke <chrome>` (or `CHROME`)
  then loads it in headless Chromium at a device pixel ratio of 2
  (`xtask/engine-web-smoke.mjs`: no window is opened) and checks the first `Resized` and the
  picture, a key, a resize, the keyboard lost and the page hidden, the device destroyed and
  made anew, a trip through the back-forward cache, and the page left, by the example's
  console log and by the colours of single pixels; writes `target/xtask/engine-web-smoke.png`
  and `target/xtask/engine-web-smoke.log`; fails on logged errors. CI's `web-smoke` job builds
  and drives it after the game's run (docs/dev/releases.md).
- **Regenerate the vast level**, `cargo xtask gen-vast`: writes
  `assets/campaigns/showcase/levels/vast.toml`; deterministic, never hand-edit. `--check` fails
  if the file differs from the generator output; run it after touching `xtask/src/vast.rs` (CI runs it).
- **Check the language files**, `cargo xtask lang [--check] [--strict CODE] [--stamp CODE
  [--restamp]] [--dir PATH] [--mod DIR]...` (`xtask/src/lang.rs`, #1890; CI runs `--check --strict fi`;
  `docs/dev/localization.md` "The checker"): checks `assets/lang/<code>/` against English with
  the `ascmearc-lang` parsers, then each mod's `lang/` laid over it (every folder in `mods/`, or
  the `--mod` folders; `xtask/src/lang/mods.rs`, #1892), reporting what each mod adds under
  `mods/<id>:`. Errors fail the run, a missing id is a warning (an error for a
  `--strict` language). `--stamp CODE` writes `of` into the entries that lack one, `--restamp`
  refreshes the stale ones too (read the diff). `--dir` points it at another language folder.
  The Finnish translator's tools are the same command (`xtask/src/lang/fi_tools.rs`): `--forms fi
  [WORD...]` prints every case form, singular and plural, of every word in
  `assets/lang/fi/lexicon/*.toml` and of each `WORD` given (`"pitkä|miekka/9*A"`), for a native
  speaker's review; `--suggest fi <KOTUS_XML> [WORD...]` reads a local copy of the Kotus word
  list (never shipped; `docs/dev/localization.md` "The Kotus word list") and prints the class
  and gradation it gives each lexicon word without a class (a compound by its last part), says
  where an entry's class differs from the list's, and names the words the list lacks.
- **Check the docs' code paths**, `cargo xtask docs-check` (`xtask/src/docs_check.rs`, #1667):
  every code name in an inline code span of CLAUDE.md, `spec/`, and `docs/dev/` (not
  `docs/design/`, which is history) must name something in the sources under `crates/` and
  `xtask/`: a file by its path's tail (`world/allies/familiar.rs`), with its items
  (`ui/screens.rs::ScreenName`), a type's item (`World::state_hash`), a module's
  (`ui::step_dialogs::trap_dialog`), `shoot_tests::a_shade_...` by the start of its name. It is a
  grep: an item is found when it is a word of the file (outside `//` comments), so it catches a
  file moved or gone and a name renamed or gone, not every stale detail; a bare file name
  (`action.rs`) is found in any folder. Names from outside the workspace (`std`, wgpu) are
  passed over, and `IGNORED` there lists the intentional exceptions. CI runs it. The lists of
  this file are held by tests too: every `--screen` value (`ui/screens.rs`), scenario
  (`content/scenario.rs`), dump layer (`dump/layer.rs`), and action verb (`action/text.rs`'s
  `VERBS`) must be written here as code.
- **Third-party notices**, `cargo xtask licenses`: regenerates `THIRD_PARTY_LICENSES.html` with
  `cargo-about`, config `about.toml`/`about.hbs`; install: `cargo install cargo-about --locked
  --features cli`; `--check` fails when it is stale (CI runs the same `cargo about` call in shell,
  without building xtask: keep `.github/workflows/ci.yml`'s `deny` job in step with
  `xtask/src/licenses.rs`). **Run it after changing
  dependencies** (`Cargo.toml`/`Cargo.lock`); keep `about.toml`'s `accepted` list in sync with
  `deny.toml`'s `allow`.
- **Player wiki tables**, `cargo xtask wiki`: writes `wiki/src/generated/*.md` from the game data
  (not committed: CI and the release workflow run it before `mdbook build wiki`); `--build` also
  runs `mdbook build wiki` into `wiki/book/` (needs `cargo install mdbook --locked`);
  `--check-links` builds, then fails on any link to a missing page or anchor, or an anchor
  defined twice (CI runs it).
- **Golden screenshots**, `cargo xtask golden`: a local tool for checking a visual change by
  hand, not a CI check (CI runs no goldens since 2026-12-05); compare, authoritative on Linux with
  lavapipe only; `--local` captures to `target/xtask/golden/*.local.png`, no compare; `--update`
  rewrites references (CLAUDE.md "Golden screenshots"). An entry that passes with over half its
  pixel budget used is listed as `DRIFT`, a warning, not a failure; an entry's `mask` leaves
  rectangles out of the compare (`docs/dev/golden.md`).
- **The abcjs oracle**, `cargo xtask abc-oracle [--check]` (`xtask/src/abc_oracle.rs`): asks
  abcjs (`tools/abc-oracle/`, pinned; `npm ci` on the first run) for the notes of each case of
  the ABC corpus and of the game's pieces, and writes them beside the cases as
  `<case>.abcjs.json` (the pieces' in `tests/music/abcjs/`); `--check` writes to
  `target/abc-oracle-check` and fails on a stale, missing, or left-over file. Needs Node.js;
  run by hand when the corpus or the pin changes (`--check` also runs in CI, non-blocking). The Rust test that compares them needs no
  Node: `docs/dev/music.md` "The abcjs oracle".
- **The game's music**, `cargo xtask music [PIECE.abc...] [--midi] [--dump] [--wav] [--rate HZ] [--quality Q] [--seconds S] [--sheet] [--zoom S]...`
  (`xtask/src/music.rs`): compiles `assets/music/`'s pieces (or the named `.abc` files) with
  their performance, the `.toml` of the same stem beside them (without one: each voice on
  `sine`, a quarter at 120 where the score has no `Q:` at its start). `--dump` prints each
  event list (`dump::score`); `--midi` writes `target/music/<stem>.mid` and `.midi2`, and fails
  on a piece a format cannot hold, naming why. `--wav` renders each to
  `target/music/<stem>.wav` (two float channels) with `ascmearc_music::render`, at `--rate`
  (48 000) and `--quality` (`auto`; `low`, `medium`, `high`, or `max`, the Music quality
  setting's tiers, write `<stem>-<quality>.wav`) for `--seconds` (a piece with no loop to its end, a looped one its lead and two
  passes), on the sounds of `assets/data/sounds/` that are patches and a sine named `sine`;
  it prints the rate it was timed at, the hold, the tier, the voices, the loudness, and the peak, and
  plays nothing. `--sheet` draws the WAV's sheet beside it (`<stem>.png`: the two ears'
  waveforms, the spectrogram, the numbers, as `sfx --sheet` draws a sound's), and each `--zoom
  S` one of the 20 seconds from second S (`<stem>.<S>s.png`). `cargo xtask music --check
  [--bless]` holds the built-in pieces to what a built-in piece promises and to their golden
  hashes (`tests/music/hashes.txt`; `--bless` writes them); with `--threads N` every golden is
  rendered by a band of `N` threads (the desktop's render-ahead crew) and must hold to the bit.
  `cargo xtask music --bench-ahead [--seconds S] [--threads N] [--rate HZ] [--quality Q]`
  (`xtask/src/music_bench.rs`) times the audio thread's block with the *Vorspiel* rendered on
  it and read from a ring rendered ahead, the blocks begun on the audio clock, and counts the
  blocks that ran dry; nothing is played. With `--lead MS` (the mix file's lead without it)
  or `--qos interactive|default|background` (the render threads' class on macOS; interactive,
  as the game sets them, without it) it runs the ring alone and counts what runs dry: run it
  on a busy machine (#2468). `cargo xtask music --surround [--seconds S] [--rate HZ]
  [--quality Q] [--sheet]` (`xtask/src/music_surround.rs`) renders each built-in piece with a
  hall, as the game loads it, through the engine's mixer on a 5.1 device and on a stereo one
  for `--seconds` (60): `target/music/<stem>.5.1.wav` (six float channels in the WAVE order)
  and `<stem>.stereo.wav` (the hall folded in), with `--sheet` the rears', the front's, and the
  fold's sheets (`<stem>.rears.png`, `.front.png`, `.stereo.png`); it prints their loudness
  and how alike the rears are, and plays nothing. `docs/dev/music.md` "The export", "The timed
  score", "The check", "Rendered ahead", "The hall".
- **Fuzzing the ABC parser and the timed score**, `cargo xtask fuzz <abc | timed> [--minutes N]`
  (`xtask/src/fuzz.rs`): libFuzzer on `crates/ascmearc-score/fuzz` (seeded with the corpus) or
  `crates/ascmearc-music/fuzz` (seeded with small pieces packed) for N minutes (10); needs a nightly
  toolchain and `cargo-fuzz`, and says so when they are missing. Not in CI: `docs/dev/music.md`
  "Fuzzing".
- **Repository hygiene**, `cargo xtask hygiene` (`xtask/src/hygiene.rs`, #2274): fails on a
  merge-conflict marker in a tracked text file (a line starting `<<<<<<<` or `>>>>>>>`, and the
  `=======`/`|||||||` lines of a file that has one; a lone `=======` is a heading rule) and on a
  tracked backup file (`*.orig`, `*.rej`, `*.bak`, `*~`, macOS `sed -i -e`'s `*.rs-e`). CI runs
  it.
- **The libraries' Rust versions**, `cargo xtask msrv [--install]` (`xtask/src/msrv.rs`, #2446):
  checks each `MIT OR Apache-2.0` crate on the Rust its `rust-version` names, as a path
  dependency of a throwaway package under `target/xtask/msrv/` with the workspace's
  `Cargo.lock`, with no default features, with each feature alone (a crate with more than one:
  the workspace unifies them, so nothing else builds them apart), and with all of them. It needs
  rustup and the toolchains (`rustup toolchain install 1.88 --profile minimal`); `--install` installs a missing
  one. Not in CI: `docs/dev/releases.md` "Minimum Rust versions" says when to run it.
- **The libraries without the standard library**, `cargo xtask no-std [--install]`
  (`xtask/src/no_std.rs`, #2445): builds each `MIT OR Apache-2.0` crate with no default features
  (its `std` off), and with every feature but `std`, for `thumbv7em-none-eabihf` (`docs/dev/releases.md`
  "Without the standard library"). It needs rustup and the target (`rustup target add
  thumbv7em-none-eabihf`); `--install` adds it.
- **The app icon**, `cargo xtask icon [--out DIR]` (`xtask/src/icon.rs`, `docs/dev/icon.md`):
  draws the icon from `assets/icon.toml` into `target/icon/` (or DIR): `icon-<size>.png` for
  1024 down to 16 px, `sheet.png` (all of them on one picture, to look at), `AppIcon.icns`,
  `ascmearc.ico`, `web/` (the page's favicons and `apple-touch-icon.png`), and `linux/share/`
  (the desktop entry and the `hicolor` icons). Nothing it writes is committed. `cargo xtask
  mac-app [--version V] [--out DIR]` assembles `Ascmearc.app` (the binary, `Info.plist`,
  `AppIcon.icns`) around `target/release/ascmearc` into `target/mac-app/` (or DIR), as the
  Release workflow ships it; build the release binary first.
- **Sounds**, `cargo xtask sfx [ID...] [--from PATH] [--out DIR] [--rate HZ] [--layout
  2.0|2.1] [--muffle HZ] [--sheet] [--board] [--check] [--play] [--map]` (`xtask/src/sfx/mod.rs`; the synthesiser is
  `crates/ascmearc-synth`, the design `docs/design/audio.md`): renders the named sounds (or
  all) with the synthesiser, every slot of each, into `target/sfx/` (or DIR) as
  `<id>.<slot>.wav` (32-bit float: the rendering's own bits; one channel, or two for a stereo
  sound, with a feed for a subwoofer folded in as a device without one plays it), at 48 kHz
  unless `--rate` says, and prints each rendering's hash (of all its planes) and numbers, and
  a stereo one's balance and its feed's levels. `--layout 2.1` writes a sound with a feed as
  three channels: left, right, and the feed. `--muffle HZ` renders each muffled at HZ, as a
  sound heard out of sight plays (`mix.toml`'s `[heard.*].lowpass`, docs/dev/audio.md), under
  the same names: give it an `--out` of its own. The sounds are the `[[sound]]` entries of the toml files under `--from` (a folder,
  or one file; `assets/data/sounds` unless said; a file with no `[[sound]]` is passed over; a file
  whose sounds say a `category` is in the game's form, `ascmearc_sfx::File`, and one whose
  sounds say none in the synthesiser's own, its test sounds', played on the world's bus),
  and each is checked as the loader checks it, against `limits.toml`, and made equal by
  `mix.toml`'s loudness numbers (the `--from` folder's own pair when it has both, the game's
  otherwise): an error names the file, the sound, the layer, and the field. `--sheet` adds `<id>.0.png` for each sound's slot 0: its waveform against
  full scale, its spectrogram (0 to 20 kHz, 90 dB), and its numbers (`sfx/sheet.rs`).
  `--board` adds `sounds.html`: one self-contained page with a play button for every slot,
  the sheets, and a button that plays the set in a row (`sfx/board.rs`). `--check` writes
  nothing: every sound renders in every slot at 44.1 and 48 kHz, none is silent, and each
  rendering starts and ends at zero, is finite, and stays under its ceiling. `--play` (with at
  least one id) writes nothing and **plays** each slot of the named sounds through the engine's
  own output on the default device, at its rate, with the mix file's numbers and the game's
  default volume (`sfx/play.rs`): what a sound PR's reviewer runs to hear it. `--map` (alone)
  renders nothing and lists the event map as the game loads it: each trigger's rules, and the
  values of its main selector (an act, a strike, an effect, a trap, a status, a heard kind) no rule answers,
  so a sound PR sees what is left (`sfx/map.rs`). (The game's sounds'
  hashes are held by `crates/ascmearc-core/src/content/sound/render_tests.rs`, not here;
  docs/dev/audio.md.) The design's first two sounds, as it wrote them, are the synthesiser's
  test data: `cargo xtask sfx --from crates/ascmearc-synth/tests/sounds --sheet --board`. Nothing it writes is committed; a
  sound PR posts the sheets, the board, and the WAVs with `cargo xtask pr-assets push`.
- **Balance probes**, `cargo xtask balance [--seeds N] [--only TEXT] [--strict]`
  (`xtask/src/balance/`, `docs/dev/balance.md`): named scenarios run over seeds 1 to N (200),
  each measured as one number and flagged when outside its range in
  `xtask/src/balance/ranges.toml`; exits 0 unless `--strict`. A local report, never run by CI.
- **Frame-time benchmark**, `cargo xtask bench-frames [WxH]`: release, offscreen; the hub, again
  with the Flicker switch off (`steady`), the vast level, and fifty glowing actors with the spell glow
  on and off (`glow`, `g-off`), `xtask/src/bench_glow.rs`, and the forest in heavy rain (`rain`: the particle layer at its densest, #2268), and a big grass fire in the courtyard with its burn mask and with `motion` off (`fire`, `f-off`: their difference is about the mask's cost, #2463), and the title scene behind the main menu (`title`, `--screen main`: some 15,000 painted dabs and their sky, #3295); method and results in `docs/perf.md`.
  It sets `ASCMEARC_DRAW_EVERY_FRAME=1` (dev only): a capture's run then draws every frame,
  where it otherwise draws only the one it saves.
- **Turn-time benchmark**, `cargo xtask bench-turns [ROW...]`: re-runs itself in release (rows
  named by label run alone, `bench-turns l-1 long`). Budgets: hub
  5 ms, vast 16 ms, generated depths level 5 ms, sunlit courtyard at dawn 5 ms, overworld 5 ms,
  generated forest area at dawn 5 ms, courtyard and forest area at full-moon midnight 5 ms, arena
  5 ms, a generated 120×60 cave floor at full population (a fixture branch of danger 8 with a
  teeming den, `delf`), and the same floor of
  animated panoplies at danger 40 (`panop`) 16 ms per turn, and that floor with a high-level
  ranger and their companion beside them (`d-pet`, 16 ms), and the deepest floor of a 40-floor
  cave branch, fresh (`l-1`) and after visiting the other 39 (`long`: a long run, #1507), 16 ms
  (their rests shown, not judged), the surface (`walk`, the `walk` scenario: its squares made as
  the anchor moves, one an action, their terrain made ahead on a worker, #3209), 16 ms, and the
  same walk after the run has made 2,000 squares elsewhere (`walk-long`: jumps of up to two
  squares there and back, untimed, the actor map holding their creatures; the walk then starts
  where `walk`'s does, at its time of day a day on), 16 ms, and its average turn within 10 % of
  `walk`'s when both run (its rest is shown beside `walk`'s, not judged, as `long`'s is); an arrival on the surface (`arrive`: `>` from the map onto the walk, its 9 focus squares made
  at once: from the `walk` scenario's start, `<` and five map steps east, untimed, then the
  whole `>` action timed on a clone of that run, five after one untimed), 150 ms; a dusk-to-dawn rest 500 ms (on `delf`
  too: far creatures take coarse turns while the player rests, `docs/dev/creatures.md`), also
  beside the arena's fight going on unseen until one side is dead (a walk that gets the player
  killed starts over, untimed; a level it gains has its choices made, untimed, `levelup:auto`), and rested on to dawn when rain wakes the player;
  and a November night on Cēaptūn's market square, snow on the ground (`town`, the `ceaptun`
  scenario: its townsfolk are heard nearly every other turn, and a turn heard is perceived,
  #3601), 2,500 ms.
- **Light stress benchmark**, `cargo test --release -p ascmearc-core turn_cost -- --ignored
  --nocapture`: 400×300, 825 lights; again outdoors at 06:15.
- **Synth finish timing**, `cargo test --release -p ascmearc-core finish_step -- --ignored
  --nocapture`: each built-in sound's finish in steps (the loudness, the scale, the trim) at 8
  to 768 kHz; prints each sound's longest step and whole finish, and fails on a step of 1 ms or
  more (docs/design/audio.md §2.3).

## The game: `ascmearc`

`cargo dev --help` lists the flags and the values clap accepts.

**With the test world**: a plain build (`cargo run -p ascmearc-app`, the game's package) is the release build, without
the test world (the `showcase` feature, off by default; docs/dev/campaign.md "The test world in
release builds"). The aliases in `.cargo/config.toml` turn it on: `cargo dev ARGS` is `cargo run
-p ascmearc-app --features showcase -- ARGS`, and `cargo dev-cli ARGS` the same for `ascmearc-cli`.
Every example here uses them; the tests and the xtask commands turn the feature on themselves.

**A window or none**: `--capture` and `--clip` run the game with no window (paced by no display: as fast
as the frames are made and the GPU takes them, never more than one ahead of it); anything else opens one, so scripts and agents give it one of them
always, and xtask refuses to run it without (`docs/dev/client.md` "The crates").

### Scenarios: `--scenario NAME`

Default `showcase`; without the test world (a plain build), the first campaign's start. The
names are the scenario files of `assets/campaigns/<id>/scenarios/`.

The Ascmearc (`assets/campaigns/ascmearc/`):

- `ascmearc`: on Beorggeat, the pass into the Ascmearc, the first campaign.
- `ceaptun`: on the market square of its town, Cēaptūn, with 60 gold.
- `holtwic`: on the lane into Holtwīc, the village at the north road's end, with its wise-woman.
- `aelfham`: on the first floor of Ælfhām, the hidden fey hall under the mound near it.
- `drytorr`: on the track into Drȳtorr's clearing at 10:00, Master Ordgar's tower before you
  (its `<` climbs the tower's trap floors to the wizard's top floor).
- `wedertorr`: on the track up to Wedertorr on the downs at 10:00, Mistress Ælfswīð's tower
  before you; the scenario's own character has a long sword, a small shield, mail, and a lantern
  ready (unlit: `use_tool` lights it).
- `steorratorr`: on the track up to Steorratorr on the plain by the grey sea at 10:00, Master
  Sigeric's tower before you; the scenario's own character has a long sword, a small shield,
  mail, and a lantern ready (unlit: `use_tool` lights it).
- `lytelscraef`: on the first floor of Lytelscræf, the little cave of vermin and kobolds where a
  new character comes down first.
- `cealdhlaw`: on the first floor of Cealdhlāw, the Ascmearc's first dungeon.
- `deopgang`: on the first floor of Dēopgang, the deep way down from the south-west corner.
- `gimmwic`: in Gimmwīc, the deep gnomes' town at its bottom.
- `fennmynster`: on the first floor of Fennmynster, the drowned minster's cellars.
- `fyrdelf`: on the first floor of Fyrdelf, its deepest.
- `grundleas`: on the first floor of Grundlēas, the endless branch that forgets each floor left.
- `rat_king`: on its tenth floor, kept by its first layer boss, Gnægan the Rat King, whose death
  opens the way down (a level-1 warrior: give levels with `xp:` and `levelup:auto`).
- `seal_puzzle`: on its fifth floor, the seal puzzle (#2692): walls nothing breaks, no teleport,
  and two or three seal gates on the way down, each opened by a stone behind it (`gen --level
  grundleas:5 --campaign ascmearc` prints where).
- `utgang`: on the top floor of Ūtgang, the way up from Fyrdelf's bottom (its `<` climbs out and
  reveals its hidden way in).
- `drake`: in a lava hall eleven cells from the fire drake, a dragon (a level-1 warrior: give
  levels with `xp:` and `levelup:auto`).

The test world (`assets/campaigns/showcase/`, the `showcase` feature):

- `showcase`: the hub.
- `depths`: in the generated dungeon.
- `far_seal`: in the Frost Grotto, two cells west of a seal-stone of the crown, a mark of the run
  (#2693); its gate shuts the Crown cell on the Depths' sixth floor (`gen --level depths:6` prints
  where). `move:E move:E` strikes the stone, and `travel:depths:6` finds the gate open.
- `courtyard`: in the sunlit courtyard at 08:30 (just after a Darkening sunrise).
- `winter`: the courtyard on a Frostmere dawn, about −11 °C: the breath in the cold
  (`data/particles/breath.toml`) of the player and of the gardener and bard when near.
- `world`: on the overworld beside the Hall.
- `forest`: in the glade of a generated forest area of the overworld at 08:30.
- `arena`: in the dark corner of the arena where kobolds and giant rats fight.
- `quarry`: in the quarry beside a pick-axe (its pit holds a pool of deep water to swim in, with
  `--character lizardfolk,warrior`).
- `traps`: in the trap hall.
- `tower_climb`: in the meadow before the test tower's door: its ground floor, two generated trap
  floors above (`kind = "tower"`, `docs/dev/mapgen.md` "Towers"), and its top.
- `castle`: in the gatehouse of the test castle: four generated floors of one curtain, its
  towers, and its gatehouse (`kind = "castle"`, `docs/dev/mapgen.md` "The castle"; `gen --level
  castle:1` prints each room's role and depth).
- `summoners`: in the summoning hall's south hall (three summoners behind doors).
- `thieves`: in the thieves' hall (a pixie, a nymph, and an imp that rob you as they fight,
  behind doors; a blink dog past statues).
- `tower`: on the stair up in the ground-floor hall of the clearing's two-storey test tower at
  10:00 (`ascend` climbs; from the tower top the windows show the clearing below:
  docs/dev/towers.md).
- `quarrel`: in the quarrel hall beside the scholar who gives the test quarrel (a warrior); its
  west and east stairs climb to the two rivals who offer their sides (docs/dev/towers.md "The
  quarrel").
- `chests`: in the chest hall (every kind of chest, a mimic, and both treasure rooms).
- `hellegeat`: on the first floor of Pit 1 of Hellegeat, the fiends' branch a `portal` miscast
  opens (its record made at the start: its `<` climbs out to the hub).
- `shrine`: before three altars, the Mynster's (hallowed), an old one, and the Weaver's
  (unhallowed), to pray at; south, three of the Mynster, the Hearth, and the Howl, between a good
  and an evil shrine.
- `mausoleum`: in a stone house of twelve plinths and four grave plots (its own burial chain):
  the departed of `--departed` stand on the plinths, the dead of `--fallen` lie in the plots
  (docs/dev/graves.md).
- `forge`: beside a forge's anvil with arms and armour to temper.
- `spring`: below a cave room with a healing spring to drink at.
- `glow`: in a hall of peaceful kobolds already buffed and hexed, knowing every buff and hex
  spell with 300 mana, for the spell glow.
- `vast`: the 420×300 cavern level (scrolling camera, river, rooms, peaceful patrols, many
  lights), for captures and perf checks (`cargo xtask gen-vast` makes it).
- `walk`: the Wildlands as one seamless world, `world:0` (`docs/dev/overworld.md` "The surface,
  loaded around the anchor"): on the road beside the Hall, the squares around the player made
  as they walk: the land, the lakes as deep water, the rivers as a band through land, the bridge
  as the river with the road over it, the mountains as rock.

### The run and the character

- `--seed S`: default the scenario's seed; a number, or a word hashed with FNV-1a, e.g. `--seed
  ascmearc`.
- `--character RACE,CLASS` (e.g. `dwarf,warrior`;
  default: the scenario's character): like `--seed` it shapes the run other flags start
  (`--scenario`, `--new`, `--record`, `--capture`, and `cargo dev-cli dump` and `replay --create`)
  and alone does not skip the menu; a class closed to the race, `drow,paladin`, is
  refused, while a class hidden from New run (none is now) is taken;
  `assets/data/classes/README.toml`. The character's faith is always their people's
  (`docs/dev/faith.md`), and a class it fails is refused (`goblin,priest`).
- `--name NAME`: the character's name, up to 20 characters; default: the scenario's for its own
  character, else one of the race's names picked from the seed; like `--character`. A run
  started with `--character` or `--name` (or from New run) has a chosen character and starts with
  its starting kit; `--scenario` alone starts with the scenario's pack
  (docs/dev/character-creation.md).
- `--talents IDS` (the creation talents, `hardy,weapon_focus:long_blades`): like `--character`,
  and of the scenario's own character without one; a chosen character takes these, else its
  Random picks (docs/dev/progression.md "Creation picks").
- `--new`: start a fresh run (a new character, with a save of its own) instead of resuming the
  character played last.
- Without `--scenario`, `--new`, `--replay`, `--record`, or `--capture` the game opens on the
  main menu.

### Content, window, and captures

- `--content-dir assets`: read content from disk instead of the copy built into the binary
  (`ascmearc-cli` takes it too).
- `--mod DIR` (repeatable, in order, the last one winning; desktop): lay the mod in DIR over the
  content, in place of the mods turned on in the Mods screen, e.g. `--mod mods/pride_month`; a
  mod that does not load stops the game with the loader's error, naming the mod
  (`ascmearc-cli` takes it too; docs/dev/mods.md).
- `--window WxH` (physical pixels), `--scale F` (display scale; `1` for reproducible captures).
- `--capture out.png`: render **offscreen** (no window), save a screenshot, exit.
  `--capture-after-frames N` (default 10), `--freeze-time SECONDS` pins animation time (glyph
  animations show that moment; slides and camera moves complete instantly).
- `--clip DIR` (dev; not with `--capture` or `--freeze-time`): record a clip **offscreen** (no
  window). Visual time is not frozen but stepped: frame `n` is at exactly `n / --clip-fps`
  seconds, whatever time really passed, and every frame is drawn (what the renderer carries from
  frame to frame, the eyes' adaptation to a flash, steps with it). The frames from `--clip-from
  S` (default 0) up to `--clip-to S` (default 2; at least one frame) are saved as
  `DIR/frame-0000.png`, `frame-0001.png`, ..., `(to − from) × fps` of them, and the game exits
  after the last. `--clip-fps N` (1 to 240, default 30). The same frames every run; it works with
  `--scenario`, `--replay` (the replay is applied before frame 0, so its last turn's effects start
  at 0 s), and the other dev flags (`client/capture.rs`). `cargo xtask clip` makes a GIF of it.
- `--reduced-effects`: force reduced effects on (no glyph animation, light flicker, slides,
  camera easing, particles, bloom/glow, heat haze, fades, screen shake, or falling rain; a spell
  effect is a still flash); always wins over the settings
  (`Settings::effective_effects(force)`). With `--freeze-time`, particle bursts from the last
  turn's events (a `--replay`'s last step) show a fixed moment of their life; fades complete
  instantly.
- `--no-audio`: a launch without sound, whatever the settings say (the window's and the
  terminal's): the client gives the host no maker and no stream makers, so no audio device is
  opened, no sound set rendered, and no set-up thread started (`crates/ascmearc/src/audio/`;
  docs/dev/audio.md "In the game"). A capture, a clip, and the headless host have no sound
  either way.
- `--lighting basic|dynamic`: light the map this way for this launch, as if chosen in the
  settings (`settings::load_for`; written to the file only if a setting is then changed);
  reduced effects draws basic light whatever it says (`docs/dev/rendering.md` "Dynamic light").
- `--config-dir DIR` keeps `settings.toml` in DIR; captures and replays otherwise use default
  settings and never write the file.
- `--lang CODE`: show the game in the language `CODE` (a folder under `assets/lang/` with a
  `lang.toml`; `en`, the default) for this launch, as if chosen in the settings
  (`settings::load_for`; written to the file only if a setting is then changed); a code the
  content lacks stops the game. A capture is English without it (`docs/dev/localization.md`
  "The language setting").

### Screens: `--screen NAME` (dev)

Opens a screen at startup, even with `--capture` (e.g. `--scale 1 --screen new-run --capture
target/menu.png`). The names are `ui/screens.rs::ScreenName`'s; those that open by themselves
(`death`, `level-up`), the dialog under the forging wizard, and a profession or recipe by id are
no `--screen`.

On the main menu:

- `main`, `new-run` (a release build, which skips New run, shows the race), `characters` (the
  saved characters; a capture reads them, never writes, from `--save-dir`, e.g.
  `tests/golden/saved-characters`, whose summaries say `@VERSION@` (#1649: the screen snapshots
  write it as this version), so read straight from there they all list as another version's;
  docs/dev/saves.md), `graveyard` (the fallen, most experienced first; a
  capture reads `graveyard.toml` from `--config-dir`), `credits` (the license and the
  third-party notices), and `mods` (the Mods screen; a capture
  lists the mods in `--config-dir`'s `mods/`, none without it: `--config-dir .` shows the
  repository's).
- Character creation over New run and the steps before them, each on its preselection (the
  first scenario's character, the Ascmearc's, an empty name): `race`, `sign` (the birth sign's
  reveal), `class`, `chargen-talents` (the creation picks), `name`, and
  `summary`.

Over a run (e.g. after a `--replay` that walks onto a pile):

- `pause`, `help`, `inventory`, `equipment`, `character`, `skills` (the Skills screen: the
  skills, weapon skills, and fighting styles held), `weapon-skills` (the same screen opened at its
  Weapons section, as `W` opens it), `magic` (the Magic page, page 5), `quests`, `talents` (the
  Talents page), `story` (the background story as it opens when a run begins; over a
  `--character` run or a `--replay` with `kit`; page 8 is reached with `--keys 8` from another
  page), `messages` (the
  message history).
- `describe` (what one carried stack is: the first, over the inventory).
- `equip-item` (the choice for the first slot, Head) over the equipment screen.
- `pick-up` (the pile on the player's cell), `drop` (the inventory in its drop mode, as `d` opens
  it), `throw` (what to throw, as `t` asks with no throwing weapon readied), `eat`, `read` (the scrolls and grimoires
  carried), `identify` (for the first stack's scroll), `decipher` (the scrolls of a type not yet
  identified, as the Decipher ability asks).
- `temper` (the metal arms and armour carried that can be made finer, as the Temper ability
  asks), `whittle` (the wooden weapons carried, as the Whittle ability asks), `salvage` (what can
  be taken apart, as the Salvage ability asks), `make-do` (the damaged things carried, as Make do
  and mend asks), `cut` (the loose gems, as Jewelcraft's Cut asks), `give` (what fits a neck, as
  the Give ability asks).
- `scribe` (the Scribe ability's spell list), `rig`
  (Rig a trap's rig list), `stances` (the stance menu, `=`), `profession` (the first profession's recipes, Metalcraft's, as its row
  of the abilities menu opens them), `craft-pick` (the forging wizard of the first recipe with a
  choice, the dagger; its steps are reached from `profession` with `--keys`), and `abilities`
  (the abilities menu).
- `dialogue` over a run whose last action was talk with topics (a `--replay` ending in `chat:SE`
  or `ask:SE:rooms` next to the hub's hermit).

Over the main menu, or over the pause menu when `--scenario`, `--new`, `--replay`, or `--record`
names a run (`--capture` alone does not): `settings` (its list of pages: open one with `--keys 3`,
its number), `files` (where the settings, saves, and
logs are, over Settings), `controls`, and `dialog` (the quit dialog).

### Dev flags for captures and replays

- `--fire` (dev): start the run aiming the readied missile weapon, as the Fire command (unbound
  by default; `t` covers it) would (captures of the targeting line; golden entries pass it with
  `args = ["--fire"]`).
- `--look X,Y` (dev): start in look mode with the cursor on level cell (X, Y) (captures of what
  look mode says, e.g. a shop's price).
- `--morph AB` (dev): show glyph A morphing into glyph B beside the player, three cells tall,
  over and over (`ui/morph_demo.rs`: a round is 1.2 s, the morph 0.4 s of it along a short
  arc): the free glyphs' morph mode (`docs/dev/client.md`, "Morphing"), which no effect uses
  yet. `--capture` (frozen time) shows the middle of the morph; `cargo xtask clip --scenario
  showcase --to 2.4 --size 960x540 --scale 2 --crop 170,265,210,190 --width 420 -- --morph "r%"` records it.
- `--keys "KEYS"` (dev): press keys at startup, after any `--replay`, as if typed (single
  characters, or `Enter`, `Esc`, `Tab`, `Up`, `Down`, `Left`, `Right`), so captures show what
  they open: `--keys Left` at a shop's door owing (the pay dialog), `--keys "d b Enter"` (a sell
  offer). They are routed in the first frame (frame 0), before anything is drawn;
  `--keys-after-frames N` holds them until frame N, so the frames before draw the turn before
  them. An effect that needs the frame before its turn (a death's morph needs the creature drawn
  the turn before) shows only then; under `--clip` the keys act N / `--clip-fps` seconds in:
  `cargo xtask clip --scenario arena --actions "wait*6" --to 1 -- --keys "Esc s"
  --keys-after-frames 1`. `--keys-every-frames N` presses them one at a time instead, one every
  N frames from that frame, so a clip shows turn after turn (`-- --keys "s s s s"
  --keys-after-frames 10 --keys-every-frames 15`: a wait every half second at 30 fps).
- `--replay FILE`: apply a replay at startup (its scenario, seed, character, and name win; a hash
  divergence is logged as a warning), so `--capture` can screenshot any state.
- `--record FILE`: write every applied action (with state hashes) to a replay, rewritten after
  each action (replayed steps included).
- `--dev`: enables the dev keys in release builds (always on in debug: F2 reveal map (ground
  truth), F3 next vision profile, F4 light-value overlay, F5/F9 snapshots, F6 skip an hour
  (recorded as `skip:1h`), F7 next weather (recorded as `weather:KIND`), F8 identify everything
  carried (recorded as `identify`); fixed keys, not rebindable, and not listed by `?`), and New run's seed field (without it New
  run draws a random seed and never mentions it, #256).

### Data, keys, and saves

- `--portable [DIR]`: keep everything in `ascmearc-data` next to the game (or DIR); a
  `ascmearc-data` folder there does it without the flag. `--paths` prints the locations and why,
  then exits. `--move-data native|portable [DIR]` (`--dry-run` to preview) moves files between
  portable and the platform folders.
- `--reset-keys` puts every key back to its default (saved at once), then starts as usual.
  `--export-keys FILE` writes the keymap (every command's keys by context, the format of
  Controls' Export keys, `ascmearc-keys.toml`) to FILE; `--import-keys FILE` reads one into the
  settings (the commands it lists only) and says what changed; both then exit.
- `--install-desktop-entry` (Linux; `docs/dev/icon.md`, "Where it is shown") writes a desktop
  entry for the game that ran it (`applications/ascmearc.desktop`) and the app icon
  (`icons/hicolor/<size>x<size>/apps/ascmearc.png`, 16 to 512 px) into `$XDG_DATA_HOME`
  (default `~/.local/share`), refreshes the desktop's caches if their tools are there, says
  where it wrote, and exits; `--uninstall-desktop-entry` removes those files. On other systems
  both say there is nothing to do. The lines are UI text (`ui/desktop_entry.toml`), in the
  language of the settings or `--lang`.
- `--save-dir DIR` keeps saves in DIR instead of the platform data dir (`DIR/saves/<id>.sav`, one
  per character; with `--capture` or `--replay` only read).

## The terminal client: `ascmearc-tui`

The game in a terminal (`docs/dev/client.md` "The terminal host"): `cargo dev-tui ARGS` is
`cargo run -p ascmearc-tui --features showcase -- ARGS`, a plain `cargo run -p ascmearc-tui` the
release build. It takes the game's flags (the same `Args`: `--scenario`, `--lang`,
`--portable`, `--save-dir`, ...) and the same saves and settings; the capture and window flags
mean nothing to it. Its own flag, `--ascii`, draws only ASCII characters (each of the game's
others as the nearest ASCII one, `host/chars.rs`), for a terminal or font that lacks them. It
needs a terminal with 24-bit colour. It sounds as the window does on the machine it runs on,
never over SSH; `--no-audio` opens no device. Quit from the menu, or close the terminal: SIGTERM and
SIGHUP save the run as the window's close button does (exit code 128 + the signal).

It opens no window, so an agent may run it, in a pseudo-terminal (Python's `pty` with the
window size set by `TIOCSWINSZ`, answering the terminal's `ESC[c` and `ESC[6n` queries), with
`--portable DIR` so that it writes nothing of the owner's.

## The headless dev loop: `ascmearc-cli`

No window, no engine; `--content-dir` and `--mod DIR` work here too (`cargo dev-cli dump --mod
mods/pride_month ...`; `replay --create` records the mods, and `replay --verify` and `dump
--replay` refuse a replay whose mods are not the ones given).

| Task | Command |
|---|---|
| ASCII dump after actions | `cargo dev-cli dump --scenario showcase --actions "move:N move:N" --layers view,fov,memory` |
| Dump a replay's end state | `... dump --replay runs/x.json [--actions "wait"] --format ascii\|json [--state]` |
| Create a replay | `... replay --create --scenario showcase --actions "move:N wait" -o runs/x.json` |
| Verify a replay | `... replay --verify runs/x.json` (exit 1 and first diverging step on mismatch) |
| Print a save as JSON | `... save saves/brakka-1.sav > brakka-1.json` (a save of this version: its header's fields and its `state`; the content is not checked) |
| Preview a generated level | `... gen --level depths:3 --seed ascmearc` |
| A local area with ports of your own | `... gen --level local:25,20 --edge "E:way@17,W:road@30"` |
| Dump the whole content | `... content > content.txt` |
| One line per generated level | `... sweep [--seeds 3] [--branches depths,fyrdelf] [--endless-depth 6] [--areas 0] [--talents treasure_hunter]` |
| How long generation takes | `... sweep --time [--seeds 3] [--areas 300] [--area-size 120x120]` (build with `--release` for the targets' numbers) |
| What a loot source finds | `... loot --level 12 [--source chest] [--rolls 1000] [--seed 1] [--talents treasure_hunter]` |

- `dump` and `replay --create` take `--character dwarf,warrior` (starts as that
  character), `--name Brakka` (names them), `--talents sworn_foe:goblin,healthy,lean` (picks their creation
  talents; a dwarf names their free Sworn foe among them), and `--fallen Brakka:dwarf:stone,Tamsin:elf:bard` (gives the run the graveyard's
  dead, the most recent first, `NAME:RACE[:CLASS][:stone]`, `:stone` the petrified: statues are
  named from the petrified, the rest laid in Līctūn's graves and crypts; out of the state hash;
  docs/dev/saves.md "The graveyard", docs/dev/graves.md), and `--departed
  Osk:halfling:rogue:the_cart_road` (those who left by an ending, the most recent first,
  `NAME:RACE:CLASS:ENDING[:SCORE]`: those whose row is a loss stand on burial grounds' plinths,
  those whose row is a victory on Cēaptūn's pedestals by their score, none below every score
  (`Ealdred:human:warrior:over_beorggeat:4200`, `--scenario ceaptun`), with the row's `record`
  in English; out of the state hash).
- `dump --lang CODE` says the logged words (the `messages` layer, the `quests` layer, and the
  JSON's `messages`, `quests`, and `parting`'s `who`) in that language, English for what it
  lacks; English by default, so the snapshots are English. A code the content lacks is an error.
- `gen` prints ground truth: `*` = light placed on floor, `&` = locked door, `S` = secret door;
  `^` = a trap, hidden ones too; a layer boss's lair and a hidden way's far end print a `hidden stairs` line; `⊟` = a
  chest, locked or trapped or not; `V` = an ore vein, hidden in the rock too; a special room's
  floor by its effect's letter. A `rooms` floor prints its room graph (`room graph:`, then each
  room's role, first cell, size, and region on a floor with seals, and each link's rooms, cell,
  and opening), and a floor with seals one `seal N:` line per gate in the order they open: its
  mark, its cell with the side it opens from, and its stone (`--level grundleas:5 --campaign
  ascmearc`). It previews local areas of a campaign's overworld too, `--level
  local:49,23`, `--campaign showcase` the default, with a `port SIDE KIND at OFFSET, WIDTH wide` line
  per port (`mapgen/local/ports.rs`: where a road, a lane, a way, or a stream crosses that side, the offset
  of its first cell from the side's west or north end, and how many cells it takes). `--edge "E:way@17,W:road@30"` replaces the routers'
  ports on the sides it names (comma-separated `SIDE:KIND@OFFSET`; a side N, E, S, or W, a kind
  `road`, `lane`, `way`, or `stream`, a stream with its width after, `N:stream@40x2`, one to three cells,
  one if not given; the other sides keep theirs), to see how a square joins ports it is given.
  Squares side by side, as one map: `ASCMEARC_AROUND=25,20 cargo test -p ascmearc-core --lib
  print_areas -- --ignored --nocapture` prints the 3×3 block of squares around a cell
  (docs/dev/overworld.md "Tune by eye").
- **Probes** (#2274): `content`, `sweep`, and `loot` print stable text (ground truth, dev
  only) to diff between `main` and a branch instead of writing a throwaway test; the same
  content and arguments always print the same bytes. `content` prints the loaded content's
  `Debug` (with `--mod` and `--content-dir`), for a refactor that must change nothing. `sweep`
  generates every branch's floors (an endless branch's first `--endless-depth`, a branch of
  Pits its first Pit's) for seeds 1 to `--seeds` and prints one line each: size, creatures,
  stacks on the floor (magic, rare, unique), chests and what they hold, traps, lights, secret
  doors, special rooms, and an FNV-1a hash of the whole level's `Debug`, which moves with
  anything on it; `--areas N` adds N local areas of each campaign's overworld, spread evenly
  over its explorable cells in row order; `--area-size WxH` makes those areas that size instead
  of the game's 120 × 120 (the continuous world's square, docs/design/continuous-world.md §3.1;
  `80x40`, the size areas had before the walk); `--talents` gives the finder whose loot the levels roll. `sweep --time` prints, instead of the lines, a Markdown table of how long the same
  generations took, one row per generator kind (`local area` for an overworld's square) and
  size: how many levels were made, the median and the worst time of the whole generation
  (every attempt, the loot, the population), and the attempts used, mean and most (16 is every
  attempt, 2 a local area's; a row says how many failed, and the levels that could not be made are listed below
  it). Its first line says whether it is a release build. Times vary from run to run and
  machine to machine: compare a branch with `main` on one machine, a release build each; the
  targets and the weekly report are in docs/dev/mapgen.md ("Generation time"). `loot` rolls one
  source of `data/loot_sources.toml` (`chest`: a whole chest, its items and purse, as
  `chest::roll_contents` fills it; any other: one find, `loot::finds`, without a creature's
  drop chance) `--rolls` times at item level `--level`, each roll on its own stream and with
  no unique found yet, and counts the bases (stacks and items), rarities, the item levels the
  magic and rare finds were made at (a row that says `explode` makes some higher, #2784),
  affixes by tier, and uniques; `--talents` are the finder's. The code is `ascmearc_core::probe`
  (`crates/ascmearc-core/src/probe.rs`).

## Replay files

JSON `{game_version, scenario, seed, character, name, kit, mods, campaigns, content,
steps:[{action, steps, hash}]}`:

- `character` = `{race, class, talents}`, `talents` the creation picks (left out while
  none), left out for a run without one; a replay without it starts as the scenario's, so old
  replays load.
- `name` the character's name; a replay without it gives the run's default name.
- `kit` true when the run started with the character's starting kit, left out otherwise.
- `mods` the mods laid over the content, in order, `[{id, version}]` (#1731), left out without
  any; a replay plays only on content with the same mods (`Replay::check_mods`).
- `campaigns` the campaigns the recording build's content held (`showcase` among them in a
  developer build), and `content` its content fingerprint for the run's campaign
  (`Content::fingerprint_for`, 16 hex digits): with `game_version`, the build. Played in another
  build, a replay is warned about, naming both builds, and plays only up to its first diverging
  step (`Replay::build_note`); in the same build it plays on past one. Every step has its hash, so
  a replay without them is refused as it is read.
- `steps` only on a run a key stopped (#3603): the steps it took, the first included; the step
  is played as `World::apply_halted` (`Step::apply`), and a run taken to its end has none. The
  action text has no form for it: a halted run is recorded only by the game (`--record`).
- `hash` is the FNV-1a 64 state hash (`World::state_hash`, of the canonical postcard encoding of
  `WorldState`, a save's format: docs/dev/saves.md "The format") after the step, as 16 hex digits. Verification reports the first diverging step.

## Dump layers

`--layers` takes a comma-separated list. The layers built from the perception snapshot show
only what the player knows; `truth`, `actors`, `progress`, `rooms`, and `ice` show ground truth
and are **dev-only**.

The map layers (those below, and the maps of `truth`, `rooms`, and `ice`), `ground`, and
`truth`'s `leavings` lines cover the level in focus (`LevelState::focus`): all of a dense level,
as every level of a run is today. On a chunked level (docs/dev/overworld.md "Chunks") focus is
the 3 × 3 chunks around its anchor (`LevelState::anchor`), and each map is that **window**, headed by a `window (X0,
Y0) to (X1, Y1)` line (its corners, inclusive) and printed from its left edge, so a dump of the
world-sized level stays 360 rows of at most 360 cells.

### Map layers

- `view`: what the player sees, and what they sense through stone (the Fyrwit's Sense power,
  `perception/sensed.rs`): `*` an object or a magic item worn, a chest by its glyph.
- `fov`: `*` visible.
- `memory`: seen terrain, remembered objects (the top object of each known pile), and known
  traps over them.
- `light`: perceived brightness of visible cells as a digit, `0` dark to `9` fully lit or
  brighter.
- `sound`: heard sounds on the cells the player's hearing checks placed them, over the view: `f` footsteps, `o`/`c` a door
  opening/closing, `x` fighting, `b` a bowstring, `m` chanting, `k` banging (a door kicked), `d`
  digging, `v` a voice, `h` a howl, `r` a roar (a dragon's breath), a creature's cries `z`
  buzzing, `g` giggling, `s` a hiss, `l` a rattle, `y` a scream, `w` a wail, `j` a crash of
  glass (a flask breaking), `q` a heartbeat, `a` an alarm bell, `e` an explosion, `t` a
  thunderclap, `n` a clang (a ringing helm, the Kettle Hat's), upper case when loud.
- `blood`: blood the player sees or remembers as a digit over the view, `1` a few drops to `9`
  soaked.
- `scorch`: fire's char, the same way, `1` a little soot to `9` charred through.
- `below`: on a floor above the ground (docs/dev/towers.md), the storey digit on every air cell
  whose ground below is seen now, `.` elsewhere (`view` and `memory` print the ground's glyph in
  such a cell; JSON has `below: { level, storey }`, null on the ground).

### The player's own (from perception)

- `inventory`: what the player carries, grouped by item class under `Class:` header lines as the
  screens group it (`Melee weapons:`), each stack by its position as action text names it with
  its numbers as the lists show them, `a long sword (+0 hit, 1d8)`, a wand whose type is known with its rung, `(rung 2)`, a flask whose type is known
  with its throw's range, `(throw 6)`, a base item the affixes it truly holds against its
  capacity, `(holds 1/2)` (docs/dev/enchanting.md), and weighs, worn and wielded things marked,
  `b - a leather jerkin (being worn) (3.5 kg)`, and in a shop what is unpaid, `c - a dagger
  (unpaid, 45 gold) (450 g)`; then what they carry, their burden and its thresholds, and what
  they weigh, `carried 4.2 kg (unburdened: burdened over 15 kg, strained over 30 kg, overloaded
  over 45 kg), total weight 74.2 kg`.
- `equipment`: the player's slots by letter, `c Body: a leather jerkin (b)`, `-` when empty,
  `- (horns)` when a talent bars the slot (a profane gift; docs/dev/equipment.md).
- `stats`: the player's name, race, and class (`Name Brakka`, `Race Dwarf`, `Class
  Bard`), age, birth date, and sign with a lucky day's title (`Age 27`, `Born 3
  Seedtide 1417`, `Sign Wood Salamander, the Racer`), then their own scores as the rules read
  them (`Strength 12`), then their alignment band, `Alignment Kind` (never the score), then the
  faith they profess, `Faith the Mynster`, then where they stand with its god, `Standing heard`
  (never the score; `docs/dev/piety.md`), then their combat stance when it is not neutral, `Stance Frenzy`, then each guild they belong to with
  their rank, `Guild Weyfarers' Gilde, Tin`, then `Effects Bleeding, Diseased` when they suffer
  any, then `Diseases filth fever`, the diseases they know they have, then what they resist in words,
  `Resistant to cold`, `Vulnerable to fire`, `Immune to poison`.
- `skills`: the player's trained skills in skill order, `Stealth 17`.
- `weapon_skills`: the player's weapon skills and fighting styles they hold, in file order, with
  their value and their marks as a share of the most, 255, `Long blades 20 (40%)`, the caster
  styles among them, `Sniper 20 (10%)` (JSON `caster_styles` has those alone), those in use
  marked `Duelist 10 (0%), in use`.
- `attacks`: the player's ready attacks as the character screen shows them: `Main hand long
  sword: +4 to hit, 1d9+2 slashing`, `Off hand dagger: ...`, `Missile short bow: +3 to hit, 1d6
  piercing, range 10`; unidentified magic left out.
- `talents`: the player's talents in the order taken, `Hardy`, `Skill focus (stealth)`, `Weapon
  focus (long blades)`, a birth sign's gifts first, `Brisk (sign)`, `Slight (sign,
  flaw)`, those their class gives marked `Haggler (class)`, a profane gift `Oak-hearted
  (profane)`, a profane bane `Withered (profane, bane)`; never what a value gives.
- `spells`: the spells the player knows with difficulty, value, marks, and cost and what each does now,
  its roll and reach as they would cast it, `Fireball (difficulty 19, value 10, marks 0, 26 mana): 4d6 fire,
  burns one in four, range 11, radius 2`.
- `recipes`: every profession's recipes as its screen lists them for the player, a
  `Metalcraft:` line, then `  Temper: a metal weapon or armour, an anvil, about 10 minutes (no
  anvil beside you)`.
- `abilities`: the player's abilities in the abilities menu's order, each with its source and
  what it asks for or why it cannot be used now: `Shield bash (weapon skill): a direction`,
  `Open lock (skill): not usable yet`.
- `traps`: the traps the player knows, one a line, `(12, 5) fireball trap`, `(remembered)` when
  out of sight; `no known traps`.
- `ground`: the features the player sees or remembers (terrain drawn over its ground,
  `docs/dev/rendering.md` "Features and their ground"), one a line with the ground each stands
  on as they know it, by terrain id: `(26, 28) altar on plank_floor`, `(remembered)` when out
  of sight; `no known features`.
- `fire`: the burning cells the player sees (docs/dev/fire.md "What the player sees"), one a line
  by position with the terrain each was by id, how long ago it caught, and how long it burns on
  by that terrain's `burn`: `(12, 5) tall_grass caught 6 s ago, out in 12 s`; then the cells in
  sight waiting beside it to catch, and when they will if fire stays beside them (#2603):
  `(13, 5) grass catches in 60 s`; never a fire out of sight or remembered; `no fire in sight`.
- `locations`: the overworld locations the player knows, one a line, `(45, 23) The Hall`, a
  hidden one only once revealed; `no known locations`, also on any other level.
- `quests`: the quest log, the campaign's errand first (`Why you came (errand): …`, no giver;
  `docs/dev/quests.md` "The errand"), then the active quests: name, stage, giver, objective, and
  status, `Rats in the arena (active, from the old hermit): Kill 3 giant rats in the Arena. 0 / 3
  killed.`; a quarrel's wizards met and where each stands after it, `[Mistress Stormwell allied,
  Master Bookhold hostile, Master Brasswright turned]`.
- `messages`: the last ten messages of the log, oldest first, a line each with its repeats
  (`You open the door. (×2)`), keys written as their command (`{key:help}`); in `--lang`'s
  language. The log holds entries, so the words are the language's data under `assets/lang/`
  (`docs/dev/localization.md` "The log"): a wording change there moves no state hash, only these
  lines and their snapshots.
- `story`: the player's background story, a paragraph a line as the story screen tells it, `no
  story` without one; once the run has ended by an ending with an epilogue, a blank line,
  `epilogue`, a blank line, and the epilogue's paragraphs likewise (`PerceptionView::epilogue`).
- `companion`: the player's animal companion as they know it, `Snel, a hound (grade 12) at (12,
  5): unhurt, order follow`, the cell only where they see it, `Snel, a hound (grade 12): with
  you` in the retinue, `no companion` without one (docs/dev/companion.md).
- `familiar`: the player's familiar, in the same words; `no familiar` without one, `no familiar;
  Tibb, a cat, answers a call of tier 1` while the one remembered is dead (docs/dev/familiar.md).

### Ground truth (dev-only)

On a level with a danger, `truth` and `actors` start with `danger 3 population 2/6 spawn next
08:15:00`.

- `truth`: terrain, objects, and creatures as they are, hidden traps and secret doors (`S`) too,
  a sealed room's standing breach (`H`); after the map a line per chest, `chest 7 (hutch) at (12,
  5): shut, locked, holds 3 stacks`, a line per gravestone with its inscription, `grave at (7,
  3): Here lies …`, a line per zone, `zone fire by #0 until 08:01:00, harm 4: (30, 14)`, and
  hidden locations by their entrance's glyph.
- `actors`: every actor on the level with its hit points, mana, its resources with their
  progress (`resources rage 11/20 (0)`), and Defence and Protection (`hp 8/12 mp 0/0 dv 13`), its
  alignment (`alignment evil`; the player's score and band, `alignment 450 (good)`), its court
  (`court seelie`, a fey's), whether it is
  unseen (`invisible`, however it has the trait, or `shadowy`), whether it is `rooted`, its
  weight, base plus carried (the player's base is their body's mass, `body.rs`), what it carries and of that wears and wields (`equipped main_hand a
  spear`; magic items as they truly are, `an iron ring of the Bear (unidentified)`, a wand's rung
  `(rung 2)`, an anvil's work `(attempts 2: die to_hit)`), what its magic items do to it by
  effect id (`magic strength +1 light item_glow`), its burden and carrying limit (`unburdened
  (limit 31.5 kg)`), its weapon skills with value and marks (`weapon skills spears 10 (marks 0)`), its
  stats as score/potential (`St 12/15`), its trained skills with their marks toward the next
  point (`skills stealth 17 (2/5)`), its status effects with severities (`effects bleeding 2`),
  its diseases (progressions, checks won in a row, or `incubating`, and time to their next turn,
  `diseases filth_fever 2 (1 won) 0d17h`), stat damage (`damage Dx 2 To 1`), and drained points
  (`drained St 2`), the player's nutrition and hunger (`nutrition 3540 (not_hungry)`), its npc id
  and talk counts, if any (`npc elder; talk said 3, muttered 1, met`), whose ally it is with what
  made it one, its minutes left, and its order (`; ally of #0 (summoned, 4 min; follow)`,
  `(summoned; stay at (12, 5))`, `; retinue` while travelling with the player; `; risen, faction
  berserk, 9 min` for one that rose berserk, docs/dev/allies.md "The risen"), and what it resists
  in percent (`resists fire 25`); then all food on the level and in the packs of those on it with
  when it was made (a corpse: when it died) and its stage, `fresh`, `old`, `rotten`, or `gone`,
  which the player is never shown (`corpse rat_corpse at (2, 1): died 1444-11-11 08:01:12, 2
  hours ago, fresh`).
- `progress`: the level-up choices due, `due level 3: 1 talent`, `due level 30: 1 talent, 1
  bonus talent`, a dwarf's free Sworn foe `due level 10: 2 skill rolls, 1 free talent`; the talents the player may take now by id with their choices, `takeable
  healthy, weapon_focus:{bows,slings}`; the first kills that paid; each rolled quest's draw and
  the size of its pool now, `roll slug_charm scroll_of_lightning x1 of 4`; the named monsters
  dead, `slain fire_drake`; a dwarf's oath kills and the bands crossed, once there are any
  (`docs/dev/oaths.md`), `oath kills 75, 3 bands`; the two laws broken (`docs/dev/alignment.md`), once either is,
  `laws broken: ate 1 sapient, summoned 0 fiend`, each god's opinion of the player with its standing
  (`docs/dev/piety.md`), `piety mynster 20 (heard), dark -6 (unheard)`, and for a ratfolk the craving's rows crossed
  (`docs/dev/craving.md`), `...; craving 1 threshold` (a surrendered character's with its base,
`...; craving 0 thresholds from 120`); what an aristocrat's stipend holds, `stipend 412 gold: a fizzy pink
  potion`; the player's stake with Factor Wulfrun in hundredths, its last week, and the weekly
  bonus in basis points, `invest 98.24 gold, week 74260, bonus 0 bp`; the stat training marks
  with the price in force (the drop's for a negative pile), `stat marks St 120/160, To -30/75`;
  each known spell's rung of its roll's ladder with the score and the outside rungs, `fireball
  rung 2/4 (In 16; +1 worn)`; the profane gifts held and each tier's pool, the gifts a draw
  may give now of all the tier holds, `profane 1 held; pool lesser 4/4, greater 0/1, dire 2/2`;
  the study check's points, `study +14 (Decipher script 108)` (the `study` points, then the
  skill's trained value) or `cannot learn: not trained in Decipher script`.
- `rooms`: the level's special rooms: the terrain with their plain ground drawn as the effect's
  `mark`, then a line per room, `s shadowed room at (34, 8)-(49, 13), entered`.
- `ice`: a line with the level's temperature and when its ice was last brought up to date, then
  the map with the thickness of the ice on its water in whole centimetres, `0`-`9`, `a`-`z` for
  10-35, `#` beyond, over the terrain.

### The ASCII header line

The turn, the time (`0001-01-01 08:00:00`), level, viewer, the player's `hp 17/17` and `mp 3/3`,
each resource they hold (`rage 11/20`), `dead` once the player has died, `ended ID` once the run
ended by an ending (its row's id), else `departure ID` where the player stands on an ending's place
(the row `depart` would take), `hunger hungry` unless Not
hungry, `dazzled` while strong light dazzles light-blind eyes, `allies 2` while the player has
allies on the level or in their retinue, `encounter pending: a band of kobolds (ambush, evade,
fight)` while an overworld encounter waits for an answer, the weather under the open sky
(`weather rain`, with `snowing` while it snows and the snow on open ground, `snow 120mm`), the
`temperature` (`temperature -3.5 °C`), and the hash.

### JSON dumps

`--format json` carries: turn, game time (seconds and calendar fields), level, viewer, recent
messages, heard sounds, the music heard played (`heard_music`: each `{piece, at, volume, seen}`, docs/dev/music.md "A piece placed in the world"), and, with `--state`, the full world state; and:

- `room`: the special room the player stands in, if they know it (its effect id; else null).
- `shop`: the open shop they stand in, `{sign, keeper, owed}`, else null.
- `weather`: under the open sky, else null; `temperature`: where the player is, °C to a tenth.
- Seen actors, each with its `health` (`unhurt`, `lightly_wounded`, `wounded`, `badly_wounded`,
  `nearly_dead`) and `effects` (those that show, by id), `known` (what the player's Knowledge
  tells of its kind, by damage type id, the word; left out while it tells nothing), `ally` (true
  for an ally of the player's), and a composite animated
  thing's `bands` (its colours, top first).
- `hp` (`{current, max}`), `mana` (`current`, `max`), `resources` (the ones held, in resource
  order: `id`, `current`, and `max`),
  `defence` (the total), `protection`, `resistances` (by damage type id, the word: `{"cold":
  "resistant"}`), `weight`, `burden` (`level`, `limit`, the limit in grams), `alignment` (the
  band's id, or null without alignment rules), `faith` (the faith's id, or null for none), `standing` (the player's standing with it: `heard`, or null without a god that keeps an opinion),
  `guilds` (`id`, `name`, `rank`; left out before
  joining one), `hunger` (`bloated` … `starving`, or null when nobody hungers), `stance` (the
  combat stance's id, a martial stance's its row's), `dazzled`.
- `parting`: a quarrel's parting pending: `who` (the wizard), `text`, `choices` (the ids), or null.
- `ending`: how the run ended by an ending, `{id, outcome, turn, time, place, told}` (`told`: the
  epilogue's ids, `crossing/empty_handed`), or null (`death`
  is the other way it ends); `departure`: the ending offered where the player stands,
  `{id, outcome, title}`, or null (`docs/dev/campaign.md` "Endings"); `score`: the run's score
  once it has ended (by death or an ending), else null (`docs/dev/saves.md` "The graveyard").
- `encounter`: the overworld encounter pending: `entry`, `name`, `outcome`, `text`, `choices`
  (`id`), or null; with `--state` also the dev `encounter_tables`, those
  matching the player's cell.
- `effects` (status ids), `diseases` (the known ones' ids).
- With `--state`, `piety`: each god's opinion of the player by faith id, `{ "mynster": 20 }`
  (ground truth; `docs/dev/piety.md`).
- `death`: `{turn, time, place, by, of, cause, trap}` or null; `of` the status that killed,
  `cause` when neither a creature nor a status effect killed them ("Starved to death", choking,
  "Killed by a fireball trap", "Fell through a collapsed floor", and the like), `trap` the id of
  the trap that killed, else null.
- `spells`: the spells known: `id`, `difficulty`, `value` (10 to 255), `marks`, `cost`, `roll` (the menu's text,
  `4d6 fire`, or null), `damage_type` (`healed` for a heal, `called` for a summon's count, or
  null), `reach` (`range`, `length`, `radius`, `jumps`, each null where none).
- `known_traps` (`[{pos, trap, seen}]`), `known_hollows` (the hollow walls found: positions),
  `known_locations` (`[{pos, name}]`), `chests` (seen or remembered: `pos`, `band`, `state`,
  `locked` with Chest-wise, else null).
- `stats` (scores by stat id), `skills` (trained skills by skill id with their values),
  `weapon_skills` (by held skill id: `value`, `progress`, the marks a percent of 255),
  `caster_styles` (the caster styles alone), `styles_in_use` (style ids), `attacks` (`source`,
  `kind`, `name`, `to_hit`, `damage` (the text), `range`).
- `talents` (in the order taken: `id`, `name`, `choice`, `class`, `granted`, `flaw`, and
  `profane`, a profane gift's kind, `boon`, `mixed`, or `bane`, left out otherwise).
- `character`: `name`, `race`, `class`, `age`, `born` (`{year, month,
  day}`), `sign` (`{animal, element}`), and `lucky`, a lucky day's title, only for one born on it;
  or null.
- `due`: the level-up choices due: `level`, `talents`, `rolls`, `bonus`, or null.
- `abilities` (in menu order: `id`, `source`, `aim`, and `unavailable`, the reason's id or null).
- `quests`: the log: `id`, `name`, `kind` (a quest's type, `commission`, or `errand`), `active`,
  `completed`, `giver` (null for the errand), `target` (what a rolled quest drew, else null),
  `objective`, `status`.
- `story`: the background story's lines: `chapter`, `line`, `text`; `character.story` the ids,
  `parents/plain_folk`. `epilogue`: the epilogue's lines the same way once the run has ended by
  an ending (empty before), `ending.told` their ids.
- `allies`: the player's allies wherever they are: `id`, `creature`, `name`, `health`, `order`,
  `at`, `source`, `lasts` (minutes, or null), `retinue`, `here`.
- `companion`: the player's companion: `id`, `name`, `creature`, `grade`, `health`, `order`,
  `at`, `pos` (where seen, else null), `retinue`; null without one.
- `inventory`, per stack in position order: its `letter` (the position as action text), object,
  count, weight, `class` (item class id), `name` (as the player knows it), `rarity`,
  `identified`, `magic` (`{level, name, affixes: [{id, tier, value}]}` once identified, else
  null), `numbers` (what it gives as the player knows it: `to_hit`, `damage`, `range`, `dv`,
  `pv`, each null where it has none; null for nothing), a wand's `wand_rung` once its type is
  known, a flask's `throw` (`range`) once its type is known, and an unpaid stack's price,
  `unpaid`.
- `equipment`: by slot id: letter, object, count.

## Action text syntax

Actions are whitespace-separated words; `ACTION*N` repeats one, e.g. `wait*10` (N at most 100,000, `action::MOST_REPEATS`; more is a parse error). The verbs:

`move:DIR run:DIR run:< run:> wait open:DIR close:DIR kick:DIR pick:DIR ascend descend depart use_tool
pickup[:LETTERS] drop[:LETTERS] sell[:LETTERS] pay[:DIR] equip:SLOT:LETTER remove:SLOT bash:DIR
fire:X,Y throw:LETTER:X,Y eat:LETTER eat:floor:LETTER craft:ID[:POS,...] give:LETTER[:DIR]
read:LETTER[:X,Y|:LETTER] scribe:SPELL dig:DIR search search:N disarm:DIR listen:DIR gather:DIR
wedge:DIR heal[:ID[:DIR]] intimidate:X,Y mark:X,Y pray forage temper:LETTER whittle:LETTER
salvage:LETTER rig:ID:DIR decipher:LETTER drink use:ID[:DIR|:X,Y] chat:DIR ask:DIR:TOPIC
steal:DIR tame:DIR sing:ID throw_voice:X,Y order:follow|stay|hunt:X,Y rest:GOAL encounter:CHOICE
parting:CHOICE stance:NAME vision:PROFILE talent:ID[:CHOICE] advance:SKILL levelup:auto xp:N piety:N
profess:ID call:ID weapon:SKILL:N skip:DURATION weather:KIND spawn ally:CREATURE[:N[:DURATION]]
summon:CREATURE[@X,Y][:N] wish:ITEM[:N] meet:ENTRY[:OUTCOME]
effect:ID@X,Y[>X,Y] zone:KIND@X,Y,R identify[:LETTERS] afflict:STATUS drain:N resource:ID
infect:DISEASE reveal:ID lure:ID quest_done:ID quest_given:ID travel:LEVEL goto:X,Y blood:X,Y gift:ID rescind:ID quest_roll:ID:TARGET freeze:X,Y,R
thaw:X,Y,R web:X,Y,R`

### Arguments

- `DIR` = N NE E SE S SW W NW.
- `X,Y` = a level cell.
- `LETTERS` = stacks by position, as letters for the first 26 (`a` = 0, the first, `z` the 26th)
  or numbers for any (`0,2,30`; mixed works too, `ac,30`), as positions past `z` must, e.g.
  `pickup:ac` (the pile on the player's cell, `a` its top) or `drop:b` (the inventory); none =
  everything (`pickup`, `drop`, `sell`, and the dev `identify`).
- `LETTER` = one position, `b` or `27` (`equip:body:27`, `eat:floor:30`, `throw:27:12,5`);
  positions are where stacks are stored, never the letters a screen's page shows.
- `SLOT` = a slot id in `assets/data/slots.toml`, e.g. `equip:body:b` (put inventory stack `b`
  on), `remove:body` (take off what is there).
- `NAME` (a stance) = aggressive, neutral, defensive, coward, or a martial stance's id: any
  other row of `assets/data/stances.toml` (taken only when a talent's `stance` effect names it).
- `PROFILE` = an id in `assets/data/vision.toml`.
- `GOAL` = `dawn`, `dusk`, or a duration up to `24h`.
- Durations are a whole number with `s`, `m`, or `h`: `30s`, `10m`, `2h`.

### Moving, doors, and the level

- `move:DIR` steps that way.
- `run:E` runs east, step after step as one long action (in the open to whatever blocks the way,
  along a corridor through its bends to a branch, a side door, a dead end, or a room; it stops
  for whatever stops a rest; a first step a run cannot take is a plain `move`; docs/dev/time.md
  "Running").
- `run:>` and `run:<` run to the nearest stairs down or up the player knows of (#1801,
  `Action::RunToStairs`; up, a dungeon's way out only when no way on is known, #2815): by the
  cheapest walk over the perception (through closed doors, which
  it opens; round known traps, stopping beside one on the only way), stopping on the stairs
  without taking them; with none to walk to, a message and no time (docs/dev/time.md "Running").
- `search` searches the cells around the player for secret doors and hidden traps for a turn,
  and `wait` is another spelling of it (waiting is searching, one action: #1326; the game's
  Wait/search, Num5 or `s`); `search:N` for up to N turns (1 to 100), stopping when something is
  found (Alt+Num5 or `S`).
- `rest:GOAL` rests until dawn, dusk, or for a duration (`rest:1h`, `rest:dawn`).
- `open:DIR`, `close:DIR` a door; `kick:DIR` kicks that way (docs/dev/doors.md).
- `pick:DIR` picks the lock of the door that way (the Pick lock ability: Open lock trained;
  `docs/dev/doors.md`).
- `wedge:E` wedges the closed door east of the player shut for a turn (the Wedge ability, for
  those trained in Woodcraft: a creature that opens doors cannot open it and must kick it in,
  against the door's sturdiness plus Woodcraft's `wedge` points; the player opens it as usual; a
  door flag in the save; refused, with no time, without the skill, a closed door that way, or a
  door already wedged; `docs/dev/doors.md`).
- `listen:E` listens at the closed door east of the player for a turn (the Listen ability, for
  those trained in Listen: the hearing check for what comes by that door gets `[listen]
  keener` more; every sound of the turn is told, or that none was; marks Listen;
  refused, with no time, without the skill or a closed door that way; `docs/dev/hearing.md`).
- `ascend`, `descend` take the stairs.
- `depart` leaves the campaign on an ending's place: the run ends there with the best ending met
  (the dump's `ended ID`); refused, with no time, anywhere else (the showcase's: the quarry's cart
  road, `--scenario quarry --actions "move:W pickup move:W*4 depart"`; `docs/dev/campaign.md`
  "Endings").
- `dig:E` digs into the wall east with the tool in the Tool slot, turn after turn until it gives
  way or something interrupts (refused, with no time, untrained in Mining: a teacher sells it,
  `train_skill`, docs/dev/digging.md).
- `use_tool` uses the tool ready in the Tool slot: smokes a pipe (an hour's smoke, a halfling's,
  on a Bloated belly: docs/dev/hunger.md "Pipes"), else turns a light (a lantern: unlit, lit,
  hooded, unlit again; `u` in the game, which asks for a direction to dig instead without one).
- `vision:PROFILE` switches the vision profile (`vision:darkvision`).
- `stance:NAME` takes a combat stance, no time; `frenzy` is refused: only rage gives it; so is
  a martial stance no talent of the player's names, one whose style's `weapons` the blows in
  hand are not of (`stance_style.rs`), and an id no row has (`stance_menu.rs`, the stance menu's check).

### Items

- `pickup[:LETTERS]`, `drop[:LETTERS]` (docs/dev/objects.md).
- `sell:b` sells to the shop the player stands in and `pay` pays it, `pay:DIR` pays and steps
  out that way.
- `equip:SLOT:LETTER`, `remove:SLOT` (docs/dev/equipment.md).
- `eat:b` eats one of inventory stack `b`, `eat:floor:a` one of the top stack underfoot (a
  potion is drunk, and a magic crystal consumed, at once: a turn, `[consume]` of
  `data/crystals.toml`, mana to the maximum, Willpower marks, a step toward evil;
  docs/dev/enchanting.md).
- `read:b:12,5` reads scroll stack `b` at level cell (12, 5) (a spell scroll: fireball,
  lightning, frost, or any scroll of an aimed spell), `read:b` a scroll of a spell on oneself
  (haste) or the scroll of restoration, `read:b:c` reads it on inventory stack `c` (the scroll of
  identify), and `read:c` on a grimoire is a study of the spell it teaches (the grimoire crumbles when it teaches, by chance when not),
  or, for a spell known below value 255, a deepening (longer by the value held, always a check;
  made: marks and a free roll; docs/dev/spells.md "Values") (refused, with no time, for a spell
  known at 255 or a character not trained in Decipher script; docs/dev/spells.md "Learning").
- `decipher:b` makes out the scroll in inventory stack `b`, of a type not yet identified,
  without reading it (the Decipher ability, Decipher script's use: ten minutes, then the reading
  check of `world/magic/decipher.rs`; made, the type is learned and the scroll kept, failed, the time
  is gone and it may be tried again; refused, with no time, for a known scroll or a stack that is
  no scroll; docs/dev/scrolls.md).
- `scribe:fireball` writes a scroll of a spell the player knows on the first blank scroll they
  carry (Scribe, anyone's: `[scribe] mana_times` its mana, spent at the end, and its grimoire's
  reading time, then the study check: failed, the blank is kept, or spoiled by a bad miss;
  refused, no time, without a blank or the mana; docs/dev/scrolls.md).
- `give:b` fastens one of inventory stack `b`, something for a neck, on the player's kept beast
  (a companion or a familiar) beside them, and what it wore falls on its cell (the Give ability,
  the Allies group: a wear's time; `give:b:E` names the way to the beast; refused, with no time,
  with none beside them or a stack that fits no neck; docs/dev/companion.md "The collar").

### Fighting

- `bash:DIR` bashes with the held shield.
- `fire:X,Y` shoots the readied missile weapon at level cell (X, Y); `throw:c:X,Y` throws one of
  inventory stack `c` there (any weapon is thrown whole, badly: `t` in the game sends `fire` for
  a launcher, else `throw` for what the Missile weapon slot holds; docs/dev/ranged-combat.md).
- `intimidate:X,Y` threatens the hostile creature on level cell (X, Y), one the player sees
  within 6 (the Intimidate ability, for those trained in it: War cry's check at one foe,
  Frightened for more degrees the better their Intimidate; refused, with no time, without the
  skill or a hostile with a mind there; `data/rules/intimidate.toml`, docs/dev/skills.md).
- `mark:X,Y` marks the hostile creature on level cell (X, Y), one the player sees (Survival's
  Mark, from the `from` of `data/rules/mark.toml`: a bonus to hit and damage at it, the allies'
  too with Handle animal; refused, with no time, below it, at no hostile there, or at one marked
  already; docs/dev/skills.md "Mark").

### Skills and places

- `disarm:E` tries to disarm the trap the player knows of east of them (the Disarm ability, for
  those trained in Disable device; refused, with no time, without the skill or a known trap
  there; docs/dev/traps.md).
- `pray` is the Pray ability (the abilities menu's Faith group, `docs/dev/prayer.md`): on or
  beside an altar that names no church, it prays at the altar (a minute, then an outcome from
  `data/outcomes/forgotten_altar.toml`, and perhaps the altar spent; docs/dev/special-rooms.md);
  anywhere else it is the prayer of the player's faith at every tier (refused, with no time,
  without a faith, with one whose god does not answer there, or with nothing to pray for).
- `drink` drinks at the healing spring beside the player (the Drink ability, Here too: ten
  seconds, then an outcome from `data/outcomes/spring.toml`; a spring never runs dry; refused,
  with no time, with no spring beside them).
- `gather:NE` gathers herbs from the glowing fungus northeast of the player (the Gather ability,
  the Here group, for those trained in Herbalism: five minutes, then `1d2` + Herbalism ÷ 50
  herbs, each drawn by the level's depth from `data/herbs.toml`; cut short, nothing; done, the
  fungus cell is picked over for good (`picked_fungus`); refused, with no time, with no fungus
  that way (picked over: "This fungus has been picked over.") or untrained in Herbalism; spec
  §8 "Gathering herbs").
- `forage` forages for food in the wild (the Forage ability, Survival's use: turns of the
  `forage` action for `data/forage.toml`'s time, then a chance of food by the landscape and
  Survival; interrupted, it finds nothing; refused, with no time, untrained, or anywhere but on
  land of the overworld or a local area of it; docs/dev/skills.md "Foraging").
- `heal:bleeding` treats the player's own bleeding with the Heal skill (the Heal ability: a
  status id with a `treat` table, `heal:poisoned`, or a showing disease's id,
  `heal:filth_fever`; `heal:bleeding:E` the player's ally east of them; bare `heal` the player's
  first there is; refused, with no time, untrained, with no ally that way, with nothing to treat,
  or for a poison or disease already tried; docs/dev/status-effects.md).
- `steal:DIR` steals from the creature that way (the Steal ability; docs/dev/stealing.md).
- `tame:N` tames the beast north of the player (the Tame ability, for those trained in Handle
  animal: ten turns beside it, then a Willpower check; refused, with no time, with a companion
  already or no beast there that may be tamed now; docs/dev/companion.md "Taming").
- `sing:inspire`, `sing:lullaby` sings a song (an id in `assets/data/rules/songs.toml`: Music's
  uses, for whoever is trained in Music and holds the song's `least`; refused, with no time,
  without it, short of its price, while Silenced, or on the overworld; docs/dev/skills.md).

### Crafting

All in docs/dev/crafting.md unless named.

- `craft:long_sword:c,f` makes a recipe (an id in a campaign's or the shared
  `data/recipes/<skill>/`) with the picks of its steps as positions, `-` a skipped optional
  (`craft:dagger:a,-`). Refused, with no time, untrained in the recipe's skill ("You are not
  trained in Metalcraft."), for a built-in one (Temper, Whittle, Cut, Set run their own actions),
  one beyond the player's Metalcraft, away from the anvil, or with picks that do not hold
  ("Making a recipe").
  - A forge recipe (the seven swords of `data/recipes/metalcraft/`, at an anvil) takes the metal
    pieces for its blade and an optional cut gem for its pommel, works its time, then a Strength
    check plus Metalcraft against its difficulty and the metal's `work`: Fine, Marvellous, or a
    Masterwork by the margin (`data/recipes.toml`), plain, or failed (half the stock back, the
    gem kept).
  - A counted recipe makes a batch instead, scaled by the margin: `craft:arrows:c,d` arrows for
    the bow ready (Woodcraft's, with a knife: the head, an arrowhead stack, a bone shard, a stone
    block, or `-` for none, brittle arrows, then a wood billet, no step for it in a forest, dense
    forest, or swamp: `craft:arrows:-` there), `craft:bolts:` the twin for a crossbow,
    `craft:arrowheads:c` twenty arrowheads from an ingot at an anvil, `craft:smelt:c` an ingot of
    its metal from lump of ore `c` at an anvil (Metalcraft's Smelt; ore from Mining,
    docs/dev/digging.md "Mining"), `craft:sling_stones:c` ten from a block of stone,
    `craft:flaming_arrows:c,d` ten from arrows and a flask of oil (the old `fletch` action is
    gone, #1336; "Counted recipes", "Arrows and bolts").
  - A brew, `craft:potion_of_healing` (Alchemy's herb and essence recipes,
    `data/recipes/alchemy/`; `craft:flask_of_fire` takes an essence of fire and a flask of oil),
    takes no picks: its herbs and essences come from the pack, twenty minutes, then an
    Intelligence check plus Alchemy; made, the potion, its type learned; failed, the herbs spent
    for a murky draught, failed by `fumble_by` a brewer's blunder; refused, with no time, beyond the
    player's Alchemy or short of an input ("Brewing").
  - `craft:cut:k` cuts loose gem `k` (Jewelcraft's Cut, the trained's: half an hour, then a
    Dexterity check plus Jewelcraft against 12 plus the gem's `work`; the margin by `cut_step`
    sets crude to flawless, a finer cut than the gem's keeping its size, a failure or a cut no
    finer keeping its cut a size smaller, a failure by `cut_shatters_by` shattering it; refused,
    with no time, for a flawless gem or no gem; "Cutting a gem").
  - `craft:set:a,k` sets cut loose gem `k` in item `a` (Jewelcraft's Set, from 10: twenty
    minutes, then Cut's check; made, the gem is the item's ornament part ("a ruby-pommelled long
    sword"); failed, the item untouched and the gem a cut rougher or a size smaller; failed by
    `set_shatters_by`, it shatters; refused, with no time, for an item with no ornament part, one set already, one
    worn or wielded, or an uncut gem; "Setting a gem").
  - Enchanting's (anywhere; docs/dev/enchanting.md "The recipes"): `craft:kindle:a,k` kindles
    plain item `a` with magic crystal `k` (an hour, then a Willpower check plus Enchanting against
    11 plus the item level of the tier rolled ÷ 3; made, one affix of the crystal's colour at the greater of
    the item's level and the enchanter's reach, identified; failed, the crystal spent; failed by
    `warps_by`, the item warps); `craft:quicken:a,k` adds the affix magic item `a` of one affix lacks (from
    Enchanting 10, against 13; a rare with room takes a heart-crystal carried too and gains an
    affix of a kind with room); `craft:recast:a,k` rolls magic item `a`'s affixes anew, as many
    and of the same kinds (from 20, against 12; a rare refused;
    `craft:recast:a,k,-,-,-,0` keeps its first affix with a soul-fetter carried);
    `craft:imbue:a,k,l,m` makes plain item `a` of capacity 3 or more rare with three crystals,
    the first three affixes one of each crystal's colour in order, the rest of any of them, never
    more than its capacity, and a name (two hours, from 30, against 15); `craft:ennoble:a,k`
    makes magic item `a` of capacity 3 or more rare with one affix more and a name (an hour and a
    half, from 40, against 14); `craft:unbind:a` takes every affix off `a`, nothing back (half an
    hour, against 10; no crystal). After the crystals up to three seals, each an index in
    `data/crystals.toml`'s `[[family]]` list (`craft:kindle:a,k,4,17`), shut their families out
    of the roll, each a crystal more of the colour from those picked and half an hour
    (docs/dev/enchanting.md "Seals and the rare materials"); a whole stack of ammunition at once;
    refused, with no time, untrained, for an item worn or wielded, unidentified, a unique, with
    no room ("It holds all it can."), or nothing of the colour left to roll.
- `temper:c` works inventory stack `c`, metal arms or armour, at the anvil beside the player (the
  Temper recipe, Metalcraft's, on its profession screen, which walking into the anvil opens: ten
  minutes, then a Strength check plus Metalcraft, harder for every attempt ever made on the item:
  made, an improvement, up to three, or a damaged item repaired; failed, the item damaged, or a
  damaged one destroyed; `data/rules/temper.toml`; refused, with no time, untrained in Metalcraft, with
  no anvil beside them, a stack not of metal, or one with three improvements).
- `whittle:c` whittles inventory stack `c`, a weapon of wood (a bow, a staff, a club), with a
  knife carried, anywhere (the Whittle recipe, Woodcraft's, beside the arrows on its profession
  screen: Temper's rules and `data/rules/temper.toml` for wood, a Dexterity check plus Woodcraft's
  `whittle` points; refused, with no time, untrained in Woodcraft, without a knife, a stack not of
  wood, or one with three improvements; docs/dev/skills.md "Whittling").
- `salvage:c` takes one of inventory stack `c` (of a stackable thing, as many as make a piece
  of stock: 72 copper coins, 500 steel scraps) apart for its materials, anywhere, with nothing
  (the Salvage ability, every profession's, in the Skills group: ten minutes, then a check per
  material a profession works, by its skill's stat plus that skill's `craft` points against
  `data/rules/salvage.toml`'s difficulty plus the material's `work`; made, half its weight back as
  stock, never more than it weighs, a material too little for a piece as scrap, a gem whole; failed, lost, a gem a cut or a size less and shattered only when failed by `shatters_by`;
  the item gone either way; refused, with no time, for a stack worn or wielded, protected,
  unpaid, with nothing a profession works, or too few of a stackable thing).
- `rig:tripwire:E` rigs a trap on the cell east of the player (Rig a trap, `use:rig`:
  anyone trained in Disable device: a rig of `data/rigs.toml`, its `seconds` of `craft` turns,
  then a Dexterity check plus Disable device's `disarm` points; made, the trap placed, known, and rigged, its kills the
  player's, the inputs spent (a tripwire up to 3 arrows, stakes a wood billet with a knife
  carried, a pitfall a digging tool ready, kept); failed by `snaps_by`, it springs on them; refused, with
  no time, without the ability, a direction, a cell that may hold it, a wall within 2 for a
  tripwire, or what it takes; docs/dev/traps.md "Rigging").

### Abilities and spells: `use:ID`

- `use:vigour` uses the Vigour talent (hit points back at once, then Winded) and
  `use:blood_magic` the Blood magic talent (hit points for mana, never the last), a talent's own
  active; `use:fade` the duergar's racial Invisibility (Invisible, then Invisibility spent; no
  time).
- `use:resume_shape` ends a form the player took themselves (Bear shape, `use:bear_shape`) in a
  wait's time; refused (no time) in their own body or a form another gave them (#3034).
- `use:rage` uses a class ability (`use:smite:E` one aimed in a
  direction): rage, lay_on_hands, smite, quivering_palm, inspire, lullaby (the bard's song over every hostile that hears it,
  docs/dev/hearing.md), cackle (the Spellcraft pick's: one's hexes in sight a degree longer), field_forge (`use:field_forge:E`, Metalcraft's: an ingot carried
  set on open ground there in an hour, a makeshift anvil for good, `docs/dev/crafting.md`).
- One aimed at a cell: `use:volley:12,5`, `use:sic:12,5` (Sic 'em: a hostile the player sees,
  their companion set on it, docs/dev/companion.md); `use:charge:12,5` the warrior's Charge: a
  rush along the line to a hostile the player sees and a blow, for 1 stamina and 1 a cell, no
  free blows provoked, docs/dev/progression.md.
- `use:make_do_and_mend:c` one on inventory stack `c` (Make do and mend, the professions': a
  damaged thing mended anywhere, ten minutes, then a check that destroys nothing; refused, no
  time, for one worn or wielded, of a material no profession works, or of one whose profession
  the player is not trained in; docs/dev/crafting.md "Make
  do and mend").
- A birth sign's active the same way, `use:horns_grace`, `use:blaze`, `use:hounds_bay`, or aimed
  at a cell, `use:transfixing_stare:12,5`, `use:fire_breath:12,5`; a profane gift's breath likewise,
  `use:frost_breath:12,5`, `use:bile_spit:12,5`, `use:rot_breath:12,5`, `use:thunder_breath:12,5`.
- A spell the player knows too, by its id in `assets/data/spells/`, paid in mana, `use:haste`,
  or aimed at a cell, `use:magic_missile:12,5`, or cast on inventory stack `c`,
  `use:identify:c` (any `use:ID` that is no class or birth sign ability is a spell).
- A weapon active after those, for its stamina and time, `use:lunge:E` aimed in a direction (in
  upper case: a lower-case letter is a stack), `use:shield_wall`, or aimed at a cell,
  `use:piercing_shot:12,5`, `use:volley:12,5` (docs/dev/weapon-abilities.md).

### Talk and allies

- `chat:E` talks to the creature east of the player, `ask:E:rooms` asks it about topic `rooms`
  (an id in a campaign's `data/dialogue/`; quest topics are `quest-ID`, ids in a campaign's
  `data/quests/`: asking gives the quest, reminds, or hands it in, there is no accepting or
  declining (#422); a service is asked for by its id the same way, `ask:E:cure`, paid in gold and
  taking a chat's time (`ask:E:train_mining` Alberich's, a skill taught, offered only while
  untrained in it), and a trader's one offer too, `ask:E:wares` buying it (the pedlar's;
  docs/dev/npcs.md "A trader's offer"); docs/dev/npcs.md).
- `throw_voice:X,Y` throws the player's voice to level cell (X, Y) (one they see, within 6; the
  bard's, refused without the ability).
- `order:follow`, `order:stay`, and `order:hunt:X,Y` give every ally of the player's on the level
  an order (Come to heel, Hold here, Set on a cell the player sees: the Allies group of the
  abilities menu; no time, a voice's noise; refused with no ally on the level;
  docs/dev/allies.md).
- `encounter:fight` answers the overworld encounter pending (`CHOICE` = `ambush`, `bluff`,
  `evade`, `fight`, `hail`, `hunt`, `pass`, as its outcome offers; `bluff` talks past a party
  flagged `talk_past` when met, for one trained in Bluff; while one pends every other action
  that takes time is refused; docs/dev/encounters.md).
- `parting:leave` and `parting:betray` answer a quarrel's parting, pending after its hand-in (no
  time; while it pends every other action that takes time is refused; docs/dev/towers.md "The
  quarrel").

### Level-ups

- `talent:hardy` takes a talent (an id in `assets/data/talents/`; `talent:weapon_focus:long_blades`
  with its choice) when a level's pick is due (every third level; until it is made every other
  action is refused).
- `advance:stealth` spends one of a level's skill rolls (on a trained skill, a weapon skill or
  style held, or a spell known below 255, `advance:fireball`; `world/character/skill_roll.rs`).

### Dev actions

None takes game time unless said.

- `levelup:auto` spends every choice due with the first the player may take.
- `xp:2500` grants experience with the levels it brings (`xp:461` brings a 100 % character to
  level 3).
- `piety:2000` sets the player's piety with their own faith to that score, negative too (a band
  of favour without the deeds: 2000 is Exalted, `docs/dev/piety.md`), with no band note;
  refused without a faith.
- `profess:mynster` makes the player profess that faith (an id in `data/faiths/`) from now on,
  as if taken up at its altar (#2810: everyone starts faithless), their score with it untouched;
  refused for an unknown faith. For a test, replay, or capture of prayer or a god's gifts without
  walking to an altar.
- `weapon:long_blades:50`: a weapon skill or style at that value, 0 to 255, and saying what it
  teaches, as a step risen would (docs/dev/weapon-abilities.md).
- `skip:DURATION` skips hours of game time (the dev hour skip; F6 records `skip:1h`).
- `weather:KIND` is the weather override, `KIND` = `clear`, `overcast`, `rain`, `heavy`, for
  three hours of game time.
- `spawn`: one attempt to bring a creature to the current level now, whatever its cap and chance
  (refused at danger 0).
- `ally:wolf`, `ally:wolf:2`, `ally:wolf:2:10m`: N (1 to 12) allies of the type beside the
  player, following, on their side, their stay ending after the duration if given (on the
  overworld they join the retinue at once); refused without `data/allies.toml`, at the cap
  (`[allies] most`), or with no free cell (docs/dev/allies.md).
- `summon:kobold`, `summon:kobold:3`, `summon:kobold@12,5`, `summon:kobold@12,5:3`: N (1 to
  12) creatures of the type placed as the level would make them (their type's own faction, so
  a monster is hostile; awake; with the gear their type rolls), on level cell X,Y if it is free
  and on the free cells nearest it, or beside the player without a cell (within 5 cells either
  way); refused on the overworld, for an unknown type or the player's, a cell off the level, or
  no free cell (`world/creatures/summon_dev.rs`). Sets up a fight without a scratch mod.
- `wish:dagger`, `wish:arrow:40`: N (1 to 10,000) of an item put in the player's pack, named as a
  level file places it: an object id, `dagger:bronze` (made of a material), `piece:iron:5`
  (stock: five iron ingots; plain `piece` is steel, which `piece:steel` refuses), `gem:ruby:2`
  (loose gems), `unique:widowmaker`, or `corpse:kobold` (the corpse a creature type leaves,
  dying now); a last part that is all digits is the count. As found: magic stays unidentified
  (`identify`). Refused, nothing given, for what no level file could place or a type that leaves
  no corpse (`world/items/wish_dev.rs`).
- `meet:kobolds:ambushed`: entry `ENTRY` of the run's campaign's encounter tables met now on the
  player's overworld cell, by the lookouts or with `OUTCOME` (`drop`, `met`, `ambushed`, `pass`)
  forced; refused off the overworld or a cell with a local area.
- `effect:ID@X,Y[>X,Y]` shows spell effect `ID` (an id in `assets/data/effects.toml`) as the
  player perceives it, for captures: `effect:fireball@30,14` (a burst there),
  `effect:fireball@20,10>30,14` (flying there first), `effect:lightning_bolt@21,17>58,17` (a bolt
  toward the second cell, cut short by the first opaque cell); it hurts no one, has no rules
  effect, and only says so in the message log.
- `identify[:LETTERS]` identifies magic items and labelled scrolls' types; without letters
  everything carried (F8 records it).
- `afflict:STATUS` gives one degree more of `STATUS`, an id in `assets/data/status/`, e.g.
  `afflict:poisoned*4 afflict:bleeding` (not `diseased`: that comes of a disease; nor `raging`:
  that comes of `resource:rage`).
- `drain:N` the player spends N mana (1 or more) through `World::spend_mana` (as an ability
  would: Frugal caster's cut, a Willpower training chance), refused when they have less, for
  captures (`docs/dev/mana.md`).
- `resource:ID` the player holds `ID`, an id in `assets/data/resources.toml`, at its start,
  through `World::grant_resource_with_status` (with the status it brings: Raging), e.g.
  `resource:rage wait*3` (`docs/dev/resources.md`).
- `infect:DISEASE` the player catches `DISEASE`, an id in `assets/data/diseases.toml`, as if they
  had lost the check (it incubates, then shows), e.g. `infect:the_shakes rest:24h*3`.
- `reveal:ID` hidden location `ID` of the campaign (a legend's `hidden`, on the overworld or a
  hand-made level, `docs/dev/overworld.md`) is revealed and marked on the map as a quest would.
- `lure:ID` active lure quest `ID`'s creature comes beside the player, aware of them (made if it
  is nowhere), e.g. `ask:E:quest-crystal_guardian` on Ysella then `descend
  lure:crystal_guardian ascend` (`docs/dev/quests.md` "Lure quests").
- `quest_done:ID` quest `ID` is marked done as if handed in (given first if it was not), with no
  words, reward, or reveal, so what requires it may be offered: a replay or capture that starts
  a chain past its earlier quests, e.g. `quest_done:taken_under_the_hill` before Gammer
  Wynflæd's rowan (`world/people/quest_done.rs`).
- `quest_given:ID` quest `ID` is given as if asked of its giver, with no words: active, a kill
  quest counting every kill (only those from now on for a repeat), and the hidden locations it
  reveals as given marked on the map; refused for a rolled quest (its draw is its giver's). A
  replay or capture that starts a quest without walking to its giver, e.g.
  `quest_given:the_wizards_quarrel` on `--scenario wedertorr` (`world/people/quest_done.rs`).
- `travel:LEVEL` the player is moved to level `LEVEL` at once (made on the first visit; a
  branch's floor with its depth, `travel:steorratorr_tower:5`), arriving as stairs would put
  them: on its stairs back to where they were, else at its start, else on its first staircase;
  nothing on the way is met. Refused for an unknown level, one with nowhere to arrive, and the
  level the player is on. A replay or test that crosses the map between two places, e.g.
  `travel:drytorr_top` from the top of Steorratorr (`world/levels/travel_dev.rs`).
- `goto:X,Y` the player is put on cell X,Y of the level they are on at once, saying nothing;
  refused (with a dev message) for a cell off the level, one not walkable (a wall, a closed
  door), or one someone stands on. Nothing on the way is met or remembered. A test, replay, or
  capture that starts beside a person, in a shop, or on a pile, e.g. `goto:77,17 chat:SE` for
  the showcase's hermit (`world/levels/goto_dev.rs`; #2931).
- `blood:X,Y` a stain's worth of dark red blood ("blood-stained" on a floor) is put on cell X,Y
  of the player's level at once, as a blow's would land, saying nothing; a terrain that holds no
  stain (water, lava) takes none, and a cell off the level is refused (with a dev message). A
  test or capture of a stain without a fight waited out, e.g. `blood:30,12` on the arena's
  torchlit floor (`world/levels/blood_dev.rs`; #2931).
- `gift:ID` the player is given profane gift `ID`, an id in `assets/data/profane/`, as a meal's
  draw would give it, its relations applied (`replaces`, `undoes`); refused for one ever had (held,
  or lost since: #1805), one a gift held excludes, or one barred to the race. `rescind:ID` takes a gift held away again, its
  `stat` given back (`docs/dev/profane-gifts.md`).
- `quest_roll:ID:TARGET` active rolled quest `ID`, with no progress yet, draws `TARGET` instead (a
  creature, `trait:` a trait, or an object id its pool can hold, wherever the player can go, or a
  variant id; its kills count from then, a variant's reveal is made; refused otherwise;
  `docs/dev/quests.md`).
- `freeze:X,Y,R` and `thaw:X,Y,R` are the frost and heat bursts (radius 0 to 20 around level
  cell (X, Y), in its line of sight): the frost freezes the water there to 10 cm of ice, the heat
  melts the ice and whoever stood on it falls in (docs/dev/temperature.md).
- `web:X,Y,R` lays webs on the plain ground within radius 0 to 20 of level cell (X, Y), in its
  line of sight, by no one; whoever stands there makes the catch check (docs/dev/webs.md). A
  `zone:fire@...` over them, as over any burnable terrain (grass, trees, doors; docs/dev/fire.md),
  sets them burning.
- `zone:KIND@X,Y,R` (`KIND` = `fire`, `fouled`, `rime`, `slick`, `dark`, `smoke`; by the player, for ten
  turns, a fire's harm 4, within radius 0 to 20 in its line of sight; refused on the overworld;
  `docs/dev/spells.md` "Zones").
