# Settings

Developer notes for working on this part of Ascmearc (moved from CLAUDE.md, #185); the
rules it implements are in spec/05-interface.md. Keep it current with the code, as CLAUDE.md says.
The settings and controls screens' words, the commands' names and the contexts' titles, why a
key cannot be bound, and what a keymap's export and import report are UI text
(`assets/lang/en/ui/settings_screen.toml`, `controls_screen.toml`, `settings.toml`;
`docs/dev/localization.md` "UI text"); the settings file's ids and key names are not words.

The settings screen (`ui/settings_screen.rs`) is a list of pages (#2474): Controls (the
controls screen, `ScreenName::Controls`, opened over the list; the main and pause menus keep
their own Controls row), Graphics (font size, graphics quality, multisampling, color palette), Effects (reduced
effects and its switches, the lighting, reduce motion sickness, spell glow, blood), Sound (the
`[audio]` rows), and Language and units (language, clock, temperature), then Where are my
files?, Reset to defaults (every setting, not the keys), and Back. Enter or the page's top-row
digit opens a page (fixed keys, `settings::fixed::page`; no `KeyCommand`), Esc or the page's
Back row returns to the list on that page's row; a page's rows are its own slice
(`GRAPHICS`, `EFFECTS`, `SOUND`, `LANGUAGE`; the list is `LIST`), and a new row goes into its
page's slice next to its group. The pages organise the rows only: the file's keys are the same.

Settings (`crates/ascmearc/src/settings/`): `settings.toml` in the config dir, schema in the `settings/mod.rs` module docs (the config dir also keeps `graveyard.toml`, the dead, append-only and unpinned: `docs/dev/saves.md` "The graveyard"). Changes
apply live and are written at once; a bad file means defaults plus a warning, per value. A file
that does not read at all (not TOML, not UTF-8) is renamed `settings.toml.bad`, as an unusable
save is, so the first change does not write the defaults over the player's keys (#1576). A file
that reads but had entries dropped or replaced (an unknown setting, effect, or command, such as an
effect since cut; a value out of range or of the wrong type: each a warning from `settings::parse`,
with the value it dropped, so the log keeps what the player typed) is written back at once from
what was loaded (`SettingsStore::load`, through `save`; the bindings and mods as loaded), so those
warnings are logged on that one start and never again; a failed write is one more warning. The
rewrite is `save`'s: comments go, and a partial `[bindings]` table comes back with every command,
as after any change in Settings. No former ids are kept or mapped: the cut entry just goes. The
file is not rewritten for what is checked later against the content (an unknown language, a
missing mod). Every write stamps the file with the build's version (`game_version`,
`ascmearc_core::GAME_VERSION`), and a file a newer build wrote is never healed
(`settings::newer_version`): an older build (`main` after a PR branch that adds an effect or a
command) reads what it knows and warns on every start, so the newer build finds its entries again.
Branches of the same version heal each other's files; a change in Settings writes the file in any
build. Startup warnings (the settings', the paths') are held: `logging::warn_early` holds
them and the client's start logs them (`Client::new`; to the log file too), or, for a launch that exits first (a
file command, content that does not load), `logging::print_early_warnings` prints them (#1591). `lighting`
(`"basic"`/`"dynamic"`, `settings::Lighting`; basic by default) is how the map is lit, an
effect the preset forces to basic (`Settings::effective_lighting`, `Rendering::lighting`; its row
sits on the Effects page under the preset, indented, among the switches; `docs/dev/rendering.md` "Dynamic light").
The
temperature unit (`temperature = "celsius"`/`"fahrenheit"`, `settings::TemperatureUnit`) is
applied only where the pause menu tells the temperature (`TemperatureUnit::show`, `ui/almanac.rs`). Effects:
`reduced_effects` is a preset over the `[effects]` switches (`EffectSwitches`: glyph_animation,
flicker, motion, glow, distortion, particles, screen_fades, screen_shake, weather; all on by default; what
`motion` covers is its field's comment, the one home of its scope), all but
`blood` (on by default too), a content preference the preset leaves as set, and `spell_glow` (the
glow of the buffed and hexed, on by default: information the preset only stills, as `motion` off
does)
(`EffectSwitches::effective`; their settings rows are not indented and never say "(preset)";
while the preset is on, the rows under it, lighting's too, are locked (`Row::locked` in
`ui/settings_screen.rs`, #2565): drawn greyed in `TEXT_DIM` with no `<` `>`
(`Panel::row_dimmed`), passed by the cursor, deaf to Left, Right, and Enter, their own values
kept for when it goes off;
the gap before a page's Back row goes first when the window is short). Each consumer reads
its own switch from `render::Effects` (`Rendering::effects`: the effective values, made every frame from
`Settings` + `--reduced-effects`), never the preset; a new effect needs a switch in
`EffectSwitches`, the file, and a row in `ui/settings_screen.rs` (the Effects page's `EFFECTS`). `reduce_motion_sickness` (off
by default; its row, not indented, after Weather) turns off the effects that can cause motion
sickness, those that move the whole view: `EffectSwitches::view_motion`, a switch of no file key
that `Settings::effective_effects` turns off with it and with the preset. An effect declares
itself one of them by reading `view_motion` beside its own switch (the screen shake,
`Spells::shake`, and the world swaying, `docs/dev/rendering.md` "The world sways"); a local one, such as a blast's shock ripple, does not. `clock` (`settings/clock.rs`, `"24h"`/`"12h"`) is the one way a time of day is written
in the UI (`Clock::format`: status bar, death screen); dumps stay 24-hour. `language` (a code,
`"en"` by default, `settings::DEFAULT_LANGUAGE`; no guess from the system's locale) is the language
the game is shown in, one of the content's (`Content::languages`), chosen in the settings
screen's Language row by its own name; `--lang` sets it for the launch, and a code the content
lacks shows English (`docs/dev/localization.md` "The language setting"). `mods` (a list of folder
names, in load order; left out of the file while empty) is the mods turned on, set only by the
Mods screen's Apply once the content loaded with them (docs/dev/mods.md). Palettes
(`settings/palette.rs`) are applied only when cells are packed for the GPU (`Rendering::compose`) and
in `ui/glyphs.rs`, never to content colors.

## The graphics quality

`graphics_quality` (`"low"`, `"medium"`, `"max"`; `settings/graphics_quality.rs`,
`ascmearc_core::content::GraphicsQuality`) is what the graphics may cost the GPU, one setting
that any cost may read (#2539). The particles read it: it scales the frame's particle budgets and
cuts `then` chains at its depth (`render/particle_budget.rs`, the limits file's
`[limits.quality.*]`; docs/design/particles.md §4.4); the `particles` switch and reduced effects
still turn particles off whatever it says. The title scene reads it for how often its dabs are
painted (`title.toml`'s `[pace.dabs]`; docs/dev/rendering.md "The title scene"), and a window
for how often it draws the title scene and a run while anything moves (`pace.toml`'s
`[frames]`; docs/dev/client.md, `wait`). Its row in the settings screen, Graphics quality, sits
on the Graphics page under Font size, outside the preset: Left and Right step Low, Medium, Max, wrapping, and Enter
steps on (`settings_screen.rs::step_quality`, `graphics_quality::next`), a fixed row like the
others (no `KeyCommand`); the Particles row is a switch like the other effects. At Low the map
is drawn in **flat light** (`Settings::light_mode`, `frontend::LightMode::Flat`; #2544): the
game's light per cell as it is, with no flicker, cloud shadows, creature shadows, easing, shape
light, fog, or lights of the client's own, and the map without shadowed corners
(`Settings::corner_shadows`, docs/dev/rendering.md "Shadowed corners") (docs/dev/rendering.md "Dynamic light", flat light).
`Settings::quality_source` says where it came from: `Unchosen` (the file has no
`graphics_quality`: the first launch), `Player` (the settings row, never changed by the game),
or `Detected` (the game's pick, kept in `[quality_detect]` with the adapter's name, the
version of the host's measure, `frontend::FILL_PROBE`, and the measure). The file writes
`graphics_quality` only once someone chose; `Settings::default()` (and Reset) is Max, unchosen.

The game picks it when the host names its GPU (`InputEvent::Gpu`, `client/quality.rs`), only
where the settings are kept and never in a capture or a replay (their pictures are the
file's, Max by default): `graphics_quality::on_gpu` keeps the player's choice and a pick for
the same adapter (and, if measured, the same measure version); else a discrete GPU gets Max
with no measure, a software one (lavapipe, SwiftShader, WARP, a browser's fallback) Low, and
any other (integrated, every Apple Silicon Mac, every browser: WebGPU says `Other`) is
measured: the frame asks `Frame::measure_fill`, the quality is Medium meanwhile, and the
host's answer (`InputEvent::FillMeasured`, nanoseconds a blended pixel from the renderer's
fill probe, `crates/ascmearc-render/src/fill_probe.rs`; `docs/dev/client.md` "The engine's renderer") picks the
highest quality whose particle `fill × scale` views the GPU draws within `[limits.detect]`'s
`frame_ms × margin` at the window's size (`ParticleLimits::quality_for`). No measure (the probe
failed, or gave up after 3 s) is Medium, written as nobody's choice, so the next launch
measures again. Each pick logs one line with its reason; the measure in it is what
calibrating `[limits.detect]` reads.

## Multisampling

`multisampling` (`"off"`, `"2x"`, `"4x"`; `settings/multisampling.rs`, the engine's
`frontend::Multisampling`; #3296) is the samples a pixel the scene is drawn with (every layer
but the UI console): the frame carries it (`Frame::multisampling`) and the renderer draws with the
most its adapter offers that is no more (`Multisampling::within`), building its scene's target
and pipelines anew when that changes, with no restart (`Pipelines::resample`; docs/dev/client.md
"The engine's renderer"). What the adapter offers comes with `InputEvent::Gpu`
(`GpuInfo::multisampling`, from `Renderer::info`: the counts the device can draw and resolve in
both the HDR scene's format and the output's; Off always, 2× where the adapter's own format
features allow it, which the device asks for, `TEXTURE_ADAPTER_SPECIFIC_FORMAT_FEATURES`; a
browser's WebGPU has only 1 and 4). Its row, Multisampling, sits on the Graphics page under
Graphics quality, outside the preset: Left and Right step through what the adapter offers alone,
wrapping, Enter steps on (`settings_screen.rs::step_multisampling`, `multisampling::next`; the
screens keep the offered list, `ScreenStack::offer`, every one until the host has said), and the
row shows the value drawn; fixed keys, no `KeyCommand`. What it costs is the samples' texture
(8 bytes a sample in the HDR format with bloom): with bloom at 2560×1440, 120.6 MB at 4×, 62.9 MB
at 2×, none Off (measured, wgpu's allocation report, #3296); what it shows is only the edges of
quads that lie off the pixel grid (a lightning bolt's turns, rain): the map's glyphs and the
particles are the same to the pixel, or within a few pixels, at every count (#3296's captures). A choice the adapter lacks (a file from
another machine) is kept, and drawn as the most below it.

It is picked as the graphics quality is, by the same detection and the same rules
(`graphics_quality::on_gpu`, `on_measured`; `client/quality.rs`), and kept apart:
`Settings::multisampling_source` is `Unchosen`, `Player`, or `Detected`, kept in
`[multisampling_detect]` with the adapter's name, the measure's version, and the measure; the
file writes `multisampling` only once someone chose, and `Settings::default()` (and Reset) is
4×, unchosen. The quality detected gives it (`multisampling::for_quality`: Off for Low, 2× for
Medium, 4× for Max), then the most the adapter offers that is no more: a discrete GPU 4×, a
software one Off, a measured one by its measure. While a measure is out it is 4× (the fill probe
draws at the scene's samples). A player's quality leaves the multisampling to the game and a
player's multisampling the quality: a GPU that needs a measure for the one still gets it.

## Sound

The `[audio]` table (`settings/audio.rs`, `AudioSettings`; docs/design/audio.md §7): `sound`,
`master`, `interface`, `game`, `alerts`, `music` (percent, 0 to 100), `music_quality`
(`"auto"`, `"low"`, `"medium"`, `"high"`, `"max"`: `ascmearc_music::Quality`, docs/dev/music.md
"Section players"; on a page at most the highest tier whose stream fits the worklet's memory,
which its help line says), `mute_unfocused`,
`speakers` (`"auto"`, `"mono"`, `"stereo"`, `"2.1"`, `"quad"`, `"5.1"`, `"7.1"`: the engine's
`frontend::Speakers`; `"mono"` is also the one mono setting, `AudioSettings::mono`: every pan and
width 0 and the music told mono, besides the mixer's fold; the separate `mono` switch is cut, and
an old file's `mono` is an unknown setting, warned and dropped), and `reduced`; each read on its own, as the rest. The settings screen
shows them on its Sound page: a volume steps by 10 with Left and Right
(Enter does nothing to it), a switch flips, the music quality and the speakers cycle; fixed
keys, no command. What
the client makes of them is docs/dev/audio.md "In the game". The Sound row is the one switch
for all of it, the music too (the master gain is 0 while it is off); while it is off the rows
under it are locked exactly as the reduced-effects preset's are (`Row::locked`, #2589): greyed,
passed by the cursor, deaf to Left, Right, and Enter, their values kept. A page taller than the window
scrolls (`settings_screen.rs::scrolled`; at the default font size every page fits a 24-row
window), the selected row on the last line shown and an arrow at the right edge for more above
or below; the gap before Back goes first, then the blank line above the help.

## Key bindings

Key bindings (#159) are `Bindings` (`Client::bindings`; `settings/bindings.rs`; text forms,
ids, and the rules in `settings/keys.rs`). **Only play-context commands are rebindable by
design; the keys of menus, menu lists, screens, info pages, prompts, dialogs, text fields, and the
targeting mode are fixed** (owner, 2026-10-26; #1533), plain keys in `settings/fixed.rs`, which
each place reads, with no `KeyCommand` or `Context` entry: the menu keys (`fixed::menu`: arrows
and `hjkl` move, Enter and NumEnter choose, Delete and Backspace erase, Space and `,` mark, `>`
and `<` (PageDown, PageUp) turn an item list's pages; `Press::from_input` turns them into `Nav`,
so screens read `press.nav`, never a key, and the numpad's 8/2/4/6 are the arrows,
`menu::numpad_nav`), the text field keys (`fixed::text`: Enter accepts, Backspace and Delete
erase, Tab a random value, as `press.edit`; every other key types its text, literally, so a text
field never reads the menu keys), the dialog's `y` and `n` (`fixed::dialog`), the info pages'
top-row digits and Tab (`fixed::page`, Shift reverses Tab), the rest prompt's `h`, `d`, `n`
(`fixed::REST`), and aiming's Enter (loose) and Tab (next target; `fixed::aim`), the last two read
by `Gameplay::fixed_key` before the bindings. Aiming is also loosed by the play key that started
it (`Aim::confirmed_by`: `t` for a shot, a throw, a zap, `T` for a throw, `r` for a scroll, the
abilities key `a` or its quick repeat `X` for an ability, an ability's own key; the owner,
#1533). The back-style commands (`Back`, `TextBack`, `MoreSkip`, `PrevPage`, `PrevTarget`, all
unbound) stay rebindable exactly as they were (owner, #644), and may not take a key fixed where
they are read (`fixed::refusal`, through `KeyBinding::refused_for`); `fixed::read` tries each key
a press may stand for, most specific first, against the place's own command, then its fixed
keys. **Every rebindable key is a `KeyCommand` in its `settings::bindings::Context`**: `Play` (the map,
direction prompts, look mode), `Aim` (`PrevTarget`), `More` (at `--more--`: `MoreNext`, Space and
Enter; `MoreSkip`, unbound, as Esc always skips; `ui/more.rs`), `Menu` (`Back`), `Text`
(`TextBack`), and `Pages` (`PrevPage`). The developer keys F2 to F9 are fixed
(`fixed::DevKey`, #1710): read by `input/dev.rs` in plain play after play's own commands, only
where `input::dev_keys` is true, and listed by neither Controls nor `?`; their old ids and the
keymap's `[dev]` table are in `RETIRED` and `RETIRED_CONTEXTS`. Keys are unique
within a context; a mode with its own context reads it before play's (`command_in`). Nothing else
matches a `KeyCode` or a character directly but Esc (fixed: Cancel in play, which skips the rest at
`--more--`, `Nav::Back` on every screen) and the letters and digits that name list rows (and the
text a text field types).
Hints name play keys through `Bindings::key_name` and the fixed ones through `settings::fixed`'s
names (`ui::menu::HINTS` for footers), never a literal key of their own.

Modifier keys (#1323, `settings/mods.rs`): a play command's key may be held with Ctrl, Alt, and
Super (Command on macOS, the Windows/Super key elsewhere): `KeyBinding::Chord(Mods, key)`, made by
`KeyBinding::chord` (never empty modifiers, never nested, Shift only with a physical key: a
character carries Shift itself, `K` against `k`). The text form puts the modifiers first, `"Ctrl+r"`,
`"Alt+ArrowUp"`, `"Shift+ArrowUp"`, `"Super+s"`, written Ctrl, Alt, Shift, Super in that order;
reading also takes `Control`, `Option`, `Cmd`, `Command`, `Win`, `Meta` (`Mods::split`), and
`settings.toml` and the keymap file use it alike. `KeyBinding::display` names the modifiers as
the platform does (`Ctrl+Option+Cmd+s` on macOS, `Ctrl+Alt+Super+s` elsewhere and on the web).
The router reads the held modifiers from `input::Held` (`Mods::held`; `docs/dev/client.md`
"Input"; a modifier pressed
alone is dropped before anything reads it) and every lookup takes them
(`Bindings::lookup_in(context, input, mods)`, `Press::from_input(input, mods, bindings)`).
Matching is exact, through `mods::press_candidates`, tried in order: the physical key (held
with Ctrl, Alt, or Super a chord whose key is a bound physical key, else the typed character, or
the physical key's US letter or digit when Alt is held or the typed character is a control
character, a letter's case from Shift: `mods::press_binding`, which is also `Press::binding` and
what Controls captures), with Shift held first with Shift and then without; then the plain
character typed, when neither Super nor
Ctrl alone is held and, with Alt, it is no ASCII letter or digit (Option and AltGr type `@` and
`{` on many layouts; Windows reports AltGr as Ctrl+Alt). So `Ctrl+r` never fires `r`, nor `r`
while Ctrl is held, nor `Alt+r`; Shift+Tab is still a Tab its command reverses. `Press::binding`
never holds Shift (screens read `press.shift`); Controls adds it to a physical key captured for a
play command. `KeyBinding::refused_for` (`mods::refusal`) refuses a modifier on a command of
another context, and the shortcuts the system or the browser keeps (macOS: Cmd+Q/W/H/M, Cmd+Tab,
Cmd+Space; Windows and Linux: Alt+F4, Alt+Tab, Ctrl+Alt+Delete, Super+D/E/L/R/Tab; the web:
Ctrl or Cmd with N/Q/T/W, Ctrl+Tab, Alt+F4), in Controls' capture (with the reason) and when a
settings file or keymap is read (a warning; the key is skipped). The default keys with
modifiers all hold Alt, on every platform and the web alike (#1385): Search for a while is Alt+Num5
(#1323's comment, #1326; and `S`, not Alt+s, since #1750); Run is Alt with each movement key,
Alt+Num1-9 and Alt+arrows (`Bindings::default` derives them from the moves; #1325), none refused on any platform
(`mods::tests::default_runs_are_never_refused`). They were Ctrl until #1385: macOS keeps
Ctrl+arrows for Mission Control and Spaces, so they never reached the game there. Alt is Option on
a Mac, named `Alt` there too (`Mods::display_on`; only Super is `Cmd`), and Option+letter is read
from the physical key (`Alt+s`, never `Alt+ß`). In a browser, Alt+Left/Right (Back/Forward on
Windows and Linux) never leave the canvas: winit cancels every keydown on it
(`prevent_default_event_handling`, `main.rs`). A settings file written before #1385 lists the
old Ctrl keys and keeps them (Controls' reset gives the new ones).
A separate numpad on macOS never carries the Option held on the laptop's keyboard (modifier state
is per device: Alt+Num8 arrives as Num8), so a run also has ADOM's run prefix (#1750):
`KeyCommand::RunPrefix` (`run_prefix`), `.` and the numpad's decimal key by default (bound as
`NumpadDecimal`, so it works whatever that key types), asks the way in the direction prompt
(`InputMode::Direction`, "Run in which direction?") and answers a movement key as `Run(dir)`'s
own key does (`Gameplay::direction`); the stairs keys there (`Ascend`, `Descend`, as bound) run to
the nearest known stairs that way (`Action::RunToStairs`, #1801). A settings file lists every command's keys, so one written
before #1750 keeps `Alt+s` for Search for a while (Controls' reset gives `S`), and gets the run
prefix's defaults unless a command it lists has `.` or the decimal key.
Core knows no bindings, so a message names a key by its command's id (`{key:help}` in its
template, as the welcome line's, `assets/lang/en/messages/world.toml`) and the message line fills
it in as bound when it renders the line (`ui::message_text` with `ui::message_key`; dumps show
the token; `docs/dev/localization.md`).
Controls binds a key in place of one of a command's keys or after its last
(`Bindings::bind_at(command, key, Some(n) | None)`, #1324; `bind_primary`, the tests' shorthand, is `Some(0)`; a key the
command has already trades places with the one replaced) and removes one by place
(`Bindings::remove_key`). Binding a key another command of the same context uses moves it
(`bind_at` returns `Bound::Moved`); refused with `Conflict` (taken or removed) are the keys of fixed
commands outside `REBINDABLE` (Esc's Cancel). What reaches Controls and its Reset all keys from
anywhere (the menu keys, Enter) and what gets a new character past its name are fixed keys, so
nothing can lock the player out; `--reset-keys`
(`settings::load_for`) puts the defaults back and saves them. A command left keyless is saved as
an empty list and loads unbound. Rebindable commands have stable ids, unique across contexts, in
`settings/keys.rs` (`KeyCommand::id`): **a new `KeyCommand` variant must be added there** (in
`REBINDABLE` next to its group, its `Context` in `KeyCommand::context`, a default key in
`Bindings::default` or an entry in `UNBOUND`), never a key read of its own. An ability's own
command also goes in `ABILITY_KEYS`, which Controls lists last, below every context's group
(#644); the play keys never take a vi letter by default (#644).

The default keys (`Bindings::default`) are ADOM's (#350; the source is ADOM's manual, its
"Miscellaneous commands" list): a command ADOM has takes ADOM's key in its context, one ADOM lacks
(or has only behind a prefix like `:m` or `w s`) a key ADOM leaves free (`*`, `v`, `b`, `X`),
and Throw is Missile's `t` in capitals, Wait/search numpad `5` and `s` (ADOM's search key; `.`
is no longer bound, #1326), Search for a while Alt with either (Quit has no default key, the
pause menu quits). Movement is the
numpad and the arrows, and Home, PageUp, End, and PageDown for the diagonals (the numpad with
Num Lock off, what a plain terminal sends; `docs/design/tui-client.md` §9) (ADOM's `k`, `l`,
`u` are kick, look, use a tool). A new default
key must not be an ADOM key of another command. The symbol commands (`<`, `>`, `?`) are bound as
`KeyBinding::Char`, the character the active layout produces (the logical key), not a physical
key, so they work on non-US layouts. Changing defaults never rewrites a player's file:
`settings.toml` lists every command's keys once written, so an old file keeps its old keymap, and
`Bindings::from_table` gives a command the file does not list (new, or unbound when the file was
written, like Search for a while before its Ctrl keys) its defaults minus any key a listed command of its context has. A command merged into another
(`keys.rs::MERGED`: `search` into `wait`, #1326) has its keys moved to the one that took it over,
after that one's own, by `fold_merged`, for a settings file and a keymap alike.

The keymap file (`settings/keymap.rs`, #159): `export` writes every rebindable command by context
(`[play]`, `[aim]`, ... from `Context::id`, `version = 1`); `import` applies a file to the live
bindings the way rebinding does (only the listed commands change, keys move within a context, the
first listed in `REBINDABLE` order wins a key, unknown ids and keys are warnings, except the ids in `keys::RETIRED` (deleted commands such as `fire`, and the menu, dialog, text field, info page, rest prompt, and aiming commands that became fixed keys in #1533, dropped silently, in `from_table` too) and the context tables in `keys::RETIRED_CONTEXTS` (`[dialog]`, `[prompt]`), the lockout rules
hold) and returns a `Report`; version 0 is a flat table of ids or a settings file's `[bindings]`.
`KeymapFile` (from `SettingsStore::keymap`) is where Controls' Export keys and Import keys go:
`ascmearc-keys.toml` beside `settings.toml` (desktop), the browser (a blob download; a file input
whose file arrives through `keymap::take_picked`, applied by `controls_screen::receive_keymap`),
or nowhere (captures). `--export-keys FILE` / `--import-keys FILE` are file commands
(`keymap::command`, from `startup.rs::file_command`). The web build's `web-sys` features for them:
`Blob`, `BlobPropertyBag`, `Element`, `File`, `FileList`, `HtmlAnchorElement`, `HtmlElement`,
`HtmlInputElement`, `Url`. The defaults are compiled in; no file of them
ships (a player gets a starting file from Export keys or `--export-keys`).

`Game` exists only during a run (the menu runs without
it; `Client::run` is `None`): a step of the client's reads it as an `Option` (the map's
presentation runs only with one), and so does the UI's draw (`ui::Shown::game`); the
content is `Client::content`, a `Tracked<GameContent>` (`docs/dev/client.md`).
