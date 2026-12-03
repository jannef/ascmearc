# Ascmearc — Stealth and invisibility: noticing and hearing by one check

Design document for the owner's review (#2552, 2026-12-03), written against `origin/main` at
f4c8bea71 and revised to the owner's two rounds of decisions on the issue and the direction that
hearing works like noticing (all 2026-12-03). Nothing here is built; §9 cuts it into slices. It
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
- **The watcher rolls; the hider does not**: 2d12 + Willpower + Spot ≥ base + the hider's
  passive. **No automatic results** (2 does not fail, 24 does not succeed).
- The hider's passive: Dexterity + Stealth + **distance** (neutral at 3 cells) + **light on its
  square** (graded against the watcher's eyes) − **the light it gives off** (a beacon: no
  distance bonus) + **a busy watcher**.
- **Not trained-only, but untrained hiding is extremely unlikely**: the default world behaves as
  if there were no stealth rules. A low base and a steep Stealth curve.
- **Hearing is the same contest** ("make listening and silently moving contest exactly similar
  mechanically"): the listener rolls 2d12 + Willpower + Listen ≥ base + the mover's passive, and
  the margin it makes it by is the stage: just made, faint (the cell and its 8 neighbours); by
  more, clear (the cell and its 4); by more still, loud (the exact cell). Universal.
- `Mind::last_seen` keeps its own job (chasing) and is not used for stealth. The AI swings at
  the guessed square and may hit air (noisily) or bump into you. **Invisibility quiets nothing**
  and makes you **emit no light**. **Unseen blows carry sneak dice.** Creatures get Stealth,
  Spot, and Listen values in data where they should be sneaky or sharp (0 by default). Keep it
  simple.

## Contents

1. Summary
2. Today, measured
3. How other games do it (stealth; sneak attacks)
4. Noticing: one check for everyone, per pair
5. Hearing: the same check, staged by its margin
6. What the creature does with the square: swing, bump
7. Invisibility: no light, and the unseen blow
8. The targets
9. The data, the wiki, the docs; build slices
10. Rejected, decided here, and still open

## 1. Summary

| Piece | Today | Proposed |
|---|---|---|
| Who notices whom | Creatures see the player and each other at sight; one contest (slipping past) only when a creature would see the player by darkvision alone, once a stalk | **Every actor notices every hostile actor by one check, per pair, every turn**; the player too: a creature they have not noticed is **not in the snapshot** (§4) |
| The noticing check | The player rolls Dexterity + Stealth against Willpower + Spot, in the dark only | **The watcher rolls** 2d12 + Willpower + Spot ≥ 4 + the hider's passive: Dexterity + Stealth's `hide` + distance + light on its square − its own light + busy (§4.2) |
| Hearing | Heard when the loudness at the listener reaches its threshold; the exact cell | **The same check**: 2d12 + Willpower + Listen ≥ 4 + the mover's passive (Dexterity + Stealth's `quiet` + distance + the noise's loudness + busy); the margin gives the square: 3×3, plus-shape, or exact (§5) |
| The AI on the square | Goes to the exact cell; strikes only if you stand there | Beside the square it **swings at it**, even empty, with an attack's noise; on the way it may **bump into you** (§6) |
| Invisible | No creature sees you; your lantern still lights you | No creature sees you, and **every light of yours goes out** (§7.1) |
| Striking unseen | Sneak dice only on a target hunting no one | A blow from an attacker the target **does not see now** carries the sneak dice (§7.2) |
| Stealth's curves | `slip` +8 at 100, +12 at 200; `quiet` 60 % off at 100 | `hide` and `quiet`, both **+12 at 15, +16 at 100, +20 at 200** (§4.2, §5) |
| Creatures' Stealth, Spot, Listen | Spot on three types, Listen on one | Values on the sneaky and the sharp, 0 by default (§4.6) |

What does not change: the initiative check and Surprised, the sneak dice and their sources,
noise loudness and how sound travels, `Mind::last_seen`'s chase, the shadowy rule of "The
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
a sneak attack with the initiative check (§7.2). It may still hear the hider (§5), come to look,
and it checks again at every look.

**Training** (the player only, as today): each creature's look or listen the player stays
unnoticed or unheard by marks Stealth's `sneak` use; each creature the player notices by the
check marks Spot's `sight` use (today's "sighting a creature that has not noticed you").

