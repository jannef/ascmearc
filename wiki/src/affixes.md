# Prefixes and suffixes

A [magic item](magic-items.md) is a base item with a prefix, a suffix, or both. This page lists the base items and every prefix and suffix, and says how an item's name is put together. To put them on an item yourself, see [Enchanting](enchanting.md).

## Base items

{{#include generated/magic-bases.md}}

## Prefixes

The tables of prefixes and suffixes give every tier by its Roman numeral, then the
[item level](#base-items) it is found from and the value it rolls. Several tiers in a
row may give the same (*Keen*, *Brutal*, *of Thrift*): the next step up is then several tiers away.

Prefixes are mostly offensive, or give flat [Defence](combat.md#defence) and life.

- *Flaming*, *Freezing*, *Venomous*, *Shocking*, *Corrosive*, and *Withering* add dice of
  [fire](damage-types.md#damage-fire), [cold](damage-types.md#damage-cold),
  [poison](damage-types.md#damage-poison), [electricity](damage-types.md#damage-electricity),
  [acid](damage-types.md#damage-acid), or [necrotic](damage-types.md#damage-necrotic) damage to
  every hit, which no armour soaks (see [Damage types](damage-types.md)).
- *Mage-wrought*, *Baleful*, and *Potent* serve a caster (see [Magic](magic.md)). *Potent* adds 1
  to 5 more to every [spell](spellcasting.md#how-a-spell-grows)'s roll, harm or healing.
- *Tireless* raises your [stamina](resources.md#resource-stamina) (see [Resources](resources.md)).
- *Hobnailed* [boots](objects.md#class-boots) [kick doors](doors.md#kicking-a-door-open) in more easily.
- A *Delving* tool or pair of gloves [digs](digging.md#digging) faster. Magic pick-axes do turn up
  in loot.
- *Leaden* and *Plodding* are [curses](magic-items.md#cursed-items): a heavier piece, slower
  steps. Once worn, the item will not come off.

{{#include generated/magic-prefixes.md}}

## Suffixes

Suffixes are mostly [stats](stats.md), [speed](turns.md#speed), [criticals](combat.md#criticals),
and utility.

- **Proof**: *of Proof* (from item level 4, on anything but ammunition, rarer than most) makes its
  item [proof against all harm](materials.md#protected-items): acid, rust, fire, a failed attempt
  at an anvil, and a spell's ruin never touch it, whether or not you have identified it.

- **Resistance**: *of the Salamander*, *of Warmth*, *of the Adder*, *of the Storm*, *of Glass*,
  *of the Anvil*, and *of the Living* [resist](damage-types.md#armour-and-resistance)
  [fire](damage-types.md#damage-fire), [cold](damage-types.md#damage-cold),
  [poison](damage-types.md#damage-poison), [electricity](damage-types.md#damage-electricity),
  [acid](damage-types.md#damage-acid), [force](damage-types.md#damage-force), and
  [necrotic](damage-types.md#damage-necrotic) damage, in percent (see [Damage
  types](damage-types.md)).
- **Casters**: *of Thrift*, *of the Magus*, *of Farcasting*, *of Lingering*, *of Siphoning*, and
  *of Wands* are explained on the [Magic](magic.md) and [Mana](mana.md) pages. *Of Wands* makes the
  [wands](wands-and-rods.md#wands) you use cast one to three rungs higher.
- **Stamina**: *of Breath*, *of Ease*, *of the Hunt*, and *of Stillness* help
  [stamina](resources.md#resource-stamina).
- **Class resources**: *of Fury* and *of the Muse*
  raise the most [rage](rage.md) or
  [inspiration](resources.md#resource-inspiration) you can hold. Only a raging
  [berserker](class-berserker.md) and those trained in [Music](skills.md#skill-music) hold
  those (see [Resources](resources.md)), so to anyone else they are no use.
- *Of Siphoning* and *of the Hunt* give their [mana](mana.md#mana-on-a-kill) or
  [stamina](resources.md#resource-stamina) only for a kill made by your own blow, shot, or spell,
  with the slain within three cells.
- **Other uses**: *of Sustenance* slows [hunger](hunger.md#how-hungry-you-are), *of Wariness*
  softens [traps](traps.md#finding-traps), *of Health* helps against
  [disease](diseases.md#how-a-disease-goes), and *of the Alchemist* sometimes leaves a
  [potion](potions.md) undrunk.
- *Of Hunger* is a [curse](magic-items.md#cursed-items): hunger comes faster, and once worn the
  item will not come off.

No prefix or suffix you find, buy, or make raises a [skill](skills.md); only some
[unique items](magic-items.md#unique-items) do.

{{#include generated/magic-suffixes.md}}

Each tier's value is rolled once, when the item is made, anywhere within its range. An item
remembers each affix's tier and value. No roll gives a tier above the fourth: only a scroll of
[heightening](scrolls.md#scrolls-that-change-an-item) climbs higher. How many affixes an
item holds goes by its [rarity](magic-items.md#rarity).

## Banes

A **bane** is a suffix against one kind of creature. A sword *of orc-bane* adds its value both to
[hit](combat.md#hitting) and to [damage](combat.md#damage) when it strikes an orc, and does
nothing against anyone else. Banes roll on [melee weapons](objects.md#class-melee-weapons),
[missile weapons](objects.md#class-missile-weapons), and [ammunition](ammunition.md#magic-ammunition),
from item level 1, with the tiers in the suffix table above.

There is one bane for each kind of creature below: the same kinds
[Sworn foe](talents-fighting.md#talent-sworn-foe) lets you swear against. Each one is rare: they have a weight of 5
each, so all twenty together turn up about as often as one ordinary suffix (weight 100). An item
holds at most one bane. On a shot, a bow's bane and its arrows' both count, each against its own
kind: a bow of orc-bane shooting arrows of undead-bane is better against both.

{{#include generated/magic-banes.md}}

## What systems have affixes

Every affix by the part of the game it works in, with the [talents](talents.md) that work in the
same place. An affix's value adds to a talent's, so a worn item and a talent stack within the
same limits.

{{#include generated/magic-systems.md}}

## Names

A magic item is called by its prefix and suffix around its base: "Sharp long sword", "long sword
of the Bear", "Sharp long sword of the Bear". A rare item gets a name of two words, the second
fitting what it is, followed by its base: "Grim Bite, long sword".

A gem the item is set with (see [Gems](gems.md#items-set-with-a-gem)) goes between the prefix and
the base, "Sharp emerald-pommelled long sword of the Bear", and shows even when the item is
unidentified. A rare item keeps its two words and the gem goes with its base: "Grim Bite,
emerald-pommelled long sword". An item of a material other than its usual one (see
[Materials](materials.md#items-of-other-materials)) names that material after the gem: "Sharp
emerald-pommelled bronze long sword of the Bear".

{{#include generated/magic-names.md}}

See also: [Magic items](magic-items.md), [Enchanting](enchanting.md), and
[Magic crystals](crystals.md).
