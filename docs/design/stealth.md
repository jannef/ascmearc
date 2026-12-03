# Ascmearc — Stealth and invisibility: noticing with distance and light, hearing in stages

Design document for the owner's review (#2552, 2026-12-03), written against `origin/main` at
317664e6. Nothing here is built; §9 cuts it into slices. It amends the slipping-past contest of
`surprise-and-sneak-attacks.md` §3.4 (built: `spec/10-combat.md` "Surprise and sneak attacks",
`docs/dev/surprise.md`) and the creature side of "The unseen" (`docs/dev/creatures.md`,
`world/creatures/unseen.rs`). Every number below is data and hidden in the game; the wiki states
it.

**The owner's report** (playtesting, 2026-12-03): *"it is kinda night impossible to get a good
sneak attack off as thief"*; *"invisibility is fucking useless. creatures still chase like it did
nothing"*.

**The owner's direction** (the spine of this design, from the issue):

- Hearing narrows down where an unseen character is, **in stages of success**. The AI needs a
  square: below the hardest stage it gets a random square from {the character's square and its
  adjacent squares}, the narrower the better the success. It (a) swings at the square, which may
  be empty; (b) moving there, it may run into the character by accident.
- **Distance matters**, to hearing and to noticing.
- **Invisibility quiets nothing**: it is not a silence spell.
- **Light on your square hampers stealth by its intensity.**
- **Turning invisible makes you emit no light**: lantern, torch, any light you carry or cast.
- Keep it simple: no new subsystem beyond what these need.

## Contents

1. Summary
2. Today, measured
3. How other games do it (stealth; sneak attacks)
4. Noticing: a check at each look, by distance and light
5. Hearing in stages: the square a creature guesses
6. What the creature does with the square: swing, bump
7. Invisibility: no light, and the unseen blow
8. How often a thief lands sneak dice
9. The data, the wiki, the docs; build slices
10. Rejected, and open questions for the owner

## 1. Summary

| Piece | Today | Proposed |
|---|---|---|
| Being noticed | Instant and certain in any light its eyes see by, at any distance in sight. One contest (slipping past) only when the creature would see you by darkvision alone, once a stalk | A **noticing check at every look** of a creature that hunts no one and could see you: your Dexterity and Stealth, **plus the distance**, **less the light on your cell**, against its Willpower and Spot (§4) |
| Light | Lit enough for its eyes = seen | **Four bands** of how bright your cell is to its eyes: dark, dim, lit, bright; brighter is worse (§4.2) |
| Hearing an unseen source | The exact cell of the noise | A **guessed cell**: exact when the sound reaches it loud, else one of the cell and its 4 neighbours (clear), else one of the cell and its 8 neighbours (faint): the same three volumes the player hears by (§5) |
| The AI on the guess | Goes to the exact cell; strikes only if you stand there | Beside the guess it **swings at it**, even empty ("swings at empty air"); on the way it may **bump into you** and learn your cell (§6) |
| Invisible | No creature sees you; your lantern still lights you | No creature sees you, and **every light of yours goes out** (§7.1) |
| Striking unseen | Sneak dice only if it is not hunting you | Recommended: a blow from someone the target **does not see** is a sneak attack (no initiative check if it was hunting) (§7.2; owner decides) |

What does not change: the initiative check and Surprised, the sneak dice and their sources,
the player's own hearing and markers, noise loudness and how sound travels, Spot and Listen,
the creature roster's numbers.

## 2. Today, measured

**How it was measured.** A temporary core test (not committed) on a fixture: a 28 × 9 stone room
at ambient light 0 ("dark") or 100 ("lit"), a level-1 human thief started with their kit
(`World::start_run`, Random creation picks, so Dexterity and Stealth as rolled: Stealth
2d6+10), one creature summoned awake and hunting no one, seeds 1 to 200 per row. The engine's
own rules throughout: the AI, sight, the slip contest, the initiative check, the blow.

