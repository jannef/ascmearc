# Ascmearc — Stealth and invisibility: noticing with distance and light, hearing in stages

Design document for the owner's review (#2552, 2026-12-03), written against `origin/main` at
f4c8bea71 and revised to the owner's decisions on the issue (2026-12-03). Nothing here is built;
§9 cuts it into slices. It replaces the slipping-past contest of `surprise-and-sneak-attacks.md`
§3.4 (built: `spec/10-combat.md` "Surprise and sneak attacks", `docs/dev/surprise.md`) and
amends "The unseen" (`docs/dev/creatures.md`, `world/creatures/unseen.rs`). Every number below is
data and hidden in the game; the wiki states it.

**The owner's report** (playtesting, 2026-12-03): *"it is kinda night impossible to get a good
sneak attack off as thief"*; *"invisibility is fucking useless. creatures still chase like it did
nothing"*.

**The owner's direction** (the issue) and **decisions** (the issue's comment of 2026-12-03):

- **Everyone is equal in front of the rules**: every actor notices every other actor by the same
  check, the player, creatures, and allies alike, **per pair**. A creature the player has not
  noticed is not in the perception snapshot, even standing in a lit cell in view.
- `Mind::last_seen` keeps its own job (chasing to the last known cell) and is **not used for
  stealth**: a creature busy with another foe still has to notice you.
- **Distance cuts both ways**, neutral at 3 cells. **Light on the hider's square**, graded
  against the watcher's eyes. **Light the hider gives off** is a separate term, and a hider
  giving off light gets no distance bonus (a beacon). A watcher **busy** with someone else is
  worse at noticing.
- A check **every turn** (at each look). Hearing narrows the square down **in stages**; the AI
  swings at the square, may hit air, may bump into you. **Invisibility quiets nothing** and makes
  you **emit no light**. **Unseen blows carry sneak dice.** A **swing at air makes noise**.
- Creatures get Stealth, Spot, and Listen values in data where they should be sneaky or sharp
  (0 by default). Keep it simple.

## Contents

1. Summary
2. Today, measured
3. How other games do it (stealth; sneak attacks)
4. Noticing: one check for everyone, per pair
5. Hearing in stages: the square a creature guesses
6. What the creature does with the square: swing, bump
7. Invisibility: no light, and the unseen blow
8. How often a thief lands sneak dice, and how often you are crept up on
9. The data, the wiki, the docs; build slices
10. Rejected, decided here, and still open

## 1. Summary

| Piece | Today | Proposed |
|---|---|---|
| Who notices whom | Creatures see the player and each other at sight; one contest (slipping past) only when a creature would see the player by darkvision alone, once a stalk | **Every actor notices every hostile actor by one check, per pair**, at each of its looks; the player too: a creature they have not noticed is **not in the snapshot** (§4) |
| The check | Dexterity + Stealth against Willpower + Spot, in the dark only | Dexterity + Stealth's `hide` + **distance** (neutral at 3) + **light on the hider's square** (graded) − **the light it gives off** (a beacon) + **the watcher busy elsewhere**, against Willpower + Spot (§4.2) |
| Hearing an unseen source | The exact cell of the noise | A **guessed cell**: exact when the sound reaches it loud, else one of the cell and its 4 neighbours (clear), else one of the cell and its 8 neighbours (faint) (§5) |
| The AI on the guess | Goes to the exact cell; strikes only if you stand there | Beside the guess it **swings at it**, even empty, with an attack's noise; on the way it may **bump into you** and learn your cell (§6) |
| Invisible | No creature sees you; your lantern still lights you | No creature sees you, and **every light of yours goes out** (§7.1) |
| Striking unseen | Sneak dice only on a target hunting no one | A blow from an attacker the target **does not see now** carries the sneak dice; the initiative check only when it **had not noticed** the attacker (§7.2) |
| Creatures' Stealth, Spot, Listen | Spot on three types, Listen on one | Values on the sneaky and the sharp, 0 by default (§4.6) |

