# Design documents

Designs approved by the owner, one file per topic. Each arrived as a draft PR that added only
its document. It was reviewed in the PR, and merging the PR approved it. Implementation issues
link to the section they build.

What is built is described by the design document (`specification.md`, `spec/`) and `docs/dev/`. These
documents record what was decided and why. The process is in `docs/dev/merging.md`, "Design
documents".

**A built design is deleted** by the PR that finishes building it (`docs/dev/merging.md`
"Design documents"); git keeps it (`git log --all -- docs/design/<name>.md`). A design a comment
or a doc names that is not in this folder is one of those: the game is described by `spec/` and
`docs/dev/`. How far a design's slices have come is tracked in its issues, not here.

## The files

Each file's opening lines give its state: `audio.md`, `class-aristocrat.md`, `class-bard.md`,
`class-berserker.md`, `class-craftsperson.md`, `class-druid.md`, `class-merchant.md`,
`class-priest-paladin.md`, `class-warrior.md`, `class-witch.md`, `class-wizard.md`,
`continuous-world.md`, `fx-eye-candy.md`, `music.md` (the orchestra's notes in
`synth-orchestra/`), `owner-rules-audit.md`, `particles.md`, `piety.md`, `religions.md`,
`tui-client.md`.
