# Creatures that need not listen: hearing on a task (#3272)

A performance trial for 0.29.0 (the owner, 2026-12-12). The issue's idea was that a creature
busy with a task (hunting, patrolling, fleeing) need not look around fully every turn. The
first draft of this design measured that look at **1.9 % of a `walk` turn and 2.8 % of a
`delf` turn**: not worth a change in play. Hearing was **50.8 % of a `delf` turn** (both
measured: `perf`, Linux, main `05d00cd9a`). The owner then asked whether the same idea can make
hearing cheaper: for example, a creature already hunting the player need not listen.

This design splits the hearing cost by who listens and to whom (§1). It compares four ways to
skip listeners, each on top of #3355, the behaviour-preserving work (§2, §3), and recommends one
(§5).

**In short:** in `delf`, the cost is not hunters listening. **91 % of the per-listener hearing
cost is creatures listening to the footsteps of their own side** (kobolds to kobolds and rats),
and 69 % of it comes from creatures that are out searching. They hear a fellow's step they
don't see, go to look at it, and so make more steps for others to chase: 7,032 of a `delf`
walk's creature decisions were "go to the noise". Hunter-only options save 0.2–1.6 % of a
`delf` run. **Option F**, "a creature pays no heed to the calm sounds of those not hostile to
it", saves about 22 % of a `delf` run on top of #3355 (computed). It also stops the kobolds'
milling around, which is the real change in play (§4). I recommend F, and dropping the
full-look idea.

## 1. Who listens (measured)

**How it was measured.** On a Mac, release `xtask bench-turns`, main `1c23e5510` with
instrumentation that was never committed. For every listener a noise reached, it records the
listener's state, the maker's relation to it, and the outcome. It times each listener's
`World::hears` (the "does it see the maker" check, the roll, and the guess) with `Instant`. The
shares are of that time. The machine was at load ~8. Counts are exact; time shares are
measured but noisy. Each row is the 400-turn walk without its rest.

The listener's state, as `decide` left it: **hunting** means its last look saw a hostile;
**searching** means not calm and not hunting (it is going to a last-seen cell or a noise);
**calm** means at its post or on its route; **wildlife** means its faction has no enemies (bats,
beetles, deer). It counts as **asleep** when a den's sleeper, and as **ally** when the player's.
The maker is the listener's **target** (the hostile its last look picked), the **player**,
another **hostile**, or a **friend** (not hostile to it: a fellow kobold, a rat, a deer).
**calm/loud** is `SoundKind::calm` (footsteps, doors, a heartbeat, a voice) or not (fighting,
cries, howls, digging).

| share of `World::hears` time (measured) | `delf` | `d-pet` | `crowd` (`delf` + 144 deer) | `arena` |
|---|---|---|---|---|
| listener pairs in the walk | 93,110 | 86,685 | 70,266 | 3,850 |
| searching ← friend, calm | **64.6 %** | 65.0 % | 34.1 % | 5.8 % |
| calm ← friend, calm | 22.7 % | 22.3 % | 16.1 % | 7.6 % |
| wildlife ← friend, calm | 0.6 % | 0.8 % | 29.7 % | 8.1 % |
| hunting ← friend, calm | 3.5 % | 4.0 % | 3.6 % | 35.5 % |
| **all ← friend, calm** (awake creatures) | **91.4 %** | **92.1 %** | **83.5 %** | **57.0 %** |
| any ← friend, loud (fights, cries) | 7.2 % | 4.7 % | 11.3 % | 11.1 % |
| hunting, all makers | 6.7 % | 5.2 % | 6.2 % | 74.9 % |
| hunting ← its own target | 0.8 % | 0.4 % | 0.6 % | 11.6 % |
| wildlife and allies, all makers | 0.6 % | 2.8 % | 40.4 % | 10.7 % |
| player, asleep | 0.2 % | 0.5 % | 0.2 % | 0.6 % |
| `hears` as a share of `spread_noise` | 64 % | 62 % | 76 % | 31 % |

What a heard noise led to, at the listener's next action (measured, `delf` walk): 18,486
actions had only noises whose maker the creature saw, which change nothing. 7,032 went to look
at an unseen noise. 82 threw unseen noises away because the look saw a hostile, and 177 were
wildlife's, which don't go to look.

What this shows:

- **Who listens in `delf` is the kobold band, not hunters or wildlife.** Bats and beetles are
  0.6 % of the pairs. Hunters are 16 % of the pairs and 6.7 % of the time, because most of what
  they hear they see, and a seen maker is the cheap path.