What does not change: the initiative check and Surprised, the sneak dice and their sources,
noise loudness and how sound travels, the player's own sound markers, `Mind::last_seen`'s chase,
the shadowy rule of "The unseen", and the overworld's party lookout (`encounters.toml`).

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
| **DCSS** | Each turn, every unaware monster in view rolls to notice you against your Stealth (Dexterity, the Stealth skill, armour, size). Sleeping and wandering monsters are the targets; a monster busy with someone else is a "distracted" stab target. Invisible: monsters that cannot see invisible lose your exact position | "Stealth is a per-turn chance; heavy armour hurts; it pays off over a long approach" |
| **NetHack** | Stealth (an intrinsic) keeps sleepers asleep as you move. A monster that cannot see you invisible attacks where it **thinks** you are: a cell next to you, often wrong ("swings wildly", "strikes at thin air") | "Invisible: they swing at the wrong square" |
| **Brogue** | A stealth range around you (14 cells; halved resting or searching, doubled when you attack); monsters inside it may notice you. Light hardly matters | "Distance is everything; acting loudly gives me away" |
| **Thief (1998), immersive sims** | A light gem (how lit you are) and the noise of your surfaces; guards build suspicion over time through alert stages (suspicious, searching, alerted). Guards carry torches and see by them | "Shadows hide me; light and loud floors give me away; guards search where they heard me" |
| **Skyrim** | A detection meter: light, distance, line of sight, the sneak skill, and armour weight decide it per moment | "Darker, farther, and better skill = unseen" |

**What our rules meet and break** (this design):

- **Distance** (WoW, Brogue, Skyrim): met, both ways. Beyond 3 cells it helps the hider, closer
  it hurts, so the dangerous moments are the last few steps (§4.2).