### 4.2 The check

The watcher rolls **2d12 + its watch**; it notices the hider when the total is **at least
`[notice] base` + the hider's passive**. Nothing is automatic: a 2 can notice and a 24 can miss
when the modifiers say so. One keyed draw pair, `notice/<watcher>/<hider>` at the turn.

| Term | Value (all in `[notice]`, or the light's own `beacon`) |
|---|---|
| **Base** | 4: at even sides (all terms 0) the watcher notices on 4 or more, 141 ways in 144, **97.9 %** |
| The watcher's **watch** | its Willpower modifier + its Spot's `spot` benefit (unchanged: +8 at 100, +12 at 200) |
| The hider's Dexterity modifier | as ever |
| Its Stealth's **`hide`** (today's `slip`, renamed and steepened) | **+12 at Stealth 15, +16 at 100, +20 at 200**, straight between, from 0 at 0 (so +4 at 5, +9 at 12, +12 at 17 and 22, +14 at 60) |
| **Distance**: Chebyshev cells between them | (distance − 3) × 2: **−4 beside, −2 at 2, 0 at 3, +2 at 4, at most +6** (6 cells and more) (`neutral`, `per_cell`, `least`, `most`); **no bonus while the hider gives off light** (the penalty stays) |
| **Light on the hider's square**, to the watcher's eyes (§4.3) | +2 below the eye's threshold (not while the hider gives off light); above it −1 per 20 of light over the threshold, at most −10 (`dark`, `light_step`, `light_most`) |
| **The light the hider gives off** (§4.4) | less its strongest light's `beacon` (candle 2, hooded lantern 2, lantern 6, torch 8) |
| **Busy**: the watcher has noticed another hostile and saw it within the last 5 turns (`busy_turns`) | +4 (`busy`) |

The chance to be noticed at one look is the share of the 144 throws of 2d12 that reach the
number needed (`check::ways`, the dice exactly). For example, two untrained actors in the dark, 3
cells apart: needed 4 + 0 + 0 + 2 = 6; the throws under 6 are 1 + 2 + 3 + 4 = 10 ways, so
noticed 134 in 144, 93 %. A level-1 thief (Dexterity +1, Stealth 17: `hide` +12) beside a goblin
(Willpower −1) in the dark: needed 4 + 1 + 12 − 4 + 2 − (−1) = 16; 16 to 24 is 9 + 8 + … + 1
= 45 ways, noticed 31 %.

- **Per pair.** Each watcher has its own check and its own entry; a goblin that noticed you
  tells no one (no shouting rule: §10).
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
lights the thief it is looking at.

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
makes the player notice it too.

**Creatures' values** (their `skills`, `creatures/README.toml`; 0 when not given). Stealth gives
a creature `hide` and `quiet`; Spot is its watch; Listen its ear (§5). On the new curve the low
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
| Darkling (9) | 100 (+16) | — | — | lives in shadow (sneak attack already) |
| Meenlock (16) | 100 (+16) | — | — | lurks in the dark (sneak attack already) |
| Drow stalker (19) | 120 (+16) | 50 (as now) | 40 | its name |
| Invisible stalker (22) | 100 (+16) | — | 40 | soft steps: invisibility quiets nothing |
| Drow assassin (32) | 160 (+18) | 40 (as now) | 40 | its name |

