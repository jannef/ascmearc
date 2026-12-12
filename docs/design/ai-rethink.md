# Creatures on a task: a cheap check each turn, a full look on events (#3272)

A performance trial for 0.29.0 (the owner, 2026-12-12). The idea: a creature already busy with
a task (hunting, patrolling, fleeing) does not look around fully every turn. It makes a cheap
check of its task each turn and a full rethink only on an event or after an interval set in
data. This design measures first what the looking-around costs, then answers the issue's
questions, and states the gain and the gate.

**In short:** measured, the full look (`ai.rs::nearest_in_sight`) is **1.9 % of a `walk` turn
and 2.8 % of a `delf` turn**. That is the most the idea can save, and it is under the 5 %
build-to-build swing of these rows (`docs/dev/optimizations.md` "Measurement lessons"). Half
of a `delf` turn goes to **hearing every step** instead (§1). My recommendation is option A
(§8): don't build it, log the measurement, and open a separate issue for the hearing cost. If
the owner wants the trial anyway, §2 to §7 are a single slice with its gate.

## 1. What a turn costs today (measured)

**How it was measured.** On Linux, main `05d00cd9a`, a release `xtask` with line tables and
frame pointers, `perf record -F 1999 -g` around `xtask bench-turns ROW`, one profile per row.
Each share is the share of the samples under `World::apply` whose stack holds the function,
so callers include their callees. World creation is left out. The box was at load ~19, not
under the measurement lock. Shares hold up under load better than timings do, so no timing
from these runs is quoted as a result. Attribution is by function without inlining: a function
inlined into its caller counts as the caller (`stride::idle` and `Search::first_step` do not
show for that reason). The `walk` row's samples include its dusk-to-dawn rest. The `fight`
row's rest is 75 ms, which gave 162 samples: too few to read, so it is left out.

| share of a turn (measured) | `walk` (surface, with its rest) | `delf` (cave floor, full population) |
|---|---|---|
| creatures' turns, all (`creature_turn`) | 20.7 % | 75.9 % |
| deciding (`decide`) | 2.1 % | 16.9 % |
| — **the full look** (`nearest_in_sight`) | **1.9 %** | **2.8 %** |
| — routes and fighting (`fight`, the path searches, the obstacle lists) | ~0 % | ~11 % |
| a step's noise heard (`make_noise_at` → `spread_noise`) | 3.8 % | **50.8 %** |
| — whether each listener sees the noise's maker (`surprise::sight_reaches`) | – | 27.1 % |
| — who is in earshot (`noise::hearers`) | – | 13.0 % |
| — where an unseen noise is placed (`World::guess`) | – | 8.3 % |
| the player's perception (`perceive`) | 56.5 % | 17.6 % |
| `loosen_holds` | 0.8 % | 0.5 % |
| the turn order (`turn_order`) | 1.3 % | 0.2 % |

What this shows:

