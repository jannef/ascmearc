# Stages of rage

Design document (2026-12-07) for #3210. Part of epic #2791, beside #2794 (the berserker, draft
#3204). Written against `origin/main` at 55418d49e. It builds on `docs/design/rage.md` (#2994,
approved and built). Nothing here is built. Paths are under `assets/data/` for data and
`crates/ascmearc-core/src/` for code, unless they name another root. Every number is data. The
game keeps them hidden; the wiki states them exactly.

## 0. The owner's direction (2026-12-07)

- On the Howl (`faiths/070-howl.toml`, the orcs' god of Wrath, no gifts today) giving Rage at
  favoured: *"yes, like that. we should also give something at blessed and exalted. my idea would
  be that we make raging have degrees, and and the god gives 3. The profane gift gives one. They
  stack. we need to also investigate rage talents in this same context. which stay, which get
  folded into the degrees."*
- Refined the same day: *"Howl gives raging immediately upon being accepted to the faith.
  Berserker starts in the faith. so Howl gives 4 stages. each unique item that grants it, grants
  1 stage. The profane gift grants 1. we need to add some signifigant downside and upside to
  having a stage from the profane gift. it should be a little special. Some additional ability
  while raging, and some non-numeric bane. Perhaps when raging and having the profane gift,
  players abilities stop making distinction between friend and a foe? A free cleave hit can land
  on a neutral/ally. Moving to neutral character no longer displaces them or blocks movement, it
  just attacks - while raging only."*
- Answers on the first draft (2026-12-07): on a good-aligned berserker, *"fuck good aligned
  berserkers"*; on leaving the Howl, *"I don't think leaving or shunned by Howl changes anything.
  the rage remains."*; on the cleave, *"the cleave was more of an example since i knew we had a
  cleave ability. we need to brainstorm that"*.
- Later the same day: *"the friend-or-foe bane needs to be universal. all actions for the
  character lose any 'trigger guards'"*; *"let's give it an additional bane: it should make way
  harder to resist the involuntary rage."*; *"the name should also be much darker"*.
- Answers on the second draft (2026-12-07): the three Howl carrier talents, *"sure"*; the races,
  *"Dark rage of Howl takes all with fury and hatred in their hearths. Itäs very inclusive :)"*;
  the fury unbidden's numbers, *"sure"*; the name, *"sure, Kinbane sounds fine"*; the cap, *"i
  guess the cap is 6"*; Mighty rage, *"sure"*. The upside is still open (Q4).
- Also that day: *"get rid of battle scarred, brutal criticals, toughened, mighty thews"*. That is
  #2794's build, not this design.

## 1. Summary

| Question | Answer |
|---|---|
| What a stage is | A degree of severity of the Raging status. Statuses already have degrees. Each stage adds Strength +2, Toughness +2 and Intelligence −2: today's Raging, counted once per stage. The refusals are the same at every stage. §2 |
| Where stages come from | **The Howl: 4.** Rage itself when you are accepted into the faith, then one each at favoured, blessed and exalted. **Fury-hearted: 1**, and something special (§4). **Each unique that grants rage: 1** (Beornhama is the only one). The **berserker** starts in the Howl's faith and gets its Rage from there, not from a class row. §3 |
| Stacking | All sources add up. The cap is Raging's `max`, set to 6, the sum of every source. §5 |
| Fury-hearted's stage | Two banes: **blind fury**, so that while raging no action of yours spares a friend, a neutral or an ally (one predicate that every action guard reads), and **the fury unbidden**, so that involuntary rage comes from a fifth of your hit points and is mastered at 2d12 + Willpower against 20, not 12. An upside, from five candidates; recommended: **the fury's cleave**, a free blow at another creature beside you after every melee hit. Renamed **Kinbane** (the owner's choice). §4 |
| The rage talents | Six stay Might picks. **Mighty rage goes**, folded into the stages. §6 |
| Involuntary rage, the frenzy | Neither changes. A forced rage comes at all your stages. §7 |
| Machinery | Added: a `stages` number on the `rage` effect and on the Wakes power, and their sum; a class `faith` (start professed); gifts at acceptance; Fury-hearted's two banes (one predicate, one effect) and upside. Removed: `raise_percent` (Mighty rage's alone), Fury-hearted's `excludes`, the berserker's Rage row. |

## 2. What a stage is

A stage is **one degree of severity of the Raging status** (`status/120-raging.toml`). Statuses
already have degrees. Severity is never shown to the player. A status's `penalty` can count once
per degree (`per_degree = true`, `content/status.rs` `Penalty`). The six potion boosts already do
this, for example `status/540-fortified.toml`. The change to Raging is all in data:

```toml
max = 6
penalty = { from = 1, strength = 2, toughness = 2, intelligence = -2, per_degree = true }
```

| Stages | Strength | Toughness | Intelligence |
|---|---|---|---|
| 1 (any rage today) | +2 | +2 | −2 |
| 2 | +4 | +4 | −4 |
| 4 (a berserker of the Howl at exalted) | +8 | +8 | −8 |
| 6 (every source) | +12 | +12 | −12 |

- **One step, three numbers.** One stage is exactly today's rage. Intelligence falls with each
  stage: the deeper the fury, the duller the mind. That costs little while the refusals hold.
  `per_degree` counts the whole penalty, and splitting it would be new machinery.
- **The refusals do not scale.** `blocks` is the same at every stage. The owner's list is already
  whole at one stage (`rage.md` §3).
- **Set when the rage begins.** `World::grant_resource_with_status` afflicts the status at
  severity 1 today (`world/character/resource.rs:178`). It afflicts it at the holder's stages
  instead (at least 1). Raging has no `eases`, so the stage holds until the pool ends. A stage
  gained in the middle of a rage counts from the next rage.
- **Toughness** adds to maximum hit points point for point (`combat.rs:711`): +2 a stage, as
  today's one stage does.
- **What it is not:** stages do not lengthen the pool, change what starting a rage costs, or
  worsen the exhaustion after it. Exhausted still follows at one degree. How long a rage lasts is
  a separate axis, and Battle trance buys it (§6).

## 3. Where stages come from

**The rule:** the `rage` talent effect names its stages,
`{ kind = "rage", resource = "rage", stages = 1 }`. An actor's stages are the sum over every
talent it holds, plus each worn unique that grants rage (§3.3). A class talent, a god's gift and
a profane gift are all held talents, and `MartialMods::add` (`talent/martial.rs:125`) already
reads each one's effects once. Holding any talent stage gives the Rage ability, as holding the
effect does today (`talent.rs:407`). Each source's number is on the source, in data.

### 3.1 The Howl: four stages

The Howl gets `gifts`, as the Mynster has (`faiths/010-mynster.toml`):

```toml
gifts = [
    { standing = "heard", talent = "rage" },
    { standing = "favoured", talent = "howl_kindled" },
    { standing = "blessed", talent = "howl_fed" },
    { standing = "exalted", talent = "howl_ridden" },
]
```

- **Accepted: Rage itself.** Taking up a faith (`World::convert`, `world/faith/convert.rs`) puts
  the player at `heard` (piety 0) or wherever their old score stands. Today gifts are given only
  on a rise into a band (`World::set_piety`, `world/faith/gifts.rs`), so a gift at `heard` would
  never come. `convert` therefore calls `give_gifts(church, standing)` once the faith is taken.
  That is one line, and it serves every faith. The class start calls it too (§3.4).
- **Favoured, blessed, exalted: three more.** A gift must name a `granted` talent
  (`Content::check_gifts`), and `give_gifts` skips a talent already held (`gifts.rs:35`). So these
  must be **three different talents**, each a granted class-tree talent with one effect,
  `{ kind = "rage", resource = "rage", stages = 1 }`, and no `side`. The owner approved the three
  new talent files (*"sure"*). Their ids and names are placeholders, for the build or #378's register
  to settle.
- **Kept**: a stage once given is never taken back, as no god's gift is (`spec/12-character.md`).
  A fall to shunned, or leaving the Howl by heresy, changes nothing: *"the rage remains"* (the
  owner). The stages not yet given are what leaving costs.
- **The Howl is open to every race.** The owner: *"Dark rage of Howl takes all with fury and hatred
  in their hearths. Itäs very inclusive :)"*. Today only half-orcs, goblins and kobolds list it
  (`races.toml:335,373,441`). A faith is open to a race through the race's own `faiths` list
  (`Content::faiths_open`, `content/faith.rs:494`), so this is a data change: `"howl"` joins the
  `faiths` of each of the other ten races (elf, half-elf, human, dwarf, halfling, gnome, drow,
  lizardfolk, duergar, ratfolk), and the race gets the field where it has none. No code changes,
  and no "open to all" switch is added. Those lists also say which churches take in a heretic
  of the race, so the Howl takes in heretics of any race too. Its kill piety
  `while = { raging = 1 }` (`070-howl.toml:20`) is the worth of a kill, not a stage. It does not
  change.