Gatewarden (Spot 40) and deer (Listen 30) keep theirs. Spot keeps its gentle curve (+3 at 40,
+8 at 100): noticing rests on Willpower and the base, and a watcher's Spot only trims a hider's
edge (decided here, §10). The build slice may add a type or two of the same kind with the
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
| hooded lantern, dark | 62 % | 31 % | 31 % |
| lantern open, dark | 85 % | 62 % | 62 % |

**Arriving beside unnoticed**, by thief (all Dexterity +1; Stealth 17, 100, 200: `hide` +12,
+16, +20). Level-1 thief:

| Approach | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| dark, no light | 0.7 % | 47 % (22 %) | 36 % (14 %) | 3 % |
| dark, the watcher busy | 11 % (1 %) | 85 % (68 %) | 78 % (57 %) | 26 % (8 %) |
| dark, hooded lantern (or a candle) | under 0.1 % | 5 % | 2 % | under 0.1 % |
| dark, lantern open | 0 | 0.1 % | under 0.1 % | 0 |
| dim room (50) | under 0.1 % | 26 % (8 %) | 17 % (3 %) | 0.4 % |
| lit room (100) | under 0.1 % | 5 % | 3 % | under 0.1 % |
| lit room, the watcher busy | 0.7 % | 36 % (14 %) | 26 % (8 %) | 1 % |

Stealth 100:

| Approach | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| dark, no light | 11 % (1 %) | 85 % (68 %) | 78 % (57 %) | 26 % (8 %) |
| dark, the watcher busy | 46 % (18 %) | 99 % (98 %) | 98 % (94 %) | 69 % (45 %) |
| dark, hooded lantern | 2 % | 36 % (17 %) | 25 % (9 %) | 0.8 % |
| dark, lantern open | under 0.1 % | 5 % | 2 % | under 0.1 % |
| dim room (50) | 2 % | 69 % (45 %) | 58 % (33 %) | 10 % (1 %) |
| lit room (100) | 0.7 % | 36 % (14 %) | 26 % (8 %) | 1 % |
| lit room, the watcher busy | 12 % (2 %) | 78 % (57 %) | 69 % (45 %) | 17 % (3 %) |

Stealth 200:

| Approach | Kobold (its torch) | Goblin | Orc warrior | Skeleton |
|---|---|---|---|---|
| dark, no light | 46 % (18 %) | 99 % (98 %) | 98 % (94 %) | 69 % (45 %) |
| dark, the watcher busy | 82 % (60 %) | 100 % | 100 % | 95 % (87 %) |
| dark, hooded lantern | 23 % (5 %) | 83 % (67 %) | 73 % (53 %) | 16 % (5 %) |
| dark, lantern open | 2 % | 36 % (17 %) | 25 % (9 %) | 0.8 % |
| dim room (50) | 18 % (3 %) | 95 % (87 %) | 91 % (79 %) | 47 % (22 %) |
| lit room (100) | 12 % (2 %) | 78 % (57 %) | 69 % (45 %) | 17 % (3 %) |
| lit room, the watcher busy | 49 % (23 %) | 98 % (94 %) | 95 % (87 %) | 58 % (33 %) |

An untrained hider arrives unnoticed in none of these rows (at most 0.2 %, the busy goblin in the
dark). The kobold's torch lights the thief −1 at 5 cells to −7 beside it, so the commonest early
foe is the hardest to creep up on until the thief is good (§10, for the owner); the skeleton's
Willpower takes 5 off every passive.

**Creatures approaching the player.** A level-1 player (Willpower and Spot 0, normal eyes, no
darkvision: they see a creature only in light), a creature walking straight at them from 6
cells. The chance it arrives beside them **still unnoticed** (never on the screen), and the
player's chance to notice it at one look at 6, 3, and 1 cells in a lit room:

