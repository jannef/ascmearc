# Settings

The rules are `spec/05-interface.md`; the file's schema is the `settings/mod.rs` module docs.

## The file

- `settings.toml` in the config folder; changes apply live and are written at once. A bad value
  is a warning and its default; a file that does not read at all is renamed `settings.toml.bad`,
  so the first change does not write defaults over the player's keys; if it cannot be renamed,
  nothing is saved in that launch.
- A file that reads but had entries dropped is written back at once, so its warnings show on
  one start only. No former ids are kept or mapped: a cut entry just goes.
- A file a newer build wrote is never healed (`settings::newer_version`): the older build warns
  on every start, so the newer build finds its entries again.
- The settings screen is a list of pages; a new row goes into its page's slice (`GRAPHICS`,
  `EFFECTS`, `SOUND`, `LANGUAGE` in `ui/settings_screen.rs`) next to its group. Its keys are
  fixed, with no `KeyCommand`.
- **A new effect** needs a switch in `EffectSwitches`, the file, and a row on the Effects page.
  Each consumer reads its own switch from `render::Effects` (the effective values), never the
  preset. An effect that moves the whole view reads `view_motion` beside its own switch, so
  Reduce motion sickness turns it off. While the reduced-effects preset (or Sound off) is on,
  the rows under it are locked, their own values kept.
- Palettes apply only when cells are packed for the GPU and in `ui/glyphs.rs`, never to content
  colors. `clock` is the one way the UI writes a time of day; dumps stay 24-hour.

## The graphics quality

`graphics_quality` (`settings/graphics_quality.rs`) is what the graphics may cost the GPU, one
setting any cost may read. Which costly passes each level draws is data, its row of
`[limits.quality]`: the player's own switches only turn a pass further off, and a row the level
turns off is locked in Settings as the preset's are. The game picks it when the host names its GPU
(`graphics_quality::on_gpu`), never in a capture or a replay, and never over the player's
choice: a discrete GPU gets Max, a software one Low, any other is measured by the renderer's
fill probe against `[limits.detect]`. A failed measure is written as nobody's choice, so the next
launch measures again.

## Multisampling

`multisampling` (`settings/multisampling.rs`) is picked by the same detection and rules, kept
apart, and drawn at the most the adapter offers that is no more. A choice the adapter lacks is
kept.

## Sound

The `[audio]` table (`settings/audio.rs`). The Sound row is the one switch for all of it, music
too. `speakers = "mono"` is the one mono setting. What the client does with them: `audio.md`
"In the game".

## Key bindings

The fixed-key rule and the owner's rulings are `screens.md` "Fixed and rebindable keys".

- **Every rebindable key is a `KeyCommand` in its `settings::bindings::Context`**; nothing else
  matches a key code or a character but Esc and the letters and digits that name list rows.
  **A new `KeyCommand` variant must be added in `settings/keys.rs`**: its stable id, `REBINDABLE`
  next to its group, its `Context` in `KeyCommand::context`, and a default key in
  `Bindings::default` or an entry in `UNBOUND`. An ability's own command also goes in
  `ABILITY_KEYS`.
- The default keys are ADOM's (#350): a command ADOM has takes ADOM's key, one it lacks a key ADOM
  leaves free. A new default key must not be an ADOM key of another command, and the play keys
  never take a vi letter by default (#644). Symbol commands bind the character typed, so they
  work on any layout.
- Default keys with modifiers hold Alt, never Ctrl: macOS keeps Ctrl+arrows for Mission Control
  and Spaces (#1385). Shortcuts the system or browser keeps are refused (`mods::refusal`).
- A separate numpad on macOS never carries the Option held on the laptop's keyboard, so running
  also has ADOM's run prefix (`.` and the numpad's decimal key, #1750).
- Changing defaults never rewrites a player's file; a command the file does not list gets its
  defaults minus any key its context already uses.
- Nothing can lock the player out: what reaches Controls and Reset all keys, and what gets a new
  character past its name, are fixed keys; `--reset-keys` restores the defaults.
- Core knows no bindings: a message names a key by its command's id (`{key:help}`), filled in as
  bound when the line is drawn.
