# Ascmearc

**A turn-based fantasy roguelike drawn entirely in glyphs, with real light and shadow.**

**[Play in your browser](https://ascmearc.com/)** ·
**[Download](https://github.com/jannef/ascmearc/releases/latest)** ·
**[Read the wiki](https://ascmearc.com/wiki/)**

![Cēaptūn's market square at seven in the evening: torches and braziers light the square, the lanes beyond fade into the dark](docs/screenshots/ceaptun-night.png)

Ascmearc is a classic roguelike in the spirit of ADOM: every turn is yours to think about, the
world is full of things to find, and death is permanent. It looks like an old terminal game, but
the GPU gives every glyph colored light, soft shadows, and a gentle touch of animation, so a
torchlit square at dusk or a dragon's breath in a lava hall looks the part, and every character
stays crisp and readable.

## The game

You come over the mountains into **the Ascmearc**, the ash march, through a pass that snows shut
behind you. There is no way home. Ahead lie a market town, a village at the end of the north road,
cold barrows, a drowned minster, a hidden fey hall, and a fire mountain that smokes over it all.

- **A living world.** The overworld has day and night, waxing and waning moons, weather, and
  seasons. Its wilds are made as you walk them, and parties of creatures roam the roads.
- **Deep dungeons.** Hand-made levels and levels made anew for every run, with vaults, traps,
  locked doors, secret doors, chests, special rooms, and bosses who guard the way down.
- **Your character.** Thirteen races, each with its own eyes, and fifteen classes, from
  berserker and wizard to witch, thief, and craftsperson. Your birth sign, your background
  story, and the talents you pick make every character different. They are not balanced, on
  purpose.
- **Grow by doing.** Experience levels, skills and weapon skills that improve with use,
  fighting styles, and spells to learn and deepen.
- **Things to make.** Forge swords at an anvil, brew potions, cut and set gems, fletch arrows,
  and enchant your gear with magic crystals.
- **People to meet.** Towns with shops, inns, a temple, and a guild; folk to talk to, quests to
  take, and companions and familiars to keep at your side.
- **Gods and altars.** Serve a hallowed or a wicked god: pray at altars, make offerings and
  sacrifices, consecrate or defile altars, and beware the wrath of a god you ask too much of.
- **Light, sight, and sound.** What you see depends on your eyes and the light around you.
  Footsteps and fights carry around corners, and creatures hear you too.
- **One life.** The game saves as you play, and when you die, your save is gone.

## Screenshots

| | |
|---|---|
| ![The fire drake breathes fire across its lava hall](docs/screenshots/fire-drake.png) | ![Ælfhām, the fey hall under the mound, in its pale light](docs/screenshots/aelfham.png) |
| The fire drake breathes. | Ælfhām, the hidden fey hall. |
| ![Heavy rain over the village of Holtwīc](docs/screenshots/holtwic-rain.png) | ![A knot of skeletons meets you on the road at night](docs/screenshots/overworld-encounter.png) |
| Heavy rain over Holtwīc. | Night on the road: fight, or give them the slip? |

![The character sheet of Brakka, a dwarf warrior](docs/screenshots/character-sheet.png)

*The character sheet: one of nine pages about your character.*

The wiki's [What's in the game](https://ascmearc.com/wiki/features.html) has more
screenshots and a tour of every feature.

## How to play

- **In your browser:** [ascmearc.com](https://ascmearc.com/), always the
  latest release. It needs a browser with WebGPU (a recent Chrome or Edge, for example) and a
  keyboard.
- **On your computer:** download the
  [latest release](https://github.com/jannef/ascmearc/releases/latest) for Windows, macOS (Apple
  silicon), or Linux, unpack it, and run it.
- **New to the game?** Start with [Your first run](https://ascmearc.com/wiki/first-run.html).
  The [Controls](https://ascmearc.com/wiki/controls.html) page lists the keys, and in
  the game `?` shows them as you have bound them. Every key can be rebound.
- **Everything else** is in the [wiki](https://ascmearc.com/wiki/): races, classes,
  creatures, spells, crafting, and every number the game keeps to itself.

## For developers

Ascmearc is written in Rust. The simulation lives in `ascmearc-core` (plain Rust, deterministic, no
engine); the game is a [Bevy](https://bevy.org) 0.20 app on top of it.

- What we are building: the design document, [`specification.md`](specification.md) (the index;
  the sections are in [`spec/`](spec/))
- How to build, test, verify, and contribute: [`CLAUDE.md`](CLAUDE.md); notes per subsystem in
  [`docs/dev/`](docs/dev/), the merging playbook in [`docs/dev/merging.md`](docs/dev/merging.md),
  the command-line reference (flags, dump layers, action text) in
  [`docs/dev/cli.md`](docs/dev/cli.md)
- The wiki's source is in [`wiki/`](wiki/).

Run from source with a recent Rust toolchain (the exact version is pinned in
`rust-toolchain.toml`):

```sh
cargo run --release -p ascmearc                           # play
cargo test --workspace                                   # tests
cargo dev --scale 1 --capture shot.png                    # with the test world: render offscreen, save a screenshot
cargo dev --scenario depths --character dwarf,female,warrior   # start as a dwarf in the test world
cargo dev-cli dump --scenario showcase --actions "move:N move:N" --layers view
```

Feature work changes the wiki, the spec, and the developer notes, not this file.

### Install a specific version from source

To play a locked release from source, install it with `cargo install` (a tag picks the version):

```sh
cargo install --git https://github.com/jannef/ascmearc --tag v0.25.0 --locked ascmearc
```

- `--locked` uses the release's `Cargo.lock`. Add `ascmearc-cli` after `ascmearc` for the
  headless tool too.
- It needs a Rust toolchain of at least 1.100 (`rust-version`); outside the repository,
  `rust-toolchain.toml` does not apply.
- The result is a bare binary in `~/.cargo/bin`, not a macOS `.app`; a local build has no
  quarantine flag, so Gatekeeper does not block it.
- It shares settings and saves with the downloaded game, which use the same data folder. Saves are
  shared between builds of the same major.minor version, and an older tag cannot load newer saves;
  `--portable DIR` keeps an old version's saves and settings apart.
- `cargo install ascmearc` from crates.io is not offered: the crates are not published.

### The canary: the game without Bevy (experimental)

`ascmearc-canary` is the same game on the project's own small engine (winit + wgpu) in place of
Bevy, which it is to replace. It is **experimental**: expect rough edges, and say what you find
in an [issue](https://github.com/jannef/ascmearc/issues). Desktop only so far.

```sh
cargo install --git https://github.com/jannef/ascmearc --locked ascmearc-canary
```

- It installs from `main` (add `--tag vX.Y.Z` once a release carries it), beside `ascmearc`, as
  its own binary; the notes above hold for it too.
- It is the same game with the same saves and settings as `ascmearc` of the same version:
  `ascmearc-canary --portable DIR` keeps a trial's files apart.

## License

Copyright © 2026 Janne Lê Forsell.

Ascmearc is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License, version 3](LICENSE), as published by the Free Software Foundation.
It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the
implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the license for
details.

## Credits

Font: [JuliaMono](https://github.com/cormullion/juliamono) by cormullion, SIL Open Font License 1.1
(`assets/fonts/JuliaMono-OFL.txt`).

Dependencies: Ascmearc is built on Bevy, wgpu, and several hundred other open-source Rust crates.
Their copyright notices and license texts are in
[`THIRD_PARTY_LICENSES.html`](THIRD_PARTY_LICENSES.html) (generated with `cargo xtask licenses`),
which also ships in every release archive and the web build.
