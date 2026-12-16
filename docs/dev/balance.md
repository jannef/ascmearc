# Balance probes

`cargo xtask balance` is a local sanity check for the game's balance: named scenarios run over
many seeds, each measured as one number and compared with the range it is expected in. It
answers "did something insane happen as a side effect?" (a kobold that never beats a rat any
more, a thief noticed every time in the dark), not "is this rule right?", which is a test's job
(`ops/agents/rules.md` "What a test is": statistics over random draws are never tests).

**It is off CI.** CI never runs it, and `cargo test` never runs a probe: CI runs only the xtask
commands its workflow names, and this is not one. CI builds and lints xtask, so the tool keeps
compiling, and `cargo test -p xtask` checks only its bookkeeping (every probe has one range,
each range runs low to high, the flag and the exit code).

## Running it

```sh
cargo run --release -p xtask -- balance              # every probe, seeds 1 to 200
cargo run --release -p xtask -- balance --seeds 50   # seeds 1 to 50: quicker, noisier
cargo run --release -p xtask -- balance --only stealth_dark
cargo run --release -p xtask -- balance --strict     # exit 1 if any probe is outside its range
```

`cargo xtask balance` works too, but the release build is several times faster: the full run
takes a few minutes. Run it every now and then, and after a change to combat, stealth,
learning, or creature data, and compare its table with the one on the PR that last moved a range.

The output is a table, one row per probe: its id, `n` (the seeds whose run counted: a fight still
going after 300 turns, or an approach that never arrived, does not count), the measured value (`%`
or `t` turns), the expected range, and a flag: `LOW` or `HIGH` outside the range, `NONE` when no
run counted. It exits 0 whatever it measures, unless `--strict` is given: it is a report, not a
gate.

The seeds are fixed (1 to N), and core is deterministic, so the same commit gives the same table.
A sample is not a precise number: with 200 seeds a percentage near 50 is within about ±7 points
of its true value 19 times in 20, so a range is never narrower than that.

## The probes

The code is `xtask/src/balance/`, the expected ranges `xtask/src/balance/ranges.toml`.

- **Stealth** (`stealth.rs`): the approach of `docs/design/stealth.md` §2: a human thief 8 cells
  from a creature standing still walks straight at it; measured is how often they stand beside
  it unnoticed. The rows are §8's situations (dark, busy, dim, lit, hooded and open lantern, a
  kobold's torch, a skeleton), each at §8's three columns (the level-1 thief as rolled, Stealth
  100, Stealth 200), and the lit room with three gear kits (mid, late, and the item-level-40
  ceiling). In the busy row a goblin on the player's side fights the watcher, both with hit
  points past any blow, so it holds the watcher's attention and neither dies. The thief has no
  Skulk, as §8's figures don't, so §8's targets are the ranges.
