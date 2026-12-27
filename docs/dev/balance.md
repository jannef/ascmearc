# Balance probes

`cargo xtask balance` is a local sanity check: named scenarios run over many seeds, each measured
as one number and compared with the range it is expected in. It answers "did something insane
happen as a side effect?" (a kobold that never beats a rat, a thief noticed every time in the
dark), not "is this rule right?", which is a test's job. Statistics over random draws are never
tests (`ops/agents/rules.md` "What a test is"); they are probes.

**It is off CI.** CI never runs it and `cargo test` never runs a probe; `cargo test -p xtask`
checks only its bookkeeping (every probe has one range, each range runs low to high).

## Running it

```sh
cargo run --release -p xtask -- balance              # every probe, seeds 1 to 200
cargo run --release -p xtask -- balance --seeds 50   # quicker, noisier
cargo run --release -p xtask -- balance --only stealth_dark
cargo run --release -p xtask -- balance --strict     # exit 1 if any probe is outside its range
```

The release build is several times faster; the full run takes a few minutes. Run it now and
then, and after a change to combat, stealth, learning, or creature data, and compare its table
with the one on the PR that last moved a range. Each row gives the probe's id, `n` (the seeds
whose run counted), the value, the range, and a flag (`LOW`, `HIGH`, `NONE`). It exits 0 unless
`--strict`: it is a report, not a gate.

The seeds are fixed and core is deterministic, so a commit always gives the same table. With 200
seeds a percentage near 50 is within about ±7 points of its true value 19 times in 20, so a
range is never narrower than that.

## Duels: what a change of creatures does to a fight

```sh
cargo run --release -p xtask -- balance duel orc_captain=orc+captain --creatures DIR
```

A table for a PR, with no range: each creature's numbers, how often it beats the other of its pair,
and how a warrior of its level fares against it. `--as human,wizard:magic_missile` puts a starting
character in the warrior's place, with the spell they cast while their mana lasts; `--from 10` has
them start that many cells off (6 without it), for a caster. `--creatures DIR`
adds creature files the game no longer has (the old entries), and `--content-dir DIR` reads another
`assets/`, for the numbers before a change that is not to one entry. The warrior is `KITS` of
`xtask/src/balance/keeper.rs`: after a change there (#4450 gave them more stat points from level 25),
tables from before it no longer compare, so measure the old entry again too.

`duel --levels 10,20,40,60 shopkeeper hound` is the table for what rises with the player: each
raised for a player of every level given, against a warrior of that level.

## The probes

The code is `xtask/src/balance/`, one module per kind (stealth, fights, the invisible chase,
swimming, hunger, reading, special rooms, fixtures, learning, items, growth, skills, school
skills, tower folk, loot, tables, the everyday classes, noises, snow, shopkeepers); each probe's doc comment
says what it plays and measures, and `xtask/src/balance/ranges.toml` holds the ranges and where
each came from. Many are the statistical halves of rules whose tests now check one rigged draw.

A probe drives the game as a player would, through core's public API: `World::start_run` on
fixture levels added to the built-in content (`rig.rs`), action text and dev actions, and, for
what no action sets (a Stealth score, worn magic gear, a faction), the actors edited in the
state's JSON and loaded back with `World::from_state`. Nothing in the game is reshaped for it.

## Adding a probe

1. Write it in the module of its kind (or a new one, listed in `all()` in `mod.rs`): a `Probe`
   with an id, a unit, and a `sample` that runs one seed and returns `Some(0.0 or 1.0)` for a
   percent, `Some(turns)` for a count, or `None` when that run does not count. Set the state up
   directly (dev actions, a fixture level), never by playing through to it.
2. Give it a range in `ranges.toml`, with `from`: a design target where one exists (about ±15
   points around it in the middle, narrower near 0 and 100), else today's value over 200 seeds
   and a band wide enough for the scatter, but not so wide that a doubled or halved number
   passes. Say which.
3. Run it, and paste its rows in the PR.

**A range moves only on purpose**: a PR that changes a probe's number by design changes its range
in the same PR and says why.
