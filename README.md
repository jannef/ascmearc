# Ascmearc

**A turn-based fantasy roguelike drawn entirely in glyphs, with real light and shadow.**

**[Play in your browser](https://ascmearc.com/)** ·
**[Download](https://github.com/jannef/ascmearc/releases/latest)** ·
**[Read the wiki](https://ascmearc.com/wiki/)**

![The title screen: a night skyline painted in small glyphs, the moon over the mountain wall on the left, Cēaptūn's lit windows on the shore, and Fyrbeorg smoking red on the right, with the main menu in the middle](docs/screenshots/title.gif)

Ascmearc is a classic roguelike in the spirit of ADOM: every turn is yours to think about, the
world is full of things to find, and death is permanent. It looks like an old terminal game, but
the GPU gives every glyph colored light, soft shadows, and a gentle touch of animation, so a
torchlit square at dusk or a dragon's breath in a lava hall looks the part, and every character
stays crisp and readable.

## The game

You come over the mountains into **the Ascmearc**, the ash march, through a snowy pass. You came
for the ducal ring, which the last duke, undead, keeps in his castle on an island in the
south-east. Between the pass and the castle lie a market town, a village at the end of the north
road, cold barrows, a drowned minster, a duergar mine, a hidden fey hall, and a fire mountain that
smokes over it all.

- **A way out.** Bring the ring back over the pass and the run ends in victory; kill the duke
  first for the greater one. Leave without it and the errand has failed. Either way your story
  ends with an epilogue told for how you left. Winners get bronze statues in Cēaptūn, the best
  of them on its square, and the churchyard of Līctūn keeps a grave for every character who died
  on the way.
- **One land, end to end.** The Ascmearc is one unbroken land you can walk on foot, from the
  pass onward, with no edge to cross between one stretch and the next: roads and farm lanes,
  rivers winding through the land with a bridge or a ford to cross by, and streams that rise in
  the hills and run downhill to the rivers and lakes. Or step back to the map, where a step
  crosses a whole stretch of land and takes a little longer than walking it. Parties of
  creatures roam the roads.
- **A living world.** Day and night, weather, and seasons. The sun and two moons rise and set as
  real ones do, with an eclipse now and then. In winter the snow falls and lies, every step
  leaves a footprint in it, and lakes freeze over, deep water too, given a hard enough frost.
  The leafy trees come into leaf in spring and turn and drop their leaves in autumn; bare in
  winter, they let you see through the woods.
- **Fire, ice, and lightning.** Fire spreads through dry grass, thin ice can break under you,
  and lightning runs through water into everyone in it. Winged creatures fly over all of it,
  traps included.
- **Dungeons, each built its own way.** A barrow's passages and the caves under the hill, the
  drowned minster's floors laid out round a central room, a mine dug along its lodes, caves
  hidden behind thin walls, and the dukes' castle, climbing floor by floor to its roof in the
  rain. Hand-made vaults are set into levels made anew for every run, with traps, locked and
  secret doors, seal gates that only a stone of their sign opens, special rooms, and bosses.
- **Your character.** Thirteen races, each with its own eyes, and fifteen classes for what you
  did before you set out, from berserker and wizard to witch, thief, and craftsperson. Your
  birth sign and the sky you were born under, your background story, and the talents you pick
  make every character different. They are not balanced, on purpose.
- **Grow by doing.** Experience levels, skills and weapon skills that improve with use,
  fighting styles, and spells that grow, like any skill, as you cast and study them. Anyone can
  learn to sing with Music or to tame a beast for a companion with Handle animal.
- **Things to make.** Forge swords at an anvil, brew potions, cut and set gems, fletch arrows,
  and enchant your gear with magic crystals.
- **People to meet.** Towns with shops, inns, temples, and a guild; folk to talk to, quests to
  take, and companions and familiars to keep at your side.
- **Gods and altars.** Thirteen faiths, hallowed, wicked, and of no side, each with altars of
  its own. You start with no god: find an altar and take up a faith, then pray, make offerings
  and sacrifices at its altars, and beware the wrath of a god you ask too much of.
- **Stealth, light, and sound.** What you see depends on your eyes and the light around you.
  A foe must be noticed before you see it, and you must be noticed before it sees you: keep to
  the dark, tread quietly, and listen. Footsteps and fights carry around corners.
- **An orchestra and singers.** Wagner's *Ring*, made anew from the printed scores: most of *Das
  Rheingold* scene after scene, sung in German, and great moments of the other operas. Nothing
  of it is a recording. On the desktop, small neural networks sing and play it while you play.
- **One life.** The game saves as you play, and when you die, your save is gone.

## Screenshots

| | |
|---|---|
| ![The roof of Heretogaburg in heavy rain: grey flagstones streaked with rain, the dead standing about, the stair tower lit by a lantern below](docs/screenshots/heretogaburg-roof.png) | ![A wizard casts Burning hands into the grass in the morning and walks away; the fire spreads into a ring of flame glyphs with a glowing edge around a dark burnt-out middle](docs/screenshots/fire-grass.gif) |
| The roof of Heretogaburg, in the rain that never stops there. | A wizard's Burning hands sets the grass alight, and the fire spreads. |
| ![Cēaptūn's market square at seven in the evening: braziers light the square and its rows of bare pedestals, the two roads crossing on it fade into the dark](docs/screenshots/ceaptun-night.png) | ![The fire drake breathes fire across its lava hall](docs/screenshots/fire-drake.png) |
| Cēaptūn's square at dusk, its pedestals waiting for the winners' statues. | The fire drake breathes. |
| ![Ælfhām, the fey hall under the mound, in its pale light](docs/screenshots/aelfham.png) | ![The fields outside Cēaptūn at midday in winter: fenced fields and a lane under the snow, the land running on past the edge of the picture](docs/screenshots/snow-fields.png) |
| Ælfhām, the hidden fey hall. | The fields outside Cēaptūn under the winter snow. |

![The character sheet of Brakka, a dwarf warrior](docs/screenshots/character-sheet.png)

*The character sheet: one of eight pages about your character.*

The wiki's [What's in the game](https://ascmearc.com/wiki/features.html) has more
screenshots and a tour of every feature.

## How to play

- **In your browser:** [ascmearc.com](https://ascmearc.com/), always the
  latest release. It needs a browser with WebGPU (a recent Chrome or Edge, for example) and a
  keyboard.
- **On your computer:** download the
  [latest release](https://github.com/jannef/ascmearc/releases/latest) for Windows, macOS (Apple
  silicon), or Linux, unpack it, and run it.
- **In a terminal:** the downloads also hold `ascmearc-tui` (`ascmearc-tui.exe` on Windows), the
  same game drawn as text; run it in a terminal with 24-bit colour.
- **New to the game?** Start with [Your first run](https://ascmearc.com/wiki/first-run.html).
  The [Controls](https://ascmearc.com/wiki/controls.html) page lists the keys, and in
  the game `?` shows them as you have bound them. Every key you play with can be rebound; the
  menus' own keys are fixed.
- **Everything else** is in the [wiki](https://ascmearc.com/wiki/): races, classes,
  creatures, spells, crafting, and every number the game keeps to itself.

## For developers

Ascmearc is written in Rust. The simulation lives in `ascmearc-simulation` (plain Rust,
deterministic, no engine); the game draws it with the project's own small engine (the
`ascmearc-engine` seam and its crates for the renderer, the sound, and the host: winit + wgpu).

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
cargo run --release -p ascmearc-app                       # play
cargo test --workspace                                   # tests
cargo dev --scale 1 --capture shot.png                    # with the test world: render offscreen, save a screenshot
cargo dev --scenario depths --character dwarf,warrior   # start as a dwarf in the test world
cargo dev-cli dump --scenario showcase --actions "move:N move:N" --layers view
```

Feature work changes the wiki, the spec, and the developer notes, not this file.

### Install a specific version from source

To play a locked release from source, install it with `cargo install` (a tag picks the version):

```sh
cargo install --git https://github.com/jannef/ascmearc --tag v0.30.0 --locked ascmearc-app
```

- `--locked` uses the release's `Cargo.lock`. Add `ascmearc-cli` after `ascmearc-app` for
  the headless tool too.
- It needs a Rust toolchain of at least 1.100 (`rust-version`); outside the repository,
  `rust-toolchain.toml` does not apply.
- On Linux the game's sound needs ALSA's development files to build (`libasound2-dev` on
  Debian and Ubuntu, `alsa-lib-devel` on Fedora).
- The result is a bare binary in `~/.cargo/bin`, not a macOS `.app`; a local build has no
  quarantine flag, so Gatekeeper does not block it.
- It shares settings and saves with the downloaded game, which use the same data folder. A save
  loads only in the exact version that made it, so a run does not survive an update;
  `--portable DIR` keeps an old version's saves and settings apart.
- `cargo install ascmearc` from crates.io is not offered: the crates are not published.

## License

Copyright © 2026 Janne Lê Forsell.

Ascmearc is free software: you can redistribute it and/or modify it under the terms of the
[GNU General Public License, version 3](LICENSE), as published by the Free Software Foundation.
It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the
implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the license for
details.

Additional terms under section 7(b) of the license, in [`NOTICE`](NOTICE), require the author
attribution ("Ascmearc, Copyright © 2026 Janne Lê Forsell, https://github.com/jannef/ascmearc")
to be preserved:

- **In the material.** Copies and modified versions of the code keep the attribution and the
  notices in their files, together with `NOTICE` and `LICENSE`.
- **In a modified version of the game.** The game's Credits screen is its Appropriate Legal
  Notices: a modified version keeps displaying them, attribution included.
- **Not in other programs' interfaces.** A program that is not based on the game, but uses one
  of its crates (as a library, say), need not display the attribution in its user interface;
  keeping it in the crate's files is enough.

Each GPL crate under `crates/` (and `xtask/`) may be used on its own under these terms, and
carries its own copy of `LICENSE` and `NOTICE`. Seven libraries are under other terms: see "Two
licenses" below.

### Two licenses

Most of Ascmearc is under the GPL as above: the game and its client, the simulation core, the
CLI, the content, the engine, the icon generator, and the developer tools. Seven libraries that
are useful outside the game are instead licensed under either of the
[Apache License, Version 2.0](LICENSE-APACHE) or the [MIT License](LICENSE-MIT), at your option
(`MIT OR Apache-2.0`, the usual terms for Rust libraries):

| Crate | What it is |
|---|---|
| `ascmearc-fi` | Finnish nominal inflection by Kotus class: cases, numbers, possessive suffixes |
| `ascmearc-floors` | floors of rooms and of caves for a roguelike: regions, corridors, caves, noise, and grid searches |
| `ascmearc-lang` | the message model, templates, and morphology |
| `ascmearc-music` | a score timed and walked into the synthesiser |
| `ascmearc-neural` | small neural networks for sound made as it is heard |
| `ascmearc-score` | ABC 2.1 text to the events a synthesiser plays |
| `ascmearc-synth` | the synthesiser: a sound as numbers in, samples out |

Each carries `LICENSE-MIT`, `LICENSE-APACHE`, and a `NOTICE` (a copy of
[`NOTICE-LIBRARIES`](NOTICE-LIBRARIES)) with its copyright, which the Apache License asks
redistributions to keep. None of them depends on a GPL crate (only some of their tests use the
engine and the game's scores). Contributions to them are taken under the same two licenses. Test
data from elsewhere (`ascmearc-fi`'s Wiktionary tables, `ascmearc-score`'s corpus quoting the ABC
standard) is not under these licenses and is left out of the crates' packages: see each crate's
README, "Test data".

## Credits

The game's Credits screen, on the main menu, shows the notices below.

Music: works in the public domain by Richard Wagner, transcribed by hand from old printed scores
(the editions are named in [`assets/music/README.md`](assets/music/README.md)).

Font: [JuliaMono](https://github.com/cormullion/juliamono) by cormullion, SIL Open Font License 1.1
(`assets/fonts/JuliaMono-OFL.txt`).

Dependencies: Ascmearc is built on wgpu, winit, and several hundred other open-source Rust crates.
Their copyright notices and license texts are in
[`THIRD_PARTY_LICENSES.html`](THIRD_PARTY_LICENSES.html) (generated with `cargo xtask licenses`),
which also ships in every release archive and the web build.