- On `walk`, `nearest_in_sight` is almost all scan: `LineOfSight::compute` is 0.1 % and
  `notice::forget` 0.1 %. Most creatures there have no hostile within their sight radius, so
  the look ends at the filter (`ai.rs:353-364`) before any line of sight is computed. The issue
  quoted 3.7–4.3 %, measured before the focus set was kept once a turn (#3267, PR #3284).
- On `delf`, the look is 2.8 % and the path searches about 11 %. Hearing is 51 %: every step of
  every creature is a noise, and each listener in earshot works out whether it sees the maker
  with a full line of sight (`hearing.rs::sees_maker` → `sight_reaches`, `surprise.rs:81`).
  That is also creatures looking, but per noise and not per turn. The issue's idea does not
  touch it (§8 C).
- `stride::idle` and `loosen_holds` (the issue's "large in crowds") do not look: one decides a
  coarse turn during a rest, the other ends holds after every action. This design changes
  neither. The 1,008-deer crowd of #3284 was a harness that was never committed, and it was not
  re-run here (§9).

## 2. Which tasks qualify

| task (the AI's state, `ai.rs` module docs) | qualifies? | why |
|---|---|---|
| **Hunting**: it saw a hostile at its last look (step 2, `fight`) | **yes** | The only state where the full look does work the task doesn't need: it looks at every hostile in its radius (`ai.rs:369-393`, a line of sight out to the farthest one it reaches, a noticing check for each one it hasn't noticed) only to pick the nearest again. |
| Patrolling or waiting (calm, step 5) | no | The look is how a calm creature notices the player. With no hostile in radius it already stops at the filter, with no line of sight (§1, `walk`). A cheap check would still have to ask whether a hostile is in radius, which is the same scan. Skipping looks would make sneaking past easier (§6). |
| Searching, listening, returning (`last_seen`, `noise`, `post`) | no | Finding someone is what ends these tasks. And as for a calm creature, the look is cheap when no one is in radius. |
| Fleeing (a status that `flees`: `frightened`, from Fear, Rebuke, Phantasm, a roar, Hound's bay...; `sign_picks.rs::frightened`) | no | The fear overrides the plan after `decide`, so the look is spent for nothing, but it lasts a few turns and its turns don't show in either profile. Skipping `decide` would also skip the mind's updates that the creature needs once the fear wears off. |
| An ally (`ally_plan`) | no | Its own AI, and the player watches it closely. |

## 3. The cheap task check (hunting only)

A hunting creature looks at **its target only**: the same `notice::looks_at` with a line of
sight out to the target's distance, its eyes, and the light on the target's cell, which
refreshes the target's entry in its `noticed` set. That is what the full look does for the
nearest hostile, without the scan, the sort, or the looks at the others. If it sees the
target, it fights it (`fight`, unchanged). If not, it makes the full look on the same action
(§4), so it never acts on a target it no longer sees.

The target is the one its last look found. Today that is not stored (`decide` keeps only
`Mind::last_seen`, a cell), so the check takes the hostile standing on `last_seen`: one
`actor_at` read, and no new field for the target.

## 4. Which events bring a full look

Each is a plain test, on its own action, of state core already has. There is no event bus,
observer, or callback.

| event (the issue's word) | the test, on its own action | state read |
|---|---|---|
| target lost (gone, dead, out of sight, invisible to it) | the cheap check does not see it, or no hostile stands on `last_seen` | `actor_at`, `looks_at` |
| a noise, an ally's shout, a door opening beside it | it heard something since its last action whose maker it did not see (`Heard::seen` false). This is the test `noise_to_look_into` already makes (`ai.rs:310`) | `Actor::heard` |
| hit by someone other than its target | it heard a melee attack (`SoundKind::Fighting`) made beside it (`source` within 1) on a cell other than its target's. An attack's noise is made at the attacker (`fight.rs:1102`), and the attacker never hears its own | `Actor::heard` |
| destination reached | does not apply: the walking tasks don't qualify (§2) | – |
| the interval | it has made `turns` cheap checks in a row (§5) | the new counter |

No "shout" mechanic exists. Cries and voices are noises (`SoundKind::Voice` and the cries'
kinds), and the second row covers them when their maker is unseen. A seen ally's cry doesn't
bring a full look before the interval: the creature saw it, and it is already hunting.

## 5. The interval: one number in data

- `data/rules/tuning.toml`, a new section: `[hunt] look_every = 3`. A hunting creature makes a
  full look on at least every 3rd action. 1 turns the feature off (every action a full look,
  as today), which is the switch the gate compares against.
- **What it adds:** one counter, `Mind::cheap_looks: u8` (cheap checks since the last full
  look; reset by every full look, and by anything that leaves the hunt). It is saved and hashed
  with the mind (skipped when 0), because it decides what happens. Before #3341 `Mind` is 56
  bytes with 3 bytes of padding after `heard_roar` (computed). After #3341 it lives in the rare
  block, and a hunting creature's mind is never calm, so it has a block already. The counter is
  written only while hunting, so it makes no block for a calm creature. The slice asserts
  `size_of::<Mind>()` is unchanged.
- Why 3: at most 2 actions (12 s at normal speed) of not seeing a new nearer foe. With a larger
  number the gain grows slowly (it saves at most (N−1)/N of the look) while the change in play
  grows with it.

## 6. What changes in play, and how much

| change | how much | who notices |
|---|---|---|
| A hunter keeps its target when a nearer hostile comes into view (the companion steps closer, the player steps out from behind it) | up to `look_every − 1` = 2 of its actions, unless that one makes an unseen noise or strikes it (§4) | the player, rarely: they may draw the attack off the companion a turn later |
| Fewer noticing checks against other hidden hostiles while it hunts: one every 3 actions instead of every action | only creatures hunting someone else (the companion, a summon, another faction); the noticing draws are keyed per pair (`notice/<watcher>/<hider>`), so no other stream moves | a sneaking player while their companion fights: they stay unnoticed for longer, and the Stealth `sneak` marks and Spot `sight` marks come less often |
| Whom it sees, how the snapshot is built | none: perception is the player's alone (`perceive.rs`); nothing new is shown or hidden | – |
| Determinism | kept: the counter is in the saved mind, the tests read the creature's own state, and no `HashMap` is iterated | replays recorded before the change don't verify. Saves are pinned to the version, so no shim is needed |

## 7. Expected gain and how the slice proves it

- **The most it can save** (computed from §1): all of `nearest_in_sight`, 2.8 % of a `delf`
  turn and 1.9 % of a `walk` turn. **The likely saving** (guessed): under half of that. On
  `walk` few creatures are hunting at all. On `delf` the cheap check still computes the line of
  sight to the target, which is often the farthest one the full look reached anyway.
- **The gate** (`ops/agents/rules.md` "Performance PRs"): release builds of main and the branch,
  alternated, on Linux under the measurement lock, 5 runs each of `bench-turns walk delf arena
  fight`. Because a gain this size is under the rows' 5 % swing, the gate's deciding number is
  `valgrind --tool=callgrind` instruction counts for `delf` and `arena`, which are exact.
  - **Passes:** `delf` or `arena` at least 2 % fewer instructions, and no row's average turn
    worse than its spread.
  - **Otherwise:** the PR is closed and logged in `docs/dev/optimizations.md`.
- **Tests first**, one rule each, in `world/creatures/ai_tests.rs`:
  1. A hunter keeps its target when a nearer hostile appears, until the interval.
  2. It looks fully on the action its target is lost.
  3. An unseen noise brings a full look.
  4. A blow from beside it, not from its target, brings a full look.
  5. `look_every = 1` behaves as today.

  Also: a `replay --create`/`--verify` pair, and the `size_of::<Mind>()` check.
- **Size** (guessed): about 40 lines in `ai.rs`, a `[hunt]` section and one field in the
  tuning loader, the counter in `Mind`.

## 8. Choices for the owner

| option | what | recommendation |
|---|---|---|
| **A** | Don't build it. Record §1 in `docs/dev/optimizations.md` as a measured "not worth it": the look is 1.9–2.8 % of a turn, and the gain would sit under the rows' noise. | **Recommended.** It changes play (§6) for a saving the bench can't show. |
| B | Build §2–§7 as one PR, with the gate of §7 deciding. | Only if the owner wants the trial run anyway, as "to be tried" suggests. Expect it to be closed at the gate. |
| C | Separately from this design: an issue for the hearing cost, 51 % of a `delf` turn (§1): every step's listeners each computing whether they see its maker. Not designed here. | **Recommended alongside A.** It is where creatures' looking actually costs. The issue would start, as this one did, from a profile. |

## 9. Not verified

- Shares were profiled at load ~19, not under the measurement lock. A second round, which
  would have split the `walk` turns from its rest and profiled `arena` and a repeated `fight`,
  was stopped while caccy's queued gates ran. Before any build, the slice re-profiles under the
  lock (or on the Mac, saying so).
- The crowd cases (`stride::idle`, `loosen_holds` with 1,008 deer) were not re-measured: #3284's
  harness was never committed. Neither function is a look, and this design leaves both alone.
- `Mind`'s padding (§5) is computed from the field types, not measured.
