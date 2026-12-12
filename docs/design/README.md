# Design documents

Designs approved by the owner, one file per topic. Each arrived as a draft PR that added only
its document. It was reviewed in the PR, and merging the PR approved it. Implementation issues
link to the section they build.

What is built is described by the design document (`specification.md`, `spec/`) and `docs/dev/`. These
documents record what was decided and why. The process is in `docs/dev/merging.md`, "Design
documents".

**A built design is history.** Its first lines say "Built; this file is history" and name the
design document's sections and `docs/dev/` topics that describe the game now: read those, not the design.
Numbers in a built design may have moved since (for example, `spell-scaling.md` placed Magister
at 45, `witch-and-wizard.md` moved it to 40, and #1263 later removed it with the school skills).
How far a design's slices have come is tracked in its issues, not here.

## Approved, being built

- `piety.md` (#2181): a score per god, deeds by side, favour that waxes and wanes, anger,
  offerings; altars by side (amending `prayer.md`).
- `profane-gifts.md` (#1471): the layer bosses' corpses and the gift table.
- `music.md` (#2304): scores in ABC 2.1 and a performance file, compiled to an event list and
  played by our synthesiser; the *Vorspiel* on the title (builds on `audio.md`).
- `title-scene.md`: the painting behind the main menu (a night skyline in small glyphs), with
  its prototype.

## Built

`adventurers-guild.md`, `affixes-systems.md`, `animated-objects.md`, `background-story.md`,
`bard-jack-of-all-trades.md`, `berserker.md`, `buff-circles.md`, `campaign.md`,
`chests-and-treasure.md`, `combat-progression.md`, `craftsperson.md`, `druid-and-summons.md`,
`enchanting.md`, `fire-transitions.md`, `generic-vaults.md`, `horoscope.md`, `ki-tricks.md`, `localization.md`,
`loot-pipeline.md`, `magic.md`, `miscasts-review.md`, `monster-dread.md`, `no-caster-level.md`,
`overworld-encounters.md`, `paladin-smites.md`, `potions-wave-2.md`, `prayer.md` (partly
superseded by `prayer-streamlined.md`), `priest.md`, `professions.md`, `progression.md`, `ranger-companion.md`, `recipes.md`, `skill-scale.md`, `skill-uses.md`, `special-rooms.md`,
`spell-scaling.md`, `spell-types-and-new-spells.md`, `spells-as-skills.md`, `stat-training.md`,
`surprise-and-sneak-attacks.md`, `talent-ranks.md`, `thief-openings.md`, `wealth.md`,
`witch-and-wizard.md`, `witch-familiar.md`.

## Removed

Built, then taken out of the game by the owner; kept as history.

- `prestige-classes.md` (#819): the prestige classes, the Hunter, and the calling; removed
  2026-11-27 (#2174).