- **The cost is kobolds hearing kobolds (and rats).** A step's listeners are mostly its maker's
  own side. Each one works out whether it sees the maker (light and a line of sight). If it
  doesn't, it rolls, places the sound, and goes to look. "Newest knowledge wins"
  (`ai.rs::decide`), so a kobold that just lost the player swaps the player's last-seen cell for
  a fellow's footstep.
- `walk` hears little: 973 pairs in 400 turns, 5.3 ms in all, 99 % of it wildlife.

**On top of #3355** (fhear, `valgrind --tool=callgrind`, Linux; posted on #3272): after #3355,
`delf` is 12.80 G instructions, and `spread_noise` is 4.42 G of them. That is 2.44 G of maker
checks, 0.64 G of guesses (both inside `hears`), and 1.57 G of spreading the sound (the
`noise::hearers` Dijkstra, one per noise, which no option here touches). Below, an option's
saving is its share of `hears` time (above, on main) times `hears`' 3.08 G after #3355
(**computed**). This assumes #3355 cheapened every pair alike; it cheapens the maker check, which
every kind of pair makes.

## 2. The options

Each is one plain test, in `World::spread_noise`'s listener loop (`world/turn/hearing.rs`), of
state core already has. A skipped listener hears nothing of that noise, as if it had failed its
check. There is no event or callback machinery. The player and sleepers always listen.

