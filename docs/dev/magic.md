# Magic

The rules are `spec/11-magic.md` (mana, spells, resources) and `spec/12-character.md`
(caster styles, prayer, stealing); the exact numbers are the wiki's. Blows, weapon skills,
and surprise are `combat.md`.

## Chokepoints

- `World::cast_spell` and `world/magic/cast.rs`: **the one cast path**. A spell cast from mana,
  read from a scroll, zapped from a wand, echoed, or cast by a creature is settled by
  `Cast::settle` and struck through the same shape functions.
- `World::pay_cast`: the one place a cast pays (mana, a scroll, a wand charge), once it is sure
  to go off. Mana is never spent on a cast that is then refused.
- `Actor::spell_cost`: the one spell cost hook. The cast spends it, the menu greys on it.
- `World::spend_mana`: the one way mana is spent (spells, rods, songs paid in mana,
  creatures' summons and spells). Lay on hands and Smite pay through `World::pay_mana`, with
  the same refusals and training.
- `Actor::spell_mods`: the one sum of what talents, worn items, and the spell's value do to a
  spell. The value joins an own cast only, never a scroll's or a wand's.
- `World::spell_attack`: the one place a single target's roll is made.
  `World::spell_strikes`: the one place a spell's blow lands (the event, provoking, the
  resistance, blood, the hurt, the wound).
- `World::check_cast`: the miscast check, made as the cast is paid, before the spell's own
  draws. Scrolls, wands, flasks, and echoes never check.
- `World::practise_cast`: a cast's marks, once, at its end, for a cast paid in mana only.
- `World::mana_rate`: the pace of mana. Burden, temperature, and stances never enter it.
- `World::siphon`: what a kill gives back, called only at the kill point of an attack.
- `World::ruin_items`: what an area spell does to items lying in it, one line after the damage
  in each shared area function.
- `World::flash`: one line in each shape's casting code, so every caller flashes.
- `World::lay_fire`: the one laying of a fire on a walkable cell; the longest wins.
- `World::grant_resource`, `World::gain_resource`, `World::spend_resource`, and
  `World::end_resource`: each the one place a pool changes that way.