### 3.2 Fury-hearted: one stage, and something special

`profane/fury_hearted.toml` loses `excludes = ["rage"]`. Its `rage` effect gets `stages = 1`. It
may now be drawn for one who rages already, and it adds a stage. §4 gives it the rest. It stays
`mixed`. `excludes` may still name any talent in the loader, for later gifts.

### 3.3 Uniques that grant rage: one stage each

Only **Beornhama** grants rage (`git grep 'resource = "rage"' assets/data/uniques`). Its Wakes
power (`uniques/beornhama.toml:18`, `world/health/wakes.rs`) gets `stages = 1`. While worn:

- **One with their own Rage** rages at their stages + 1, whether they fly into it or the bear
  wakes it.
- **One lent the rage** has only the cloak's stage, so the lent rage comes at **1**, exactly as
  today's does.

It gives a stage of rage, not the Rage ability: the lent pool stays as `rage.md` §6 has it.

### 3.4 The berserker: starts in the Howl's faith

The berserker gets its Rage from the Howl, the way anyone of the Howl does. Its table's
`{ level = 1, talent = "rage" }` row goes (`classes/01-berserker.toml`; after #2794's build it is
the only row, so the table is empty). It starts with the Howl's `heard` gift, Rage: 1 stage at
level 1, as today, and it reaches 4 by the god's favour, not by its level.