**Approach.** The thief starts 8 cells from a creature standing still, walks straight at it, and
strikes as soon as it is beside them. Counted: was the creature unaware of them at the blow
(`World::unaware`), and did the sneak dice land (unaware and a hit)?

| Room | Thief's light | Kobold (its torch) | Kobold, no torch | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|---|---|
| dark | none | 0 % | 50 % (46 % dice) | 56 % (46 %) | 48 % (40 %) | 30 % (28 %) |
| dark | hooded lantern | 0 % | 59 % (54 %) | 56 % (49 %) | 55 % (45 %) | 28 % (26 %) |
| dark | lantern open | 0 % | 0 % | 0 % | 0 % | 0 % |
| lit (ambient 100) | any | 0 % | 0 % | 0 % | 0 % | 0 % |

So: **in any light the creature's eyes see by, the sneak attack never happens** (no roll at
all); in the dark it is the one slip contest, about a coin flip (a skeleton's Willpower makes it
worse), and **a kobold's own torch lights the thief up**, so the commonest early foe is never
caught unaware. The initiative check could not be counted this way (Surprised ends at the
creature's next action, inside the same turn); it does not change whether the dice land.

**Invisible, stepping away.** The creature beside the thief has seen them (it hunts them); the
thief drinks invisibility and walks away one cell a turn for 24 turns (along the room, then
back), hit points topped up each turn. Seeds 1 to 100; dark and lit rooms gave the same
numbers within noise (light does not matter to a creature that cannot see you), as did the
lantern (open, it still burns while invisible today).

| Creature (speed) | Struck at, at least once, in 24 turns | First swing, mean turn | Swings per 24 turns | Mean distance at the end | Lost (not hunting, 3+ cells away) |
|---|---|---|---|---|---|
| Goblin (1050, faster) | 65–78 % | 4–10 | 1.0–1.7 | 2.2–2.6 | 4–5 % |
| Orc warrior (1000) | 17–21 % | 1–6 | 0.4–0.6 | 2.4–2.6 | 5–6 % |
| Skeleton (1000) | 20–22 % | 1–8 | 0.3–0.6 | 1.7–1.9 | 2–3 % |
| Kobold (900, slower) | 1–4 % | 4–6 | under 0.1 | 6.9–8.1 | 19–38 % |

So: **a creature as fast as you follows you step for step and is never shaken off** (it goes
to the exact cell of every footstep); one faster than you catches up and strikes; only a slower
one falls behind, and even it is lost only a third of the time. The swings are few only because
a walking target is rarely on the cell the creature reaches; stop, and the next swing comes.
That is the owner's "creatures still chase like it did nothing".

## 3. How other games do it

The owner's point: stealth rules are a friction point in tabletop play because everyone assumes
they work like World of Warcraft. Below, briefly, a handful of models, what players expect from
each, and which of those expectations our rules meet or break. From the games as commonly
documented and played; details vary between versions.

### 3.1 Stealth

| Model | How it works | What players expect from it |
|---|---|---|
| **WoW / MMO stealth** | A mode you toggle: you are invisible, slowed, until you attack or are detected. Each enemy has a detection radius, larger in front and for higher-level foes, that you must not walk into; damage breaks it | "I am invisible until I get close or hit something; distance is everything; light and sound do not exist" |
| **D&D 5e** | Hide: Dexterity (Stealth) against each watcher's passive Perception, only where you are not in clear view (cover, darkness); attacking reveals you. Invisible = heavily obscured: you can still be heard, and an attacker must **guess your square** | "Darkness and cover let me hide; one roll decides; invisible people are found by sound and guesswork" |
| **DCSS** | Each turn, every unaware monster in view rolls to notice you against your Stealth (Dexterity, the Stealth skill, armour, size). Sleeping and wandering monsters are the targets. Invisible: monsters that cannot see invisible lose your exact position | "Stealth is a per-turn chance; heavy armour hurts; it pays off over a long approach" |
| **NetHack** | Stealth (an intrinsic) keeps sleepers asleep as you move. A monster that cannot see you invisible attacks where it **thinks** you are: a cell next to you, often wrong ("swings wildly", "strikes at thin air") | "Invisible: they swing at the wrong square" |
| **Brogue** | A stealth range around you (14 cells; halved resting or searching, doubled when you attack); monsters inside it may notice you. Light hardly matters | "Distance is everything; acting loudly gives me away" |
| **Thief (1998), immersive sims** | A light gem (how lit you are) and the noise of your surfaces; guards build suspicion over time through alert stages (suspicious, searching, alerted) | "Shadows hide me; light and loud floors give me away; guards search where they heard me" |
| **Skyrim** | A detection meter: light, distance, line of sight, the sneak skill, and armour weight decide it per moment | "Darker, farther, and better skill = unseen" |

**What our rules meet and break** (this design):

- **Distance** (WoW, Brogue, Skyrim): met. The farther you are, the better your check, so the
  dangerous moments are the last few steps (§4).
- **Light** (Thief, Skyrim, 5e's darkness): met. Your cell's brightness is the second term;
  your own lantern makes you the brightest thing on the level (§4.2).
- **A per-turn chance** (DCSS, Skyrim's meter): met. Each look is a check, so lingering in
  view is a risk that adds up.
- **Invisible = found by sound and guesswork** (5e, NetHack): met. A creature hears you and
  guesses a square near you; it may swing at air (§5, §6).
- **Invisible as "I cannot be found"** (WoW stealth): broken on purpose. Invisibility is not
  silence (the owner); a fighter in mail walking past a keen ear is heard almost to the cell. The
  wiki says so plainly, in the first paragraph of "When you are invisible".
- **A stealth mode** (WoW's toggle, Brogue's old sneaking): not taken. You are as stealthy as
  your skill, light, and distance make you, always; no toggle, no slowed walk.
- **Suspicion building over turns** (immersive sims): not taken (a second state per creature);
  the per-look check gives the same "the longer you linger the worse" feel without it.

### 3.2 Sneak attacks

| Game | What triggers the bonus | How often per fight, realistically | What players expect |
|---|---|---|---|
| **D&D 5e** Sneak Attack | Once per turn, with advantage **or** an ally beside the target; not tied to being hidden | Nearly every turn | "My rogue does sneak damage every round" |
| **D&D 3.5 / Pathfinder 1e** | Target denied its Dexterity (flat-footed, blind, attacked by the unseen) or **flanked** | Every attack while flanking; otherwise the opener | "Get behind it with the fighter and keep stabbing" |
| **Baldur's Gate 1–2** backstab | From stealth or invisibility, from behind: ×2 to ×5 | Once, the opener (then hide again) | "One huge opener" |
| **Neverwinter Nights** | The 3e rule: flanked or flat-footed | Often, with a party | As 3.5 |
| **WoW** rogue openers | Ambush, Cheap Shot, Garrote only from stealth; Vanish to do it again | One opener per fight, two with Vanish | "The opener is the class" |
| **DCSS** stabbing | Sleeping, paralysed, petrified, confused, or unaware ("wandering") targets; large multipliers, best with short blades and the stealth skill | One per target, sometimes the whole kill | "A sleeping monster dies in one stab" |
| **NetHack** | A Rogue's backstab on a **fleeing** monster (extra damage by level) | A few, on the routed | Seldom thought of |
| **Brogue** | Sneak attack on an unaware, sleeping, or paralysed monster: triple damage, always hits (daggers more) | One per target | "Daggers assassinate" |
| **Diablo-likes** | Largely absent: damage bonuses are passive or conditional on status, not on hiding | — | Nothing tied to stealth |

**What triggers ours** (already built, `wiki/src/surprise.md`): a target unaware of you, or
Surprised (it failed the initiative check: lasts to its next action, so a fast thief gets the
second blow too), or Stunned; Bluff's feint makes a foe Surprised; Exploit is a sneak attack
whatever the foe knows (it spends openings); Lurk catches what steps up to you. Flanking was
rejected in the surprise design (decision 6) and stays out: allies are few and this would be a
new subsystem.

So our thief is a **3.5-style rogue without flanking**: the opener when it is unaware, more
when it is flat-footed (Surprised, Stunned, feinted), and Exploit as the cashing-in blow. What
players coming from 5e expect, sneak damage every round, we do not give; what they coming from
DCSS, Brogue, Baldur's Gate, and WoW expect, a reliable opener on an unaware target, is exactly
what §2 shows is missing. §8 sets the target rates.

## 4. Noticing: a check at each look

### 4.1 The rule

A creature that **hunts no one** (no `Mind::last_seen`) and **would see you** by the rules of
sight (light enough for its eyes, or within its darkvision, in line of sight and range; never
while you are invisible to it) makes a **noticing check** at its look, that is, each time it
acts. Its first failure to miss you ends it: it notices you and hunts you as today.

You roll 2d12 plus your **edge**; you stay unnoticed on 11 or more (`[notice] difficulty`). A roll of 2 always fails,
a 24 always succeeds (the 2d12 rules of `check::check`).

| Term of your edge | Value |
|---|---|
| Your Dexterity modifier | as ever |
| Stealth's `hide` benefit (today's `slip`, renamed) | +0 untrained, +8 at 100, +12 at 200 (the shipped curve, unchanged) |
| **Distance**: Chebyshev cells between you, less 1 | +2 a cell, at most +12 (`[notice] per_cell`, `most`) |
| **Light** on your cell, to its eyes (§4.2) | dark +2, dim 0, lit −3, bright −10 |
| Its Willpower modifier and its Spot | subtracted |

- **Per look, not per sighting.** Each action of the creature is a fresh check (its own keyed
  draws, `notice/<you>/<it>` at the time), so a long approach in view is many checks and a
  short one in the dark is few. This is the DCSS model with distance and light added; it is
  also what makes standing in a lit doorway for a minute a bad idea. The alternative, one roll
  per sighting re-rolled at closer bands, is in §10.
- **Unnoticed** is today's "unaware": it does not see you for the AI (no hunt), and your
  blow on it is a sneak attack with the initiative check. It still hears you (§5) and comes to
  look, and at every look it gets its check again.
- **What ends it** is a failed check, or what ends a slip today: you attack it or anything
  while it could see you, or it is hurt. There is no `lasts_turns`: each look decides anew.
- **Only the player** is noticed this way; creatures notice each other at sight, as today
  (§10, symmetry).
- **Training**: each made check marks Stealth on its `sneak` use, as slipping past does now.

This replaces slipping past (`world/combat/slip.rs`) in the same place, `slip::looks_at`, at the
same moment, `ai.rs::nearest_in_sight`. `Mind::missed` and `[slip] lasts_turns` go; nothing
else of the AI changes.

### 4.2 Light on your cell

The light your cell holds **to the creature's eyes** (`sight::light`, the same light the player's
perception computes, its luma against the eye's `threshold`, `vision.toml`) falls into four
bands, given in data as percentages of the eye's threshold:

| Band | Light on your cell (normal eyes, threshold 40) | Edge |
|---|---|---|
| dark | under its threshold (it sees you only by darkvision) | +2 |
| dim | 100 % to under 200 % (40–79) | 0 |
| lit | 200 % to under 400 % (80–159) | −3 |
| bright | 400 % and more (160+) | −10 |

For scale: an open lantern gives its bearer's cell about 218 (bright, to every eye); a torch
about 198; a lit room's ambient 100 is "lit"; the **hooded lantern is hollow** and leaves your
own cell dark, so it is the thief's light. Low-light eyes (threshold 12) find everything a band
or two brighter: a rat sees a thief in a dim room as lit.

### 4.3 What the numbers give (a level-1 human thief, Dexterity +1, Stealth +0, against Willpower and Spot 0)

The chance to be noticed **at one look**, by distance and light (2d12 + edge under 11; a
natural 2 always fails, so never under 1 %):

| Distance | dark | dim | lit | bright |
|---|---|---|---|---|
| 1 (beside) | 15 % | 25 % | 46 % | 90 % |
| 2 | 7 % | 15 % | 31 % | 81 % |
| 3 | 2 % | 7 % | 19 % | 69 % |
| 4 | 1 % | 2 % | 10 % | 54 % |
| 5 | 1 % | 1 % | 4 % | 38 % |
| 6 | 1 % | 1 % | 1 % | 25 % |
| 7 and more | 1 % | 1 % | 1 % | 15 % |

Walking straight at a creature that stands still, one look per step from where it could first
see you (10 cells in light, its darkvision of 5 in the dark) to the look beside you, then your
blow:

| Approach | Stealth 17 (level 1) | Stealth 50 | Stealth 100 | Stealth 200 |
|---|---|---|---|---|
| Dark, no light (or the hood down) | 77 % | 95 % | 97 % | 97 % |
| Dim room | 56 % | 86 % | 93 % | 93 % |
| Lit room (ambient 100) | 25 % | 66 % | 90 % | 93 % |
| Your lantern open (bright) | under 1 % | 5 % | 35 % | 74 % |

(97 % is the ceiling: four or more looks each lost on a natural 2.) A creature with Willpower +5
(the skeleton) takes 5 off every edge; a keen-eyed one with Spot more. A creature that **carries
its own torch** lights you as you close (a kobold's torch makes your cell lit at 3 to 5 cells and
bright at 1 to 2): about 1 % at level 1. That is the light rule as the owner set it; §10 asks
whether the bearer's own light should count.

These are the tuning targets (§8); the numbers live in data and move there. The
calculation is the dice exactly (`check::ways`); the built slice reruns the §2 harness to
confirm it in play, where creatures also move and hear.

## 5. Hearing in stages

### 5.1 The rule

A creature that hears a noise whose source it **does not see** (by the rules of sight, or for
its being invisible to it) no longer learns the exact cell. It guesses a cell, by **how far above
its hearing the sound arrives** (the margin: loudness at its cell less its `hearing`), in the
same three volumes the player hears by (`noise::Volume`, today `faint`, `clear`, `loud`):

| Volume (margin) | The cells it may pick | Odds of the true cell |
|---|---|---|
| **loud** (30 or more: three cells' worth) | the source's cell | 1 in 1 |
| **clear** (10 to 29) | the source's cell and its 4 orthogonal neighbours | 1 in 5 |
| **faint** (under 10) | the source's cell and its 8 neighbours | 1 in 9 |

- **The pick**: one keyed draw (`guess/<it>/<turn>`), even odds among the cells of the set that
  sound passes (never a wall, the cells `noise::rough_place` already walks), but its own cell and
  a cell where it sees someone standing. It does not strike out cells that look empty to it: an
  invisible character's cell always does.
- **Distance** is in the margin: sound loses 10 a cell (14 diagonally), so the farther, the
  wider the guess, and beyond its hearing nothing at all, as today.
- **Stealth** is in the margin too: it quiets your steps (`quiet`), so a trained thief is heard
  faint where a fighter in mail is heard loud. **Invisibility** is not in it (the owner: it
  quiets nothing).
- **Shared with the player's hearing**: the volume bands, today `STEP_LOSS` multiples in code
  (`Volume::of`), move to data (`[heard] loud = 30, clear = 10`), read by both sides. The player's
  markers keep their own blur (up to 2 cells off when faint): the player is shown a ring, the
  AI needs a square.

### 5.2 What it gives

A level-1 thief's step (footsteps 60, Stealth 17 takes about 10 % off: 54) heard by a kobold
(hearing 15):

| Thief at | Loudness at it | Margin | Volume |
|---|---|---|---|
| beside it, orthogonally | 44 | 29 | clear |
| beside it, diagonally | 40 | 25 | clear |
| 2 cells | 34 | 19 | clear |
| 3 cells | 24 | 9 | faint |
| 4 cells | 14 | — | not heard |

An untrained warrior (60, more with a load) beside a kobold is 35 over: loud, the exact cell;
two cells off, 25 over: clear. A rat (hearing 5) hears everyone 10 louder than a kobold does.

## 6. What the creature does with the square

The guessed square replaces today's exact noise cell in `Mind::noise`, and `ai.rs::go_look`
works on it with two changes:

1. **Swing at it.** Beside the guessed square, the creature attacks it in melee, **whether or
   not anyone is there** (today `strike_at_heard` attacks only when the hostile stands on it).
   Someone unseen there: the blow is at the `[unseen] to_hit` (−4), as now. No one: the blow
   strikes empty air; it takes an attack's time and makes an attack's noise, and the square is
   spent (`Mind::noise` cleared). Said where the player sees the creature: "The kobold swings at
   empty air."; nothing where they do not (they hear the fighting, as any).
2. **Bump into you.** On its way to the square, a step into a cell where a hostile it does not
   see stands is a **bump**: the step is spent, it does not move, and it now knows that cell
   exactly (`Mind::noise` set to it, as a loud sound would). "Something bumps into you." (or,
   where the player sees it, "The kobold bumps into something."). Its next action, beside that
   cell, is a swing at it. **Paths ignore actors the creature does not see**, so it never routes
   around you (that would leak your cell); today's `route` treats every actor as an obstacle.

Newest knowledge wins: a new guess replaces both the old guess and the cell where it last saw
you (`Mind::last_seen` is cleared when it hears you after losing sight of you). So if you drink
the potion beside a creature and stay, it swings at where it last saw you, which is where you
stand (as today); step away instead, and it hears the step and guesses.

Standing still makes no noise: a creature that has spent its guess and hears nothing new gives
up as it gives up today (back to its post). That is the invisible character's best move, and
the wiki says so.

## 7. Invisibility

### 7.1 No light

While an actor is invisible it sheds **no light of its own**: its type's (a kobold's torch, a
will-o'-wisp: already so), the player's ready lantern (open or hooded), glowing gear, Holy
radiance, Inner light, and a status's light (Lit, Burning, a fire cloak). One test in
`light/cache.rs`, where the type's light is already skipped for `effects.unseen`; it reads
`Actor::invisible` (status, innate, Deep Night) for every carried source. The light comes back
as the invisibility ends. The player's own sight loses the light too: invisible in a dark
dungeon, you see by what light there is and your darkvision ("sucks to suck if you rely on
lanterns", the owner).

### 7.2 The unseen blow (owner decides; recommended)

Today a creature hunting you by sound is not unaware of you (it once saw you), so an invisible
thief's blows on the creature chasing them carry no sneak dice: the potion buys nothing for the
class it suits. Recommended: **a blow from an attacker the target does not see finds it
unaware** for the sneak dice and the flat-footed strike (`World::unaware` becomes "does not see
the attacker now", whether it hunts or not), but the **initiative check is made only when it was
hunting no one** (so Surprised, and the free second blow, stay for true
surprise). That is 3.5's "denied Dexterity against the unseen", 5e's advantage against the
unseen, and Baldur's Gate's backstab from invisibility, and it is what today's rule already does
for a creature struck from the dark that never saw you. It applies in the dark as well: a
creature that hunts you but has lost you beyond its darkvision is struck unseen. Without it,
invisibility helps the thief only to get away.

## 8. How often a thief lands sneak dice

Targets (a level-1 thief, a single awake creature, Stealth untrained beyond the class's start;
§2 has today's numbers):

| Situation | Today | Target |
|---|---|---|
| Approach in the dark, no light | about 1 in 2 (0 against a torch-bearer) | about 3 in 4 |
| Approach in a lit room | never | about 1 in 4 (Stealth 100: 9 in 10) |
| Approach with the lantern open | never | about 1 in 100 (Stealth 100: 1 in 3) |
| Approach with the lantern hooded, dark room | about 1 in 2 | as the dark |
| Each blow while invisible (§7.2) | 0 once it hunts you | every blow, its check only the first time |
| After the opener | Surprised (failed initiative) gives the next blow; feint, Stunned, Exploit | unchanged |

So: **the opener is the thief's to lose in the dark and with the hood down, a gamble in a lit
room, and gone with the lantern open**; repeated sneak dice come, as now, from Surprised,
feints, Stunning, Exploit, and (recommended) from being unseen. No flanking.

## 9. The data, the wiki, the docs; build slices

### 9.1 Data (every number)

`assets/data/surprise.toml`:

```toml
# Noticing (#2552): a creature hunting no one that would see the player checks at each look:
# 2d12 + their Dexterity modifier + Stealth's `hide` + `per_cell` per cell of distance beyond
# the first (at most `most`) + the light band's `edge`, less its Willpower modifier and Spot,
# against `difficulty` (a natural 2 fails, 24 succeeds). Failed: it notices them.
[notice]
enabled = true
difficulty = 11
per_cell = 2
most = 12
# The light on the player's cell, as a percentage of the eye's threshold: from `from` up.
light = [
  { from = 0, edge = 2 },     # dark: seen by darkvision alone
  { from = 100, edge = 0 },   # dim
  { from = 200, edge = -3 },  # lit
  { from = 400, edge = -10 }, # bright
]

# Hearing the unseen (#2552): the cells a creature may guess, by the volume it hears at.
[guess]
loud = "exact"       # the source's cell
clear = "plus"       # and its 4 orthogonal neighbours
faint = "ring"       # and its 8 neighbours
```

`[slip]` goes. `data/rules/tuning.toml` gains `[heard] loud = 30, clear = 10` (the margins of
the volumes, today in code), read by `Volume::of`. `skills/stealth.toml`: the `slip` effect
becomes `hide` (same curve). Language: "The kobold swings at empty air.", "Something bumps into
you.", "The kobold bumps into something." in `assets/lang/en/` and `fi/`.

### 9.2 Wiki pages and tables that change

| Page | Change |
|---|---|
| `wiki/src/skill-uses.md` "Slipping past" | becomes "Being noticed": the check, distance, light bands, per look |
| `wiki/src/surprise.md` "Unaware" | slipping past → noticing; the unseen blow (§7.2) |
| `wiki/src/hearing.md` "Creatures hear you" | the guessed square, the three volumes for creatures, swing and bump |
| `wiki/src/creature-tricks.md` "When you are invisible" | no light; heard and guessed; stand still; the unseen blow |
| `wiki/src/lantern.md` | the lantern makes you bright (noticing); hooded is the thief's; out while invisible |
| `wiki/src/skill-benefits.md`, `skills.md` (Stealth) | `hide` instead of slipping past |
| `wiki/src/creature-behaviour.md`, `creature-numbers.md`, `encounters.md` | the slip-past links |
| `wiki/src/class-thief.md` "How to play" | one line: dark, hood down, approach |
| `wiki/TERMS.md` | "noticing", "guessed square" |

Generated (`xtask/src/wiki/`): `slipping-past.md` (`skills.rs`) becomes `noticing.md`, the §4.3
per-look table from data and `check::ways`; `surprise-ladders.md` (Stealth's `hide`);
`surprise-rules.md` (the `[notice]` numbers, no `slip_turns`); a new `hearing-guess.md`
(`hearing.rs` or `surprise.rs`: volume margins and cell sets). Worked example boxes: one for a
noticing check, one for a guess.

### 9.3 Docs

`spec/04-perception.md` "Creature sight" and "Hearing", `spec/10-combat.md` "Surprise and sneak
attacks" (the slipping-past bullet), `docs/dev/surprise.md` (slip.rs → notice), `docs/dev/hearing.md`
(`Volume` from data, the creature's guess), `docs/dev/creatures.md` "The unseen" (swing, bump,
paths ignore the unseen), `docs/dev/rendering.md` only if a message needs it (none expected).

### 9.4 Slices (one PR each, in this order; each with core tests, a replay created and verified, and the wiki)

| Slice | What | Size |
|---|---|---|
| S1 | **Invisible sheds no light** (§7.1): `light/cache.rs`, a test per source kind, wiki `creature-tricks.md`, `lantern.md` | small |
| S2 | **Noticing** (§4): `slip.rs` → `notice.rs`, `[notice]`, `hide`, `Mind::missed` out, the wiki and its tables | medium |
| S3 | **Hearing in stages** (§5, §6): `[heard]` to data, `[guess]`, the pick, swing at air, bump, paths ignoring the unseen, messages (en, fi), wiki | medium |
| S4 | **The unseen blow** (§7.2), if approved: `World::unaware`, `startle` only for the not hunting; wiki | small |

S1 and S2 are independent; S3 after S1 (the tests of the invisible chase want the light out); S4
after S3. After S2 and S3 the §2 harness is rerun and its numbers put in the PRs.

## 10. Rejected, and open questions for the owner

**Rejected:**

- **A stealth mode** (toggle, slowed walk): a new state and key for what skill, light, and
  distance already say.
- **Suspicion that builds over turns** (alert stages): a second state per creature; the per-look
  check accumulates risk already.
- **Flanking** for sneak dice: rejected in the surprise design (decision 6), still out.
- **Guesses wider than the 3×3** (the player's faint ring is 5×5): the owner set the set to the
  square and its neighbours.
- **Facing** (WoW's larger front cone): creatures have no facing.

**Open, each with the recommended default:**

1. **Per look or per sighting?** Recommended: per look (§4.1). The alternative, one roll when it
   first could see you and again at 4 and 2 cells (bands in data), is fewer draws and easier to
   read, but standing in view forever is then safe once the roll is made.
2. **The unseen blow** (§7.2): recommended yes.
3. **Symmetry: creatures you do not see.** Recommended: no noticing check for the player against
   creatures (the perception snapshot stays "what your eyes see"; a creature sneaking up would
   need the snapshot to hide a creature in plain light, a larger change). The player's side
   already has staged hearing (markers placed up to 2 cells off) and the −4 blow at the unseen;
   the volume margins become shared data (§5.1).
4. **The numbers** (§4.3, §8): the targets are a starting point; the owner may want the lit room
   kinder or the lantern harsher. All in `surprise.toml`.
5. **Noise from the swing at air** wakes others: recommended yes, as any attack (it is a blow).
6. **A creature's own light** (a kobold's torch lights you as you close, §4.3): recommended to
   count it, as the owner's rule says (light on your cell, whoever's). The kobold, the commonest
   early foe, then stays nearly impossible to catch unaware at level 1 (about 1 %), as it is
   today (0 %). The alternative, that a creature's own carried light does not count against
   you for its own check (its eyes are dazzled by it), would make a torch-bearer as easy as any
   other creature in the same room (about 77 % in the dark).
7. **Lanterns at high Stealth**: open, a lantern still leaves a Stealth 200 thief unnoticed about
   3 times in 4 (§4.3). If the owner wants an open lantern to be hopeless at any skill, the
   bright band's edge goes from −10 to −18 (Stealth 200: about 5 %; −16 gives 16 %).