| | a creature skips a noise when | `delf` saving (computed, on top of #3355) | `crowd` `hears` skipped | new state |
|---|---|---|---|---|
| **T** | it is hunting and the noise's maker is its target | 0.8 % × 3.08 G ≈ 0.02 G, **0.2 %** | 0.6 % | the target's id in `Mind` |
| **H** | it is hunting (all noise between its looks) | 6.7 % × 3.08 G ≈ 0.21 G, **1.6 %** | 6.2 % | a "hunting" bit in `Mind` |
| **W** | it cannot act on any noise: its faction has no enemies (wildlife), or it is an ally | 0.6 % × 3.08 G ≈ 0.02 G, **0.1 %** | 40.4 % | none |
| **F** | the maker is a creature not hostile to it, and the sound is calm (`SoundKind::calm`) | 91.4 % × 3.08 G ≈ 2.8 G, **≈ 22 %** | 83.5 % | none |

Notes:

- **T and H need new state.** Today `decide` keeps only `Mind::last_seen`, a cell. Whether the
  last look saw anyone, and whom, is not stored, so each adds a field to the saved, hashed mind.
- **A hunter already ignores what it hears.** `decide` throws its heard list away whenever the
  look sees a hostile; that happened for 82 of 7,291 actions with unseen noises in `delf`
  (measured). So H changes almost nothing in play, and it saves almost nothing either.
- **W** is worth something only in crowds of wildlife. 18,567 deer pairs were 40 % of `crowd`'s
  `hears` time (measured), but F covers most of it already (wildlife ← friend, calm: 29.7 %).
- **Measured turn times** (Mac, load ~8, one run each, release; each option prototyped behind an
  environment switch; a skipped listener changes the simulation, so the runs diverge):

  | avg ms a turn | main | T | H | W | F |
  |---|---|---|---|---|---|
  | `delf` | 1.705 | 1.679 | 1.748 | 1.736 | 0.939 (182 turns, see §6) |
  | `crowd` | 3.985 | 4.509 (188 turns) | 4.356 (188 turns) | 3.425 | 2.259 |
  | `d-pet` | 2.211 | 2.182 | 2.220 | 2.151 | 1.508 |
  | `arena` | 0.184 | 0.179 | 0.212 | 0.189 | 0.179 |

  T, H, and W are within these runs' noise on `delf` and `d-pet`. F is about 30–45 % off a turn
  on main, before #3355; on top of #3355 the share it can take is the computed 22 % above.

## 3. Option F in detail

The rule, for the spec (`spec/04-perception.md` "Hearing"): **creatures pay no heed to the calm
sounds (footsteps, doors, voices) of those not hostile to them.** In code, the listener loop
skips listener `r.id` when all of these hold:

- it is a creature, and not asleep (a den's sleepers wake as today, `den.rs::wakes_to`);
- the noise has a maker, and the maker is a creature (the player's noises are heard as today, so
  Stealth, Quiet, and Sneak's training don't move);
- `noise.kind.calm()` (`noise.rs::SoundKind::calm`: footsteps, a door opened or closed, a
  heartbeat, a voice);
- `!notice::hostile(state, content, listener, maker)`: the same stance every look uses, read at
  the time of the noise (a faction turned by a quarrel counts at once).

It is one function of about 10 lines (guessed) in `hearing.rs`, with no new field, number, or
data. The maker check that #3355 made cheaper still runs for every listener it doesn't skip.

## 4. What changes in play

| change | how much (measured where said) | who notices |
|---|---|---|
| A creature no longer goes to look at its own side's unseen steps, doors, or mutters | `delf` walk: "went to the noise" 7,032 actions on main, 42 with F (runs diverge) | the player: a cave's band stops milling after each other's footsteps |
| A creature that lost the player keeps going to the player's last-seen cell instead of swapping it for a fellow's step ("newest knowledge wins" now only picks the player's or a foe's noises) | not counted separately | the player: a pack follows them more steadily |
| Rests in a populated cave are cut short less often by creatures wandering into view | `d-pet`: the rest ran the whole night (7,776 turns, 312 ms), against 8 turns on main | the player |
| Kept as today: fights and cries (not calm) still draw a creature's own side; foes' footsteps (kobolds and goblins) are still heard; the player's every noise is heard; sleepers wake to anything loud enough | – | – |
| Spec wording: "who made it, never" stays true for the roll. A creature skips a friend's calm sound without being told who made it, and nothing it does reveals the maker | – | – |
| Determinism | kept: a pure test of the state; hearing draws are keyed per pair (`hear/<listener>/<maker>`), so a skipped draw moves no other stream; no `HashMap` iterated | replays recorded before don't verify (saves are pinned to the version) |

Not a change: hunting, fleeing, allies, and wildlife go on as today for the noises F keeps.

## 5. Recommendation

| option | recommendation |
|---|---|
| **F**: creatures ignore the calm sounds of those not hostile to them | **Build it**, one PR after #3355 merges, under the gate below. It is the one option whose saving clearly stands out: ≈ 22 % of a `delf` run on top of #3355 (computed), against ≤ 1.6 % for the hunter-only options. It adds no state. Its change in play reads as a fix: a band stops chasing its own footsteps. |
| T, H | Don't build. The saving is 0.2 % and 1.6 % of `delf` (computed), the gain is under the rows' noise, and each adds a field to `Mind`. |
| W | Don't build. It saves something only in wildlife crowds, and F covers most of that. It would also stop wildlife's missed checks training the player's Sneak. |
| The first draft's full look (a cheap target check, `[hunt] look_every`) | Drop it, and log it in `docs/dev/optimizations.md` as measured and not worth it: 1.9–2.8 % of a turn. |

**Gate for F** (`ops/agents/rules.md` "Performance PRs"): `valgrind --tool=callgrind` on Linux,
under the measurement lock, `bench-turns delf` and `crowd`, comparing main (with #3355) against
the branch. Because F changes the simulation, the deciding number is **`spread_noise`
instructions per noise made**, which stays comparable when the runs diverge. Next to it go the
run's instructions per turn, and timed `bench-turns walk delf d-pet arena fight` (5 runs each,
alternated).

- **Passes:** `spread_noise` per noise at least 40 % lower on `delf`, and no row's average turn
  worse than its spread.
- **Otherwise:** closed and logged.

**Tests first** (`world/turn/hearing_check_tests.rs`, one rule each):

1. A kobold that doesn't see a fellow kobold's step neither hears it nor goes to look.
2. It still hears an unseen step of the player's, and goes to look.
3. It still hears an unseen fellow's fighting, and goes to look.
4. It still hears an unseen goblin's step (factions hostile to each other).
5. A den's sleeper still wakes to a fellow's step loud enough to wake it.

Also: a `replay --create`/`--verify` pair. In the same PR, the spec line (§3), `wiki/src/hearing.md`
and `wiki/src/creature-behaviour.md` (what creatures go to look at), and `docs/dev/hearing.md`
"The hearing check".

## 6. Not verified

- The time shares (§1) are from `Instant` on a Mac at load ~8, on main before #3355. The ≈ 22 %
  is computed from them and from #3355's callgrind totals. It assumes the skipped pairs cost what
  the kept ones do after #3355. The gate measures it.
- With F, the `delf` walk took only 182 turns in its 8,000 tries, against 400 on main, and the
  `crowd` walk with T or H took 188. Why was not checked. It may be the walk stalling among
  creatures that now stay on the player, or a level gained from kills. These rows' turn times
  are therefore over fewer turns.
- The `crowd` row is a local harness (`delf` and 12 `summon:deer@…:12` around the player) and is
  not committed.
- `noise::hearers` (1.57 G after #3355) is per noise, and no option here touches it. Skipping a
  whole noise when no one who could care is in reach was not designed.