**There is no mechanism today for a class to start in a faith.** Every character starts with none
(`World::begin` writes `faith: None`; #2810), and *"No class decides faith"* (#2927) removed the
class `faith` field, which only ever closed classes to races. The dev action `profess:ID` sets a
faith but gives no gifts and is dev only.

**The smallest addition:** a class field `faith = "howl"`. When it is set, `World::begin` makes
the character profess that faith at piety 0 and calls `give_gifts` (so Rage comes from the
`heard` gift). The faith is then theirs as if taken up at an altar. The rule in
`spec/12-character.md` and `docs/dev/faith.md` "At creation" changes with it ("No class decides
faith" becomes "only a class's starting faith"). Since the Howl is open to every race (§3.1),
a berserker of any race may start in it, and no race exception is needed.

**Alignment:** no rule. A good-aligned berserker is not designed for (the owner: *"fuck good
aligned berserkers"*), and classes have no allowed alignments to bar it with: a class's
`alignment` is only its part of the starting score (`classes/README.toml`), so nothing changes.

## 4. Fury-hearted: blind fury, the fury unbidden, and an upside

Fury-hearted's stage is a little special. It brings two banes and an upside of its own. They are
effects of the gift alone, not part of every stage. §4.5 proposes a darker name. The id
`fury_hearted` stays, because renaming it would touch its lines, tests and docs for nothing the
player sees.

### 4.1 The first bane: blind fury, universal

The owner: *"the friend-or-foe bane needs to be universal. all actions for the character lose any
'trigger guards'"*. **While raging, nothing you do spares a friend, a neutral or an ally.**

**The guards that exist.** Every one asks the same question, "is the target hostile to me?":
`self.stance(player, target) == Stance::Hostile` in core, or `PerceptionView::stance(seen)` in
what the player knows. These are the guards on the player's own actions:

| # | Guard | Where | Today, for a non-hostile |
|---|---|---|---|
| 1 | Moving into someone | `World::player_moves`, `world/levels/travel.rs:191` | Swap places, or a refusal that blocks you (`wriggle`) |
| 2 | The price of that move | `kind_of`, `world/health/buff.rs:178` | Priced as a step, not a blow (it must agree with 1) |
| 3 | Shield bash | `world/combat/fight.rs:1713` | Refused: "no quarrel" |
| 4 | Weapon actives aimed at a cell (Lunge and the rest) | `world/combat/weapon_active.rs:359` | Refused: no foe there |
| 5 | Sweeps that strike "the foes beside you" | `World::hostiles_beside`, `world/classes/class_ability.rs:230` | Left out |
| 6 | Cleave and Great cleave | `World::cleave`, `world/combat/free_blow.rs:381` | Passed over |
| 7 | Charge | `world/classes/charge.rs:152,194` | Refused, or stops short |
| 8 | Feint, Mark | `world/skills/feint.rs:58`, `world/skills/mark.rs:55,196` | Refused |
| 9 | War cry, and a worn item's roar | `world/classes/war_cry.rs:53`, `world/combat/roar.rs:89` | Not frightened |
| 10 | Songs that work on foes (the Lullaby) | `world/skills/song.rs:119` | Not lulled |
| 11 | What a command beside you may act on, and asks a direction for | `beside.rs:255,290,301` (perception) | Not offered as a target |
| 12 | Auto-targeting | `crates/ascmearc/src/ui/target.rs:176` (perception) | Skipped |
| 13 | A hex aimed at someone; Fork's and a backfire's choice of foes | `world/magic/cast.rs:779`, `fork.rs:57`, `backfire.rs:113` | Refused or spared. Moot: Raging already refuses every spell |

**Already unguarded**, so nothing to remove: bursts and area spells strike everyone in them
(`world/magic/spell_type.rs:4`: "They spare no one"; `spell.rs:350` spares only the caster's
own burst or a unique's kind), shots and throws hit whatever they meet (`world/combat/shoot.rs`
asks no stance), and **there is no "really attack?" confirmation** or peaceful-creature prompt in
the client (`crates/ascmearc/src/input/`). Shots and spells are refused while raging anyway;
throws stay allowed and already spare no one.

**One rule, one check point.** A single switch inside `World::stance` would be wrong:
`stance(player, x)` also answers questions that are not your actions, such as who follows you
down the stairs (`stair_followers.rs:78`), whether talk and parley open (`people/talk.rs:263,412`),
taming, stealing and piety. Turned to "everyone is hostile", it would leave your companions behind
and close every shop door. So the check point sits one level above it, as **one predicate that
every action guard reads**:

- core: `World::may_strike(by, target)`, which is "hostile, or `by` is in blind fury";
- what the player knows: `PerceptionView::may_strike(seen)`, the same rule on the snapshot (the
  player knows their own rage and gift);
- blind fury itself is one effect on the gift, `{ kind = "blind_fury", while = "raging" }`.

The guards 1 to 13 call the predicate instead of comparing the stance themselves. Each call is a
one-word change at the guard, and the rule lives in one place. A guard added later uses the
predicate, and `docs/dev/combat.md` says so. Guards on what *others* do to you (the opportunist's
and gatekeeper's blows, `free_blow.rs:243,351`, `weapon_ability.rs:449`) are theirs, and they do
not change.

What it costs comes from the world's own rules. A struck neutral turns hostile, a struck
shopkeeper or townsperson brings their faction down on you, and a companion takes the blow or the
fright.

### 4.2 The second bane: the fury unbidden

The owner: *"it should make way harder to resist the involuntary rage."* Today (`rules/rage.toml`,
`rage.md` §4), a harm by another that takes at least a third of your maximum hit points calls for
a Willpower check, 2d12 + modifier against 12. With modifier 0 you master it 62 % of the time
(89 of 144). There is no other way to hold it back.

Fury-hearted gets an effect that moves both numbers, in data on the gift:
`{ kind = "rage_unbidden", big_share = 5, difficulty = 8 }`.

- **A smaller blow sets it off:** a fifth of your maximum hit points, not a third.
- **It is much harder to master:** the difficulty rises by 8, to 20.

| Willpower modifier | Today: mastered | With the gift: mastered |
|---|---|---|
| 0 | 62 % (2d12 ≥ 12) | 10 % (2d12 ≥ 20) |
| +2 | 75 % | 19 % |
| +4 | 85 % | 31 % |

So nearly every hard blow sets the holder raging, and with blind fury that rage turns on whoever
stands near. Several holders' numbers would add up, but only one gift carries them.

### 4.3 The upside: five candidates, weighed against the universal bane

The owner: *"the cleave was more of an example ... we need to brainstorm that"*. Each candidate
is a different kind of effect.

| # | Upside, while raging | Kind | With the universal bane | Machinery |
|---|---|---|---|---|
| A | **The fury's cleave**: every melee blow that hits carries a free blow at another creature beside you, once per attack (a free blow brings no further cleave) | An extra blow | It takes the next creature clockwise, friend or foe. In a crowd it hits your companion as readily as the orc. The more you are surrounded, the more it pays and the more it costs | A `fury` trigger on the existing free blow (`World::cleave`'s target choice, on a hit, not only a kill) |
| B | **Blood-fed**: a kill gives back a share of your maximum hit points | Sustain | A kill is a kill: a neutral or an ally cut down feeds you as well as a foe. The bane tempts you; it does not only punish | A new effect, a heal on `kill`; the share in data |
| C | **Dread**: a melee blow that hits frightens its target unless it keeps its nerve (Frightened and the check, as War cry gives them) | Control | It mostly repeats the bane: War cry already frightens allies under it (guard 9). A frightened companion is out of the fight | The `war_cry` effect's status and check, on a hit |
| D | **Trample**: when a creature you move into is knocked back or falls, you take its cell | Momentum | Every step into a crowd is already a blow (guard 1); trample carves a lane through friend and foe alike | A new rule in `player_moves` after the strike; a chance in data |
| E | **Fed by any blood**: the rage pool builds from blood spilled beside you; a rage in a fight does not burn out | Duration | Friends' blood feeds it like foes'. A rage among townsfolk you are cutting down never ends on its own | A new `builds` event on the rage resource; its amount in data |

**Recommendation: A, the fury's cleave.** With the bane universal, an upside should pay off in
the same place the bane bites: in a crowd. A is the one that does: every hit is a second blow, and
in the press that second blow is as likely to land on your companion. It is the least new
machinery (the cleave's free blow, one trigger), and it overlaps no rage talent (Unstoppable
keeps you standing, Blood frenzy speeds blows and feeds the pool, War cry frightens, Battle trance
lengthens the rage). C now mostly repeats the bane, and E overlaps Battle trance and Blood
frenzy. B is the strongest second: it makes the bane a temptation, not only a cost.

### 4.4 The gift's effects, with A

```toml
effects = [
    { kind = "rage", resource = "rage", stages = 1 },
    { kind = "blind_fury", while = "raging" },
    { kind = "rage_unbidden", big_share = 5, difficulty = 8 },
    { kind = "free_blow", trigger = "fury", while = "raging" },
]
```

Its description says the downsides in words, never in numbers (the game is vague).

### 4.5 A darker name: Kinbane

**Chosen by the owner: Kinbane** (*"sure, Kinbane sounds fine"*). The id `fury_hearted` stays.
Finnish: *Sukusurma*, lexicon `Suku|surma/10`. *Surma* is Kotus class 10, the class the lexicon
already gives it in the bane affixes (`fi/lexicon/affix.toml`, `pedon|surma/10`), so it bends
*Sukusurman*, *Sukusurmaa*. Confirm with `cargo xtask lang --forms fi` before stamping. The
candidates, for the record:

The owner: *"the name should also be much darker"*. The profane gifts are compound epithets in an
old register (Craven-hearted, Fell-minded, Wyrm-blooded, Midden-gut). Finnish forms are given as
lexicon entries with their Kotus class. Each one is to be checked with
`cargo xtask lang --forms fi` before it is stamped.

| Name | Says | Finnish (lexicon) |
|---|---|---|
| **Kinbane** | The slayer of one's own kin (Old English *bana*, slayer): the blind fury, named | *Sukusurma* (`Suku|surma/10`) |
| Murder-hearted | A heart for killing, not for war | *Murhasydäminen* (`Murha|sydäminen/38`) |
| Blood-blind | Blind with blood to friend and foe | *Verisokea* (`Veri|sokea/15`) |
| Gore-hearted | A heart that runs with gore | *Hurmesydäminen* (`Hurme|sydäminen/38`; *hurme*, old poetic blood) |
| Red-mawed | A mouth red from what it tore | *Punakitainen* (`Puna|kitainen/38`) |

**Recommended, and chosen: Kinbane.** It is the darkest, because it names the bane itself, turning on your
own, rather than the anger. It reads as an old word, as the other gifts do. In Finnish *Sukusurma*
("the death of one's kin") carries the same weight. The other names are adjectives like most
gifts. Kinbane is a noun, as Devourer's belly and Wyrm's hunger are.

## 5. Stacking and the cap

- **Sources add up**: the Howl's four, Fury-hearted's one, Beornhama's one while worn.
- **The cap is Raging's `max`**, which `afflict` already clamps to. Set it to **6, the sum of
  every source**, so no source is dead weight. The owner: *"i guess the cap is 6"*. A later source raises `max` in the same change
  (Q7).
- Who reaches how many: anyone of the Howl, the berserker too, 1 when accepted and 4 at exalted.
  With Fury-hearted 5, with Beornhama 6. One outside the Howl can have Fury-hearted's 1 and
  Beornhama's 1, so 2.

## 6. The rage talents

Each was read in data and code. All need `active = "rage"`, which any talent stage meets.

| Talent | Level | What it does (data) | Verdict | Reason |
|---|---|---|---|---|
| Battle trance | 6 | The pool starts 6 higher and decays a third slower (`resource_start`, `resource_rate`) | **Stays a Might pick** | It buys how long a rage lasts. Stages are how strong it is, a different axis |
| Wild guard | 6 | The frenzy's Dodge loss halved; Protection +2 while raging (`stance_dodge`, `protection`) | **Stays** | Defence while raging. Nothing about stages touches it |
| Headlong | 12 | Steps cost a fifth less while raging (`step_percent`) | **Stays** | Movement, not strength |
| War cry | 25 | An ability paid with 4 rage: frightens the foes who fail a check (`war_cry`) | **Stays** | An action of its own. A stage is not a menu entry |
| Blood frenzy | 40 | Attacks a fifth cheaper while raging; a kill builds 5 rage (`attack_price_percent`, `resource_build`) | **Stays** | Speed and pool, not stats. Its blows already gain the stages' Strength |
| **Mighty rage** | 50 | Raging's raise +100 % (`raise_percent`); pool maximum +10 (`resource_max`); Exhausted eases twice as fast (`status_eases`) | **Goes, folded into the stages** | Doubling Raging's raise is what a second stage is now. Kept, it would multiply the stages: +24 Strength at 6. Its two smaller parts go with it rather than becoming a talent of their own (remove, never replace). The `raise_percent` effect kind, which only it uses (`talent/vigour.rs`), goes too, code and all |
| Unstoppable | 60 | While raging, immune to bleeding and poison; a killing blow leaves you at 1 hit point for 10 rage (`unstoppable`) | **Stays** | A rule of its own, not a stat step |

The level-50 Might slot loses one pick. Nothing replaces it: agents add no talents.

## 7. Involuntary rage and the frenzy stance

- **Involuntary rage** (`rules/rage.toml`, `World::rage_provoked`, `world/classes/rage.rs`): **no
  change for stages.** Whoever holds the Rage ability checks; the big hit is a third and the check
  2d12 + Willpower against 12 at any stage. Only Fury-hearted moves them (§4.2). A failed check
  begins the rage through `grant_resource_with_status`, so it comes at all the rager's stages, and
  with blind fury for the gift's holder. That is the banes together: a heavy blow in town sets you
  on the townsfolk.
- **The frenzy stance** (`stances.toml` `frenzy`, `world/combat/frenzy.rs`): **no change.** To-hit
  +2, damage +4, Dodge −6 at every stage. A stance has fixed numbers, and the stages' Strength
  already adds to to-hit and damage.

## 8. Build

Two PRs, test first. Each test checks one behaviour and reaches its state by direct setup
(`talent:`, `piety:N`, `profess:`, a world built in Rust).

1. **Stages and their sources.**
   - **Data:** Raging `max = 6` and `per_degree`; `stages = 1` on `talents/rage.toml`,
     `profane/fury_hearted.toml` and Beornhama's power; Fury-hearted's `excludes` removed; the
     three Howl talents and the four `gifts`; `"howl"` in every race's `faiths` (`races.toml`);
     the berserker's `faith = "howl"` and its Rage row removed; `talents/mighty_rage.toml`
     removed.
   - **Code:** `MartialEffect::Rage { resource, stages }`, `MartialMods::rage_stages`, the Wakes
     power's `stages`, and `Actor::rage_stages` summing them; `grant_resource_with_status`
     afflicts at `max(1, stages)`; `convert` and `World::begin` call `give_gifts`; the class
     `faith` field; `raise_percent` removed (`talent/vigour.rs`, `content/talent.rs:554`,
     `data/talents/README.toml`).
   - **Tests:** `world/classes/rage_tests.rs`: `one_stage_rages_at_one_degree`,
     `two_sources_rage_at_two_stages`, `beornhama_adds_a_stage_to_ones_own_rage`,
     `a_lent_rage_is_one_stage`; `world/faith/gifts_tests.rs`:
     `taking_up_the_howl_gives_rage`, `the_howls_favoured_gift_adds_a_stage`;
     `world/character/character.rs` tests: `a_berserker_starts_in_the_howl_with_rage`;
     `world/character/profane_tests.rs`: `fury_hearted_is_drawn_for_one_who_rages`. Mighty
     rage's two tests in `world/classes/class_active_tests.rs` go with it.
2. **The gift's banes and upside.** `World::may_strike` and `PerceptionView::may_strike`, and
   guards 1 to 13 of §4.1 reading them; `blind_fury`; `rage_unbidden` read in
   `World::rage_provoked`; the upside the owner chooses (with A, the `fury` free-blow trigger); the
   new name, Kinbane (fi *Sukusurma*, `Suku|surma/10`), and description, en and fi. Tests, one behaviour each:
   `blind_fury_strikes_a_neutral_it_walks_into`, `calm_it_swaps_places_with_an_ally`,
   `blind_fury_bashes_an_ally`, `blind_fury_cleaves_an_ally`, `blind_fury_sweeps_an_ally`,
   `blind_fury_war_cry_frightens_an_ally`, `blind_fury_ends_with_the_rage`; perception:
   `blind_fury_offers_an_ally_beside` (`beside.rs`); `a_fifth_is_a_big_hit_for_the_unbidden`,
   `the_unbidden_check_is_against_twenty` (`rage_tests.rs`, `rig_check`); with A,
   `the_fury_cleaves_on_a_hit`, `the_fury_cleaves_once_per_attack`,
   `the_fury_cleaves_nothing_when_calm`.

Docs and wiki in the same PRs: `docs/dev/resources.md` "Rage", `docs/dev/faith.md` (at creation,
gifts), `docs/dev/profane-gifts.md`, `docs/dev/progression.md` (the hooks table, the Might list),
`docs/dev/character-creation.md`; `spec/12-character.md` (faith at creation, Rage);
`wiki/src/rage.md` (a "Stages" section with a tested `> **Example:**` box: a berserker at
blessed rages at 3 stages, Strength +6), `wiki/src/profane-gifts.md`, the faith and class pages,
and the generated tables. Lines: the three Howl talents and Fury-hearted's new description, en
in data, fi in `fi/data/talent.toml`, `fi/lexicon/talent.toml` and `fi/data/profane.toml`;
Mighty rage's lines removed. Saves are pinned to the version, so there is nothing to carry.

## 9. Questions for the owner

**Open:**

4. **The gift's upside** (§4.3): the fury's cleave, Blood-fed, Dread, Trample, or Fed by any
   blood?
   **Recommendation: A, the fury's cleave**: it pays off in the crowd where the universal bane
   bites hardest, it is the least machinery, and it overlaps no rage talent.

**Answered** by the owner, 2026-12-07:

1. **The Howl's three carrier talents** (§3.1): *"sure"*. They are approved.
2. **The races** (§3.1, §3.4): *"Dark rage of Howl takes all with fury and hatred in their hearths.
   Itäs very inclusive :)"*. The Howl is open to every race, so the berserker needs no race
   exception.
3. **A good-aligned berserker; leaving the Howl**: *"fuck good aligned berserkers"* (no rule;
   classes have no allowed alignments to bar it, §3.4), and *"I don't think leaving or shunned by
   Howl changes anything. the rage remains."* (§3.1).
5. **The fury unbidden's numbers** (§4.2): *"sure"*. A fifth of your hit points, and difficulty +8.
6. **The name** (§4.5): *"sure, Kinbane sounds fine"*. Kinbane, *Sukusurma*; the id stays
   `fury_hearted`.
7. **The cap** (§5): *"i guess the cap is 6"*. Raging's `max` is 6.
8. **Mighty rage** (§6): *"sure"*. It goes, with its larger pool, its shorter exhaustion and
   `raise_percent`.