- **Fights** (`fight.rs`): a kobold against a giant rat of the arena's pack (the player walled
  off), a level-5 warrior against an orc warrior, and a level-1 ranger shooting at a goblin
  coming from 8 cells: who wins, and the turns a win takes. And a level-1 berserker against an
  orc warrior, never choosing to rage: how often a big hit sets the rage loose before the fight
  ends (the rage design §4, `data/rules/rage.toml`). And a level-5 warrior with nothing worn or wielded
  against an orc warrior at Unarmed 0, 50, and 90: the turns a win takes (the bare-hand die,
  #3011).
- **The invisible chase** (`chase.rs`): `docs/design/stealth.md` §2's chase in the dark room: a
  level-1 thief or warrior beside a goblin or a kobold that hunts them turns invisible, walks
  away 18 turns and stands still 6, past harm: how often the creature strikes at them at least
  once, and how often it ends lost (hunting nothing, 3 or more cells away).
- **Swimming** (`swim.rs`): a level-1 human warrior in deep water (a pool of its own) takes one
  stroke: how often it is made, untrained, with Swim 50, and with Swim 50 Burdened by rocks.
- **Hunger** (`hunger.rs`): `docs/design/body-mass.md` §5's reference mix, played by a level-1
  warrior as rolled on a lit track of its own (per 20 actions: 5 blows at a training dummy, 12
  steps and a stroke in deep water round the track, 2 waits): the actions from the start of a
  run to Hungry, a human and a halfling, and the actions a loaf of bread's nutrition feeds a
  human. A run takes thousands of actions: `--only hunger --seeds 20` is a quick look.
- **Reading** (`decipher.rs`): a level-1 human warrior and wizard, as rolled, read a scroll of
  haste (level 11): how often they make it out.
- **Special rooms** (`special_rooms.rs`): a generated Dēopgang floor, a branch on the shared odds
  (`data/room_effects.toml`: about three levels in five), its rooms floors and its caves floors:
  how often it has a special room.

  These four were recovered from tests that the first ten areas of #2931 dropped before this
  tool existed (the later areas moved theirs here directly); each range's `from` names the old
  test and the PR that dropped it.
- **Fixtures** (`fixtures.rs`): a level-1 human warrior one step from a fixture, each on a small
  lit level of its own: how often a step onto a collapsed floor's cracks gives way, a step into
  an unstable room warps them, a kick breaks a closed door, and a prayer at an old altar spends
  it (a prayer that blew it apart, or cut short, does not count).
- **Learning** (`study.rs`): a level-1 wizard studies the grimoire of Sleep (level 6): how often
  they learn it.
- **Items** (`items.rs`): shares of what each seed's own streams make, 200 draws a seed: magic
  and rare floor finds at item levels 1, 4, 8, and 12 that are cursed; floor finds that may be
  of another material made of their own (item levels 1 and 5); a creature's drop purse holding a
  gem (item levels 1 and 8); rings and weapons found set with a gem (item level 5); a skeleton
  warrior's rolled arms of bronze, its tribe's material. The rules are core's `world/items`
  tests (#2931 moved these here from them).
- **Growth** (`growth.rs`, #3358): a human warrior, thief, and two wizards grown from level 1 to 45 on
  a model of play, no run played: `32 × L^1.33` blows a level against foes of level L, 3 in 5
  hits; the fighter's long blades and Sword and board take every blow, the thief's Stealth a
  sneak a blow and daggers every other, the wizard's Spellcraft a cast every fifth and Sniper a
  ray every tenth, and a second wizard's (the mage's) Spellcraft and Magic missile a cast every
  fifth (#3359: a spell's `cast_marks` a cast, no grimoire read); marks by the rules (a regular
  skill's chance, a weapon's earned marks at its `worth`), and at each level-up one roll on the second skill and the rest on the first (core's
  `skill_roll` and `Trained::grow`). Measured: each skill's value at levels 5, 10, 25, and 45, and
  the first skill's mean ladder step over levels 1–10, 11–25, and 26–45. Main before #3358 (the
  automatic roll) is in that PR's table.
- **Skills** (`skills.rs`): the Thornwood's ranger (the `forest` scenario) forages once where
  they start: how often it finds food (a forage cut short does not count).
- **School skills** (`school.rs`): the spell difficulty design §9's character A, a level-1
  wizard with Spellcraft 17, casts Fireball (how often the cast's check is made: no miscast or
  fizzle) and studies its grimoire (how often they learn it), each with Evocation 17 and without
  it: the cost of lacking a school's bonus; and, without Evocation, Spark (difficulty 9): a first
  spell miscast rarely where Fireball, ten points harder, is miscast often.
- **Tower folk** (`folk.rs`): Drȳtorr's two trap floors made for a run: how often all four of the
  folk made for the tower (gargoyle, loam man, mannikin, ward stone) are among their creatures
  (`docs/dev/towers.md` "A tower's household"; #2931 moved it here from a test).
- **Loot** (`loot.rs`; #2931 moved them here from core's loot tests, which check each rule on
  rigged draws): over 50 finds a seed, made by core's public loot steps: how often a rare find
  of item level 40 is a unique of the drop pool (with no finder, and one of +100 % `unique`),
  how often a floor find of item level 4 is normal, magic, or rare, a magic find has two
  affixes, a rare find rolls three or six and keeps three or more once trimmed (at item levels
  1, 8, 32, and 40), a find's item level explodes, two finds of +25 % quantity are three, a long
  sword and a stack of arrows of item level 20 are made finer, a spell scroll is its grimoire,
  and a chest's purse holds more coins for a finder of +40 % coins.
- **Tables** (`tables.rs`, `sound.rs`; #2931 likewise): the barrow's danger draws at danger 5
  (a type not of its own folk, one out of depth, a dread one), creature gear (an orc warrior's
  racial weapon, an orc archer's arrows, a duergar crossbowman's crossbow and bolts), a year's
  weather blocks (clear, heavy rain, a change, a change of more than one step), the mean
  temperature of Frostmere and Emberheat, new characters (a dwarf's Jewelcraft, a merchant's
  and a half-elf's Bluff, a score of 8 or less, of 16 or more), an aristocrat's rapier being
  magic, and the game's sounds with a noise drawn every sample held to themselves at 44.1 and
  96 kHz (`docs/design/audio.md` §8.2).
- **The everyday classes** (`classes.rs`; #2931 moved them from core's `world/classes` tests):
  a merchant in Cēaptūn puts 1000 gold with Factor Wulfrun for a year (51 weeks): its mean growth
  and how often the year loses, with no quest done and with every quest done (the largest weekly
  bonus); and an aristocrat rising from level 1 to 60 a level at a time: the share
  of level-ups whose stipend puts a find by, plain and with Landed noble (`data/rules/
  invest.toml` and `stipend.toml` give the targets).
- **Noises** (`noise.rs`; #2931 moved them here from `ascmearc-synth`'s tests, which hold each
  noise to its formula): a one-layer sound rendered through the synthesiser's voice at 48 kHz,
  each seed's noise its own, measured in decibels (`dB`, the mean over the seeds). Pink's and
  brown's level against a sine over four seconds, and brown's over its first 30 ms (its filter is
  run in first: a cold start would read about 10 dB down); the farthest octave from 160 Hz to
  10 kHz off pink's flat line and brown's fall of 3 dB an octave; the farthest of a clocked
  white and the two shift registers at three clocks against a sine; white heard (20 Hz to
  20 kHz) at 44.1 and 96 kHz against 48 kHz; and the peak (of full scale) of a resonant
  low-pass swept sixty times a second over the whole range. The voice's DC blocker and band top
  are in every measure (the tests held the bare layers), so brown reads about 6 dB under a sine.
  These run no game: nothing of the content is read.
- **Snow** (`snow.rs`): the snow on open ground at noon on eight dates of a winter (Darkening 15
  to Greenleaf 1, `docs/design/snow.md` §3's table), in cm: each seed's weather from the season's
  start through the model's own tick (`snow::tick`, `weather::snowfall`), as the game reckons the
  pack. These run no level: only the climate is read.

A probe drives the game as a player would, through core's public API: `World::start_run` on
fixture levels added to the built-in content (`rig.rs`), action text and dev actions
(`summon:`, `wish:`, `xp:`, `levelup:auto`), and, for what no action sets (a Stealth score, worn
magic gear, a creature's faction), the actors edited in the state's JSON and loaded back with
`World::from_state`. Nothing in the game is reshaped for it.

## Adding a probe

1. Write it in the module of its kind (or a new one, listed in `all()` in `mod.rs`): a `Probe`
   with an id, a unit, and a `sample` that runs one seed and returns `Some(0.0 or 1.0)` for a
   percent, `Some(turns)` for a count, or `None` when that run does not count. Set the state up
   directly (dev actions, a fixture level), never by playing through to it.
2. Give it a range in `ranges.toml`, with `from`: a design target where one exists (a band of
   about ±15 points around it in the middle, narrower near 0 and 100), else today's value over
   200 seeds and a band wide enough for the seeds' scatter and small tuning, but not so wide that
   a doubled or halved number passes. Say which.
3. Run it, and paste its rows in the PR.

A range moves only on purpose: a PR that changes a probe's number by design changes its range in
the same PR and says why.