- `World::standing`: the one place prayer asks a god's opinion.
- `World::divine_wrath`: the one source of divine punishment.
- `World::got_away_with`: the one place a theft has consequences beyond the goods.
- `World::teleport` (`world/magic/teleport.rs`): every magical move (a teleport, a blink, a
  miscast's swap). It alone asks the anchor, ends the holds, and shunts a landing on someone.

## Rules

### Mana

- **Resources never convert to mana.** Nothing converts between mana and a resource, and
  nothing is paid in one or else the other: a song costs one thing.
- **Every new system says in its issue how it interacts with mana**, and hooks in at the one
  place.
- Every cut to a cost is summed before one rounding and held by one cap, so no stack of cuts
  passes half the full price (#3038).
- Presentation gets the player's own mana and maximum only: never a creature's mana or any
  pace.
- Nothing about mana is the player's alone: a creature's pool and pace read what it wears
  through the same hooks. Creature gear never changes after it is made, so its mana is never
  cut back to a new maximum.
- Blood magic takes hit points straight off, not through `World::hurt`: it refuses before it
  could kill.
- The siphon counts only the slayer's own blow, shot, or spell, within range. A death by a
  status tick or a trap never reaches it, and a summon's kill is the summon's. A hex's tithe
  is paid from `World::dies` before the siphon.

### The cast

- **What behaves like a spell is a spell in a school** (cast, costs mana, has a school; the
  owner, 2026-12-06): data in `assets/data/spells/`, learned and cast through the one path,
  never a talent pick (Knock and the rite are spells). A class ability that only pours mana into
  a blow or a heal (Smite, Lay on hands: `World::pay_mana`) is not a spell. A
  school is only a category: a tag, a glow colour, and the regular skill whose points go on
  the spell's learn and cast checks (#1263). No weapon skill row is a school's.
- A spell is a `SpellId`, an index in path order in the content fingerprint, and saves name
  it: adding, removing, or renaming a spell file changes saves. Costs and reaches are derived,
  never saved.
- **Nothing of the caster's level grows a spell.** A spell grows by its ladders (the caster's
  stats), the hooks (talents and items), and its value.
- **No check reads how much a spell or a rung does** (decision 16): authors write the
  strength they intend. Casting clamps reach to the engine's limits only. The one exception:
  the loader refuses degrees that the status's `max` would swallow (below a score of 18).
- What is shown is what is cast: the cast, the menu, the dumps, and the aiming mode read the
  same sum.
- A status's `denies` is read in one place, `Effects::denying`. A somatic spell needs a free
  hand. A material is spent only for a cast paid in mana, whoever casts, after the check.
  Scrolls, wands, rods, flasks, and powers ask for no component or material.
- A touch's reach is always 1, whatever the hooks say.
- A critical rolls the damage again, and nothing holds it.
- A reflected spell goes back with no mana, no marks, no triggers, and no benefit. The flight
  back never raises the trigger again, so there is no ping-pong. A death by it is put down to
  the spell.
- Draws come only when they arise. A buff, hex, cleanse, or rider draws nothing.
- Creatures are made knowing their spells at value 10, better them only by rising, and read no
  caster style. What their spells may not do (zones, corpses, summons, cleansings, utilities, ...) is refused at load.

### Spell difficulty

The difficulty is the target number of the cast check, and the study check reads it plainly.
Every other reader (the base mana, the study time, the learning experience, the backfire's
dice, the scroll check) maps it through its own curve in data. It is never shown in the game;
the wiki states it.

### Caster styles

- The style a spell is cast in is decided by the spell and the armour alone, never by where
  it is aimed: Battle caster in armour that hinders casting, else Toucher for a touch and
  Sniper for a ray or a bolt that rolls to hit, else none.
- Only a cast paid in mana uses the style's benefit. A scroll or a wand keeps the bare roll.
- The style is trained once a cast, at its end, by its outcome. No style quickens a cast.

### Learning

- Spells are learned from grimoires, never from scrolls.
- Anyone trained in the study skill (Decipher script) may study, whatever its value. A spell
  a class grants is its holder's at that level, whatever their Decipher script: the class
  level is the author's call.
- A known spell has a value. `Actor::set_spell` writes it; `Actor::forget_spell` is the
  second writer. A forgotten spell is learned again only from its grimoire.
- A read that teaches uses up one grimoire; a failure may.
- The study check has no sure ends.

### Miscasts

- The check is made as the cast is paid, and its draws are keyed by name, so moving it moves
  no stream. Creatures check too, with their own Spellcraft and Intelligence.
- **The whitelist**: an entry below the safe line never backfires, drains, forgets, summons,
  opens a portal, lays fire, or lays a damaging status. An entry above it never fizzles.
- A row's lines vary by row, never by a number, and are said before the effect, so they stay
  true whether or not it lands. What was lost is told after, by the engine.
- An echo makes no check of its own: no chains.
- **The orphan rule**: a Pit record whose mouth is forgotten is dropped after the action that
  left the level. There is no cap on Pits.

### Wands and rods

- Only aimed spells may be wands. A wand's type is learned by use, its charges only by
  identification, and an empty wand by trying it.
- No skill or stat enters a zap: there is no Use magic device skill. Reach is the user's, as a
  scroll's.
- Effects no spell has belong to rods. Nothing of the user's level is read anywhere in rods
  (decision 10). A rod's cost is fixed, and an unknown rod still costs its mana.

### Spell types

- What a damage type's spells do beyond their damage is its `[types]` entry, read at one hook
  on the cast path each. `Caster::Trap` and `Caster::Place` read no type.
- A spread (an arc or conducting) strikes each harmed creature once, with no relay through a
  line of waders, and only `spell_harms` calls it, so a reflected or a mishap's spell spreads
  nothing. An arc needs a line clear of what is opaque.
- `immune_tags` is laid on the creature types at load, so every reader of immunity sees it and
  no creature file names it.
- Flashes are cleared when the player's next action begins and given back when it took no
  time.
- **Healing harms the undead**: decided from the heal's effect, no data field. A heal on an
  undead is the same spell as fire damage. No creature heals an undead.
- A burst about its caster (`range = 0`) strikes the caster too, with the centre's full roll
  and its status.

### Zones

- A zone's cells are fixed and never spread. A new zone takes its cells from the old.
- A zone's `by` is whose kill it is, never whom it spares.
- No zone on the overworld. A stride stops short of a zone, so a coarse turn never crosses
  one unburnt.
- Smoke stops sight only: light, missiles, bursts, and zones pass.

### Ruin

- Only items lying on the floor are ruined, never inventories or chests. A trap's or a
  place's burst ruins nothing.
- What item damage's one protection spares is spared (uniques, Proof, quest objects).
- Its draws come from the `ruin` stream, made on first use, so a run whose spells never reach
  a pile hashes as before.

### Resources

- A pool is held once something grants it. Stamina is held by everyone from creation;
  a creature's is saved only while it is not full (`Actor::held`). It holds no other. An affix never grants a pool.
- Presentation never shows a creature's pool or any pace.
- Rage builds on hits taken before mitigation (#842). A sneak attack builds nothing.

### Rage

- Each held `rage` effect and each worn Wakes power adds stages; each stage is the whole raise
  again. A stage gained mid-rage counts from the next. Raging's `max` is the sum of every source,
  so none is dead weight: a new source raises it in the same change. Stages leave the length, the
  cost of starting, and the exhaustion alone.
- Raging blocks casting, so `World::spend_mana` refuses while it lasts. While the player's own
  Raging lasts they are in the frenzy stance and cannot leave it.
- Involuntary rage: a big enough hit by someone else provokes a Willpower check, on its own
  keyed draw, while Rage is not on its cooldown.

### Prayer

- One Pray for everyone with a faith. What it answers is the band of favour of the standing
  with the god, the same for every class. Nothing trains and no alignment moves.
- The alignment band never reaches the standing: only deeds, the prayer's price, and heresy
  move piety.
- A disease is a problem only once it shows: praying tells nothing of a brewing one.
- The price is taken whole, below 0 too.
- The strain is the lid on praying often, at any piety (the owner, #2181): no standing eases it.
- The dark face answers with a twist after each fix. The alien face answers plainly.
- Every line is the faith's own if its file says one, else the face's.

### Divine wrath

Whatever angers a god calls `World::divine_wrath` with its trigger and line, and nothing
punishes in a god's name any other way. The tier comes from the strain after the act.

### Worship and sacrifice

- Worship costs no price and adds no strain, wrath, draw, or alignment.
- A sacrifice is judged before the prayer. It never takes a unique or a quest's object (no
  softlocking the win), nor a summoned, unique, named, or escort creature, nor a target
  dummy. A creature slain on the altar is the player's kill like any other.
- Pray's description never tells of a helpless foe on the altar: whether it sleeps is not
  always known. An offence reads as an offering; the creed and the wiki say what offends.
- Besides time and prayer, only two uniques move the strain.

### Stealing

- The player never sees a creature's pack, so the rules pick the stack.
- No limit on trying again; a victim that caught the player stays angry.
- Shop goods are never stolen with Steal: the shop's own rules cover them.
- A creature's theft and the Pilfer power use the same taking and contest, without the
  deed. Steal does not take a stolen thing back while the thief is hostile.

## Adding one

- **A spell**: one file in `assets/data/spells/` (the format and the authoring conventions in
  its `README.toml`), and its scroll at the README's convention. Its grimoire is generated.
- **A spell type's rule**: a field on the type, one hook on the cast path, and a row in the
  wiki's types table.
- **A system that spends mana**: through `World::spend_mana`, said in its issue.
- **A resource**: an entry at the end of `assets/data/resources.toml` (file order is save
  order). **A build event**: a `Build` variant and one call where it happens.
- **A divine wrath trigger**: a `Trigger` variant with its key, calling `World::divine_wrath`
  with its own line.
- **A miscast or a study mishap**: one file in `assets/data/miscasts/` or
  `assets/data/mishaps/`; a rod's effect, one in `assets/data/rod_effects/`.

## Decisions

- Every damage spell's dice are doubled (the owner, 2026-11-06: casters were far too weak).
  Heals and summons were left alone.
- Identify costs a large, explicit mana price, not coupled with its difficulty (the owner,
  2026-10-28).
- Wands are never recharged (the owner).
- A forgotten spell may be relearned from its grimoire; there is no guard against it (the
  owner).
- Conducting through water gives swimmers no bonus (the owner).
- Zones never spread (the owner, Q3). A burst about its caster spares no one (Q14).
- Healing sears the undead as fire: there is no holy type (Q2).
- An arc is told by its blow, with no preview on aiming (Q4).
- Charnel burst and Grave feast read no stage of the corpse (Q10). Rouse the dead does, as
  whatever raises a corpse (`Content::raised`).
- Sheep's balance is left for later (the owner).
- Mana regeneration at level 60 takes a night's sleep, not the design's few hours: left for
  the owner.
- Rays, bolts, and touches aim with their `aim` stat. Spellcraft does not aim spells.
- A class's book: a full caster three to twelve spells, a hybrid at most five. Spells are not
  class-specific.
- Sleep has no level limit: it slows rather than stops.
- A miscast's summon is of its type's own faction; a backfire's call is hostile to all.
- Rods summon nothing: a hostile summon is a curse, not a rod.
- Stealing takes gold coins first, when the victim carries any (the owner, #2119).
- A caught thief stays caught: there is no Bluff check (the owner).
