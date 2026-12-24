# Ascmearc design — 8. Architecture, time, determinism

Part of the design document; the index is [`specification.md`](../specification.md).

## Architecture

- The core is plain Rust: no engine, no platform I/O in the rules, no wall-clock time. It takes its content as input.
- The app does rendering, input, UI, effects, and platform work.
- A headless CLI on top of the core scripts, dumps, and verifies runs.
- Presentation reads the per-turn perception snapshot, never the true level, with the exceptions of [`04-perception.md`](04-perception.md) "The perception snapshot".
- A turn runs: the player acts; the other actors act in time order until the player may act again; the environment updates; perception; presentation events.
- Gameplay never waits for animations, and never depends on frame rate, animation, or visual randomness.
- Keep modules small with clear responsibilities. No speculative abstractions, no premature optimization.

## Time and speed

- World time is whole seconds on a calendar of 12 months of 30 days. All arithmetic is integer.
- Every action has an energy cost in data; 1000 is normal and takes 6 s at normal speed.
- An overworld step instead takes the terrain's travel time.
- The actor's speed scales every action's time. Burden, Bloated, and statuses raise the price of every action in one place.
- An attack is priced as it begins: what it changes affects only the next attack.
- An energy scheduler runs everyone. Leftover energy carries over, so action counts stay exactly proportional to speed and cost, with no drift.
- Ties go to the player first, then by creation order.
- Creatures on other levels are frozen: returning sets off no burst of actions.
- On a world in chunks, a chunk out of focus is frozen: nothing in it acts or changes, nothing outside writes into it, and when it comes back every moment in it (fires, zones, risings, blood, rot, its spawner, its creatures' stays) is shifted by the time it was away, so it goes on exactly as it was (docs/design/continuous-world.md §5.3). A dense level left keeps the old rule: what came due while away happens on return.
- Speed is hidden from the player everywhere.

## Rest

- The player rests by waiting an hour (the owner: no other length, and no rest until dawn or dusk). It passes turns through the normal pipeline and ends exactly an hour on. It is shown every five minutes, and any key stops it there.
- A rest stops for: a hostile coming close in view (the owner: 5 steps; neutrals and allies never stop it), an attack, a missile or spell nearby, a message that is news, or death.
- Resting heals twice as fast.
- Skipping perception or coarsening far creatures' turns during a rest is an optimization. It never changes when the rest stops or what happens.
- The developer time skip passes no turn, but it is recorded.

## Exploring

- One key walks the player to the nearest ground with something unseen beside it, and on to the next, by what they see and remember alone (the owner, as DCSS's `o`). On the surface it keeps to the square they stand in.
- It only walks and opens unlocked doors: no fighting, no picking up, no step into a known hazard.
- It stops for all a rest stops for, and for a hostile creature coming into view at any distance, a thing seen for the first time, hit points under a share, and a locked door or a hazard on the only way. With nothing left it says so at the stairs, and where only the dark hides the rest it says that instead, and goes round such ground no second time by the same light.

## Dice and events

- Dice in data are `NdS±K` text or a fixed number. A damage roll may sum dice of several sizes.
- The core emits events. The app turns them into motion, particles, missiles, and spell effects.

## Determinism

- The same seed and actions give the same result within a game version. Seeds need not be stable across versions.
- Every random draw comes from a stream keyed by the seed and a label. There is no shared stream: adding or removing one draw moves no other.
- A level depends only on the seed and its id, never on the order levels are visited.
- Each optional layer of generation (traps, loot, chests, gear) draws from its own stream, so the rest of the level is the same with or without it.
- No hash-order iteration and no floating point in core decisions.
- Visual randomness in the app never touches the rules' streams.
- A seed is a number or a word.
