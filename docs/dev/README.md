# Developer notes: the index

`docs/dev/` holds only what the code cannot say: invariants that span modules, the chokepoints a
change must go through, owner decisions, and how-tos. What code does is in its `//!` and `///`
docs, numbers are in `assets/data/`, rules in `spec/`, and history in git
(`merging.md` "One home per fact"). Read the one area file your task touches. Each file stays
under 400 lines (`cargo xtask hygiene`); a new file adds its line here.

## Working on the project

- [merging.md](merging.md): the merging playbook: CI scope, generated files, hot registries, one home per fact, saves pinned, random streams, designs
- [cli.md](cli.md): the CLI reference: game flags, `ascmearc-cli`, the xtask commands, replays, dumps, action text
- [golden.md](golden.md): golden screenshots and the engine's drawing tests (local, not in CI), clips and captures on a PR
- [releases.md](releases.md): cutting a release, licensing, minimum Rust, `no_std`, the web build, logs
- [wiki.md](wiki.md): building the player wiki: pages, generated tables, worked examples
- [balance.md](balance.md): the balance probes, a local report off CI
- [optimizations.md](optimizations.md): performance changes tried and rejected, and measurement lessons

## The engine and the app

- [client.md](client.md): the client, the engine's seam, the hosts, threads, the web
- [rendering.md](rendering.md): what is drawn and how, the effects direction, what was dropped
- [audio.md](audio.md): sound effects as the game uses them
- [voice-training.md](voice-training.md): the singer's numbers fitted to recordings: the plan, the split, the score, the results
- [music.md](music.md): the ABC scores, the decisions where the standard leaves room, the player
- [localization.md](localization.md): messages, language-neutral text, registers, Finnish rulings
- [screens.md](screens.md): the screen stack, fixed keys, dialogs, screen snapshots
- [settings.md](settings.md): settings and key bindings
- [saves.md](saves.md): saves, permadeath, storage
- [mods.md](mods.md): desktop mods
- [content.md](content.md): TOML content, the loader's checks, level files and legends
- [campaign.md](campaign.md): campaigns and a run's campaign

## The game (mirrors `spec/09`–`12`)

- [mapgen.md](mapgen.md): random streams, generators, vaults, the seamless rules; the generators as GIFs in [mapgen-gifs/](mapgen-gifs/README.md)
- [overworld.md](overworld.md): chunks, squares, locations
- [world.md](world.md): time, senses, fixtures, rooms, towers, graves, fire, the sky
- [combat.md](combat.md): blows, missiles, weapon skills, wounds, surprise
- [items.md](items.md): objects, equipment, magic items, enchanting, crafting, shops
- [character.md](character.md): creation, stats, statuses, progression, faith
- [magic.md](magic.md): mana, spells, resources, prayer
- [creatures.md](creatures.md): the AI, factions, allies, NPCs, quests, encounters
