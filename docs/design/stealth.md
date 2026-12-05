# Ascmearc — Stealth and invisibility: noticing and hearing by one check

Design document for the owner's review (#2552, 2026-12-03), written against `origin/main` at
f4c8bea71 and revised to the owner's rounds of decisions on the issue and the direction that
hearing works like noticing (all 2026-12-03), and checked against the approved thief design
(`thief.md`, #2562, #2564), which builds on this one and sets the sneak attack's size (§9.8).
Nothing here is built; §10 cuts it into slices. It
replaces the slipping-past contest of `surprise-and-sneak-attacks.md` §3.4 (built:
`spec/10-combat.md` "Surprise and sneak attacks", `docs/dev/surprise.md`), the hearing threshold
(`docs/dev/hearing.md`), and amends "The unseen" (`docs/dev/creatures.md`,
`world/creatures/unseen.rs`). Every number below is data and hidden in the game; the wiki states
it.

**The owner's report** (playtesting, 2026-12-03): *"it is kinda night impossible to get a good
sneak attack off as thief"*; *"invisibility is fucking useless. creatures still chase like it did
nothing"*.

**The owner's decisions** (the issue's comments of 2026-12-03, and the integrator's message of
the owner's direction on hearing):

- **Everyone is equal in front of the rules**: every actor notices every other actor by the same
  check, the player, creatures, and allies alike, **per pair**. A creature the player has not
  noticed is not in the perception snapshot, even standing in a lit cell in view.
- **Every turn** (hard rule): the check is made at every look.
- **The watcher rolls; the hider does not**: 2d12 + Willpower + Notice ≥ base + the hider's
  passive. **No automatic results** (2 does not fail, 24 does not succeed).
- The hider's passive: Dexterity + Hide + **distance** (neutral at 3 cells) + **light on its
  square** (graded against the watcher's eyes) − **the light it gives off** (a beacon: no
  distance bonus) + **a busy watcher**.
- **Not trained-only, but untrained hiding is extremely unlikely**: the default world behaves as
  if there were no stealth rules. A low base and a steep Stealth curve.
- **Hearing is the same contest** ("make listening and silently moving contest exactly similar
  mechanically"): the listener rolls 2d12 + Willpower + Listen ≥ base + the mover's passive (its
  Quiet for Hide), and
  the margin it makes it by is the stage: just made, faint (the cell and its 8 neighbours); by
  more, clear (the cell and its 4); by more still, loud (the exact cell). Universal.
- `Mind::last_seen` keeps its own job (chasing) and is not used for stealth. The AI swings at
  the guessed square and may hit air (noisily) or bump into you. **Invisibility quiets nothing**
  and makes you **emit no light**. **Unseen blows carry sneak dice** (a sneak attack: ×2 under the thief design, §9.8). Creatures get Stealth,
  Spot, and Listen values in data where they should be sneaky or sharp (0 by default). Keep it
  simple.
- **The talents consolidated** (third round): four stats, each a flat bonus to its roll: **Hide**
  (the hider's side of the sight roll), **Quiet** (the mover's side of the hearing roll),
  **Notice** (your sight roll), **Listen** (your hearing roll). A talent named for one sense
  affects only that sense. Light step +2 Quiet; Shadow-wise (new) +2 Hide; Sharp-eyed (new) +2
  Notice; Keen ears +2 Listen, Watchful cut into it; Heavy-footed −2 Quiet; Silent tread (Hide in
  plain sight renamed) +4 Quiet and silent unburdened; Tracker +2 Listen and +2 Notice. Quiet
  delver leaves the stealth family under a name not about sound (or is cut); Blood scent worded as
  smell; Familiar's sight becomes Familiar's senses; Stalker's eye and Inner light unchanged (Inner
  light is a beacon). The hidden-object talents are out of scope (§9).
- **Stillness and Lurk** (fourth round): on a wait turn (the action behind `s`, `S`, and `b`)
  anyone gets **+2 Hide**. **Lurk becomes passive** (thief; no ability, no key): on a wait turn
  the thief gets +4 Hide more (+6 in all), and a hostile that steps beside the thief during a
  wait turn without having noticed them takes the thief's free blow at once (a sneak attack,
  flat-footed), at most one such blow a turn (§9.4). The owner's "with the initiative check" is
  superseded by the thief design, which retires the check (§9.8).
- **The leftovers** (last rounds): **the kobold's own torch** counts against the hider as
  designed (emergent play: strike the busy kobold, or the torchless); **no cue** for an unnoticed
  creature in view; **Silent tread keeps its quieter attacks**; **Blood-nosed is renamed
  Predator's senses** (fi *Pedon aistit*: a name of no one sense, since it covers smell and
  hearing), its effects unchanged: the scent of bleeding creatures within 8 cells and +2 Listen.

## Contents

1. Summary
2. Today, measured
3. How other games do it (stealth; sneak attacks)
4. Noticing: one check for everyone, per pair
5. Hearing: the same check, staged by its margin
6. What the creature does with the square: swing, bump
7. Invisibility: no light, and the unseen blow
8. The targets
9. The talents: Hide, Quiet, Notice, Listen
10. The data, the wiki, the docs; build slices
11. Rejected, decided here, and still open

## 1. Summary

| Piece | Today | Proposed |
|---|---|---|
| Who notices whom | Creatures see the player and each other at sight; one contest (slipping past) only when a creature would see the player by darkvision alone, once a stalk | **Every actor notices every hostile actor by one check, per pair, every turn**; the player too: a creature they have not noticed is **not in the snapshot** (§4) |
| The noticing check | The player rolls Dexterity + Stealth against Willpower + Spot, in the dark only | **The watcher rolls** 2d12 + Willpower + Notice ≥ 4 + the hider's passive: Dexterity + Hide + distance + light on its square − its own light + busy (§4.2) |
| Hearing | Heard when the loudness at the listener reaches its threshold; the exact cell | **The same check**: 2d12 + Willpower + Listen ≥ 4 + the mover's passive (Dexterity + Quiet + distance + the noise's loudness + busy); the margin gives the square: 3×3, plus-shape, or exact (§5) |
| The AI on the square | Goes to the exact cell; strikes only if you stand there | Beside the square it **swings at it**, even empty, with an attack's noise; on the way it may **bump into you** (§6) |
| Invisible | No creature sees you; your lantern still lights you | No creature sees you, and **every light of yours goes out** (§7.1) |
| Striking unseen | Sneak dice only on a target hunting no one | A blow from an attacker the target **does not see now** is a sneak attack (§7.2; ×2 under the thief design) |
| Stealth's curves | `slip` +8 at 100, +12 at 200; `quiet` 60 % off at 100 | `hide` and `quiet`, both **+12 at 15, +16 at 100, +20 at 200** (§4.2, §5) |
| Creatures' Stealth, Spot, Listen | Spot on three types, Listen on one | Values on the sneaky and the sharp, 0 by default (§4.6) |
| The talents | Footsteps percent quieter or louder, hearing points, exact sounds, silent doors | **Four stats, flat**: Hide, Quiet, Notice, Listen, each the skill's benefit plus talents; seven talents moved onto them, two new (and the thief design's Skulk), Watchful cut, three renamed, and the profane Blood-nosed renamed Predator's senses (§9) |
| Waiting, and Lurk | Lurk an ability with a status; its blow at anyone stepping beside, unaware unless hunting you | **Stillness**: +2 Hide on a wait turn, for anyone; **Lurk passive**: +4 more, and a free sneak blow at a hostile stepping beside unnoticed, one a turn (§9.4) |

What does not change here: the initiative check and Surprised, the sneak dice and their sources
(the thief design replaces those: §9.8), noise loudness and how sound travels, `Mind::last_seen`'s chase, the shadowy rule of "The
unseen", and the overworld's party lookout (`encounters.toml`).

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
- **A per-turn chance** (DCSS, Skyrim's meter): met, in DCSS's form: every turn the watcher
  rolls against the hider's standing stealth (5e's passive Perception turned round), so lingering
  in view is a risk that adds up. DCSS's distracted target: met (§4.2, busy).
- **Noise as the other half** (Thief, DCSS): met. Hearing is the same check, and how well it is
  made says how near the listener's guess is (§5).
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
  every-turn check gives the same "the longer you linger the worse" feel without it.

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
new subsystem. The approved thief design changes this list (§9.8): a sneak attack is ×2 damage
(the sneak dice retired), the initiative check, Surprised, openings, Exploit, and the Feint
ability are retired, and the feint becomes a rider that Staggers, which does not count as
unaware; Stunned still does.

So our thief is a **3.5-style rogue without flanking**: the opener when it is unaware, more
when the foe is Stunned or the thief strikes unseen (§7.2), and, once the opener is spent,
getting back to unseen (the thief design's loop: Skulk, Lurk, Vanishing act). What players coming from 5e expect, sneak damage every round, we do not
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
- one **hostile** to it that it has not noticed: the watcher makes the **noticing check** (§4.2).
  Made, it notices the hider; failed, the hider stays unnoticed by it for this look;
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
a sneak attack (§7.2). It may still hear the hider (§5), come to look,
and it checks again at every look.

**Training** (the player only, as today): each creature's look or listen the player stays
unnoticed or unheard by marks Stealth's `sneak` use; each creature the player notices by the
check marks Spot's `sight` use (today's "sighting a creature that has not noticed you").

### 4.2 The check

The watcher rolls **2d12 + Willpower + Notice**; it notices the hider when the total is **at least
`[notice] base` + the hider's passive**. Nothing is automatic: a 2 can notice and a 24 can miss
when the modifiers say so. One keyed draw pair, `notice/<watcher>/<hider>` at the turn.

