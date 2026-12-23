Ascmearc
=======

A GPU-rendered ASCII roguelike. https://github.com/jannef/ascmearc

Run
---
- Linux / Windows: run the `ascmearc` / `ascmearc.exe` binary in this folder.
- macOS: open `Ascmearc.app`, or run the bare `ascmearc` binary from a terminal. The app is
  unsigned, so macOS will refuse to open it the first time: open System Settings > Privacy &
  Security and choose Open Anyway, or run `xattr -dr com.apple.quarantine Ascmearc.app`.
- In a terminal: open a terminal in this folder and type `./ascmearc-tui` (on Windows
  `.\ascmearc-tui.exe`, best in Windows Terminal). It is the same game with the same saves and
  settings, drawn as text. The terminal must show 24-bit colour; Apple's Terminal does so from
  macOS 26. If characters look wrong, add `--ascii`. If macOS refuses to start it, `xattr -d
  com.apple.quarantine ascmearc-tui` takes away the mark a download gets. On Windows, leave the
  game with Save and quit: closing the terminal's window can lose your last turns. Nobody has
  played this one on Windows yet: please report what goes wrong.

To build a version from source instead, see the README on GitHub ("Install a specific version
from source": `cargo install --git ... --tag vX.Y.Z --locked ascmearc-app`).

Run `ascmearc --help` for command-line options. `ascmearc-cli` is the headless development tool.

Linux: the game in your launcher, with its icon
-----------------------------------------------
Run `./ascmearc --install-desktop-entry` once, from where you keep the game. It writes a desktop
entry and the game's icon into ~/.local/share (or $XDG_DATA_HOME), so the launcher lists Ascmearc
and, on Wayland, its window and dock entry show the icon (Wayland has no window icons of its own).
`./ascmearc --uninstall-desktop-entry` removes them again; run the install again if you move the
game. Packagers: the same files are in `share/` (with `Exec=ascmearc`), to go under /usr/share.

Portable mode
-------------
To keep settings, saves, and logs with the game (a USB stick, say), create an empty folder named
`ascmearc-data` next to the game (next to Ascmearc.app on macOS), or run `ascmearc --portable`.
`ascmearc --paths` shows where your files are; `ascmearc --move-data native` moves them back out.

Keys
----
Every key you play with can be rebound in Controls (main menu or pause menu); the menus' own keys
are fixed. Esc always backs out. Controls can export your keys to `ascmearc-keys.toml` in the
settings folder and import them back (or run `ascmearc --export-keys FILE` / `ascmearc
--import-keys FILE`). If your keys ever get in the way, `ascmearc --reset-keys` puts them all back.

Logs and crash reports
----------------------
Each run writes a log file; if the game crashes it also writes a crash report next to the logs
(in `ascmearc-data/logs` when portable, else):
- Linux:   ~/.local/share/ascmearc/logs
- macOS:   ~/Library/Application Support/ascmearc/logs
- Windows: %LOCALAPPDATA%\ascmearc\data\logs
Please attach the crash report when reporting a bug.

License
-------
Copyright (C) 2026 Janne Lê Forsell. Ascmearc is free software under the GNU General Public License,
version 3; see LICENSE, with additional terms under its section 7(b) in NOTICE. It comes with
ABSOLUTELY NO WARRANTY. Source code: https://github.com/jannef/ascmearc

Five of its libraries (ascmearc-fi, -lang, -music, -score, -synth) are licensed under either of the
Apache License, Version 2.0, or the MIT License, at your option; see NOTICE-LIBRARIES,
LICENSE-APACHE, and LICENSE-MIT. The game's Credits screen, on the main menu, shows these notices.

The game embeds the JuliaMono font, licensed under the SIL Open Font License 1.1; see
JuliaMono-OFL.txt.

The game is built from many open-source Rust crates (wgpu, winit, and others). Their copyright
notices and license texts are in THIRD_PARTY_LICENSES.html; open it in a web browser.