| Creature (passive before distance and light) | Lit room, no light of the player's | Dim room (50) | Dark room, the player's lantern open (seen from 4 cells) | Lit room, lantern open | Per look in a lit room: 6, 3, 1 cells |
|---|---|---|---|---|---|
| Goblin, kobold (Dexterity +1, untrained) | 0 | 0 | 0 | 0 | 85 %, 100 %, 100 % |
| Barrow spider (+3, Stealth 50: +16) | 17 % | 47 % | 2 % | 0.1 % | 2 %, 25 %, 54 % |
| Cat (+4, Stealth 60: +18) | 36 % | 69 % | 8 % | 0.9 % | 0, 15 %, 38 % |
| Darkling (+3, Stealth 100: +19) | 47 % | 78 % | 13 % | 2 % | 0, 10 %, 31 % |
| Drow assassin (+7, Stealth 160: +25) | 95 % | 100 % | 67 % | 39 % | 0, 0, 4 % |

In a dark room without a light of their own the player sees none of them by sight at all; they
are heard or not (§5.3). So: an ordinary creature is seen as soon as it is in view; a real lurker
gets to the last step about a third to a half of the time in a lit room; the player's open
lantern is their watchman; the drow assassin, met at level 30 by a player with Willpower and Spot
of their own, is a level-1 player's nightmare, as it should be.

These are the tuning targets (§8); the numbers live in data and move there. The built slices
rerun the §2 harness to confirm them in play, where creatures also move and hear.

## 5. Hearing: the same check, staged by its margin

### 5.1 The rule

Hearing works exactly like noticing (the owner: "make listening and silently moving contest
exactly similar mechanically"). Every time a noise reaches an actor that does not see its source
(§4.1: not noticed, out of its sight, or invisible to it), **the listener rolls 2d12 + its ear ≥
`[notice] base` + the noise's passive**. Made, it hears the noise; failed, it hears nothing. No
automatic results. One keyed draw pair, `hear/<listener>/<noise>`. The same for the player and
for creatures.

| Term | Value |
|---|---|
| **Base** | the same 4 |
| The listener's **ear** | its Willpower modifier + its Listen's `listen` benefit (Spot's curve: +8 at 100, +12 at 200; replaces today's 1 per 10 points off the threshold) + its type's `ears` + talents (Keen ears +2) |
| The mover's Dexterity modifier | as in noticing (none for a noise no actor made: a trap) |
| Its Stealth's **`quiet`** | the same curve as `hide`: +12 at 15, +16 at 100, +20 at 200; on its steps and doors only, as today (not its blows or its voice) |
| **Distance** | the same scale as noticing (−4 beside, 0 at 3, +2 a cell beyond, at most +6), counted in the cells the sound travelled: (loudness at the source − loudness at the listener) / 10, so a closed door's muffle of 30 counts as 3 cells |
| **Loudness**: the noise's own, at its source | (60 − loudness) / 10, rounded down: a step of 60 is 0, a goblin's 120 is −6, a darkling's 15 is +4; a blow (60) 0, a kick at a door (100) −4 |
| **Busy** | +4 when the listener is busy (§4.2) |

The loudness at the source is today's, with every loudness factor but Stealth: the walker's
`footsteps`, the terrain's `step_noise`, burden (×1.25 Burdened, ×1.5 Strained), the stealth
affixes and talents, a special room's echo or hush. Stealth's percent off steps goes; its
`quiet` is now the term above (so it is not counted twice). Mail itself makes no noise today and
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

For example, an untrained fighter's step (60) 3 cells from a goblin (ear −1: Willpower −1, ears
0): needed 4 + 0 + 0 + 0 + 0 − (−1) = 5; heard on 5 or more, 138 ways in 144, 96 %; clear on 10
or more, 75 %; loud on 15 or more, 55 ways, 38 %. A level-1 thief's step (Dexterity +1, `quiet`
+12) beside it: needed 4 + 1 + 12 − 4 + 0 + 1 = 14, heard 46 %; loud only on a 24, 0.7 %.

### 5.2 What it gives: a mover heard