| Term | Value (all in `[notice]`, or the light's own `beacon`) |
|---|---|
| **Base** | 4: at even sides (all terms 0) the watcher notices on 4 or more, 141 ways in 144, **97.9 %** |
| The watcher's Willpower modifier and **Notice** (§9) | Notice: its Spot's `spot` benefit (unchanged: +8 at 100, +12 at 200) + its Notice talents (Sharp-eyed +2, Tracker +2) |
| The hider's Dexterity modifier | as ever |
| Its **Hide** (§9): Stealth's **`hide`** (today's `slip`, renamed and steepened) + its Hide talents (Shadow-wise +2, the thief's Skulk +2) | `hide`: **+12 at Stealth 15, +16 at 100, +20 at 200**, straight between, from 0 at 0 (so +4 at 5, +9 at 12, +12 at 17 and 22, +14 at 60) |
| **Distance**: Chebyshev cells between them | (distance − 3) × 2: **−4 beside, −2 at 2, 0 at 3, +2 at 4, at most +6** (6 cells and more) (`neutral`, `per_cell`, `least`, `most`); **no bonus while the hider gives off light** (the penalty stays) |
| **Light on the hider's square**, to the watcher's eyes (§4.3) | +2 below the eye's threshold (not while the hider gives off light); above it −1 per 20 of light over the threshold, at most −10 (`dark`, `light_step`, `light_most`) |
| **The light the hider gives off** (§4.4) | less its strongest light's `beacon` (candle 2, hooded lantern 3, lantern 6, torch 8) |
| **Busy**: the watcher has noticed another hostile and saw it within the last 5 turns (`busy_turns`) | +4 (`busy`) |
| **Stillness**: the hider's last action was a wait (§9.4) | +2 (`still`), part of its Hide; the thief's Lurk +4 more |

The chance to be noticed at one look is the share of the 144 throws of 2d12 that reach the
number needed (`check::ways`, the dice exactly). For example, two untrained actors in the dark, 3
cells apart: needed 4 + 0 + 0 + 2 = 6; the throws under 6 are 1 + 2 + 3 + 4 = 10 ways, so
noticed 134 in 144, 93 %. A level-1 thief (Dexterity +1, Stealth 17: `hide` +12) beside a goblin
(Willpower −1) in the dark: needed 4 + 1 + 12 − 4 + 2 − (−1) = 16; 16 to 24 is 9 + 8 + … + 1
= 45 ways, noticed 31 %.

- **Per pair.** Each watcher has its own check and its own entry; a goblin that noticed you
  tells no one (no shouting rule: §11).
- **Busy reads only the noticed sets**, never `Mind::last_seen`: "fighting or hunting someone
  else" is "it has noticed another hostile and saw it lately". A kobold that turned on a goblin
  three turns ago is busy; one chasing your noise is not.

**Where the owner's sketch changed, and why.** The sketch (base 4; `hide` +6 at 20, +12 at 100,
+18 at 200; distance capped +12) meets the untrained intent but fails the trained one: with
the check every turn, a level-1 thief (`hide` +5 on the sketch) arrives beside a goblin in the
dark unnoticed **1 time in 100**, and a Stealth-100 thief in a lit room 1 in 20, which is the
owner's "nigh impossible" again. Each +2 on the passive roughly doubles the arrivals at these
odds (§4.7's table runs from 3 % at +6 to 47 % at +12), so the curve's **low end** carries the
class: `hide` reaches +12 by Stealth 15 (a level-1 thief's 2d6+10 is 12 to 22: +9 to +12), then
grows slowly, +4 for each further step from 15 to 100 and from 100 to 200. Untrained stays 0, so
the gap between the untrained and the trained is the whole point, as the owner asked. And the
distance bonus stops at **+6** (6 cells), not +12: at +12 an untrained goblin 9 cells off across
a lit room went unnoticed one look in two (needed 13), which is not "see each other almost at
once"; at +6 it is one in ten (needed 7, noticed 90 %). The base stays 4.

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
lights the thief it is looking at. The owner kept this (2026-12-03, "emergent gameplay"): the
torch-bearer is the hard one to creep up on, so the thief strikes it while it is busy, or picks
the torchless.

### 4.4 The light the hider gives off: a beacon

Any light the hider carries or sheds (its ready lantern open or hooded, a torch or candle,
glowing gear, Holy radiance, Inner light, a status's light: Lit, Burning; a creature type's own,
the kobold's torch, the will-o'-wisp) makes it a **beacon**: the strongest such light's `beacon`
is taken off its passive, and it gets **neither the distance bonus nor the dark bonus** (it is
not in the dark; it is the brightest thing in view). The penalties for being close or in light
stay. A beacon is seen as far as the watcher's sight reaches. Each light preset in `lights.toml`
says its `beacon`; one without falls back to `[notice] beacon` (4).

| Light | Its light at the source | `beacon` |
|---|---|---|
| hooded lantern (hollow: its bearer's cell dark) | 109, reach 2 | 3 (2 until #2917) |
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
  passive, the lapse. One function computes the needed number for both checks (§5).
- **The snapshot**: the player's look runs first and fills the player's set; the snapshot then
  leaves out every hostile actor the player has not noticed, as it leaves out the invisible today
  (`world/creatures/unseen.rs::unseen_by_player` gains the reason; `perception/actors.rs` already
  asks it). The CLAUDE.md perception rule is unchanged: the snapshot simply omits them. Senses
  beyond sight show what they show, unnoticed or not (Seeing, Blood scent, the companion's
  nose), and the dev reveal (F2) shows ground truth. A snapshot recomputed from a save reads the
  saved set and draws nothing.

### 4.6 The player's side, and the creatures' values

For the player, an unnoticed creature is exactly an unseen one (`docs/dev/creatures.md` "The
unseen"): not shown, its deeds told as "something" ("Something hits you."), its sounds heard as
any sound (§5), and a move into its cell a blow at the unseen ("You strike at something.", at
the `[unseen] to_hit`); the blow, hit or miss, makes the player notice it. Being struck by it
makes the player notice it too. There is **no cue** for an unnoticed creature in view (the
owner, 2026-12-03): no glyph, no mark, no message; only what is heard of it, and Stalker's eye's
view the other way round (§9.2).

**Creatures' values** (their `skills`, `creatures/README.toml`; 0 when not given). Stealth gives
a creature `hide` and `quiet` (its Hide and Quiet); Spot its Notice; Listen, with its type's
`ears`, its Listen (§5, §9; creatures have no talents). On the new curve the low
end does the work, so a value of 50 is already a good hider (+13) and 100 a master (+16); the
values below are the first draft's, kept, because the curve now spreads them as the owner wants
(a cat is far sneakier than a goblin, a drow assassin a little sneakier than a cat). The four
creatures of §2 stay 0.

| Creature (level) | Stealth (`hide`) | Spot | Listen | Why |
|---|---|---|---|---|
| Cat (1) | 60 (+14) | — | 20 | a cat |
| Barrow spider (2) | 50 (+13) | — | — | a lurker (it has sneak attack already) |
| Wolf (4) | — | 20 | 40 | pack hunter |
| Panther (6) | 80 (+15) | — | 30 | stalker |
| Quickling (6) | 60 (+14) | — | — | fey trickster |
| Warg (7) | — | 20 | 40 | pack hunter |
| Darkling (9) | 60 (+14; 100 until #2918) | — | — | lives in shadow (sneak attack already) |
| Meenlock (16) | 100 (+16) | — | — | lurks in the dark (sneak attack already) |
| Drow stalker (19) | 120 (+16) | 50 (as now) | 40 | its name |
| Invisible stalker (22) | 100 (+16) | — | 40 | soft steps: invisibility quiets nothing |
| Drow assassin (32) | 140 (+17; 160 until #2918) | 40 (as now) | 40 | its name |

Gatewarden (Spot 40) and deer (Listen 30) keep theirs. Spot keeps its gentle curve (+3 at 40,
+8 at 100): noticing rests on Willpower and the base, and a watcher's Spot only trims a hider's
edge (decided here, §11). The build slice may add a type or two of the same kind with the
integrator; every value is data.

### 4.7 What the numbers give

All from the dice exactly, as in §4.2's examples. Watchers: kobold (Willpower −1, its torch),
goblin (−1), orc warrior (0), skeleton (+5), all with darkvision 5; Spot 0. **The approach**:
the hider walks straight at a watcher standing still, one cell a turn from 6 cells to beside it,
one look a turn where the watcher can see it (in the dark from 5, its darkvision; in light, or
when the hider gives off light, from 6); the chance to arrive beside it unnoticed is the product
of the looks' chances to stay unnoticed. In brackets: still unnoticed after two more turns beside
it (waiting for the moment).

**Untrained against untrained** (Dexterity 0, Stealth 0, against Willpower 0, Spot 0). The
chance **to be noticed** at one look, by distance, and to arrive unnoticed:

| Light on the hider | 1 cell | 3 cells | 6 cells | Arrives beside unnoticed |
|---|---|---|---|---|
| dark (darkvision) | 100 % | 93 % | not seen | 0 |
| dim (50) | 100 % | 98 % | 75 % | 0 |
| lit (100) | 100 % | 100 % | 90 % | 0 |
| dark, the watcher busy | 93 % | 75 % | not seen | 0.1 % |

The accident the owner allows: an untrained kobold (Dexterity +1) stepping round a corner beside
a goblin in the dark is missed at that one look 2 times in 100, 15 in 100 if the goblin is busy
fighting someone else. Walked up to across a room, it is seen at once.

**A level-1 thief** (Dexterity +1, Stealth 17: passive +13 before distance and light) against a
goblin, the chance to be noticed at one look:

| Thief's light, the room | 1 cell | 3 cells | 6 cells |
|---|---|---|---|
| none, dark | 31 % | 10 % | not seen |
| none, dark, the goblin busy | 10 % | 0.7 % | not seen |
| none, dim (50) | 46 % | 19 % | 0.7 % |
| none, lit (100) | 69 % | 38 % | 7 % |
| hooded lantern, dark | 69 % | 38 % | 38 % |
| lantern open, dark | 85 % | 62 % | 62 % |

**The thief's Dexterity grows, moderately** (the owner, 2026-12-05: "assume moderate dexterity
growth"; #2917). Dexterity counts one for one in the passive, as Hide does, so the columns below
assume a thief whose Dexterity grows as a **secondary** stat of `docs/design/stat-training.md`
§6.1 does, not as one they live by: 5 marks a day at level 5, rising evenly to 80 a day by level
60, on §3.1's days a level (one to level 5, two to 15, three to 30, four beyond), each point at its
price in `data/stats.toml` (20 + 10 × score, ramped past the potential by `ramp_divisor` 2). For a
human thief (start 13, potential 25: `races.toml`'s `base_potential` 15 + 1d2, × 150 %, marks ×
`marks_percent` 125) that gives:

| Level | 1–9 | 10–19 | 20 | 25 | 30 | 35–45 | 50–60 |
|---|---|---|---|---|---|---|---|
| Dexterity (modifier) | 13 (+1) | 14–16 (+2 to +3) | 17 (+3) | 20 (+5) | 23 (+6) | 26–27 (+8) | 28–29 (+9) |

Stealth reaches 100 near level 10 and 200 near level 35 to 40 (`docs/design/progression.md`
§5.3), so the three thieves below are **Dexterity +1 at Stealth 17, +2 at Stealth 100, and +8 at
Stealth 200**. A thief who lives by Dexterity (it rises past its potential by level 40), or who
stacks it and Stealth with gear (the Lynx, `of_stealth`), is above this curve and beats these
numbers; that is allowed and rewarded, and nothing caps it. Dexterity's share of the check is
unchanged.

**Arriving beside unnoticed**, by thief (Dexterity +1, +2, +8; Stealth 17, 100, 200: `hide`
+12, +16, +20; passive +13, +18, +28 before distance and light). Level-1 thief:

| Approach | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| dark, no light | 0.8 % | 47 % (22 %) | 36 % (14 %) | 2.9 % |
| dark, the watcher busy | 11 % (1.1 %) | 85 % (68 %) | 78 % (57 %) | 26 % (7.6 %) |
| dark, hooded lantern | under 0.1 % | 2.1 % | 0.8 % | under 0.1 % |
| dark, lantern open | 0 | 0.1 % | under 0.1 % | 0 |
| dim room (50) | under 0.1 % | 26 % (7.5 %) | 17 % (3.5 %) | 0.4 % |
| lit room (100) | under 0.1 % | 5.3 % (0.5 %) | 2.6 % | under 0.1 % |
| lit room, the watcher busy | 0.8 % | 36 % (14 %) | 26 % (7.5 %) | 1.1 % |
| lit room, lantern open | 0 | under 0.1 % | under 0.1 % | 0 |

Stealth 100, Dexterity +2:

| Approach | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| dark, no light | 18 % (2.6 %) | 91 % (79 %) | 85 % (68 %) | 36 % (14 %) |
| dark, the watcher busy | 56 % (27 %) | 100 % | 99 % (98 %) | 78 % (57 %) |
| dark, hooded lantern | 2.4 % | 36 % (17 %) | 25 % (9.4 %) | 0.8 % |
| dark, lantern open | 0.1 % | 9 % (1.9 %) | 4.6 % | under 0.1 % |
| dim room (50) | 3.8 % | 78 % (57 %) | 69 % (45 %) | 17 % (3.5 %) |
| lit room (100) | 1.8 % | 47 % (22 %) | 36 % (14 %) | 2.6 % |
| lit room, the watcher busy | 19 % (4 %) | 85 % (68 %) | 78 % (57 %) | 26 % (7.5 %) |
| lit room, lantern open | under 0.1 % | 0.8 % | 0.3 % | under 0.1 % |

Stealth 200, Dexterity +8:

| Approach | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| dark, no light | 96 % (88 %) | 100 % | 100 % | 100 % |
| dark, the watcher busy | 100 % | 100 % | 100 % | 100 % |
| dark, hooded lantern | 82 % (60 %) | 100 % | 100 % | 83 % (67 %) |
| dark, lantern open | 55 % (26 %) | 98 % (94 %) | 95 % (87 %) | 48 % (27 %) |
| dim room (50) | 82 % (60 %) | 100 % | 100 % | 98 % (94 %) |
| lit room (100) | 78 % (57 %) | 100 % | 100 % | 85 % (68 %) |
| lit room, the watcher busy | 98 % (94 %) | 100 % | 100 % | 99 % (98 %) |
| lit room, lantern open | 16 % (3.3 %) | 83 % (67 %) | 73 % (53 %) | 16 % (4.6 %) |

An untrained hider arrives unnoticed in none of these rows (at most 0.2 %, the busy goblin in the
dark). The kobold's torch lights the thief −1 at 5 cells to −7 beside it, so the commonest early
foe is the hardest to creep up on until the thief is good (§11, for the owner); the skeleton's
Willpower takes 5 off every passive.

**Watchers of the thief's level.** The rows above keep §2's watchers. Deeper creatures have more
Willpower: the mean Willpower modifier of the creatures in `data/creatures` is +1 at levels 1–5,
+3 at 10–15, and +9 at 35–45, so a watcher met at the thief's level takes about 2 off the Stealth
100 thief's passive and 8 off the Stealth 200 thief's. Against such watchers the moderate thief
plays one point under the first draft's Stealth 100 and 200 columns (which assumed Dexterity +1
against these watchers): a goblin or an orc in the dark about 3 in 4 at Stealth 100 and 24 in 25
at Stealth 200, in a lit room about 1 in 5 and 2 in 3.

**In play** (the §2 harness rerun for #2917, seeds 1–200, without Skulk; the PR has the tables).
The thief's Dexterity set as above, the rows land within a few points of these dice, with three
exceptions, each for a reason of play, not of the numbers:

- **Watchers that hear the thief come to them.** A watcher that hears a step walks toward it, so
  it takes fewer looks on the way than the five or six counted here. The skeleton's keen ears
  (Willpower +5, `ears` +1) bring it off its post in nearly every run, with about 3 looks instead
  of 5, so a level-1 thief reaches it unnoticed in the dark about **1 time in 7** (15 % for a thief
  exactly at Dexterity 13 and Stealth 17, 12.5 % as rolled), against the dice's 3 %. This is
  accepted: the skeleton is still the hardest of the four at level 1, and from Stealth 100 it plays
  the dice (38.5 % against 36 %; 99 % at Stealth 200).
- **The hooded lantern** plays above the dice for the same reason: a goblin or an orc reaches it
  unnoticed 5 % and 2 % at level 1 with `lantern_hooded`'s `beacon` 3 (it was 2: 10.5 % and
  4.5 %), which is §8's "about 1 in 25"; the dice for the mean thief say 2.1 % and 0.8 %. At
  Stealth 100 it plays 44.5 % and 32.5 % against the dice's 36 % and 25 %.
- **The dark at Stealth 100**: the goblin and the orc 83.5 % and 78 % against the dice's 91 % and
  85 %, the goblin (speed 1050) getting an extra look now and then and both walking to the sound.
  This is accepted, about 7.5 points under for a cause of play, not of the numbers (for the owner
  if it matters).

**Creatures approaching the player.** A level-1 player (Willpower and Spot 0, normal eyes, no
darkvision: they see a creature only in light), a creature walking straight at them from 6
cells. The chance it arrives beside them **still unnoticed** (never on the screen), and the
player's chance to notice it at one look at 6, 3, and 1 cells in a lit room:

| Creature (passive before distance and light) | Lit room, no light of the player's | Dim room (50) | Dark room, the player's lantern open (seen from 4 cells) | Lit room, lantern open | Per look in a lit room: 6, 3, 1 cells |
|---|---|---|---|---|---|
| Goblin, kobold (Dexterity +1, untrained) | 0 | 0 | 0 | 0 | 85 %, 100 %, 100 % |
| Barrow spider (+3, Stealth 50: +16) | 17 % | 47 % | 2 % | 0.1 % | 2 %, 25 %, 54 % |
| Cat (+4, Stealth 60: +18) | 36 % | 69 % | 8 % | 0.9 % | 0, 15 %, 38 % |
| Darkling (+3, Stealth 60: +17) | 26 % (in play 46.5 %) | 58 % (in play 95 %) | 4.6 % (12.5 %) | 0.4 % (4.5 %) | 0.7 %, 19 %, 46 % |
| Drow assassin (+7, Stealth 140: +24) | 91 % (in play 95.5 %) | 99 % (98 %) | 58 % (70 %) | 29 % (47.5 %) | 0, 0, 7 % |

In a dark room without a light of their own the player sees none of them by sight at all; they
are heard or not (§5.3). So: an ordinary creature is seen as soon as it is in view; a real lurker
gets to the last step about a third to a half of the time in a lit room; the player's open
lantern is their watchman; the drow assassin, met at level 30 by a player with Willpower and Spot
of their own, is a level-1 player's nightmare, as it should be.

The creatures' passives are their own Dexterity (`stats`) and Stealth (`skills`) as the data
gives them, the same check as the player's. In play (the §2 harness, #2918, seeds 1–200) a
creature faster than the player takes fewer of their looks: the darkling and the drow assassin
(speed 1400) cover the 6 cells in about 4 of the player's turns. So their Stealth is set for the
figures in brackets, measured, to land on the first draft's targets (the darkling's 47 %, 78 %,
13 %, 2 %; the assassin's 95 %, 100 %, 67 %, 39 %): the darkling's 100 → 60 brings the lit room
and the lanterns onto them (46.5 %, 12.5 %, 4.5 %). Its dim room stays at 95 %: it is `shadowy`,
hidden on a dim cell whatever the check says, which is the fey's nature and accepted. The
assassin's 160 → 140 takes one point of Hide off (120 would take two): 95.5 %, 98 %, 70 %,
and 47.5 % with the player's open lantern in a lit room, 8.5 over, where 160 gave 56.5 %.

These are the tuning targets (§8); the numbers live in data and move there. The built slices
rerun the §2 harness to confirm them in play, where creatures also move and hear.

## 5. Hearing: the same check, staged by its margin

### 5.1 The rule

Hearing works exactly like noticing (the owner: "make listening and silently moving contest exactly
similar mechanically"). Every time a noise reaches an actor that does not see its source (§4.1: not
noticed, out of its sight, or invisible to it), **the listener rolls 2d12 + Willpower + Listen ≥
`[notice] base` + the noise's passive**. Made, it hears the noise; failed, it hears nothing. No
automatic results. One keyed draw pair, `hear/<listener>/<noise>`. The same for the player and for
creatures.

| Term | Value |
|---|---|
| **Base** | the same 4 |
| The listener's Willpower modifier and **Listen** (§9) | Listen: its Listen skill's `listen` benefit (Spot's curve: +8 at 100, +12 at 200; replaces today's 1 per 10 points off the threshold) + its type's `ears` + its Listen talents (Keen ears +2, Tracker +2, the profane Predator's senses +2) |
| The mover's Dexterity modifier | as in noticing (none for a noise no actor made: a trap) |
| Its **Quiet** (§9): Stealth's **`quiet`** + its Quiet talents (Light step +2, the thief's Skulk +2, Silent tread +4, Heavy-footed −2) | `quiet`: the same curve as `hide`: +12 at 15, +16 at 100, +20 at 200; Quiet counts on its steps and doors only, as today (not its blows or its voice) |
| **Distance** | the same scale as noticing (−4 beside, 0 at 3, +2 a cell beyond, at most +6), counted in the cells the sound travelled: (loudness at the source − loudness at the listener) / 10, so a closed door's muffle of 30 counts as 3 cells |
| **Loudness**: the noise's own, at its source | (60 − loudness) / 10, rounded down: a step of 60 is 0, a goblin's 120 is −6, a darkling's 15 is +4; a blow (60) 0, a kick at a door (100) −4 |
| **Busy** | +4 when the listener is busy (§4.2) |

The loudness at the source is today's, with every loudness factor but Stealth: the walker's
`footsteps`, the terrain's `step_noise`, burden (×1.25 Burdened, ×1.5 Strained), the stealth
affix (of Stealth) and the profane gifts' footsteps (Soft-footed, Tailed, Lead-footed, Hoofed),
a special room's echo or hush, and Silent tread's attacks (half their noise, `attack_noise_percent`, kept by the owner); Silent tread's unburdened step makes none at all. Stealth's
percent off steps goes, and so do the talents' (Light step, Heavy-footed): they are Quiet now
(§9), so nothing is counted twice. Mail itself makes no noise today and
still does not; its weight does, as burden. A sound is heard only where it **arrives** (loudness
left above 0: a step of 60 reaches 5 cells, a cat's 10 none), as propagation already stops.

**The stage is the margin.** How far the roll beats the number needed decides what the listener
learns of where the noise was (`[heard]` in data):

| Made by | Stage | The cells it may pick | Odds of the true cell |
|---|---|---|---|
| 0 to 4 | **faint** | the source's cell and its 8 neighbours | 1 in 9 |
| 5 to 9 (`clear = 5`) | **clear** | the source's cell and its 4 orthogonal neighbours | 1 in 5 |
| 10 or more (`loud = 10`) | **loud** | the source's cell | 1 in 1 |

- **The pick**: one keyed draw (`guess/<listener>/<turn>`), even odds among the cells of the set
  that sound passes (never a wall, the cells `noise::rough_place` already walks), but its own
  cell and a cell where it sees someone standing. It does not strike out cells that look empty to
  it: an unseen character's cell always does.
- **The player** hears the same way: a sound's marker is drawn on the picked cell, at its stage
  (`noise::Volume`'s faint, clear, loud now come from the margin); `rough_place`'s own blur goes.
  The kind of sound is known as today; who made it, never.
- **Invisibility** is not in it (the owner: it quiets nothing).
- **The type's hearing threshold goes.** Each type's `hearing` (the faintest loudness it hears,
  5 to 22 over 300 types) is turned once into `ears` = (12 − hearing) / 2, rounded down: a cat
  or a rat (6, 5) +3, the player (10) +1, a goblin or an orc (12) 0, a kobold (15) −2, the
  dullest (22) −5. A type without it stays deaf. Every reader of `Actor::hearing` moves to the
  check (noise, the dens below, talk's overhearing, the spell rule that reads it, the overworld
  lookout's ears).
- **Dens** (`world/creatures/den.rs`): a sleeper in a den wakes on a noise it hears **loud**
  (the den's `wake = 200`, "twice its threshold", becomes the stage `"loud"`).

For example, an untrained fighter's step (60) 3 cells from a goblin (Willpower + Listen −1:
Willpower −1, ears 0): needed 4 + 0 + 0 + 0 + 0 − (−1) = 5; heard on 5 or more, 138 ways in 144,
96 %; clear on 10 or more, 75 %; loud on 15 or more, 55 ways, 38 %. A level-1 thief's step
(Dexterity +1, Quiet +12) beside it: needed 4 + 1 + 12 − 4 + 0 + 1 = 14, heard 46 %; loud only on
a 24, 0.7 %.

### 5.2 What it gives: a mover heard

The chance a step is **heard**, and in brackets **heard loud** (the exact cell), at 1, 3, 5, and 6
cells, straight, no doors. Listeners (Willpower + Listen): kobold −3, goblin −1, skeleton +6
(Willpower +5 and ears +1). Movers: Dexterity 0 untrained, +1 the thieves; a fighter in mail is as
loud as their burden.

| Mover (its step) | Goblin: 1 / 3 / 5 / 6 cells | Kobold: 1 / 3 / 5 cells | Skeleton: 1 / 3 / 5 cells |
|---|---|---|---|
| Untrained (60) | 100 % (69 %) / 96 % (38 %) / 81 % (15 %) / out of reach | 99 % (54 %) / 90 % (25 %) / 69 % (7 %) | 100 % (98 %) / 100 % (85 %) / 100 % (62 %) |
| Fighter in mail, Burdened (75) | 100 % (81 %) / 99 % (54 %) / 90 % (25 %) / 81 % (15 %) | 100 % (69 %) / 96 % (38 %) / 81 % (15 %) | 100 % (100 %) / 100 % (93 %) / 100 % (75 %) |
| Fighter, Strained (90) | 100 % (85 %) / 100 % (62 %) / 93 % (31 %) / 85 % (19 %) | 100 % (75 %) / 98 % (46 %) / 85 % (19 %) | 100 % (100 %) / 100 % (96 %) / 100 % (81 %) |
| Level-1 thief (Stealth 17) | 46 % (0.7 %) / 19 % / 4 % / out | 31 % / 10 % / 0.7 % | 90 % (25 %) / 69 % (7 %) / 38 % |
| Stealth 100 | 19 % / 4 % / 0 / out | 10 % / 0.7 % / 0 | 69 % (7 %) / 38 % / 15 % |
| Stealth 200 | 4 % / 0 / 0 / out | 0.7 % / 0 / 0 | 38 % / 15 % / 2 % |

(Where no bracket is given, heard loud is under 1 % for the thieves.) The Stealth 100 and 200 rows
keep Dexterity +1; §4.7's moderate thief has +2 and +8 there, so a goblin beside them hears a step
15 % of the time at Stealth 100 and never at 200 (§8). So an untrained walker is
heard every step nearby, mostly to the cell; a thief is heard now and then, faintly, and a keen
skeleton hears even a master beside it a third of the time.

### 5.3 What it gives: the player hearing creatures

A level-1 player (Willpower + Listen +1: its ears), creatures stepping at 1, 3, and 6 cells:

| Creature (its step) | 1 cell | 3 cells | 6 cells |
|---|---|---|---|
| Goblin (120) | 100 % (98 %) | 100 % (85 %) | 98 % (46 %) |
| Orc warrior (130) | 100 % (100 %) | 100 % (93 %) | 100 % (62 %) |
| Kobold (80) | 100 % (85 %) | 100 % (62 %) | 85 % (19 %) |
| Skeleton (60) | 100 % (81 %) | 99 % (54 %) | out of reach |
| Darkling (15, Stealth 100) | 4 % | out of reach | out of reach |
| Drow assassin (30, Stealth 160) | 0 | out of reach | out of reach |
| Cat (10), barrow spider (silent) | out of reach | out of reach | out of reach |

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
in the dark beyond its darkvision) finds it **unaware**: it is a **sneak attack**, rolled without
the target's Dexterity and Dodge (`World::unaware` becomes "does not see the attacker now",
whatever it hunts). Rules the same for creatures striking the player: a barrow spider the player
has not noticed bites with a sneak attack.

What a sneak attack does is the thief design's (§9.8): **×2 damage** (the attacker's sneak
multiplier), Protection once, criticals stacking, and **no initiative check and no Surprised**
(both retired); the target is aware after it. So an invisible thief striking the creature that
has been chasing them and one striking a creature that never noticed them strike alike. If this
design's slice lands before the thief design's slices 1 and 2, the unseen blow carries today's
sneak dice, and the initiative check is made only when the target **had not noticed** the
attacker, until those slices retire them.

That is 3.5's "denied Dexterity against the unseen", 5e's advantage against the unseen, and
Baldur's Gate's backstab from invisibility, and it is what today's rule already does for a
creature struck from the dark that never saw you.

## 8. The targets

From §4.7 and §5 (a single awake creature; §2 has today's numbers). The owner judges these. An
untrained hider walking up to a watcher arrives unnoticed under 1 time in 500, in any light. The
thief's Dexterity grows moderately with their Stealth (§4.7; the owner, 2026-12-05): +1 at
Stealth 17, +2 at Stealth 100, +8 at Stealth 200, against §2's watchers.

| Situation | Today | Level-1 thief (Stealth 17) | Stealth 100 (Dexterity +2) | Stealth 200 (Dexterity +8) |
|---|---|---|---|---|
| Approach in the dark, no light (goblin, orc) | about 1 in 2 | about 2 in 5 | about 9 in 10 | certain |
| The same, the creature busy with someone else | about 1 in 2 | about 4 in 5 | certain | certain |
| Approach in a dim room (50) | never | about 1 in 5 | about 3 in 4 | certain |
| Approach in a lit room (100) | never | about 1 in 25 | about 2 in 5 | certain |
| Approach with the hooded lantern, dark | about 1 in 2 | about 1 in 25 in play (the dice for the mean thief: 1 in 50; `beacon` 3, §4.7) | about 1 in 3 | certain |
| Approach with the lantern open, dark | never | never | about 1 in 15 | about 24 in 25 |
| Approach with the lantern open, lit room | never | never | under 1 in 100 | about 4 in 5 |
| A kobold, its torch lit (dark room) | never | about 1 in 150 (busy: 1 in 9) | about 1 in 6 | about 24 in 25 |
| A skeleton (Willpower +5), dark | about 1 in 3 | about 1 in 30 (in play about 1 in 8: §4.7) | about 1 in 3 | certain |
| A step heard by a goblin beside them | always, to the cell | about 1 in 2, almost never to the cell | about 1 in 7 | never |
| Waiting for a goblin to step beside: the free blow as a sneak attack (Lurk, §9.4) | the blow always; the dice about 1 in 2 in the dark, never in light | with Lurk (level 6) at Stealth 17: 99 % dark, 78 % lit | 100 % dark, 99 % lit | 100 % |
| Each blow while invisible (§7.2) | 0 once it hunts you | a sneak attack on every blow (no initiative check: §9.8) | as level 1 | as level 1 |
| After the opener | Surprised (failed initiative) gives the next blow; feint, Stunned, Exploit | the thief design (§9.8): Stunned, striking unseen, and getting back to unseen (Skulk, Lurk, Vanishing act); Surprised, Exploit, and the Feint ability retired, the feint rider's Stagger not unaware | as level 1 | as level 1 |

Creeping up on the player (level 1, Willpower and Spot 0): a goblin or kobold, never; a barrow
spider across a lit room about 1 in 6, a cat about 1 in 3, a darkling about 1 in 2 (in play, with
its Stealth 60 and speed 1400: §4.7); with the player's lantern open, 1 in 1000 to 1 in 25 for
those three (a lit room). Each creature's check uses its own Dexterity and Stealth as the data
gives them.

So: **the untrained never sneak; the level-1 thief's opener is a real chance in the dark, a good
one against a creature busy with someone else, and a long shot in light or with any light of
their own; Stealth 100 makes the dark reliable and the light a gamble; Stealth 200 makes §2's
watchers no match even in light, and leaves an open lantern in a lit room the one real risk.**
Against watchers of the thief's own level (their Willpower grows too, §4.7) each of the Stealth
100 and 200 columns is about one point of passive harder than the first draft's: Stealth 100 about
3 in 4 in the dark and 1 in 5 in light, Stealth 200 about 24 in 25 in the dark and 2 in 3 in light. A thief above the
moderate curve (Dexterity lived by, the Lynx, `of_stealth`) beats all of these, by design. Repeated sneak attacks come from Stunning,
from striking unseen, and from getting back to unseen (the thief design, §9.8). No flanking.

The level-1 thief's figures here and in §4.7, §5.2, and §9 are **without Skulk** (the thief
design's level-1 talent, +2 Hide and +2 Quiet, §9.8): with it each moves as Shadow-wise's and
Light step's rows in §9.3 do (arriving beside a goblin unnoticed in the dark 47 % → 69 %, in a lit
room 5 % → 17 %; a step heard beside 46 % → 31 %). In play (the §2 harness, #2917) the dark goes
44.5 % → 60.5 %, a goblin walking to the sound now and then, and the lit room 6.5 % → 17.5 %;
accepted, a level-1 row.

## 9. The talents: Hide, Quiet, Notice, Listen

The owner's third round (#2552, 2026-12-03: "the stealth and perception talents consolidated")
and fourth (stillness and Lurk, which supersedes "Lurk out of scope"), and the leftovers (Silent
tread's quieter attacks kept; Blood-nosed renamed Predator's senses), final: the talents' table
in §9.2 is the owner's, and so are the rule that **a talent named for one sense affects only that
sense**, stillness, and the passive Lurk (§9.4). The thief design adds Skulk and sets the sneak
attack the Lurk blow is (§9.8). The hidden-object talents (Alert, Unblinking,
Second sight, Always a way, Stone sense) are a separate cleanup. The rolls themselves are §4.2
and §5.1, unchanged; this section only names their sides and says what the talents add.

### 9.1 The four stats

Every actor has four stats, each a sum, each a **flat** bonus to one roll:

| Stat | Whose | Added to | Made of |
|---|---|---|---|
| **Hide** | the hider's | the watcher's noticing check, on the hider's side (its passive, §4.2) | Stealth's `hide` + Hide talents |
| **Quiet** | the mover's | the listener's hearing check, on the mover's side (its passive, §5.1), on steps and doors | Stealth's `quiet` + Quiet talents |
| **Notice** | the watcher's | its own noticing check | Spot's `spot` + Notice talents |
| **Listen** | the listener's | its own hearing check | the Listen skill's `listen` + its type's `ears` + Listen talents |

So noticing is **2d12 + Willpower + Notice ≥ 4 + Dexterity + Hide + distance + light − beacon +
busy**, Hide counting **stillness** on a wait turn (+2, the thief's Lurk +4 more: §9.4), and
hearing **2d12 + Willpower + Listen ≥ 4 + Dexterity + Quiet + distance + loudness + busy**: the
two contests read alike, as the owner asked. Only the player has talents; a
creature's four stats are its skills' benefits and its ears (§4.6), so the rule is the same for
everyone and a creature without those values has 0.

The owner's rule, applied: a sight talent touches only Hide or Notice, a sound talent only Quiet
or Listen, a smell talent only smell. Tracker, named for neither sense alone, gives both; so do
the thief's Skulk (+2 Hide, +2 Quiet: "moving stealthily in general", the owner, thief design)
and Predator's senses (smell and +2 Listen: renamed by the owner so the name names no one
sense). Talents
add **flat** points, never a percent of a noise: the footsteps percent (`footsteps_percent`) stays
only on the noise itself (the of Stealth affix, the profane gifts' feet, §5.1), which every
listener hears alike.

Four effect kinds, each `{ value }`, summed: `hide` and `quiet` (the stealth effects,
`talent/stealth.rs`), `notice` and `listen` (the senses, `talent/senses.rs`; `listen` replaces
`hearing`, which was points off the hearing threshold that §5.1 removes).

### 9.2 The talents

Who has each today (talents/*.toml, classes/*.toml, horoscope.toml) and what it becomes:

| Talent | Who gets it | Today | Becomes |
|---|---|---|---|
| **Light step** (kept as one talent) | Finesse pick (Dexterity 12) | sure step and pit-proof (traps); footsteps 40 % quieter; silent doors | the trap effects as now, **+2 Quiet** |
| **Shadow-wise** (new) | Shadow pick | — | **+2 Hide** |
| **Sharp-eyed** (new) | Shadow pick | — | **+2 Notice** |
| **Keen ears** | Shadow pick; **and the Griffin's birth gift** (Watchful's place) | hearing +2 | **+2 Listen** |
| Watchful | the Griffin's birth gift | hearing +3; footsteps placed exactly | **cut**, into Keen ears |
| **Heavy-footed** (a flaw) | the Wyvern's birth flaw | footsteps 25 % louder | **−2 Quiet** |
| **Skulk** (new; the thief design's) | thief, level 1 | — | **+2 Hide, +2 Quiet** (§9.8) |
| **Silent tread** (renamed from Hide in plain sight) | thief, level 50 | unburdened, steps make no sound; attacks 50 % quieter | **+4 Quiet**; unburdened, your steps make no sound, and your attacks are 50 % quieter (both as now; the attacks kept by the owner) |
| **Tracker** | ranger, level 6 | hearing +3; every sound placed exactly | **+2 Listen, +2 Notice** (the exact placing is cut: the staged hearing of §5.1 covers it) |
| **Stalker's eye** | ranger, level 2 | sees which creatures in view have not noticed you | unchanged: it reads the per-pair noticed sets (§4.1): a creature "has not noticed you" when its set lacks you |
| **Quiet delver** → **Off the beaten track** (§9.5) | Delver pick | arrivals on the level twice as far apart | the effect unchanged; leaves the stealth family |
| **Blood scent** | Shadow pick (darkvision) | senses bleeding creatures within 9 cells "as if you saw them" | the effect unchanged, **worded as smell** |
| **Blood-nosed** → **Predator's senses** | a profane gift (greater boon) | scent of bleeding creatures within 8 cells; hearing +2 ("and hear more keenly") | the effects unchanged, renamed (the owner: the name must not name one sense); `hearing` +2 becomes **+2 Listen** |
| **Familiar's sight** → **Familiar's senses** | witch, level 25 | the familiar's eyes and nose are hers | the effect unchanged, renamed (sight and smell) |
| **Inner light** | the Phoenix's birth gift | always sheds the `ember` light | unchanged; under §4.4 a carried light, so **a beacon** |
| **Lurk** | thief, level 6 | an ability (`use:lurk`, the abilities menu): a wait in ambush with the Lurking status; a hostile stepping beside takes a blow at once, unaware unless it was hunting the thief | **passive** (no ability, no key): on a wait turn **+4 Hide more** (+6 with stillness), and the free blow, a sneak attack, on a hostile stepping beside unnoticed, one a turn (§9.4) |

How the moves weigh against today, on an ordinary step of 60 (§5.1's loudness term, (60 −
loudness) / 10, rounded down): Light step's 40 % off was a step of 36, +2; Heavy-footed's 25 %
on was 75, −2. So both keep their weight for the commonest step and stop scaling with a loud one.
Silent tread's +4 counts only when the thief is burdened; unburdened their steps make no noise at
all, so there is nothing to hear. Its quieter attacks act on the noise itself (a loudness factor,
§5.1), not on Quiet, which counts on steps and doors only: a blow half as loud is heard as any
half-as-loud noise.

**Familiar's senses and Blood scent under noticing.** Smell is not sight: what the nose finds is
shown whether noticed or not (§4.5: senses beyond sight show what they show), as today. The
familiar's **eyes** are an ally's: through them the witch sees what the familiar has noticed (its
own per-pair set, its own checks), not more. Neither lets the player notice by sight; a creature
smelled is not thereby noticed, and the sneak and unaware rules (§7.2) still read the sight sets.

### 9.3 What they give

From the dice exactly, as in §4.7 and §5.2 (level-1 thief: Dexterity +1, Stealth 17).

| Situation | Without | With |
|---|---|---|
| Thief arriving beside a goblin unnoticed, dark | 47 % | Shadow-wise: 69 % |
| The same, lit room (100) | 5 % | Shadow-wise: 17 % |
| The same, an orc warrior, dark | 36 % | Shadow-wise: 58 % |
| An untrained kobold creeping up on a goblin, dark | 0 | Shadow-wise: 0.05 % |
| Thief's step heard by a goblin, beside / 3 cells | 46 % / 19 % | Light step 31 % / 10 %; Silent tread (burdened) 19 % / 4 %; both 10 % / 0.7 % |
| Untrained step heard by a goblin, beside / 3 cells | 100 % / 96 % | Light step 99 % / 90 %; Heavy-footed 100 % / 99 % |
| A creature arriving unnoticed beside a level-1 player, lit room: barrow spider / cat / darkling | 17 % / 36 % / 47 % | Sharp-eyed 5 % / 17 % / 26 %; with Tracker too (+4) 1 % / 5 % / 10 % |

A +2 talent is a real step for the trained (each +2 roughly doubles or halves these odds) and
next to nothing for the untrained: the default world stays as if there were no stealth rules.

### 9.4 Stillness and Lurk (the owner's fourth round)

**Stillness, universal.** On a **wait turn** anyone gets **+2 Hide** (`[notice] still = 2`). A wait
turn is one whose last action was a wait: for the player, Wait/search (`s`, Num5), searching for
turns (`S`, each turn of it), and resting (`b`, each turn of it); for a creature, an AI wait
(standing at its post, a lurker's wait, `lurk.rs`). It counts at every look made at the hider
until its next action. It is a sight term only (Hide): standing still already makes no noise
(§6), so hearing has nothing to add. A creature that lurks (the barrow spider, the meenlock) gets
it while it waits, as anyone does.

**Lurk becomes passive** (the thief's, level 6; no ability, no key, no status):

- on a wait turn the thief gets **+4 Hide more** (+6 in all);
- a hostile that **steps beside the thief during a wait turn without having noticed them** takes
  the thief's **free blow at once**: a sneak attack at the thief's own sneak multiplier, whatever it has reached (×2 at base, more with daggers, Ambusher, and the thief's steps; thief design, §9.8), flat-footed
  (rolled without the target's Dexterity and Dodge), with **no initiative check** (the owner's
  fourth round named one; the thief design, approved after it, retires the check and says so of
  this blow). **At most one such free blow per turn** (the owner: "can't murder multiple
  enemies"; no talent lifts it, Master thief included). A hostile that had noticed the thief gets
  none;
- the blow makes its target notice the thief (§4.1, being struck), and it ends a search or a rest
  of several turns as a hostile in view does (decided here). It sets no mark: the thief design
  retires the mark with the openings (its slice 3; until then it sets it as today's lurk blow
  does, `mark.rs`). The gatekeeper rule that reads lurking (`free_blow.rs`) reads "waits
  with Lurk" instead.

The creature's step beside comes before its next look, so the blow lands on what its looks on the
way decided (looks from 5 cells in the dark, 6 in light, to 2). The chance a goblin, an orc
warrior, or a skeleton walking straight up to a waiting thief **reaches the cell beside them
unnoticed**, so takes the free blow (moving, as §4.7, to compare; then still +2; then with Lurk
+6):

| Thief, the room | Goblin: moving / still / Lurk | Orc warrior | Skeleton |
|---|---|---|---|
| Level 1 (Stealth 17), dark | 69 % / 85 % / 99 % | 58 % / 78 % / 98 % | 12 % / 27 % / 69 % |
| Level 1, dim (50) | 47 % / 69 % / 95 % | 36 % / 58 % / 91 % | 3 % / 10 % / 47 % |
| Level 1, lit (100) | 17 % / 36 % / 78 % | 10 % / 26 % / 69 % | 0.2 % / 1 % / 17 % |
| Stealth 100, dark | 95 % / 99 % / 100 % | 91 % / 98 % / 100 % | 48 % / 69 % / 95 % |
| Stealth 100, lit | 58 % / 78 % / 98 % | 47 % / 69 % / 95 % | 6 % / 17 % / 58 % |
| Stealth 200, lit | 91 % / 98 % / 100 % | 85 % / 95 % / 100 % | 36 % / 58 % / 91 % |

("Moving" here leaves out the look beside, so it is higher than §4.7's arrival, which counts it.
The Stealth 100 and 200 rows keep Dexterity +1; §4.7's moderate thief, +2 and +8, does better:
at Stealth 100 in light the Lurk blow comes 99 % of the time against a goblin and 69 % against a
skeleton, and at Stealth 200 always.)
An untrained hider waiting still (Dexterity +1, no Lurk) is reached unnoticed by a goblin in the
dark 0.8 times in 100, in light never: stillness alone is no stealth. The other way round, the
player walking up to a waiting barrow spider across a lit room arrives beside it without having
noticed it 36 % of the time (17 % were it moving), in a dim room 69 % (47 %): a lurker in its
lair is the ambush it should be.

So the thief's ambush is the reliable opener: in the dark, against anything but the keen, nearly
certain even at a level-1 thief's Stealth; in a lit room a good chance; a skeleton's Willpower still
makes it a gamble until Stealth is high.

### 9.5 Quiet delver: renamed, not cut

Its effect is the arrivals' clock (`spawn_every_percent`, `wiki/src/dungeons.md` "Arrivals"):
newcomers come half as often. No one hears anything there: the clock runs whatever you do, so a
name about sound promises a link to the hearing check that does not exist, and by the owner's
rule a sound name would have to act on Quiet. **Recommended: keep it as "Off the beaten track"**
(id `off_the_beaten_track`): "You keep to the dungeon's byways, so what lives there finds its way
to you only half as often." It names where you walk, not a sense. Kept, because it is the
Delver tree's one pick against the arrivals (the profane Marked by the deep is its opposite, on
the same kind), a choice a slow, careful player wants, and it touches no rule of this design;
cutting it would leave the tree a pick short for no gain. Its `systems` stays `["danger"]` (it
never was in "stealth").

### 9.6 Decided here (each one line to change)

1. **Light step's silent doors go.** The owner's table gives it its trap effects and +2 Quiet,
   and Quiet already counts on doors (§5.1); `silent_doors` has no other holder and goes.
2. **Silent tread keeps its quieter attacks** (the owner, 2026-12-03): `attack_noise_percent`
   (50, its only holder) stays on it beside +4 Quiet and the silent unburdened steps.
3. **The Griffin is born with Keen ears** in Watchful's place (`horoscope.toml`'s `grants`; a
   birth gift may be of any tree, the loader checks only that it exists). Keen ears stays a
   Shadow pick; the pick list already leaves out talents held.
4. **Shadow-wise and Sharp-eyed are Shadow picks without needs**, like Keen ears ("Stealth,
   hearing, eyes, and light"): the three are a set.
5. **Inner light's beacon**: `beacon = 1` on `ember` and 2 on `ember_full` (the full moon's) and
   `ember_glow` (Ember-veined): a faint glow of reach 1 or 2, less than a candle. A Phoenix is
   always a beacon, so never gets the distance or the dark bonus: the gift's "so does everything
   else" made exact.
6. **A wait turn** is the hider's last action a wait (the player's `s`, each turn of `S` and
   `b`; a creature's AI wait), counted at every look until its next action; Lurk's free blow ends
   a search or rest of several turns, sets the mark, and comes before the creature's next look.
7. **The `lurking` status goes** with the ability: nothing else uses it (the creatures' `lurks`
   is a type field of its own, `lurk.rs`, unchanged).
8. **Effect kinds that go**: `hearing` (becomes `listen`), `exact_sounds`, `exact_footsteps`,
   `silent_doors`; `lurk { status }` becomes `lurk { hide }`; `familiar_sight` becomes
   `familiar_senses` with the talent. `footsteps_percent` stays, for the profane gifts' feet;
   `attack_noise_percent` (Silent tread's), `sees_unaware`, `silent_unburdened`, `scent`,
   `spawn_every_percent`, `inner_light` stay.
9. **Predator's senses** (the owner's rename of Blood-nosed; the build may refine the name
   within the owner's rule, a name of no one sense): id `predators_senses`, a renamed file, the
   gift's weight, tier, line, relations, and description unchanged ("You smell blood from far
   off, wherever it runs, and hear more keenly." already names both).

### 9.7 The data changes

Every id renamed is a renamed file, with no alias: saves are pinned to the game version
(`docs/dev/merging.md` "The save format: pinned to the version"), so the PR says "saves change".

| File | Change |
|---|---|
| `talents/light_step.toml` | effects `sure_step`, `pit_proof`, `{ kind = "quiet", value = 2 }`; `footsteps_percent` and `silent_doors` out; `systems = ["traps", "stealth"]`; new description |
| `talents/shadow_wise.toml` (new) | `tree = "shadow"`, `effects = [{ kind = "hide", value = 2 }]`, `systems = ["stealth"]` |
| `talents/sharp_eyed.toml` (new) | `tree = "shadow"`, `effects = [{ kind = "notice", value = 2 }]`, `systems = ["awareness"]` |
| `talents/keen_ears.toml` | `{ kind = "listen", value = 2 }` for `hearing` |
| `talents/watchful.toml` | deleted |
| `horoscope.toml` | the Griffin: `grants = ["hoard_sense", "keen_ears", "set_in_ways"]` |
| `talents/heavy_footed.toml` | `{ kind = "quiet", value = -2 }` for `footsteps_percent` |
| `talents/hide_in_plain_sight.toml` → `talents/silent_tread.toml` | `id = "silent_tread"`, effects `silent_unburdened`, `{ kind = "quiet", value = 4 }`, `attack_noise_percent` kept; new description |
| `classes/08-thief.toml` | level 50: `talent = "silent_tread"` |
| `talents/tracker.toml` | effects `{ kind = "listen", value = 2 }`, `{ kind = "notice", value = 2 }`; `exact_sounds` out; `systems = ["hearing", "awareness"]`; new description |
| `talents/quiet_delver.toml` → `talents/off_the_beaten_track.toml` | `id = "off_the_beaten_track"`, effect unchanged; new name and description |
| `talents/blood_scent.toml` | new description only |
| `talents/familiars_sight.toml` → `talents/familiars_senses.toml` | `id = "familiars_senses"`, effect `familiar_senses`; its comment's `familiar_sight` too; description unchanged |
| `classes/10-witch.toml` | level 25: `talent = "familiars_senses"` |
| `lights.toml` | `beacon` on `ember` (1), `ember_full` (2), `ember_glow` (2) |
| `talents/lurk.toml` | `effects = [{ kind = "lurk", hide = 4 }]` (the passive: +4 Hide on a wait turn and the free blow); no class active; new description |
| `status/790-lurking.toml` | deleted (only Lurk used it) |
| `surprise.toml` | `[notice] still = 2` (§9.4) |
| `profane/blood_nosed.toml` → `profane/predators_senses.toml` | `id = "predators_senses"`, `name = "Predator's senses"`; `{ kind = "hearing", value = 2 }` → `{ kind = "listen", value = 2 }`; the scent, weight, tier, line, and description unchanged. The gift moves in the files' order, so the profane draws snapshot (`gift_table_tests__profane_ten_meals.snap`, which names it) changes: read its diff |
| `talents/README.toml` | the effect kinds of §9.6 (`hide`, `quiet`, `notice`, `listen` in; the four out; `familiar_senses`; `lurk { hide }` for `lurk { status }`) |

Code that names them (for the build, not this PR): the effect enums and sums
(`talent/stealth.rs`, `talent/senses.rs`, `talent.rs`, `noise.rs`, `perception/mod.rs`), the
wiki's text arms (`xtask/src/wiki/talents/stealth.rs`, `senses.rs`), `xtask/src/wiki/magic.rs`'s
example for the Stealth item effect (it names `light_step`, which no longer has a footsteps
percent: none, or `soft_footed`), and the tests that name the talents (`class_rogue_tests.rs`'s
Tracker and Hide in plain sight tests, `talent_tests.rs`, `body_talent_tests.rs`; `keen_ears` as
a free creation pick in a dozen fixtures stays valid). Lurk leaves the abilities registry: the
class active `ClassActive::Lurk` (`content/class.rs`, `ability.rs`, `class_ability.rs`,
`talent.rs`'s `A::Lurk`), `thief.rs`'s `lurk`, and "Too late to lurk." go; `lie_in_wait` and
`lurked` (`thief.rs`, `weapon_active.rs`'s `Technique::lurk`, `fight.rs`) read the wait turn and
the noticed set instead of the status; the abilities screen's snapshot case
(`screen_snapshots/abilities.rs`, "Lurk ready"), `lurk_tests.rs`, and `class_rogue_tests.rs`
follow. No `KeyCommand` names it.

**Language** (English is the data's `name` and `description`; Finnish in
`assets/lang/fi/lexicon/talent.toml`, the name with its Kotus class, and
`assets/lang/fi/data/talent.toml`, the description with its `of` hash, `cargo xtask lang --stamp
fi`; the classes to check with `cargo xtask lang --forms fi`). The game stays vague: no numbers.

| Id | English name | English description | Finnish name (lexicon) | Finnish description |
|---|---|---|---|---|
| `light_step` | Light step | You tread lightly: a trap you step onto may not go off under you, and you find it, and pits never catch you. Your steps are harder to hear. | unchanged (`Kevyt/43 askel/49`) | Astut kevyesti: ansa, jolle astut, ei ehkä laukea allasi, ja löydät sen, eikä kuoppa koskaan nappaa sinua. Askeliasi on vaikeampi kuulla. |
| `shadow_wise` | Shadow-wise | You know how to keep to the shadows: eyes pass over you more easily. | `Varjojen tuntija/12` | Osaat pysytellä varjoissa: katseet liukuvat ohitsesi helpommin. |
| `sharp_eyed` | Sharp-eyed | Little escapes your eye: you notice those who would stay out of sight sooner. | `Tarkka\|silmäinen/38` | Harva asia jää silmältäsi huomaamatta: huomaat näkyvistä pysyttelevät aiemmin. |
| `keen_ears` | Keen ears | unchanged ("You hear fainter sounds.") | unchanged | unchanged |
| `heavy_footed` | Heavy-footed | unchanged ("You are clumsy on the ground: your footsteps are louder.") | unchanged | unchanged |
| `silent_tread` | Silent tread | Your steps are hard to hear, and unburdened they make no sound at all; your attacks are quieter too. | `Äänetön/34*C askel/49` | Askeliasi on vaikea kuulla, ja kuormattomana ne eivät päästä ääntäkään; hyökkäyksesikin ovat hiljaisempia. |
| `tracker` | Tracker | Your senses are a hunter's: you hear and see what others miss. | unchanged (`Jäljittäjä/10`) | Aistisi ovat metsästäjän: kuulet ja näet sen, minkä muut ohittavat. |
| `off_the_beaten_track` | Off the beaten track | You keep to the dungeon's byways, so what lives there finds its way to you only half as often. | `Syrjäpolkujen kulkija/12` | Kuljet luolaston syrjäpolkuja, joten siellä asuvat löytävät tiensä luoksesi vain puolet niin usein. |
| `blood_scent` | Blood scent | You smell bleeding creatures in the dark from well beyond your darkvision, and know where each one is. | unchanged (`Veren vainu/1`) | Haistat verta vuotavat olennot pimeässä paljon kauempaa kuin pimeänäkösi ulottuu, ja tiedät, missä kukin on. |
| `familiars_senses` | Familiar's senses | unchanged ("You look out through your familiar's eyes, and smell through its nose what lurks in the dark or behind a door.") | `{ word = "Apurin aisti/5", plural_only = true }` | unchanged (moved to the new key) |
| `watchful` | — | deleted | deleted | deleted |
| `lurk` | Lurk | You lie in wait: while you wait, you are harder to see, and a foe that steps up beside you without having noticed you takes your blow at once, caught off guard. | unchanged (`Väijyntä/9*J`) | Väijyt: odottaessasi sinua on vaikeampi nähdä, ja vihollinen, joka astuu viereesi sinua huomaamatta, saa heti iskusi yllätettynä. |
| the ability `lurk`, the status `lurking`, the message `too_late_to_lurk` | — | `too_late_to_lurk` deleted (`en/messages/classes.toml`); the status's `name`/`start` go with its file | — | deleted: `fi/lexicon/ability.toml` `lurk`, `fi/lexicon/status.toml` and `fi/data/status.toml` `lurking`, `fi/messages/classes.toml` `too_late_to_lurk` |
| `predators_senses` (profane; was `blood_nosed`) | Predator's senses | unchanged ("You smell blood from far off, wherever it runs, and hear more keenly."), and its `line` unchanged | `{ word = "Pedon aisti/5", plural_only = true }` in `fi/lexicon/talent.toml` for `blood_nosed`'s `Veri\|nenäinen/38` (as Familiar's senses: genitive + plural *aistit*) | unchanged, moved to the new key in `fi/data/talent.toml` (description) and `fi/data/profane.toml` (line), restamped |

### 9.8 With the thief design

The thief design (`docs/design/thief.md`, approved in #2564) builds on this one and owns the
sneak attack and the thief's level table; this design owns noticing, hearing, the four stats,
stillness, and Lurk's passive rule. Where they meet:

| Piece | The thief design | Here |
|---|---|---|
| **The sneak attack** | ×2 damage (the sneak multiplier), before Protection, criticals stacking, flat-footed; no initiative check, no Surprised (both retired); the sneak dice retired | the unseen blow and Lurk's free blow are sneak attacks (§7.2, §9.4); today's dice and check only if this lands first |
| **Lurk** (thief 6) | the passive of §9.4; its free blow a sneak attack at the character's own multiplier (not a fixed ×2), flat-footed, **no initiative check**; at most one a turn, Master thief does not lift it | the same (§9.4); no mark once openings are retired |
| **Skulk** (thief 1, new) | +2 Hide and +2 Quiet, always (the owner: both senses fit the name) | in the Hide and Quiet sums (§4.2, §5.1) and the talents' table (§9.2); the thief design's data and language (its §9.1), not this design's §9.7 |
| **The feint** | the Feint ability retired for everyone; a rider on weapon attacks for anyone trained in Bluff that seldom Staggers; **Staggered is not unaware**; Practised feint +4 (thief and bard 12) | no part of noticing; a feint never makes a sneak attack (§3.2, §8) |
| **Silent tread** (thief 50) | "+4 Quiet; unburdened, silent steps" (the stealth design's rename) | the same, and its quieter attacks kept (the owner, after the thief design was written: §9.6) |
| **Ambusher** (Shadow pick) | needs **Stealth 50** (the owner; 30 today) and level 9; +1 to the sneak multiplier | unchanged here: not a stealth stat, so not in §9.2; Stealth 50 is +13 Hide and +13 Quiet on this design's curve (§4.2) |

The level-1 thief's numbers in this design leave Skulk out (§8's note). Build order: this
design's S6 before the thief design's slice 5 (which names Lurk, Hide, Quiet, and Silent tread);
the thief design's slices 1–4 need not wait for this one.

## 10. The data, the wiki, the docs; build slices

### 10.1 Data (every number)

`assets/data/surprise.toml`:

```toml
# Noticing and hearing (#2552): one check for both, every turn, for every actor.
# Noticing: at each look, for each hostile actor its sight reaches and it has not noticed, the
# watcher rolls 2d12 + Willpower modifier + Notice (Spot's `spot` + talents); it notices on
# `base` + the passive or more. No automatic results.
#   passive = Dexterity modifier + Hide (Stealth's `hide` + talents)
#           + distance: (cells − `neutral`) × `per_cell`, from `least` to `most`
#             (no bonus while the hider gives off light)
#           + light on its cell from all sources but its own, to the watcher's eyes: `dark` under
#             the eye's threshold (not while it gives off light), else −1 per `light_step` over
#             the threshold, at most −`light_most`
#           − the strongest light it gives off: that light's `beacon` (lights.toml), else `beacon`
#           + `busy` if the watcher saw another hostile it noticed within `busy_turns` turns
#           + `still` if the hider's last action was a wait (Lurk's `hide` more, talents/lurk.toml)
# Hearing: for each noise that reaches a listener that does not see its source, the listener
# rolls 2d12 + Willpower modifier + Listen (the Listen skill's `listen` + its type's `ears` +
# talents); it hears on `base` + the passive or more, the passive being noticing's with Quiet
# (Stealth's `quiet` + talents) for Hide,
# the cells the sound travelled for the distance, and [heard] `loudness` for the light terms.
# A noticed actor not seen for `memory_turns` turns is forgotten.
[notice]
enabled = true
base = 4
neutral = 3
per_cell = 2
least = -4
most = 6
dark = 2
light_step = 20
light_most = 10
beacon = 4
busy = 4
busy_turns = 5
still = 2
memory_turns = 20

# The stage a noise is heard at, by how much the hearing check was made: under `clear` faint
# (the source's cell and its 8 neighbours), under `loud` clear (and its 4 orthogonal
# neighbours), else loud (the source's cell). The loudness term: (`reference` − loudness at the
# source) / `per_loudness`, rounded down.
[heard]
clear = 5
loud = 10
reference = 60
per_loudness = 10
```

`[slip]` goes, and `[surprise] memory_turns` (moved). `skills/stealth.toml`: `slip` becomes `hide`
and `quiet` changes from a percent off steps to the check's term, both with the curve `[[0, 0],
[15, 12], [100, 16], [200, 20]]` (the `stalk` curve for the overworld stays). `skills/listen.toml`:
`hearing` (every 10) becomes `listen`, curve `[[0, 0], [100, 8], [200, 12]]`. `lights.toml`:
`beacon` on each light an actor carries (candle 2, lantern 6, `lantern_bright` 7,
`lantern_hooded` 3 since #2917, torch 8), its README line beside `hollow`. Creatures: `hearing` becomes
`ears` by §5.1's rule (a generated, one-time change across the types), Stealth, Spot, and Listen
per §4.6, and `creatures/README.toml`'s paragraphs on them. Room effects' `swarm.wake` becomes a
stage (`"loud"`). Language: "The kobold swings at empty air.", "Something bumps into you.", "The
kobold bumps into something." in `assets/lang/en/` and `fi/`. The talents, Lurk, and their
language: §9.7, every file.

### 10.2 Wiki pages and tables that change

| Page | Change |
|---|---|
| `wiki/src/skill-uses.md` "Slipping past" | becomes "Being noticed": the check, its terms, every turn, both ways |
| `wiki/src/sight.md` "When you see a cell" | a creature in sight is shown only once you have noticed it; how you notice |
| `wiki/src/light.md`, `wiki/src/lantern.md` | light on your square; your own light as a beacon (the `beacon` table); hooded is the least bad; out while invisible |
| `wiki/src/vision.md` | the eye's threshold also sets how light counts against a hider |
| `wiki/src/surprise.md` "Unaware" | slipping past → noticing; busy watchers; the unseen blow (§7.2); creatures sneak up on you too |
| `wiki/src/hearing.md` | hearing as the same check; the three stages by margin, for you and for creatures; swing (and its noise) and bump |
| `wiki/src/creature-tricks.md` "When you are invisible" | no light; heard and guessed; stand still; the unseen blow |
| `wiki/src/skill-benefits.md`, `skills.md` (Stealth, Spot, Listen) | `hide` and `quiet` on one curve; the four stats (§9.1): Hide, Quiet, Notice, Listen, each the skill's benefit plus talents |
| `wiki/src/skill-uses.md` "Being noticed" | stillness on a wait turn (`s`, `S`, `b`) |
| `wiki/src/creature-behaviour.md`, `creature-numbers.md`, `encounters.md` | the slip-past links; creatures that sneak; ears instead of hearing thresholds |
| `wiki/src/class-thief.md` "How to play" | one line: dark, no light at all, strike the busy; or wait still and let them come (Lurk) |
| `wiki/src/abilities.md` | the Lurk entry goes (no longer an ability) |
| `wiki/src/surprise.md` (Lurk's line), `stances.md`, `openings.md` | Lurk as passive: the wait turn, the free blow on the unnoticed, one a turn; the anchors move from `abilities.md#ability-lurk` to `class-thief.md#talent-lurk` |
| `wiki/src/familiars.md` | Familiar's senses (anchor `class-witch.md#talent-familiars-senses`) |
| `wiki/src/dungeons.md` "Arrivals" | Off the beaten track (anchor `talents-exploring.md#talent-off-the-beaten-track`) |
| `wiki/src/encounters.md` "Camping and foraging" | the camp's ears are Willpower + Listen (Keen ears, Tracker in it); Alert unchanged |
| `wiki/src/vision.md`, `creature-tricks.md` | Blood scent as smell; the scented shown but not noticed (§9.2) |
| `wiki/src/hearing.md` | Listen's talents: Keen ears, Tracker; Quiet's: Light step, Silent tread, Heavy-footed; no exact placing |
| `wiki/src/light.md`, `profane-gifts.md` | Inner light and Ember-veined are beacons |
| `wiki/TERMS.md` | "noticing", "beacon", "guessed square", "Hide", "Quiet", "Notice", "Listen", "stillness" |

Generated (`xtask/src/wiki/`): `slipping-past.md` (`skills.rs`) becomes `noticing.md`: the §4.7
per-look tables and the light and distance terms, from data and `check::ways`; `surprise-ladders.md`
(Stealth's `hide` and `quiet`); `surprise-rules.md` (the `[notice]` numbers, no `slip_turns`,
`memory_turns` moved); a beacon table from `lights.toml` (`sight.rs`); a hearing table
(`hearing.rs`: the §5.2 chances and stages); the creature numbers pages show Stealth, Spot,
Listen, and ears (`creatures.rs`). The talents' tables (`talents.rs`, its text arms in
`talents/stealth.rs` and `talents/senses.rs`: the four stats in, exact placing and silent doors
out, Silent tread's quieter attacks kept, Lurk's passive), so `talents-*.md`, the class pages' level tables (thief 6 and
50, witch 25), `horoscope.md` (the Griffin's Keen ears), the profane gifts' tables (Predator's
senses, its anchor from its new id), and `status-list.md` (Lurking gone) follow
from data; the §9.4 ambush table (`surprise.rs`). Worked example boxes: one noticing check, one
hearing check, one ambush from waiting.

### 10.3 Docs

`spec/04-perception.md` ("Creature sight", "Hearing", and the snapshot: unnoticed actors are
left out), `spec/10-combat.md` "Surprise and sneak attacks" (the slipping-past bullet, unaware,
the unseen blow), `docs/dev/surprise.md` (slip.rs → notice.rs, `Actor::noticed`),
`docs/dev/hearing.md` (the check, the stages, `ears`), `docs/dev/creatures.md` "The unseen" (the
unnoticed as unseen; swing, bump, paths ignore the unseen), `docs/dev/saves.md` if it lists the
actor's saved fields. For the talents and Lurk (S6): `docs/dev/surprise.md` (Lurk passive,
stillness, its table rows), `docs/dev/progression.md` (the `lurk` row), `docs/dev/hearing.md`
(Watchful, Tracker, Hide in plain sight's lines), `docs/dev/familiar.md` "Familiar's sight",
`docs/dev/companion.md` (its link), `docs/dev/character-creation.md` (Watchful),
`docs/dev/status-effects.md` and `docs/dev/combat.md`, `openings.md` (lurking, a lurk's blow),
`docs/dev/magic-items.md` (Hide in plain sight's name).

### 10.4 Slices (one PR each; each with core tests, a replay created and verified, and the wiki)

| Slice | What | Size |
|---|---|---|
| S1 | **Invisible sheds no light** (§7.1): `light/cache.rs`, a test per source kind, wiki `creature-tricks.md`, `lantern.md` | small |
| S2 | **Noticing by creatures** (§4.1–4.4, §7.2): `Actor::noticed`, `notice.rs` replacing `slip.rs`, the watcher's roll at the creature's look for any hider (player, ally, creature), busy, beacons in `lights.toml`, `hide` on its curve, `World::unaware` on the noticed set (the initiative check too, unless the thief design's slice 2 has retired it: §7.2), `Mind::missed` and `[slip]` out; the wiki and its tables | medium |
| S3 | **Noticing by the player** (§4.5, §4.6): the player's look in `perceive.rs`, the snapshot leaving out the unnoticed (`unseen_by_player`), `Mind::noticed` out and `memory_turns` moved, Spot training; a screen snapshot case for a creature unnoticed in view (shown nothing); the wiki (`sight.md`, `surprise.md`) | medium |
| S4 | **Hearing by the check** (§5, §6): the hearing check for creatures and the player, `[heard]`, `quiet` and `listen` as terms, `hearing` → `ears` across the types, dens on the stage, the stage's pick, swing at air with its noise, bump, paths ignoring the unseen, messages (en, fi), wiki | medium to large |
| S5 | **Creatures' Stealth, Spot, Listen** (§4.6): the values, the README, the creature tables | small |
| S6 | **The talents and Lurk** (§9): the four stats' effect kinds (`hide`, `quiet`, `notice`, `listen`), every talent change of §9.2 and file of §9.7, Watchful cut and the Griffin's grant, the four renames (Silent tread, Off the beaten track, Familiar's senses, Predator's senses), Lurk passive (its free blow, one a turn) with the ability and `lurking` out, `ember` beacons; English and Finnish; the talents' tables and pages; "saves change" | medium |

S1 and S2 are independent; S3 after S2; S4 after S1 and S2 (the tests of the invisible chase want
the light out, and "does not see" is S2's); S5 after S3; S6 after S3 and S4 (Notice is the player's
look, Quiet and Listen the hearing check). Stillness (`[notice] still`) is a term of the check, so
it is S2's; S4 drops the `exact_sounds` and `exact_footsteps` effects with the staged hearing and
words Tracker and Watchful without them, and S6 does the rest of the talents. After S3 and S4 the §2
harness is rerun, both ways (thief approaching; goblin and barrow spider approaching the player),
and its numbers put in the PRs.

## 11. Rejected, decided here, and still open

**Rejected:**

- **A stealth mode** (toggle, slowed walk): a new state and key for what skill, light, and
  distance already say.
- **Suspicion that builds over turns** (alert stages): a second state per pair; the every-turn
  check accumulates risk already.
- **Flanking** for sneak dice: rejected in the surprise design (decision 6), still out.
- **Guesses wider than the 3×3**: the owner set the set to the square and its neighbours.
- **Facing** (WoW's larger front cone): creatures have no facing.
- **A gate on `Mind::last_seen`**: a creature busy with another foe still has to notice you; it
  is only worse at it (busy).
- **Four light bands**: the owner chose a graded term.
- **The hider rolling against a fixed difficulty**, and automatic results on 2 and 24: the owner
  chose the watcher's roll against the hider's passive, the modifiers alone deciding.
- **A loudness threshold for hearing**: the owner chose the same contest as noticing.
- **Sharing what one creature noticed with its friends** (shouts, pack alerts): a new rule; each
  watcher notices for itself.

**Decided here** (details the decisions left open; each one sentence to change):

1. **Only hostile pairs check.** Actors not hostile to the watcher (allies, the neutral, a
   shopkeeper) are noticed at sight, so friends never vanish from view; a stance turned hostile
   keeps the entry made while it was not.
2. **The hider's own light is left out of its square's light** and counted only as the beacon;
   a beacon loses the dark bonus along with the distance bonus.
3. **The Stealth curve's low end**: +12 at 15 (the owner's sketch, +6 at 20, left a level-1
   thief at 1 in 100 in the dark), then +16 at 100 and +20 at 200 (§4.2).
4. **The distance bonus stops at +6** (6 cells), not +12, so untrained actors across a lit room
   see each other almost at once (§4.2).
5. **Spot and Listen keep a gentle curve** (+8 at 100, +12 at 200): the watcher's side rests on
   Willpower and the low base, and a trained watcher trims a trained hider's edge rather than
   cancelling it. Giving them Stealth's steep curve would make a level-1 thief's Spot (2d4+4)
   worth +7 and let any trained player see through every creature's Stealth.
6. **Hearing's terms**: the mover's Dexterity counts, as in noticing; distance is counted in the
   cells the sound travelled (doors muffle as cells); the loudness term is 1 per 10 from a step
   of 60; the stages are made by 0–4, 5–9, and 10 or more; the types' hearing thresholds become
   `ears` by one formula; dens wake on a loud hearing.
7. **Busy** is "saw another hostile it had noticed within 5 turns", read from the noticed sets;
   it counts for hearing too.
8. **Being hurt** no longer reveals a hider (today it ends a slip); only being struck by the hider
   does, or seeing it attack.
9. **The talents** (§9.6): Light step's silent doors go by the owner's table; the Griffin is
   born with Keen ears; Shadow-wise and Sharp-eyed are Shadow picks without needs; Quiet delver
   is kept as Off the beaten track; `ember` beacon 1; a wait turn is the last action a wait; the
   `lurking` status goes.
10. **With the thief design** (§9.8): its sneak attack (×2, no initiative check, no Surprised)
    is the unseen blow's and Lurk's; Lurk's blow sets no mark once openings are retired; the
    level-1 thief's figures here leave its Skulk out.

**Decided by the owner, the leftovers** (#2552, 2026-12-03; written in above):

1. **The kobold's own torch** counts against the hider, as designed: "emergent gameplay" (§4.3).
   A level-1 thief creeps up on a torch-bearing kobold about 1 time in 150 (1 in 9 if it is
   busy; Stealth 200: 1 in 2); the busy and the torchless are the thief's marks.
2. **No cue** for an unnoticed creature in view (§4.6): the snapshot omits it; its sounds are
   heard as any.
3. **Silent tread keeps its quieter attacks** (§9.2, §9.6): `attack_noise_percent` stays.
4. **Blood-nosed is renamed Predator's senses** (fi *Pedon aistit*), its effects kept: the
   scent of bleeding creatures within 8 cells and +2 Listen (§9.2, §9.6, §9.7). The build may
   refine the name within the owner's rule (a name of no one sense).

**Still open** (for the owner): nothing. The numbers are data, to be tuned; the owner judges
§8's targets as the build's reruns of the §2 harness give them.
