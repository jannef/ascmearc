# Crafting

Five [skills](skills.md) make things. Each has its own list in the
[abilities menu](abilities.md#the-abilities-menu) (see [Professions](skill-uses.md#professions)),
and its checks use one [stat](stats.md):

- **[Metalcraft](skills.md#skill-metalcraft)** (Strength): [forge](forging.md) weapons, armour,
  and tools at an anvil from metal stock, and temper metal at the
  [anvil](altars-forges-springs.md#forges).
- **[Woodcraft](skills.md#skill-woodcraft)** (Dexterity): make knives, spears, clubs, staves,
  bows, crossbows, slings, arrows, hide armour, and clothes [by hand](handcraft.md), with a
  knife.
- **[Jewelcraft](skills.md#skill-jewelcraft)** (Dexterity): [cut and set gems](gem-cutting.md),
  and make [rings and amulets](jewellery.md).
- **[Alchemy](skills.md#skill-alchemy)** (Intelligence): [brew potions](recipes-alchemy.md) from
  herbs.
- **[Enchanting](skills.md#skill-enchanting)** (Willpower): [bind magic](enchanting.md) from
  crystals into what you carry.

Anyone, trained or not, can take things apart for their materials: **[salvage](salvage.md)**.

Metal **stock** is ingots of steel, iron, mithril, and the rest, which you can buy, find, or get
by salvaging. Woodcraft works billets of wood, shards of bone and horn, hides, sinew, and blocks
of flint or stone.

A recipe counts a potion, flask, or scroll you carry only once you know what it is
([unknown potions](potions.md#unknown-potions), [unknown scrolls](scrolls.md#unknown-scrolls)):
an unknown one is no use to it.

## Which skill makes what

Each material group is worked by one skill, with one stat:

{{#include generated/crafting-groups.md}}

Flint, stone, and obsidian are the exceptions: they are knapped by hand, so
[Woodcraft](skills.md#skill-woodcraft) works them, with Dexterity, not Jewelcraft.

Cloth and glass have no craft yet. Nothing made of them can be salvaged.

Some materials are harder to work than others. A material's **work** is added to the difficulty
of every check that works it:

{{#include generated/crafting-work.md}}

Each craft skill gives **craft** points to its own checks: +8 at 100, +12 at 200 (see
[what skills give](skill-benefits.md)). They count only for the materials that skill
works. Metalcraft never helps you salvage wood, even if you know both.

## The recipes

You know a recipe by your skill in its craft, never by learning it: each is listed from a skill
value, and greyed out "beyond your skill" below it. Only those trained in the craft see these
recipes. Each craft's recipes are listed on its page:

- [Forging at the anvil](forging.md): Metalcraft's weapons, armour, and tools.
- [Making things by hand](handcraft.md): Woodcraft's weapons, bows, armour, clothes, and
  batches of arrows and stones.
- [Making jewellery](jewellery.md): Jewelcraft's rings and amulets.
- [Salvage](salvage.md): taking things apart for their materials, which anyone can do.

## How well it comes out

When the time is up you make one check: 2d12, plus the craft's stat modifier
([Strength](stats.md#stat-strength) for Metalcraft, [Dexterity](stats.md#stat-dexterity) for
Woodcraft and Jewelcraft), what the craft's skill gives (+8 at 100, +12 at 200), and your [talents](talents.md) for checks of that stat, against
the recipe's difficulty plus the work of the main material and of an ornament gem. A [jewellery](jewellery.md) or
[gem](gem-cutting.md) check in [Gimmwīc](ascmearc.md#gimmwīc) gets +2 more once the
[crystal guardian](quests.md#lures) stands bound there. How far you beat it (the **margin**) sets
the grade:

{{#include generated/crafting-grades.md}}

A **Fine**, **Marvellous**, or **Masterwork** weapon is exactly a weapon the anvil has worked once,
twice, or three times (see [Forges](altars-forges-springs.md#forges)): each grade is one more
improvement to one of its numbers, and the forge counts as that many attempts. So you can temper
a Fine weapon further, but each attempt is as hard as on any once-tempered weapon, and a
Masterwork can be made no finer. Armour improves in its [Defence](combat.md#defence) or
[Protection](combat.md#protection). A batch of arrows, bolts, or sling stones takes the grade too,
the whole batch alike, but it can never be tempered (see
[Ammunition](ammunition.md#fine-marvellous-and-masterwork-ammunition)). Something with no numbers to improve, like a lantern or a
pick-axe, always comes out plain. A failure makes nothing: you break the work up and get half the
stock and inputs back, at least one of each, and keep the gem.

## Reading an item's make

If you are trained in the skill that works an item's main material, its description tells you
about its make. A long sword is steel, so you need [Metalcraft](skills.md#skill-metalcraft); a
quarterstaff is wood, so you need [Woodcraft](skills.md#skill-woodcraft). The table in
[Which skill makes what](#which-skill-makes-what) says which skill works which material. Nobody
reads the make of cloth or glass.

The description then adds:

- what [salvage](salvage.md) would give of it if every check went well (for small things, of
  [enough of them](salvage.md#small-things-and-stacks), and for a magic stack,
  of all of it), or that nothing in it is worth saving;
- for arms and armour, how many more improvements [the anvil](altars-forges-springs.md#forges)
  (for metal) or a knife (for wood) could still give it, or that it is damaged (and that your own hands could
  [mend it](#mending-in-the-field));
- a line when its main material is hard or soft to work.

It never tells you the odds, or how often a smith has worked the piece before. With the
craftsperson's [Waste not](class-craftsperson.md#waste-not) it counts the three quarters salvage
then gives back. How many [enchantments an item can bear](magic-items.md#capacity) is told by
[Appraise](skills.md#skill-appraise), not by this.

## Mending in the field

Anyone trained in a craft can mend a [damaged](materials.md#item-damage) thing that craft works,
anywhere, with no anvil and no tools: **Make do and mend**. Choose it in the
[abilities menu](abilities.md#the-abilities-menu) (under *Make and mend*, while you carry something damaged), then the item. It takes ten
minutes. If something comes into view, you stop, the item is untouched, and the time is lost.

The craft is the one that works the item's main material (see
[Which skill makes what](#which-skill-makes-what)): Metalcraft mends a steel sword, Woodcraft a
quarterstaff. Untrained in that craft, you cannot mend it.

When the time is up you make one check: 2d12, plus the [modifier](stats.md#modifiers) of the
craft's stat (Strength for metal, Dexterity for wood and leather), plus what the craft skill
gives you, plus your [talents](talents.md) for checks of that stat, against 10 plus the
material's work. A steel sword is 10 to beat, mithril 14, wood 9.

- **Made:** the damage is gone. The improvements it lost stay lost, and the next attempt at an
  anvil is just as hard as it would have been.
- **Failed:** nothing happens to it. It stays damaged, and you can try again.

It never destroys anything. You cannot mend something you wear or wield (take it off first), a
[protected](materials.md#protected-items) item or something of a
material no craft works, like cloth or glass. The check may earn the craft a
[training mark](skills.md#improving-a-skill).

## Crafting trains your stats

Work that runs its full time, however it comes out, may also [train](stats.md#raising-your-stats)
the stat its check uses: 40 % of the time it earns that stat a training mark. Forging and
[tempering](altars-forges-springs.md#forges) metal train [Strength](stats.md#stat-strength). Work by hand trains [Dexterity](stats.md#stat-dexterity):
[Woodcraft](skills.md#skill-woodcraft), [fletching](skill-uses.md#fletching), whittling, [cutting and setting gems](gem-cutting.md), and
[rigging a trap](traps.md#rigging-traps). A [brew](recipes-alchemy.md) trains [Intelligence](stats.md#stat-intelligence), and so does
[making out a scroll](scrolls.md#making-out-a-scroll). [Enchanting](enchanting.md) trains [Willpower](stats.md#stat-willpower).
[Mending in the field](#mending-in-the-field) trains the stat of the craft that
works the thing's material, and setting up a [field forge](altars-forges-springs.md#the-makeshift-anvil)
trains Strength. Work that is interrupted trains nothing. [Salvage](salvage.md) trains no stat.

A [craftsperson](class-craftsperson.md) works their trades better than anyone, and their class
abilities change these rules. See also: [Enchanting](enchanting.md),
[Gem cutting](gem-cutting.md), and [Mining](mining.md).