The chance a step is **heard**, and in brackets **heard loud** (the exact cell), at 1, 3, 5, and
6 cells, straight, no doors. Listeners: kobold (ear −3), goblin (−1), skeleton (+6, Willpower
+5 and ears +1). Movers: Dexterity 0 untrained, +1 the thieves; a fighter in mail is as loud as
their burden.

| Mover (its step) | Goblin: 1 / 3 / 5 / 6 cells | Kobold: 1 / 3 / 5 cells | Skeleton: 1 / 3 / 5 cells |
|---|---|---|---|
| Untrained (60) | 100 % (69 %) / 96 % (38 %) / 81 % (15 %) / out of reach | 99 % (54 %) / 90 % (25 %) / 69 % (7 %) | 100 % (98 %) / 100 % (85 %) / 100 % (62 %) |
| Fighter in mail, Burdened (75) | 100 % (81 %) / 99 % (54 %) / 90 % (25 %) / 81 % (15 %) | 100 % (69 %) / 96 % (38 %) / 81 % (15 %) | 100 % (100 %) / 100 % (93 %) / 100 % (75 %) |
| Fighter, Strained (90) | 100 % (85 %) / 100 % (62 %) / 93 % (31 %) / 85 % (19 %) | 100 % (75 %) / 98 % (46 %) / 85 % (19 %) | 100 % (100 %) / 100 % (96 %) / 100 % (81 %) |
| Level-1 thief (Stealth 17) | 46 % (0.7 %) / 19 % / 4 % / out | 31 % / 10 % / 0.7 % | 90 % (25 %) / 69 % (7 %) / 38 % |
| Stealth 100 | 19 % / 4 % / 0 / out | 10 % / 0.7 % / 0 | 69 % (7 %) / 38 % / 15 % |
| Stealth 200 | 4 % / 0 / 0 / out | 0.7 % / 0 / 0 | 38 % / 15 % / 2 % |

(Where no bracket is given, heard loud is under 1 % for the thieves.) So an untrained walker is
heard every step nearby, mostly to the cell; a thief is heard now and then, faintly, and a keen
skeleton hears even a master beside it a third of the time.

### 5.3 What it gives: the player hearing creatures

A level-1 player (ear +1), creatures stepping at 1, 3, and 6 cells:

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

## 8. The targets