- **Light** (Thief, Skyrim, 5e's darkness): met. How lit your square is to the watcher's eyes is
  one term; a light you carry is another, and makes you a beacon (§4.3, §4.4).
- **A per-turn chance** (DCSS, Skyrim's meter): met. Each look is a check, so lingering in view
  is a risk that adds up. DCSS's distracted target: met (§4.2, busy).
- **Invisible = found by sound and guesswork** (5e, NetHack): met. A creature hears you and
  guesses a square near you; it may swing at air (§5, §6).
- **Invisible as "I cannot be found"** (WoW stealth): broken on purpose. Invisibility is not
  silence (the owner); a fighter in mail walking past a keen ear is heard almost to the cell. The
  wiki says so plainly, in the first paragraph of "When you are invisible".
- **Monsters sneak too** (none of the above for the player's own view; 5e at the table): met.
  The rule is the same for both sides, so a lurking spider can be in plain view and unseen.
- **A stealth mode** (WoW's toggle, Brogue's old sneaking): not taken. You are as stealthy as
  your skill, light, and distance make you, always; no toggle, no slowed walk.
- **Suspicion building over turns** (immersive sims): not taken (a second state per pair); the
  per-look check gives the same "the longer you linger the worse" feel without it.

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
when it is flat-footed (Surprised, Stunned, feinted, or striking unseen, §7.2), and Exploit as
the cashing-in blow. What players coming from 5e expect, sneak damage every round, we do not
give; what they coming from DCSS, Brogue, Baldur's Gate, and WoW expect, a reliable opener on an
unaware target, is exactly what §2 shows is missing. §8 sets the target rates.

## 4. Noticing: one check for everyone, per pair

### 4.1 The rule

Each actor (the player, a creature, an ally) keeps the set of actors it has **noticed**. An
actor **sees** another when the rules of sight let it (light enough for its eyes, or within its
darkvision; in line of sight and range; not invisible to it) **and** it has noticed it. One
function answers that for every rule that asks (`World::sees_now`, today's; the AI's look, the
unaware test, the snapshot).

**The look.** At each look, the watcher goes over the actors its sight reaches:

- one **not hostile** to it (by faction stance) is noticed at once, no check;
- one **hostile** to it that it has not noticed: the **noticing check** (§4.2). Made, the hider
  stays unnoticed by this watcher for this look; failed, the watcher notices it;
- one it has noticed: the entry's turn is refreshed.

A creature's look is each of its actions, where the AI looks for hostiles today
(`ai.rs::nearest_in_sight`, through `slip::looks_at`'s place). **The player's look** is each
turn's perception, in the turn pipeline (`world/turn/perceive.rs`), before the snapshot is
computed. So everyone checks every turn, a faster actor more often.

**What notices without a check** (besides the not hostile): the hider attacks the watcher (it
notices the attacker once the blow is done), or attacks anyone while the watcher's sight reaches
it; the two bump into each other (§6). Being hurt by anything else, a trap or a third actor,
reveals no one.

**Forgetting.** An entry the watcher has not refreshed for `[notice] memory_turns` turns (20,
today's `[surprise] memory_turns`, moved) lapses at its next look: it must notice the hider
again. Entries for actors that died or are on another level go then too.

**Unnoticed** is today's "unaware" for everyone, both ways: the watcher does not see the hider
for anything (the AI does not hunt it; the player is not shown it), and the hider's blow on it is
a sneak attack with the initiative check (§7.2). It still hears the hider (§5), comes to look,
and gets its check again at every look.

**Training** (the player only, as today): each made check against a creature's look marks
Stealth's `sneak` use; each creature the player notices by the check marks Spot's `sight` use
(today's "sighting a creature that has not noticed you").

### 4.2 The check

The hider rolls 2d12 plus its **edge** less the watcher's **watch**; it stays unnoticed on 10 or
more (`[notice] difficulty`). A natural 2 always fails, a 24 always succeeds (the 2d12 rules of
`check::check`). One keyed draw pair, `notice/<watcher>/<hider>` at the time.

| Term | Value (all in `[notice]`, or the light's own `beacon`) |
|---|---|
| The hider's Dexterity modifier | as ever |
| Its Stealth's `hide` benefit (today's `slip`, renamed) | +0 untrained, +8 at 100, +12 at 200 (the shipped curve, unchanged); a level-1 thief's 2d6+10 gives +1 at 13 and over |
| **Distance**: Chebyshev cells between them | (distance − 3) × 2: −4 beside, −2 at 2, 0 at 3, +2 at 4, at most +12 (9 cells and more) (`neutral`, `per_cell`, `least`, `most`); **no bonus while the hider gives off light** (the penalty stays) |
| **Light on the hider's square**, to the watcher's eyes (§4.3) | +2 below the eye's threshold (none while the hider gives off light); above it −1 per 20 of light over the threshold, at most −10 (`dark`, `light_step`, `light_most`) |
| **The light the hider gives off** (§4.4) | less its strongest light's `beacon` (candle 2, hooded lantern 2, lantern 6, torch 8) |
| **Busy**: the watcher has noticed another hostile and saw it within the last 5 turns (`busy_turns`) | +4 (`busy`) |
| The watcher's **watch**: its Willpower modifier and its Spot's `spot` benefit | subtracted |

- **Per pair.** Each watcher has its own check and its own entry; a goblin that noticed you
  tells no one (no shouting rule: §10).
- **Busy reads only the noticed sets**, never `Mind::last_seen`: "fighting or hunting someone
  else" is "it has noticed another hostile and saw it lately". A kobold that turned on a goblin
  three turns ago is busy; one chasing your noise is not.

### 4.3 Light on the hider's square

The light the hider's cell holds **from every source but the hider's own** (its own light is the
beacon term, so it is counted once), as the watcher's eyes take it: luma, plus UV for eyes that
see it (`sight::light`, the light the player's perception computes; the light cache keeps each
actor's carried sources apart under its id, `light/cache.rs`, so leaving them out is a sum of the
other masks), against the eye's `threshold` (`vision.toml`):

| Light on the cell (normal eyes, threshold 40) | Term | For scale |
|---|---|---|
| under 40 (seen by darkvision alone) | +2 | an unlit room; beside a hooded lantern's bearer, their own cell (it is hollow) |
| 40–59 | 0 | a dim room (ambient 50) |
| 60–79 | −1 | a kobold's torch 5 cells off (79) |
| 100 | −3 | a lit room (ambient 100) |
| 155 | −5 | a kobold's torch 3 cells off |
| 193 | −7 | a kobold's torch beside it |
| 240 and more | −10 | a lit room and a torch together |

Low-light eyes (threshold 12) find everything brighter: a lit room is −4 to a rat. The watcher's
own light counts like anyone's (the owner's rule is the light on the square): a kobold's torch
lights the thief it is looking at.

### 4.4 The light the hider gives off: a beacon

Any light the hider carries or sheds (its ready lantern open or hooded, a torch or candle,
glowing gear, Holy radiance, Inner light, a status's light: Lit, Burning; a creature type's own,
the kobold's torch, the will-o'-wisp) makes it a **beacon**: the strongest such light's `beacon`
is taken off its edge, and it gets **neither the distance bonus nor the dark bonus** (it is not
in the dark; it is the brightest thing in view). The penalties for being close or in light stay.
Each light preset in `lights.toml` says its `beacon`; one without falls back to `[notice]
beacon` (4).

| Light | Its light at the source | `beacon` |
|---|---|---|
| hooded lantern (hollow: its bearer's cell dark) | 109, reach 2 | 2 |
| candle | 201, reach 4 | 2 |
| lantern | 218, reach 5 | 6 |
| lantern, a Lamplighter's | 231, reach 6 | 7 |
| torch | 198, reach 6 | 8 |
| any other (statuses, gear, spells) | — | 4 |

An invisible actor gives off no light (§7.1), so it is never a beacon.

### 4.5 Where it lives in core

- **The state**: `Actor::noticed: BTreeMap<String, u64>`, on every actor: the keys of the actors
  it has noticed (`Actor::key`, stable across the run, so saves and replays keep them) and the
  turn it last saw each (`WorldState::turn`). Saved with the actor (left out when empty); a
  `BTreeMap`, so its order is the keys' (no hash order in core). The game version pins saves, so
  no shim.
- **Goes**: `Mind::noticed` (the player's half of awareness, kept on the creature today) and
  `Mind::missed` (slipping past) and `[slip]`; `[surprise] memory_turns` moves to `[notice]`.
  `Mind::last_seen` and `Mind::noise` stay as they are, for the chase.
- **The check**: `world/combat/notice.rs` replaces `world/combat/slip.rs`: `looks_at` (the
  creature's look, same caller), `World::player_looks` (the player's, from `perceive.rs`), the
  edge, the lapse.
- **The snapshot**: the player's look runs first and fills the player's set; the snapshot then
  leaves out every hostile actor the player has not noticed, as it leaves out the invisible today
  (`world/creatures/unseen.rs::unseen_by_player` gains the reason; `perception/actors.rs` already
  asks it). The CLAUDE.md perception rule is unchanged: the snapshot simply omits them. Senses
  beyond sight show what they show, unnoticed or not (Seeing, Blood scent, the companion's
  nose), and the dev reveal (F2) shows ground truth. A snapshot recomputed from a save reads the
  saved set and draws nothing.

### 4.6 The player's side, and the creatures' values

For the player, an unnoticed creature is exactly an unseen one (`docs/dev/creatures.md` "The
unseen"): not shown, its deeds told as "something" ("Something hits you."), its sounds heard at
its cell as any sound, and a move into its cell a blow at the unseen ("You strike at
something.", at the `[unseen] to_hit`); the blow, hit or miss, makes the player notice it. Being
struck by it makes the player notice it too.

**Creatures' values** (their `skills`, `creatures/README.toml`; 0 when not given). Stealth gives
a creature `hide` here and `quiet` steps (already read for creatures, `noise.rs`); Listen lowers
its hearing threshold (already, `Actor::hearing`); Spot is its watch. The values, for the sneaky
and the sharp only (the four creatures of §2 stay 0):

| Creature (level) | Stealth | Spot | Listen | Why |
|---|---|---|---|---|
| Cat (1) | 60 | — | — | a cat |
| Barrow spider (2) | 50 | — | — | a lurker (it has sneak attack already) |
| Wolf (4) | — | 20 | 40 | pack hunter |
| Panther (6) | 80 | — | 30 | stalker |
| Quickling (6) | 60 | — | — | fey trickster |
| Warg (7) | — | 20 | 40 | pack hunter |
| Darkling (9) | 100 | — | — | lives in shadow (sneak attack already) |
| Meenlock (16) | 100 | — | — | lurks in the dark (sneak attack already) |
| Drow stalker (19) | 120 | 50 (as now) | 40 | its name |
| Invisible stalker (22) | 100 | — | 40 | soft steps: invisibility quiets nothing |
| Drow assassin (32) | 160 | 40 (as now) | 40 | its name |

Gatewarden (Spot 40) and deer (Listen 30) keep theirs. The build slice may add a type or two
of the same kind with the integrator; every value is data.

### 4.7 What the numbers give

**Per look**: a level-1 human thief (Dexterity +1, Stealth 17: `hide` +1, edge +2 before the
other terms) against a watcher with Willpower and Spot 0, normal eyes. The chance **to be
noticed at one look** (2d12 + edge under 10):

| Distance | dark | dim (50) | lit room (100) | bright (160) | hooded lantern, dark | lantern open |
|---|---|---|---|---|---|---|
| 1 (beside) | 25 % | 38 % | 62 % | 81 % | 54 % | 81 % |
| 2 | 15 % | 25 % | 46 % | 69 % | 38 % | 69 % |
| 3 | 7 % | 15 % | 31 % | 54 % | 25 % | 54 % |
| 4 | 2 % | 7 % | 19 % | 38 % | 25 % | 54 % |
| 5 | 1 % | 2 % | 10 % | 25 % | 25 % | 54 % |
| 6 | 1 % | 1 % | 4 % | 15 % | 25 % | 54 % |
| 9 and more | 1 % | 1 % | 1 % | 1 % | 25 % | 54 % |

The arithmetic, two cells for example: dark, 3 cells: edge 2 + 0 + 2 = 4, unnoticed on a natural
6 or more: noticed on 2 to 5, 1 + 2 + 3 + 4 = 10 ways in 144, 7 %. Lantern open, 4 cells: edge
2 + 0 (no distance bonus) + 0 (no dark bonus; its own light is left out of the square) − 6 = −4,
unnoticed on 14 or more: noticed on 2 to 13, 78 ways, 54 %. (A natural 2, 1 way in 144, always
fails, so never under 1 %.)

**The approach**: walking straight at a creature that stands still, one look per step from where
it could first see the thief (its darkvision of 5 in the dark; 10 cells in light, or when the
thief gives off light) to the look beside them, then the blow. The chance to arrive unnoticed is
the product of the looks' chances (the dice exactly, `check::ways`). Kobold Willpower −1 and its
torch; goblin −1; orc warrior 0; skeleton +5.

| Approach (level-1 thief, Stealth 17) | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| Dark, no light | 4 % | 68 % | 58 % | 10 % |
| Dark, hooded lantern | under 1 % | 20 % | 12 % | under 1 % |
| Dark, a candle | under 1 % | 7 % | 3 % | under 1 % |
| Dim room (50) | under 1 % | 46 % | 35 % | 2 % |
| Lit room (100) | under 1 % | 16 % | 10 % | under 1 % |
| Lantern open | 0 % | under 1 % | 0 % | 0 % |
| Dark, the creature busy | 26 % | 93 % | 89 % | 47 % |
| Lit room, the creature busy | 4 % | 56 % | 46 % | 5 % |

As Stealth grows (goblin; kobold in brackets):

| Approach | Stealth 17 | Stealth 50 | Stealth 100 | Stealth 200 |
|---|---|---|---|---|
| Dark, no light | 68 % (4 %) | 89 % (18 %) | 97 % (56 %) | 97 % (86 %) |
| Dark, hooded lantern | 20 % | 52 % | 89 % | 97 % |
| Lit room | 16 % (under 1 %) | 46 % (2 %) | 81 % (18 %) | 93 % (57 %) |
| Lantern open | under 1 % | 3 % | 36 % | 86 % |

(97 % is the ceiling: five looks, each lost on a natural 2.) The kobold's torch lights the thief
−1 at 5 cells to −7 beside; the skeleton's Willpower takes 5 off every edge.

**Creatures approaching the player.** A level-1 player (Willpower and Spot 0, normal eyes, no
darkvision: they see a creature only in light) and a creature walking straight at them. The
chance it is **still unnoticed** (not on the screen) on arriving at 4, 3, and 1 cells:

| Creature | Lit room, the player's light hooded or out | Lit room, the player's lantern open | Dark room, the player's lantern open (seen from 4 cells) |
|---|---|---|---|
| Goblin (Dexterity +1, Stealth 0) | 57 %, 35 %, 5 % | 27 %, 4 %, 0 % | 75 %, 34 %, 0 % |
| Orc warrior (Dexterity 0) | 47 %, 25 %, 2 % | — | — |
| Barrow spider (Dexterity +3, Stealth 50: edge +7) | 94 %, 87 %, 56 % | 77 %, 42 %, 4 % | 98 %, 84 %, 20 % |
| Kobold with its torch (a beacon: −8, no distance bonus) | about 0 | 0 | 0 |

For example, the goblin across a lit room: at 6 cells edge 1 + 6 − 3 = 4, noticed on 2 to 5,
7 %; at 3 cells 1 + 0 − 3 = −2, noticed on 2 to 11, 55 ways, 38 %. So with the rule equal for
both sides, an ordinary creature crossing a lit room toward a player without a light is often
first shown 3 or 4 cells off; the player's open lantern lights what comes within 4 cells and
shows it at once, and a creature with a light of its own is always seen. A real lurker stays
unseen to the last step half the time in a lit room.

These are the tuning targets (§8); the numbers live in data and move there. The built slices
rerun the §2 harness to confirm them in play, where creatures also move and hear.

## 5. Hearing in stages

### 5.1 The rule

A creature that hears a noise whose source it **does not see** (§4.1: not noticed, or out of its
sight, or invisible to it) no longer learns the exact cell. It guesses a cell, by **how far above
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
  unseen character's cell always does.
- **Distance** is in the margin: sound loses 10 a cell (14 diagonally), so the farther, the
  wider the guess, and beyond its hearing nothing at all, as today.
- **Stealth** is in the margin too: it quiets the hider's steps (`quiet`), so a trained thief is
  heard faint where a fighter in mail is heard loud. **Listen** lowers the listener's hearing
  threshold, a creature's too, so a keen ear guesses narrower. **Invisibility** is not in it (the
  owner: it quiets nothing).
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
two cells off, 25 over: clear. A rat (hearing 5) hears everyone 10 louder than a kobold does; a
wolf with Listen 40 hears 4 fainter than its type's threshold.

## 6. What the creature does with the square

The guessed square replaces today's exact noise cell in `Mind::noise`, and `ai.rs::go_look`
works on it with two changes:

1. **Swing at it.** Beside the guessed square, the creature attacks it in melee, **whether or
   not anyone is there** (today `strike_at_heard` attacks only when the hostile stands on it).
   Someone unseen there: the blow is at the `[unseen] to_hit` (−4), as now. No one: the blow
   strikes empty air; it takes an attack's time and **makes an attack's noise** (which may wake
   or draw others), and the square is spent (`Mind::noise` cleared). Said where the player sees
   the creature: "The kobold swings at empty air."; nothing where they do not (they hear the
   fighting, as any).
2. **Bump into you.** On its way to the square, a step into a cell where a hostile it does not
   see stands is a **bump**: the step is spent, it does not move, both notice each other (§4.1),
   and it now knows that cell exactly (`Mind::noise` set to it, as a loud sound would).
   "Something bumps into you." (or, where the player sees it, "The kobold bumps into
   something."). Its next action, beside that cell, is a swing at it. **Paths ignore actors the
   creature does not see**, so it never routes around you (that would leak your cell); today's
   `route` treats every actor as an obstacle.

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
lanterns", the owner). With no light, the invisible are never beacons (§4.4).

### 7.2 The unseen blow

A blow (or a shot, a throw, an attack spell within `missile_reach`) from an attacker the target
**does not see now** (§4.1: it has not noticed the attacker, or it cannot see it: invisible, or
in the dark beyond its darkvision) finds it **unaware**: the sneak dice land on a hit, and the
blow is rolled without the target's Dexterity and Dodge (`World::unaware` becomes "does not see
the attacker now", whatever it hunts). The **initiative check** (and Surprised, with the free
second blow) is made only when the target **had not noticed** the attacker; an invisible thief
striking the creature that has been chasing them gets the dice, not the check. Rules the same
for creatures striking the player: a barrow spider the player has not noticed bites with its
sneak dice and an initiative check.

That is 3.5's "denied Dexterity against the unseen", 5e's advantage against the unseen, and
Baldur's Gate's backstab from invisibility, and it is what today's rule already does for a
creature struck from the dark that never saw you.

## 8. How often a thief lands sneak dice, and how often you are crept up on

The targets (from §4.7; a single awake creature; §2 has today's numbers):

| Situation | Today | Target, level-1 thief (Stealth 17) | Target, Stealth 100 |
|---|---|---|---|
| Approach in the dark, no light (goblin, orc) | about 1 in 2 | about 2 in 3 | about 19 in 20 |
| The same, the creature busy with someone else | about 1 in 2 | about 9 in 10 | about 19 in 20 |
| Approach in a lit room | never | about 1 in 7 | about 4 in 5 |
| Approach with the hooded lantern, dark | about 1 in 2 | about 1 in 6 | about 7 in 8 |
| Approach with the lantern open | never | about 1 in 1000 | about 1 in 3 |
| A kobold, its torch lit (dark room) | never | about 1 in 25 (busy: 1 in 4) | about 1 in 2 |
| A skeleton (Willpower +5), dark | about 1 in 3 | about 1 in 10 | about 3 in 4 |
| Each blow while invisible (§7.2) | 0 once it hunts you | the dice on every blow; the initiative check only on one that had not noticed you | as level 1 |
| After the opener | Surprised (failed initiative) gives the next blow; feint, Stunned, Exploit | unchanged | unchanged |
| A goblin crossing a lit room toward a level-1 player without a light | always seen | unseen until 4 cells about half the time, until 3 cells a third | — |
| A barrow spider (Stealth 50) the same | always seen | unseen to the last step about half the time; with the player's lantern open, 1 in 25 | — |

So: **the opener is the thief's to lose in the dark, likely against a creature busy with
someone else, a gamble in a lit room, and gone with any light of their own** (the hooded lantern
included: it is a small beacon); repeated sneak dice come, as now, from Surprised, feints,
Stunning, Exploit, and from striking unseen. No flanking. The same rule lets the sneaky creatures
creep up on the player, and makes the player's open lantern their watchman.

## 9. The data, the wiki, the docs; build slices

### 9.1 Data (every number)

`assets/data/surprise.toml`:

```toml
# Noticing (#2552): at each look, an actor makes this check for each hostile actor its sight
# reaches and it has not noticed: 2d12 + the hider's edge − the watcher's watch, against
# `difficulty` (a natural 2 fails, 24 succeeds). Made: unnoticed for this look. Failed: noticed.
#   edge  = Dexterity modifier + Stealth's `hide`
#         + distance: (cells − `neutral`) × `per_cell`, from `least` to `most`
#           (no bonus while the hider gives off light)
#         + light on its cell from all sources but its own, to the watcher's eyes: `dark` under
#           the eye's threshold (not while it gives off light), else −1 per `light_step` over
#           the threshold, at most −`light_most`
#         − the strongest light it gives off: that light's `beacon` (lights.toml), else `beacon`
#         + `busy` if the watcher saw another hostile it noticed within `busy_turns` turns
#   watch = Willpower modifier + Spot's `spot`
# A noticed actor not seen for `memory_turns` turns is forgotten.
[notice]
enabled = true
difficulty = 10
neutral = 3
per_cell = 2
least = -4
most = 12
dark = 2
light_step = 20
light_most = 10
beacon = 4
busy = 4
busy_turns = 5
memory_turns = 20

# Hearing the unseen (#2552): the cells a creature may guess, by the volume it hears at.
[guess]
loud = "exact"       # the source's cell
clear = "plus"       # and its 4 orthogonal neighbours
faint = "ring"       # and its 8 neighbours
```

`[slip]` goes, and `[surprise] memory_turns` (moved). `lights.toml`: `beacon` on each light an
actor carries (candle 2, lantern 6, `lantern_bright` 7, `lantern_hooded` 2, torch 8), its
README line beside `hollow`. `data/rules/tuning.toml` gains `[heard] loud = 30, clear = 10` (the
margins of the volumes, today in code), read by `Volume::of`. `skills/stealth.toml`: the `slip`
effect becomes `hide` (same curve). Creature `skills` per §4.6, and `creatures/README.toml`'s
Skills paragraph (Stealth, Spot, Listen for creatures). Language: "The kobold swings at empty
air.", "Something bumps into you.", "The kobold bumps into something." in `assets/lang/en/` and
`fi/`.

### 9.2 Wiki pages and tables that change

| Page | Change |
|---|---|
| `wiki/src/skill-uses.md` "Slipping past" | becomes "Being noticed": the check, its terms, per look, both ways |
| `wiki/src/sight.md` "When you see a cell" | a creature in sight is shown only once you have noticed it; how you notice |
| `wiki/src/light.md`, `wiki/src/lantern.md` | light on your square; your own light as a beacon (the `beacon` table); hooded is the least bad; out while invisible |
| `wiki/src/vision.md` | the eye's threshold also sets how light counts against a hider |
| `wiki/src/surprise.md` "Unaware" | slipping past → noticing; busy watchers; the unseen blow (§7.2); creatures sneak up on you too |
| `wiki/src/hearing.md` "Creatures hear you" | the guessed square, the three volumes for creatures, swing (and its noise) and bump |
| `wiki/src/creature-tricks.md` "When you are invisible" | no light; heard and guessed; stand still; the unseen blow |
| `wiki/src/skill-benefits.md`, `skills.md` (Stealth, Spot, Listen) | `hide` instead of slipping past; Spot as the watch; Listen narrows a creature's guess too |
| `wiki/src/creature-behaviour.md`, `creature-numbers.md`, `encounters.md` | the slip-past links; creatures that sneak |
| `wiki/src/class-thief.md` "How to play" | one line: dark, no light at all, strike the busy |
| `wiki/TERMS.md` | "noticing", "beacon", "guessed square" |

Generated (`xtask/src/wiki/`): `slipping-past.md` (`skills.rs`) becomes `noticing.md`: the §4.7
per-look table and the light and distance terms, from data and `check::ways`; `surprise-ladders.md`
(Stealth's `hide`); `surprise-rules.md` (the `[notice]` numbers, no `slip_turns`, `memory_turns`
moved); a beacon table from `lights.toml` (`sight.rs`); a new `hearing-guess.md` (`hearing.rs`:
volume margins and cell sets); the creature numbers pages show Stealth, Spot, and Listen where
set (`creatures.rs`). Worked example boxes: one noticing check, one guess.

### 9.3 Docs

`spec/04-perception.md` ("Creature sight", "Hearing", and the snapshot: unnoticed actors are
left out), `spec/10-combat.md` "Surprise and sneak attacks" (the slipping-past bullet, unaware,
the unseen blow), `docs/dev/surprise.md` (slip.rs → notice.rs, `Actor::noticed`),
`docs/dev/hearing.md` (`Volume` from data, the creature's guess), `docs/dev/creatures.md` "The
unseen" (the unnoticed as unseen; swing, bump, paths ignore the unseen), `docs/dev/saves.md` if
it lists the actor's saved fields.

### 9.4 Slices (one PR each; each with core tests, a replay created and verified, and the wiki)

| Slice | What | Size |
|---|---|---|
| S1 | **Invisible sheds no light** (§7.1): `light/cache.rs`, a test per source kind, wiki `creature-tricks.md`, `lantern.md` | small |
| S2 | **Noticing by creatures** (§4.1–4.4, §7.2): `Actor::noticed`, `notice.rs` replacing `slip.rs`, the check at the creature's look for any hider (player, ally, creature), busy, beacons in `lights.toml`, `hide`, `World::unaware` and the initiative check on the noticed set, `Mind::missed` and `[slip]` out; the wiki and its tables | medium |
| S3 | **Noticing by the player** (§4.5, §4.6): the player's look in `perceive.rs`, the snapshot leaving out the unnoticed (`unseen_by_player`), `Mind::noticed` out and `memory_turns` moved, Spot training; screen snapshots unchanged but a case for a creature unnoticed in view (shown nothing); the wiki (`sight.md`, `surprise.md`) | medium |
| S4 | **Hearing in stages** (§5, §6): `[heard]` to data, `[guess]`, the pick, swing at air with its noise, bump, paths ignoring the unseen, messages (en, fi), wiki | medium |
| S5 | **Creatures' Stealth, Spot, Listen** (§4.6): the values, the README, the creature tables | small |

S1 and S2 are independent; S3 after S2; S4 after S1 and S2 (the tests of the invisible chase
want the light out, and "does not see" is S2's); S5 after S3. After S3 and S4 the §2 harness is
rerun, both ways (thief approaching; goblin and barrow spider approaching the player), and its
numbers put in the PRs.

## 10. Rejected, decided here, and still open

**Rejected:**

- **A stealth mode** (toggle, slowed walk): a new state and key for what skill, light, and
  distance already say.
- **Suspicion that builds over turns** (alert stages): a second state per pair; the per-look
  check accumulates risk already.
- **Flanking** for sneak dice: rejected in the surprise design (decision 6), still out.
- **Guesses wider than the 3×3** (the player's faint ring is 5×5): the owner set the set to the
  square and its neighbours.
- **Facing** (WoW's larger front cone): creatures have no facing.
- **A gate on `Mind::last_seen`** (no check while a creature hunts anyone): the owner: a creature
  busy with another foe still has to notice you; it is only worse at it (busy).
- **Four light bands**: the owner chose a graded term.
- **One roll per sighting**: the owner chose a check every turn.
- **Sharing what one creature noticed with its friends** (shouts, pack alerts): a new rule; each
  watcher notices for itself.

**Decided here** (details the decisions left open; each one sentence to change):

1. **Only hostile pairs check.** Actors not hostile to the watcher (allies, the neutral, a
   shopkeeper) are noticed at sight, so friends never vanish from view; a stance turned hostile
   keeps the entry made while it was not.
2. **The hider's own light is left out of its square's light** and counted only as the beacon,
   so a candle is a small penalty and a torch a large one, as the owner ranked them; and a
   beacon loses the dark bonus along with the distance bonus.
3. **The hooded lantern is a beacon** (2), as the owner listed it: it costs a level-1 thief about
   two thirds of their dark approaches (68 % → 20 % against a goblin). With no light at all the
   thief does best.
4. **Difficulty 10** (the earlier draft had 11): with distance neutral at 3, 11 left a level-1
   thief at today's coin flip in the dark (58 % goblin, 47 % orc). 10 gives about 2 in 3; the
   cost, symmetric, is that an ordinary creature in a lit room is first shown a cell or so later.
5. **Busy** is "saw another hostile it had noticed within 5 turns", read from the noticed sets.
6. **Being hurt** no longer reveals a hider (today it ends a slip); only being struck by the hider
   does, or seeing it attack.

**Still open:**

1. **A cue for an unnoticed creature in view**: not decided. As designed there is none (the
   snapshot omits it; its sounds are heard as any). Left out unless the owner asks.