From §4.7 and §5 (a single awake creature; §2 has today's numbers). The owner judges these. An
untrained hider walking up to a watcher arrives unnoticed under 1 time in 500, in any light.

| Situation | Today | Level-1 thief (Stealth 17) | Stealth 100 | Stealth 200 |
|---|---|---|---|---|
| Approach in the dark, no light (goblin, orc) | about 1 in 2 | about 2 in 5 | about 4 in 5 | about 49 in 50 |
| The same, the creature busy with someone else | about 1 in 2 | about 4 in 5 | about 49 in 50 | certain |
| Approach in a dim room (50) | never | about 1 in 5 | about 2 in 3 | about 9 in 10 |
| Approach in a lit room (100) | never | about 1 in 25 | about 1 in 3 | about 3 in 4 |
| Approach with the hooded lantern or a candle, dark | about 1 in 2 | about 1 in 25 | about 1 in 3 | about 4 in 5 |
| Approach with the lantern open | never | never | about 1 in 25 | about 1 in 3 |
| A kobold, its torch lit (dark room) | never | about 1 in 150 (busy: 1 in 9) | about 1 in 9 | about 1 in 2 |
| A skeleton (Willpower +5), dark | about 1 in 3 | about 1 in 30 | about 1 in 4 | about 2 in 3 |
| A step heard by a goblin beside them | always, to the cell | about 1 in 2, almost never to the cell | about 1 in 5 | about 1 in 25 |
| Each blow while invisible (§7.2) | 0 once it hunts you | the dice on every blow; the initiative check only on one that had not noticed you | as level 1 | as level 1 |
| After the opener | Surprised (failed initiative) gives the next blow; feint, Stunned, Exploit | unchanged | unchanged | unchanged |

Creeping up on the player (level 1, Willpower and Spot 0): a goblin or kobold, never; a barrow
spider across a lit room about 1 in 6, a cat about 1 in 3, a darkling about 1 in 2; with the
player's lantern open, 1 in 1000 to 1 in 50 for those three (a lit room).

So: **the untrained never sneak; the level-1 thief's opener is a real chance in the dark, a good
one against a creature busy with someone else, and a long shot in light or with any light of
their own; Stealth 100 makes the dark reliable and the light a gamble; Stealth 200 makes light a
fair chance and even an open lantern possible.** Repeated sneak dice come, as now, from
Surprised, feints, Stunning, Exploit, and from striking unseen. No flanking.

## 9. The data, the wiki, the docs; build slices

### 9.1 Data (every number)

`assets/data/surprise.toml`:

```toml
# Noticing and hearing (#2552): one check for both, every turn, for every actor.
# Noticing: at each look, for each hostile actor its sight reaches and it has not noticed, the
# watcher rolls 2d12 + Willpower modifier + Spot's `spot`; it notices on `base` + the passive or
# more. No automatic results.
#   passive = Dexterity modifier + Stealth's `hide`
#           + distance: (cells − `neutral`) × `per_cell`, from `least` to `most`
#             (no bonus while the hider gives off light)
#           + light on its cell from all sources but its own, to the watcher's eyes: `dark` under
#             the eye's threshold (not while it gives off light), else −1 per `light_step` over
#             the threshold, at most −`light_most`
#           − the strongest light it gives off: that light's `beacon` (lights.toml), else `beacon`
#           + `busy` if the watcher saw another hostile it noticed within `busy_turns` turns
# Hearing: for each noise that reaches a listener that does not see its source, the listener
# rolls 2d12 + Willpower modifier + Listen's `listen` + its type's `ears` (+ talents); it hears
# on `base` + the passive or more, the passive being noticing's with Stealth's `quiet` for `hide`,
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
`lantern_hooded` 2, torch 8), its README line beside `hollow`. Creatures: `hearing` becomes
`ears` by §5.1's rule (a generated, one-time change across the types), Stealth, Spot, and Listen
per §4.6, and `creatures/README.toml`'s paragraphs on them. Room effects' `swarm.wake` becomes a
stage (`"loud"`). Language: "The kobold swings at empty air.", "Something bumps into you.", "The
kobold bumps into something." in `assets/lang/en/` and `fi/`.

### 9.2 Wiki pages and tables that change

| Page | Change |
|---|---|
| `wiki/src/skill-uses.md` "Slipping past" | becomes "Being noticed": the check, its terms, every turn, both ways |
| `wiki/src/sight.md` "When you see a cell" | a creature in sight is shown only once you have noticed it; how you notice |
| `wiki/src/light.md`, `wiki/src/lantern.md` | light on your square; your own light as a beacon (the `beacon` table); hooded is the least bad; out while invisible |
| `wiki/src/vision.md` | the eye's threshold also sets how light counts against a hider |
| `wiki/src/surprise.md` "Unaware" | slipping past → noticing; busy watchers; the unseen blow (§7.2); creatures sneak up on you too |
| `wiki/src/hearing.md` | hearing as the same check; the three stages by margin, for you and for creatures; swing (and its noise) and bump |
| `wiki/src/creature-tricks.md` "When you are invisible" | no light; heard and guessed; stand still; the unseen blow |
| `wiki/src/skill-benefits.md`, `skills.md` (Stealth, Spot, Listen) | `hide` and `quiet` on one curve; Spot as the watch; Listen as the ear |
| `wiki/src/creature-behaviour.md`, `creature-numbers.md`, `encounters.md` | the slip-past links; creatures that sneak; ears instead of hearing thresholds |
| `wiki/src/class-thief.md` "How to play" | one line: dark, no light at all, strike the busy |
| `wiki/TERMS.md` | "noticing", "beacon", "guessed square" |

Generated (`xtask/src/wiki/`): `slipping-past.md` (`skills.rs`) becomes `noticing.md`: the §4.7
per-look tables and the light and distance terms, from data and `check::ways`; `surprise-ladders.md`
(Stealth's `hide` and `quiet`); `surprise-rules.md` (the `[notice]` numbers, no `slip_turns`,
`memory_turns` moved); a beacon table from `lights.toml` (`sight.rs`); a hearing table
(`hearing.rs`: the §5.2 chances and stages); the creature numbers pages show Stealth, Spot,
Listen, and ears (`creatures.rs`). Worked example boxes: one noticing check, one hearing check.

### 9.3 Docs

`spec/04-perception.md` ("Creature sight", "Hearing", and the snapshot: unnoticed actors are
left out), `spec/10-combat.md` "Surprise and sneak attacks" (the slipping-past bullet, unaware,
the unseen blow), `docs/dev/surprise.md` (slip.rs → notice.rs, `Actor::noticed`),
`docs/dev/hearing.md` (the check, the stages, `ears`), `docs/dev/creatures.md` "The unseen" (the
unnoticed as unseen; swing, bump, paths ignore the unseen), `docs/dev/saves.md` if it lists the
actor's saved fields.

### 9.4 Slices (one PR each; each with core tests, a replay created and verified, and the wiki)

| Slice | What | Size |
|---|---|---|
| S1 | **Invisible sheds no light** (§7.1): `light/cache.rs`, a test per source kind, wiki `creature-tricks.md`, `lantern.md` | small |
| S2 | **Noticing by creatures** (§4.1–4.4, §7.2): `Actor::noticed`, `notice.rs` replacing `slip.rs`, the watcher's roll at the creature's look for any hider (player, ally, creature), busy, beacons in `lights.toml`, `hide` on its curve, `World::unaware` and the initiative check on the noticed set, `Mind::missed` and `[slip]` out; the wiki and its tables | medium |
| S3 | **Noticing by the player** (§4.5, §4.6): the player's look in `perceive.rs`, the snapshot leaving out the unnoticed (`unseen_by_player`), `Mind::noticed` out and `memory_turns` moved, Spot training; a screen snapshot case for a creature unnoticed in view (shown nothing); the wiki (`sight.md`, `surprise.md`) | medium |
| S4 | **Hearing by the check** (§5, §6): the hearing check for creatures and the player, `[heard]`, `quiet` and `listen` as terms, `hearing` → `ears` across the types, dens on the stage, the stage's pick, swing at air with its noise, bump, paths ignoring the unseen, messages (en, fi), wiki | medium to large |
| S5 | **Creatures' Stealth, Spot, Listen** (§4.6): the values, the README, the creature tables | small |

S1 and S2 are independent; S3 after S2; S4 after S1 and S2 (the tests of the invisible chase
want the light out, and "does not see" is S2's); S5 after S3. After S3 and S4 the §2 harness is
rerun, both ways (thief approaching; goblin and barrow spider approaching the player), and its
numbers put in the PRs.

## 10. Rejected, decided here, and still open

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

**Still open** (for the owner):

1. **A cue for an unnoticed creature in view**: not decided. As designed there is none (the
   snapshot omits it; its sounds are heard as any). Left out unless the owner asks.
2. **The kobold's torch.** By the owner's rule (light on the square, the watcher's own light
   included) a kobold's torch lights the thief −7 beside it, so a level-1 thief creeps up on the
   commonest early foe about 1 time in 150 (1 in 9 if it is busy; Stealth 200: 1 in 2). Keep it
   (strike the busy kobold, or the torchless), or leave the watcher's own carried light out of
   the square's light (a torch-bearer is night-blind beyond its flame): then the kobold is as a
   goblin, about 1 in 2 at level 1.
